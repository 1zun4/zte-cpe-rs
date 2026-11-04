//! Mobile data: WAN interface (connect, dial mode, roaming), traffic
//! statistics, monthly limit and automatic statistics reset.

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::g5ts::commands::{
    GetWwanIfaceCommand, GetWwandstCleardayCommand, GetWwandstCommand, GetWwandstMonthlimitCommand,
    SetWwanIfaceCommand, SetWwandstCalibmonthCommand, SetWwandstCleardayCommand,
    SetWwandstMonthlimitCommand,
};
use crate::g5ts::serde_util::{opt_bool, opt_i64, opt_string, opt_u64};
use crate::g5ts::{G5tsClient, RPC_MODULE_NAME};

/// Response of `get_wwaniface`.
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct WwanIface {
    #[serde(default, deserialize_with = "opt_i64")]
    pub cid: Option<i64>,
    /// 1 = connect automatically, 0 = manual (connect with `enable`).
    #[serde(default, deserialize_with = "opt_i64")]
    pub connect_mode: Option<i64>,
    /// Manual connect switch.
    #[serde(default, deserialize_with = "opt_bool")]
    pub enable: Option<bool>,
    #[serde(default, deserialize_with = "opt_bool")]
    pub roam_enable: Option<bool>,
    /// e.g. `"ipv4_ipv6_connected"`, `"disconnected"`.
    #[serde(default, deserialize_with = "opt_string")]
    pub connect_status: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub roll_connect_status: Option<String>,
    #[serde(default, deserialize_with = "opt_i64")]
    pub connect_fail_count: Option<i64>,
    #[serde(default, deserialize_with = "opt_string")]
    pub ipv4_dev_name: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub ipv4_address: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub ipv4_gateway: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub ipv4_netmask: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub ipv4_dns_prefer: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub ipv4_dns_standby: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub ipv6_dev_name: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub ipv6_address: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub ipv6_gateway: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub ipv6_dns_prefer: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub ipv6_dns_standby: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Changes for `set_wwaniface`; `None` leaves a value unchanged.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WwanIfaceSettings {
    pub enable: Option<bool>,
    pub auto_connect: Option<bool>,
    pub roaming: Option<bool>,
}

/// Traffic counters of the mobile WAN (`get_wwandst`). The `month_*` fields
/// count since the last reset (see [`TrafficClearDay`]).
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct TrafficStats {
    #[serde(default, deserialize_with = "opt_i64")]
    pub cid: Option<i64>,
    /// Connected time in seconds.
    #[serde(default, deserialize_with = "opt_u64")]
    pub month_time: Option<u64>,
    /// Uploaded bytes.
    #[serde(default, deserialize_with = "opt_u64")]
    pub month_tx_bytes: Option<u64>,
    /// Downloaded bytes.
    #[serde(default, deserialize_with = "opt_u64")]
    pub month_rx_bytes: Option<u64>,
    #[serde(default, deserialize_with = "opt_u64")]
    pub month_tx_packets: Option<u64>,
    #[serde(default, deserialize_with = "opt_u64")]
    pub month_rx_packets: Option<u64>,
    #[serde(default, deserialize_with = "opt_u64")]
    pub month_tx_drop_packets: Option<u64>,
    #[serde(default, deserialize_with = "opt_u64")]
    pub month_rx_drop_packets: Option<u64>,
    #[serde(default, deserialize_with = "opt_u64")]
    pub month_tx_error_packets: Option<u64>,
    #[serde(default, deserialize_with = "opt_u64")]
    pub month_rx_error_packets: Option<u64>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl TrafficStats {
    pub fn month_total_bytes(&self) -> u64 {
        self.month_tx_bytes.unwrap_or(0) + self.month_rx_bytes.unwrap_or(0)
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum TrafficLimitType {
    Time = 1,
    Data = 2,
}

impl TrafficLimitType {
    fn from_code(code: Option<i64>) -> Self {
        if code == Some(1) {
            Self::Time
        } else {
            Self::Data
        }
    }
}

/// Raw response of `get_wwandst_monthlimit`.
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct RawTrafficLimit {
    #[serde(default, deserialize_with = "opt_i64")]
    pub cid: Option<i64>,
    #[serde(default, deserialize_with = "opt_bool")]
    pub enable: Option<bool>,
    /// 1 = time, 2 = data.
    #[serde(rename = "type", default, deserialize_with = "opt_i64")]
    pub limit_type: Option<i64>,
    /// Seconds for a time limit, data volume for a data limit.
    #[serde(default, deserialize_with = "opt_u64")]
    pub value: Option<u64>,
    /// Alert threshold in percent.
    #[serde(default, deserialize_with = "opt_i64")]
    pub ratio: Option<i64>,
    /// Limit reached.
    #[serde(default, deserialize_with = "opt_bool")]
    pub overflow: Option<bool>,
    #[serde(default, deserialize_with = "opt_bool")]
    pub flux_limited_disconnect: Option<bool>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrafficLimit {
    pub enabled: bool,
    pub limit_type: TrafficLimitType,
    /// Seconds for [`TrafficLimitType::Time`]; data volume as stored by the
    /// router for [`TrafficLimitType::Data`].
    pub value: u64,
    /// Alert threshold in percent.
    pub alert_percent: i32,
}

impl From<&RawTrafficLimit> for TrafficLimit {
    fn from(r: &RawTrafficLimit) -> Self {
        Self {
            enabled: r.enable.unwrap_or(false),
            limit_type: TrafficLimitType::from_code(r.limit_type),
            value: r.value.unwrap_or(0),
            alert_percent: r.ratio.and_then(|r| i32::try_from(r).ok()).unwrap_or(0),
        }
    }
}

/// Automatic monthly reset of the statistics (`get_wwandst_clearday`).
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct TrafficClearDay {
    #[serde(default, deserialize_with = "opt_i64")]
    pub cid: Option<i64>,
    #[serde(default, deserialize_with = "opt_bool")]
    pub enable: Option<bool>,
    /// Day of month.
    #[serde(default, deserialize_with = "opt_i64")]
    pub clearday: Option<i64>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl G5tsClient {
    pub async fn wwan_iface(&self) -> Result<WwanIface> {
        self.call(&GetWwanIfaceCommand::default())
            .await
            .context("Failed to get WAN interface")
    }

    pub async fn set_wwan_iface(&self, settings: WwanIfaceSettings) -> Result<()> {
        let flag = |b: Option<bool>| b.map(i32::from);
        self.send(&SetWwanIfaceCommand {
            enable: flag(settings.enable),
            connect_mode: flag(settings.auto_connect),
            roam_enable: flag(settings.roaming),
            ..Default::default()
        })
        .await
        .context("Failed to set WAN interface")?;
        Ok(())
    }

    /// Traffic counters of the current month.
    pub async fn traffic_stats(&self) -> Result<TrafficStats> {
        self.call(&GetWwandstCommand::default())
            .await
            .context("Failed to get traffic statistics")
    }

    /// Traffic counters for another `type` than the monthly one (2) the web UI uses.
    pub async fn traffic_stats_of_type(&self, stats_type: i32) -> Result<TrafficStats> {
        self.call(&GetWwandstCommand {
            stats_type,
            ..Default::default()
        })
        .await
        .context("Failed to get traffic statistics")
    }

    pub async fn traffic_limit_raw(&self) -> Result<RawTrafficLimit> {
        self.call(&GetWwandstMonthlimitCommand::default())
            .await
            .context("Failed to get traffic limit")
    }

    pub async fn traffic_limit(&self) -> Result<TrafficLimit> {
        Ok(TrafficLimit::from(&self.traffic_limit_raw().await?))
    }

    pub async fn set_traffic_limit(&self, limit: &TrafficLimit) -> Result<()> {
        if limit.enabled && !(1..=100).contains(&limit.alert_percent) {
            bail!("alert threshold must be 1-100 %");
        }
        let cmd = if limit.enabled {
            SetWwandstMonthlimitCommand {
                enable: 1,
                limit_type: Some(limit.limit_type as i32),
                value: Some(limit.value.to_string()),
                ratio: Some(limit.alert_percent),
                ..Default::default()
            }
        } else {
            SetWwandstMonthlimitCommand::default()
        };
        self.send(&cmd)
            .await
            .context("Failed to set traffic limit")?;
        Ok(())
    }

    pub async fn traffic_clear_day(&self) -> Result<TrafficClearDay> {
        self.call(&GetWwandstCleardayCommand::default())
            .await
            .context("Failed to get traffic reset day")
    }

    /// Reset the statistics every month on `day` (1-31).
    pub async fn set_traffic_clear_day(&self, enabled: bool, day: u8) -> Result<()> {
        if !(1..=31).contains(&day) {
            bail!("day must be 1-31");
        }
        self.send(&SetWwandstCleardayCommand {
            enable: enabled.into(),
            clearday: day.into(),
            ..Default::default()
        })
        .await
        .context("Failed to set traffic reset day")?;
        Ok(())
    }

    /// Correct the counter of the current month (same units as [`TrafficLimit::value`]).
    pub async fn calibrate_traffic(&self, kind: TrafficLimitType, value: u64) -> Result<()> {
        self.send(&SetWwandstCalibmonthCommand {
            source_module: RPC_MODULE_NAME,
            cid: 1,
            calib_type: kind as i32,
            value: value.to_string(),
        })
        .await
        .context("Failed to calibrate traffic statistics")?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn wwaniface_sample() {
        let w: WwanIface = serde_json::from_value(json!({
            "cid": 1, "connect_mode": 1, "enable": 0, "roam_enable": 0,
            "roll_connect_status": "init", "connect_status": "ipv4_ipv6_connected",
            "connect_fail_count": 0, "ipv4_dev_name": "wan1", "ipv4_address": "10.0.0.2",
            "ipv4_gateway": "10.0.0.1", "ipv4_netmask": "255.0.0.0",
            "ipv4_dns_prefer": "10.0.0.53", "ipv4_dns_standby": "10.0.0.54",
            "ipv6_address": "2001:db8::2", "ipv6_dns_prefer": "2001:db8::53"
        }))
        .unwrap();
        assert_eq!(w.connect_mode, Some(1));
        assert_eq!(w.enable, Some(false));
        assert_eq!(w.connect_status.as_deref(), Some("ipv4_ipv6_connected"));
        assert_eq!(w.ipv6_dns_prefer.as_deref(), Some("2001:db8::53"));
    }

    #[test]
    fn stats_sample() {
        let s: TrafficStats = serde_json::from_value(json!({
            "cid": 1, "month_time": 534070, "month_tx_bytes": 1449855266u64,
            "month_rx_bytes": 2009241050u64, "month_tx_packets": 4551400,
            "month_rx_packets": 10624937, "month_tx_drop_packets": 115,
            "month_rx_drop_packets": 115, "month_tx_error_packets": 0, "month_rx_error_packets": 1
        }))
        .unwrap();
        assert_eq!(s.month_time, Some(534070));
        assert_eq!(s.month_total_bytes(), 3459096316);
        assert_eq!(s.month_rx_error_packets, Some(1));

        let s: TrafficStats =
            serde_json::from_value(json!({"month_tx_bytes": "", "month_rx_bytes": "12"})).unwrap();
        assert_eq!(s.month_tx_bytes, None);
        assert_eq!(s.month_total_bytes(), 12);
    }

    #[test]
    fn limit_sample() {
        let r: RawTrafficLimit = serde_json::from_value(
            json!({"cid": 1, "enable": 0, "type": 2, "value": "0", "ratio": 0, "overflow": 0}),
        )
        .unwrap();
        let l = TrafficLimit::from(&r);
        assert!(!l.enabled);
        assert_eq!(l.limit_type, TrafficLimitType::Data);
        assert_eq!(r.overflow, Some(false));

        let r: RawTrafficLimit = serde_json::from_value(
            json!({"enable": "1", "type": "1", "value": "36000", "ratio": 80}),
        )
        .unwrap();
        let l = TrafficLimit::from(&r);
        assert_eq!(
            l,
            TrafficLimit {
                enabled: true,
                limit_type: TrafficLimitType::Time,
                value: 36000,
                alert_percent: 80
            }
        );
    }

    #[test]
    fn clearday_sample() {
        let c: TrafficClearDay =
            serde_json::from_value(json!({"cid": 1, "enable": 1, "clearday": 1})).unwrap();
        assert_eq!(c.enable, Some(true));
        assert_eq!(c.clearday, Some(1));
    }
}
