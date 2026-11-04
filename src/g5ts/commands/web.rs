//! `zwrt_web`: web UI account, language and first-run flags.
//!
//! Login, logout and the key exchange are in [`super::auth`].

use serde::Serialize;

#[derive(Serialize, Debug, Clone)]
pub struct WebChangePasswordCommand {
    /// AES-GCM encrypted new password.
    pub password_new: String,
    /// Old password, hashed as selected by `WEB_ATTR_IF_SUPPORT_SHA256` (see
    /// [`crate::g5ts::web::OldPasswordEncoding`]).
    pub password_old: String,
}
ubus_command!(WebChangePasswordCommand => "zwrt_web", "web_change_password");

#[derive(Serialize, Debug, Clone)]
pub struct WebDeveloperOptionLoginCommand {
    /// `SHA256(SHA256(password).UPPER + salt).UPPER`, salt from `web_login_info`.
    pub password: String,
}
ubus_command!(WebDeveloperOptionLoginCommand => "zwrt_web", "web_developer_option_login");

/// Session and login state.
#[derive(Serialize, Default, Debug, Clone)]
pub struct WebInfoCommand {}
ubus_command!(WebInfoCommand => "zwrt_web", "web_info");

#[derive(Serialize, Default, Debug, Clone)]
pub struct WebLanguageGetCommand {}
ubus_command!(WebLanguageGetCommand => "zwrt_web", "web_language_get");

#[derive(Serialize, Debug, Clone)]
pub struct WebLanguageSetCommand {
    /// Language code such as `"en"` or `"de"`.
    pub web_language: String,
}
ubus_command!(WebLanguageSetCommand => "zwrt_web", "web_language_set");

#[derive(Serialize, Default, Debug, Clone)]
pub struct WebPrivacyReadFlagGetCommand {}
ubus_command!(WebPrivacyReadFlagGetCommand => "zwrt_web", "web_privacy_read_flag_get");

#[derive(Serialize, Debug, Clone)]
pub struct WebPrivacyReadFlagSetCommand {
    #[serde(serialize_with = "crate::g5ts::serde_util::bool_str01")]
    pub privacy_read_flag: bool,
}
ubus_command!(WebPrivacyReadFlagSetCommand => "zwrt_web", "web_privacy_read_flag_set");

#[derive(Serialize, Default, Debug, Clone)]
pub struct WebQuickSettingsInitFlagGetCommand {}
ubus_command!(WebQuickSettingsInitFlagGetCommand => "zwrt_web", "web_quick_settings_init_flag_get");

/// Optionally sets a new web UI password.
#[derive(Serialize, Debug, Clone)]
pub struct WebQuickSettingsInitFlagSetCommand {
    #[serde(serialize_with = "crate::g5ts::serde_util::bool_str01")]
    pub quick_settings_init_flag: bool,
    /// AES-GCM encrypted new web UI password.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub password: Option<String>,
}
ubus_command!(WebQuickSettingsInitFlagSetCommand => "zwrt_web", "web_quick_settings_init_flag_set");

#[cfg(test)]
mod tests {
    use super::*;
    use crate::g5ts::commands::UbusCommand;
    use serde_json::json;

    fn check<C: UbusCommand>(cmd: C, method: &str, args: serde_json::Value) {
        assert_eq!(cmd.module(), "zwrt_web");
        assert_eq!(cmd.method(), method);
        assert_eq!(serde_json::to_value(&cmd).unwrap(), args);
    }

    #[test]
    fn commands() {
        check(
            WebChangePasswordCommand {
                password_new: "enc".into(),
                password_old: "HASH".into(),
            },
            "web_change_password",
            json!({"password_new": "enc", "password_old": "HASH"}),
        );
        check(
            WebDeveloperOptionLoginCommand {
                password: "HASH".into(),
            },
            "web_developer_option_login",
            json!({"password": "HASH"}),
        );
        check(WebInfoCommand {}, "web_info", json!({}));
        check(WebLanguageGetCommand {}, "web_language_get", json!({}));
        check(
            WebLanguageSetCommand {
                web_language: "de".into(),
            },
            "web_language_set",
            json!({"web_language": "de"}),
        );
        check(
            WebPrivacyReadFlagGetCommand {},
            "web_privacy_read_flag_get",
            json!({}),
        );
        check(
            WebPrivacyReadFlagSetCommand {
                privacy_read_flag: true,
            },
            "web_privacy_read_flag_set",
            json!({"privacy_read_flag": "1"}),
        );
        check(
            WebQuickSettingsInitFlagGetCommand {},
            "web_quick_settings_init_flag_get",
            json!({}),
        );
        check(
            WebQuickSettingsInitFlagSetCommand {
                quick_settings_init_flag: true,
                password: None,
            },
            "web_quick_settings_init_flag_set",
            json!({"quick_settings_init_flag": "1"}),
        );
        check(
            WebQuickSettingsInitFlagSetCommand {
                quick_settings_init_flag: true,
                password: Some("enc".into()),
            },
            "web_quick_settings_init_flag_set",
            json!({"quick_settings_init_flag": "1", "password": "enc"}),
        );
    }
}
