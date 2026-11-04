//! TR-069 (`zwrt_tr069.api`), sleep schedule (`zwrt_sleep.parameter`), thermal policy
//! (`zwrt_bsp.thermal`), apps (`zwrt_appmanage`), sales registration and usage statistics.

use serde::Serialize;

use crate::g5ts::RPC_MODULE_NAME;
use crate::g5ts::serde_util::{bool_int01, bool_str01};

/// Passwords in the response are encrypted.
#[derive(Serialize, Debug, Clone)]
pub struct GetAcsinfoCommand {
    #[serde(rename = "moduleName")]
    pub module_name: &'static str,
}

impl Default for GetAcsinfoCommand {
    fn default() -> Self {
        Self {
            module_name: RPC_MODULE_NAME,
        }
    }
}
ubus_command!(GetAcsinfoCommand => "zwrt_tr069.api", "get_acsinfo");

#[derive(Serialize, Debug, Clone)]
pub struct AcsinfoChangeCommand {
    #[serde(rename = "moduleName")]
    pub module_name: &'static str,
    #[serde(rename = "EnableCWMP", serialize_with = "bool_int01")]
    pub enable_cwmp: bool,
    #[serde(rename = "ServerURL")]
    pub server_url: String,
    #[serde(rename = "ServerUsername")]
    pub server_username: String,
    /// Encrypted.
    #[serde(rename = "ServerPassword")]
    pub server_password: String,
    #[serde(rename = "ConnectionRequestUname")]
    pub connection_request_username: String,
    /// Encrypted.
    #[serde(rename = "ConnectionRequestPassword")]
    pub connection_request_password: String,
    #[serde(rename = "ConnectionRequestPort")]
    pub connection_request_port: u32,
    #[serde(rename = "PeriodicInformEnable", serialize_with = "bool_int01")]
    pub periodic_inform_enable: bool,
    /// Seconds. Only sent when periodic inform is on.
    #[serde(
        rename = "PeriodicInformInterval",
        skip_serializing_if = "Option::is_none"
    )]
    pub periodic_inform_interval: Option<u64>,
}
ubus_command!(AcsinfoChangeCommand => "zwrt_tr069.api", "acsinfo_change");

#[derive(Serialize, Default, Debug, Clone)]
pub struct SleepParameterGetCommand {}
ubus_command!(SleepParameterGetCommand => "zwrt_sleep.parameter", "get");

#[derive(Serialize, Debug, Clone)]
pub struct SleepSwitchArgs {
    #[serde(serialize_with = "bool_str01")]
    pub wakeup: bool,
    #[serde(serialize_with = "bool_str01")]
    pub sleep: bool,
}

/// Times as `HH:MM`.
#[derive(Serialize, Debug, Clone)]
pub struct SleepTimeArgs {
    pub wakeup: String,
    pub sleep: String,
}

/// The web UI sets both switches to the same value and only sends `time` when
/// enabling.
#[derive(Serialize, Debug, Clone)]
pub struct SleepParameterSetCommand {
    pub switch: SleepSwitchArgs,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub time: Option<SleepTimeArgs>,
}
ubus_command!(SleepParameterSetCommand => "zwrt_sleep.parameter", "set");

/// `current_policy`: 0 = thermal control off.
#[derive(Serialize, Default, Debug, Clone)]
pub struct ThermalGetPolicyCommand {}
ubus_command!(ThermalGetPolicyCommand => "zwrt_bsp.thermal", "get_policy");

#[derive(Serialize, Debug, Clone)]
pub struct ThermalSetPolicyCommand {
    /// Always 19 in the web UI.
    pub name: i32,
    #[serde(serialize_with = "bool_int01")]
    pub action: bool,
}

impl ThermalSetPolicyCommand {
    pub fn new(enabled: bool) -> Self {
        Self {
            name: 19,
            action: enabled,
        }
    }
}
ubus_command!(ThermalSetPolicyCommand => "zwrt_bsp.thermal", "set_policy");

#[derive(Serialize, Debug, Clone)]
pub struct AppInstallCommand {
    /// The web UI always installs `"plugin.ipk"`.
    pub file: String,
}

impl Default for AppInstallCommand {
    fn default() -> Self {
        Self {
            file: "plugin.ipk".to_string(),
        }
    }
}
ubus_command!(AppInstallCommand => "zwrt_appmanage", "install");

