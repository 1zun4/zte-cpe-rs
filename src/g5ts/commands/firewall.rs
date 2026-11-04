//! `zwrt_router.api` firewall calls: port forwarding and mapping, MAC/IP/port
//! filter, URL filter, NAT, ALG, remote access and Wi-Fi isolation.
//!
//! DMZ and UPnP use [`SetDmzCommand`](super::SetDmzCommand) and
//! [`SetUpnpCommand`](super::SetUpnpCommand). Rule lists are read from UCI.

use serde::Serialize;

use crate::g5ts::serde_util::bool_int01;

/// UCI `firewall` redirects with `src=portforward`.
#[derive(Serialize, Debug, Clone)]
#[serde(tag = "action", rename_all = "lowercase")]
pub enum RouterSetPortforwardCommand {
    Add {
        dest_ip: String,
        /// `start-end`
        src_dport: String,
        /// Space separated: `"tcp udp"`, `"tcp"` or `"udp"`.
        proto: String,
        comment: String,
        #[serde(serialize_with = "bool_int01")]
        enabled: bool,
    },
    Delete {
        section_id: Vec<String>,
    },
}
ubus_command!(RouterSetPortforwardCommand => "zwrt_router.api", "router_set_portforward");

#[derive(Serialize, Debug, Clone)]
pub struct RouterSetPortforwardSwitchCommand {
    #[serde(serialize_with = "bool_int01")]
    pub portforward_enable: bool,
}
ubus_command!(RouterSetPortforwardSwitchCommand => "zwrt_router.api", "router_set_portforward_switch");

/// UCI `firewall` redirects with `src=portmapping`.
#[derive(Serialize, Debug, Clone)]
#[serde(tag = "action", rename_all = "lowercase")]
pub enum RouterSetPortmappingCommand {
    Add {
        /// `port-port` (the web UI maps single ports).
        src_dport: String,
        /// `port-port`
        dest_port: String,
        dest_ip: String,
        /// Space separated: `"tcp udp"`, `"tcp"` or `"udp"`.
        proto: String,
        comment: String,
        #[serde(serialize_with = "bool_int01")]
        enabled: bool,
    },
    Delete {
        section_id: Vec<String>,
    },
}
ubus_command!(RouterSetPortmappingCommand => "zwrt_router.api", "router_set_portmapping");

#[derive(Serialize, Debug, Clone)]
pub struct RouterSetPortmappingSwitchCommand {
    #[serde(serialize_with = "bool_int01")]
    pub portmapping_enable: bool,
}
ubus_command!(RouterSetPortmappingSwitchCommand => "zwrt_router.api", "router_set_portmapping_switch");

/// UCI `firewall` rules with `zte_type=zte_macipport_filter`.
#[derive(Serialize, Debug, Clone)]
#[serde(tag = "action", rename_all = "lowercase")]
#[allow(clippy::large_enum_variant)]
pub enum RouterSetMacipportFilterCommand {
    Add {
        comment: String,
        /// `"all"`, `"tcp"`, `"udp"` or `"icmp"`.
        proto: String,
        /// `start-end`; not sent for `all` and `icmp`.
        #[serde(skip_serializing_if = "Option::is_none")]
        src_port: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        dest_port: Option<String>,
        /// Always `"lan"`.
        src: String,
        /// Always `"wan"`.
        dest: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        src_ip: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        dest_ip: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        src_mac: Option<String>,
        /// `"ACCEPT"` or `"DROP"`.
        target: String,
        /// `"ipv4"` or `"ipv6"`.
        family: String,
        #[serde(serialize_with = "bool_int01")]
        enabled: bool,
    },
    Delete {
        section_id: Vec<String>,
    },
}
ubus_command!(RouterSetMacipportFilterCommand => "zwrt_router.api", "router_set_macipport_filter");

