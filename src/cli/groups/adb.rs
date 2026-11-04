use anyhow::Result;
use clap::Subcommand;

use crate::cli::client::Client;
use crate::cli::output::{ok, print_json};

#[derive(Subcommand, Debug, Clone, PartialEq, Eq)]
pub enum Cmd {
    /// Enable persistent root access over adb (TCP 5555, survives reboot)
    Enable,
    /// Disable persistent adb access and restore the loopback default
    Disable,
    /// Show adb access status
    Status {
        #[arg(long)]
        pretty: bool,
    },
}

pub async fn run(client: &mut Client, cmd: Cmd) -> Result<()> {
    let client = client.g5ts()?;
    match cmd {
        Cmd::Enable => {
            client.enable_adb().await?;
            ok()
        }
        Cmd::Disable => {
            client.disable_adb().await?;
            ok()
        }
        Cmd::Status { pretty } => print_json(&client.adb_status().await?, pretty),
    }
}
