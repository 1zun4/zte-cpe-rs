//! `zwrt_router.api` diagnostics: ping, traceroute, system and key logs,
//! watchdog, modem log and packet capture.

use serde::Serialize;

use crate::g5ts::serde_util::bool_int01;

/// Output is served at `log/PingMessages`.
#[derive(Serialize, Debug, Clone)]
pub struct RouterSetPingDiagnoseCommand {
    /// Host name or IP; empty when clearing.
    pub ping_target: String,
    /// `"check"` = start, `"clear"` = delete the log.
    pub ping_action: String,
}
ubus_command!(RouterSetPingDiagnoseCommand => "zwrt_router.api", "router_set_ping_diagnose");

/// Output is served at `log/TracerouteMessages`.
#[derive(Serialize, Debug, Clone)]
pub struct RouterSetTracerouteDiagnoseCommand {
    pub traceroute_target: String,
    /// `"check"` = start, `"clear"` = delete the log.
    pub traceroute_action: String,
}
ubus_command!(RouterSetTracerouteDiagnoseCommand => "zwrt_router.api", "router_set_traceroute_diagnose");

/// Key log control. Despite the name the web UI uses it only for actions,
/// sending exactly one field.
#[derive(Serialize, Default, Debug, Clone)]
pub struct RouterGetSyslogCommand {
    /// Write the key log of this type to `log/keylog/keylog.type`:
    /// `"all"`, `"user"`, `"system"` or `"security"`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub keylog_type: Option<String>,
    /// `"tar"`: pack the key logs; poll `tar_keylog_result` of `router_get_status`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tar_keylog: Option<String>,
    /// `"clear"`: delete the key logs.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clear_filter_keylog: Option<String>,
}
ubus_command!(RouterGetSyslogCommand => "zwrt_router.api", "router_get_syslog");

#[derive(Serialize, Debug, Clone)]
pub struct RouterSetSyslogCommand {
    /// `"1"` emergency, `"4"` error, `"5"` warning, `"6"` notice.
    pub syslog_level: String,
}
ubus_command!(RouterSetSyslogCommand => "zwrt_router.api", "router_set_syslog");

/// Parameters are only sent when enabling.
#[derive(Serialize, Debug, Clone, Default)]
pub struct RouterSetWatchdogCommand {
    #[serde(serialize_with = "bool_int01")]
    pub enable: bool,
    /// Host to ping.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// Failed pings before reboot.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ping_times: Option<u32>,
    /// Interval between checks.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub time_gap: Option<u32>,
}
ubus_command!(RouterSetWatchdogCommand => "zwrt_router.api", "router_set_watchdog");

/// 1 = start, 0 = stop. State: `modem_log_running` of `router_get_status`.
#[derive(Serialize, Debug, Clone)]
pub struct RouterWebuiCatchModemlogCommand {
    pub action: i32,
}
ubus_command!(RouterWebuiCatchModemlogCommand => "zwrt_router.api", "router_webui_catch_modemlog");

/// 1 = start, 0 = stop. State: `tcpdump_running` of `router_get_status`.
#[derive(Serialize, Debug, Clone, Default)]
pub struct RouterWebuiCatchTcpdumpCommand {
    pub action: i32,
    /// `"lan"`, `"wan_internet"` or `"any"`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ifname: Option<String>,
    /// Capture size limit, 128 to 1500 in the web UI.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<u32>,
}
ubus_command!(RouterWebuiCatchTcpdumpCommand => "zwrt_router.api", "router_webui_catch_tcpdump");

/// Unlock the tracing tools with a license key.
/// Response: `result` (1 = valid) and `expire_time` (`YYYY-MM-DD hh:mm:ss`).
#[derive(Serialize, Debug, Clone)]
pub struct RouterWebuiCatchlogCheckKeyCommand {
    pub keyvalue: String,
}
ubus_command!(RouterWebuiCatchlogCheckKeyCommand => "zwrt_router.api", "router_webui_catchlog_check_key");

#[derive(Serialize, Debug, Clone)]
pub struct RouterAfterSalesSaveLogCommand {
    #[serde(serialize_with = "bool_int01")]
    pub enable: bool,
}
ubus_command!(RouterAfterSalesSaveLogCommand => "zwrt_router.api", "router_after_sales_save_log");

#[cfg(test)]
mod tests {
    use super::*;
    use crate::g5ts::commands::UbusCommand;
    use serde_json::{Value, json};

    fn check<C: UbusCommand>(cmd: C, method: &str, expected: Value) {
        assert_eq!(cmd.module(), "zwrt_router.api");
        assert_eq!(cmd.method(), method);
        assert_eq!(serde_json::to_value(&cmd).unwrap(), expected);
    }

    #[test]
    fn ping_and_traceroute() {
        check(
            RouterSetPingDiagnoseCommand {
                ping_target: "example.com".into(),
                ping_action: "check".into(),
            },
            "router_set_ping_diagnose",
            json!({"ping_target": "example.com", "ping_action": "check"}),
        );
        check(
            RouterSetTracerouteDiagnoseCommand {
                traceroute_target: "".into(),
                traceroute_action: "clear".into(),
            },
            "router_set_traceroute_diagnose",
            json!({"traceroute_target": "", "traceroute_action": "clear"}),
        );
    }

    #[test]
    fn logs() {
        check(
            RouterGetSyslogCommand {
                keylog_type: Some("all".into()),
                ..Default::default()
            },
            "router_get_syslog",
            json!({"keylog_type": "all"}),
        );
        check(
            RouterGetSyslogCommand {
                tar_keylog: Some("tar".into()),
                ..Default::default()
            },
            "router_get_syslog",
            json!({"tar_keylog": "tar"}),
        );
        check(
            RouterGetSyslogCommand {
                clear_filter_keylog: Some("clear".into()),
                ..Default::default()
            },
            "router_get_syslog",
            json!({"clear_filter_keylog": "clear"}),
        );
        check(
            RouterSetSyslogCommand {
                syslog_level: "4".into(),
            },
            "router_set_syslog",
            json!({"syslog_level": "4"}),
        );
        check(
            RouterAfterSalesSaveLogCommand { enable: true },
            "router_after_sales_save_log",
            json!({"enable": 1}),
        );
    }

    #[test]
    fn watchdog_and_capture() {
        check(
            RouterSetWatchdogCommand::default(),
            "router_set_watchdog",
            json!({"enable": 0}),
        );
        check(
            RouterSetWatchdogCommand {
                enable: true,
                url: Some("8.8.8.8".into()),
                ping_times: Some(5),
                time_gap: Some(10),
            },
            "router_set_watchdog",
            json!({"enable": 1, "url": "8.8.8.8", "ping_times": 5, "time_gap": 10}),
        );
        check(
            RouterWebuiCatchModemlogCommand { action: 1 },
            "router_webui_catch_modemlog",
            json!({"action": 1}),
        );
        check(
            RouterWebuiCatchTcpdumpCommand {
                action: 1,
                ifname: Some("lan".into()),
                size: Some(128),
            },
            "router_webui_catch_tcpdump",
            json!({"action": 1, "ifname": "lan", "size": 128}),
        );
        check(
            RouterWebuiCatchTcpdumpCommand {
                action: 0,
                ..Default::default()
            },
            "router_webui_catch_tcpdump",
            json!({"action": 0}),
        );
        check(
            RouterWebuiCatchlogCheckKeyCommand {
                keyvalue: "KEY".into(),
            },
            "router_webui_catchlog_check_key",
            json!({"keyvalue": "KEY"}),
        );
    }
}