#[derive(Serialize, Debug, Clone)]
pub struct RouterSetMacipportFilterSwitchCommand {
    #[serde(serialize_with = "bool_int01")]
    pub macipport_filter_enable: bool,
    /// Policy for traffic no rule matches: `"ACCEPT"` or `"DROP"`.
    pub default_firewall_policy: String,
}
ubus_command!(RouterSetMacipportFilterSwitchCommand => "zwrt_router.api", "router_set_macipport_filter_switch");

/// UCI `zwrt_router` sections of type `domain_filter`.
#[derive(Serialize, Debug, Clone)]
#[serde(tag = "action", rename_all = "lowercase")]
pub enum RouterSetDomainFilterCommand {
    Add {
        #[serde(serialize_with = "bool_int01")]
        enable: bool,
        /// Always `"DROP"` in the web UI.
        target: String,
        fqdn: String,
    },
    Delete {
        section_id: Vec<String>,
    },
}
ubus_command!(RouterSetDomainFilterCommand => "zwrt_router.api", "router_set_domain_filter");

#[derive(Serialize, Debug, Clone)]
pub struct RouterSetNatSwitchCommand {
    #[serde(serialize_with = "bool_int01")]
    pub enable: bool,
}
ubus_command!(RouterSetNatSwitchCommand => "zwrt_router.api", "router_set_nat_switch");

/// SIP ALG only.
#[derive(Serialize, Debug, Clone)]
pub struct RouterSetAlgSwitchCommand {
    #[serde(serialize_with = "bool_int01")]
    pub alg_sip_enable: bool,
}
ubus_command!(RouterSetAlgSwitchCommand => "zwrt_router.api", "router_set_alg_switch");

/// Web UI access and ping from the WAN side.
#[derive(Serialize, Debug, Clone)]
pub struct RouterSetRemoteAclCommand {
    /// Always `false` outside the web UI's RPC test mode.
    #[serde(rename = "isTest")]
    pub is_test: bool,
    #[serde(serialize_with = "bool_int01")]
    pub remote_web_access_enable: bool,
    #[serde(serialize_with = "bool_int01")]
    pub wan_ping_enable: bool,
}
ubus_command!(RouterSetRemoteAclCommand => "zwrt_router.api", "router_set_remote_acl");

#[derive(Serialize, Default, Debug, Clone)]
pub struct RouterGetWifiIsolateCommand {}
ubus_command!(RouterGetWifiIsolateCommand => "zwrt_router.api", "router_get_wifi_isolate");

#[derive(Serialize, Debug, Clone)]
pub struct RouterSetWifiIsolateCommand {
    /// 1 = guest Wi-Fi clients cannot reach the LAN.
    #[serde(serialize_with = "bool_int01")]
    pub guest_access_restrict_enable: bool,
}
ubus_command!(RouterSetWifiIsolateCommand => "zwrt_router.api", "router_set_wifi_isolate");

#[cfg(test)]
mod tests {
    use super::*;
    use crate::g5ts::commands::UbusCommand;
    use serde_json::{Value, json};

    fn check<C: UbusCommand>(cmd: C, method: &str, expected: Value) {
        assert_eq!(cmd.module(), "zwrt_router.api");
        assert_eq!(cmd.method(), method);
        assert_eq!(serde_json::to_value(&cmd).unwrap(), expected);
    }

