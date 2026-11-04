//! `zwrt_router.api`: LAN, DHCP, WAN mode, connected devices and MAC/IP binding.
//!
//! Firewall, QoS, parental control, DDNS and diagnostics calls of the same
//! object live in their own modules.

use serde::Serialize;
use serde_json::Value;

use crate::g5ts::serde_util::bool_int01;

#[derive(Serialize)]
pub struct SetUpnpCommand {
    pub enable_upnp: i32,
}

ubus_command!(SetUpnpCommand => "zwrt_router.api", "router_set_upnp_switch");

#[derive(Serialize)]
pub struct SetDmzCommand {
    pub dmz_enable: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dmz_ip: Option<String>,
}

ubus_command!(SetDmzCommand => "zwrt_router.api", "router_set_dmz");

#[derive(Serialize, Default)]
pub struct GetRouterStatusCommand {}

ubus_command!(GetRouterStatusCommand => "zwrt_router.api", "router_get_status");

#[derive(Serialize, Default)]
pub struct GetUserListNumCommand {}

ubus_command!(GetUserListNumCommand => "zwrt_router.api", "router_get_user_list_num");

#[derive(Serialize, Default)]
pub struct GetLanAccessListCommand {}

ubus_command!(GetLanAccessListCommand => "zwrt_router.api", "router_lan_access_list");

/// WAN mode and connection state without a session (login page).
#[derive(Serialize, Default, Debug, Clone)]
pub struct RouterGetStatusNoAuthCommand {}
ubus_command!(RouterGetStatusNoAuthCommand => "zwrt_router.api", "router_get_status_no_auth", unauthenticated);

/// IDs are 1-based and inclusive; the web UI asks in pages of 64
/// (`1..=64`, `65..=128`, ...). `start_id: 0` is rejected with ubus code 2.
#[derive(Serialize, Debug, Clone)]
pub struct RouterWirelessAccessListCommand {
    pub start_id: u32,
    pub end_id: u32,
}
ubus_command!(RouterWirelessAccessListCommand => "zwrt_router.api", "router_wireless_access_list");

/// Same paging as [`RouterWirelessAccessListCommand`].
#[derive(Serialize, Debug, Clone)]
pub struct RouterOfflineListCommand {
    pub start_id: u32,
    pub end_id: u32,
}
ubus_command!(RouterOfflineListCommand => "zwrt_router.api", "router_offline_list");

#[derive(Serialize, Debug, Clone)]
pub struct RouterDeleteOfflineByMacCommand {
    pub mac_address: String,
}
ubus_command!(RouterDeleteOfflineByMacCommand => "zwrt_router.api", "router_delete_offline_by_mac");

#[derive(Serialize, Default, Debug, Clone)]
pub struct RouterGetArptableCommand {}
ubus_command!(RouterGetArptableCommand => "zwrt_router.api", "router_get_arptable");

#[derive(Serialize, Default, Debug, Clone)]
pub struct RouterGetModifiedLanHostnameCommand {}
ubus_command!(RouterGetModifiedLanHostnameCommand => "zwrt_router.api", "router_get_modified_lan_hostname");

#[derive(Serialize, Debug, Clone)]
pub struct RouterModifyLanHostnameCommand {
    pub mac: String,
    pub hostname: String,
}
ubus_command!(RouterModifyLanHostnameCommand => "zwrt_router.api", "router_modify_lan_hostname");

/// The DHCP range and lease are only sent while the DHCP server is enabled.
#[derive(Serialize, Debug, Clone)]
pub struct RouterSetLanParaCommand {
    pub ipaddr: String,
    pub netmask: String,
    /// 0 = DHCP server on, 1 = off.
    pub ignore: i32,
    /// First DHCP address.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub zte_start: Option<String>,
    /// Last DHCP address.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub zte_end: Option<String>,
    /// Lease time in seconds, as a string.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub leasetime: Option<String>,
}
ubus_command!(RouterSetLanParaCommand => "zwrt_router.api", "router_set_lan_para");

