//! `zwrt_mc.device.manager`: reboot, power off, factory reset, config backup
//! and device settings.

use serde::Serialize;
use serde_json::{Map, Value};

use crate::g5ts::RPC_MODULE_NAME;

#[derive(Serialize, Debug, Clone)]
pub struct RebootCommand {
    #[serde(rename = "moduleName")]
    pub module_name: &'static str,
}

impl Default for RebootCommand {
    fn default() -> Self {
        Self {
            module_name: RPC_MODULE_NAME,
        }
    }
}
ubus_command!(RebootCommand => "zwrt_mc.device.manager", "device_reboot");

#[derive(Serialize, Debug, Clone)]
pub struct DevicePoweroffCommand {
    #[serde(rename = "moduleName")]
    pub module_name: &'static str,
}

impl Default for DevicePoweroffCommand {
    fn default() -> Self {
        Self {
            module_name: RPC_MODULE_NAME,
        }
    }
}
ubus_command!(DevicePoweroffCommand => "zwrt_mc.device.manager", "device_poweroff");

#[derive(Serialize, Debug, Clone)]
pub struct DeviceResetCommand {
    #[serde(rename = "moduleName")]
    pub module_name: &'static str,
    /// Always 0 in the web UI.
    #[serde(rename = "resetFlag")]
    pub reset_flag: i32,
}

impl Default for DeviceResetCommand {
    fn default() -> Self {
        Self {
            module_name: RPC_MODULE_NAME,
            reset_flag: 0,
        }
    }
}
ubus_command!(DeviceResetCommand => "zwrt_mc.device.manager", "device_reset");

/// Download at `/backup/back_parameter` afterwards.
#[derive(Serialize, Debug, Clone)]
pub struct DeviceBackupProcCommand {
    #[serde(rename = "procType")]
    pub proc_type: &'static str,
}

impl Default for DeviceBackupProcCommand {
    fn default() -> Self {
        Self {
            proc_type: RPC_MODULE_NAME,
        }
    }
}
ubus_command!(DeviceBackupProcCommand => "zwrt_mc.device.manager", "device_backup_proc");

/// Applies a backup uploaded to `/cgi-bin/cgi-upload`. Reboots the router.
#[derive(Serialize, Debug, Clone)]
pub struct DeviceRestoreProcCommand {
    #[serde(rename = "procType")]
    pub proc_type: &'static str,
}

impl Default for DeviceRestoreProcCommand {
    fn default() -> Self {
        Self {
            proc_type: RPC_MODULE_NAME,
        }
    }
}
ubus_command!(DeviceRestoreProcCommand => "zwrt_mc.device.manager", "device_restore_proc");

/// The web UI only reads `hightemp_datalimit_status`.
#[derive(Serialize, Debug, Clone)]
pub struct DeviceManagerGetInfoCommand {
    #[serde(rename = "deviceInfoList")]
    pub device_info_list: Vec<String>,
}
ubus_command!(DeviceManagerGetInfoCommand => "zwrt_mc.device.manager", "get_device_info");

/// Used for fast boot and the reboot schedule.
#[derive(Serialize, Debug, Clone)]
pub struct DeviceManagerSetInfoCommand {
    #[serde(rename = "deviceInfoList")]
    pub device_info_list: Map<String, Value>,
}
ubus_command!(DeviceManagerSetInfoCommand => "zwrt_mc.device.manager", "set_device_info");

#[cfg(test)]
mod tests {
    use super::*;
    use crate::g5ts::commands::UbusCommand;
    use serde_json::json;

    fn check<C: UbusCommand>(cmd: C, method: &str, args: Value) {
        assert_eq!(cmd.module(), "zwrt_mc.device.manager");
        assert_eq!(cmd.method(), method);
        assert_eq!(serde_json::to_value(&cmd).unwrap(), args);
    }

    #[test]
    fn commands() {
        check(
            RebootCommand::default(),
            "device_reboot",
            json!({"moduleName": "web"}),
        );
        check(
            DevicePoweroffCommand::default(),
            "device_poweroff",
            json!({"moduleName": "web"}),
        );
        check(
            DeviceResetCommand::default(),
            "device_reset",
            json!({"moduleName": "web", "resetFlag": 0}),
        );
        check(
            DeviceBackupProcCommand::default(),
            "device_backup_proc",
            json!({"procType": "web"}),
        );
        check(
            DeviceRestoreProcCommand::default(),
            "device_restore_proc",
            json!({"procType": "web"}),
        );
        check(
            DeviceManagerGetInfoCommand {
                device_info_list: vec!["hightemp_datalimit_status".into()],
            },
            "get_device_info",
            json!({"deviceInfoList": ["hightemp_datalimit_status"]}),
        );
        let mut list = Map::new();
        list.insert("quicken_power_on".into(), json!("1"));
        check(
            DeviceManagerSetInfoCommand {
                device_info_list: list,
            },
            "set_device_info",
            json!({"deviceInfoList": {"quicken_power_on": "1"}}),
        );
    }
}