    #[test]
    fn port_forward_and_mapping() {
        check(
            RouterSetPortforwardCommand::Add {
                dest_ip: "192.168.0.5".into(),
                src_dport: "80-81".into(),
                proto: "tcp udp".into(),
                comment: "web".into(),
                enabled: true,
            },
            "router_set_portforward",
            json!({
                "action": "add", "dest_ip": "192.168.0.5", "src_dport": "80-81",
                "proto": "tcp udp", "comment": "web", "enabled": 1
            }),
        );
        check(
            RouterSetPortforwardCommand::Delete {
                section_id: vec!["cfg1".into(), "cfg2".into()],
            },
            "router_set_portforward",
            json!({"action": "delete", "section_id": ["cfg1", "cfg2"]}),
        );
        check(
            RouterSetPortforwardSwitchCommand {
                portforward_enable: true,
            },
            "router_set_portforward_switch",
            json!({"portforward_enable": 1}),
        );
        check(
            RouterSetPortmappingCommand::Add {
                src_dport: "8080-8080".into(),
                dest_port: "80-80".into(),
                dest_ip: "192.168.0.5".into(),
                proto: "tcp".into(),
                comment: "".into(),
                enabled: true,
            },
            "router_set_portmapping",
            json!({
                "action": "add", "src_dport": "8080-8080", "dest_port": "80-80",
                "dest_ip": "192.168.0.5", "proto": "tcp", "comment": "", "enabled": 1
            }),
        );
        check(
            RouterSetPortmappingCommand::Delete {
                section_id: vec!["cfg1".into()],
            },
            "router_set_portmapping",
            json!({"action": "delete", "section_id": ["cfg1"]}),
        );
        check(
            RouterSetPortmappingSwitchCommand {
                portmapping_enable: false,
            },
            "router_set_portmapping_switch",
            json!({"portmapping_enable": 0}),
        );
    }

    #[test]
    fn filters() {
        check(
            RouterSetMacipportFilterCommand::Add {
                comment: "c".into(),
                proto: "tcp".into(),
                src_port: Some("1-65535".into()),
                dest_port: Some("443-443".into()),
                src: "lan".into(),
                dest: "wan".into(),
                src_ip: None,
                dest_ip: Some("1.2.3.4".into()),
                src_mac: None,
                target: "DROP".into(),
                family: "ipv4".into(),
                enabled: true,
            },
            "router_set_macipport_filter",
            json!({
                "action": "add", "comment": "c", "proto": "tcp", "src_port": "1-65535",
                "dest_port": "443-443", "src": "lan", "dest": "wan", "dest_ip": "1.2.3.4",
                "target": "DROP", "family": "ipv4", "enabled": 1
            }),
        );
        check(
            RouterSetMacipportFilterCommand::Delete {
                section_id: vec!["cfg1".into()],
            },
            "router_set_macipport_filter",
            json!({"action": "delete", "section_id": ["cfg1"]}),
        );
        check(
            RouterSetMacipportFilterSwitchCommand {
                macipport_filter_enable: true,
                default_firewall_policy: "ACCEPT".into(),
            },
            "router_set_macipport_filter_switch",
            json!({"macipport_filter_enable": 1, "default_firewall_policy": "ACCEPT"}),
        );
        check(
            RouterSetDomainFilterCommand::Add {
                enable: true,
                target: "DROP".into(),
                fqdn: "example.com".into(),
            },
            "router_set_domain_filter",
            json!({"action": "add", "enable": 1, "target": "DROP", "fqdn": "example.com"}),
        );
        check(
            RouterSetDomainFilterCommand::Delete {
                section_id: vec!["cfg1".into()],
            },
            "router_set_domain_filter",
            json!({"action": "delete", "section_id": ["cfg1"]}),
        );
    }

    #[test]
    fn switches() {
        check(
            RouterSetNatSwitchCommand { enable: true },
            "router_set_nat_switch",
            json!({"enable": 1}),
        );
        check(
            RouterSetAlgSwitchCommand {
                alg_sip_enable: false,
            },
            "router_set_alg_switch",
            json!({"alg_sip_enable": 0}),
        );
        check(
            RouterSetRemoteAclCommand {
                is_test: false,
                remote_web_access_enable: false,
                wan_ping_enable: true,
            },
            "router_set_remote_acl",
            json!({"isTest": false, "remote_web_access_enable": 0, "wan_ping_enable": 1}),
        );
        check(
            RouterGetWifiIsolateCommand {},
            "router_get_wifi_isolate",
            json!({}),
        );
        check(
            RouterSetWifiIsolateCommand {
                guest_access_restrict_enable: true,
            },
            "router_set_wifi_isolate",
            json!({"guest_access_restrict_enable": 1}),
        );
    }
}
