//! Device: reboot, power off, factory reset, configuration backup/restore,
//! scheduled reboot, fast boot, overheating status and firmware versions.

use anyhow::{Context, Result, bail};
use reqwest::header::CONTENT_TYPE;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::g5ts::G5tsClient;
use crate::g5ts::commands::{
    DeviceBackupProcCommand, DeviceManagerGetInfoCommand, DeviceManagerSetInfoCommand,
    DevicePoweroffCommand, DeviceResetCommand, DeviceRestoreProcCommand, RebootCommand,
};
use crate::g5ts::serde_util::{opt_bool, opt_i64, opt_string};

const BACKUP_PATH: &str = "backup/back_parameter";
const UPLOAD_PATH: &str = "cgi-bin/cgi-upload";
/// Multipart field name of the restore form; not visible in the web UI scripts.
const UPLOAD_FIELD: &str = "filename";

/// UCI `zwrt_common_info.common_config`.
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct VersionInfo {
    /// Firmware version.
    #[serde(default, deserialize_with = "opt_string")]
    pub wa_inner_version: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub hardware_version: Option<String>,
    /// Customer/web UI build version.
    #[serde(default, deserialize_with = "opt_string")]
    pub web_red_version: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// UCI `zwrt_zte_mc.power`.
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct PowerSettings {
    /// Fast boot.
    #[serde(default, deserialize_with = "opt_bool")]
    pub quicken_power_on: Option<bool>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Scheduled reboot (UCI `zwrt_zte_mc.reboot_schedule`).
///
/// Mode 1 reboots weekly on `reboot_dow` at `reboot_hour1:reboot_min1`, mode 2
/// every `reboot_dod` days at `reboot_hour2:reboot_min2`. The `timeframe` hours
/// are the start of a two-hour window (0, 2, ..., 22).
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq, Eq)]
pub struct RebootSchedule {
    #[serde(default, deserialize_with = "opt_bool")]
    pub reboot_schedule_enable: Option<bool>,
    /// 1 = weekly, 2 = every N days.
    #[serde(default, deserialize_with = "opt_i64")]
    pub reboot_schedule_mode: Option<i64>,
    /// 0 = Sunday ... 6 = Saturday.
    #[serde(default, deserialize_with = "opt_i64")]
    pub reboot_dow: Option<i64>,
    #[serde(default, deserialize_with = "opt_i64")]
    pub reboot_hour1: Option<i64>,
    #[serde(default, deserialize_with = "opt_i64")]
    pub reboot_min1: Option<i64>,
    #[serde(default, deserialize_with = "opt_i64")]
    pub reboot_timeframe_hours1: Option<i64>,
    /// Interval in days, 1-30.
    #[serde(default, deserialize_with = "opt_i64")]
    pub reboot_dod: Option<i64>,
    #[serde(default, deserialize_with = "opt_i64")]
    pub reboot_hour2: Option<i64>,
    #[serde(default, deserialize_with = "opt_i64")]
    pub reboot_min2: Option<i64>,
    #[serde(default, deserialize_with = "opt_i64")]
    pub reboot_timeframe_hours2: Option<i64>,
}

impl RebootSchedule {
    /// The `deviceInfoList` the web UI sends: all values as strings.
    pub fn to_device_info_list(&self) -> Map<String, Value> {
        let mut m = Map::new();
        if let Some(e) = self.reboot_schedule_enable {
            m.insert(
                "reboot_schedule_enable".into(),
                json!(if e { "1" } else { "0" }),
            );
        }
        for (key, value) in [
            ("reboot_schedule_mode", self.reboot_schedule_mode),
            ("reboot_hour1", self.reboot_hour1),
            ("reboot_min1", self.reboot_min1),
            ("reboot_hour2", self.reboot_hour2),
            ("reboot_min2", self.reboot_min2),
            ("reboot_timeframe_hours1", self.reboot_timeframe_hours1),
            ("reboot_timeframe_hours2", self.reboot_timeframe_hours2),
            ("reboot_dow", self.reboot_dow),
            ("reboot_dod", self.reboot_dod),
        ] {
            if let Some(v) = value {
                m.insert(key.into(), json!(v.to_string()));
            }
        }
        m
    }

