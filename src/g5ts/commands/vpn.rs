//! `zwrt_tunnel`: VPN client (PPTP, L2TP, GRE, IPsec).
//!
//! Passwords are AES-GCM encrypted. `auto_start` is `"1"` / `"0"`.

use serde::Serialize;

use crate::g5ts::serde_util::bool_str01;

#[derive(Serialize, Default, Debug, Clone)]
pub struct TunnelConfigGetCommand {}
ubus_command!(TunnelConfigGetCommand => "zwrt_tunnel.config", "get");

/// `"connect"` or `"disconnect"`.
#[derive(Serialize, Debug, Clone)]
pub struct PptpHandleCommand {
    pub action: &'static str,
}
ubus_command!(PptpHandleCommand => "zwrt_tunnel.pptp", "handle");

/// `"connect"` or `"disconnect"`.
#[derive(Serialize, Debug, Clone)]
pub struct L2tpHandleCommand {
    pub action: &'static str,
}
ubus_command!(L2tpHandleCommand => "zwrt_tunnel.l2tp", "handle");

/// `"connect"` or `"disconnect"`.
#[derive(Serialize, Debug, Clone)]
pub struct GreHandleCommand {
    pub action: &'static str,
}
ubus_command!(GreHandleCommand => "zwrt_tunnel.gre", "handle");

/// `"connect"` or `"disconnect"`.
#[derive(Serialize, Debug, Clone)]
pub struct IpsecHandleCommand {
    pub action: &'static str,
}
ubus_command!(IpsecHandleCommand => "zwrt_tunnel.ipsec", "handle");

#[derive(Serialize, Debug, Clone)]
pub struct PptpConfigSetCommand {
    #[serde(serialize_with = "bool_str01")]
    pub auto_start: bool,
    pub server_address: String,
    pub username: String,
    /// Encrypted.
    pub password: String,
}
ubus_command!(PptpConfigSetCommand => "zwrt_tunnel.pptp.config", "set");

#[derive(Serialize, Debug, Clone)]
pub struct L2tpConfigSetCommand {
    #[serde(serialize_with = "bool_str01")]
    pub auto_start: bool,
    /// LNS address.
    pub server_address: String,
    pub username: String,
    /// Encrypted.
    pub password: String,
    /// Encrypted.
    pub tunnel_password: String,
}
ubus_command!(L2tpConfigSetCommand => "zwrt_tunnel.l2tp.config", "set");

/// GRE tunnel. The tunnel endpoint fields are only sent for level `"3"`.
#[derive(Serialize, Debug, Clone)]
pub struct GreConfigSetCommand {
    #[serde(serialize_with = "bool_str01")]
    pub auto_start: bool,
    /// GRE layer, `"2"` or `"3"`.
    pub level: String,
    pub server_address: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remote: Option<String>,
    /// Remote private network address.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remote_ip: Option<String>,
    /// Remote private network mask.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remote_mask: Option<String>,
}
ubus_command!(GreConfigSetCommand => "zwrt_tunnel.gre.config", "set");

/// IPsec tunnel. The advanced fields are only sent when `show_adv` is set.
#[derive(Serialize, Debug, Clone)]
pub struct IpsecConfigSetCommand {
    #[serde(serialize_with = "bool_str01")]
    pub auto_start: bool,
    pub server_address: String,
    /// Encrypted pre-shared key.
    pub password: String,
    #[serde(serialize_with = "bool_str01")]
    pub show_adv: bool,
    pub remote_address: String,
    pub remote_netmask: String,
    /// SA lifetime.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lifetime: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key_exchange: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cipher_p1: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hash_p1: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dh_p1: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cipher_p2: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hash_p2: Option<String>,
}
ubus_command!(IpsecConfigSetCommand => "zwrt_tunnel.ipsec.config", "set");

#[cfg(test)]
mod tests {
    use super::*;
    use crate::g5ts::commands::UbusCommand;
    use serde_json::json;

    fn check<C: UbusCommand>(cmd: C, module: &str, method: &str, args: serde_json::Value) {
        assert_eq!(cmd.module(), module);
        assert_eq!(cmd.method(), method);
        assert_eq!(serde_json::to_value(&cmd).unwrap(), args);
    }

    #[test]
    fn commands() {
        check(
            TunnelConfigGetCommand {},
            "zwrt_tunnel.config",
            "get",
            json!({}),
        );
        let connect = json!({"action": "connect"});
        let disconnect = json!({"action": "disconnect"});
        check(
            PptpHandleCommand { action: "connect" },
            "zwrt_tunnel.pptp",
            "handle",
            connect.clone(),
        );
        check(
            L2tpHandleCommand { action: "connect" },
            "zwrt_tunnel.l2tp",
            "handle",
            connect.clone(),
        );
        check(
            GreHandleCommand {
                action: "disconnect",
            },
            "zwrt_tunnel.gre",
            "handle",
            disconnect.clone(),
        );
        check(
            IpsecHandleCommand {
                action: "disconnect",
            },
            "zwrt_tunnel.ipsec",
            "handle",
            disconnect,
        );
        check(
            PptpConfigSetCommand {
                auto_start: true,
                server_address: "vpn.example.org".into(),
                username: "user".into(),
                password: "enc".into(),
            },
            "zwrt_tunnel.pptp.config",
            "set",
            json!({"auto_start": "1", "server_address": "vpn.example.org", "username": "user", "password": "enc"}),
        );
        check(
            L2tpConfigSetCommand {
                auto_start: false,
                server_address: "lns".into(),
                username: "user".into(),
                password: "enc".into(),
                tunnel_password: "enc2".into(),
            },
            "zwrt_tunnel.l2tp.config",
            "set",
            json!({"auto_start": "0", "server_address": "lns", "username": "user", "password": "enc", "tunnel_password": "enc2"}),
        );
        check(
            GreConfigSetCommand {
                auto_start: true,
                level: "2".into(),
                server_address: "198.51.100.1".into(),
                host: None,
                remote: None,
                remote_ip: None,
                remote_mask: None,
            },
            "zwrt_tunnel.gre.config",
            "set",
            json!({"auto_start": "1", "level": "2", "server_address": "198.51.100.1"}),
        );
        check(
            GreConfigSetCommand {
                auto_start: true,
                level: "3".into(),
                server_address: "198.51.100.1".into(),
                host: Some("10.0.0.1".into()),
                remote: Some("10.0.0.2".into()),
                remote_ip: Some("192.168.50.0".into()),
                remote_mask: Some("255.255.255.0".into()),
            },
            "zwrt_tunnel.gre.config",
            "set",
            json!({
                "auto_start": "1", "level": "3", "server_address": "198.51.100.1", "host": "10.0.0.1",
                "remote": "10.0.0.2", "remote_ip": "192.168.50.0", "remote_mask": "255.255.255.0"
            }),
        );
        check(
            IpsecConfigSetCommand {
                auto_start: true,
                server_address: "198.51.100.1".into(),
                password: "enc".into(),
                show_adv: false,
                remote_address: "192.168.50.0".into(),
                remote_netmask: "255.255.255.0".into(),
                lifetime: None,
                key_exchange: None,
                cipher_p1: None,
                hash_p1: None,
                dh_p1: None,
                cipher_p2: None,
                hash_p2: None,
            },
            "zwrt_tunnel.ipsec.config",
            "set",
            json!({
                "auto_start": "1", "server_address": "198.51.100.1", "password": "enc", "show_adv": "0",
                "remote_address": "192.168.50.0", "remote_netmask": "255.255.255.0"
            }),
        );
    }
}
