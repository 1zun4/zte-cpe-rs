//! SMS: list, send, save drafts, delete, mark read, settings and capacity.
//!
//! ## Wire format
//! - Text is UTF-16 code units written as 4 upper-case hex digits each
//!   (`"Hi"` → `"00480069"`), then AES-GCM encrypted with the session key.
//! - Numbers are AES-GCM encrypted. If UCI `zwrt_wms.config.zte_wms_number_encode`
//!   is not `"0"`, received numbers are also hex-UTF-16.
//! - Dates are `YY,MM,DD,hh,mm,ss,±tz` with the zone in quarter hours.
//! - Send, delete, save-draft and set-settings are asynchronous: the router
//!   reports the outcome through `zwrt_wms_get_cmd_status`.

use std::time::Duration;

use anyhow::{Context, Result, anyhow, bail};
use chrono::{DateTime, FixedOffset, Local, NaiveDate, Offset, TimeZone};
use serde::{Deserialize, Serialize};

use crate::g5ts::G5tsClient;
use crate::g5ts::commands::{
    DeleteSmsCommand, GetSmsCapacityCommand, GetSmsCmdStatusCommand, GetSmsDataCommand,
    GetSmsParameterCommand, GetSmsStatusReportsCommand, ModifySmsTagCommand, SendSmsCommand,
    SetSmsParameterCommand, WriteSmsCommand,
};
use crate::g5ts::serde_util::{opt_i64, opt_string};
use crate::{SmsCapacity, SmsFilter, SmsMessage, SmsSettings, SmsStorage, SmsTag, SmsValidity};

const CMD_TIMEOUT: Duration = Duration::from_secs(60);
const CMD_POLL_INTERVAL: Duration = Duration::from_secs(1);

/// Asynchronous SMS command IDs for `zwrt_wms_get_cmd_status`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum SmsCmd {
    Init = 1,
    SetSettings = 3,
    Send = 4,
    SaveDraft = 5,
    Delete = 6,
}

#[derive(Deserialize, Serialize, Debug, Clone)]
pub struct RawSmsMessage {
    #[serde(default, deserialize_with = "opt_i64")]
    pub id: Option<i64>,
    #[serde(default)]
    pub number: String,
    #[serde(default)]
    pub content: String,
    #[serde(default)]
    pub date: String,
    #[serde(default, deserialize_with = "opt_string")]
    pub tag: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub draft_group_id: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub mem_store: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub received_all_concat_sms: Option<String>,
}

#[derive(Deserialize, Debug, Clone, Default)]
struct RawSmsList {
    #[serde(default, deserialize_with = "crate::g5ts::serde_util::lenient_vec")]
    messages: Vec<RawSmsMessage>,
}

#[derive(Deserialize, Debug, Clone, Default)]
struct WmsConfig {
    #[serde(default, deserialize_with = "opt_string")]
    zte_wms_number_encode: Option<String>,
}

#[derive(Deserialize, Debug, Clone)]
struct RawSmsParameter {
    #[serde(default, deserialize_with = "opt_string")]
    sca: Option<String>,
    #[serde(default, deserialize_with = "opt_i64")]
    tp_validity_period: Option<i64>,
    #[serde(default, deserialize_with = "opt_i64")]
    status_report_on: Option<i64>,
}

#[derive(Deserialize, Debug, Clone, Default)]
struct RawSmsCapacity {
    #[serde(default, deserialize_with = "opt_i64")]
    sms_nv_total: Option<i64>,
    #[serde(default, deserialize_with = "opt_i64")]
    sms_nv_rev_total: Option<i64>,
    #[serde(default, deserialize_with = "opt_i64")]
    sms_nv_send_total: Option<i64>,
    #[serde(default, deserialize_with = "opt_i64")]
    sms_nv_draftbox_total: Option<i64>,
    #[serde(default, deserialize_with = "opt_i64")]
    sms_dev_unread_num: Option<i64>,
    #[serde(default, deserialize_with = "opt_i64")]
    sms_sim_total: Option<i64>,
    #[serde(default, deserialize_with = "opt_i64")]
    sms_sim_rev_total: Option<i64>,
    #[serde(default, deserialize_with = "opt_i64")]
    sms_sim_send_total: Option<i64>,
    #[serde(default, deserialize_with = "opt_i64")]
    sms_sim_draftbox_total: Option<i64>,
    #[serde(default, deserialize_with = "opt_i64")]
    sms_sim_unread_num: Option<i64>,
}

