//! `zwrt_wms`: SMS storage, sending and settings.
//!
//! Text fields are hex-encoded UTF-16 and then AES-GCM encrypted; see
//! [`crate::g5ts::sms`] for the codec.

use serde::Serialize;

#[derive(Serialize, Default, Debug, Clone)]
pub struct GetSmsParameterCommand {}
ubus_command!(GetSmsParameterCommand => "zwrt_wms", "zte_wms_get_parameter");

/// Completion via `zwrt_wms_get_cmd_status` (cmd 3).
#[derive(Serialize, Debug, Clone)]
pub struct SetSmsParameterCommand {
    /// `"twelve_hours"`, `"one_day"`, `"one_week"` or `"largest"`.
    pub tp_validity_period: &'static str,
    pub sca: String,
    /// `"1"` to request delivery reports.
    pub status_report_on: &'static str,
    /// Always 1 (device memory) in the web UI.
    pub mem_store: i32,
}
ubus_command!(SetSmsParameterCommand => "zwrt_wms", "zte_wms_set_parameter");

#[derive(Serialize, Debug, Clone)]
pub struct GetSmsDataCommand {
    pub page: u32,
    pub data_per_page: u32,
    /// 1 = device memory, 0 = SIM.
    pub mem_store: i32,
    /// Tag filter: 0 to 4 for a single tag, 10 for all.
    pub tags: i32,
    pub order_by: &'static str,
}

impl Default for GetSmsDataCommand {
    fn default() -> Self {
        Self {
            page: 0,
            data_per_page: 500,
            mem_store: 1,
            tags: 10,
            order_by: "order by id desc",
        }
    }
}
ubus_command!(GetSmsDataCommand => "zwrt_wms", "zte_libwms_get_sms_data");

#[derive(Serialize, Debug, Clone)]
pub struct GetSmsStatusReportsCommand {
    pub page: u32,
    pub data_per_page: u32,
}

impl Default for GetSmsStatusReportsCommand {
    fn default() -> Self {
        Self {
            page: 0,
            data_per_page: 500,
        }
    }
}
ubus_command!(GetSmsStatusReportsCommand => "zwrt_wms", "zwrt_wms_get_status_rpt_data");

/// Completion via `zwrt_wms_get_cmd_status` (cmd 4).
#[derive(Serialize, Debug, Clone)]
pub struct SendSmsCommand {
    /// Encrypted recipient number.
    pub number: String,
    /// `YY;MM;DD;hh;mm;ss;±tz` local time.
    pub sms_time: String,
    /// Encrypted hex-UTF-16 message body.
    pub message_body: String,
    /// Draft ID being sent, or `"-1"` for a new message.
    pub id: String,
    /// `"GSM7_default"` or `"UNICODE"`.
    pub encode_type: &'static str,
}
ubus_command!(SendSmsCommand => "zwrt_wms", "zte_libwms_send_sms");

/// Draft. Completion via `zwrt_wms_get_cmd_status` (cmd 5).
#[derive(Serialize, Debug, Clone)]
pub struct WriteSmsCommand {
    /// Encrypted hex-UTF-16 message body.
    pub message: String,
    /// Encrypted recipient list, each number followed by `;`.
    pub number: String,
    /// Existing draft ID to overwrite, or -1.
    pub index: i64,
    pub encode_type: &'static str,
    pub sms_time: String,
    /// Group ID for drafts addressed to several numbers, else empty.
    pub draft_group_id: String,
}
ubus_command!(WriteSmsCommand => "zwrt_wms", "zwrt_wms_write_sms");

/// `id` is `"1;2;3;"`. Completion via cmd 6.
#[derive(Serialize, Debug, Clone)]
pub struct DeleteSmsCommand {
    pub id: String,
}
ubus_command!(DeleteSmsCommand => "zwrt_wms", "zwrt_wms_delete_sms");

/// The web UI only uses `tag: 0` (mark read).
#[derive(Serialize, Debug, Clone)]
pub struct ModifySmsTagCommand {
    /// `"1;2;3;"`
    pub id: String,
    pub tag: i32,
}
ubus_command!(ModifySmsTagCommand => "zwrt_wms", "zwrt_wms_modify_tag");

#[derive(Serialize, Default, Debug, Clone)]
pub struct GetSmsCapacityCommand {}
ubus_command!(GetSmsCapacityCommand => "zwrt_wms", "zwrt_wms_get_wms_capacity");

/// `sms_cmd`: 1 = init/ready, 3 = set settings, 4 = send, 5 = save draft, 6 = delete.
/// `sms_cmd_status_result` in the response: 1 = in progress, 2 = failed, 3 = done.
#[derive(Serialize, Debug, Clone)]
pub struct GetSmsCmdStatusCommand {
    pub sms_cmd: i32,
}
ubus_command!(GetSmsCmdStatusCommand => "zwrt_wms", "zwrt_wms_get_cmd_status");
