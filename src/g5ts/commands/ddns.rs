//! `zwrt_router.api` dynamic DNS.

use serde::Serialize;

use crate::g5ts::serde_util::bool_int01;

#[derive(Serialize, Default, Debug, Clone)]
pub struct RouterGetDdnsCommand {}
ubus_command!(RouterGetDdnsCommand => "zwrt_router.api", "router_get_ddns");

/// When disabling, the web UI only sends `enable: 0`.
#[derive(Serialize, Debug, Clone, Default)]
pub struct RouterSetDdnsCommand {
    #[serde(serialize_with = "bool_int01")]
    pub enable: bool,
    /// Base64 of the account name, then encrypted. The key is misspelled on the wire.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accout: Option<String>,
    /// Base64 of the password, then encrypted.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub password: Option<String>,
    /// `"auto"` or `"manual"`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mode: Option<String>,
    /// Provider, e.g. `"dyndns.org"`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub service: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub domain: Option<String>,
    /// Only sent for `freedns.afraid.org`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hash: Option<String>,
}
ubus_command!(RouterSetDdnsCommand => "zwrt_router.api", "router_set_ddns");

#[cfg(test)]
mod tests {
    use super::*;
    use crate::g5ts::commands::UbusCommand;
    use serde_json::json;

    #[test]
    fn commands() {
        let cmd = RouterGetDdnsCommand {};
        assert_eq!(cmd.module(), "zwrt_router.api");
        assert_eq!(cmd.method(), "router_get_ddns");
        assert_eq!(serde_json::to_value(&cmd).unwrap(), json!({}));

        let cmd = RouterSetDdnsCommand::default();
        assert_eq!(cmd.module(), "zwrt_router.api");
        assert_eq!(cmd.method(), "router_set_ddns");
        assert_eq!(serde_json::to_value(&cmd).unwrap(), json!({"enable": 0}));

        let cmd = RouterSetDdnsCommand {
            enable: true,
            accout: Some("enc-a".into()),
            password: Some("enc-p".into()),
            mode: Some("auto".into()),
            service: Some("freedns.afraid.org".into()),
            domain: Some("x.example.org".into()),
            hash: Some("h".into()),
        };
        assert_eq!(
            serde_json::to_value(&cmd).unwrap(),
            json!({
                "enable": 1, "accout": "enc-a", "password": "enc-p", "mode": "auto",
                "service": "freedns.afraid.org", "domain": "x.example.org", "hash": "h"
            })
        );
    }
}
