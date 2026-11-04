use anyhow::{Result, bail};
use clap::Subcommand;
use crate::cli::client::Client;

use crate::cli::args::SwitchState;
use crate::cli::output::{ok, print_json};

#[derive(Subcommand, Debug, Clone, PartialEq, Eq)]
pub enum Cmd {
    /// Show session and login state
    Info {
        #[arg(long)]
        pretty: bool,
    },
    /// Change the web UI password
    ChangePassword {
        #[arg(long)]
        old: String,
        #[arg(long)]
        new: String,
    },
    /// Unlock the developer options page for this session
    DeveloperLogin { developer_password: String },
    /// Show the web UI language
    Language {
        #[arg(long)]
        pretty: bool,
    },
    /// Set the web UI language (e.g. en, de)
    SetLanguage { language: String },
    /// Show whether the privacy note has been read
    PrivacyFlag {
        #[arg(long)]
        pretty: bool,
    },
    /// Set the privacy note read flag
    SetPrivacyFlag {
        #[arg(value_enum)]
        state: SwitchState,
    },
    /// Show whether the first-run quick setup is done
    QuickSettingsFlag {
        #[arg(long)]
        pretty: bool,
    },
    /// Mark the first-run quick setup as done
    FinishQuickSettings {
        /// Also set a new web UI password
        #[arg(long)]
        new_password: Option<String>,
    },
}

pub async fn run(client: &mut Client, cmd: Cmd) -> Result<()> {
    let client = client.g5ts()?;
    match cmd {
        Cmd::Info { pretty } => print_json(&client.web_info().await?, pretty),
        Cmd::ChangePassword { old, new } => {
            if new.is_empty() {
                bail!("new password must not be empty");
            }
            client.change_web_password(&old, &new).await?;
            ok()
        }
        Cmd::DeveloperLogin { developer_password } => {
            client.developer_options_login(&developer_password).await?;
            ok()
        }
        Cmd::Language { pretty } => print_json(&client.web_language().await?, pretty),
        Cmd::SetLanguage { language } => {
            client.set_web_language(&language).await?;
            ok()
        }
        Cmd::PrivacyFlag { pretty } => print_json(&client.web_privacy_read_flag().await?, pretty),
        Cmd::SetPrivacyFlag { state } => {
            client.set_web_privacy_read_flag(state.is_on()).await?;
            ok()
        }
        Cmd::QuickSettingsFlag { pretty } => {
            print_json(&client.web_quick_settings_init_flag().await?, pretty)
        }
        Cmd::FinishQuickSettings { new_password } => {
            client
                .finish_quick_settings(new_password.as_deref())
                .await?;
            ok()
        }
    }
}
