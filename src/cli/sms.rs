//! `sms <action>`: read, send and manage SMS (any model that supports it).

use anyhow::{Result, bail};
use clap::{Subcommand, ValueEnum};
use zte_cpe_rs::{RouterClient, SmsFilter, SmsSettings, SmsStorage, SmsTag, SmsValidity};

use crate::cli::args::SwitchState;
use crate::cli::output::{ok, print_json};

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum FolderArg {
    /// Received messages (read and unread)
    Inbox,
    Unread,
    Sent,
    Failed,
    Drafts,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum StorageArg {
    Device,
    Sim,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ValidityArg {
    TwelveHours,
    OneDay,
    OneWeek,
    Largest,
}

impl From<ValidityArg> for SmsValidity {
    fn from(v: ValidityArg) -> Self {
        match v {
            ValidityArg::TwelveHours => SmsValidity::TwelveHours,
            ValidityArg::OneDay => SmsValidity::OneDay,
            ValidityArg::OneWeek => SmsValidity::OneWeek,
            ValidityArg::Largest => SmsValidity::Largest,
        }
    }
}

#[derive(Subcommand, Debug, Clone, PartialEq, Eq)]
pub enum SmsCommand {
    /// List stored messages, newest first
    List {
        /// Only show this folder (default: all)
        #[arg(long, value_enum)]
        folder: Option<FolderArg>,
        #[arg(long, value_enum, default_value = "device")]
        storage: StorageArg,
        /// Maximum number of messages
        #[arg(long)]
        limit: Option<u32>,
        /// Mark listed unread messages as read
        #[arg(long)]
        mark_read: bool,
        /// Output JSON instead of text
        #[arg(long)]
        json: bool,
        #[arg(long)]
        pretty: bool,
    },
    /// Send a message to one or more numbers
    Send {
        /// Message text
        #[arg(long, short)]
        message: String,
        /// Recipient numbers
        #[arg(required = true)]
        numbers: Vec<String>,
    },
    /// Delete messages by ID
    Delete {
        #[arg(required = true)]
        ids: Vec<u64>,
    },
    /// Mark messages as read
    MarkRead {
        #[arg(required = true)]
        ids: Vec<u64>,
    },
    /// Show storage usage
    Capacity {
        #[arg(long)]
        pretty: bool,
    },
    /// Show or change SMS settings
    Settings {
        /// SMS service center number
        #[arg(long)]
        center: Option<String>,
        #[arg(long, value_enum)]
        validity: Option<ValidityArg>,
        /// Request delivery reports
        #[arg(long, value_enum)]
        report: Option<SwitchState>,
    },
}

pub async fn run(client: &(dyn RouterClient + Send + Sync), command: SmsCommand) -> Result<()> {
    match command {
        SmsCommand::List {
            folder,
            storage,
            limit,
            mark_read,
            json,
            pretty,
        } => {
            let tag = match folder {
                None | Some(FolderArg::Inbox) => None,
                Some(FolderArg::Unread) => Some(SmsTag::Unread),
                Some(FolderArg::Sent) => Some(SmsTag::Sent),
                Some(FolderArg::Failed) => Some(SmsTag::SendFailed),
                Some(FolderArg::Drafts) => Some(SmsTag::Draft),
            };
            let mut messages = client
                .get_sms_messages(SmsFilter {
                    storage: match storage {
                        StorageArg::Device => SmsStorage::Device,
                        StorageArg::Sim => SmsStorage::Sim,
                    },
                    tag,
                    limit,
                })
                .await?;
            if folder == Some(FolderArg::Inbox) {
                messages.retain(|m| matches!(m.tag, SmsTag::Read | SmsTag::Unread));
            }

            if json || pretty {
                print_json(&messages, pretty)?;
            } else if messages.is_empty() {
                println!("no messages");
            } else {
                for m in &messages {
                    let time = m
                        .timestamp
                        .map(|t| t.format("%Y-%m-%d %H:%M:%S %:z").to_string())
                        .unwrap_or_default();
                    let state = match m.tag {
                        SmsTag::Read => "read",
                        SmsTag::Unread => "UNREAD",
                        SmsTag::Sent => "sent",
                        SmsTag::SendFailed => "FAILED",
                        SmsTag::Draft => "draft",
                    };
                    let dir = if matches!(m.tag, SmsTag::Read | SmsTag::Unread) {
                        "from"
                    } else {
                        "to"
                    };
                    println!("#{} [{state}] {time} {dir} {}", m.id, m.number);
                    println!("{}\n", m.content);
                }
            }

            if mark_read {
                let unread: Vec<u64> = messages
                    .iter()
                    .filter(|m| m.tag == SmsTag::Unread)
                    .map(|m| m.id)
                    .collect();
                client.mark_sms_read(&unread).await?;
            }
            Ok(())
        }
        SmsCommand::Send { message, numbers } => {
            client.send_sms(&numbers, &message).await?;
            ok()
        }
        SmsCommand::Delete { ids } => {
            client.delete_sms(&ids).await?;
            ok()
        }
        SmsCommand::MarkRead { ids } => {
            client.mark_sms_read(&ids).await?;
            ok()
        }
        SmsCommand::Capacity { pretty } => print_json(&client.get_sms_capacity().await?, pretty),
        SmsCommand::Settings {
            center,
            validity,
            report,
        } => {
            let current = client.get_sms_settings().await?;
            if center.is_none() && validity.is_none() && report.is_none() {
                return print_json(&current, true);
            }
            if center.as_deref() == Some("") {
                bail!("service center number must not be empty");
            }
            let settings = SmsSettings {
                center_number: center.unwrap_or(current.center_number),
                validity: validity.map(Into::into).unwrap_or(current.validity),
                delivery_report: report
                    .map(SwitchState::is_on)
                    .unwrap_or(current.delivery_report),
            };
            client.set_sms_settings(&settings).await?;
            ok()
        }
    }
}
