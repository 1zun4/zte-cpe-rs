//! `zwrt_wlan` (Wi-Fi, WPS, scan, guest access, mesh agents) and `zwrt_nfc`. Sections: `main_2g`,
//! `main_5g`, `guest_2g`, `guest_5g` (APs), `radio2`, `radio5` (chips), `zte_mbb` (global).

use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::{Map, Value};

use crate::g5ts::serde_util::opt_bool_str01;

#[derive(Serialize, Debug, Clone)]
pub struct WlanUciGetSectionCommand {
    pub section: String,
}
ubus_command!(WlanUciGetSectionCommand => "zwrt_wlan", "wlan_uci_get_section");

/// Per access point: SSID, encryption, encrypted key, state.
#[derive(Serialize, Default, Debug, Clone)]
pub struct WlanIfaceReportCommand {}
ubus_command!(WlanIfaceReportCommand => "zwrt_wlan", "iface_report");

/// Module state (`load_status` is `"idle"` once settings are applied).
#[derive(Serialize, Default, Debug, Clone)]
pub struct WlanReportCommand {}
ubus_command!(WlanReportCommand => "zwrt_wlan", "report");

/// Keys are encrypted.
#[derive(Serialize, Default, Debug, Clone)]
pub struct WlanGetKeyCommand {}
ubus_command!(WlanGetKeyCommand => "zwrt_wlan", "wlan_get_key");

#[derive(Serialize, Default, Debug, Clone)]
pub struct WlanGetWpsStatusCommand {}
ubus_command!(WlanGetWpsStatusCommand => "zwrt_wlan", "get_wps_status");

/// Results of the AP bridge (station) scan started with [`WlanStaStartScanCommand`].
#[derive(Serialize, Default, Debug, Clone)]
pub struct WlanGetScanResultsCommand {}
ubus_command!(WlanGetScanResultsCommand => "zwrt_wlan", "get_scan_results");

#[derive(Serialize, Default, Debug, Clone)]
pub struct WlanStaStartScanCommand {}
ubus_command!(WlanStaStartScanCommand => "zwrt_wlan", "sta_start_scan");

/// The web UI forwards its argument unchanged and no page builds it; only `psk`
/// is named in the JS. The other fields follow the scan result names.
#[derive(Serialize, Debug, Clone, Default)]
pub struct WlanStaConnectCommand {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ssid: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mac: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub encryption: Option<String>,
    /// Plain text; the web UI does not encrypt it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub psk: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}
ubus_command!(WlanStaConnectCommand => "zwrt_wlan", "sta_connect");

#[derive(Serialize, Default, Debug, Clone)]
pub struct WlanStaDisconnectCommand {}
ubus_command!(WlanStaDisconnectCommand => "zwrt_wlan", "sta_disconnect");

#[derive(Serialize, Default, Debug, Clone)]
pub struct WlanGetDfsStatusCommand {}
ubus_command!(WlanGetDfsStatusCommand => "zwrt_wlan", "wlan_get_dfs_status");

#[derive(Serialize, Default, Debug, Clone)]
pub struct WlanGetGuestAccessLeftTimeCommand {}
ubus_command!(WlanGetGuestAccessLeftTimeCommand => "zwrt_wlan", "wlan_get_guest_access_left_time");

/// Mesh satellites currently connected.
#[derive(Serialize, Default, Debug, Clone)]
pub struct WlanGetAgentListCommand {}
ubus_command!(WlanGetAgentListCommand => "zwrt_wlan", "get_agent_list");

/// MACs of mesh satellites seen before (comma separated).
#[derive(Serialize, Default, Debug, Clone)]
pub struct WlanGetAgentHistoryCommand {}
ubus_command!(WlanGetAgentHistoryCommand => "zwrt_wlan", "get_agent_history");

#[derive(Serialize, Debug, Clone)]
pub struct WlanDelAgentCommand {
    #[serde(rename = "isTest")]
    pub is_test: bool,
    pub mac: String,
}
ubus_command!(WlanDelAgentCommand => "zwrt_wlan", "del_agent");

/// State of the Wi-Fi settings import from another router started with `zte_mbb.wifi_moving`.
#[derive(Serialize, Default, Debug, Clone)]
pub struct WlanGetWifiMovingInfoCommand {}
ubus_command!(WlanGetWifiMovingInfoCommand => "zwrt_wlan", "get_wifi_moving_info");

/// One object per section to change.
///
/// Access point sections (`main_2g`, `guest_5g`, ...) and chip sections
/// (`radio2`, `radio5`) are keyed by name because the web UI takes them from
/// `report` / `iface_report`.
#[derive(Serialize, Default, Debug, Clone)]
pub struct WlanSetCommand {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub zte_mbb: Option<WlanMbbSet>,
    #[serde(flatten)]
    pub aps: BTreeMap<String, WlanApSet>,
    #[serde(flatten)]
    pub radios: BTreeMap<String, WlanRadioSet>,
    /// `"web"` when set by the SSID pages.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_module: Option<&'static str>,
}
ubus_command!(WlanSetCommand => "zwrt_wlan", "set");

/// [`WlanSetCommand`] access point fields. Flags are `"1"`/`"0"`.
#[derive(Serialize, Default, Debug, Clone, PartialEq, Eq)]
pub struct WlanApSet {
    #[serde(rename = "isTest", skip_serializing_if = "Option::is_none")]
    pub is_test: Option<bool>,
    #[serde(
        skip_serializing_if = "Option::is_none",
        serialize_with = "opt_bool_str01"
    )]
    pub disabled: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ssid: Option<String>,
    #[serde(
        skip_serializing_if = "Option::is_none",
        serialize_with = "opt_bool_str01"
    )]
    pub isolate: Option<bool>,
    #[serde(
        skip_serializing_if = "Option::is_none",
        serialize_with = "opt_bool_str01"
    )]
    pub hidden: Option<bool>,
    /// `"none"`, `"psk2+ccmp"`, `"psk-mixed+tkip+ccmp"`, `"sae"`, `"sae-mixed"`, ...
    #[serde(skip_serializing_if = "Option::is_none")]
    pub encryption: Option<String>,
    /// Base64 of the passphrase, then encrypted.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    /// Only sent for `psk2+ccmp` and `psk-mixed+tkip+ccmp`.
    #[serde(
        skip_serializing_if = "Option::is_none",
        serialize_with = "opt_bool_str01"
    )]
    pub pmf: Option<bool>,
    #[serde(
        rename = "qrImageShow",
        skip_serializing_if = "Option::is_none",
        serialize_with = "opt_bool_str01"
    )]
    pub qr_image_show: Option<bool>,
    #[serde(
        rename = "wifiSyncparasFlag",
        skip_serializing_if = "Option::is_none",
        serialize_with = "opt_bool_str01"
    )]
    pub sync_params: Option<bool>,
    /// `"allow"`, `"deny"` or `"disable"`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub macfilter: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub denymaclist: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub allowmaclist: Option<Vec<String>>,
    /// Guest access duration in minutes, `"0"` = unlimited.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub guest_active_time: Option<String>,
    /// `"pbc"` or `"sta_pin"`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wps_action: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wps_sta_pin: Option<String>,
}

