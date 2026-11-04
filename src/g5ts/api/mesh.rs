//! Mesh node control and night mode (LEDs off) schedules.

use anyhow::{Context, Result, anyhow, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::g5ts::G5tsClient;
use crate::g5ts::commands::{
    GetLedMeshSettingsCommand, GetNightmodeStateCommand, LedMeshChangeAgentNightmodeCommand,
    MeshRebootCommand, MeshResetCommand, SetNightmodeStateCommand,
};
use crate::g5ts::serde_util::{lenient_vec, opt_bool, opt_i64, opt_string};

/// Night mode schedule of this device (`get_nightmode_state`).
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct NightModeState {
    #[serde(rename = "switch", default, deserialize_with = "opt_bool")]
    pub enabled: Option<bool>,
    /// `H:MM`, hours not zero-padded.
    #[serde(default, deserialize_with = "opt_string")]
    pub starttime: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub endtime: Option<String>,
    /// Night mode is active right now.
    #[serde(default, deserialize_with = "opt_bool")]
    pub is_nightmode: Option<bool>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Night mode settings of the mesh agents (`get_led_mesh_settings`).
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct LedMeshSettings {
    #[serde(default, deserialize_with = "opt_i64")]
    pub mesh_count: Option<i64>,
    #[serde(default, deserialize_with = "lenient_vec")]
    pub mesh_info_list: Vec<MeshNodeNightMode>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct MeshNodeNightMode {
    #[serde(default, deserialize_with = "opt_string")]
    pub mac_address: Option<String>,
    #[serde(default, deserialize_with = "opt_bool")]
    pub nightmode_switch: Option<bool>,
    #[serde(default, deserialize_with = "opt_string")]
    pub nightmode_start_time: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub nightmode_end_time: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub device_name: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum MeshNodeType {
    /// Controller (this router).
    Cap,
    /// Range extender / agent.
    Re,
}

impl MeshNodeType {
    pub fn as_str(self) -> &'static str {
        match self {
            MeshNodeType::Cap => "cap",
            MeshNodeType::Re => "re",
        }
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct MeshNodeNightModeSettings {
    pub node_type: MeshNodeType,
    pub mac_address: String,
    pub enabled: bool,
    /// `HH:MM`
    pub start: String,
    /// `HH:MM`
    pub end: String,
    pub device_name: String,
}

/// Normalize `H:MM` / `HH:MM` to zero-padded `HH:MM` like the web UI.
pub fn normalize_hhmm(time: &str) -> Result<String> {
    let (h, m) = time
        .split_once(':')
        .ok_or_else(|| anyhow!("invalid time {time:?}, expected HH:MM"))?;
    let h: u32 = h
        .trim()
        .parse()
        .with_context(|| format!("invalid hour in {time:?}"))?;
    let m: u32 = m
        .trim()
        .parse()
        .with_context(|| format!("invalid minute in {time:?}"))?;
    if h > 23 || m > 59 {
        bail!("invalid time {time:?}, expected HH:MM");
    }
    Ok(format!("{h:02}:{m:02}"))
}

fn agent_info(s: &MeshNodeNightModeSettings) -> Result<String> {
    if [&s.mac_address, &s.device_name]
        .iter()
        .any(|v| v.contains([',', ';']))
    {
        bail!("MAC address and device name must not contain ',' or ';'");
    }
    Ok(format!(
        "{},{},{},{},{},{};",
        s.node_type.as_str(),
        s.mac_address,
        if s.enabled { "1" } else { "0" },
        normalize_hhmm(&s.start)?,
        normalize_hhmm(&s.end)?,
        s.device_name
    ))
}

impl G5tsClient {
    pub async fn mesh_reboot_node(&self, mac: &str) -> Result<()> {
        self.send(&MeshRebootCommand {
            target_addr: mac.to_string(),
        })
        .await
        .context("Failed to reboot mesh node")?;
        Ok(())
    }

    /// Remove a mesh node from the network and reset it.
    pub async fn mesh_remove_node(&self, mac: &str) -> Result<()> {
        self.send(&MeshResetCommand {
            is_test: false,
            target_addr: mac.to_string(),
        })
        .await
        .context("Failed to remove mesh node")?;
        Ok(())
    }

    pub async fn night_mode(&self) -> Result<NightModeState> {
        self.call(&GetNightmodeStateCommand {})
            .await
            .context("Failed to get night mode state")
    }

    /// `start` and `end` (`HH:MM`) are required when enabling.
    pub async fn set_night_mode(
        &self,
        enabled: bool,
        start: Option<&str>,
        end: Option<&str>,
    ) -> Result<()> {
        let (starttime, endtime) = if enabled {
            let start = start.ok_or_else(|| anyhow!("start time required to enable night mode"))?;
            let end = end.ok_or_else(|| anyhow!("end time required to enable night mode"))?;
            (Some(normalize_hhmm(start)?), Some(normalize_hhmm(end)?))
        } else {
            (None, None)
        };
        self.send(&SetNightmodeStateCommand {
            enabled,
            starttime,
            endtime,
        })
        .await
        .context("Failed to set night mode")?;
        Ok(())
    }

    pub async fn led_mesh_settings(&self) -> Result<LedMeshSettings> {
        self.call(&GetLedMeshSettingsCommand {})
            .await
            .context("Failed to get mesh LED settings")
    }

    pub async fn set_mesh_node_night_mode(
        &self,
        settings: &MeshNodeNightModeSettings,
    ) -> Result<()> {
        self.send(&LedMeshChangeAgentNightmodeCommand {
            agent_info: agent_info(settings)?,
        })
        .await
        .context("Failed to set mesh node night mode")?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parse_nightmode_state() {
        let s: NightModeState = serde_json::from_value(json!({
            "switch": "0", "starttime": "22:00", "endtime": "7:00", "is_nightmode": "0"
        }))
        .unwrap();
        assert_eq!(s.enabled, Some(false));
        assert_eq!(s.endtime.as_deref(), Some("7:00"));
        assert_eq!(s.is_nightmode, Some(false));
    }

    #[test]
    fn parse_led_mesh_settings() {
        let s: LedMeshSettings =
            serde_json::from_value(json!({"mesh_count": "0", "mesh_info_list": []})).unwrap();
        assert_eq!(s.mesh_count, Some(0));
        assert!(s.mesh_info_list.is_empty());

        let s: LedMeshSettings = serde_json::from_value(json!({
            "mesh_count": "1",
            "mesh_info_list": [{
                "mac_address": "AA:BB:CC:DD:EE:FF", "nightmode_switch": "1",
                "nightmode_start_time": "22:00", "nightmode_end_time": "07:00", "device_name": "node"
            }]
        }))
        .unwrap();
        assert_eq!(s.mesh_info_list[0].nightmode_switch, Some(true));
    }

    #[test]
    fn agent_info_format() {
        let s = MeshNodeNightModeSettings {
            node_type: MeshNodeType::Re,
            mac_address: "AA:BB:CC:DD:EE:FF".into(),
            enabled: true,
            start: "22:0".into(),
            end: "7:00".into(),
            device_name: "node".into(),
        };
        assert_eq!(
            agent_info(&s).unwrap(),
            "re,AA:BB:CC:DD:EE:FF,1,22:00,07:00,node;"
        );
        assert!(normalize_hhmm("24:00").is_err());
        assert!(normalize_hhmm("x").is_err());
    }
}
