//! LAN and DHCP settings, WAN source selection, connected devices, hostnames
//! and MAC/IP binding (`zwrt_router.api`).
//!
//! PPPoE passwords are base64 encoded and then AES-GCM encrypted in both directions.

use std::time::Duration;

use anyhow::{Context, Result, bail};
use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::g5ts::G5tsClient;
use crate::g5ts::commands::{
    GetLanAccessListCommand, GetRouterStatusCommand, GetUserListNumCommand,
    RouterDeleteOfflineByMacCommand, RouterGetArptableCommand, RouterGetModifiedLanHostnameCommand,
    RouterGetStatusNoAuthCommand, RouterGetWanModeParaCommand, RouterModifyLanHostnameCommand,
    RouterOfflineListCommand, RouterSetCableParamBakCommand, RouterSetDhcpModeCommand,
    RouterSetLanParaCommand, RouterSetMacIpBindCommand, RouterSetMacIpBondSwitchCommand,
    RouterSetPppoeInfoMoveCommand, RouterSetPppoeModeCommand, RouterSetStaticModeCommand,
    RouterSetWanModeCommand, RouterSetWanMtuCommand, RouterUciGetTypeCommand,
    RouterWirelessAccessListCommand, UciGetResponse,
};
use crate::g5ts::serde_util::{lenient_vec, opt_bool, opt_i64, opt_string};

/// Page size the web UI uses for the device lists.
const DEVICE_PAGE: u32 = 64;
const PPPOE_MOVE_POLL: Duration = Duration::from_secs(1);
/// The web UI gives up after 90 polls.
const PPPOE_MOVE_MAX_POLLS: u32 = 90;

