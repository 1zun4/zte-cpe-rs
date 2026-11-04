use std::path::PathBuf;
use std::time::Duration;

use crate::cli::client::Client;
use anyhow::{Context, Result, bail};
use clap::{Subcommand, ValueEnum};
use zte_cpe_rs::g5ts::diagnostics::{KeyLogType, TcpdumpInterface, WatchdogSettings};

use crate::cli::args::SwitchState;
use crate::cli::output::{ok, print_json};

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum SyslogLevelArg {
    Emergency,
    Error,
    Warning,
    Notice,
}

impl SyslogLevelArg {
    fn code(self) -> &'static str {
        match self {
            SyslogLevelArg::Emergency => "1",
            SyslogLevelArg::Error => "4",
            SyslogLevelArg::Warning => "5",
            SyslogLevelArg::Notice => "6",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum KeyLogArg {
    All,
    User,
    System,
    Security,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum InterfaceArg {
    Lan,
    WanInternet,
    Any,
}

#[derive(Subcommand, Debug, Clone, PartialEq, Eq)]
pub enum Cmd {
    /// Ping a host from the router and print the output
    Ping {
        target: String,
        /// Seconds to wait before reading the output
        #[arg(long, default_value_t = 6)]
        wait: u64,
    },
    /// Print the output of the last ping
    PingLog,
    /// Delete the ping output
    ClearPing,
    /// Run traceroute from the router and print the output
    Traceroute {
        target: String,
        /// Seconds to wait before reading the output
        #[arg(long, default_value_t = 30)]
        wait: u64,
    },
    /// Print the output of the last traceroute
    TracerouteLog,
    /// Delete the traceroute output
    ClearTraceroute,
    /// Show system log level and key log settings (UCI zwrt_router.syslog)
    Syslog {
        #[arg(long)]
        pretty: bool,
    },
    /// Set the system log level
    SetSyslogLevel {
        #[arg(value_enum)]
        level: SyslogLevelArg,
    },
    /// Print key log entries
    KeyLog {
        #[arg(long = "type", value_enum, default_value = "all")]
        kind: KeyLogArg,
    },
    /// Delete the key logs
    ClearKeyLog {
        #[arg(long)]
        yes: bool,
    },
    /// Pack and download the key logs
    DownloadKeyLogs {
        /// Output file (default: the archive name from the router)
        #[arg(long, short)]
        output: Option<PathBuf>,
    },
    /// Switch log collection for after-sales support
    SetAfterSalesLog {
        #[arg(value_enum)]
        state: SwitchState,
    },
    /// Show the link watchdog (UCI zwrt_router.watchdog)
    Watchdog {
        #[arg(long)]
        pretty: bool,
    },
    /// Change the link watchdog; unset options keep their current value
    SetWatchdog {
        #[arg(long, value_enum)]
        state: Option<SwitchState>,
        /// Host to ping
        #[arg(long)]
        url: Option<String>,
        /// Failed pings before reboot
        #[arg(long)]
        ping_times: Option<u32>,
        /// Interval between checks
        #[arg(long)]
        time_gap: Option<u32>,
    },
    /// Show whether packet or modem log capture runs
    CaptureStatus {
        #[arg(long)]
        pretty: bool,
    },
    /// Start or stop the modem log capture
    ModemLog {
        #[arg(value_enum)]
        state: SwitchState,
    },
    /// Start a packet capture
    TcpdumpStart {
        #[arg(long, value_enum, default_value = "any")]
        interface: InterfaceArg,
        /// Size limit, 128 to 1500
        #[arg(long, default_value_t = 128, value_parser = clap::value_parser!(u32).range(128..=1500))]
        size: u32,
    },
    /// Stop the packet capture
    TcpdumpStop,
    /// Check a tracing tool license key
    CheckLicense { key: String },
}

pub async fn run(client: &mut Client, cmd: Cmd) -> Result<()> {
    let client = client.g5ts()?;
    match cmd {
        Cmd::Ping { target, wait } => {
            client.diag_start_ping(&target).await?;
            tokio::time::sleep(Duration::from_secs(wait)).await;
            print!("{}", client.diag_ping_log().await?);
            Ok(())
        }
        Cmd::PingLog => {
            print!("{}", client.diag_ping_log().await?);
            Ok(())
        }
        Cmd::ClearPing => {
            client.diag_clear_ping().await?;
            ok()
        }
        Cmd::Traceroute { target, wait } => {
            client.diag_start_traceroute(&target).await?;
            tokio::time::sleep(Duration::from_secs(wait)).await;
            print!("{}", client.diag_traceroute_log().await?);
            Ok(())
        }
        Cmd::TracerouteLog => {
            print!("{}", client.diag_traceroute_log().await?);
            Ok(())
        }
        Cmd::ClearTraceroute => {
            client.diag_clear_traceroute().await?;
            ok()
        }
        Cmd::Syslog { pretty } => print_json(&client.diag_syslog_config().await?, pretty),
        Cmd::SetSyslogLevel { level } => {
            client.diag_set_syslog_level(level.code()).await?;
            ok()
        }
        Cmd::KeyLog { kind } => {
            let kind = match kind {
                KeyLogArg::All => KeyLogType::All,
                KeyLogArg::User => KeyLogType::User,
                KeyLogArg::System => KeyLogType::System,
                KeyLogArg::Security => KeyLogType::Security,
            };
            print!("{}", client.diag_key_log(kind).await?);
            Ok(())
        }
        Cmd::ClearKeyLog { yes } => {
            if !yes {
                bail!("this deletes the key logs on the router; pass --yes to confirm");
            }
            client.diag_clear_key_log().await?;
            ok()
        }
        Cmd::DownloadKeyLogs { output } => {
            let (name, data) = client.diag_download_key_logs().await?;
            let path = output.unwrap_or_else(|| PathBuf::from(&name));
            std::fs::write(&path, data)
                .with_context(|| format!("Failed to write {}", path.display()))?;
            println!("{}", path.display());
            Ok(())
        }
        Cmd::SetAfterSalesLog { state } => {
            client.diag_set_after_sales_log(state.is_on()).await?;
            ok()
        }
        Cmd::Watchdog { pretty } => print_json(&client.diag_watchdog().await?, pretty),
        Cmd::SetWatchdog {
            state,
            url,
            ping_times,
            time_gap,
        } => {
            if state.is_none() && url.is_none() && ping_times.is_none() && time_gap.is_none() {
                bail!("nothing to change");
            }
            let cur = client.diag_watchdog().await?;
            let num = |v: Option<u32>, c: Option<i64>| {
                v.or_else(|| c.and_then(|c| u32::try_from(c).ok()))
                    .unwrap_or(0)
            };
            let settings = WatchdogSettings {
                enabled: state
                    .map(SwitchState::is_on)
                    .unwrap_or(cur.enable.unwrap_or(false)),
                url: url.or(cur.url).unwrap_or_default(),
                ping_times: num(ping_times, cur.ping_times),
                time_gap: num(time_gap, cur.time_gap),
            };
            if settings.enabled
                && (settings.url.is_empty() || settings.ping_times == 0 || settings.time_gap == 0)
            {
                bail!("--url, --ping-times and --time-gap are required when enabling");
            }
            client.diag_set_watchdog(&settings).await?;
            ok()
        }
        Cmd::CaptureStatus { pretty } => print_json(&client.diag_capture_status().await?, pretty),
        Cmd::ModemLog { state } => {
            client.diag_set_modem_log(state.is_on()).await?;
            ok()
        }
        Cmd::TcpdumpStart { interface, size } => {
            let interface = match interface {
                InterfaceArg::Lan => TcpdumpInterface::Lan,
                InterfaceArg::WanInternet => TcpdumpInterface::WanInternet,
                InterfaceArg::Any => TcpdumpInterface::Any,
            };
            client.diag_start_tcpdump(interface, size).await?;
            ok()
        }
        Cmd::TcpdumpStop => {
            client.diag_stop_tcpdump().await?;
            ok()
        }
        Cmd::CheckLicense { key } => print_json(&client.diag_check_license_key(&key).await?, true),
    }
}
