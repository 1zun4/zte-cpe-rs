//! `zwrt_zte_dm` (FOTA check/download, mesh-wide variants), `zwrt_upd.api` and `zwrt_fota_res.api`.

use serde::Serialize;

use crate::g5ts::RPC_MODULE_NAME;
use crate::g5ts::serde_util::{bool_str01, opt_bool_str01};

/// Progress shows up in the router status.
#[derive(Serialize, Default, Debug, Clone)]
pub struct DmCheckNewVersionCommand {}
ubus_command!(DmCheckNewVersionCommand => "zwrt_zte_dm", "check_new_version");

#[derive(Serialize, Default, Debug, Clone)]
pub struct DmBroadcastCheckNewVersionCommand {}
ubus_command!(DmBroadcastCheckNewVersionCommand => "zwrt_zte_dm", "broadcast_check_new_version");

/// Downloads and installs the offered update.
#[derive(Serialize, Default, Debug, Clone)]
pub struct DmConfirmDownloadCommand {}
ubus_command!(DmConfirmDownloadCommand => "zwrt_zte_dm", "confirm_download");

#[derive(Serialize, Default, Debug, Clone)]
pub struct DmBroadcastConfirmDownloadCommand {}
ubus_command!(DmBroadcastConfirmDownloadCommand => "zwrt_zte_dm", "broadcast_confirm_download");

/// Decline or postpone the offered update.
#[derive(Serialize, Default, Debug, Clone)]
pub struct DmCancelDownloadCommand {}
ubus_command!(DmCancelDownloadCommand => "zwrt_zte_dm", "cancel_download");

/// Refresh the version info of mesh nodes in UCI `zwrt_zte_dm.dm_update`.
#[derive(Serialize, Default, Debug, Clone)]
pub struct DmBroadcastRefreshDeviceinfoCommand {}
ubus_command!(DmBroadcastRefreshDeviceinfoCommand => "zwrt_zte_dm", "broadcast_refresh_deviceinfo");

/// Automatic update checks and whether updates may download while roaming.
#[derive(Serialize, Debug, Clone)]
pub struct DmSetUpdateModeCommand {
    #[serde(serialize_with = "bool_str01")]
    pub dm_update_mode: bool,
    #[serde(
        serialize_with = "opt_bool_str01",
        skip_serializing_if = "Option::is_none"
    )]
    pub dm_update_roam_permission: Option<bool>,
}
ubus_command!(DmSetUpdateModeCommand => "zwrt_zte_dm", "set_update_mode");

#[derive(Serialize, Debug, Clone)]
pub struct ClearUpdateResultCommand {
    #[serde(rename = "moduleName")]
    pub module_name: &'static str,
}

impl Default for ClearUpdateResultCommand {
    fn default() -> Self {
        Self {
            module_name: RPC_MODULE_NAME,
        }
    }
}
ubus_command!(ClearUpdateResultCommand => "zwrt_upd.api", "clear_update_result");

/// `result`: 0 = success, 1 = failed, else none.
#[derive(Serialize, Debug, Clone)]
pub struct GetUpdateResultCommand {
    #[serde(rename = "moduleName")]
    pub module_name: &'static str,
}

impl Default for GetUpdateResultCommand {
    fn default() -> Self {
        Self {
            module_name: RPC_MODULE_NAME,
        }
    }
}
ubus_command!(GetUpdateResultCommand => "zwrt_fota_res.api", "get_update_result");

#[cfg(test)]
mod tests {
    use super::*;
    use crate::g5ts::commands::UbusCommand;
    use serde_json::json;

    fn check<C: UbusCommand>(cmd: &C, module: &str, method: &str, args: serde_json::Value) {
        assert_eq!(cmd.module(), module);
        assert_eq!(cmd.method(), method);
        assert_eq!(serde_json::to_value(cmd).unwrap(), args);
    }

    #[test]
    fn dm_commands() {
        let dm = "zwrt_zte_dm";
        check(
            &DmCheckNewVersionCommand::default(),
            dm,
            "check_new_version",
            json!({}),
        );
        check(
            &DmBroadcastCheckNewVersionCommand::default(),
            dm,
            "broadcast_check_new_version",
            json!({}),
        );
        check(
            &DmConfirmDownloadCommand::default(),
            dm,
            "confirm_download",
            json!({}),
        );
        check(
            &DmBroadcastConfirmDownloadCommand::default(),
            dm,
            "broadcast_confirm_download",
            json!({}),
        );
        check(
            &DmCancelDownloadCommand::default(),
            dm,
            "cancel_download",
            json!({}),
        );
        check(
            &DmBroadcastRefreshDeviceinfoCommand::default(),
            dm,
            "broadcast_refresh_deviceinfo",
            json!({}),
        );
        check(
            &DmSetUpdateModeCommand {
                dm_update_mode: true,
                dm_update_roam_permission: Some(false),
            },
            dm,
            "set_update_mode",
            json!({"dm_update_mode": "1", "dm_update_roam_permission": "0"}),
        );
        check(
            &DmSetUpdateModeCommand {
                dm_update_mode: false,
                dm_update_roam_permission: None,
            },
            dm,
            "set_update_mode",
            json!({"dm_update_mode": "0"}),
        );
    }

    #[test]
    fn result_commands() {
        check(
            &ClearUpdateResultCommand::default(),
            "zwrt_upd.api",
            "clear_update_result",
            json!({"moduleName": "web"}),
        );
        check(
            &GetUpdateResultCommand::default(),
            "zwrt_fota_res.api",
            "get_update_result",
            json!({"moduleName": "web"}),
        );
    }
}
