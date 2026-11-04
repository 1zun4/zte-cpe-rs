use crate::cli::client::Client;
use anyhow::{Result, bail};
use clap::{Subcommand, ValueEnum};
use zte_cpe_rs::g5ts::ddns::DdnsSettings;

use crate::cli::args::SwitchState;
use crate::cli::output::{ok, print_json};

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ModeArg {
    Auto,
    Manual,
}

#[derive(Subcommand, Debug, Clone, PartialEq, Eq)]
pub enum Cmd {
    /// Show DDNS settings and status (credentials decrypted)
    Show {
        #[arg(long)]
        pretty: bool,
    },
    /// Change DDNS settings; unset options keep their current value
    Set {
        #[arg(long, value_enum)]
        state: Option<SwitchState>,
        #[arg(long, value_enum)]
        mode: Option<ModeArg>,
        /// e.g. dyndns.org, no-ip.com, zoneedit.com, freedns.afraid.org
        #[arg(long)]
        provider: Option<String>,
        #[arg(long)]
        account: Option<String>,
        #[arg(long)]
        password: Option<String>,
        #[arg(long)]
        domain: Option<String>,
        /// Update hash (freedns.afraid.org only)
        #[arg(long)]
        hash: Option<String>,
    },
}

pub async fn run(client: &mut Client, cmd: Cmd) -> Result<()> {
    let client = client.g5ts()?;
    match cmd {
        Cmd::Show { pretty } => print_json(&client.ddns_info().await?, pretty),
        Cmd::Set {
            state,
            mode,
            provider,
            account,
            password,
            domain,
            hash,
        } => {
            let cur = client.ddns_info().await?;
            let settings = DdnsSettings {
                enabled: state.map(SwitchState::is_on).unwrap_or(cur.enabled),
                mode: match mode {
                    Some(ModeArg::Auto) => "auto".to_string(),
                    Some(ModeArg::Manual) => "manual".to_string(),
                    None => cur.mode.unwrap_or_else(|| "auto".to_string()),
                },
                service: provider.or(cur.service).unwrap_or_default(),
                account: account.unwrap_or(cur.account),
                password: password.unwrap_or(cur.password),
                domain: domain.or(cur.domain).unwrap_or_default(),
                hash: hash.or(cur.hash).unwrap_or_default(),
            };
            if settings.enabled {
                if settings.service.is_empty() {
                    bail!("--provider is required");
                }
                if !cur.providers.is_empty() && !cur.providers.contains(&settings.service) {
                    bail!(
                        "unknown provider, expected one of {}",
                        cur.providers.join(", ")
                    );
                }
                if settings.domain.is_empty() {
                    bail!("--domain is required");
                }
            }
            client.ddns_set(&settings).await?;
            ok()
        }
    }
}
