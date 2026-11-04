//! `zwrt_voip_api` (SIP account, server, supplementary services) and `zwrt_voice`.

use serde::Serialize;

use crate::g5ts::RPC_MODULE_NAME;
use crate::g5ts::serde_util::bool_int01;

/// `reg_status`: `"registered"`, `"registering"`, else failed.
#[derive(Serialize, Debug, Clone)]
pub struct VoipGetRegStatusCommand {
    pub source_module: &'static str,
}

impl Default for VoipGetRegStatusCommand {
    fn default() -> Self {
        Self {
            source_module: RPC_MODULE_NAME,
        }
    }
}
ubus_command!(VoipGetRegStatusCommand => "zwrt_voip_api", "voip_get_reg_status");

/// `authorized_password` is encrypted.
#[derive(Serialize, Debug, Clone)]
pub struct VoipGetSipAccountCommand {
    pub source_module: &'static str,
}

impl Default for VoipGetSipAccountCommand {
    fn default() -> Self {
        Self {
            source_module: RPC_MODULE_NAME,
        }
    }
}
ubus_command!(VoipGetSipAccountCommand => "zwrt_voip_api", "voip_get_sip_account");

#[derive(Serialize, Debug, Clone)]
pub struct VoipSetSipAccountCommand {
    pub source_module: &'static str,
    pub display_name: String,
    pub user_name: String,
    pub authorized_user_name: String,
    /// Encrypted.
    pub authorized_password: String,
}
ubus_command!(VoipSetSipAccountCommand => "zwrt_voip_api", "voip_set_sip_account");

#[derive(Serialize, Debug, Clone)]
pub struct VoipSetSipServerCommand {
    pub source_module: &'static str,
    pub register_server_address: String,
    pub register_server_port: u32,
    pub proxy_server_address: String,
    pub proxy_server_port: u32,
    #[serde(serialize_with = "bool_int01")]
    pub outbound_mode: bool,
    /// Only sent when `outbound_mode` is on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub outbound_server_address: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub outbound_server_port: Option<u32>,
}
ubus_command!(VoipSetSipServerCommand => "zwrt_voip_api", "voip_set_sip_server");

/// Call waiting, hold, conference and forwarding.
#[derive(Serialize, Debug, Clone)]
pub struct VoipSetSupplementaryServiceCommand {
    pub source_module: &'static str,
    #[serde(serialize_with = "bool_int01")]
    pub call_waiting_enable: bool,
    #[serde(serialize_with = "bool_int01")]
    pub call_hold_enable: bool,
    #[serde(serialize_with = "bool_int01")]
    pub call_conference_enable: bool,
    #[serde(serialize_with = "bool_int01")]
    pub call_fwd_unconditional_enable: bool,
    pub call_fwd_unconditional_number: String,
    #[serde(serialize_with = "bool_int01")]
    pub call_fwd_busy_enable: bool,
    pub call_fwd_busy_number: String,
    #[serde(serialize_with = "bool_int01")]
    pub call_fwd_no_answer_enable: bool,
    pub call_fwd_no_answer_number: String,
}
ubus_command!(VoipSetSupplementaryServiceCommand => "zwrt_voip_api", "voip_set_supplementary_service");

/// Takes effect after a reboot.
#[derive(Serialize, Debug, Clone)]
pub struct SetVoiceWorkTypeCommand {
    /// `"VOIP"` or `"VOLTE"`.
    pub voice_work_type: String,
    pub source_module: &'static str,
}
ubus_command!(SetVoiceWorkTypeCommand => "zwrt_voice", "set_voice_work_type");

/// Developer option. Takes effect after a reboot.
#[derive(Serialize, Debug, Clone)]
pub struct VoiceDebugVoiceSetCommand {
    #[serde(serialize_with = "bool_int01")]
    pub debug_set_voice: bool,
}
ubus_command!(VoiceDebugVoiceSetCommand => "zwrt_voice", "voice_debug_voice_set");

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
    fn voip_commands() {
        let web = json!({"source_module": "web"});
        check(
            &VoipGetRegStatusCommand::default(),
            "zwrt_voip_api",
            "voip_get_reg_status",
            web.clone(),
        );
        check(
            &VoipGetSipAccountCommand::default(),
            "zwrt_voip_api",
            "voip_get_sip_account",
            web,
        );
        check(
            &VoipSetSipAccountCommand {
                source_module: RPC_MODULE_NAME,
                display_name: "d".into(),
                user_name: "u".into(),
                authorized_user_name: "a".into(),
                authorized_password: "enc".into(),
            },
            "zwrt_voip_api",
            "voip_set_sip_account",
            json!({"source_module": "web", "display_name": "d", "user_name": "u",
                   "authorized_user_name": "a", "authorized_password": "enc"}),
        );
        check(
            &VoipSetSipServerCommand {
                source_module: RPC_MODULE_NAME,
                register_server_address: "reg".into(),
                register_server_port: 5060,
                proxy_server_address: "proxy".into(),
                proxy_server_port: 5061,
                outbound_mode: false,
                outbound_server_address: None,
                outbound_server_port: None,
            },
            "zwrt_voip_api",
            "voip_set_sip_server",
            json!({"source_module": "web", "register_server_address": "reg", "register_server_port": 5060,
                   "proxy_server_address": "proxy", "proxy_server_port": 5061, "outbound_mode": 0}),
        );
        check(
            &VoipSetSupplementaryServiceCommand {
                source_module: RPC_MODULE_NAME,
                call_waiting_enable: true,
                call_hold_enable: false,
                call_conference_enable: true,
                call_fwd_unconditional_enable: false,
                call_fwd_unconditional_number: String::new(),
                call_fwd_busy_enable: true,
                call_fwd_busy_number: "123".into(),
                call_fwd_no_answer_enable: false,
                call_fwd_no_answer_number: String::new(),
            },
            "zwrt_voip_api",
            "voip_set_supplementary_service",
            json!({"source_module": "web", "call_waiting_enable": 1, "call_hold_enable": 0,
                   "call_conference_enable": 1, "call_fwd_unconditional_enable": 0,
                   "call_fwd_unconditional_number": "", "call_fwd_busy_enable": 1,
                   "call_fwd_busy_number": "123", "call_fwd_no_answer_enable": 0,
                   "call_fwd_no_answer_number": ""}),
        );
    }

    #[test]
    fn voice_commands() {
        check(
            &SetVoiceWorkTypeCommand {
                voice_work_type: "VOIP".into(),
                source_module: RPC_MODULE_NAME,
            },
            "zwrt_voice",
            "set_voice_work_type",
            json!({"voice_work_type": "VOIP", "source_module": "web"}),
        );
        check(
            &VoiceDebugVoiceSetCommand {
                debug_set_voice: true,
            },
            "zwrt_voice",
            "voice_debug_voice_set",
            json!({"debug_set_voice": 1}),
        );
    }
}