/// `router_get_status` (and the subset returned by `router_get_status_no_auth`).
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct RouterStatus {
    /// e.g. `ipv4_ipv6_connected`.
    #[serde(default, deserialize_with = "opt_string")]
    pub current_wan_status: Option<String>,
    /// `PPP` (mobile), `LTE_BRIDGE`, `AUTO`, `DHCP`, `STATIC` or `PPPOE`.
    #[serde(default, deserialize_with = "opt_string")]
    pub opms_wan_mode: Option<String>,
    /// Mode picked in `AUTO`: `AUTO_LTE_GATEWAY`, `AUTO_DHCP` or `AUTO_PPPOE`.
    #[serde(default, deserialize_with = "opt_string")]
    pub opms_wan_auto_mode: Option<String>,
    /// `port_in` when a cable is plugged into the WAN port.
    #[serde(default, deserialize_with = "opt_string")]
    pub mwan_wanlan1_link_state: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub mwan_wanlan1_link_mode: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub mwan_wanlan1_status: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub mwan_wanlan1_wan_ipaddr: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub mwan_wanlan1_wan_netmask: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub mwan_wanlan1_wan_gateway: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub mwan_wanlan1_prefer_dns_auto: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub mwan_wanlan1_standby_dns_auto: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub mwan_wanlan1_ipv6_wan_ipaddr: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub mwan_wanlan1_ipv6_wan_gateway: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub mwan_wanlan1_ipv6_prefer_dns_auto: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub mwan_wanlan1_ipv6_standby_dns_auto: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub mwan_wanlan1_linkup_speed: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub mwan_wanlan1_linkdown_speed: Option<String>,
    /// `complete` once a key log archive requested with `tar_keylog` is ready.
    #[serde(default, deserialize_with = "opt_string")]
    pub tar_keylog_result: Option<String>,
    /// Archive file name below `log/keylog/`.
    #[serde(default, deserialize_with = "opt_string")]
    pub tar_keylog_name: Option<String>,
    /// `"1"` while a packet capture runs.
    #[serde(default, deserialize_with = "opt_string")]
    pub tcpdump_running: Option<String>,
    /// `"1"` while a modem log capture runs.
    #[serde(default, deserialize_with = "opt_string")]
    pub modem_log_running: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// `router_get_user_list_num`.
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct UserListNum {
    #[serde(default, deserialize_with = "opt_i64")]
    pub access_total_num: Option<i64>,
    #[serde(default, deserialize_with = "opt_i64")]
    pub lan_num: Option<i64>,
    #[serde(default, deserialize_with = "opt_i64")]
    pub wireless_num: Option<i64>,
    #[serde(default, deserialize_with = "opt_i64")]
    pub offline_num: Option<i64>,
    #[serde(default, deserialize_with = "opt_i64")]
    pub guest_num_24g: Option<i64>,
    #[serde(default, deserialize_with = "opt_i64")]
    pub guest_num_5g: Option<i64>,
    #[serde(default, deserialize_with = "opt_i64")]
    pub guest_num_6g: Option<i64>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// A device from the LAN, Wi-Fi or offline list.
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct AccessDevice {
    #[serde(default, deserialize_with = "opt_string")]
    pub mac_address: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub ip_address: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub ipv6_address: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub hostname: Option<String>,
    /// `Ethernet`, `2.4G`, `5G`, ...
    #[serde(default, deserialize_with = "opt_string")]
    pub interface_type: Option<String>,
    /// `DHCP`, `STATIC` (bound in MAC/IP binding) or `USER_SETTING`.
    #[serde(default, deserialize_with = "opt_string")]
    pub address_source: Option<String>,
    /// `YYYY-MM-DD hh:mm:ss`
    #[serde(default, deserialize_with = "opt_string")]
    pub access_time: Option<String>,
    /// Offline list only.
    #[serde(default, deserialize_with = "opt_string")]
    pub offline_time: Option<String>,
    /// Seconds connected.
    #[serde(default, deserialize_with = "opt_i64")]
    pub duration_time: Option<i64>,
    /// Seconds left on the DHCP lease.
    #[serde(default, deserialize_with = "opt_i64")]
    pub dhcp_remain_time: Option<i64>,
    #[serde(default, deserialize_with = "opt_string")]
    pub vendor: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub devtype: Option<String>,
    /// Device has parental control rules.
    #[serde(default, deserialize_with = "opt_bool")]
    pub is_setted_pctrl: Option<bool>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Deserialize, Debug, Clone, Default)]
struct LanAccessList {
    #[serde(default, deserialize_with = "lenient_vec")]
    lan_access_list_info: Vec<AccessDevice>,
}

#[derive(Deserialize, Debug, Clone, Default)]
struct WirelessAccessList {
    #[serde(default, deserialize_with = "lenient_vec")]
    wireless_access_list_info: Vec<AccessDevice>,
}

#[derive(Deserialize, Debug, Clone, Default)]
struct OfflineList {
    #[serde(default, deserialize_with = "lenient_vec")]
    offline_list_info: Vec<AccessDevice>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct ArpEntry {
    #[serde(default, deserialize_with = "opt_string")]
    pub ip: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub mac: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub hw_type: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub flags: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub mask: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub device: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Deserialize, Debug, Clone, Default)]
struct ArpTable {
    #[serde(default, deserialize_with = "lenient_vec")]
    arptable: Vec<ArpEntry>,
}

/// A hostname set by the user. Only seen empty on the device; the fields are
/// assumed to match `router_modify_lan_hostname`.
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct HostnameOverride {
    #[serde(default, deserialize_with = "opt_string")]
    pub mac: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub hostname: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Deserialize, Debug, Clone, Default)]
struct HostnameList {
    #[serde(default, deserialize_with = "lenient_vec")]
    devices: Vec<HostnameOverride>,
}

/// `router_get_wan_mode_para`, passwords decrypted.
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct WanModePara {
    #[serde(default, deserialize_with = "opt_string")]
    pub opms_wan_mode: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub error_code: Option<String>,
    #[serde(default)]
    pub pppoe_wan_mode_info: PppoeWanInfo,
    #[serde(default)]
    pub static_wan_mode_info: StaticWanInfo,
    #[serde(default)]
    pub pppoe_move_info: PppoeMoveInfo,
    #[serde(default)]
    pub bridge_wan_mode_info: Map<String, Value>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct PppoeWanInfo {
    #[serde(default, deserialize_with = "opt_string")]
    pub username: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub password: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub pppoe_vlan_switch: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub pppoe_vlan_id: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub pppoe_vlan_mode: Option<String>,
    /// LCP echo `interval failures`, e.g. `"5 30"`.
    #[serde(default, deserialize_with = "opt_string")]
    pub keepalive: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq, Eq)]
