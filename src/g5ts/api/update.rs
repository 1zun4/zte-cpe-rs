//! Firmware updates (FOTA) through `zwrt_zte_dm`, including mesh-wide updates.
//!
//! Check/download progress is reported in the router status (`dm_*` fields), not here.

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::g5ts::G5tsClient;
use crate::g5ts::commands::{
    ClearUpdateResultCommand, DmBroadcastCheckNewVersionCommand, DmBroadcastConfirmDownloadCommand,
    DmBroadcastRefreshDeviceinfoCommand, DmCancelDownloadCommand, DmCheckNewVersionCommand,
    DmConfirmDownloadCommand, DmSetUpdateModeCommand, GetUpdateResultCommand,
};
use crate::g5ts::serde_util::{opt_bool, opt_i64, opt_string};

/// Result of `zwrt_fota_res.api.get_update_result`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct UpdateResult {
    /// 0 = success, 1 = failed, anything else = no result.
    #[serde(deserialize_with = "opt_i64")]
    pub result: Option<i64>,
    #[serde(deserialize_with = "opt_i64")]
    pub errorcode: Option<i64>,
    #[serde(deserialize_with = "opt_string")]
    pub reserved: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// UCI `zwrt_zte_dm.dm_update`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct DmUpdateConfig {
    /// Automatic update checks.
    #[serde(deserialize_with = "opt_bool")]
    pub dm_update_mode: Option<bool>,
    /// Allow updates while roaming.
    #[serde(deserialize_with = "opt_bool")]
    pub dm_update_roam_permission: Option<bool>,
    #[serde(deserialize_with = "opt_string")]
    pub dm_update_successful_time: Option<String>,
    /// `type,mac,name,current_version,new_version,status[,time]`
    #[serde(deserialize_with = "opt_string")]
    pub master_device_information: Option<String>,
    #[serde(deserialize_with = "opt_string")]
    pub slaver_device_information_1: Option<String>,
    #[serde(deserialize_with = "opt_string")]
    pub slaver_device_information_2: Option<String>,
    #[serde(deserialize_with = "opt_string")]
    pub slaver_device_information_3: Option<String>,
    #[serde(deserialize_with = "opt_string")]
    pub slaver_device_information_4: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MeshNodeVersion {
    /// `"master"` or `"Slaver"`.
    pub node_type: String,
    pub mac_address: String,
    pub device_name: String,
    pub current_version: String,
    /// Version string or a status word such as `"no_new_software"`.
    pub new_version: Option<String>,
    /// e.g. `"version_has_new_optional_software"`, `"downloading"`, `"version_checking"`.
    pub status: Option<String>,
}

impl DmUpdateConfig {
    pub fn mesh_nodes(&self) -> Vec<MeshNodeVersion> {
        [
            &self.master_device_information,
            &self.slaver_device_information_1,
            &self.slaver_device_information_2,
            &self.slaver_device_information_3,
            &self.slaver_device_information_4,
        ]
        .into_iter()
        .flatten()
        .filter_map(|s| parse_node_version(s))
        .collect()
    }
}

fn parse_node_version(s: &str) -> Option<MeshNodeVersion> {
    let d: Vec<&str> = s.split(',').collect();
    if d.len() < 4 {
        return None;
    }
    let field = |i: usize| d.get(i).map(|v| v.trim().to_string());
    Some(MeshNodeVersion {
        node_type: d[0].to_string(),
        mac_address: d[1].to_string(),
        device_name: d[2].to_string(),
        current_version: d[3].to_string(),
        new_version: field(4),
        status: field(5),
    })
}

impl G5tsClient {
    pub async fn check_new_version(&self) -> Result<()> {
        self.send(&DmCheckNewVersionCommand::default())
            .await
            .context("Failed to start update check")?;
        Ok(())
    }

    pub async fn check_new_version_all_nodes(&self) -> Result<()> {
        self.send(&DmBroadcastCheckNewVersionCommand::default())
            .await
            .context("Failed to start mesh update check")?;
        Ok(())
    }

    /// Download and install the offered firmware.
    pub async fn confirm_update_download(&self) -> Result<()> {
        self.send(&DmConfirmDownloadCommand::default())
            .await
            .context("Failed to confirm update download")?;
        Ok(())
    }

    /// Download and install updates on every mesh node.
    pub async fn confirm_update_download_all_nodes(&self) -> Result<()> {
        self.send(&DmBroadcastConfirmDownloadCommand::default())
            .await
            .context("Failed to confirm mesh update download")?;
        Ok(())
    }

    pub async fn cancel_update_download(&self) -> Result<()> {
        self.send(&DmCancelDownloadCommand::default())
            .await
            .context("Failed to cancel update download")?;
        Ok(())
    }

    pub async fn refresh_mesh_version_info(&self) -> Result<()> {
        self.send(&DmBroadcastRefreshDeviceinfoCommand::default())
            .await
            .context("Failed to refresh mesh version info")?;
        Ok(())
    }

    /// `roaming = None` leaves the roaming permission unchanged.
    pub async fn set_update_mode(&self, auto_check: bool, roaming: Option<bool>) -> Result<()> {
        self.send(&DmSetUpdateModeCommand {
            dm_update_mode: auto_check,
            dm_update_roam_permission: roaming,
        })
        .await
        .context("Failed to set update mode")?;
        Ok(())
    }

    pub async fn update_config(&self) -> Result<DmUpdateConfig> {
        self.uci_section("zwrt_zte_dm", "dm_update")
            .await
            .context("Failed to read update settings")
    }

    pub async fn update_result(&self) -> Result<UpdateResult> {
        self.call(&GetUpdateResultCommand::default())
            .await
            .context("Failed to get update result")
    }

    pub async fn clear_update_result(&self) -> Result<()> {
        self.send(&ClearUpdateResultCommand::default())
            .await
            .context("Failed to clear update result")?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parse_update_result() {
        let r: UpdateResult =
            serde_json::from_value(json!({"result": 2, "errorcode": -1, "reserved": ""})).unwrap();
        assert_eq!(r.result, Some(2));
        assert_eq!(r.errorcode, Some(-1));
    }

    #[test]
    fn parse_dm_update() {
        let cfg: DmUpdateConfig = serde_json::from_value(json!({
            "dm_update_mode": "0",
            "dm_update_roam_permission": "1",
            "master_device_information": "master,00:11:22:33:44:55,MODEL,V1.0.0B01,version_number_abnormal,version_has_new_optional_software,2014-09-02 11:34:36",
            "slaver_device_information_1": "Slaver,00:11:22:33:44:66,MODEL,V0.0.0B06,no_new_software,version_idle",
            "slaver_device_information_2": "",
            "slaver_device_information_3": "short,entry"
        }))
        .unwrap();
        assert_eq!(cfg.dm_update_mode, Some(false));
        assert_eq!(cfg.dm_update_roam_permission, Some(true));
        let nodes = cfg.mesh_nodes();
        assert_eq!(nodes.len(), 2);
        assert_eq!(nodes[0].node_type, "master");
        assert_eq!(
            nodes[0].status.as_deref(),
            Some("version_has_new_optional_software")
        );
        assert_eq!(nodes[1].new_version.as_deref(), Some("no_new_software"));
    }
}
