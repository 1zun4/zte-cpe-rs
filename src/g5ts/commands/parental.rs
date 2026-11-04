//! `zwrt_router.api` parental control: per-device internet access time rules.

use serde::Serialize;

use crate::g5ts::serde_util::bool_int01;

/// The response maps rule section IDs to rules.
#[derive(Serialize, Debug, Clone)]
pub struct RouterGetPctrlByMacCommand {
    pub src_mac: String,
}
ubus_command!(RouterGetPctrlByMacCommand => "zwrt_router.api", "router_get_pctrl_by_mac");

#[derive(Serialize, Debug, Clone)]
#[serde(tag = "action", rename_all = "lowercase")]
pub enum RouterSetPctrlCommand {
    Add {
        src_mac: String,
        /// Space separated `Sun Mon Tue Wed Thu Fri Sat`.
        weekdays: String,
        /// `HH:MM`
        start_time: String,
        /// `HH:MM`
        stop_time: String,
        #[serde(serialize_with = "bool_int01")]
        enabled: bool,
    },
    Modify {
        src_mac: String,
        weekdays: String,
        start_time: String,
        stop_time: String,
        #[serde(serialize_with = "bool_int01")]
        enabled: bool,
        /// One-element list.
        section_id: Vec<String>,
    },
    Delete {
        section_id: Vec<String>,
    },
}
ubus_command!(RouterSetPctrlCommand => "zwrt_router.api", "router_set_pctrl");

#[derive(Serialize, Debug, Clone)]
pub struct RouterDeletePctrlByMacCommand {
    pub src_mac: String,
}
ubus_command!(RouterDeletePctrlByMacCommand => "zwrt_router.api", "router_delete_pctrl_by_mac");

#[derive(Serialize, Default, Debug, Clone)]
pub struct RouterGetMacsSettedPctrlCommand {}
ubus_command!(RouterGetMacsSettedPctrlCommand => "zwrt_router.api", "router_get_macs_setted_pctrl");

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
    fn commands() {
        let mac = "AA:BB:CC:DD:EE:FF";
        check(
            RouterGetPctrlByMacCommand {
                src_mac: mac.into(),
            },
            "router_get_pctrl_by_mac",
            json!({"src_mac": mac}),
        );
        check(
            RouterSetPctrlCommand::Add {
                src_mac: mac.into(),
                weekdays: "Mon Tue".into(),
                start_time: "08:00".into(),
                stop_time: "20:30".into(),
                enabled: true,
            },
            "router_set_pctrl",
            json!({
                "action": "add", "src_mac": mac, "weekdays": "Mon Tue",
                "start_time": "08:00", "stop_time": "20:30", "enabled": 1
            }),
        );
        check(
            RouterSetPctrlCommand::Modify {
                src_mac: mac.into(),
                weekdays: "Sun".into(),
                start_time: "00:00".into(),
                stop_time: "23:59".into(),
                enabled: false,
                section_id: vec!["cfg1".into()],
            },
            "router_set_pctrl",
            json!({
                "action": "modify", "src_mac": mac, "weekdays": "Sun", "start_time": "00:00",
                "stop_time": "23:59", "enabled": 0, "section_id": ["cfg1"]
            }),
        );
        check(
            RouterSetPctrlCommand::Delete {
                section_id: vec!["cfg1".into()],
            },
            "router_set_pctrl",
            json!({"action": "delete", "section_id": ["cfg1"]}),
        );
        check(
            RouterDeletePctrlByMacCommand {
                src_mac: mac.into(),
            },
            "router_delete_pctrl_by_mac",
            json!({"src_mac": mac}),
        );
        check(
            RouterGetMacsSettedPctrlCommand {},
            "router_get_macs_setted_pctrl",
            json!({}),
        );
    }
}
