//! `zwrt_ripc.msg` (mesh node control) and `zwrt_led` (night mode / LEDs).

use serde::Serialize;

#[derive(Serialize, Debug, Clone)]
pub struct MeshRebootCommand {
    #[serde(rename = "targetAddr")]
    pub target_addr: String,
}
ubus_command!(MeshRebootCommand => "zwrt_ripc.msg", "zte_ripc_mesh_reboot");

/// Factory resets the node.
#[derive(Serialize, Debug, Clone)]
pub struct MeshResetCommand {
    /// Always `false` outside the web UI's RPC test mode.
    #[serde(rename = "isTest")]
    pub is_test: bool,
    #[serde(rename = "targetAddr")]
    pub target_addr: String,
}
ubus_command!(MeshResetCommand => "zwrt_ripc.msg", "zte_ripc_mesh_reset");

/// Night mode (LEDs off) of this device only.
#[derive(Serialize, Default, Debug, Clone)]
pub struct GetNightmodeStateCommand {}
ubus_command!(GetNightmodeStateCommand => "zwrt_led", "get_nightmode_state");

/// Times are only sent when enabling.
#[derive(Serialize, Debug, Clone)]
pub struct SetNightmodeStateCommand {
    #[serde(
        rename = "switch",
        serialize_with = "crate::g5ts::serde_util::bool_str01"
    )]
    pub enabled: bool,
    /// `H:MM` or `HH:MM`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub starttime: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub endtime: Option<String>,
}
ubus_command!(SetNightmodeStateCommand => "zwrt_led", "set_nightmode_state");

/// Night mode of all mesh agents.
#[derive(Serialize, Default, Debug, Clone)]
pub struct GetLedMeshSettingsCommand {}
ubus_command!(GetLedMeshSettingsCommand => "zwrt_led", "get_led_mesh_settings");

#[derive(Serialize, Debug, Clone)]
pub struct LedMeshChangeAgentNightmodeCommand {
    /// `type,mac,switch,start,end,name;` with type `cap` or `re`, switch `0`/`1`, times `HH:MM`.
    pub agent_info: String,
}
ubus_command!(LedMeshChangeAgentNightmodeCommand => "zwrt_led", "led_mesh_webui_change_agent_nightmode");

#[cfg(test)]
mod tests {
    use super::*;
    use crate::g5ts::commands::UbusCommand;
    use serde_json::json;

    fn check<C: UbusCommand>(cmd: C, module: &str, method: &str, args: serde_json::Value) {
        assert_eq!(cmd.module(), module);
        assert_eq!(cmd.method(), method);
        assert_eq!(serde_json::to_value(&cmd).unwrap(), args);
    }

    #[test]
    fn commands() {
        let mac = "AA:BB:CC:DD:EE:FF";
        check(
            MeshRebootCommand {
                target_addr: mac.into(),
            },
            "zwrt_ripc.msg",
            "zte_ripc_mesh_reboot",
            json!({"targetAddr": mac}),
        );
        check(
            MeshResetCommand {
                is_test: false,
                target_addr: mac.into(),
            },
            "zwrt_ripc.msg",
            "zte_ripc_mesh_reset",
            json!({"isTest": false, "targetAddr": mac}),
        );
        check(
            GetNightmodeStateCommand {},
            "zwrt_led",
            "get_nightmode_state",
            json!({}),
        );
        check(
            SetNightmodeStateCommand {
                enabled: true,
                starttime: Some("22:00".into()),
                endtime: Some("07:00".into()),
            },
            "zwrt_led",
            "set_nightmode_state",
            json!({"switch": "1", "starttime": "22:00", "endtime": "07:00"}),
        );
        check(
            SetNightmodeStateCommand {
                enabled: false,
                starttime: None,
                endtime: None,
            },
            "zwrt_led",
            "set_nightmode_state",
            json!({"switch": "0"}),
        );
        check(
            GetLedMeshSettingsCommand {},
            "zwrt_led",
            "get_led_mesh_settings",
            json!({}),
        );
        check(
            LedMeshChangeAgentNightmodeCommand {
                agent_info: "re,x,1,22:00,07:00,n;".into(),
            },
            "zwrt_led",
            "led_mesh_webui_change_agent_nightmode",
            json!({"agent_info": "re,x,1,22:00,07:00,n;"}),
        );
    }
}
