//! VoIP: SIP account, servers, supplementary services and voice mode.
//!
//! `zwrt_voip_api` is missing ("Object not found") on firmware without VoIP.

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::g5ts::commands::{
    SetVoiceWorkTypeCommand, VoiceDebugVoiceSetCommand, VoipGetRegStatusCommand,
    VoipGetSipAccountCommand, VoipSetSipAccountCommand, VoipSetSipServerCommand,
    VoipSetSupplementaryServiceCommand,
};
use crate::g5ts::serde_util::{opt_bool, opt_string, opt_u64};
use crate::g5ts::{G5tsClient, RPC_MODULE_NAME};

/// Result of `voip_get_reg_status`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct VoipRegStatus {
    /// `"registered"`, `"registering"`, anything else means failed.
    #[serde(deserialize_with = "opt_string")]
    pub reg_status: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Password decrypted.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct VoipSipAccount {
    #[serde(deserialize_with = "opt_string")]
    pub display_name: Option<String>,
    #[serde(deserialize_with = "opt_string")]
    pub user_name: Option<String>,
    #[serde(deserialize_with = "opt_string")]
    pub authorized_user_name: Option<String>,
    #[serde(deserialize_with = "opt_string")]
    pub authorized_password: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// UCI `zwrt_voip.config`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct VoipConfig {
    #[serde(deserialize_with = "opt_string")]
    pub voip_registration_server: Option<String>,
    #[serde(deserialize_with = "opt_u64")]
    pub voip_registration_server_port: Option<u64>,
    #[serde(deserialize_with = "opt_string")]
    pub voip_proxy_server: Option<String>,
    #[serde(deserialize_with = "opt_u64")]
    pub voip_proxy_server_port: Option<u64>,
    #[serde(deserialize_with = "opt_bool")]
    pub voip_outbound_proxy_enable: Option<bool>,
    #[serde(deserialize_with = "opt_string")]
    pub voip_outbound_proxy: Option<String>,
    #[serde(deserialize_with = "opt_u64")]
    pub voip_outbound_proxy_port: Option<u64>,
    #[serde(deserialize_with = "opt_bool")]
    pub voip_call_waiting_enable: Option<bool>,
    #[serde(deserialize_with = "opt_bool")]
    pub voip_call_hold_enable: Option<bool>,
    #[serde(deserialize_with = "opt_bool")]
    pub voip_three_way_talking_enable: Option<bool>,
    #[serde(deserialize_with = "opt_bool")]
    pub voip_call_fwd_unconditional_enable: Option<bool>,
    #[serde(deserialize_with = "opt_string")]
    pub voip_call_fwd_unconditional_number: Option<String>,
    #[serde(deserialize_with = "opt_bool")]
    pub voip_call_fwd_busy_enable: Option<bool>,
    #[serde(deserialize_with = "opt_string")]
    pub voip_call_fwd_busy_number: Option<String>,
    #[serde(deserialize_with = "opt_bool")]
    pub voip_call_fwd_no_answer_enable: Option<bool>,
    #[serde(deserialize_with = "opt_string")]
    pub voip_call_fwd_no_answer_number: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// UCI `zwrt_voice.config`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct VoiceConfig {
    /// `"VOIP"` or `"VOLTE"`.
    #[serde(deserialize_with = "opt_string")]
    pub voice_work_type: Option<String>,
    /// Developer option "voice"; the web UI reads it as `zte_voice_debug_voice_set`.
    #[serde(deserialize_with = "opt_bool")]
    pub zte_voice_debug_voice_set: Option<bool>,
    #[serde(deserialize_with = "opt_bool")]
    pub voice_debug_set_voice: Option<bool>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl VoiceConfig {
    pub fn debug_voice_enabled(&self) -> Option<bool> {
        self.zte_voice_debug_voice_set
            .or(self.voice_debug_set_voice)
    }
}

/// SIP registrar, proxy and optional outbound proxy.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct VoipServerSettings {
    pub registration_server: String,
    pub registration_server_port: u32,
    pub proxy_server: String,
    pub proxy_server_port: u32,
    pub outbound_proxy_enable: bool,
    pub outbound_proxy: String,
    pub outbound_proxy_port: u32,
}

