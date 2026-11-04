use crate::cli::client::Client;
use anyhow::{Result, anyhow, bail};
use clap::Subcommand;
use zte_cpe_rs::g5ts::parental::PctrlSchedule;

use crate::cli::args::SwitchState;
use crate::cli::output::{ok, print_json};

#[derive(Subcommand, Debug, Clone, PartialEq, Eq)]
pub enum Cmd {
    /// List MAC addresses that have access time rules
    Devices {
        #[arg(long)]
        pretty: bool,
    },
    /// List the access time rules of a device
    Rules {
        mac: String,
        #[arg(long)]
        pretty: bool,
    },
    /// Add an access time rule
    Add {
        mac: String,
        /// Days, e.g. `Mon,Tue,Sat`
        #[arg(long, value_delimiter = ',', required = true)]
        days: Vec<String>,
        /// HH:MM
        #[arg(long)]
        start: String,
        /// HH:MM
        #[arg(long)]
        stop: String,
        #[arg(long, value_enum, default_value = "on")]
        state: SwitchState,
    },
    /// Change an access time rule; unset options keep their current value
    Modify {
        mac: String,
        section: String,
        #[arg(long, value_delimiter = ',')]
        days: Option<Vec<String>>,
        #[arg(long)]
        start: Option<String>,
        #[arg(long)]
        stop: Option<String>,
        #[arg(long, value_enum)]
        state: Option<SwitchState>,
    },
    /// Delete an access time rule by section name
    Delete { section: String },
    /// Delete all access time rules of a device
    Clear { mac: String },
}

pub async fn run(client: &mut Client, cmd: Cmd) -> Result<()> {
    let client = client.g5ts()?;
    match cmd {
        Cmd::Devices { pretty } => print_json(&client.parental_macs().await?, pretty),
        Cmd::Rules { mac, pretty } => print_json(&client.parental_rules(&mac).await?, pretty),
        Cmd::Add {
            mac,
            days,
            start,
            stop,
            state,
        } => {
            client
                .parental_add_rule(
                    &mac,
                    &PctrlSchedule {
                        weekdays: days,
                        start,
                        stop,
                        enabled: state.is_on(),
                    },
                )
                .await?;
            ok()
        }
        Cmd::Modify {
            mac,
            section,
            days,
            start,
            stop,
            state,
        } => {
            if days.is_none() && start.is_none() && stop.is_none() && state.is_none() {
                bail!("nothing to change");
            }
            let cur = client
                .parental_rules(&mac)
                .await?
                .into_iter()
                .find(|r| r.section == section)
                .ok_or_else(|| anyhow!("no rule {section} for {mac}"))?;
            let schedule = PctrlSchedule {
                weekdays: days.unwrap_or_else(|| {
                    cur.weekdays
                        .unwrap_or_default()
                        .split_whitespace()
                        .map(str::to_string)
                        .collect()
                }),
                start: start.or(cur.start_time).unwrap_or_default(),
                stop: stop.or(cur.stop_time).unwrap_or_default(),
                enabled: state
                    .map(SwitchState::is_on)
                    .unwrap_or(cur.enabled.unwrap_or(true)),
            };
            client
                .parental_modify_rule(&mac, &section, &schedule)
                .await?;
            ok()
        }
        Cmd::Delete { section } => {
            client.parental_delete_rule(&section).await?;
            ok()
        }
        Cmd::Clear { mac } => {
            client.parental_clear(&mac).await?;
            ok()
        }
    }
}
