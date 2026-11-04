use super::GoformCommand;
use serde::Serialize;

#[derive(Serialize, Default)]
pub enum WiFiCoverage {
    #[serde(rename = "short_mode")]
    Short,
    #[serde(rename = "medium_mode")]
    Medium,
    #[default]
    #[serde(rename = "long_mode")]
    Long,
}

#[derive(Serialize, Default)]
pub struct WiFiCoverageCommand {
    #[serde(rename = "WiFiCoverage")]
    pub wifi_coverage: WiFiCoverage,
}

impl GoformCommand for WiFiCoverageCommand {
    fn goform_id(&self) -> &'static str {
        "setWiFiCoverage"
    }

    fn authenticated(&self) -> bool {
        true
    }
}