/// Unconditional forwarding overrides busy / no-answer forwarding.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct VoipSupplementaryService {
    pub call_waiting: bool,
    pub call_hold: bool,
    pub three_way_calling: bool,
    pub forward_unconditional: bool,
    pub forward_unconditional_number: String,
    pub forward_busy: bool,
    pub forward_busy_number: String,
    pub forward_no_answer: bool,
    pub forward_no_answer_number: String,
}

fn port(p: Option<u64>) -> u32 {
    p.and_then(|p| u32::try_from(p).ok()).unwrap_or(0)
}

impl VoipConfig {
    pub fn server_settings(&self) -> VoipServerSettings {
        VoipServerSettings {
            registration_server: self.voip_registration_server.clone().unwrap_or_default(),
            registration_server_port: port(self.voip_registration_server_port),
            proxy_server: self.voip_proxy_server.clone().unwrap_or_default(),
            proxy_server_port: port(self.voip_proxy_server_port),
            outbound_proxy_enable: self.voip_outbound_proxy_enable.unwrap_or(false),
            outbound_proxy: self.voip_outbound_proxy.clone().unwrap_or_default(),
            outbound_proxy_port: port(self.voip_outbound_proxy_port),
        }
    }

    pub fn supplementary_service(&self) -> VoipSupplementaryService {
        VoipSupplementaryService {
            call_waiting: self.voip_call_waiting_enable.unwrap_or(false),
            call_hold: self.voip_call_hold_enable.unwrap_or(false),
            three_way_calling: self.voip_three_way_talking_enable.unwrap_or(false),
            forward_unconditional: self.voip_call_fwd_unconditional_enable.unwrap_or(false),
            forward_unconditional_number: self
                .voip_call_fwd_unconditional_number
                .clone()
                .unwrap_or_default(),
            forward_busy: self.voip_call_fwd_busy_enable.unwrap_or(false),
            forward_busy_number: self.voip_call_fwd_busy_number.clone().unwrap_or_default(),
            forward_no_answer: self.voip_call_fwd_no_answer_enable.unwrap_or(false),
            forward_no_answer_number: self
                .voip_call_fwd_no_answer_number
                .clone()
                .unwrap_or_default(),
        }
    }
}

impl G5tsClient {
    pub async fn voip_reg_status(&self) -> Result<VoipRegStatus> {
        self.call(&VoipGetRegStatusCommand::default())
            .await
            .context("Failed to get VoIP registration status")
    }

    pub async fn voip_sip_account(&self) -> Result<VoipSipAccount> {
        let mut account: VoipSipAccount = self
            .call(&VoipGetSipAccountCommand::default())
            .await
            .context("Failed to get SIP account")?;
        if let Some(p) = account.authorized_password.as_deref() {
            account.authorized_password =
                Some(self.decrypt(p).context("Failed to decrypt SIP password")?);
        }
        Ok(account)
    }

    pub async fn set_voip_sip_account(
        &self,
        display_name: &str,
        user_name: &str,
        authorized_user_name: &str,
        authorized_password: &str,
    ) -> Result<()> {
        self.send(&VoipSetSipAccountCommand {
            source_module: RPC_MODULE_NAME,
            display_name: display_name.to_string(),
            user_name: user_name.to_string(),
            authorized_user_name: authorized_user_name.to_string(),
            authorized_password: self.encrypt(authorized_password)?,
        })
        .await
        .context("Failed to set SIP account")?;
        Ok(())
    }

    pub async fn voip_config(&self) -> Result<VoipConfig> {
        self.uci_section("zwrt_voip", "config")
            .await
            .context("Failed to read VoIP config")
    }