/// Bytes.
#[derive(Serialize, Debug, Clone)]
pub struct RouterSetWanMtuCommand {
    pub mtu: u32,
    pub mss: u32,
}
ubus_command!(RouterSetWanMtuCommand => "zwrt_router.api", "router_set_wan_mtu");

#[derive(Serialize, Default, Debug, Clone)]
pub struct RouterSetDhcpModeCommand {}
ubus_command!(RouterSetDhcpModeCommand => "zwrt_router.api", "router_set_dhcp_mode");

#[derive(Serialize, Debug, Clone)]
pub struct RouterSetStaticModeCommand {
    pub ipaddr: String,
    pub netmask: String,
    pub gateway: String,
    /// Primary DNS.
    pub predns: String,
    /// Secondary DNS.
    pub stbdns: String,
}
ubus_command!(RouterSetStaticModeCommand => "zwrt_router.api", "router_set_static_mode");

#[derive(Serialize, Debug, Clone)]
pub struct RouterSetPppoeModeCommand {
    pub username: String,
    /// Base64 of the password, then encrypted.
    pub password: String,
}
ubus_command!(RouterSetPppoeModeCommand => "zwrt_router.api", "router_set_pppoe_mode");

/// Start reading PPPoE credentials from an old router on the WAN port.
/// Progress is in `pppoe_move_info.pppoe_move_status` of `router_get_wan_mode_para`.
#[derive(Serialize, Default, Debug, Clone)]
pub struct RouterSetPppoeInfoMoveCommand {}
ubus_command!(RouterSetPppoeInfoMoveCommand => "zwrt_router.api", "router_set_pppoe_info_move");

/// Sent before every cable mode change.
#[derive(Serialize, Debug, Clone, Default)]
pub struct RouterSetCableParamBakCommand {
    /// `"DHCP"`, `"STATIC"` or `"PPPOE"`.
    pub cable_mode: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pppoe_user_name: Option<String>,
    /// Base64 of the password, then encrypted.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pppoe_user_passwd: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ipaddr: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub netmask: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gateway: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub predns: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stbdns: Option<String>,
}
ubus_command!(RouterSetCableParamBakCommand => "zwrt_router.api", "router_set_cable_param_bak");

#[derive(Serialize, Default, Debug, Clone)]
pub struct RouterGetWanModeParaCommand {}
ubus_command!(RouterGetWanModeParaCommand => "zwrt_router.api", "router_get_wan_mode_para");

#[derive(Serialize, Debug, Clone)]
pub struct RouterSetWanModeCommand {
    /// `"PPP"` (mobile), `"LTE_BRIDGE"`, `"AUTO"`, or the cable mode
    /// `"DHCP"` / `"STATIC"` / `"PPPOE"`.
    pub opms_wan_mode: String,
}
ubus_command!(RouterSetWanModeCommand => "zwrt_router.api", "router_set_wan_mode");

/// DHCP static leases (UCI `dhcp` sections of type `host`).
#[derive(Serialize, Debug, Clone)]
#[serde(tag = "action", rename_all = "lowercase")]
pub enum RouterSetMacIpBindCommand {
    Add {
        mac: String,
        ip: String,
        /// Always empty in the web UI.
        name: String,
        #[serde(serialize_with = "bool_int01")]
        enable: bool,
    },
    Delete {
        section_id: Vec<String>,
    },
}
ubus_command!(RouterSetMacIpBindCommand => "zwrt_router.api", "router_set_mac_ip_bind");

#[derive(Serialize, Debug, Clone)]
pub struct RouterSetMacIpBondSwitchCommand {
    #[serde(serialize_with = "bool_int01")]
    pub mac_ip_bond_enable: bool,
}
ubus_command!(RouterSetMacIpBondSwitchCommand => "zwrt_router.api", "router_set_mac_ip_bond_switch");