#[derive(Deserialize, Debug, Clone, Copy)]
pub struct SmsCmdStatus {
    #[serde(default, deserialize_with = "opt_i64")]
    pub sms_cmd: Option<i64>,
    /// 1 = in progress, 2 = failed, 3 = done.
    #[serde(default, deserialize_with = "opt_i64")]
    pub sms_cmd_status_result: Option<i64>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct SmsStatusReport {
    pub id: u64,
    pub number: String,
    /// Report text as sent by the network (not hex-decoded).
    pub content: String,
    pub timestamp: Option<DateTime<FixedOffset>>,
}

/// GSM 03.38 basic characters (as UTF-16 code units) the web UI treats as 7-bit.
const GSM7_TABLE: &[u16] = &[
    0x000A, 0x000C, 0x000D, 0x0020, 0x0021, 0x0022, 0x0023, 0x0024, 0x0025, 0x0026, 0x0027, 0x0028,
    0x0029, 0x002A, 0x002B, 0x002C, 0x002D, 0x002E, 0x002F, 0x0030, 0x0031, 0x0032, 0x0033, 0x0034,
    0x0035, 0x0036, 0x0037, 0x0038, 0x0039, 0x003A, 0x003B, 0x003C, 0x003D, 0x003E, 0x003F, 0x0040,
    0x0041, 0x0042, 0x0043, 0x0044, 0x0045, 0x0046, 0x0047, 0x0048, 0x0049, 0x004A, 0x004B, 0x004C,
    0x004D, 0x004E, 0x004F, 0x0050, 0x0051, 0x0052, 0x0053, 0x0054, 0x0055, 0x0056, 0x0057, 0x0058,
    0x0059, 0x005A, 0x005B, 0x005C, 0x005D, 0x005E, 0x005F, 0x0061, 0x0062, 0x0063, 0x0064, 0x0065,
    0x0066, 0x0067, 0x0068, 0x0069, 0x006A, 0x006B, 0x006C, 0x006D, 0x006E, 0x006F, 0x0070, 0x0071,
    0x0072, 0x0073, 0x0074, 0x0075, 0x0076, 0x0077, 0x0078, 0x0079, 0x007A, 0x007B, 0x007C, 0x007D,
    0x007E, 0x00A0, 0x00A1, 0x00A3, 0x00A4, 0x00A5, 0x00A7, 0x00BF, 0x00C4, 0x00C5, 0x00C6, 0x00C7,
    0x00C9, 0x00D1, 0x00D6, 0x00D8, 0x00DC, 0x00DF, 0x00E0, 0x00E4, 0x00E5, 0x00E6, 0x00E8, 0x00E9,
    0x00EC, 0x00F1, 0x00F2, 0x00F6, 0x00F8, 0x00F9, 0x00FC, 0x0393, 0x0394, 0x0398, 0x039B, 0x039E,
    0x03A0, 0x03A3, 0x03A6, 0x03A8, 0x03A9, 0x20AC,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmsEncoding {
    Gsm7,
    Unicode,
}

impl SmsEncoding {
    /// Detect the encoding like the web UI's `getEncodeType`.
    pub fn detect(message: &str) -> Self {
        if message.encode_utf16().all(|u| GSM7_TABLE.contains(&u)) {
            SmsEncoding::Gsm7
        } else {
            SmsEncoding::Unicode
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            SmsEncoding::Gsm7 => "GSM7_default",
            SmsEncoding::Unicode => "UNICODE",
        }
    }
}

/// Encode text as 4-hex-digit UTF-16 code units.
///
/// The web UI writes characters outside the BMP as one 5-digit code point,
/// which its own decoder can't read back. We send proper surrogate pairs instead.
pub fn encode_sms_text(text: &str) -> String {
    text.encode_utf16().map(|u| format!("{u:04X}")).collect()
}

/// Decode 4-hex-digit UTF-16 code units. Tabs and NULs are dropped like in the web UI.
pub fn decode_sms_text(hex: &str) -> String {
    let units: Vec<u16> = hex
        .as_bytes()
        .chunks(4)
        .filter_map(|c| std::str::from_utf8(c).ok())
        .filter_map(|c| u16::from_str_radix(c, 16).ok())
        .filter(|u| *u != 0x0009 && *u != 0x0000)
        .collect();
    String::from_utf16_lossy(&units)
}

/// Parse `YY,MM,DD,hh,mm,ss,±tz` (zone in quarter hours).
pub fn parse_sms_date(date: &str) -> Option<DateTime<FixedOffset>> {
    let parts: Vec<&str> = date.split([',', ';']).map(str::trim).collect();
    if parts.len() < 6 {
        return None;
    }
    let num = |i: usize| parts[i].parse::<u32>().ok();
    let year = 2000 + num(0)? as i32;
    let naive =
        NaiveDate::from_ymd_opt(year, num(1)?, num(2)?)?.and_hms_opt(num(3)?, num(4)?, num(5)?)?;
    let quarters: i32 = parts.get(6).and_then(|z| z.parse().ok()).unwrap_or(0);
    let offset = FixedOffset::east_opt(quarters * 15 * 60)?;
    offset.from_local_datetime(&naive).single()
}

/// Format a local time as `YY;MM;DD;hh;mm;ss;±h` like the web UI's `getCurrentTimeString`.
pub fn format_sms_time<Tz: TimeZone>(time: &DateTime<Tz>) -> String {
    let offset_secs = time.offset().fix().local_minus_utc();
    let hours = offset_secs / 3600;
    let tz = if offset_secs > 0 {
        format!("+{hours}")
    } else {
        format!("{hours}")
    };
    format!("{};{}", time.naive_local().format("%y;%m;%d;%H;%M;%S"), tz)
}

fn join_ids(ids: &[u64]) -> String {
    ids.iter().map(|id| format!("{id};")).collect()
}

fn tag_from_code(code: &str) -> SmsTag {
    match code {
        "1" => SmsTag::Unread,
        "2" => SmsTag::Sent,
        "3" => SmsTag::SendFailed,
        "4" => SmsTag::Draft,
        _ => SmsTag::Read,
    }
}

fn tag_code(tag: SmsTag) -> i32 {
    match tag {
        SmsTag::Read => 0,
        SmsTag::Unread => 1,
        SmsTag::Sent => 2,
        SmsTag::SendFailed => 3,
        SmsTag::Draft => 4,
    }
}

fn validity_from_code(code: Option<i64>) -> SmsValidity {
    match code {
        Some(167) => SmsValidity::OneDay,
        Some(173) => SmsValidity::OneWeek,
        Some(244) | Some(255) => SmsValidity::Largest,
        _ => SmsValidity::TwelveHours,
    }
}

fn validity_name(v: SmsValidity) -> &'static str {
    match v {
        SmsValidity::TwelveHours => "twelve_hours",
        SmsValidity::OneDay => "one_day",
        SmsValidity::OneWeek => "one_week",
        SmsValidity::Largest => "largest",
    }
}

fn count(v: Option<i64>) -> u32 {
    v.and_then(|n| u32::try_from(n).ok()).unwrap_or(0)
}

impl G5tsClient {
    pub async fn sms_settings(&self) -> Result<SmsSettings> {
        let raw: RawSmsParameter = self
            .call(&GetSmsParameterCommand::default())
            .await
            .context("Failed to get SMS settings")?;
        Ok(SmsSettings {
            validity: validity_from_code(raw.tp_validity_period),
            center_number: raw.sca.unwrap_or_default(),
            delivery_report: raw.status_report_on == Some(1),
        })
    }

