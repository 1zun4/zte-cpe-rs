use crate::cli::client::Client;
use anyhow::Result;
use clap::Subcommand;
use serde_json::{Value, json};
use zte_cpe_rs::g5ts::G5tsClient;

use crate::cli::args::SwitchState;
use crate::cli::output::{ok, print_json};

#[derive(Subcommand, Debug, Clone, PartialEq, Eq)]
pub enum Cmd {
    /// Show SIM status, ICCID, IMSI, phone number and PIN/PUK attempts
    Info {
        #[arg(long)]
        pretty: bool,
    },
    /// Show modem identity (IMEI, model, versions)
    DeviceInfo {
        #[arg(long)]
        pretty: bool,
    },
    /// Unlock the SIM with its PIN
    Pin { pin: String },
    /// Unblock the SIM with the PUK and set a new PIN
    Puk { puk: String, new_pin: String },
    /// Change the PIN
    ChangePin { old_pin: String, new_pin: String },
    /// Enable or disable the PIN request
    PinLock {
        #[arg(value_enum)]
        state: SwitchState,
        pin: String,
    },
    /// Show remaining network unlock attempts
    SimlockTrials {
        #[arg(long)]
        pretty: bool,
    },
    /// Remove the network lock with the unlock code (NCK)
    Unlock { nck: String },
}

async fn print_attempts(client: &G5tsClient) -> Result<()> {
    let info = client.sim_info().await?;
    eprintln!(
        "state: {}, PIN attempts left: {}, PUK attempts left: {}",
        info.modem_main_state.as_deref().unwrap_or("?"),
        info.pinnumber.map_or("?".into(), |n| n.to_string()),
        info.puknumber.map_or("?".into(), |n| n.to_string()),
    );
    Ok(())
}

pub async fn run(client: &mut Client, cmd: Cmd) -> Result<()> {
    let client = client.g5ts()?;
    match cmd {
        Cmd::Info { pretty } => {
            let info = client.sim_info().await?;
            let mut v = serde_json::to_value(&info)?;
            if let (Value::Object(m), Some(spn)) = (&mut v, info.spn()) {
                m.insert("spn".into(), json!(spn));
            }
            print_json(&v, pretty)
        }
        Cmd::DeviceInfo { pretty } => print_json(&client.mdm_device_info().await?, pretty),
        Cmd::Pin { pin } => {
            let result = client.enter_sim_pin(&pin).await;
            print_attempts(client).await?;
            result?;
            ok()
        }
        Cmd::Puk { puk, new_pin } => {
            let result = client.enter_sim_puk(&puk, &new_pin).await;
            print_attempts(client).await?;
            result?;
            ok()
        }
        Cmd::ChangePin { old_pin, new_pin } => {
            let result = client.change_sim_pin(&old_pin, &new_pin).await;
            print_attempts(client).await?;
            result?;
            ok()
        }
        Cmd::PinLock { state, pin } => {
            let result = client.set_sim_pin_required(state.is_on(), &pin).await;
            print_attempts(client).await?;
            result?;
            ok()
        }
        Cmd::SimlockTrials { pretty } => print_json(&client.simlock_trials().await?, pretty),
        Cmd::Unlock { nck } => {
            client.unlock_simlock(&nck).await?;
            ok()
        }
    }
}
