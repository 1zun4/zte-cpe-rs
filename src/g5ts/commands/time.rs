//! `zwrt_sntp`: system time, SNTP and daylight saving.

use serde::Serialize;

/// Local time as `YYYY-MM-DD hh:mm:ss`.
#[derive(Serialize, Default, Debug, Clone)]
pub struct GetSystimeCommand {}
ubus_command!(GetSystimeCommand => "zwrt_sntp", "get_systime");

/// `SNTP`, `NITZ`, `MANUAL` or `NULL`.
#[derive(Serialize, Default, Debug, Clone)]
pub struct GetSystimeModeCommand {}
ubus_command!(GetSystimeModeCommand => "zwrt_sntp", "get_systime_mode");

#[derive(Serialize, Default, Debug, Clone)]
pub struct GetSntpSyncStateCommand {}
ubus_command!(GetSntpSyncStateCommand => "zwrt_sntp", "get_sync_state");

#[derive(Serialize, Debug, Clone)]
pub struct GetDstByIndexCommand {
    /// Time zone index as stored in UCI `zwrt_zte_sntp.settings.timezone`, e.g. `"1-1"`.
    pub dst_tz: String,
}
ubus_command!(GetDstByIndexCommand => "zwrt_sntp", "get_dst_by_index");

/// DST rules are `seq_weekday_month_hh_mm_ss` (e.g. `5_0_3_02_00_00` = last Sunday of
/// March, 02:00) and the bias is `hh_mm_ss`. All DST fields are empty for zones without DST.
#[derive(Serialize, Debug, Clone, Default)]
pub struct SetAutoTimeCommand {
    pub timezone: String,
    #[serde(serialize_with = "crate::g5ts::serde_util::bool_str01")]
    pub dst_enable: bool,
    pub dst_start_time: String,
    pub dst_end_time: String,
    pub dst_bias: String,
    /// Server or `"Other"` to use `other_server0`, empty for none.
    pub server0: String,
    pub server1: String,
    pub server2: String,
    pub other_server0: String,
    pub other_server1: String,
    pub other_server2: String,
}
ubus_command!(SetAutoTimeCommand => "zwrt_sntp", "set_auto_time");

/// Local time.
#[derive(Serialize, Debug, Clone)]
pub struct SetManualTimeCommand {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
}
ubus_command!(SetManualTimeCommand => "zwrt_sntp", "set_manual_time");

#[cfg(test)]
mod tests {
    use super::*;
    use crate::g5ts::commands::UbusCommand;
    use serde_json::json;

    fn check<C: UbusCommand>(cmd: C, method: &str, args: serde_json::Value) {
        assert_eq!(cmd.module(), "zwrt_sntp");
        assert_eq!(cmd.method(), method);
        assert_eq!(serde_json::to_value(&cmd).unwrap(), args);
    }

    #[test]
    fn commands() {
        check(GetSystimeCommand {}, "get_systime", json!({}));
        check(GetSystimeModeCommand {}, "get_systime_mode", json!({}));
        check(GetSntpSyncStateCommand {}, "get_sync_state", json!({}));
        check(
            GetDstByIndexCommand {
                dst_tz: "1-1".into(),
            },
            "get_dst_by_index",
            json!({"dst_tz": "1-1"}),
        );
        check(
            SetAutoTimeCommand {
                timezone: "1-1".into(),
                dst_enable: true,
                dst_start_time: "5_0_3_02_00_00".into(),
                dst_end_time: "5_0_10_03_00_00".into(),
                dst_bias: "01_00_00".into(),
                server0: "pool.ntp.org".into(),
                server1: "Other".into(),
                server2: String::new(),
                other_server0: String::new(),
                other_server1: "ntp.example.org".into(),
                other_server2: String::new(),
            },
            "set_auto_time",
            json!({
                "timezone": "1-1", "dst_enable": "1",
                "dst_start_time": "5_0_3_02_00_00", "dst_end_time": "5_0_10_03_00_00", "dst_bias": "01_00_00",
                "server0": "pool.ntp.org", "server1": "Other", "server2": "",
                "other_server0": "", "other_server1": "ntp.example.org", "other_server2": ""
            }),
        );
        check(
            SetManualTimeCommand {
                year: 2026,
                month: 11,
                day: 4,
                hour: 1,
                minute: 2,
                second: 0,
            },
            "set_manual_time",
            json!({"year": 2026, "month": 11, "day": 4, "hour": 1, "minute": 2, "second": 0}),
        );
    }
}