    pub async fn set_sms_settings(&self, settings: &SmsSettings) -> Result<()> {
        self.send(&SetSmsParameterCommand {
            tp_validity_period: validity_name(settings.validity),
            sca: settings.center_number.clone(),
            status_report_on: if settings.delivery_report { "1" } else { "0" },
            mem_store: 1,
        })
        .await
        .context("Failed to set SMS settings")?;
        self.wait_sms_cmd(SmsCmd::SetSettings).await
    }

    pub async fn sms_messages(&self, filter: SmsFilter) -> Result<Vec<SmsMessage>> {
        let raw: RawSmsList = self
            .call(&GetSmsDataCommand {
                data_per_page: filter.limit.unwrap_or(500),
                mem_store: match filter.storage {
                    SmsStorage::Device => 1,
                    SmsStorage::Sim => 0,
                },
                tags: filter.tag.map(tag_code).unwrap_or(10),
                ..Default::default()
            })
            .await
            .context("Failed to get SMS messages")?;

        let number_hex = self.sms_number_hex_encoded().await;
        raw.messages
            .into_iter()
            .map(|m| self.decode_sms(m, number_hex))
            .collect()
    }

    /// Without decrypting or decoding.
    pub async fn sms_messages_raw(
        &self,
        command: &GetSmsDataCommand,
    ) -> Result<Vec<RawSmsMessage>> {
        let raw: RawSmsList = self
            .call(command)
            .await
            .context("Failed to get SMS messages")?;
        Ok(raw.messages)
    }

