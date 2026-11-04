//! Web UI account: password, developer options, language and first-run flags.

use anyhow::{Context, Result, bail};
use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::g5ts::commands::{
    LoginInfoCommand, WebChangePasswordCommand, WebDeveloperOptionLoginCommand, WebInfoCommand,
    WebLanguageGetCommand, WebLanguageSetCommand, WebPrivacyReadFlagGetCommand,
    WebPrivacyReadFlagSetCommand, WebQuickSettingsInitFlagGetCommand,
    WebQuickSettingsInitFlagSetCommand,
};
use crate::g5ts::serde_util::{opt_bool, opt_i64, opt_string};
use crate::g5ts::{G5tsClient, g5ts_password_hash};

/// Session and login state (`web_info`).
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct WebInfo {
    #[serde(default, deserialize_with = "opt_string")]
    pub login_ubus_rpc_session: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub web_local_addr: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub web_remote_addr: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub login_user_ip: Option<String>,
    /// Login attempts left before the account is locked.
    #[serde(default, deserialize_with = "opt_i64")]
    pub login_fail_num: Option<i64>,
    #[serde(default, deserialize_with = "opt_i64")]
    pub login_fail_lock_time_mark: Option<i64>,
    /// Seconds.
    #[serde(default, deserialize_with = "opt_i64")]
    pub login_fail_lock_lefttime: Option<i64>,
    #[serde(default, deserialize_with = "opt_i64")]
    pub login_time_mark: Option<i64>,
    /// Seconds until the session expires.
    #[serde(default, deserialize_with = "opt_i64")]
    pub login_timeout_lefttime: Option<i64>,
    /// Developer options page unlocked in this session.
    #[serde(default, deserialize_with = "opt_bool")]
    pub developer_option_loginfo: Option<bool>,
    #[serde(default, deserialize_with = "opt_string")]
    pub zte_web_sault: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub zte_web_token: Option<String>,
    #[serde(default, deserialize_with = "opt_bool")]
    pub web_restore: Option<bool>,
    #[serde(default, deserialize_with = "opt_bool")]
    pub web_factory_mod: Option<bool>,
    #[serde(default, deserialize_with = "opt_bool")]
    pub maintenance_page_loginfo: Option<bool>,
    #[serde(default, deserialize_with = "opt_string")]
    pub login_current_user: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct WebLanguage {
    #[serde(default, deserialize_with = "opt_string")]
    pub web_language: Option<String>,
    /// Language was chosen explicitly (not the factory default).
    #[serde(default, deserialize_with = "opt_bool")]
    pub web_language_set_flag: Option<bool>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct WebPrivacyReadFlag {
    #[serde(default, deserialize_with = "opt_bool")]
    pub privacy_read_flag: Option<bool>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct WebQuickSettingsInitFlag {
    /// First-run quick setup has been completed or skipped.
    #[serde(default, deserialize_with = "opt_bool")]
    pub quick_settings_init_flag: Option<bool>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Deserialize, Debug, Clone, Default)]
struct ResultField {
    #[serde(default, deserialize_with = "opt_string")]
    result: Option<String>,
}

#[derive(Deserialize, Debug, Clone)]
struct Salt {
    zte_web_sault: String,
}

/// How the old password is sent to `web_change_password`, per the firmware's
/// `WEB_ATTR_IF_SUPPORT_SHA256` (2 on the G5TS).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OldPasswordEncoding {
    /// 0: base64.
    Base64,
    /// 1: upper-case hex SHA-256 of the base64.
    Sha256OfBase64,
    /// 2: upper-case hex SHA-256.
    #[default]
    Sha256,
}

impl OldPasswordEncoding {
    pub fn encode(self, password: &str) -> String {
        let sha = |s: &str| sha256::digest(s.as_bytes()).to_uppercase();
        match self {
            OldPasswordEncoding::Base64 => BASE64.encode(password),
            OldPasswordEncoding::Sha256OfBase64 => sha(&BASE64.encode(password)),
            OldPasswordEncoding::Sha256 => sha(password),
        }
    }
}

fn check_result(r: &ResultField, what: &str) -> Result<()> {
    match r.result.as_deref() {
        None | Some("0") | Some("success") => Ok(()),
        Some(other) => bail!("{what} rejected by the router (result {other})"),
    }
}

impl G5tsClient {
    pub async fn change_web_password(&self, old: &str, new: &str) -> Result<()> {
        let r: ResultField = self
            .call(&WebChangePasswordCommand {
                password_new: self.encrypt(new)?,
                password_old: OldPasswordEncoding::default().encode(old),
            })
            .await
            .context("Failed to change web password")?;
        check_result(&r, "password change")
    }

    /// Unlock the developer options page for this session.
    pub async fn developer_options_login(&self, password: &str) -> Result<()> {
        let salt: Salt = self
            .call(&LoginInfoCommand::default())
            .await
            .context("Failed to get login salt")?;
        let r: ResultField = self
            .call(&WebDeveloperOptionLoginCommand {
                password: g5ts_password_hash(password, &salt.zte_web_sault),
            })
            .await
            .context("Failed to log in to developer options")?;
        if r.result.as_deref() != Some("0") {
            bail!("developer options login failed (wrong password?)");
        }
        Ok(())
    }

    pub async fn web_info(&self) -> Result<WebInfo> {
        self.call(&WebInfoCommand {})
            .await
            .context("Failed to get web info")
    }

    pub async fn web_language(&self) -> Result<WebLanguage> {
        self.call(&WebLanguageGetCommand {})
            .await
            .context("Failed to get web language")
    }

    pub async fn set_web_language(&self, language: &str) -> Result<()> {
        self.send(&WebLanguageSetCommand {
            web_language: language.to_string(),
        })
        .await
        .context("Failed to set web language")?;
        Ok(())
    }

    pub async fn web_privacy_read_flag(&self) -> Result<WebPrivacyReadFlag> {
        self.call(&WebPrivacyReadFlagGetCommand {})
            .await
            .context("Failed to get privacy read flag")
    }

    pub async fn set_web_privacy_read_flag(&self, read: bool) -> Result<()> {
        self.send(&WebPrivacyReadFlagSetCommand {
            privacy_read_flag: read,
        })
        .await
        .context("Failed to set privacy read flag")?;
        Ok(())
    }

    pub async fn web_quick_settings_init_flag(&self) -> Result<WebQuickSettingsInitFlag> {
        self.call(&WebQuickSettingsInitFlagGetCommand {})
            .await
            .context("Failed to get quick settings flag")
    }

    /// `new_password` also sets the web UI password.
    pub async fn finish_quick_settings(&self, new_password: Option<&str>) -> Result<()> {
        let password = new_password
            .filter(|p| !p.is_empty())
            .map(|p| self.encrypt(p))
            .transpose()?;
        self.send(&WebQuickSettingsInitFlagSetCommand {
            quick_settings_init_flag: true,
            password,
        })
        .await
        .context("Failed to set quick settings flag")?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parse_web_info() {
        let i: WebInfo = serde_json::from_value(json!({
            "login_ubus_rpc_session": "00000000000000000000000000000000",
            "web_local_addr": "192.168.0.1",
            "web_remote_addr": "192.168.0.100",
            "login_user_ip": "192.168.0.100",
            "login_fail_num": 5,
            "login_fail_lock_time_mark": 0,
            "login_fail_lock_lefttime": 0,
            "login_time_mark": 112,
            "login_timeout_lefttime": 599,
            "developer_option_loginfo": 0,
            "zte_web_sault": "SALT",
            "zte_web_token": "TOKEN",
            "web_restore": 1,
            "web_factory_mod": 1,
            "maintenance_page_loginfo": 0,
            "login_current_user": "admin"
        }))
        .unwrap();
        assert_eq!(i.login_fail_num, Some(5));
        assert_eq!(i.developer_option_loginfo, Some(false));
        assert_eq!(i.login_current_user.as_deref(), Some("admin"));
        assert!(i.extra.is_empty());
    }

    #[test]
    fn parse_flags() {
        let l: WebLanguage =
            serde_json::from_value(json!({"web_language": "de", "web_language_set_flag": "0"}))
                .unwrap();
        assert_eq!(l.web_language.as_deref(), Some("de"));
        assert_eq!(l.web_language_set_flag, Some(false));
        let p: WebPrivacyReadFlag =
            serde_json::from_value(json!({"privacy_read_flag": "1"})).unwrap();
        assert_eq!(p.privacy_read_flag, Some(true));
        let q: WebQuickSettingsInitFlag =
            serde_json::from_value(json!({"quick_settings_init_flag": "1"})).unwrap();
        assert_eq!(q.quick_settings_init_flag, Some(true));
    }

    #[test]
    fn old_password_encoding() {
        let sha_abc = "BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD";
        assert_eq!(OldPasswordEncoding::Sha256.encode("abc"), sha_abc);
        assert_eq!(OldPasswordEncoding::Base64.encode("abc"), "YWJj");
        assert_eq!(
            OldPasswordEncoding::Sha256OfBase64.encode("abc"),
            sha256::digest("YWJj".as_bytes()).to_uppercase()
        );
    }

    #[test]
    fn result_check() {
        assert!(
            check_result(
                &ResultField {
                    result: Some("success".into())
                },
                "x"
            )
            .is_ok()
        );
        assert!(
            check_result(
                &ResultField {
                    result: Some("0".into())
                },
                "x"
            )
            .is_ok()
        );
        assert!(
            check_result(
                &ResultField {
                    result: Some("failure".into())
                },
                "x"
            )
            .is_err()
        );
    }
}
