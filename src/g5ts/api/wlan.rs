//! Wi-Fi: access points, radios, keys, WPS, MAC filter, guest access, AP bridge, mesh agents, NFC.
//!
//! Wi-Fi keys are base64 encoded and then AES-GCM encrypted in both directions.
//! Most setters make the Wi-Fi module reload; like the web UI they wait until
//! `report.load_status` is `"idle"` again.

use std::collections::BTreeMap;
use std::time::Duration;

use anyhow::{Context, Result, anyhow, bail};
use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::g5ts::commands::{
    NfcWifiSetCommand, WlanApSet, WlanDelAgentCommand, WlanGetAgentHistoryCommand,
    WlanGetAgentListCommand, WlanGetDfsStatusCommand, WlanGetGuestAccessLeftTimeCommand,
    WlanGetKeyCommand, WlanGetScanResultsCommand, WlanGetWifiMovingInfoCommand,
    WlanGetWpsStatusCommand, WlanIfaceReportCommand, WlanMbbSet, WlanRadioSet, WlanReportCommand,
    WlanSetCommand, WlanStaConnectCommand, WlanStaDisconnectCommand, WlanStaStartScanCommand,
    WlanUciGetSectionCommand,
};
use crate::g5ts::serde_util::{lenient_vec, opt_bool, opt_i64, opt_string};
use crate::g5ts::{G5tsClient, RPC_MODULE_NAME};

const RELOAD_TIMEOUT: Duration = Duration::from_secs(120);
const MESH_DEPLOY_TIMEOUT: Duration = Duration::from_secs(300);
const WIFI_MOVING_TIMEOUT: Duration = Duration::from_secs(150);

/// Result of `zwrt_wlan.report`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct WlanReport {
    /// `"idle"` when no settings are being applied.
    #[serde(deserialize_with = "opt_string")]
    pub load_status: Option<String>,
    #[serde(deserialize_with = "opt_string")]
    pub dfs_status: Option<String>,
    #[serde(deserialize_with = "opt_string")]
    pub mesh_deployed: Option<String>,
    /// `"success"` or `"failure"` once a mesh deployment finished.
    #[serde(deserialize_with = "opt_string")]
    pub mesh_deploying_status: Option<String>,
    #[serde(deserialize_with = "opt_string")]
    pub mesh_set_status: Option<String>,
    #[serde(deserialize_with = "opt_bool")]
    pub wifi_onoff: Option<bool>,
    /// Band steering.
    #[serde(deserialize_with = "opt_bool")]
    pub lbd_enable: Option<bool>,
    #[serde(deserialize_with = "opt_string")]
    pub mlo_enable: Option<String>,
    #[serde(deserialize_with = "opt_string")]
    pub main2g_ssid: Option<String>,
    #[serde(deserialize_with = "opt_string")]
    pub main2g_authmode: Option<String>,
    #[serde(deserialize_with = "opt_string")]
    pub main5g_ssid: Option<String>,
    #[serde(deserialize_with = "opt_string")]
    pub main5g_authmode: Option<String>,
    #[serde(deserialize_with = "opt_string")]
    pub wifi_start_mode: Option<String>,
    /// UCI section name of the 2.4 GHz chip.
    #[serde(deserialize_with = "opt_string")]
    pub radio2: Option<String>,
    /// UCI section name of the 5 GHz chip.
    #[serde(deserialize_with = "opt_string")]
    pub radio5: Option<String>,
    #[serde(deserialize_with = "opt_string")]
    pub radio6: Option<String>,
    #[serde(deserialize_with = "opt_bool")]
    pub radio2_disabled: Option<bool>,
    #[serde(deserialize_with = "opt_bool")]
    pub radio5_disabled: Option<bool>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl WlanReport {
    pub fn radio_2g(&self) -> String {
        self.radio2
            .clone()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "radio2".into())
    }

    pub fn radio_5g(&self) -> String {
        self.radio5
            .clone()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "radio5".into())
    }
}

/// One entry of `zwrt_wlan.iface_report`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct WlanIface {
    #[serde(deserialize_with = "opt_string")]
    pub section_name: Option<String>,
    #[serde(deserialize_with = "opt_string")]
    pub ssid: Option<String>,
    #[serde(deserialize_with = "opt_string")]
    pub encryption: Option<String>,
    #[serde(deserialize_with = "opt_bool")]
    pub hidden: Option<bool>,
    #[serde(deserialize_with = "opt_bool")]
    pub disabled: Option<bool>,
    /// Encrypted base64 key as sent by the router; cleared by [`G5tsClient::wlan_ifaces`].
    #[serde(
        deserialize_with = "opt_string",
        skip_serializing_if = "Option::is_none"
    )]
    pub key_encode: Option<String>,
    /// Decrypted passphrase.
    #[serde(skip_deserializing, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    #[serde(deserialize_with = "opt_i64")]
    pub maxassoc: Option<i64>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, Default, Deserialize)]
struct IfaceReport {
    #[serde(default, deserialize_with = "lenient_vec")]
    ifaces: Vec<WlanIface>,
}

