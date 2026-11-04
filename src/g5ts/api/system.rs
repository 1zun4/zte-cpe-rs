//! TR-069, Wi-Fi sleep schedule, thermal policy, NFC, apps, sales registration and
//! usage statistics.

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::g5ts::commands::{
    AcsinfoChangeCommand, AppInstallCommand, AppListInstalledCommand, AppRemoveCommand,
    GetAcsinfoCommand, SalesregChangeCommand, SleepParameterGetCommand, SleepParameterSetCommand,
    SleepSwitchArgs, SleepTimeArgs, ThermalGetPolicyCommand, ThermalSetPolicyCommand,
    UserImprovCommand,
};
use crate::g5ts::serde_util::{lenient_vec, opt_bool, opt_i64, opt_string, opt_u64};
use crate::g5ts::{G5tsClient, RPC_MODULE_NAME};

/// TR-069 ACS settings (`get_acsinfo`), passwords decrypted.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AcsInfo {
    #[serde(rename = "EnableCWMP", deserialize_with = "opt_bool")]
    pub enable_cwmp: Option<bool>,
    #[serde(rename = "ServerURL", deserialize_with = "opt_string")]
    pub server_url: Option<String>,
    #[serde(rename = "ServerUsername", deserialize_with = "opt_string")]
    pub server_username: Option<String>,
    #[serde(rename = "ServerPassword", deserialize_with = "opt_string")]
    pub server_password: Option<String>,
    #[serde(rename = "ConnectionRequestURL", deserialize_with = "opt_string")]
    pub connection_request_url: Option<String>,
    #[serde(rename = "ConnectionRequestUname", deserialize_with = "opt_string")]
    pub connection_request_username: Option<String>,
    #[serde(rename = "ConnectionRequestPassword", deserialize_with = "opt_string")]
    pub connection_request_password: Option<String>,
    #[serde(rename = "ConnectionRequestPort", deserialize_with = "opt_u64")]
    pub connection_request_port: Option<u64>,
    #[serde(rename = "PeriodicInformEnable", deserialize_with = "opt_bool")]
    pub periodic_inform_enable: Option<bool>,
    /// Seconds.
    #[serde(rename = "PeriodicInformInterval", deserialize_with = "opt_u64")]
    pub periodic_inform_interval: Option<u64>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Values for `acsinfo_change` (plain-text passwords).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AcsSettings {
    pub enable_cwmp: bool,
    pub server_url: String,
    pub server_username: String,
    pub server_password: String,
    pub connection_request_username: String,
    pub connection_request_password: String,
    pub connection_request_port: u32,
    pub periodic_inform_enable: bool,
    /// Seconds.
    pub periodic_inform_interval: u64,
}

impl From<&AcsInfo> for AcsSettings {
    fn from(a: &AcsInfo) -> Self {
        Self {
            enable_cwmp: a.enable_cwmp.unwrap_or(false),
            server_url: a.server_url.clone().unwrap_or_default(),
            server_username: a.server_username.clone().unwrap_or_default(),
            server_password: a.server_password.clone().unwrap_or_default(),
            connection_request_username: a.connection_request_username.clone().unwrap_or_default(),
            connection_request_password: a.connection_request_password.clone().unwrap_or_default(),
            connection_request_port: a
                .connection_request_port
                .and_then(|p| u32::try_from(p).ok())
                .unwrap_or(0),
            periodic_inform_enable: a.periodic_inform_enable.unwrap_or(false),
            periodic_inform_interval: a.periodic_inform_interval.unwrap_or(0),
        }
    }
}

/// UCI `zwrt_tr069.Switch`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Tr069Switch {
    /// User experience improvement program (usage statistics).
    #[serde(deserialize_with = "opt_bool")]
    pub user_improv: Option<bool>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SleepSwitches {
    #[serde(deserialize_with = "opt_bool")]
    pub sleep: Option<bool>,
    #[serde(deserialize_with = "opt_bool")]
    pub wakeup: Option<bool>,
}