    pub async fn sms_status_reports(&self) -> Result<Vec<SmsStatusReport>> {
        let raw: RawSmsList = self
            .call(&GetSmsStatusReportsCommand::default())
            .await
            .context("Failed to get SMS status reports")?;
        let number_hex = self.sms_number_hex_encoded().await;
        raw.messages
            .into_iter()
            .map(|m| {
                Ok(SmsStatusReport {
                    id: sms_id(&m)?,
                    number: self.decode_number(&m.number, number_hex)?,
                    content: self.decrypt(&m.content)?,
                    timestamp: parse_sms_date(&m.date),
                })
            })
            .collect()
    }

    pub async fn send_sms(&self, numbers: &[String], message: &str) -> Result<()> {
        if numbers.is_empty() {
            bail!("no recipient given");
        }
        let encoding = SmsEncoding::detect(message);
        for number in numbers {
            self.send(&SendSmsCommand {
                number: self.encrypt(number)?,
                sms_time: format_sms_time(&Local::now()),
                message_body: self.encrypt(&encode_sms_text(message))?,
                id: "-1".to_string(),
                encode_type: encoding.as_str(),
            })
            .await
            .with_context(|| format!("Failed to send SMS to {number}"))?;
            self.wait_sms_cmd(SmsCmd::Send)
                .await
                .with_context(|| format!("Sending SMS to {number} failed"))?;
        }
        Ok(())
    }

    /// `replace` overwrites an existing draft.
    pub async fn save_sms_draft(
        &self,
        numbers: &[String],
        message: &str,
        replace: Option<u64>,
    ) -> Result<()> {
        let recipients: String = numbers.iter().map(|n| format!("{n};")).collect();
        self.send(&WriteSmsCommand {
            message: self.encrypt(&encode_sms_text(message))?,
            number: self.encrypt(&recipients)?,
            index: replace.map(|id| id as i64).unwrap_or(-1),
            encode_type: SmsEncoding::detect(message).as_str(),
            sms_time: format_sms_time(&Local::now()),
            draft_group_id: String::new(),
        })
        .await
        .context("Failed to save SMS draft")?;
        self.wait_sms_cmd(SmsCmd::SaveDraft).await
    }

