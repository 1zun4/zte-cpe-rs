use std::path::PathBuf;

use crate::cli::client::Client;
use anyhow::{Context, Result, anyhow, bail};
use clap::{Subcommand, ValueEnum};

use crate::cli::args::SwitchState;
use crate::cli::output::{ok, print_json};

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ScheduleModeArg {
    /// Once a week
    Weekly,
    /// Every N days
    Interval,
}

#[derive(Subcommand, Debug, Clone, PartialEq, Eq)]
pub enum Cmd {
    /// Show firmware and hardware versions
    Version {
        #[arg(long)]
        pretty: bool,
    },
    /// Reboot the router
    Reboot,
    /// Power the router off
    PowerOff {
        #[arg(long)]
        yes: bool,
    },
    /// Reset to factory defaults
    FactoryReset {
        #[arg(long)]
        yes: bool,
    },
    /// Show the overheating status (data rate limit level)
    Temperature {
        #[arg(long)]
        pretty: bool,
    },
    /// Read raw device manager values
    Get {
        #[arg(required = true)]
        keys: Vec<String>,
        #[arg(long)]
        pretty: bool,
    },
    /// Show the fast boot setting
    FastBoot {
        #[arg(long)]
        pretty: bool,
    },
    /// Enable or disable fast boot
    SetFastBoot {
        #[arg(value_enum)]
        state: SwitchState,
    },
    /// Show the reboot schedule
    RebootSchedule {
        #[arg(long)]
        pretty: bool,
    },
    /// Change the reboot schedule
    SetRebootSchedule {
        #[arg(long, value_enum)]
        state: Option<SwitchState>,
        #[arg(long, value_enum)]
        mode: Option<ScheduleModeArg>,
        /// 0 = Sunday ... 6 = Saturday (weekly mode)
        #[arg(long)]
        weekday: Option<i64>,
        /// Interval in days, 1-30 (interval mode)
        #[arg(long)]
        days: Option<i64>,
        /// HH:MM, for the selected mode
        #[arg(long)]
        time: Option<String>,
        /// Start hour of the two-hour reboot window (0, 2, ..., 22), for the selected mode
        #[arg(long)]
        window: Option<i64>,
    },
    /// Download the configuration backup
    Backup {
        #[arg(long, short)]
        output: PathBuf,
    },
    /// Upload and apply a configuration backup (the router reboots)
    Restore {
        file: PathBuf,
        #[arg(long)]
        yes: bool,
    },
}

fn parse_time(s: &str) -> Result<(i64, i64)> {
    let (h, m) = s
        .split_once(':')
        .ok_or_else(|| anyhow!("time must be HH:MM"))?;
    let (h, m): (i64, i64) = (h.parse()?, m.parse()?);
    if !(0..24).contains(&h) || !(0..60).contains(&m) {
        bail!("time must be HH:MM");
    }
    Ok((h, m))
}

pub async fn run(client: &mut Client, cmd: Cmd) -> Result<()> {
    let client = client.g5ts()?;
    match cmd {
        Cmd::Version { pretty } => print_json(&client.version_info().await?, pretty),
        Cmd::Reboot => {
            client.reboot_device().await?;
            ok()
        }
        Cmd::PowerOff { yes } => {
            if !yes {
                bail!("this powers the router off; pass --yes to confirm");
            }
            client.power_off().await?;
            ok()
        }
        Cmd::FactoryReset { yes } => {
            if !yes {
                bail!("this resets all settings to factory defaults; pass --yes to confirm");
            }
            client.factory_reset().await?;
            ok()
        }
        Cmd::Temperature { pretty } => print_json(&client.high_temp_status().await?, pretty),
        Cmd::Get { keys, pretty } => {
            let keys: Vec<&str> = keys.iter().map(String::as_str).collect();
            print_json(&client.device_manager_info(&keys).await?, pretty)
        }
        Cmd::FastBoot { pretty } => print_json(&client.power_settings().await?, pretty),
        Cmd::SetFastBoot { state } => {
            client.set_fast_boot(state.is_on()).await?;
            ok()
        }
        Cmd::RebootSchedule { pretty } => print_json(&client.reboot_schedule().await?, pretty),
        Cmd::SetRebootSchedule {
            state,
            mode,
            weekday,
            days,
            time,
            window,
        } => {
            let mut s = client.reboot_schedule().await?;
            if let Some(state) = state {
                s.reboot_schedule_enable = Some(state.is_on());
            }
            if let Some(mode) = mode {
                s.reboot_schedule_mode = Some(match mode {
                    ScheduleModeArg::Weekly => 1,
                    ScheduleModeArg::Interval => 2,
                });
            }
            if weekday.is_some() {
                s.reboot_dow = weekday;
            }
            if days.is_some() {
                s.reboot_dod = days;
            }
            let weekly = s.reboot_schedule_mode != Some(2);
            if let Some(time) = time {
                let (h, m) = parse_time(&time)?;
                if weekly {
                    (s.reboot_hour1, s.reboot_min1) = (Some(h), Some(m));
                } else {
                    (s.reboot_hour2, s.reboot_min2) = (Some(h), Some(m));
                }
            }
            if let Some(w) = window {
                if w % 2 != 0 {
                    bail!("window must be an even hour (0, 2, ..., 22)");
                }
                if weekly {
                    s.reboot_timeframe_hours1 = Some(w);
                } else {
                    s.reboot_timeframe_hours2 = Some(w);
                }
            }
            client.set_reboot_schedule(&s).await?;
            ok()
        }
        Cmd::Backup { output } => {
            let data = client.download_config_backup().await?;
            std::fs::write(&output, data)
                .with_context(|| format!("Failed to write {}", output.display()))?;
            ok()
        }
        Cmd::Restore { file, yes } => {
            if !yes {
                bail!(
                    "this replaces the router configuration and reboots it; pass --yes to confirm"
                );
            }
            let data = std::fs::read(&file)
                .with_context(|| format!("Failed to read {}", file.display()))?;
            let name = file
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "back_parameter".into());
            client.restore_config_backup(&name, &data).await?;
            ok()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time() {
        assert_eq!(parse_time("03:30").unwrap(), (3, 30));
        assert!(parse_time("24:00").is_err());
        assert!(parse_time("3").is_err());
    }
}