pub struct StaticWanInfo {
    #[serde(default, deserialize_with = "opt_string")]
    pub ipaddr: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub netmask: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub gateway: Option<String>,
    /// Primary DNS.
    #[serde(default, deserialize_with = "opt_string")]
    pub predns: Option<String>,
    /// Secondary DNS.
    #[serde(default, deserialize_with = "opt_string")]
    pub stbdns: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct PppoeMoveInfo {
    /// `"1"` = credentials obtained, `"0"` = failed, else in progress.
    #[serde(default, deserialize_with = "opt_string")]
    pub pppoe_move_status: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub pppoe_move_username: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub pppoe_move_password: Option<String>,
}

/// UCI `zwrt_router.dhcp`.
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct RouterDhcpConfig {
    #[serde(default, deserialize_with = "opt_string")]
    pub lan_netmask: Option<String>,
    /// `"0"` = DHCP server on.
    #[serde(default, deserialize_with = "opt_string")]
    pub ignore: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub zte_start: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub zte_end: Option<String>,
    /// Seconds.
    #[serde(default, deserialize_with = "opt_string")]
    pub leasetime: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// UCI `zwrt_router.network`.
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct RouterNetworkConfig {
    #[serde(default, deserialize_with = "opt_string")]
    pub lan_ipaddr: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub mtu: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub mss: Option<String>,
    /// Cable mode used when the WAN source is the cable: `DHCP`, `STATIC` or `PPPOE`.
    #[serde(default, deserialize_with = "opt_string")]
    pub cable_opms_wan_mode: Option<String>,
    #[serde(default, deserialize_with = "opt_bool")]
    pub mac_ip_bond_enable: Option<bool>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// UCI `network.lan`.
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct NetworkLanConfig {
    #[serde(default, deserialize_with = "opt_string")]
    pub ipaddr: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub netmask: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// UCI `dhcp.lan`.
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct DhcpLanConfig {
    /// `"0"` = DHCP server on.
    #[serde(default, deserialize_with = "opt_string")]
    pub ignore: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct LanSettings {
    pub ip_address: String,
    pub subnet_mask: String,
    pub dhcp_enabled: bool,
    pub dhcp_start: String,
    pub dhcp_end: String,
    pub lease_hours: u32,
}

/// MTU and MSS in bytes.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub struct WanMtu {
    pub mtu: u32,
    pub mss: u32,
}

/// A DHCP static lease (UCI `dhcp` section of type `host`).
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct StaticLease {
    /// UCI section name, used to delete the lease.
    #[serde(default)]
    pub section: String,
    #[serde(default, deserialize_with = "opt_string")]
    pub name: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub mac: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub ip: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "UPPERCASE")]
pub enum CableMode {
    Dhcp,
    Static,
    Pppoe,
}

impl CableMode {
    pub fn as_str(self) -> &'static str {
        match self {
            CableMode::Dhcp => "DHCP",
            CableMode::Static => "STATIC",
            CableMode::Pppoe => "PPPOE",
        }
    }

    fn parse(s: &str) -> Option<Self> {
        match s.to_ascii_uppercase().as_str() {
            "DHCP" => Some(CableMode::Dhcp),
            "STATIC" => Some(CableMode::Static),
            "PPPOE" => Some(CableMode::Pppoe),
            _ => None,
        }
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub enum WanSource {
    /// Mobile network with routing (`PPP`).
    Mobile,
    /// Mobile network in bridge mode (`LTE_BRIDGE`).
    Bridge,
    /// Cable if connected, else mobile (`AUTO`).
    Auto,
    /// Cable WAN port, in the mode stored in `zwrt_router.network.cable_opms_wan_mode`.
    Cable,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct PppoeCredentials {
    pub username: String,
    pub password: String,
}

/// Split `{".name": .., ".index": .., opts..}` UCI sections into `(name, options)` in UCI order.
pub(crate) fn uci_sections<R: DeserializeOwned>(values: Value) -> Result<Vec<(String, R)>> {
    let Value::Object(map) = values else {
        return Ok(Vec::new());
    };
    let mut sections: Vec<(i64, String, Map<String, Value>)> = map
        .into_iter()
        .filter_map(|(name, v)| match v {
            Value::Object(o) => Some((name, o)),
            _ => None,
        })
        .map(|(name, mut o)| {
            let index = o.get(".index").and_then(Value::as_i64).unwrap_or(i64::MAX);
            o.retain(|k, _| !k.starts_with('.'));
            (index, name, o)
        })
        .collect();
    sections.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    sections
        .into_iter()
        .map(|(_, name, o)| {
            let parsed = serde_json::from_value(Value::Object(o))
                .with_context(|| format!("Failed to parse UCI section {name}"))?;
            Ok((name, parsed))
        })
        .collect()
}

fn dhcp_lease_hours(leasetime: Option<&str>) -> u32 {
    leasetime
        .and_then(|s| s.trim().parse::<u64>().ok())
        .map(|secs| (secs / 3600) as u32)
        .unwrap_or(24)
}

impl G5tsClient {
    pub(crate) async fn router_uci_sections<R: DeserializeOwned>(
        &self,
        config: &str,
        section_type: &str,
        filter: Option<Value>,
    ) -> Result<Vec<(String, R)>> {
        let resp: UciGetResponse = self
            .call(&RouterUciGetTypeCommand {
                config: config.to_string(),
                section_type: section_type.to_string(),
                filter,
            })
            .await
            .with_context(|| {
                format!("Failed to read UCI {config} sections of type {section_type}")
            })?;
        uci_sections(resp.values)
    }

    /// Decrypt a value that the web UI base64-encodes before encrypting.
    pub(crate) fn router_decrypt_b64(&self, value: &str) -> Result<String> {
        let plain = self.decrypt(value)?;
        let bytes = BASE64
            .decode(plain.trim())
            .context("encrypted value is not base64")?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }

    pub(crate) fn router_encrypt_b64(&self, value: &str) -> Result<String> {
        self.encrypt(&BASE64.encode(value))
    }

    pub async fn lan_router_status(&self) -> Result<RouterStatus> {
        self.call(&GetRouterStatusCommand::default())
            .await
            .context("Failed to get router status")
    }

    /// Works without logging in.
    pub async fn lan_router_status_no_auth(&self) -> Result<RouterStatus> {
        self.call(&RouterGetStatusNoAuthCommand::default())
            .await
            .context("Failed to get router status")
    }

    pub async fn lan_user_count(&self) -> Result<UserListNum> {
        self.call(&GetUserListNumCommand::default())
            .await
            .context("Failed to get device counts")
    }

    pub async fn lan_cable_devices(&self) -> Result<Vec<AccessDevice>> {
        let list: LanAccessList = self
            .call(&GetLanAccessListCommand::default())
            .await
            .context("Failed to get LAN devices")?;
        Ok(list.lan_access_list_info)
    }

    /// Pages through the list like the web UI, using `access_total_num` as the upper bound.
    pub async fn lan_wireless_devices(&self) -> Result<Vec<AccessDevice>> {
        let total = self.lan_user_count().await?.access_total_num.unwrap_or(0);
        let mut devices = Vec::new();
        for (start_id, end_id) in device_pages(total) {
            let page: WirelessAccessList = self
                .call(&RouterWirelessAccessListCommand { start_id, end_id })
                .await
                .context("Failed to get Wi-Fi devices")?;
            devices.extend(page.wireless_access_list_info);
        }
        Ok(devices)
    }

    pub async fn lan_offline_devices(&self) -> Result<Vec<AccessDevice>> {
        let total = self.lan_user_count().await?.offline_num.unwrap_or(0);
        let mut devices = Vec::new();
        for (start_id, end_id) in device_pages(total) {
            let page: OfflineList = self
                .call(&RouterOfflineListCommand { start_id, end_id })
                .await
                .context("Failed to get offline devices")?;
            devices.extend(page.offline_list_info);
        }
        Ok(devices)
    }

    pub async fn lan_delete_offline_device(&self, mac: &str) -> Result<()> {
        self.send(&RouterDeleteOfflineByMacCommand {
            mac_address: mac.to_string(),
        })
        .await
        .context("Failed to delete offline device")?;
        Ok(())
    }

    pub async fn lan_arp_table(&self) -> Result<Vec<ArpEntry>> {
        let t: ArpTable = self
            .call(&RouterGetArptableCommand::default())
            .await
            .context("Failed to get ARP table")?;
        Ok(t.arptable)
    }

    pub async fn lan_hostname_overrides(&self) -> Result<Vec<HostnameOverride>> {
        let l: HostnameList = self
            .call(&RouterGetModifiedLanHostnameCommand::default())
            .await
            .context("Failed to get modified hostnames")?;
        Ok(l.devices)
    }

    pub async fn lan_set_hostname(&self, mac: &str, hostname: &str) -> Result<()> {
        self.send(&RouterModifyLanHostnameCommand {
            mac: mac.to_string(),
            hostname: hostname.to_string(),
        })
        .await
        .context("Failed to set hostname")?;
        Ok(())
    }

    pub async fn lan_uci_router_dhcp(&self) -> Result<RouterDhcpConfig> {
        self.uci_section("zwrt_router", "dhcp").await
    }

    pub async fn lan_uci_router_network(&self) -> Result<RouterNetworkConfig> {
        self.uci_section("zwrt_router", "network").await
    }

    pub async fn lan_uci_network_lan(&self) -> Result<NetworkLanConfig> {
        self.uci_section("network", "lan").await
    }

    pub async fn lan_uci_dhcp_lan(&self) -> Result<DhcpLanConfig> {
        self.uci_section("dhcp", "lan").await
    }

    pub async fn lan_settings(&self) -> Result<LanSettings> {
        let dhcp = self
            .lan_uci_router_dhcp()
            .await
            .context("Failed to get DHCP settings")?;
        let net = self
            .lan_uci_router_network()
            .await
            .context("Failed to get LAN settings")?;
        Ok(LanSettings {
            ip_address: net.lan_ipaddr.unwrap_or_default(),
            subnet_mask: dhcp.lan_netmask.unwrap_or_default(),
            dhcp_enabled: dhcp.ignore.as_deref() == Some("0"),
            dhcp_start: dhcp.zte_start.unwrap_or_default(),
            dhcp_end: dhcp.zte_end.unwrap_or_default(),
            lease_hours: dhcp_lease_hours(dhcp.leasetime.as_deref()),
        })
    }

    /// The router restarts the LAN.
    pub async fn lan_set_settings(&self, s: &LanSettings) -> Result<()> {
        let dhcp = s.dhcp_enabled;
        self.send(&RouterSetLanParaCommand {
            ipaddr: s.ip_address.clone(),
            netmask: s.subnet_mask.clone(),
            ignore: if dhcp { 0 } else { 1 },
            zte_start: dhcp.then(|| s.dhcp_start.clone()),
            zte_end: dhcp.then(|| s.dhcp_end.clone()),
            leasetime: dhcp.then(|| (u64::from(s.lease_hours) * 3600).to_string()),
        })
        .await
        .context("Failed to set LAN settings")?;
        Ok(())
    }

    pub async fn lan_wan_mtu(&self) -> Result<WanMtu> {
        let net = self
            .lan_uci_router_network()
            .await
            .context("Failed to get MTU")?;
        let num = |v: Option<String>, d| v.and_then(|s| s.trim().parse().ok()).unwrap_or(d);
        Ok(WanMtu {
            mtu: num(net.mtu, 1500),
            mss: num(net.mss, 1460),
        })
    }

    pub async fn lan_set_wan_mtu(&self, v: WanMtu) -> Result<()> {
        self.send(&RouterSetWanMtuCommand {
            mtu: v.mtu,
            mss: v.mss,
        })
        .await
        .context("Failed to set MTU/MSS")?;
        Ok(())
    }

    /// PPPoE passwords come back decrypted.
    pub async fn lan_wan_mode_para(&self) -> Result<WanModePara> {
        let mut p: WanModePara = self
            .call(&RouterGetWanModeParaCommand::default())
            .await
            .context("Failed to get WAN mode parameters")?;
        if let Some(pw) = p.pppoe_wan_mode_info.password.as_deref() {
            p.pppoe_wan_mode_info.password = Some(self.router_decrypt_b64(pw)?);
        }
        if let Some(pw) = p.pppoe_move_info.pppoe_move_password.as_deref() {
            p.pppoe_move_info.pppoe_move_password = Some(self.router_decrypt_b64(pw)?);
        }
        Ok(p)
    }

    pub async fn lan_cable_mode(&self) -> Result<Option<CableMode>> {
        let net = self
            .lan_uci_router_network()
            .await
            .context("Failed to get cable WAN mode")?;
        Ok(net
            .cable_opms_wan_mode
            .as_deref()
            .and_then(CableMode::parse))
    }

    pub async fn lan_set_wan_source(&self, source: WanSource) -> Result<()> {
        let mode = match source {
            WanSource::Mobile => "PPP".to_string(),
            WanSource::Bridge => "LTE_BRIDGE".to_string(),
            WanSource::Auto => "AUTO".to_string(),
            WanSource::Cable => {
                let cable = self.lan_cable_mode().await?.unwrap_or(CableMode::Dhcp);
                self.send(&RouterSetCableParamBakCommand {
                    cable_mode: cable.as_str().to_string(),
                    ..Default::default()
                })
                .await
                .context("Failed to store cable WAN mode")?;
                cable.as_str().to_string()
            }
        };
        self.send(&RouterSetWanModeCommand {
            opms_wan_mode: mode,
        })
        .await
        .context("Failed to set WAN mode")?;
        Ok(())
    }

    /// Whether the cable mode should be applied now: the web UI only stores it
    /// while the mobile network (`PPP`) is the WAN source.
    async fn lan_cable_active(&self) -> Result<bool> {
        let p: WanModePara = self
            .call(&RouterGetWanModeParaCommand::default())
            .await
            .context("Failed to get WAN mode")?;
        Ok(p.opms_wan_mode.as_deref() != Some("PPP"))
    }

    pub async fn lan_set_cable_dhcp(&self) -> Result<()> {
        let active = self.lan_cable_active().await?;
        self.send(&RouterSetCableParamBakCommand {
            cable_mode: CableMode::Dhcp.as_str().to_string(),
            ..Default::default()
        })
        .await
        .context("Failed to store cable WAN settings")?;
        if active {
            self.send(&RouterSetDhcpModeCommand::default())
                .await
                .context("Failed to set DHCP mode")?;
        }
        Ok(())
    }

    pub async fn lan_set_cable_static(&self, s: &StaticWanInfo) -> Result<()> {
        let field = |v: &Option<String>| v.clone().unwrap_or_default();
        let active = self.lan_cable_active().await?;
        self.send(&RouterSetCableParamBakCommand {
            cable_mode: CableMode::Static.as_str().to_string(),
            ipaddr: Some(field(&s.ipaddr)),
            netmask: Some(field(&s.netmask)),
            gateway: Some(field(&s.gateway)),
            predns: Some(field(&s.predns)),
            stbdns: Some(field(&s.stbdns)),
            ..Default::default()
        })
        .await
        .context("Failed to store cable WAN settings")?;
        if active {
            self.send(&RouterSetStaticModeCommand {
                ipaddr: field(&s.ipaddr),
                netmask: field(&s.netmask),
                gateway: field(&s.gateway),
                predns: field(&s.predns),
                stbdns: field(&s.stbdns),
            })
            .await
            .context("Failed to set static mode")?;
        }
        Ok(())
    }

    pub async fn lan_set_cable_pppoe(&self, creds: &PppoeCredentials) -> Result<()> {
        let active = self.lan_cable_active().await?;
        self.send(&RouterSetCableParamBakCommand {
            cable_mode: CableMode::Pppoe.as_str().to_string(),
            pppoe_user_name: Some(creds.username.clone()),
            pppoe_user_passwd: Some(self.router_encrypt_b64(&creds.password)?),
            ..Default::default()
        })
        .await
        .context("Failed to store cable WAN settings")?;
        if active {
            self.send(&RouterSetPppoeModeCommand {
                username: creds.username.clone(),
                password: self.router_encrypt_b64(&creds.password)?,
            })
            .await
            .context("Failed to set PPPoE mode")?;
        }
        Ok(())
    }

    /// Read the PPPoE credentials from an old router connected to the WAN port.
    /// Waits up to 90 s like the web UI.
    pub async fn lan_pppoe_move(&self) -> Result<PppoeCredentials> {
        self.send(&RouterSetPppoeInfoMoveCommand::default())
            .await
            .context("Failed to start PPPoE credential transfer")?;
        for _ in 0..PPPOE_MOVE_MAX_POLLS {
            tokio::time::sleep(PPPOE_MOVE_POLL).await;
            let p = self.lan_wan_mode_para().await?;
            match p.pppoe_move_info.pppoe_move_status.as_deref() {
                Some("1") => {
                    return Ok(PppoeCredentials {
                        username: p.pppoe_move_info.pppoe_move_username.unwrap_or_default(),
                        password: p.pppoe_move_info.pppoe_move_password.unwrap_or_default(),
                    });
                }
                Some("0") => bail!("router could not obtain PPPoE credentials"),
                _ => {}
            }
        }
        bail!("timed out waiting for PPPoE credentials")
    }

    pub async fn lan_static_leases(&self) -> Result<Vec<StaticLease>> {
        Ok(self
            .router_uci_sections::<StaticLease>("dhcp", "host", None)
            .await?
            .into_iter()
            .map(|(section, mut l)| {
                l.section = section;
                l
            })
            .collect())
    }

    pub async fn lan_add_static_lease(&self, mac: &str, ip: &str) -> Result<()> {
        self.send(&RouterSetMacIpBindCommand::Add {
            mac: mac.to_string(),
            ip: ip.to_string(),
            name: String::new(),
            enable: true,
        })
        .await
        .context("Failed to add static lease")?;
        Ok(())
    }

    pub async fn lan_delete_static_leases(&self, sections: &[String]) -> Result<()> {
        if sections.is_empty() {
            return Ok(());
        }
        self.send(&RouterSetMacIpBindCommand::Delete {
            section_id: sections.to_vec(),
        })
        .await
        .context("Failed to delete static leases")?;
        Ok(())
    }

    /// Whether only devices with a static lease may use the LAN.
    pub async fn lan_mac_ip_binding_enabled(&self) -> Result<bool> {
        let net = self
            .lan_uci_router_network()
            .await
            .context("Failed to get MAC/IP binding")?;
        Ok(net.mac_ip_bond_enable.unwrap_or(false))
    }

    pub async fn lan_set_mac_ip_binding(&self, enabled: bool) -> Result<()> {
        self.send(&RouterSetMacIpBondSwitchCommand {
            mac_ip_bond_enable: enabled,
        })
        .await
        .context("Failed to set MAC/IP binding")?;
        Ok(())
    }
}

/// `(start_id, end_id)` pages of 64, 1-based and inclusive.
fn device_pages(total: i64) -> Vec<(u32, u32)> {
    let total = u32::try_from(total).unwrap_or(0);
    (0..total.div_ceil(DEVICE_PAGE))
        .map(|p| (p * DEVICE_PAGE + 1, p * DEVICE_PAGE + DEVICE_PAGE))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn pages() {
        assert!(device_pages(0).is_empty());
        assert!(device_pages(-1).is_empty());
        assert_eq!(device_pages(1), vec![(1, 64)]);
        assert_eq!(device_pages(64), vec![(1, 64)]);
        assert_eq!(device_pages(65), vec![(1, 64), (65, 128)]);
    }

    #[test]
    fn lease_hours() {
        assert_eq!(dhcp_lease_hours(Some("86400")), 24);
        assert_eq!(dhcp_lease_hours(Some("3600")), 1);
        assert_eq!(dhcp_lease_hours(None), 24);
    }

    #[test]
    fn status() {
        let s: RouterStatus = serde_json::from_value(json!({
            "current_wan_status": "ipv4_ipv6_connected",
            "opms_wan_mode": "PPP",
            "opms_wan_auto_mode": "AUTO_LTE_GATEWAY",
            "mwan_wanlan1_link_state": "port_in",
            "mwan_wanlan1_wan_ipaddr": "10.0.0.2",
            "mwan_wanlan1_linkup_speed": "0",
            "tar_keylog_result": "",
            "tcpdump_running": "",
            "modem_log_running": "",
            "new_field": 1
        }))
        .unwrap();
        assert_eq!(s.opms_wan_mode.as_deref(), Some("PPP"));
        assert_eq!(s.mwan_wanlan1_link_state.as_deref(), Some("port_in"));
        assert_eq!(s.extra["new_field"], 1);

        let s: RouterStatus = serde_json::from_value(json!({
            "current_wan_status": "ipv4_ipv6_connected",
            "opms_wan_mode": "PPP",
            "opms_wan_auto_mode": "AUTO_LTE_GATEWAY"
        }))
        .unwrap();
        assert_eq!(s.opms_wan_auto_mode.as_deref(), Some("AUTO_LTE_GATEWAY"));
    }

    #[test]
    fn counts_and_devices() {
        let n: UserListNum = serde_json::from_value(json!({
            "access_total_num": 1, "lan_num": 1, "wireless_num": 0, "offline_num": 0,
            "guest_num_24g": 0, "guest_num_5g": 0, "guest_num_6g": 0
        }))
        .unwrap();
        assert_eq!(n.access_total_num, Some(1));
        assert_eq!(n.guest_num_6g, Some(0));

        let l: LanAccessList = serde_json::from_value(json!({
            "lan_access_list_info": [{
                "ip_address": "192.168.0.2",
                "mac_address": "AA:BB:CC:DD:EE:FF",
                "hostname": "host",
                "interface_type": "Ethernet",
                "address_source": "DHCP",
                "ipv6_address": "",
                "access_time": "2026-01-01 00:00:00",
                "duration_time": 13745,
                "dhcp_remain_time": 72664,
                "opt125_oui": "",
                "connected_dev": "eth0.1",
                "master": "br-lan",
                "vendor": "",
                "devtype": "",
                "is_setted_pctrl": 0
            }]
        }))
        .unwrap();
        let d = &l.lan_access_list_info[0];
        assert_eq!(d.mac_address.as_deref(), Some("AA:BB:CC:DD:EE:FF"));
        assert_eq!(d.duration_time, Some(13745));
        assert_eq!(d.is_setted_pctrl, Some(false));
        assert_eq!(d.extra["connected_dev"], "eth0.1");

        let w: WirelessAccessList = serde_json::from_value(json!({
            "wireless_access_list_info": [{
                "ip_address": "192.168.0.3", "mac_address": "11:22:33:44:55:66",
                "hostname": "", "interface_type": "5G", "address_source": "static",
                "ipv6_address": "", "access_time": "2022-01-01 03:32:38"
            }]
        }))
        .unwrap();
        assert_eq!(
            w.wireless_access_list_info[0].interface_type.as_deref(),
            Some("5G")
        );

        let o: OfflineList = serde_json::from_value(json!({"offline_list_info": ""})).unwrap();
        assert!(o.offline_list_info.is_empty());
    }

    #[test]
    fn arp_and_hostnames() {
        let t: ArpTable = serde_json::from_value(json!({
            "arptable": [{
                "ip": "192.168.0.2", "hw_type": "0x1", "flags": "0x2",
                "mac": "aa:bb:cc:dd:ee:ff", "mask": "*", "device": "br-lan"
            }]
        }))
        .unwrap();
        assert_eq!(t.arptable[0].device.as_deref(), Some("br-lan"));

        let h: HostnameList = serde_json::from_value(json!({"devices": []})).unwrap();
        assert!(h.devices.is_empty());
    }

    #[test]
    fn wan_mode_para() {
        let p: WanModePara = serde_json::from_value(json!({
            "opms_wan_mode": "PPP",
            "error_code": "",
            "pppoe_wan_mode_info": {
                "username": "", "password": "", "pppoe_vlan_switch": "",
                "pppoe_vlan_id": "", "pppoe_vlan_mode": "", "keepalive": "5 30"
            },
            "static_wan_mode_info": {
                "ipaddr": "0.0.0.0", "netmask": "0.0.0.0", "gateway": "0.0.0.0",
                "predns": "0.0.0.0", "stbdns": "0.0.0.0"
            },
            "pppoe_move_info": {
                "pppoe_move_status": "", "pppoe_move_username": "", "pppoe_move_password": ""
            },
            "bridge_wan_mode_info": {"wan_ippass_device_type": "", "wan_ippass_device_mac": ""}
        }))
        .unwrap();
        assert_eq!(p.opms_wan_mode.as_deref(), Some("PPP"));
        assert_eq!(p.pppoe_wan_mode_info.keepalive.as_deref(), Some("5 30"));
        assert_eq!(p.static_wan_mode_info.gateway.as_deref(), Some("0.0.0.0"));
        assert_eq!(p.pppoe_move_info.pppoe_move_status.as_deref(), Some(""));
    }

    #[test]
    fn uci_section_parsing() {
        let sections: Vec<(String, StaticLease)> = uci_sections(json!({
            "cfg02": {".anonymous": true, ".type": "host", ".name": "cfg02", ".index": 5,
                      "name": "", "mac": "11:22:33:44:55:66", "ip": "192.168.0.6"},
            "cfg01": {".anonymous": true, ".type": "host", ".name": "cfg01", ".index": 4,
                      "name": "", "mac": "AA:BB:CC:DD:EE:FF", "ip": "192.168.0.5"}
        }))
        .unwrap();
        assert_eq!(sections.len(), 2);
        assert_eq!(sections[0].0, "cfg01");
        assert_eq!(sections[0].1.ip.as_deref(), Some("192.168.0.5"));
        assert!(sections[0].1.extra.is_empty());
        assert!(uci_sections::<StaticLease>(json!(null)).unwrap().is_empty());
    }

    #[test]
    fn uci_lan_sections() {
        let d: RouterDhcpConfig = serde_json::from_value(json!({
            "lan_netmask": "255.255.255.0", "ignore": "0", "zte_start": "192.168.0.100",
            "zte_end": "192.168.0.200", "leasetime": "86400"
        }))
        .unwrap();
        assert_eq!(d.ignore.as_deref(), Some("0"));
        let n: RouterNetworkConfig = serde_json::from_value(json!({
            "lan_ipaddr": "192.168.0.1", "mtu": "1500", "mss": "1460",
            "cable_opms_wan_mode": "DHCP", "mac_ip_bond_enable": "0"
        }))
        .unwrap();
        assert_eq!(n.mac_ip_bond_enable, Some(false));
        assert_eq!(
            CableMode::parse(n.cable_opms_wan_mode.as_deref().unwrap()),
            Some(CableMode::Dhcp)
        );
    }
}