/// [`WlanSetCommand`] chip fields (`radio2`, `radio5`).
#[derive(Serialize, Default, Debug, Clone, PartialEq, Eq)]
pub struct WlanRadioSet {
    #[serde(rename = "isTest", skip_serializing_if = "Option::is_none")]
    pub is_test: Option<bool>,
    /// e.g. `"11beg"`, `"11axa"`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hwmode: Option<String>,
    /// e.g. `"HT20"`, `"VHT160"`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub htmode: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub country: Option<String>,
    /// `"0"` = auto.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub channel: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub maxassoc: Option<String>,
    /// `"100"`, `"80"` or `"40"`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub txpowerpercent: Option<String>,
    /// `"1"` runs a one-off channel optimization.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub acs: Option<String>,
}

/// [`WlanSetCommand`] `zte_mbb` fields. Flags are `"1"`/`"0"`.
#[derive(Serialize, Default, Debug, Clone, PartialEq, Eq)]
pub struct WlanMbbSet {
    #[serde(rename = "isTest", skip_serializing_if = "Option::is_none")]
    pub is_test: Option<bool>,
    #[serde(
        skip_serializing_if = "Option::is_none",
        serialize_with = "opt_bool_str01"
    )]
    pub wifi_onoff: Option<bool>,
    /// Band steering.
    #[serde(
        skip_serializing_if = "Option::is_none",
        serialize_with = "opt_bool_str01"
    )]
    pub lbd: Option<bool>,
    /// Automatic channel optimization.
    #[serde(
        skip_serializing_if = "Option::is_none",
        serialize_with = "opt_bool_str01"
    )]
    pub eacs: Option<bool>,
    #[serde(
        skip_serializing_if = "Option::is_none",
        serialize_with = "opt_bool_str01"
    )]
    pub beamforming: Option<bool>,
    #[serde(
        skip_serializing_if = "Option::is_none",
        serialize_with = "opt_bool_str01"
    )]
    pub wifi6_switch: Option<bool>,
    #[serde(
        skip_serializing_if = "Option::is_none",
        serialize_with = "opt_bool_str01"
    )]
    pub mesh_onoff: Option<bool>,
    /// `"controller"`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mesh_role: Option<String>,
    #[serde(
        skip_serializing_if = "Option::is_none",
        serialize_with = "opt_bool_str01"
    )]
    pub mesh_start: Option<bool>,
    #[serde(
        skip_serializing_if = "Option::is_none",
        serialize_with = "opt_bool_str01"
    )]
    pub wifi_moving: Option<bool>,
    /// Anything else (the web UI's `setStationSetting` passes arbitrary fields).
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Serialize, Debug, Clone)]
pub struct NfcWifiSetCommand {
    /// 1 = on, 0 = off.
    pub switch: i64,
    pub flag: i64,
}
ubus_command!(NfcWifiSetCommand => "zwrt_nfc", "zwrt_nfc_wifi_set");

