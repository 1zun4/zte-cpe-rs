//! Quality of service (`router_get_qos` / `router_set_qos`).
//!
//! No page of the web UI uses these calls and the G5TS returned no data for
//! `router_get_qos`; the fields come from the web UI's simulated response.

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::g5ts::G5tsClient;
use crate::g5ts::commands::{RouterGetQosCommand, RouterSetQosCommand};
use crate::g5ts::serde_util::opt_string;

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct QosSettings {
    #[serde(default, deserialize_with = "opt_string")]
    pub upload_total_limit_rate: Option<String>,
    /// Unit code of the upload limit (meaning not documented in the web UI).
    #[serde(default, deserialize_with = "opt_string")]
    pub upload_total_limit_unit: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub download_total_limit_rate: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub download_total_limit_unit: Option<String>,
    /// `"1"` = smart QoS on.
    #[serde(default, deserialize_with = "opt_string")]
    pub qos_smart_switch: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub qos_smart_pri_type: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl G5tsClient {
    /// Empty if the firmware has none.
    pub async fn qos_settings(&self) -> Result<QosSettings> {
        self.call(&RouterGetQosCommand::default())
            .await
            .context("Failed to get QoS settings")
    }

    /// Send the `Some` fields of `settings`.
    pub async fn qos_set_settings(&self, settings: &QosSettings) -> Result<()> {
        self.send(&RouterSetQosCommand {
            upload_total_limit_rate: settings.upload_total_limit_rate.clone(),
            upload_total_limit_unit: settings.upload_total_limit_unit.clone(),
            download_total_limit_rate: settings.download_total_limit_rate.clone(),
            download_total_limit_unit: settings.download_total_limit_unit.clone(),
            qos_smart_switch: settings.qos_smart_switch.clone(),
            qos_smart_pri_type: settings.qos_smart_pri_type.clone(),
        })
        .await
        .context("Failed to set QoS settings")?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parse() {
        let q: QosSettings = serde_json::from_value(json!({
            "upload_total_limit_rate": "100", "upload_total_limit_unit": "4",
            "download_total_limit_rate": 100, "download_total_limit_unit": "4",
            "qos_smart_switch": "1", "qos_smart_pri_type": "2"
        }))
        .unwrap();
        assert_eq!(q.download_total_limit_rate.as_deref(), Some("100"));
        let q: QosSettings = serde_json::from_value(json!({})).unwrap();
        assert!(q.qos_smart_switch.is_none());
    }
}
