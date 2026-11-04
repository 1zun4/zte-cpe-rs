//! System time, SNTP and daylight saving.

use anyhow::{Context, Result};
use chrono::{Datelike, NaiveDateTime, Timelike};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::g5ts::G5tsClient;
use crate::g5ts::commands::{
    GetDstByIndexCommand, GetSntpSyncStateCommand, GetSystimeCommand, GetSystimeModeCommand,
    SetAutoTimeCommand, SetManualTimeCommand,
};
use crate::g5ts::serde_util::{opt_bool, opt_string};

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct SysTime {
    /// `YYYY-MM-DD hh:mm:ss`
    #[serde(default, deserialize_with = "opt_string")]
    pub localtime: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl SysTime {
    pub fn parse(&self) -> Option<NaiveDateTime> {
        NaiveDateTime::parse_from_str(self.localtime.as_deref()?, "%Y-%m-%d %H:%M:%S").ok()
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct SysTimeMode {
    /// `SNTP`, `NITZ`, `MANUAL` or `NULL` (not synchronized).
    #[serde(default, deserialize_with = "opt_string")]
    pub systime_mode: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct SntpSyncState {
    #[serde(default, deserialize_with = "opt_bool")]
    pub sntp_syn_done: Option<bool>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Default DST rule of a time zone. Fields are empty or missing for zones without DST.
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct DstRule {
    #[serde(default, deserialize_with = "opt_bool")]
    pub dst_enable: Option<bool>,
    /// `seq_weekday_month_hh_mm_ss`
    #[serde(default, alias = "dst_start_time", deserialize_with = "opt_string")]
    pub dst_start: Option<String>,
    #[serde(default, alias = "dst_end_time", deserialize_with = "opt_string")]
    pub dst_end: Option<String>,
    /// `hh_mm_ss`
    #[serde(default, deserialize_with = "opt_string")]
    pub dst_bias: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// UCI `zwrt_zte_sntp.settings`.
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct SntpSettings {
    /// `auto` or `manual`.
    #[serde(default, deserialize_with = "opt_string")]
    pub time_set_mode: Option<String>,
    /// Time zone index such as `"1-1"`.
    #[serde(default, deserialize_with = "opt_string")]
    pub timezone: Option<String>,
    #[serde(default, deserialize_with = "opt_bool")]
    pub dst_enable: Option<bool>,
    /// `seq_weekday_month_hh_mm_ss`
    #[serde(default, deserialize_with = "opt_string")]
    pub dst_start_time: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub dst_end_time: Option<String>,
    /// `hh_mm_ss`
    #[serde(default, deserialize_with = "opt_string")]
    pub dst_bias: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub server0: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub server1: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub server2: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub server3: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub server4: Option<String>,
    /// Predefined servers offered by the web UI (`server_list1`..`server_list7`) are kept in `extra`.
    #[serde(default, deserialize_with = "opt_string")]
    pub other_server0: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub other_server1: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub other_server2: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub other_server3: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub other_server4: Option<String>,
    #[serde(default, deserialize_with = "opt_bool")]
    pub auto_tz_dst_switch: Option<bool>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl SntpSettings {
    /// Non-empty predefined servers (`server_list1`..`server_list7`).
    pub fn server_list(&self) -> Vec<String> {
        (1..=7)
            .filter_map(|i| self.extra.get(&format!("server_list{i}")))
            .filter_map(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect()
    }
}

/// UCI `zwrt_zte_sntp.status`.
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct SntpStatus {
    /// `SNTP`, `NITZ`, `MANUAL` or `NULL`.
    #[serde(default, deserialize_with = "opt_string")]
    pub systime_mode: Option<String>,
    #[serde(default, deserialize_with = "opt_bool")]
    pub syn_done: Option<bool>,
    #[serde(default, deserialize_with = "opt_bool")]
    pub sntp_db_copied: Option<bool>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Settings for automatic (SNTP) time, see [`SetAutoTimeCommand`] for the formats.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq, Eq)]
pub struct AutoTimeSettings {
    pub timezone: String,
    pub dst_enable: bool,
    pub dst_start: String,
    pub dst_end: String,
    pub dst_bias: String,
    /// Up to three servers; a server is sent as `"Other"` plus `other_serverN` when it is
    /// not one of the predefined ones, like the web UI does.
    pub servers: [String; 3],
}

impl AutoTimeSettings {
    pub fn from_uci(s: &SntpSettings) -> Self {
        let pick = |server: &Option<String>, other: &Option<String>| match server.as_deref() {
            Some("Other") => other.clone().unwrap_or_default(),
            v => v.unwrap_or_default().to_string(),
        };
        Self {
            timezone: s.timezone.clone().unwrap_or_default(),
            dst_enable: s.dst_enable.unwrap_or(false),
            dst_start: s.dst_start_time.clone().unwrap_or_default(),
            dst_end: s.dst_end_time.clone().unwrap_or_default(),
            dst_bias: s.dst_bias.clone().unwrap_or_default(),
            servers: [
                pick(&s.server0, &s.other_server0),
                pick(&s.server1, &s.other_server1),
                pick(&s.server2, &s.other_server2),
            ],
        }
    }

    fn to_command(&self, predefined: &[String]) -> SetAutoTimeCommand {
        let split = |s: &String| {
            if s.is_empty() || predefined.contains(s) {
                (s.clone(), String::new())
            } else {
                ("Other".to_string(), s.clone())
            }
        };
        let [
            (server0, other_server0),
            (server1, other_server1),
            (server2, other_server2),
        ] = self.servers.each_ref().map(split);
        SetAutoTimeCommand {
            timezone: self.timezone.clone(),
            dst_enable: self.dst_enable,
            dst_start_time: self.dst_start.clone(),
            dst_end_time: self.dst_end.clone(),
            dst_bias: self.dst_bias.clone(),
            server0,
            server1,
            server2,
            other_server0,
            other_server1,
            other_server2,
        }
    }
}

impl G5tsClient {
    pub async fn system_time(&self) -> Result<SysTime> {
        self.call(&GetSystimeCommand {})
            .await
            .context("Failed to get system time")
    }

    pub async fn system_time_mode(&self) -> Result<SysTimeMode> {
        self.call(&GetSystimeModeCommand {})
            .await
            .context("Failed to get system time mode")
    }

    pub async fn sntp_sync_state(&self) -> Result<SntpSyncState> {
        self.call(&GetSntpSyncStateCommand {})
            .await
            .context("Failed to get SNTP sync state")
    }

    /// Default DST rule for a time zone index (e.g. `"1-1"`).
    pub async fn dst_rule(&self, timezone: &str) -> Result<DstRule> {
        self.call(&GetDstByIndexCommand {
            dst_tz: timezone.to_string(),
        })
        .await
        .context("Failed to get DST rule")
    }

    pub async fn sntp_settings(&self) -> Result<SntpSettings> {
        self.uci_section("zwrt_zte_sntp", "settings").await
    }

    pub async fn sntp_status(&self) -> Result<SntpStatus> {
        self.uci_section("zwrt_zte_sntp", "status").await
    }

    pub async fn set_auto_time(&self, settings: &AutoTimeSettings) -> Result<()> {
        let predefined = match self.sntp_settings().await {
            Ok(s) => s.server_list(),
            Err(e) => {
                log::debug!("could not read SNTP server list: {e:#}");
                Vec::new()
            }
        };
        self.send(&settings.to_command(&predefined))
            .await
            .context("Failed to set automatic time")?;
        Ok(())
    }

    /// Set the clock manually. Seconds are sent as given (the web UI always sends 0).
    pub async fn set_manual_time(&self, time: NaiveDateTime) -> Result<()> {
        self.send(&SetManualTimeCommand {
            year: time.year(),
            month: time.month(),
            day: time.day(),
            hour: time.hour(),
            minute: time.minute(),
            second: time.second(),
        })
        .await
        .context("Failed to set manual time")?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parse_getters() {
        let t: SysTime =
            serde_json::from_value(json!({"localtime": "2026-11-04 01:16:40"})).unwrap();
        assert_eq!(t.parse().unwrap().to_string(), "2026-11-04 01:16:40");
        let m: SysTimeMode = serde_json::from_value(json!({"systime_mode": "NITZ"})).unwrap();
        assert_eq!(m.systime_mode.as_deref(), Some("NITZ"));
        let s: SntpSyncState = serde_json::from_value(json!({"sntp_syn_done": "0"})).unwrap();
        assert_eq!(s.sntp_syn_done, Some(false));
        let d: DstRule = serde_json::from_value(json!({})).unwrap();
        assert!(d.dst_start.is_none());
        let d: DstRule = serde_json::from_value(json!({
            "dst_enable": "1", "dst_start_time": "5_0_3_02_00_00",
            "dst_end_time": "5_0_10_03_00_00", "dst_bias": "01_00_00"
        }))
        .unwrap();
        assert_eq!(d.dst_start.as_deref(), Some("5_0_3_02_00_00"));
        assert_eq!(d.dst_bias.as_deref(), Some("01_00_00"));
    }

    fn uci_settings() -> SntpSettings {
        serde_json::from_value(json!({
            "time_set_mode": "auto", "timezone": "1-1", "dst_enable": "1",
            "dst_start_time": "5_0_3_02_00_00", "dst_end_time": "5_0_10_03_00_00", "dst_bias": "01_00_00",
            "server0": "pool.ntp.org", "server1": "Other", "server2": "", "server3": "", "server4": "",
            "server_list1": "pool.ntp.org", "server_list2": "time.example.org", "server_list3": "",
            "server_list4": "", "server_list5": "", "server_list6": "", "server_list7": "",
            "other_server0": "", "other_server1": "ntp.example.org", "other_server2": "",
            "other_server3": "", "other_server4": "", "auto_tz_dst_switch": "0"
        }))
        .unwrap()
    }

    #[test]
    fn parse_uci() {
        let s = uci_settings();
        assert_eq!(s.dst_enable, Some(true));
        assert_eq!(s.server_list(), vec!["pool.ntp.org", "time.example.org"]);
        let st: SntpStatus = serde_json::from_value(json!({
            "systime_mode": "NITZ", "syn_done": "1", "sntp_db_copied": "1"
        }))
        .unwrap();
        assert_eq!(st.syn_done, Some(true));
    }

    #[test]
    fn auto_time_roundtrip() {
        let s = uci_settings();
        let a = AutoTimeSettings::from_uci(&s);
        assert_eq!(
            a.servers,
            [
                "pool.ntp.org".to_string(),
                "ntp.example.org".into(),
                String::new()
            ]
        );
        let cmd = serde_json::to_value(a.to_command(&s.server_list())).unwrap();
        assert_eq!(cmd["server0"], "pool.ntp.org");
        assert_eq!(cmd["server1"], "Other");
        assert_eq!(cmd["other_server1"], "ntp.example.org");
        assert_eq!(cmd["server2"], "");
        assert_eq!(cmd["dst_enable"], "1");
    }
}