#[cfg(test)]
mod tests {
    use super::*;
    use crate::g5ts::commands::UbusCommand;
    use serde_json::json;

    fn check<C: UbusCommand>(cmd: C, module: &str, method: &str, args: Value) {
        assert_eq!(cmd.module(), module);
        assert_eq!(cmd.method(), method);
        assert_eq!(serde_json::to_value(&cmd).unwrap(), args);
    }

    #[test]
    fn getters() {
        let w = "zwrt_wlan";
        check(
            WlanUciGetSectionCommand {
                section: "zte_mbb".into(),
            },
            w,
            "wlan_uci_get_section",
            json!({"section": "zte_mbb"}),
        );
        check(WlanIfaceReportCommand {}, w, "iface_report", json!({}));
        check(WlanReportCommand {}, w, "report", json!({}));
        check(WlanGetKeyCommand {}, w, "wlan_get_key", json!({}));
        check(WlanGetWpsStatusCommand {}, w, "get_wps_status", json!({}));
        check(
            WlanGetScanResultsCommand {},
            w,
            "get_scan_results",
            json!({}),
        );
        check(WlanStaStartScanCommand {}, w, "sta_start_scan", json!({}));
        check(WlanStaDisconnectCommand {}, w, "sta_disconnect", json!({}));
        check(
            WlanGetDfsStatusCommand {},
            w,
            "wlan_get_dfs_status",
            json!({}),
        );
        check(
            WlanGetGuestAccessLeftTimeCommand {},
            w,
            "wlan_get_guest_access_left_time",
            json!({}),
        );
        check(WlanGetAgentListCommand {}, w, "get_agent_list", json!({}));
        check(
            WlanGetAgentHistoryCommand {},
            w,
            "get_agent_history",
            json!({}),
        );
        check(
            WlanGetWifiMovingInfoCommand {},
            w,
            "get_wifi_moving_info",
            json!({}),
        );
    }

    #[test]
    fn actions() {
        let w = "zwrt_wlan";
        check(
            WlanDelAgentCommand {
                is_test: false,
                mac: "AA:BB:CC:DD:EE:FF".into(),
            },
            w,
            "del_agent",
            json!({"isTest": false, "mac": "AA:BB:CC:DD:EE:FF"}),
        );
        check(
            WlanStaConnectCommand {
                ssid: Some("up".into()),
                psk: Some("secret".into()),
                ..Default::default()
            },
            w,
            "sta_connect",
            json!({"ssid": "up", "psk": "secret"}),
        );
        check(
            NfcWifiSetCommand { switch: 1, flag: 0 },
            "zwrt_nfc",
            "zwrt_nfc_wifi_set",
            json!({"switch": 1, "flag": 0}),
        );
    }

    #[test]
    fn set() {
        let mut cmd = WlanSetCommand {
            zte_mbb: Some(WlanMbbSet {
                wifi_onoff: Some(true),
                lbd: Some(false),
                ..Default::default()
            }),
            source_module: Some("web"),
            ..Default::default()
        };
        cmd.aps.insert(
            "main_2g".into(),
            WlanApSet {
                is_test: Some(false),
                disabled: Some(false),
                ssid: Some("net".into()),
                encryption: Some("psk2+ccmp".into()),
                key: Some("enc".into()),
                pmf: Some(true),
                ..Default::default()
            },
        );
        cmd.radios.insert(
            "radio2".into(),
            WlanRadioSet {
                acs: Some("1".into()),
                ..Default::default()
            },
        );
        check(
            cmd,
            "zwrt_wlan",
            "set",
            json!({
                "zte_mbb": {"wifi_onoff": "1", "lbd": "0"},
                "main_2g": {"isTest": false, "disabled": "0", "ssid": "net", "encryption": "psk2+ccmp", "key": "enc", "pmf": "1"},
                "radio2": {"acs": "1"},
                "source_module": "web"
            }),
        );
    }
}