    pub async fn delete_sms(&self, ids: &[u64]) -> Result<()> {
        if ids.is_empty() {
            return Ok(());
        }
        self.send(&DeleteSmsCommand { id: join_ids(ids) })
            .await
            .context("Failed to delete SMS")?;
        self.wait_sms_cmd(SmsCmd::Delete).await
    }

    pub async fn mark_sms_read(&self, ids: &[u64]) -> Result<()> {
        if ids.is_empty() {
            return Ok(());
        }
        self.send(&ModifySmsTagCommand {
            id: join_ids(ids),
            tag: 0,
        })
        .await
        .context("Failed to mark SMS as read")?;
        Ok(())
    }

    pub async fn sms_capacity(&self) -> Result<SmsCapacity> {
        let r: RawSmsCapacity = self
            .call(&GetSmsCapacityCommand::default())
            .await
            .context("Failed to get SMS capacity")?;
        Ok(SmsCapacity {
            device_total: count(r.sms_nv_total),
            device_received: count(r.sms_nv_rev_total),
            device_sent: count(r.sms_nv_send_total),
            device_drafts: count(r.sms_nv_draftbox_total),
            device_unread: count(r.sms_dev_unread_num),
            sim_total: count(r.sms_sim_total),
            sim_received: count(r.sms_sim_rev_total),
            sim_sent: count(r.sms_sim_send_total),
            sim_drafts: count(r.sms_sim_draftbox_total),
            sim_unread: count(r.sms_sim_unread_num),
        })
    }

    /// `true` once the SMS subsystem has finished initializing.
    pub async fn sms_ready(&self) -> Result<bool> {
        Ok(self
            .sms_cmd_status(SmsCmd::Init)
            .await?
            .sms_cmd_status_result
            == Some(3))
    }

    pub async fn sms_cmd_status(&self, cmd: SmsCmd) -> Result<SmsCmdStatus> {
        self.call(&GetSmsCmdStatusCommand {
            sms_cmd: cmd as i32,
        })
        .await
        .context("Failed to get SMS command status")
    }

    async fn wait_sms_cmd(&self, cmd: SmsCmd) -> Result<()> {
        let deadline = tokio::time::Instant::now() + CMD_TIMEOUT;
        loop {
            tokio::time::sleep(CMD_POLL_INTERVAL).await;
            match self.sms_cmd_status(cmd).await?.sms_cmd_status_result {
                Some(3) => return Ok(()),
                Some(2) => bail!("router reported failure for SMS command {cmd:?}"),
                _ if tokio::time::Instant::now() >= deadline => {
                    bail!("timed out waiting for SMS command {cmd:?}")
                }
                _ => {}
            }
        }
    }

    /// Whether received numbers are hex-UTF-16 on top of the encryption.
    async fn sms_number_hex_encoded(&self) -> bool {
        match self.uci_section::<WmsConfig>("zwrt_wms", "config").await {
            Ok(cfg) => cfg.zte_wms_number_encode.as_deref() != Some("0"),
            Err(e) => {
                log::debug!("could not read zwrt_wms config, assuming plain numbers: {e:#}");
                false
            }
        }
    }

    fn decode_number(&self, encrypted: &str, hex: bool) -> Result<String> {
        let plain = self
            .decrypt(encrypted)
            .context("Failed to decrypt SMS number")?;
        Ok(if hex && looks_like_hex16(&plain) {
            decode_sms_text(&plain)
        } else {
            plain
        })
    }

