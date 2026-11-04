//! `zwrt_router.api` QoS calls.
//!
//! No page of the web UI uses them; the field names come from the web UI's
//! simulated `router_get_qos` response.

use serde::Serialize;

#[derive(Serialize, Default, Debug, Clone)]
pub struct RouterGetQosCommand {}
ubus_command!(RouterGetQosCommand => "zwrt_router.api", "router_get_qos");

/// The web UI forwards its argument unchanged; only `Some` fields are sent.
#[derive(Serialize, Default, Debug, Clone)]
pub struct RouterSetQosCommand {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub upload_total_limit_rate: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub upload_total_limit_unit: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub download_total_limit_rate: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub download_total_limit_unit: Option<String>,
    /// `"1"` = smart QoS on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub qos_smart_switch: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub qos_smart_pri_type: Option<String>,
}
ubus_command!(RouterSetQosCommand => "zwrt_router.api", "router_set_qos");

#[cfg(test)]
mod tests {
    use super::*;
    use crate::g5ts::commands::UbusCommand;
    use serde_json::json;

    #[test]
    fn commands() {
        let cmd = RouterGetQosCommand {};
        assert_eq!(cmd.module(), "zwrt_router.api");
        assert_eq!(cmd.method(), "router_get_qos");
        assert_eq!(serde_json::to_value(&cmd).unwrap(), json!({}));

        let cmd = RouterSetQosCommand {
            upload_total_limit_rate: Some("100".into()),
            upload_total_limit_unit: Some("4".into()),
            qos_smart_switch: Some("1".into()),
            ..Default::default()
        };
        assert_eq!(cmd.module(), "zwrt_router.api");
        assert_eq!(cmd.method(), "router_set_qos");
        assert_eq!(
            serde_json::to_value(&cmd).unwrap(),
            json!({"upload_total_limit_rate": "100", "upload_total_limit_unit": "4", "qos_smart_switch": "1"})
        );
    }
}
