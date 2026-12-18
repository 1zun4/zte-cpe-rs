use std::fmt::{self, Display};

use clap::{Parser, Subcommand, ValueEnum};

use crate::cli::groups::GroupCommand;
use crate::cli::sms::SmsCommand;

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Model {
    Mf289f,
    G5ts,
}

impl Display for Model {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Mf289f => f.write_str("mf289f"),
            Self::G5ts => f.write_str("g5ts"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum SwitchState {
    On,
    Off,
}

impl SwitchState {
    pub fn is_on(self) -> bool {
        matches!(self, Self::On)
    }
}

#[derive(Parser, Debug, Clone, PartialEq, Eq)]
#[command(name = "zte-cpe-rs")]
pub struct Cli {
    #[arg(long)]
    pub model: Model,
    #[arg(long, value_name = "URL")]
    pub url: String,
    #[arg(long)]
    pub password: String,
    /// G5TS: trust a PEM CA certificate instead of the default trust store.
    #[arg(long, value_name = "FILE", conflicts_with = "insecure")]
    pub ca_cert: Option<std::path::PathBuf>,
    /// G5TS: disable certificate and hostname verification for this invocation.
    #[arg(short = 'k', long)]
    pub insecure: bool,
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand, Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// Show router status
    Status {
        #[arg(long)]
        pretty: bool,
    },
    /// Show firmware and hardware version
    Version,
    /// Connect the mobile network
    Connect,
    /// Disconnect the mobile network
    Disconnect,
    /// Reboot the router
    Reboot,
    /// Read, send and manage SMS
    #[command(subcommand)]
    Sms(SmsCommand),
    #[command(flatten)]
    Group(GroupCommand),
}
