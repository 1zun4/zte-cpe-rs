use anyhow::{Result, anyhow, bail};
use clap::{Subcommand, ValueEnum};
use crate::cli::client::Client;
use zte_cpe_rs::g5ts::mesh::{MeshNodeNightModeSettings, MeshNodeType};

use crate::cli::args::SwitchState;
use crate::cli::output::{ok, print_json};

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum NodeTypeArg {
    /// Controller
    Cap,
    /// Range extender / agent
    Re,
}

#[derive(Subcommand, Debug, Clone, PartialEq, Eq)]
pub enum Cmd {
    /// Reboot a mesh node
    RebootNode {
        mac: String,
        #[arg(long)]
        yes: bool,
    },
    /// Remove a mesh node from the network and reset it
    RemoveNode {
        mac: String,
        #[arg(long)]
        yes: bool,
    },
    /// Show the night mode (LEDs off) schedule of this device
    NightMode {
        #[arg(long)]
        pretty: bool,
    },
    /// Change the night mode schedule of this device
    SetNightMode {
        #[arg(long, value_enum)]
        state: Option<SwitchState>,
        /// HH:MM
        #[arg(long)]
        start: Option<String>,
        /// HH:MM
        #[arg(long)]
        end: Option<String>,
    },
    /// Show the night mode settings of the mesh agents
    NodesNightMode {
        #[arg(long)]
        pretty: bool,
    },
    /// Change the night mode of a mesh node
    SetNodeNightMode {
        mac: String,
        #[arg(long = "type", value_enum, default_value = "re")]
        node_type: NodeTypeArg,
        #[arg(long, value_enum)]
        state: Option<SwitchState>,
        /// HH:MM
        #[arg(long)]
        start: Option<String>,
        /// HH:MM
        #[arg(long)]
        end: Option<String>,
        /// Device name (default: the current one)
        #[arg(long)]
        name: Option<String>,
    },
}

pub async fn run(client: &mut Client, cmd: Cmd) -> Result<()> {
    let client = client.g5ts()?;
    match cmd {
        Cmd::RebootNode { mac, yes } => {
            if !yes {
                bail!("this reboots mesh node {mac}; pass --yes to confirm");
            }
            client.mesh_reboot_node(&mac).await?;
            ok()
        }
        Cmd::RemoveNode { mac, yes } => {
            if !yes {
                bail!("this removes and resets mesh node {mac}; pass --yes to confirm");
            }
            client.mesh_remove_node(&mac).await?;
            ok()
        }
        Cmd::NightMode { pretty } => print_json(&client.night_mode().await?, pretty),
        Cmd::SetNightMode { state, start, end } => {
            let current = client.night_mode().await?;
            let enabled = state
                .map(SwitchState::is_on)
                .or(current.enabled)
                .unwrap_or(false);
            let start = start
                .or(current.starttime)
                .unwrap_or_else(|| "22:00".into());
            let end = end.or(current.endtime).unwrap_or_else(|| "07:00".into());
            client
                .set_night_mode(enabled, Some(&start), Some(&end))
                .await?;
            ok()
        }
        Cmd::NodesNightMode { pretty } => print_json(&client.led_mesh_settings().await?, pretty),
        Cmd::SetNodeNightMode {
            mac,
            node_type,
            state,
            start,
            end,
            name,
        } => {
            let current = client
                .led_mesh_settings()
                .await?
                .mesh_info_list
                .into_iter()
                .find(|n| {
                    n.mac_address
                        .as_deref()
                        .is_some_and(|m| m.eq_ignore_ascii_case(&mac))
                });
            let cur = current.as_ref();
            let missing = |what: &str| anyhow!("node {mac} not listed; --{what} is required");
            let settings = MeshNodeNightModeSettings {
                node_type: match node_type {
                    NodeTypeArg::Cap => MeshNodeType::Cap,
                    NodeTypeArg::Re => MeshNodeType::Re,
                },
                enabled: match state {
                    Some(s) => s.is_on(),
                    None => cur
                        .and_then(|n| n.nightmode_switch)
                        .ok_or_else(|| missing("state"))?,
                },
                start: start
                    .or_else(|| cur.and_then(|n| n.nightmode_start_time.clone()))
                    .ok_or_else(|| missing("start"))?,
                end: end
                    .or_else(|| cur.and_then(|n| n.nightmode_end_time.clone()))
                    .ok_or_else(|| missing("end"))?,
                device_name: name
                    .or_else(|| cur.and_then(|n| n.device_name.clone()))
                    .ok_or_else(|| missing("name"))?,
                mac_address: mac,
            };
            client.set_mesh_node_night_mode(&settings).await?;
            ok()
        }
    }
}
