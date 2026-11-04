use crate::cli::client::Client;
use anyhow::{Result, anyhow, bail};
use clap::{Subcommand, ValueEnum};
use zte_cpe_rs::g5ts::apn::{ApnSelection, ManualApn};

use crate::cli::output::{ok, print_json};

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum PdpArg {
    Ipv4,
    Ipv6,
    Ipv4v6,
}

impl PdpArg {
    fn code(self) -> i32 {
        match self {
            PdpArg::Ipv4 => 1,
            PdpArg::Ipv6 => 2,
            PdpArg::Ipv4v6 => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum AuthArg {
    None,
    Pap,
    Chap,
}

impl AuthArg {
    fn code(self) -> i32 {
        match self {
            AuthArg::None => 0,
            AuthArg::Pap => 1,
            AuthArg::Chap => 2,
        }
    }
}

#[derive(Subcommand, Debug, Clone, PartialEq, Eq)]
pub enum Cmd {
    /// Show APN mode and all automatic and manual profiles
    List {
        #[arg(long)]
        pretty: bool,
    },
    /// Show the APN in use
    Active {
        #[arg(long)]
        pretty: bool,
    },
    /// Add a manual profile and print its ID
    Add {
        #[arg(long)]
        name: String,
        #[arg(long)]
        apn: String,
        #[arg(long, value_enum, default_value = "ipv4v6")]
        pdp: PdpArg,
        #[arg(long, value_enum, default_value = "none")]
        auth: AuthArg,
        #[arg(long, default_value = "")]
        username: String,
        #[arg(long, default_value = "")]
        password: String,
        /// Switch to manual mode and use the new profile
        #[arg(long)]
        activate: bool,
    },
    /// Change a manual profile
    Modify {
        id: String,
        #[arg(long)]
        name: Option<String>,
        #[arg(long)]
        apn: Option<String>,
        #[arg(long, value_enum)]
        pdp: Option<PdpArg>,
        #[arg(long, value_enum)]
        auth: Option<AuthArg>,
        #[arg(long)]
        username: Option<String>,
        #[arg(long)]
        password: Option<String>,
    },
    /// Delete a manual profile
    Delete { id: String },
    /// Use the automatic profiles ("auto") or a manual profile by ID
    Use { profile: String },
}

pub async fn run(client: &mut Client, cmd: Cmd) -> Result<()> {
    let client = client.g5ts()?;
    match cmd {
        Cmd::List { pretty } => print_json(&client.apn_settings().await?, pretty),
        Cmd::Active { pretty } => print_json(&client.active_apn().await?, pretty),
        Cmd::Add {
            name,
            apn,
            pdp,
            auth,
            username,
            password,
            activate,
        } => {
            let id = client
                .add_manual_apn(&ManualApn {
                    profile_name: name,
                    apn,
                    pdp_type: pdp.code(),
                    auth_mode: auth.code(),
                    username,
                    password,
                })
                .await?;
            if activate {
                client.select_apn(&ApnSelection::Manual(id.clone())).await?;
            }
            println!("{id}");
            Ok(())
        }
        Cmd::Modify {
            id,
            name,
            apn,
            pdp,
            auth,
            username,
            password,
        } => {
            if [&name, &apn, &username, &password]
                .iter()
                .all(|v| v.is_none())
                && pdp.is_none()
                && auth.is_none()
            {
                bail!("nothing to change");
            }
            let current = client
                .manual_apns()
                .await?
                .into_iter()
                .find(|e| e.profile_id.as_deref() == Some(&id))
                .ok_or_else(|| anyhow!("no manual APN profile {id:?}"))?;
            let mut profile = ManualApn::from(&current);
            if let Some(v) = name {
                profile.profile_name = v;
            }
            if let Some(v) = apn {
                profile.apn = v;
            }
            if let Some(v) = pdp {
                profile.pdp_type = v.code();
            }
            if let Some(v) = auth {
                profile.auth_mode = v.code();
            }
            if let Some(v) = username {
                profile.username = v;
            }
            if let Some(v) = password {
                profile.password = v;
            }
            client.modify_manual_apn(&id, &profile).await?;
            ok()
        }
        Cmd::Delete { id } => {
            client.delete_manual_apn(&id).await?;
            ok()
        }
        Cmd::Use { profile } => {
            let selection = if profile.eq_ignore_ascii_case("auto") {
                ApnSelection::Auto
            } else {
                ApnSelection::Manual(profile)
            };
            client.select_apn(&selection).await?;
            ok()
        }
    }
}