#[derive(Debug, Clone, Default, Deserialize)]
struct RawKey {
    #[serde(default, deserialize_with = "opt_string")]
    section_name: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    key_encode: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
struct RawKeys {
    #[serde(default, deserialize_with = "lenient_vec")]
    wlan_keys: Vec<RawKey>,
}

/// Access point UCI section (`main_2g`, `main_5g`, `guest_2g`, `guest_5g`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct WlanApConfig {
    #[serde(deserialize_with = "opt_string")]
    pub ssid: Option<String>,
    #[serde(deserialize_with = "opt_string")]
    pub encryption: Option<String>,
    #[serde(deserialize_with = "opt_bool")]
    pub disabled: Option<bool>,
    #[serde(deserialize_with = "opt_bool")]
    pub hidden: Option<bool>,
    #[serde(deserialize_with = "opt_bool")]
    pub isolate: Option<bool>,
    #[serde(deserialize_with = "opt_bool")]
    pub pmf: Option<bool>,
    /// `"allow"`, `"deny"` or `"disable"`.
    #[serde(deserialize_with = "opt_string")]
    pub macfilter: Option<String>,
    /// MACs of the active filter list.
    #[serde(deserialize_with = "lenient_vec")]
    pub acl_list: Vec<String>,
    #[serde(rename = "wifiSyncparasFlag", deserialize_with = "opt_bool")]
    pub sync_params: Option<bool>,
    #[serde(rename = "wifiDefaultKeyFlag", deserialize_with = "opt_bool")]
    pub default_key: Option<bool>,
    #[serde(rename = "qrImageShow", deserialize_with = "opt_bool")]
    pub qr_image_show: Option<bool>,
    /// Guest access duration in minutes, 0 = unlimited.
    #[serde(deserialize_with = "opt_i64")]
    pub guest_active_time: Option<i64>,
    #[serde(deserialize_with = "opt_string")]
    pub macaddr: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Chip UCI section (`radio2`, `radio5`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct WlanRadioConfig {
    #[serde(deserialize_with = "opt_string")]
    pub band: Option<String>,
    /// `"0"` = auto.
    #[serde(deserialize_with = "opt_string")]
    pub channel: Option<String>,
    #[serde(deserialize_with = "opt_string")]
    pub htmode: Option<String>,
    #[serde(deserialize_with = "opt_string")]
    pub hwmode: Option<String>,
    #[serde(deserialize_with = "opt_string")]
    pub country: Option<String>,
    #[serde(deserialize_with = "opt_string")]
    pub maxassoc: Option<String>,
    /// 100 = long, 80 = medium, else short range.
    #[serde(deserialize_with = "opt_string")]
    pub txpowerpercent: Option<String>,
    #[serde(deserialize_with = "opt_string")]
    pub last_acs_time: Option<String>,
    #[serde(deserialize_with = "opt_bool")]
    pub disabled: Option<bool>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Global `zte_mbb` UCI section.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct WlanMbbConfig {
    #[serde(deserialize_with = "opt_bool")]
    pub wifi_onoff: Option<bool>,
    #[serde(deserialize_with = "opt_bool")]
    pub wifi_onoff_by_user: Option<bool>,
    #[serde(deserialize_with = "opt_bool")]
    pub mesh_onoff: Option<bool>,
    /// Band steering.
    #[serde(deserialize_with = "opt_bool")]
    pub lbd: Option<bool>,
    /// Automatic channel optimization.
    #[serde(deserialize_with = "opt_bool")]
    pub eacs: Option<bool>,
    #[serde(deserialize_with = "opt_bool")]
    pub beamforming: Option<bool>,
    #[serde(deserialize_with = "opt_bool")]
    pub wifi6_switch: Option<bool>,
    #[serde(deserialize_with = "opt_string")]
    pub wps_onoff: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// One entry of `get_wps_status`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct WlanWpsStatus {
    #[serde(deserialize_with = "opt_string")]
    pub section_name: Option<String>,
    /// `"idle"` or running state.
    #[serde(deserialize_with = "opt_string")]
    pub wps_status: Option<String>,
    #[serde(deserialize_with = "opt_string")]
    pub wps_action: Option<String>,
    /// Seconds left.
    #[serde(deserialize_with = "opt_i64")]
    pub remaining: Option<i64>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, Default, Deserialize)]
struct RawWpsStatus {
    #[serde(default, deserialize_with = "lenient_vec")]
    wifi_wps_status_info: Vec<WlanWpsStatus>,
}

/// One network found by the AP bridge scan.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct WlanScanResult {
    #[serde(deserialize_with = "opt_string")]
    pub ssid: Option<String>,
    #[serde(deserialize_with = "opt_string")]
    pub mac: Option<String>,
    /// e.g. `"[WPA2-PSK-CCMP][WPS][ESS]"`.
    #[serde(deserialize_with = "opt_string")]
    pub encryption: Option<String>,
    /// dBm.
    #[serde(deserialize_with = "opt_i64")]
    pub rssi: Option<i64>,
    /// Center frequency in MHz.
    #[serde(deserialize_with = "opt_i64")]
    pub ctrl_ch: Option<i64>,
    #[serde(deserialize_with = "opt_bool")]
    pub flag: Option<bool>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, Default, Deserialize)]
