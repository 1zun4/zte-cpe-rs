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

#[derive(Parser)]
#[command(name = "zte-cpe-rs")]
pub struct Cli {
    #[arg(long)]
    pub model: Model,
    #[arg(long, value_name = "URL")]
    pub url: String,
    /// Deprecated: exposes the password in process arguments. Omit to prompt.
    #[arg(long, group = "credentials")]
    pub password: Option<String>,
    /// Read one password line from standard input.
    #[arg(long, group = "credentials")]
    pub password_stdin: bool,
    /// Read the password from the named environment variable.
    #[arg(long, group = "credentials", value_name = "NAME")]
    pub password_env: Option<String>,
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