/// `HH:MM`, empty when never set.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SleepTimes {
    #[serde(deserialize_with = "opt_string")]
    pub sleep: Option<String>,
    #[serde(deserialize_with = "opt_string")]
    pub wakeup: Option<String>,
}

/// Wi-Fi sleep schedule (`zwrt_sleep.parameter.get`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SleepParameters {
    pub switch: SleepSwitches,
    pub time: SleepTimes,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl SleepParameters {
    /// The web UI treats `switch.wakeup` as the schedule switch.
    pub fn enabled(&self) -> bool {
        self.switch.wakeup.unwrap_or(false)
    }
}

/// `zwrt_bsp.thermal.get_policy`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ThermalPolicy {
    /// 0 = thermal control off.
    #[serde(deserialize_with = "opt_i64")]
    pub current_policy: Option<i64>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl ThermalPolicy {
    pub fn enabled(&self) -> bool {
        self.current_policy != Some(0)
    }
}

/// UCI `zwrt_zte_nfc.nfc_info`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct NfcInfo {
    #[serde(deserialize_with = "opt_bool")]
    pub switch: Option<bool>,
    #[serde(deserialize_with = "opt_string")]
    pub flag: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// `zwrt_appmanage.list_installed`. Entry shape is not known from the web UI.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct InstalledApps {
    #[serde(deserialize_with = "lenient_vec")]
    pub list_installed: Vec<Value>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl G5tsClient {
    /// Passwords decrypted.
    pub async fn tr069_acs_info(&self) -> Result<AcsInfo> {
        let mut info: AcsInfo = self
            .call(&GetAcsinfoCommand::default())
            .await
            .context("Failed to get TR-069 settings")?;
        for p in [
            &mut info.server_password,
            &mut info.connection_request_password,
        ] {
            if let Some(v) = p.as_deref() {
                *p = Some(
                    self.decrypt(v)
                        .context("Failed to decrypt TR-069 password")?,
                );
            }
        }
        Ok(info)
    }

    pub async fn set_tr069_acs(&self, s: &AcsSettings) -> Result<()> {
        self.send(&AcsinfoChangeCommand {
            module_name: RPC_MODULE_NAME,
            enable_cwmp: s.enable_cwmp,
            server_url: s.server_url.clone(),
            server_username: s.server_username.clone(),
            server_password: self.encrypt(&s.server_password)?,
            connection_request_username: s.connection_request_username.clone(),
            connection_request_password: self.encrypt(&s.connection_request_password)?,
            connection_request_port: s.connection_request_port,
            periodic_inform_enable: s.periodic_inform_enable,
            periodic_inform_interval: s
                .periodic_inform_enable
                .then_some(s.periodic_inform_interval),
        })
        .await
        .context("Failed to set TR-069 settings")?;
        Ok(())
    }

    pub async fn tr069_switch(&self) -> Result<Tr069Switch> {
        self.uci_section("zwrt_tr069", "Switch")
            .await
            .context("Failed to read TR-069 switch")
    }

    /// Turn the usage statistics program on or off.
    pub async fn set_user_improv(&self, enabled: bool) -> Result<()> {
        self.send(&UserImprovCommand { enable: enabled })
            .await
            .context("Failed to set user improvement program")?;
        Ok(())
    }

    pub async fn sleep_parameters(&self) -> Result<SleepParameters> {
        self.call(&SleepParameterGetCommand::default())
            .await
            .context("Failed to get sleep schedule")
    }

    /// Enable the Wi-Fi sleep schedule with `HH:MM` times, or disable it with `None`.
    ///
    /// The web UI only allows enabling once the system time is synchronized.
    pub async fn set_sleep_parameters(&self, schedule: Option<(&str, &str)>) -> Result<()> {
        let enabled = schedule.is_some();
        self.send(&SleepParameterSetCommand {
            switch: SleepSwitchArgs {
                wakeup: enabled,
                sleep: enabled,
            },
            time: schedule.map(|(wakeup, sleep)| SleepTimeArgs {
                wakeup: wakeup.to_string(),
                sleep: sleep.to_string(),
            }),
        })
        .await
        .context("Failed to set sleep schedule")?;
        Ok(())
    }

    pub async fn thermal_policy(&self) -> Result<ThermalPolicy> {
        self.call(&ThermalGetPolicyCommand::default())
            .await
            .context("Failed to get thermal policy")
    }

    pub async fn set_thermal_control(&self, enabled: bool) -> Result<()> {
        self.send(&ThermalSetPolicyCommand::new(enabled))
            .await
            .context("Failed to set thermal policy")?;
        Ok(())
    }

    pub async fn nfc_info(&self) -> Result<NfcInfo> {
        self.uci_section("zwrt_zte_nfc", "nfc_info")
            .await
            .context("Failed to read NFC info")
    }

    pub async fn installed_apps(&self) -> Result<InstalledApps> {
        self.call(&AppListInstalledCommand::default())
            .await
            .context("Failed to list installed apps")
    }

    /// Install an app package already uploaded to the router (the web UI uses `plugin.ipk`).
    pub async fn install_app(&self, file: &str) -> Result<()> {
        self.send(&AppInstallCommand {
            file: file.to_string(),
        })
        .await
        .context("Failed to install app")?;
        Ok(())
    }

    pub async fn remove_app(&self, file: &str) -> Result<()> {
        self.send(&AppRemoveCommand {
            file: file.to_string(),
        })
        .await
        .context("Failed to remove app")?;
        Ok(())
    }

    pub async fn set_sales_register(&self, enabled: bool) -> Result<()> {
        self.send(&SalesregChangeCommand {
            module_name: RPC_MODULE_NAME,
            enable: enabled,
        })
        .await
        .context("Failed to set sales registration")?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parse_sleep() {
        let p: SleepParameters = serde_json::from_value(json!({
            "switch": {"sleep": "0", "wakeup": "0"},
            "time": {"sleep": "", "wakeup": ""}
        }))
        .unwrap();
        assert!(!p.enabled());
        assert_eq!(p.time.sleep.as_deref(), Some(""));
        let p: SleepParameters = serde_json::from_value(json!({
            "switch": {"sleep": "1", "wakeup": "1"},
            "time": {"sleep": "22:00", "wakeup": "06:00"}
        }))
        .unwrap();
        assert!(p.enabled());
    }

    #[test]
    fn parse_thermal() {
        let t: ThermalPolicy = serde_json::from_value(json!({"current_policy": 1})).unwrap();
        assert!(t.enabled());
        let t: ThermalPolicy = serde_json::from_value(json!({"current_policy": "0"})).unwrap();
        assert!(!t.enabled());
    }

    #[test]
    fn parse_acs_info() {
        let a: AcsInfo = serde_json::from_value(json!({
            "EnableCWMP": "1",
            "ServerURL": "http://acs.example.com/tr069",
            "ServerUsername": "cpe",
            "ServerPassword": "ENCRYPTED",
            "PeriodicInformEnable": "1",
            "PeriodicInformInterval": "86400",
            "ConnectionRequestURL": "",
            "ConnectionRequestUname": "user",
            "ConnectionRequestPort": "7547"
        }))
        .unwrap();
        let s = AcsSettings::from(&a);
        assert!(s.enable_cwmp && s.periodic_inform_enable);
        assert_eq!(s.connection_request_port, 7547);
        assert_eq!(s.periodic_inform_interval, 86400);
    }

    #[test]
    fn parse_uci_sections() {
        let n: NfcInfo = serde_json::from_value(json!({"switch": "1", "flag": "1"})).unwrap();
        assert_eq!(n.switch, Some(true));
        let s: Tr069Switch = serde_json::from_value(json!({"user_improv": "1"})).unwrap();
        assert_eq!(s.user_improv, Some(true));
        let a: InstalledApps = serde_json::from_value(json!({"list_installed": []})).unwrap();
        assert!(a.list_installed.is_empty());
    }
}
