use crate::cli::client::Client;
use anyhow::{Context, Result, bail};
use chrono::NaiveDateTime;
use clap::Subcommand;
use zte_cpe_rs::g5ts::time::AutoTimeSettings;

use crate::cli::args::SwitchState;
use crate::cli::output::{ok, print_json};

#[derive(Subcommand, Debug, Clone, PartialEq, Eq)]
pub enum Cmd {
    /// Show the current local time
    Now {
        #[arg(long)]
        pretty: bool,
    },
    /// Show the time source (SNTP, NITZ, MANUAL, NULL)
    Mode {
        #[arg(long)]
        pretty: bool,
    },
    /// Show whether SNTP has synchronized
    SyncState {
        #[arg(long)]
        pretty: bool,
    },
    /// Show the SNTP settings
    Settings {
        #[arg(long)]
        pretty: bool,
    },
    /// Show the time status
    Status {
        #[arg(long)]
        pretty: bool,
    },
    /// Show the default DST rule of a time zone index (e.g. 1-1)
    Dst {
        timezone: String,
        #[arg(long)]
        pretty: bool,
    },
    /// Use SNTP time; unspecified options keep their current values
    SetAuto {
        /// Time zone index (e.g. 1-1); also loads its default DST rule
        #[arg(long)]
        timezone: Option<String>,
        #[arg(long, value_enum)]
        dst: Option<SwitchState>,
        /// seq_weekday_month_hh_mm_ss, e.g. 5_0_3_02_00_00
        #[arg(long)]
        dst_start: Option<String>,
        #[arg(long)]
        dst_end: Option<String>,
        /// hh_mm_ss
        #[arg(long)]
        dst_bias: Option<String>,
        /// Up to three NTP servers, replaces the current list
        #[arg(long = "server", num_args = 1..=3)]
        servers: Option<Vec<String>>,
    },
    /// Set the clock manually (local time, "YYYY-MM-DD HH:MM[:SS]")
    SetManual { time: String },
}

fn parse_time(s: &str) -> Result<NaiveDateTime> {
    NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S")
        .or_else(|_| NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M"))
        .with_context(|| format!("invalid time {s:?}, expected YYYY-MM-DD HH:MM[:SS]"))
}

pub async fn run(client: &mut Client, cmd: Cmd) -> Result<()> {
    let client = client.g5ts()?;
    match cmd {
        Cmd::Now { pretty } => print_json(&client.system_time().await?, pretty),
        Cmd::Mode { pretty } => print_json(&client.system_time_mode().await?, pretty),
        Cmd::SyncState { pretty } => print_json(&client.sntp_sync_state().await?, pretty),
        Cmd::Settings { pretty } => print_json(&client.sntp_settings().await?, pretty),
        Cmd::Status { pretty } => print_json(&client.sntp_status().await?, pretty),
        Cmd::Dst { timezone, pretty } => print_json(&client.dst_rule(&timezone).await?, pretty),
        Cmd::SetAuto {
            timezone,
            dst,
            dst_start,
            dst_end,
            dst_bias,
            servers,
        } => {
            let mut s = AutoTimeSettings::from_uci(&client.sntp_settings().await?);
            if let Some(tz) = timezone.filter(|tz| *tz != s.timezone) {
                let rule = client.dst_rule(&tz).await?;
                s.dst_start = rule.dst_start.unwrap_or_default();
                s.dst_end = rule.dst_end.unwrap_or_default();
                s.dst_bias = rule.dst_bias.unwrap_or_default();
                if s.dst_start.is_empty() {
                    s.dst_enable = false;
                }
                s.timezone = tz;
            }
            if let Some(dst) = dst {
                s.dst_enable = dst.is_on();
            }
            s.dst_start = dst_start.unwrap_or(s.dst_start);
            s.dst_end = dst_end.unwrap_or(s.dst_end);
            s.dst_bias = dst_bias.unwrap_or(s.dst_bias);
            if let Some(list) = servers {
                s.servers = Default::default();
                for (slot, server) in s.servers.iter_mut().zip(list) {
                    *slot = server;
                }
            }
            if s.servers.iter().all(String::is_empty) {
                bail!("at least one NTP server is required");
            }
            client.set_auto_time(&s).await?;
            ok()
        }
        Cmd::SetManual { time } => {
            client.set_manual_time(parse_time(&time)?).await?;
            ok()
        }
    }
}