    pub async fn set_voip_server(&self, s: &VoipServerSettings) -> Result<()> {
        let outbound = s.outbound_proxy_enable;
        self.send(&VoipSetSipServerCommand {
            source_module: RPC_MODULE_NAME,
            register_server_address: s.registration_server.clone(),
            register_server_port: s.registration_server_port,
            proxy_server_address: s.proxy_server.clone(),
            proxy_server_port: s.proxy_server_port,
            outbound_mode: outbound,
            outbound_server_address: outbound.then(|| s.outbound_proxy.clone()),
            outbound_server_port: outbound.then_some(s.outbound_proxy_port),
        })
        .await
        .context("Failed to set VoIP server")?;
        Ok(())
    }

    pub async fn set_voip_supplementary_service(&self, s: &VoipSupplementaryService) -> Result<()> {
        let unconditional = s.forward_unconditional;
        self.send(&VoipSetSupplementaryServiceCommand {
            source_module: RPC_MODULE_NAME,
            call_waiting_enable: s.call_waiting,
            call_hold_enable: s.call_hold,
            call_conference_enable: s.three_way_calling,
            call_fwd_unconditional_enable: unconditional,
            call_fwd_unconditional_number: s.forward_unconditional_number.clone(),
            call_fwd_busy_enable: !unconditional && s.forward_busy,
            call_fwd_busy_number: s.forward_busy_number.clone(),
            call_fwd_no_answer_enable: !unconditional && s.forward_no_answer,
            call_fwd_no_answer_number: s.forward_no_answer_number.clone(),
        })
        .await
        .context("Failed to set VoIP supplementary services")?;
        Ok(())
    }

    pub async fn voice_config(&self) -> Result<VoiceConfig> {
        self.uci_section("zwrt_voice", "config")
            .await
            .context("Failed to read voice config")
    }

    /// Switch between `"VOIP"` and `"VOLTE"`. Needs a reboot to take effect.
    pub async fn set_voice_work_type(&self, work_type: &str) -> Result<()> {
        self.send(&SetVoiceWorkTypeCommand {
            voice_work_type: work_type.to_string(),
            source_module: RPC_MODULE_NAME,
        })
        .await
        .context("Failed to set voice work type")?;
        Ok(())
    }

    /// Developer option: enable or disable voice. Needs a reboot to take effect.
    pub async fn set_voice_debug(&self, enabled: bool) -> Result<()> {
        self.send(&VoiceDebugVoiceSetCommand {
            debug_set_voice: enabled,
        })
        .await
        .context("Failed to set voice switch")?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parse_voip_config() {
        let cfg: VoipConfig = serde_json::from_value(json!({
            ".type": "config",
            "voip_registration_server": "sip.example.com",
            "voip_registration_server_port": "5060",
            "voip_proxy_server": "",
            "voip_proxy_server_port": "",
            "voip_outbound_proxy_enable": "1",
            "voip_outbound_proxy": "out.example.com",
            "voip_outbound_proxy_port": "5070",
            "voip_call_waiting_enable": "1",
            "voip_call_fwd_unconditional_enable": "0",
            "voip_call_fwd_busy_enable": "1",
            "voip_call_fwd_busy_number": "123"
        }))
        .unwrap();
        let s = cfg.server_settings();
        assert_eq!(s.registration_server_port, 5060);
        assert_eq!(s.proxy_server_port, 0);
        assert!(s.outbound_proxy_enable);
        let sup = cfg.supplementary_service();
        assert!(sup.call_waiting && sup.forward_busy && !sup.call_hold);
        assert_eq!(sup.forward_busy_number, "123");
    }

    #[test]
    fn parse_voice_config() {
        let cfg: VoiceConfig =
            serde_json::from_value(json!({"voice_debug_set_voice": 1, "voice_work_type": "VOIP"}))
                .unwrap();
        assert_eq!(cfg.voice_work_type.as_deref(), Some("VOIP"));
        assert_eq!(cfg.debug_voice_enabled(), Some(true));
        let st: VoipRegStatus =
            serde_json::from_value(json!({"reg_status": "registered"})).unwrap();
        assert_eq!(st.reg_status.as_deref(), Some("registered"));
    }
}