struct RawScanResults {
    #[serde(default, deserialize_with = "lenient_vec")]
    scan_results: Vec<WlanScanResult>,
}

/// Result of `wlan_get_dfs_status`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct WlanDfsStatus {
    #[serde(deserialize_with = "opt_string")]
    pub dfs_status: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct WlanGuestLeftTime {
    #[serde(deserialize_with = "opt_string")]
    pub section_name: Option<String>,
    /// Seconds.
    #[serde(deserialize_with = "opt_i64")]
    pub guest_left_time: Option<i64>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, Default, Deserialize)]
struct RawGuestLeftTime {
    #[serde(default, deserialize_with = "lenient_vec")]
    wlan_guest_left_time_info: Vec<WlanGuestLeftTime>,
}

/// Result of `get_agent_list`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct MeshAgentList {
    #[serde(deserialize_with = "opt_i64")]
    pub agent_count: Option<i64>,
    #[serde(deserialize_with = "lenient_vec")]
    pub agent_info_list: Vec<MeshAgent>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// A mesh node. The controller has `up_mac == "None"`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct MeshAgent {
    #[serde(deserialize_with = "opt_string")]
    pub agent_mac: Option<String>,
    #[serde(deserialize_with = "opt_string")]
    pub up_mac: Option<String>,
    #[serde(deserialize_with = "opt_i64")]
    pub assoc_time: Option<i64>,
    /// dBm; empty for wired links. Below -75 the web UI shows a weak signal.
    #[serde(deserialize_with = "opt_i64")]
    pub rssi: Option<i64>,
    /// `"Wi-Fi"` for wireless backhaul.
    #[serde(deserialize_with = "opt_string")]
    pub agent_type: Option<String>,
    #[serde(deserialize_with = "opt_string")]
    pub ip_address: Option<String>,
    #[serde(deserialize_with = "opt_string")]
    pub model_name: Option<String>,
    /// Comma separated MACs of 2.4 GHz clients.
    #[serde(deserialize_with = "opt_string")]
    pub sta_2g: Option<String>,
    #[serde(deserialize_with = "opt_string")]
    pub sta_5g: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, Default, Deserialize)]
struct RawAgentHistory {
    #[serde(default, deserialize_with = "opt_string")]
    agent_history_list: Option<String>,
}

/// Result of `get_wifi_moving_info`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct WifiMovingInfo {
    /// `"wifi_moving_success"`, `"wifi_moving_failed"` or empty / in progress.
    #[serde(deserialize_with = "opt_string")]
    pub wifi_moving_status: Option<String>,
    #[serde(deserialize_with = "opt_string")]
    pub ssid: Option<String>,
    #[serde(deserialize_with = "opt_string")]
    pub key: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Settings of one access point for [`G5tsClient::set_wlan_aps`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WlanApSettings {
    pub enabled: bool,
    pub ssid: String,
    pub hidden: bool,
    pub isolate: bool,
    /// `"none"`, `"psk2+ccmp"`, `"psk-mixed+tkip+ccmp"`, `"sae"`, `"sae-mixed"`, ...
    pub encryption: String,
    /// Required unless `encryption` is `"none"`.
    pub password: Option<String>,
    /// Only sent for `psk2+ccmp` and `psk-mixed+tkip+ccmp`.
    pub pmf: bool,
    pub qr_image_show: Option<bool>,
    /// Sent by the web UI when 2.4 and 5 GHz are saved together.
    pub sync_params: Option<bool>,
}

/// Initial Wi-Fi setup from the first-login wizard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WlanInitialSettings {
    pub band_steering: bool,
    pub ssid_2g: String,
    pub encryption_2g: String,
    pub password_2g: String,
    pub sync_params: bool,
    /// Ignored with band steering: 5 GHz then gets the 2.4 GHz settings.
    pub ssid_5g: String,
    pub encryption_5g: String,
    pub password_5g: String,
}

/// Settings of one chip for [`G5tsClient::set_wlan_radios`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WlanRadioSettings {
    pub hwmode: String,
    pub country: String,
    /// `"0"` = auto.
    pub channel: String,
    pub max_clients: String,
    /// Only sent if set (the web UI omits it unless the model supports bandwidth selection).
    pub htmode: Option<String>,
}

/// Transmit power presets of the web UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WlanCoverage {
    Long,
    Medium,
    Short,
}

