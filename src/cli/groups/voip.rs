//! `g5ts voip <action>`: SIP account, servers, call features and voice mode.

use crate::cli::client::Client;
use anyhow::Result;
use clap::Subcommand;

use crate::cli::args::SwitchState;
use crate::cli::output::{ok, print_json};

#[derive(Subcommand, Debug, Clone, PartialEq, Eq)]
pub enum Cmd {
    /// Show the SIP registration state
    Status {
        #[arg(long)]
        pretty: bool,
    },
    /// Show or change the SIP account
    Account {
        #[arg(long)]
        display_name: Option<String>,
        #[arg(long)]
        user_name: Option<String>,
        /// Authentication user name
        #[arg(long)]
        auth_user: Option<String>,
        /// Authentication password
        #[arg(long)]
        password: Option<String>,
        #[arg(long)]
        pretty: bool,
    },
    /// Show or change the SIP registrar and proxies
    Server {
        #[arg(long)]
        registrar: Option<String>,
        #[arg(long)]
        registrar_port: Option<u32>,
        #[arg(long)]
        proxy: Option<String>,
        #[arg(long)]
        proxy_port: Option<u32>,
        #[arg(long, value_enum)]
        outbound: Option<SwitchState>,
        #[arg(long)]
        outbound_proxy: Option<String>,
        #[arg(long)]
        outbound_port: Option<u32>,
        #[arg(long)]
        pretty: bool,
    },
    /// Show or change call waiting, hold, three-way calling and forwarding
    Services {
        #[arg(long, value_enum)]
        call_waiting: Option<SwitchState>,
        #[arg(long, value_enum)]
        call_hold: Option<SwitchState>,
        #[arg(long, value_enum)]
        three_way: Option<SwitchState>,
        /// Forward all calls (overrides busy and no-answer forwarding)
        #[arg(long, value_enum)]
        forward_all: Option<SwitchState>,
        #[arg(long)]
        forward_all_number: Option<String>,
        #[arg(long, value_enum)]
        forward_busy: Option<SwitchState>,
        #[arg(long)]
        forward_busy_number: Option<String>,
        #[arg(long, value_enum)]
        forward_no_answer: Option<SwitchState>,
        #[arg(long)]
        forward_no_answer_number: Option<String>,
        #[arg(long)]
        pretty: bool,
    },
    /// Show the voice config, or switch between VoIP and VoLTE (needs a reboot)
    Mode {
        /// `VOIP` or `VOLTE`
        #[arg(long)]
        set: Option<String>,
        #[arg(long)]
        pretty: bool,
    },
    /// Developer option: enable or disable voice (needs a reboot)
    Voice {
        #[arg(value_enum)]
        state: SwitchState,
    },
}

pub async fn run(client: &mut Client, cmd: Cmd) -> Result<()> {
    let client = client.g5ts()?;
    match cmd {
        Cmd::Status { pretty } => print_json(&client.voip_reg_status().await?, pretty),
        Cmd::Account {
            display_name,
            user_name,
            auth_user,
            password,
            pretty,
        } => {
            let current = client.voip_sip_account().await?;
            if display_name.is_none()
                && user_name.is_none()
                && auth_user.is_none()
                && password.is_none()
            {
                return print_json(&current, pretty);
            }
            client
                .set_voip_sip_account(
                    &display_name.or(current.display_name).unwrap_or_default(),
                    &user_name.or(current.user_name).unwrap_or_default(),
                    &auth_user
                        .or(current.authorized_user_name)
                        .unwrap_or_default(),
                    &password.or(current.authorized_password).unwrap_or_default(),
                )
                .await?;
            ok()
        }
        Cmd::Server {
            registrar,
            registrar_port,
            proxy,
            proxy_port,
            outbound,
            outbound_proxy,
            outbound_port,
            pretty,
        } => {
            let mut s = client.voip_config().await?.server_settings();
            if registrar.is_none()
                && registrar_port.is_none()
                && proxy.is_none()
                && proxy_port.is_none()
                && outbound.is_none()
                && outbound_proxy.is_none()
                && outbound_port.is_none()
            {
                return print_json(&s, pretty);
            }
            if let Some(v) = registrar {
                s.registration_server = v;
            }
            if let Some(v) = registrar_port {
                s.registration_server_port = v;
            }
            if let Some(v) = proxy {
                s.proxy_server = v;
            }
            if let Some(v) = proxy_port {
                s.proxy_server_port = v;
            }
            if let Some(v) = outbound {
                s.outbound_proxy_enable = v.is_on();
            }
            if let Some(v) = outbound_proxy {
                s.outbound_proxy = v;
            }
            if let Some(v) = outbound_port {
                s.outbound_proxy_port = v;
            }
            client.set_voip_server(&s).await?;
            ok()
        }
        Cmd::Services {
            call_waiting,
            call_hold,
            three_way,
            forward_all,
            forward_all_number,
            forward_busy,
            forward_busy_number,
            forward_no_answer,
            forward_no_answer_number,
            pretty,
        } => {
            let mut s = client.voip_config().await?.supplementary_service();
            let switches = [
                (call_waiting, &mut s.call_waiting),
                (call_hold, &mut s.call_hold),
                (three_way, &mut s.three_way_calling),
                (forward_all, &mut s.forward_unconditional),
                (forward_busy, &mut s.forward_busy),
                (forward_no_answer, &mut s.forward_no_answer),
            ];
            let mut changed = false;
            for (arg, field) in switches {
                if let Some(v) = arg {
                    *field = v.is_on();
                    changed = true;
                }
            }
            let numbers = [
                (forward_all_number, &mut s.forward_unconditional_number),
                (forward_busy_number, &mut s.forward_busy_number),
                (forward_no_answer_number, &mut s.forward_no_answer_number),
            ];
            for (arg, field) in numbers {
                if let Some(v) = arg {
                    *field = v;
                    changed = true;
                }
            }
            if !changed {
                return print_json(&s, pretty);
            }
            client.set_voip_supplementary_service(&s).await?;
            ok()
        }
        Cmd::Mode { set, pretty } => match set {
            None => print_json(&client.voice_config().await?, pretty),
            Some(mode) => {
                client
                    .set_voice_work_type(&mode.to_ascii_uppercase())
                    .await?;
                ok()
            }
        },
        Cmd::Voice { state } => {
            client.set_voice_debug(state.is_on()).await?;
            ok()
        }
    }
}
