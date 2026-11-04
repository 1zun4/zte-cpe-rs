//! `g5ts system <action>`: TR-069, Wi-Fi sleep schedule, thermal policy, NFC, apps,
//! sales registration and usage statistics.

use crate::cli::client::Client;
use anyhow::{Result, bail};
use clap::Subcommand;
use zte_cpe_rs::g5ts::system::AcsSettings;

use crate::cli::args::SwitchState;
use crate::cli::output::{ok, print_json};

#[derive(Subcommand, Debug, Clone, PartialEq, Eq)]
pub enum Cmd {
    /// Show or change the TR-069 (CWMP) settings
    Tr069 {
        #[arg(long, value_enum)]
        enable: Option<SwitchState>,
        /// ACS URL
        #[arg(long)]
        url: Option<String>,
        #[arg(long)]
        username: Option<String>,
        #[arg(long)]
        password: Option<String>,
        /// Connection request user name
        #[arg(long)]
        request_username: Option<String>,
        #[arg(long)]
        request_password: Option<String>,
        #[arg(long)]
        request_port: Option<u32>,
        #[arg(long, value_enum)]
        periodic_inform: Option<SwitchState>,
        /// Periodic inform interval in seconds
        #[arg(long)]
        interval: Option<u64>,
        #[arg(long)]
        pretty: bool,
    },
    /// Show or change the Wi-Fi sleep schedule
    Sleep {
        #[arg(long, value_enum)]
        enable: Option<SwitchState>,
        /// Wake-up time, HH:MM
        #[arg(long)]
        wakeup: Option<String>,
        /// Sleep time, HH:MM
        #[arg(long)]
        sleep: Option<String>,
        #[arg(long)]
        pretty: bool,
    },
    /// Show or change thermal control
    Thermal {
        #[arg(value_enum)]
        state: Option<SwitchState>,
        #[arg(long)]
        pretty: bool,
    },
    /// Show the NFC settings
    Nfc {
        #[arg(long)]
        pretty: bool,
    },
    /// List installed apps
    Apps {
        #[arg(long)]
        pretty: bool,
    },
    /// Install an app package already uploaded to the router
    AppInstall {
        #[arg(long, default_value = "plugin.ipk")]
        file: String,
        #[arg(long)]
        yes: bool,
    },
    /// Remove an installed app
    AppRemove {
        file: String,
        #[arg(long)]
        yes: bool,
    },
    /// Turn sales registration on or off
    SalesRegister {
        #[arg(value_enum)]
        state: SwitchState,
    },
    /// Show or change the usage statistics (user experience improvement) program
    UserImprov {
        #[arg(value_enum)]
        state: Option<SwitchState>,
        #[arg(long)]
        pretty: bool,
    },
}

fn valid_hhmm(s: &str) -> bool {
    let Some((h, m)) = s.split_once(':') else {
        return false;
    };
    matches!((h.parse::<u8>(), m.parse::<u8>()), (Ok(h), Ok(m)) if h < 24 && m < 60)
}

fn hhmm(s: &str) -> String {
    let (h, m) = s.split_once(':').unwrap_or((s, "0"));
    format!("{:0>2}:{:0>2}", h, m)
}

pub async fn run(client: &mut Client, cmd: Cmd) -> Result<()> {
    let client = client.g5ts()?;
    match cmd {
        Cmd::Tr069 {
            enable,
            url,
            username,
            password,
            request_username,
            request_password,
            request_port,
            periodic_inform,
            interval,
            pretty,
        } => {
            let current = client.tr069_acs_info().await?;
            if enable.is_none()
                && url.is_none()
                && username.is_none()
                && password.is_none()
                && request_username.is_none()
                && request_password.is_none()
                && request_port.is_none()
                && periodic_inform.is_none()
                && interval.is_none()
            {
                return print_json(&current, pretty);
            }
            let mut s = AcsSettings::from(&current);
            if let Some(v) = enable {
                s.enable_cwmp = v.is_on();
            }
            if let Some(v) = url {
                s.server_url = v;
            }
            if let Some(v) = username {
                s.server_username = v;
            }
            if let Some(v) = password {
                s.server_password = v;
            }
            if let Some(v) = request_username {
                s.connection_request_username = v;
            }
            if let Some(v) = request_password {
                s.connection_request_password = v;
            }
            if let Some(v) = request_port {
                s.connection_request_port = v;
            }
            if let Some(v) = periodic_inform {
                s.periodic_inform_enable = v.is_on();
            }
            if let Some(v) = interval {
                s.periodic_inform_interval = v;
            }
            client.set_tr069_acs(&s).await?;
            ok()
        }
        Cmd::Sleep {
            enable,
            wakeup,
            sleep,
            pretty,
        } => {
            let current = client.sleep_parameters().await?;
            if enable.is_none() && wakeup.is_none() && sleep.is_none() {
                return print_json(&current, pretty);
            }
            let enabled = enable.map(SwitchState::is_on).unwrap_or(current.enabled());
            if !enabled {
                client.set_sleep_parameters(None).await?;
                return ok();
            }
            let pick = |arg: Option<String>, cur: Option<String>, default: &str| {
                arg.or(cur.filter(|t| t.contains(':')))
                    .unwrap_or_else(|| default.to_string())
            };
            let wakeup = pick(wakeup, current.time.wakeup, "06:00");
            let sleep = pick(sleep, current.time.sleep, "22:00");
            for t in [&wakeup, &sleep] {
                if !valid_hhmm(t) {
                    bail!("invalid time {t:?}, expected HH:MM");
                }
            }
            client
                .set_sleep_parameters(Some((&hhmm(&wakeup), &hhmm(&sleep))))
                .await?;
            ok()
        }
        Cmd::Thermal { state, pretty } => match state {
            None => print_json(&client.thermal_policy().await?, pretty),
            Some(s) => {
                client.set_thermal_control(s.is_on()).await?;
                ok()
            }
        },
        Cmd::Nfc { pretty } => print_json(&client.nfc_info().await?, pretty),
        Cmd::Apps { pretty } => print_json(&client.installed_apps().await?, pretty),
        Cmd::AppInstall { file, yes } => {
            if !yes {
                bail!("installing an app changes the router firmware; pass --yes to confirm");
            }
            client.install_app(&file).await?;
            ok()
        }
        Cmd::AppRemove { file, yes } => {
            if !yes {
                bail!("pass --yes to confirm removing {file}");
            }
            client.remove_app(&file).await?;
            ok()
        }
        Cmd::SalesRegister { state } => {
            client.set_sales_register(state.is_on()).await?;
            ok()
        }
        Cmd::UserImprov { state, pretty } => match state {
            None => print_json(&client.tr069_switch().await?, pretty),
            Some(s) => {
                client.set_user_improv(s.is_on()).await?;
                ok()
            }
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_format() {
        assert!(valid_hhmm("6:5"));
        assert!(!valid_hhmm("24:00"));
        assert!(!valid_hhmm("0600"));
        assert_eq!(hhmm("6:5"), "06:05");
    }
}