impl WlanCoverage {
    pub fn txpowerpercent(self) -> &'static str {
        match self {
            WlanCoverage::Long => "100",
            WlanCoverage::Medium => "80",
            WlanCoverage::Short => "40",
        }
    }

    pub fn from_txpowerpercent(p: &str) -> Self {
        match p {
            "100" => WlanCoverage::Long,
            "80" => WlanCoverage::Medium,
            _ => WlanCoverage::Short,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WlanMacFilterMode {
    Allow,
    Deny,
    Disable,
}

impl WlanMacFilterMode {
    pub fn as_str(self) -> &'static str {
        match self {
            WlanMacFilterMode::Allow => "allow",
            WlanMacFilterMode::Deny => "deny",
            WlanMacFilterMode::Disable => "disable",
        }
    }

    /// Also accepts the numeric codes the web UI checks (`"1"` = allow, `"2"` = deny).
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "allow" | "1" => Some(WlanMacFilterMode::Allow),
            "deny" | "2" => Some(WlanMacFilterMode::Deny),
            "disable" | "0" => Some(WlanMacFilterMode::Disable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WpsAction {
    PushButton,
    StationPin(String),
}

fn encode_key(client: &G5tsClient, key: &str) -> Result<String> {
    client.encrypt(&BASE64.encode(key.as_bytes()))
}

fn decode_key(client: &G5tsClient, key_encode: &str) -> Result<String> {
    if key_encode.is_empty() {
        return Ok(String::new());
    }
    let b64 = client
        .decrypt(key_encode)
        .context("Failed to decrypt Wi-Fi key")?;
    let raw = BASE64
        .decode(b64.trim())
        .context("Wi-Fi key is not base64")?;
    Ok(String::from_utf8_lossy(&raw).into_owned())
}

fn is_ap_section(name: &str) -> bool {
    !name.contains("sta") && !name.contains("backhaul")
}

fn split_macs(list: &str) -> Vec<String> {
    list.split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_uppercase)
        .collect()
}

impl G5tsClient {
    pub async fn wlan_report(&self) -> Result<WlanReport> {
        self.call(&WlanReportCommand::default())
            .await
            .context("Failed to get Wi-Fi status")
    }

    /// Includes backhaul interfaces. Keys come back decrypted.
    pub async fn wlan_ifaces(&self) -> Result<Vec<WlanIface>> {
        let raw: IfaceReport = self
            .call(&WlanIfaceReportCommand::default())
            .await
            .context("Failed to get Wi-Fi interfaces")?;
        Ok(raw
            .ifaces
            .into_iter()
            .map(|mut i| {
                if let Some(enc) = i.key_encode.take() {
                    i.key = Some(decode_key(self, &enc).unwrap_or(enc));
                }
                i
            })
            .collect())
    }

    /// Decrypted keys by section name.
    pub async fn wlan_keys(&self) -> Result<BTreeMap<String, String>> {
        let raw: RawKeys = self
            .call(&WlanGetKeyCommand::default())
            .await
            .context("Failed to get Wi-Fi keys")?;
        raw.wlan_keys
            .into_iter()
            .filter_map(|k| Some((k.section_name?, k.key_encode.unwrap_or_default())))
            .map(|(s, enc)| Ok((s, decode_key(self, &enc)?)))
            .collect()
    }

    pub async fn wlan_section<R: DeserializeOwned>(&self, section: &str) -> Result<R> {
        self.call(&WlanUciGetSectionCommand {
            section: section.to_string(),
        })
        .await
        .with_context(|| format!("Failed to get Wi-Fi section {section}"))
    }

    pub async fn wlan_ap(&self, section: &str) -> Result<WlanApConfig> {
        self.wlan_section(section).await
    }

    pub async fn wlan_radio(&self, section: &str) -> Result<WlanRadioConfig> {
        self.wlan_section(section).await
    }

    pub async fn wlan_mbb(&self) -> Result<WlanMbbConfig> {
        self.wlan_section("zte_mbb").await
    }

    pub async fn wlan_wps_status(&self) -> Result<Vec<WlanWpsStatus>> {
        let raw: RawWpsStatus = self
            .call(&WlanGetWpsStatusCommand::default())
            .await
            .context("Failed to get WPS status")?;
        Ok(raw.wifi_wps_status_info)
    }

    pub async fn wlan_scan_results(&self) -> Result<Vec<WlanScanResult>> {
        let raw: RawScanResults = self
            .call(&WlanGetScanResultsCommand::default())
            .await
            .context("Failed to get scan results")?;
        Ok(raw.scan_results)
    }

    /// Start an AP bridge scan; read the results with [`Self::wlan_scan_results`].
    pub async fn wlan_sta_start_scan(&self) -> Result<()> {
        self.send(&WlanStaStartScanCommand::default())
            .await
            .context("Failed to start scan")?;
        Ok(())
    }

    pub async fn wlan_sta_connect(&self, command: &WlanStaConnectCommand) -> Result<()> {
        self.send(command)
            .await
            .context("Failed to connect AP bridge")?;
        Ok(())
    }

    pub async fn wlan_sta_disconnect(&self) -> Result<()> {
        self.send(&WlanStaDisconnectCommand::default())
            .await
            .context("Failed to disconnect AP bridge")?;
        Ok(())
    }

    pub async fn wlan_dfs_status(&self) -> Result<WlanDfsStatus> {
        self.call(&WlanGetDfsStatusCommand::default())
            .await
            .context("Failed to get DFS status")
    }

    pub async fn wlan_guest_left_time(&self) -> Result<Vec<WlanGuestLeftTime>> {
        let raw: RawGuestLeftTime = self
            .call(&WlanGetGuestAccessLeftTimeCommand::default())
            .await
            .context("Failed to get guest access time")?;
        Ok(raw.wlan_guest_left_time_info)
    }

    pub async fn mesh_agents(&self) -> Result<MeshAgentList> {
        self.call(&WlanGetAgentListCommand::default())
            .await
            .context("Failed to get mesh agents")
    }

    /// Upper-case MACs of mesh satellites seen before.
    pub async fn mesh_agent_history(&self) -> Result<Vec<String>> {
        let raw: RawAgentHistory = self
            .call(&WlanGetAgentHistoryCommand::default())
            .await
            .context("Failed to get mesh agent history")?;
        Ok(split_macs(
            raw.agent_history_list.as_deref().unwrap_or_default(),
        ))
    }

    pub async fn delete_mesh_agent(&self, mac: &str) -> Result<()> {
        self.send(&WlanDelAgentCommand {
            is_test: false,
            mac: mac.to_string(),
        })
        .await
        .context("Failed to remove mesh agent")?;
        Ok(())
    }

    pub async fn wifi_moving_info(&self) -> Result<WifiMovingInfo> {
        self.call(&WlanGetWifiMovingInfoCommand::default())
            .await
            .context("Failed to get Wi-Fi moving state")
    }

    /// Send a raw `zwrt_wlan.set` without waiting.
    pub async fn set_wlan(&self, command: &WlanSetCommand) -> Result<()> {
        self.send(command)
            .await
            .context("Failed to apply Wi-Fi settings")?;
        Ok(())
    }

    async fn set_wlan_and_wait(&self, command: &WlanSetCommand) -> Result<()> {
        self.set_wlan(command).await?;
        self.wait_wlan_idle().await
    }

    pub async fn wait_wlan_idle(&self) -> Result<()> {
        let deadline = tokio::time::Instant::now() + RELOAD_TIMEOUT;
        tokio::time::sleep(Duration::from_secs(2)).await;
        loop {
            let status = self.wlan_report().await.map(|r| r.load_status);
            if let Ok(Some(s)) = &status
                && s == "idle"
            {
                return Ok(());
            }
            if tokio::time::Instant::now() >= deadline {
                bail!("timed out waiting for the Wi-Fi module to apply the settings");
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    }

    fn ap_set(&self, s: &WlanApSettings) -> Result<WlanApSet> {
        let mut ap = WlanApSet {
            is_test: Some(false),
            qr_image_show: s.qr_image_show,
            sync_params: s.sync_params,
            disabled: Some(!s.enabled),
            ssid: Some(s.ssid.clone()),
            isolate: Some(s.isolate),
            hidden: Some(s.hidden),
            encryption: Some(s.encryption.clone()),
            ..Default::default()
        };
        if s.encryption != "none" {
            let password = s
                .password
                .as_deref()
                .ok_or_else(|| anyhow!("a password is required for encryption {}", s.encryption))?;
            ap.key = Some(encode_key(self, password)?);
        }
        if matches!(s.encryption.as_str(), "psk2+ccmp" | "psk-mixed+tkip+ccmp") {
            ap.pmf = Some(s.pmf);
        }
        Ok(ap)
    }

    pub async fn set_wlan_aps(&self, aps: &[(&str, &WlanApSettings)]) -> Result<()> {
        let mut cmd = WlanSetCommand {
            source_module: Some(RPC_MODULE_NAME),
            ..Default::default()
        };
        for (section, s) in aps {
            cmd.aps.insert(section.to_string(), self.ap_set(s)?);
        }
        self.set_wlan_and_wait(&cmd).await
    }

    /// Only switch access points on or off (the web UI sends nothing else in that case).
    pub async fn set_wlan_ap_enabled(&self, sections: &[&str], enabled: bool) -> Result<()> {
        let mut cmd = WlanSetCommand {
            source_module: Some(RPC_MODULE_NAME),
            ..Default::default()
        };
        for section in sections {
            cmd.aps.insert(
                section.to_string(),
                WlanApSet {
                    is_test: Some(false),
                    disabled: Some(!enabled),
                    ..Default::default()
                },
            );
        }
        self.set_wlan_and_wait(&cmd).await
    }

    pub async fn set_wlan_initial(&self, s: &WlanInitialSettings) -> Result<()> {
        let main_2g = WlanApSet {
            ssid: Some(s.ssid_2g.clone()),
            encryption: Some(s.encryption_2g.clone()),
            key: Some(encode_key(self, &s.password_2g)?),
            sync_params: Some(s.sync_params),
            ..Default::default()
        };
        let main_5g = if s.band_steering {
            main_2g.clone()
        } else {
            WlanApSet {
                ssid: Some(s.ssid_5g.clone()),
                encryption: Some(s.encryption_5g.clone()),
                key: Some(encode_key(self, &s.password_5g)?),
                ..Default::default()
            }
        };
        let mut cmd = WlanSetCommand {
            zte_mbb: Some(WlanMbbSet {
                lbd: Some(s.band_steering),
                ..Default::default()
            }),
            source_module: Some(RPC_MODULE_NAME),
            ..Default::default()
        };
        cmd.aps.insert("main_2g".into(), main_2g);
        cmd.aps.insert("main_5g".into(), main_5g);
        self.set_wlan(&cmd).await
    }

    async fn ap_sections(&self) -> Result<Vec<String>> {
        let raw: IfaceReport = self
            .call(&WlanIfaceReportCommand::default())
            .await
            .context("Failed to get Wi-Fi interfaces")?;
        Ok(raw
            .ifaces
            .into_iter()
            .filter_map(|i| i.section_name)
            .filter(|s| is_ap_section(s))
            .collect())
    }

    /// The list is sent as `allowmaclist` or `denymaclist` depending on the mode.
    pub async fn set_wlan_mac_filter(
        &self,
        mode: WlanMacFilterMode,
        macs: &[String],
    ) -> Result<()> {
        let ap = WlanApSet {
            is_test: Some(false),
            macfilter: Some(mode.as_str().to_string()),
            denymaclist: (mode == WlanMacFilterMode::Deny).then(|| macs.to_vec()),
            allowmaclist: (mode == WlanMacFilterMode::Allow).then(|| macs.to_vec()),
            ..Default::default()
        };
        let mut cmd = WlanSetCommand::default();
        for section in self.ap_sections().await? {
            cmd.aps.insert(section, ap.clone());
        }
        self.set_wlan(&cmd).await
    }

    pub async fn set_wlan_mac_filter_mode(&self, mode: WlanMacFilterMode) -> Result<()> {
        let ap = WlanApSet {
            is_test: Some(false),
            macfilter: Some(mode.as_str().to_string()),
            ..Default::default()
        };
        let mut cmd = WlanSetCommand::default();
        for section in self.ap_sections().await? {
            cmd.aps.insert(section, ap.clone());
        }
        self.set_wlan_and_wait(&cmd).await
    }

    /// The web UI always targets `radio2`.
    pub async fn optimize_wlan_channel(&self) -> Result<()> {
        let mut cmd = WlanSetCommand::default();
        cmd.radios.insert(
            "radio2".into(),
            WlanRadioSet {
                acs: Some("1".into()),
                ..Default::default()
            },
        );
        self.set_wlan_and_wait(&cmd).await
    }

    pub async fn set_wlan_auto_channel(&self, enabled: bool) -> Result<()> {
        self.set_wlan_and_wait(&WlanSetCommand {
            zte_mbb: Some(WlanMbbSet {
                is_test: Some(false),
                eacs: Some(enabled),
                ..Default::default()
            }),
            ..Default::default()
        })
        .await
    }

    /// Write arbitrary `zte_mbb` fields (the web UI's `setStationSetting`).
    pub async fn set_wlan_mbb_fields(&self, fields: Map<String, Value>) -> Result<()> {
        self.set_wlan(&WlanSetCommand {
            zte_mbb: Some(WlanMbbSet {
                extra: fields,
                ..Default::default()
            }),
            ..Default::default()
        })
        .await
    }

    pub async fn set_wlan_beamforming(&self, enabled: bool) -> Result<()> {
        self.set_wlan_and_wait(&WlanSetCommand {
            zte_mbb: Some(WlanMbbSet {
                is_test: Some(false),
                beamforming: Some(enabled),
                ..Default::default()
            }),
            ..Default::default()
        })
        .await
    }

    /// Applies to both chips.
    pub async fn set_wlan_country(&self, country: &str) -> Result<()> {
        let report = self.wlan_report().await?;
        let radio = WlanRadioSet {
            is_test: Some(false),
            country: Some(country.to_string()),
            ..Default::default()
        };
        let mut cmd = WlanSetCommand::default();
        cmd.radios.insert(report.radio_2g(), radio.clone());
        cmd.radios.insert(report.radio_5g(), radio);
        self.set_wlan_and_wait(&cmd).await
    }

    /// Applies to both chips.
    pub async fn set_wlan_coverage(&self, coverage: WlanCoverage) -> Result<()> {
        let report = self.wlan_report().await?;
        let radio = WlanRadioSet {
            txpowerpercent: Some(coverage.txpowerpercent().to_string()),
            ..Default::default()
        };
        let mut cmd = WlanSetCommand::default();
        cmd.radios.insert(report.radio_2g(), radio.clone());
        cmd.radios.insert(report.radio_5g(), radio);
        self.set_wlan_and_wait(&cmd).await
    }

    /// Both guest SSIDs. `minutes` = 0 means unlimited.
    pub async fn set_wlan_guest(&self, enabled: bool, minutes: u32) -> Result<()> {
        let ap = WlanApSet {
            disabled: Some(!enabled),
            guest_active_time: Some(minutes.to_string()),
            ..Default::default()
        };
        let mut cmd = WlanSetCommand::default();
        cmd.aps.insert("guest_2g".into(), ap.clone());
        cmd.aps.insert("guest_5g".into(), ap);
        self.set_wlan_and_wait(&cmd).await
    }

    /// Band steering is only sent when switching on.
    pub async fn set_wlan_enabled(&self, enabled: bool, band_steering: Option<bool>) -> Result<()> {
        self.set_wlan_and_wait(&WlanSetCommand {
            zte_mbb: Some(WlanMbbSet {
                wifi_onoff: Some(enabled),
                lbd: if enabled { band_steering } else { None },
                ..Default::default()
            }),
            ..Default::default()
        })
        .await
    }

    /// Applies to both chips, plus the Wi-Fi 6 switch.
    pub async fn set_wlan_radios(
        &self,
        radio_2g: &WlanRadioSettings,
        radio_5g: &WlanRadioSettings,
        wifi6: bool,
    ) -> Result<()> {
        let report = self.wlan_report().await?;
        let to_set = |r: &WlanRadioSettings| WlanRadioSet {
            is_test: Some(false),
            hwmode: Some(r.hwmode.clone()),
            country: Some(r.country.clone()),
            channel: Some(r.channel.clone()),
            maxassoc: Some(r.max_clients.clone()),
            htmode: r.htmode.clone(),
            ..Default::default()
        };
        let mut cmd = WlanSetCommand {
            zte_mbb: Some(WlanMbbSet {
                wifi6_switch: Some(wifi6),
                ..Default::default()
            }),
            ..Default::default()
        };
        cmd.radios.insert(report.radio_2g(), to_set(radio_2g));
        cmd.radios.insert(report.radio_5g(), to_set(radio_5g));
        self.set_wlan_and_wait(&cmd).await
    }

    /// With `both_bands` (the web UI does this when band steering is on) the matching
    /// 5 GHz section is started too: `main_2g` adds `main_5g`, anything else `guest_5g`.
    pub async fn start_wps(
        &self,
        section: &str,
        action: &WpsAction,
        both_bands: bool,
    ) -> Result<()> {
        let ap = match action {
            WpsAction::PushButton => WlanApSet {
                is_test: Some(false),
                wps_action: Some("pbc".into()),
                ..Default::default()
            },
            WpsAction::StationPin(pin) => WlanApSet {
                is_test: Some(false),
                wps_action: Some("sta_pin".into()),
                wps_sta_pin: Some(pin.clone()),
                ..Default::default()
            },
        };
        let mut cmd = WlanSetCommand::default();
        if both_bands {
            let other = if section == "main_2g" {
                "main_5g"
            } else {
                "guest_5g"
            };
            cmd.aps.insert(other.into(), ap.clone());
        }
        cmd.aps.insert(section.to_string(), ap);
        self.set_wlan(&cmd).await
    }

    /// Start building a mesh as controller and wait for the result.
    pub async fn start_mesh_deploy(&self) -> Result<()> {
        self.set_wlan(&WlanSetCommand {
            zte_mbb: Some(WlanMbbSet {
                mesh_onoff: Some(true),
                mesh_role: Some("controller".into()),
                mesh_start: Some(true),
                ..Default::default()
            }),
            ..Default::default()
        })
        .await?;
        let deadline = tokio::time::Instant::now() + MESH_DEPLOY_TIMEOUT;
        loop {
            tokio::time::sleep(Duration::from_secs(2)).await;
            match self.wlan_report().await?.mesh_deploying_status.as_deref() {
                Some("success") => return Ok(()),
                Some("failure") => bail!("mesh deployment failed"),
                _ if tokio::time::Instant::now() >= deadline => {
                    bail!("timed out waiting for mesh deployment")
                }
                _ => {}
            }
        }
    }

    /// Import SSID and key from the previous router and wait for the result.
    pub async fn start_wifi_moving(&self) -> Result<WifiMovingInfo> {
        self.set_wlan(&WlanSetCommand {
            zte_mbb: Some(WlanMbbSet {
                wifi_moving: Some(true),
                ..Default::default()
            }),
            ..Default::default()
        })
        .await?;
        let deadline = tokio::time::Instant::now() + WIFI_MOVING_TIMEOUT;
        loop {
            let info = self.wifi_moving_info().await?;
            match info.wifi_moving_status.as_deref() {
                Some("wifi_moving_success") => return Ok(info),
                Some("wifi_moving_failed") => bail!("Wi-Fi moving failed"),
                _ if tokio::time::Instant::now() >= deadline => {
                    bail!("timed out waiting for Wi-Fi moving")
                }
                _ => tokio::time::sleep(Duration::from_secs(3)).await,
            }
        }
    }

    pub async fn set_nfc_wifi(&self, enabled: bool, flag: i64) -> Result<()> {
        self.send(&NfcWifiSetCommand {
            switch: i64::from(enabled),
            flag,
        })
        .await
        .context("Failed to set NFC Wi-Fi")?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn report() {
        let r: WlanReport = serde_json::from_value(json!({
            "dfs_status": "", "load_status": "idle", "mesh_deployed": "", "mesh_deploying_status": "",
            "mesh_set_status": "", "wifi_onoff": "1", "lbd_enable": "1", "mlo_enable": "",
            "main2g_ssid": "TestNet", "main2g_authmode": "sae-mixed", "main5g_ssid": "TestNet",
            "main5g_authmode": "sae-mixed", "wifi_start_mode": "2", "radio2": "radio2", "radio5": "radio5",
            "radio2_disabled": "0", "radio5_disabled": "0"
        }))
        .unwrap();
        assert_eq!(r.load_status.as_deref(), Some("idle"));
        assert_eq!(r.wifi_onoff, Some(true));
        assert_eq!(r.radio_5g(), "radio5");
        assert_eq!(r.radio5_disabled, Some(false));
        assert!(r.extra.is_empty());
    }

    #[test]
    fn ifaces_and_sections() {
        let r: IfaceReport = serde_json::from_value(json!({"ifaces": [
            {"section_name": "main_2g", "ssid": "TestNet", "encryption": "sae-mixed", "hidden": "0",
             "disabled": "0", "key_encode": "AAAA", "maxassoc": "32"},
            {"section_name": "backhaul_sta", "ssid": "BH", "encryption": "psk2+ccmp", "hidden": "1",
             "disabled": "1", "key_encode": "BBBB", "maxassoc": "32"}
        ]}))
        .unwrap();
        assert_eq!(r.ifaces.len(), 2);
        assert_eq!(r.ifaces[0].maxassoc, Some(32));
        assert_eq!(r.ifaces[1].hidden, Some(true));
        assert!(is_ap_section("main_2g") && is_ap_section("guest_5g"));
        assert!(!is_ap_section("backhaul_5g") && !is_ap_section("backhaul_sta"));
    }

    #[test]
    fn uci_sections() {
        let ap: WlanApConfig = serde_json::from_value(json!({
            "ssid": "TestNet", "encryption": "sae-mixed", "disabled": "0", "hidden": "0", "isolate": "0",
            "macfilter": "deny", "wifiSyncparasFlag": "1", "wifiDefaultKeyFlag": "1", "pmf": "1",
            "macaddr": "00:11:22:33:44:55", "acl_list": []
        }))
        .unwrap();
        assert_eq!(ap.macfilter.as_deref(), Some("deny"));
        assert_eq!(ap.sync_params, Some(true));
        assert!(ap.acl_list.is_empty());
        assert!(ap.extra.is_empty());

        let mbb: WlanMbbConfig = serde_json::from_value(json!({
            "wifi_onoff": "1", "wifi_onoff_by_user": "1", "mesh_onoff": "0", "lbd": "1",
            "wps_onoff": "", "wifi6_switch": "1"
        }))
        .unwrap();
        assert_eq!(mbb.lbd, Some(true));
        assert_eq!(mbb.mesh_onoff, Some(false));
        assert_eq!(mbb.eacs, None);

        let radio: WlanRadioConfig = serde_json::from_value(json!({
            "channel": "1", "band": "2g", "hwmode": "11beg", "htmode": "HT20", "country": "DE",
            "maxassoc": "32", "txpowerpercent": "80"
        }))
        .unwrap();
        assert_eq!(radio.htmode.as_deref(), Some("HT20"));
        assert_eq!(
            WlanCoverage::from_txpowerpercent(radio.txpowerpercent.as_deref().unwrap()),
            WlanCoverage::Medium
        );
    }

    #[test]
    fn lists() {
        let w: RawWpsStatus = serde_json::from_value(json!({"wifi_wps_status_info": [
            {"section_name": "main_2g", "wps_status": "idle", "wps_action": "", "remaining": 0}
        ]}))
        .unwrap();
        assert_eq!(w.wifi_wps_status_info[0].remaining, Some(0));

        let s: RawScanResults = serde_json::from_value(json!({"scan_results": [
            {"ssid": "up", "mac": "00:11:22:33:44:55", "encryption": "[WPA2-PSK-CCMP][ESS]",
             "rssi": "-40", "ctrl_ch": "2427", "flag": "true"}
        ]}))
        .unwrap();
        assert_eq!(s.scan_results[0].rssi, Some(-40));
        assert_eq!(s.scan_results[0].flag, Some(true));

        let g: RawGuestLeftTime =
            serde_json::from_value(json!({"wlan_guest_left_time_info": []})).unwrap();
        assert!(g.wlan_guest_left_time_info.is_empty());

        let a: MeshAgentList = serde_json::from_value(json!({"agent_count": "2", "agent_info_list": [
            {"agent_mac": "00:11:22:33:44:55", "up_mac": "None", "assoc_time": "230", "rssi": "",
             "agent_type": "", "ip_address": "192.168.0.1", "model_name": "G5", "sta_2g": "", "sta_5g": ""}
        ]}))
        .unwrap();
        assert_eq!(a.agent_count, Some(2));
        assert_eq!(a.agent_info_list[0].rssi, None);

        let h: RawAgentHistory = serde_json::from_value(json!({"agent_history_list": ""})).unwrap();
        assert!(split_macs(h.agent_history_list.as_deref().unwrap()).is_empty());
        assert_eq!(
            split_macs("aa:bb:cc:dd:ee:ff,11:22:33:44:55:66"),
            ["AA:BB:CC:DD:EE:FF", "11:22:33:44:55:66"]
        );

        let m: WifiMovingInfo = serde_json::from_value(json!({"wifi_moving_status": ""})).unwrap();
        assert_eq!(m.wifi_moving_status.as_deref(), Some(""));
    }

    #[test]
    fn enums() {
        assert_eq!(WlanMacFilterMode::parse("2"), Some(WlanMacFilterMode::Deny));
        assert_eq!(WlanMacFilterMode::Allow.as_str(), "allow");
        assert_eq!(WlanCoverage::Short.txpowerpercent(), "40");
    }
}
