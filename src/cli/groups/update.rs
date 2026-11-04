//! `g5ts update <action>`: firmware update checks, downloads and settings.

use crate::cli::client::Client;
use anyhow::{Context, Result, bail};
use clap::Subcommand;

use crate::cli::args::SwitchState;
use crate::cli::output::{ok, print_json};

#[derive(Subcommand, Debug, Clone, PartialEq, Eq)]
pub enum Cmd {
    /// Check for a new firmware (progress shows in the router status)
    Check {
        /// Check every mesh node
        #[arg(long)]
        all_nodes: bool,
    },
    /// Download and install the offered firmware
    Install {
        /// Update every mesh node
        #[arg(long)]
        all_nodes: bool,
        #[arg(long)]
        yes: bool,
    },
    /// Decline or postpone the offered firmware
    Cancel,
    /// Show firmware versions of all mesh nodes
    MeshVersions {
        /// Ask the nodes to refresh their version info first
        #[arg(long)]
        refresh: bool,
        #[arg(long)]
        pretty: bool,
    },
    /// Show the result of the last update
    Result {
        #[arg(long)]
        pretty: bool,
    },
    /// Clear the result of the last update
    ClearResult,
    /// Show or change automatic update settings
    Settings {
        /// Automatic update checks
        #[arg(long, value_enum)]
        auto: Option<SwitchState>,
        /// Allow updates while roaming
        #[arg(long, value_enum)]
        roaming: Option<SwitchState>,
        #[arg(long)]
        pretty: bool,
    },
}

pub async fn run(client: &mut Client, cmd: Cmd) -> Result<()> {
    let client = client.g5ts()?;
    match cmd {
        Cmd::Check { all_nodes } => {
            if all_nodes {
                client.check_new_version_all_nodes().await?;
            } else {
                client.check_new_version().await?;
            }
            ok()
        }
        Cmd::Install { all_nodes, yes } => {
            if !yes {
                bail!("installing a firmware update reboots the router; pass --yes to confirm");
            }
            if all_nodes {
                client.confirm_update_download_all_nodes().await?;
            } else {
                client.confirm_update_download().await?;
            }
            ok()
        }
        Cmd::Cancel => {
            client.cancel_update_download().await?;
            ok()
        }
        Cmd::MeshVersions { refresh, pretty } => {
            if refresh {
                client.refresh_mesh_version_info().await?;
            }
            print_json(&client.update_config().await?.mesh_nodes(), pretty)
        }
        Cmd::Result { pretty } => print_json(&client.update_result().await?, pretty),
        Cmd::ClearResult => {
            client.clear_update_result().await?;
            ok()
        }
        Cmd::Settings {
            auto,
            roaming,
            pretty,
        } => {
            if auto.is_none() && roaming.is_none() {
                return print_json(&client.update_config().await?, pretty);
            }
            let auto = match auto {
                Some(a) => a.is_on(),
                None => client
                    .update_config()
                    .await?
                    .dm_update_mode
                    .context("current update mode unknown; pass --auto")?,
            };
            client
                .set_update_mode(auto, roaming.map(SwitchState::is_on))
                .await?;
            ok()
        }
    }
}