    fn validate(&self) -> Result<()> {
        let in_range = |v: Option<i64>, lo, hi| v.is_none_or(|v| (lo..=hi).contains(&v));
        if !in_range(self.reboot_schedule_mode, 1, 2)
            || !in_range(self.reboot_dow, 0, 6)
            || !in_range(self.reboot_dod, 1, 30)
            || !in_range(self.reboot_hour1, 0, 23)
            || !in_range(self.reboot_hour2, 0, 23)
            || !in_range(self.reboot_min1, 0, 59)
            || !in_range(self.reboot_min2, 0, 59)
            || !in_range(self.reboot_timeframe_hours1, 0, 22)
            || !in_range(self.reboot_timeframe_hours2, 0, 22)
        {
            bail!("reboot schedule value out of range");
        }
        Ok(())
    }
}

/// Throttling because of high temperature (`hightemp_datalimit_status`).
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct HighTempStatus {
    /// `"0"` = normal, `"1"` = level 2 (data rate limited), `"2"` = level 3.
    #[serde(default, deserialize_with = "opt_string")]
    pub hightemp_datalimit_status: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl HighTempStatus {
    /// 0 = normal, 2 or 3 = throttling level as shown by the web UI.
    pub fn level(&self) -> u8 {
        match self.hightemp_datalimit_status.as_deref() {
            Some("1") => 2,
            Some("2") => 3,
            _ => 0,
        }
    }
}

impl G5tsClient {
    pub async fn version_info(&self) -> Result<VersionInfo> {
        self.uci_section("zwrt_common_info", "common_config")
            .await
            .context("Failed to get version info")
    }

    pub async fn power_off(&self) -> Result<()> {
        self.send(&DevicePoweroffCommand::default())
            .await
            .context("Failed to power off")?;
        Ok(())
    }

    pub async fn reboot_device(&self) -> Result<()> {
        self.send(&RebootCommand::default())
            .await
            .context("Failed to reboot")?;
        Ok(())
    }

    /// The router reboots.
    pub async fn factory_reset(&self) -> Result<()> {
        self.send(&DeviceResetCommand::default())
            .await
            .context("Failed to reset to factory defaults")?;
        Ok(())
    }

    pub async fn device_manager_info(&self, keys: &[&str]) -> Result<Map<String, Value>> {
        self.call(&DeviceManagerGetInfoCommand {
            device_info_list: keys.iter().map(|k| k.to_string()).collect(),
        })
        .await
        .context("Failed to get device info")
    }

    pub async fn set_device_manager_info(&self, values: Map<String, Value>) -> Result<()> {
        self.send(&DeviceManagerSetInfoCommand {
            device_info_list: values,
        })
        .await
        .context("Failed to set device info")?;
        Ok(())
    }

    pub async fn high_temp_status(&self) -> Result<HighTempStatus> {
        self.call(&DeviceManagerGetInfoCommand {
            device_info_list: vec!["hightemp_datalimit_status".into()],
        })
        .await
        .context("Failed to get temperature status")
    }

    pub async fn power_settings(&self) -> Result<PowerSettings> {
        self.uci_section("zwrt_zte_mc", "power")
            .await
            .context("Failed to get power settings")
    }

    pub async fn set_fast_boot(&self, enabled: bool) -> Result<()> {
        let mut m = Map::new();
        m.insert(
            "quicken_power_on".into(),
            json!(if enabled { "1" } else { "0" }),
        );
        self.set_device_manager_info(m).await
    }

    pub async fn reboot_schedule(&self) -> Result<RebootSchedule> {
        self.uci_section("zwrt_zte_mc", "reboot_schedule")
            .await
            .context("Failed to get reboot schedule")
    }

    /// Write the reboot schedule. The web UI requires a synchronized clock to enable it.
    pub async fn set_reboot_schedule(&self, schedule: &RebootSchedule) -> Result<()> {
        schedule.validate()?;
        self.set_device_manager_info(schedule.to_device_info_list())
            .await
    }

    pub async fn prepare_config_backup(&self) -> Result<()> {
        self.send(&DeviceBackupProcCommand::default())
            .await
            .context("Failed to prepare configuration backup")?;
        Ok(())
    }

    pub async fn download_config_backup(&self) -> Result<Vec<u8>> {
        self.prepare_config_backup().await?;
        let resp = self
            .http(reqwest::Method::GET, BACKUP_PATH)
            .send()
            .await
            .context("Failed to download configuration backup")?
            .error_for_status()
            .context("Failed to download configuration backup")?;
        Ok(resp.bytes().await?.to_vec())
    }

    /// Apply a configuration file already uploaded to the router. The router reboots.
    pub async fn apply_config_restore(&self) -> Result<()> {
        self.send(&DeviceRestoreProcCommand::default())
            .await
            .context("Failed to restore configuration")?;
        Ok(())
    }

    /// Upload a configuration backup and apply it like the web UI. The router reboots.
    pub async fn restore_config_backup(&self, file_name: &str, data: &[u8]) -> Result<()> {
        let boundary = format!("----zte-cpe-rs-{:016x}", rand::random::<u64>());
        let file_name = file_name.replace(['"', '\r', '\n'], "_");
        let mut body = format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"{UPLOAD_FIELD}\"; filename=\"{file_name}\"\r\nContent-Type: application/octet-stream\r\n\r\n"
        )
        .into_bytes();
        body.extend_from_slice(data);
        body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());

        let text = self
            .http(reqwest::Method::POST, UPLOAD_PATH)
            .header(
                CONTENT_TYPE,
                format!("multipart/form-data; boundary={boundary}"),
            )
            .body(body)
            .send()
            .await
            .context("Failed to upload configuration backup")?
            .error_for_status()
            .context("Failed to upload configuration backup")?
            .text()
            .await?;
        // The upload CGI echoes the checksums of a valid backup file.
        if !(text.contains("checksum") && text.contains("sha256sum")) {
            bail!("router did not accept the configuration file");
        }
        self.apply_config_restore().await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reboot_schedule_sample() {
        let s: RebootSchedule = serde_json::from_value(json!({
            "reboot_schedule_enable": "1", "reboot_schedule_mode": "1", "reboot_dow": "2",
            "reboot_hour1": "2", "reboot_min1": "2", "reboot_timeframe_hours1": "2",
            "reboot_random_min1": "", "reboot_dod": "1", "reboot_hour2": "2", "reboot_min2": "2",
            "reboot_timeframe_hours2": "2", "reboot_random_min2": ""
        }))
        .unwrap();
        assert_eq!(s.reboot_schedule_enable, Some(true));
        assert_eq!(s.reboot_dow, Some(2));
        assert!(s.validate().is_ok());
        let list = s.to_device_info_list();
        assert_eq!(list.len(), 10);
        assert_eq!(list["reboot_schedule_enable"], json!("1"));
        assert_eq!(list["reboot_timeframe_hours2"], json!("2"));

        let bad = RebootSchedule {
            reboot_dow: Some(7),
            ..s
        };
        assert!(bad.validate().is_err());
    }

    #[test]
    fn version_sample() {
        let v: VersionInfo = serde_json::from_value(
            json!({"wa_inner_version": "111111111111", "web_red_version": "2222", "hardware_version": "HW"}),
        )
        .unwrap();
        assert_eq!(v.wa_inner_version.as_deref(), Some("111111111111"));
        assert_eq!(v.hardware_version.as_deref(), Some("HW"));
    }

    #[test]
    fn high_temp_sample() {
        let h: HighTempStatus =
            serde_json::from_value(json!({"hightemp_datalimit_status": "0"})).unwrap();
        assert_eq!(h.level(), 0);
        let h: HighTempStatus =
            serde_json::from_value(json!({"hightemp_datalimit_status": "1"})).unwrap();
        assert_eq!(h.level(), 2);
    }

    #[test]
    fn power_sample() {
        let p: PowerSettings = serde_json::from_value(json!({"quicken_power_on": "1"})).unwrap();
        assert_eq!(p.quicken_power_on, Some(true));
    }
}