/// `uci get` of all sections of one type, optionally filtered by option values.
/// The response `values` maps section names to their options.
#[derive(Serialize, Debug, Clone)]
pub struct RouterUciGetTypeCommand {
    pub config: String,
    #[serde(rename = "type")]
    pub section_type: String,
    #[serde(rename = "match", skip_serializing_if = "Option::is_none")]
    pub filter: Option<Value>,
}
ubus_command!(RouterUciGetTypeCommand => "uci", "get");

#[cfg(test)]
mod tests {
    use super::*;
    use crate::g5ts::commands::UbusCommand;
    use serde_json::json;

    fn check<C: UbusCommand>(cmd: C, method: &str, expected: Value) {
        assert_eq!(cmd.module(), "zwrt_router.api");
        assert_eq!(cmd.method(), method);
        assert_eq!(serde_json::to_value(&cmd).unwrap(), expected);
    }

    #[test]
    fn router_client_commands() {
        check(
            SetUpnpCommand { enable_upnp: 1 },
            "router_set_upnp_switch",
            json!({"enable_upnp": 1}),
        );
        check(
            SetDmzCommand {
                dmz_enable: 1,
                dmz_ip: Some("192.168.0.9".into()),
            },
            "router_set_dmz",
            json!({"dmz_enable": 1, "dmz_ip": "192.168.0.9"}),
        );
        check(
            SetDmzCommand {
                dmz_enable: 0,
                dmz_ip: None,
            },
            "router_set_dmz",
            json!({"dmz_enable": 0}),
        );
        check(GetRouterStatusCommand {}, "router_get_status", json!({}));
        check(
            GetUserListNumCommand {},
            "router_get_user_list_num",
            json!({}),
        );
        check(
            GetLanAccessListCommand {},
            "router_lan_access_list",
            json!({}),
        );
    }

    #[test]
    fn device_commands() {
        let cmd = RouterGetStatusNoAuthCommand {};
        assert!(!cmd.authenticated());
        check(cmd, "router_get_status_no_auth", json!({}));
        check(
            RouterWirelessAccessListCommand {
                start_id: 1,
                end_id: 64,
            },
            "router_wireless_access_list",
            json!({"start_id": 1, "end_id": 64}),
        );
        check(
            RouterOfflineListCommand {
                start_id: 65,
                end_id: 128,
            },
            "router_offline_list",
            json!({"start_id": 65, "end_id": 128}),
        );
        check(
            RouterDeleteOfflineByMacCommand {
                mac_address: "AA:BB:CC:DD:EE:FF".into(),
            },
            "router_delete_offline_by_mac",
            json!({"mac_address": "AA:BB:CC:DD:EE:FF"}),
        );
        check(
            RouterGetArptableCommand {},
            "router_get_arptable",
            json!({}),
        );
        check(
            RouterGetModifiedLanHostnameCommand {},
            "router_get_modified_lan_hostname",
            json!({}),
        );
        check(
            RouterModifyLanHostnameCommand {
                mac: "AA:BB:CC:DD:EE:FF".into(),
                hostname: "pc".into(),
            },
            "router_modify_lan_hostname",
            json!({"mac": "AA:BB:CC:DD:EE:FF", "hostname": "pc"}),
        );
    }