    fn decode_sms(&self, m: RawSmsMessage, number_hex: bool) -> Result<SmsMessage> {
        let content = self
            .decrypt(&m.content)
            .context("Failed to decrypt SMS content")?;
        Ok(SmsMessage {
            id: sms_id(&m)?,
            number: self.decode_number(&m.number, number_hex)?,
            content: decode_sms_text(&content),
            timestamp: parse_sms_date(&m.date),
            tag: tag_from_code(m.tag.as_deref().unwrap_or("0")),
            storage: match m.mem_store.as_deref() {
                Some("sim") | Some("0") => SmsStorage::Sim,
                _ => SmsStorage::Device,
            },
            group_id: m.draft_group_id.filter(|g| !g.is_empty()),
            complete: m.received_all_concat_sms.as_deref() != Some("0"),
        })
    }
}

fn sms_id(m: &RawSmsMessage) -> Result<u64> {
    m.id.and_then(|id| u64::try_from(id).ok())
        .ok_or_else(|| anyhow!("SMS without valid id"))
}

fn looks_like_hex16(s: &str) -> bool {
    !s.is_empty() && s.len().is_multiple_of(4) && s.bytes().all(|b| b.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_roundtrip() {
        for text in ["Hello", "Grüße äöü ß €", "Emoji 😀 ok", "line\nbreak", ""] {
            assert_eq!(decode_sms_text(&encode_sms_text(text)), text);
        }
        assert_eq!(encode_sms_text("Hi"), "00480069");
        assert_eq!(encode_sms_text("😀"), "D83DDE00");
        assert_eq!(decode_sms_text("0048000900690000"), "Hi");
    }

    #[test]
    fn encoding_detection() {
        assert_eq!(
            SmsEncoding::detect("Hello World 123 äöü"),
            SmsEncoding::Gsm7
        );
        assert_eq!(SmsEncoding::detect("{[€]}"), SmsEncoding::Gsm7);
        assert_eq!(SmsEncoding::detect("Привет"), SmsEncoding::Unicode);
        assert_eq!(SmsEncoding::detect("ok 😀"), SmsEncoding::Unicode);
        assert_eq!(SmsEncoding::detect(""), SmsEncoding::Gsm7);
    }

    #[test]
    fn date_parsing() {
        let d = parse_sms_date("26,08,24,01,32,59,+8").unwrap();
        assert_eq!(d.to_rfc3339(), "2026-08-24T01:32:59+02:00");
        let d = parse_sms_date("25;12;31;23;59;00;-4").unwrap();
        assert_eq!(d.to_rfc3339(), "2025-12-31T23:59:00-01:00");
        assert!(parse_sms_date("").is_none());
        assert!(parse_sms_date("26,13,01,00,00,00,+0").is_none());
    }

    #[test]
    fn time_formatting() {
        let t = FixedOffset::east_opt(2 * 3600)
            .unwrap()
            .with_ymd_and_hms(2026, 3, 5, 7, 8, 9)
            .unwrap();
        assert_eq!(format_sms_time(&t), "26;03;05;07;08;09;+2");
        let t = FixedOffset::east_opt(-5 * 3600)
            .unwrap()
            .with_ymd_and_hms(2026, 3, 5, 7, 8, 9)
            .unwrap();
        assert_eq!(format_sms_time(&t), "26;03;05;07;08;09;-5");
        let t = FixedOffset::east_opt(0)
            .unwrap()
            .with_ymd_and_hms(2026, 3, 5, 7, 8, 9)
            .unwrap();
        assert_eq!(format_sms_time(&t), "26;03;05;07;08;09;0");
    }

    #[test]
    fn helpers() {
        assert_eq!(join_ids(&[1, 22, 3]), "1;22;3;");
        assert_eq!(tag_from_code("1"), SmsTag::Unread);
        assert_eq!(tag_code(SmsTag::Draft), 4);
        assert_eq!(validity_from_code(Some(255)), SmsValidity::Largest);
        assert_eq!(validity_from_code(Some(143)), SmsValidity::TwelveHours);
        assert!(looks_like_hex16("002B0034"));
        assert!(!looks_like_hex16("+4917"));
    }
}
