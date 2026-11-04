//! `zwrt_data`: mobile WAN interface and traffic statistics.

use serde::Serialize;

use crate::g5ts::RPC_MODULE_NAME;

#[derive(Serialize, Debug, Clone)]
pub struct GetWwanIfaceCommand {
    pub source_module: &'static str,
    pub cid: i32,
}

impl Default for GetWwanIfaceCommand {
    fn default() -> Self {
        Self {
            source_module: RPC_MODULE_NAME,
            cid: 1,
        }
    }
}
ubus_command!(GetWwanIfaceCommand => "zwrt_data", "get_wwaniface");

#[derive(Serialize, Debug, Clone)]
pub struct SetWwanIfaceCommand {
    pub source_module: &'static str,
    pub cid: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enable: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub connect_mode: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub roam_enable: Option<i32>,
}

impl Default for SetWwanIfaceCommand {
    fn default() -> Self {
        Self {
            source_module: RPC_MODULE_NAME,
            cid: 1,
            enable: None,
            connect_mode: None,
            roam_enable: None,
        }
    }
}
ubus_command!(SetWwanIfaceCommand => "zwrt_data", "set_wwaniface");

/// Traffic statistics.
#[derive(Serialize, Debug, Clone)]
pub struct GetWwandstCommand {
    pub source_module: &'static str,
    pub cid: i32,
    /// The web UI only uses 2 (current month).
    #[serde(rename = "type")]
    pub stats_type: i32,
}

impl Default for GetWwandstCommand {
    fn default() -> Self {
        Self {
            source_module: RPC_MODULE_NAME,
            cid: 1,
            stats_type: 2,
        }
    }
}
ubus_command!(GetWwandstCommand => "zwrt_data", "get_wwandst");

#[derive(Serialize, Debug, Clone)]
pub struct GetWwandstMonthlimitCommand {
    pub source_module: &'static str,
    pub cid: i32,
}

impl Default for GetWwandstMonthlimitCommand {
    fn default() -> Self {
        Self {
            source_module: RPC_MODULE_NAME,
            cid: 1,
        }
    }
}
ubus_command!(GetWwandstMonthlimitCommand => "zwrt_data", "get_wwandst_monthlimit");

/// `type`, `value` and `ratio` are only sent when enabling.
#[derive(Serialize, Debug, Clone)]
pub struct SetWwandstMonthlimitCommand {
    pub source_module: &'static str,
    pub cid: i32,
    pub enable: i32,
    /// 1 = connection time, 2 = data volume.
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    pub limit_type: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    /// Alert threshold in percent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ratio: Option<i32>,
}

impl Default for SetWwandstMonthlimitCommand {
    fn default() -> Self {
        Self {
            source_module: RPC_MODULE_NAME,
            cid: 1,
            enable: 0,
            limit_type: None,
            value: None,
            ratio: None,
        }
    }
}
ubus_command!(SetWwandstMonthlimitCommand => "zwrt_data", "set_wwandst_monthlimit");

#[derive(Serialize, Debug, Clone)]
pub struct GetWwandstCleardayCommand {
    pub source_module: &'static str,
    pub cid: i32,
}

impl Default for GetWwandstCleardayCommand {
    fn default() -> Self {
        Self {
            source_module: RPC_MODULE_NAME,
            cid: 1,
        }
    }
}
ubus_command!(GetWwandstCleardayCommand => "zwrt_data", "get_wwandst_clearday");

#[derive(Serialize, Debug, Clone)]
pub struct SetWwandstCleardayCommand {
    pub source_module: &'static str,
    pub cid: i32,
    pub enable: i32,
    /// Day of month, 1-31.
    pub clearday: i32,
}

impl Default for SetWwandstCleardayCommand {
    fn default() -> Self {
        Self {
            source_module: RPC_MODULE_NAME,
            cid: 1,
            enable: 0,
            clearday: 1,
        }
    }
}
ubus_command!(SetWwandstCleardayCommand => "zwrt_data", "set_wwandst_clearday");

/// Correct the counter of the current month.
#[derive(Serialize, Debug, Clone)]
pub struct SetWwandstCalibmonthCommand {
    pub source_module: &'static str,
    pub cid: i32,
    #[serde(rename = "type")]
    pub calib_type: i32,
    pub value: String,
}
ubus_command!(SetWwandstCalibmonthCommand => "zwrt_data", "set_wwandst_calibmonth");

#[cfg(test)]
mod tests {
    use super::*;
    use crate::g5ts::commands::UbusCommand;
    use serde_json::json;

    fn check<C: UbusCommand>(cmd: C, method: &str, args: serde_json::Value) {
        assert_eq!(cmd.module(), "zwrt_data");
        assert_eq!(cmd.method(), method);
        assert_eq!(serde_json::to_value(&cmd).unwrap(), args);
    }

    #[test]
    fn commands() {
        check(
            GetWwanIfaceCommand::default(),
            "get_wwaniface",
            json!({"source_module": "web", "cid": 1}),
        );
        check(
            SetWwanIfaceCommand {
                connect_mode: Some(1),
                roam_enable: Some(0),
                ..Default::default()
            },
            "set_wwaniface",
            json!({"source_module": "web", "cid": 1, "connect_mode": 1, "roam_enable": 0}),
        );
        check(
            SetWwanIfaceCommand {
                enable: Some(1),
                ..Default::default()
            },
            "set_wwaniface",
            json!({"source_module": "web", "cid": 1, "enable": 1}),
        );
        check(
            GetWwandstCommand::default(),
            "get_wwandst",
            json!({"source_module": "web", "cid": 1, "type": 2}),
        );
        check(
            GetWwandstMonthlimitCommand::default(),
            "get_wwandst_monthlimit",
            json!({"source_module": "web", "cid": 1}),
        );
        check(
            SetWwandstMonthlimitCommand::default(),
            "set_wwandst_monthlimit",
            json!({"source_module": "web", "cid": 1, "enable": 0}),
        );
        check(
            SetWwandstMonthlimitCommand {
                enable: 1,
                limit_type: Some(2),
                value: Some("1000".into()),
                ratio: Some(90),
                ..Default::default()
            },
            "set_wwandst_monthlimit",
            json!({"source_module": "web", "cid": 1, "enable": 1, "type": 2, "value": "1000", "ratio": 90}),
        );
        check(
            GetWwandstCleardayCommand::default(),
            "get_wwandst_clearday",
            json!({"source_module": "web", "cid": 1}),
        );
        check(
            SetWwandstCleardayCommand {
                enable: 1,
                clearday: 15,
                ..Default::default()
            },
            "set_wwandst_clearday",
            json!({"source_module": "web", "cid": 1, "enable": 1, "clearday": 15}),
        );
        check(
            SetWwandstCalibmonthCommand {
                source_module: RPC_MODULE_NAME,
                cid: 1,
                calib_type: 2,
                value: "5".into(),
            },
            "set_wwandst_calibmonth",
            json!({"source_module": "web", "cid": 1, "type": 2, "value": "5"}),
        );
    }
}