#[derive(Serialize, Default, Debug, Clone)]
pub struct AppListInstalledCommand {}
ubus_command!(AppListInstalledCommand => "zwrt_appmanage", "list_installed");

#[derive(Serialize, Debug, Clone)]
pub struct AppRemoveCommand {
    pub file: String,
}
ubus_command!(AppRemoveCommand => "zwrt_appmanage", "remove");

#[derive(Serialize, Debug, Clone)]
pub struct SalesregChangeCommand {
    #[serde(rename = "moduleName")]
    pub module_name: &'static str,
    #[serde(serialize_with = "bool_int01")]
    pub enable: bool,
}
ubus_command!(SalesregChangeCommand => "zwrt_salesreg.api", "salesreg_change");

/// Usage statistics (user experience improvement program).
#[derive(Serialize, Debug, Clone)]
pub struct UserImprovCommand {
    #[serde(serialize_with = "bool_int01")]
    pub enable: bool,
}
ubus_command!(UserImprovCommand => "zwrt_tr098db.api", "user_improv");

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
    fn tr069_commands() {
        check(
            &GetAcsinfoCommand::default(),
            "zwrt_tr069.api",
            "get_acsinfo",
            json!({"moduleName": "web"}),
        );
        check(
            &AcsinfoChangeCommand {
                module_name: RPC_MODULE_NAME,
                enable_cwmp: true,
                server_url: "http://acs".into(),
                server_username: "cpe".into(),
                server_password: "enc1".into(),
                connection_request_username: "req".into(),
                connection_request_password: "enc2".into(),
                connection_request_port: 7547,
                periodic_inform_enable: true,
                periodic_inform_interval: Some(86400),
            },
            "zwrt_tr069.api",
            "acsinfo_change",
            json!({"moduleName": "web", "EnableCWMP": 1, "ServerURL": "http://acs",
                   "ServerUsername": "cpe", "ServerPassword": "enc1",
                   "ConnectionRequestUname": "req", "ConnectionRequestPassword": "enc2",
                   "ConnectionRequestPort": 7547, "PeriodicInformEnable": 1,
                   "PeriodicInformInterval": 86400}),
        );
    }

    #[test]
    fn sleep_commands() {
        check(
            &SleepParameterGetCommand::default(),
            "zwrt_sleep.parameter",
            "get",
            json!({}),
        );
        check(
            &SleepParameterSetCommand {
                switch: SleepSwitchArgs {
                    wakeup: true,
                    sleep: true,
                },
                time: Some(SleepTimeArgs {
                    wakeup: "06:00".into(),
                    sleep: "22:30".into(),
                }),
            },
            "zwrt_sleep.parameter",
            "set",
            json!({"switch": {"wakeup": "1", "sleep": "1"}, "time": {"wakeup": "06:00", "sleep": "22:30"}}),
        );
        check(
            &SleepParameterSetCommand {
                switch: SleepSwitchArgs {
                    wakeup: false,
                    sleep: false,
                },
                time: None,
            },
            "zwrt_sleep.parameter",
            "set",
            json!({"switch": {"wakeup": "0", "sleep": "0"}}),
        );
    }

    #[test]
    fn misc_commands() {
        check(
            &ThermalGetPolicyCommand::default(),
            "zwrt_bsp.thermal",
            "get_policy",
            json!({}),
        );
        check(
            &ThermalSetPolicyCommand::new(false),
            "zwrt_bsp.thermal",
            "set_policy",
            json!({"name": 19, "action": 0}),
        );
        check(
            &AppInstallCommand::default(),
            "zwrt_appmanage",
            "install",
            json!({"file": "plugin.ipk"}),
        );
        check(
            &AppListInstalledCommand::default(),
            "zwrt_appmanage",
            "list_installed",
            json!({}),
        );
        check(
            &AppRemoveCommand {
                file: "x.ipk".into(),
            },
            "zwrt_appmanage",
            "remove",
            json!({"file": "x.ipk"}),
        );
        check(
            &SalesregChangeCommand {
                module_name: RPC_MODULE_NAME,
                enable: true,
            },
            "zwrt_salesreg.api",
            "salesreg_change",
            json!({"moduleName": "web", "enable": 1}),
        );
        check(
            &UserImprovCommand { enable: false },
            "zwrt_tr098db.api",
            "user_improv",
            json!({"enable": 0}),
        );
    }
}