    #[test]
    fn lan_commands() {
        check(
            RouterSetLanParaCommand {
                ipaddr: "192.168.0.1".into(),
                netmask: "255.255.255.0".into(),
                ignore: 0,
                zte_start: Some("192.168.0.100".into()),
                zte_end: Some("192.168.0.200".into()),
                leasetime: Some("86400".into()),
            },
            "router_set_lan_para",
            json!({
                "ipaddr": "192.168.0.1", "netmask": "255.255.255.0", "ignore": 0,
                "zte_start": "192.168.0.100", "zte_end": "192.168.0.200", "leasetime": "86400"
            }),
        );
        check(
            RouterSetLanParaCommand {
                ipaddr: "192.168.0.1".into(),
                netmask: "255.255.255.0".into(),
                ignore: 1,
                zte_start: None,
                zte_end: None,
                leasetime: None,
            },
            "router_set_lan_para",
            json!({"ipaddr": "192.168.0.1", "netmask": "255.255.255.0", "ignore": 1}),
        );
        check(
            RouterSetWanMtuCommand {
                mtu: 1500,
                mss: 1460,
            },
            "router_set_wan_mtu",
            json!({"mtu": 1500, "mss": 1460}),
        );
        check(
            RouterSetMacIpBindCommand::Add {
                mac: "AA:BB:CC:DD:EE:FF".into(),
                ip: "192.168.0.5".into(),
                name: String::new(),
                enable: true,
            },
            "router_set_mac_ip_bind",
            json!({"action": "add", "mac": "AA:BB:CC:DD:EE:FF", "ip": "192.168.0.5", "name": "", "enable": 1}),
        );
        check(
            RouterSetMacIpBindCommand::Delete {
                section_id: vec!["cfg01".into()],
            },
            "router_set_mac_ip_bind",
            json!({"action": "delete", "section_id": ["cfg01"]}),
        );
        check(
            RouterSetMacIpBondSwitchCommand {
                mac_ip_bond_enable: true,
            },
            "router_set_mac_ip_bond_switch",
            json!({"mac_ip_bond_enable": 1}),
        );
    }

    #[test]
    fn wan_commands() {
        check(
            RouterSetDhcpModeCommand {},
            "router_set_dhcp_mode",
            json!({}),
        );
        check(
            RouterSetStaticModeCommand {
                ipaddr: "10.0.0.2".into(),
                netmask: "255.255.255.0".into(),
                gateway: "10.0.0.1".into(),
                predns: "1.1.1.1".into(),
                stbdns: "8.8.8.8".into(),
            },
            "router_set_static_mode",
            json!({
                "ipaddr": "10.0.0.2", "netmask": "255.255.255.0", "gateway": "10.0.0.1",
                "predns": "1.1.1.1", "stbdns": "8.8.8.8"
            }),
        );
        check(
            RouterSetPppoeModeCommand {
                username: "user".into(),
                password: "enc".into(),
            },
            "router_set_pppoe_mode",
            json!({"username": "user", "password": "enc"}),
        );
        check(
            RouterSetPppoeInfoMoveCommand {},
            "router_set_pppoe_info_move",
            json!({}),
        );
        check(
            RouterSetCableParamBakCommand {
                cable_mode: "DHCP".into(),
                ..Default::default()
            },
            "router_set_cable_param_bak",
            json!({"cable_mode": "DHCP"}),
        );
        check(
            RouterSetCableParamBakCommand {
                cable_mode: "PPPOE".into(),
                pppoe_user_name: Some("user".into()),
                pppoe_user_passwd: Some("enc".into()),
                ..Default::default()
            },
            "router_set_cable_param_bak",
            json!({"cable_mode": "PPPOE", "pppoe_user_name": "user", "pppoe_user_passwd": "enc"}),
        );
        check(
            RouterGetWanModeParaCommand {},
            "router_get_wan_mode_para",
            json!({}),
        );
        check(
            RouterSetWanModeCommand {
                opms_wan_mode: "LTE_BRIDGE".into(),
            },
            "router_set_wan_mode",
            json!({"opms_wan_mode": "LTE_BRIDGE"}),
        );
    }

    #[test]
    fn uci_get_type() {
        let cmd = RouterUciGetTypeCommand {
            config: "firewall".into(),
            section_type: "redirect".into(),
            filter: Some(json!({"src": "portforward"})),
        };
        assert_eq!(cmd.module(), "uci");
        assert_eq!(cmd.method(), "get");
        assert_eq!(
            serde_json::to_value(&cmd).unwrap(),
            json!({"config": "firewall", "type": "redirect", "match": {"src": "portforward"}})
        );
        let cmd = RouterUciGetTypeCommand {
            config: "dhcp".into(),
            section_type: "host".into(),
            filter: None,
        };
        assert_eq!(
            serde_json::to_value(&cmd).unwrap(),
            json!({"config": "dhcp", "type": "host"})
        );
    }
}
