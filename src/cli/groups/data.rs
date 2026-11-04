use anyhow::{Result, bail};
use clap::{Subcommand, ValueEnum};
use zte_cpe_rs::ConnectionMode;

use crate::cli::client::Client;
use zte_cpe_rs::g5ts::data::{TrafficLimit, TrafficLimitType, WwanIfaceSettings};

use crate::cli::args::SwitchState;
use crate::cli::output::{ok, print_json};

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum LimitTypeArg {
    /// Connected time (seconds)
    Time,
    /// Data volume
    Data,
}

impl From<LimitTypeArg> for TrafficLimitType {
    fn from(t: LimitTypeArg) -> Self {
        match t {
            LimitTypeArg::Time => TrafficLimitType::Time,
            LimitTypeArg::Data => TrafficLimitType::Data,
        }
    }
}

#[derive(Subcommand, Debug, Clone, PartialEq, Eq)]
pub enum Cmd {
    /// Show mobile data usage of the current month (bytes, packets, seconds)
    Stats {
        /// Statistics type (the web UI only uses 2 = month)
        #[arg(long = "type", default_value_t = 2)]
        stats_type: i32,
        #[arg(long)]
        pretty: bool,
    },
    /// Show the WAN interface (connection state, addresses, DNS)
    Iface {
        #[arg(long)]
        pretty: bool,
    },
    /// Change connection settings
    SetIface {
        /// Connect (on) or disconnect (off)
        #[arg(long, value_enum)]
        connect: Option<SwitchState>,
        /// Connect automatically
        #[arg(long, value_enum)]
        auto_connect: Option<SwitchState>,
        /// Allow data while roaming
        #[arg(long, value_enum)]
        roaming: Option<SwitchState>,
    },
    /// Show the monthly limit
    Limit {
        #[arg(long)]
        pretty: bool,
    },
    /// Change the monthly limit
    SetLimit {
        #[arg(long, value_enum)]
        state: Option<SwitchState>,
        #[arg(long = "type", value_enum)]
        limit_type: Option<LimitTypeArg>,
        /// Seconds for a time limit, data volume for a data limit
        #[arg(long)]
        value: Option<u64>,
        /// Alert threshold in percent
        #[arg(long)]
        alert: Option<i32>,
    },
    /// Show the automatic monthly reset of the statistics
    ClearDay {
        #[arg(long)]
        pretty: bool,
    },
    /// Change the automatic monthly reset
    SetClearDay {
        #[arg(long, value_enum)]
        state: Option<SwitchState>,
        /// Day of month (1-31)
        #[arg(long)]
        day: Option<u8>,
    },
    /// Correct the counter of the current month
    Calibrate {
        #[arg(long = "type", value_enum)]
        kind: LimitTypeArg,
        value: u64,
    },
}

pub async fn run(client: &mut Client, cmd: Cmd) -> Result<()> {
    if matches!(client, Client::Mf289f(_)) {
        let Cmd::SetIface {
            connect,
            auto_connect,
            roaming,
        } = cmd
        else {
            bail!("not supported on mf289f");
        };
        let router = client.router();
        match (auto_connect, roaming) {
            (Some(auto), Some(roam)) => {
                let mode = if auto.is_on() {
                    ConnectionMode::Auto
                } else {
                    ConnectionMode::Manual
                };
                router.set_connection_mode(mode, roam.is_on()).await?;
            }
            (None, None) => {}
            _ => bail!("mf289f needs --auto-connect and --roaming together"),
        }
        match connect {
            Some(SwitchState::On) => router.connect_network().await?,
            Some(SwitchState::Off) => router.disconnect_network().await?,
            None => {}
        }
        return ok();
    }
    let client = client.g5ts()?;
    match cmd {
        Cmd::Stats { stats_type, pretty } => {
            print_json(&client.traffic_stats_of_type(stats_type).await?, pretty)
        }
        Cmd::Iface { pretty } => print_json(&client.wwan_iface().await?, pretty),
        Cmd::SetIface {
            connect,
            auto_connect,
            roaming,
        } => {
            if connect.is_none() && auto_connect.is_none() && roaming.is_none() {
                bail!("nothing to change");
            }
            let mut settings = WwanIfaceSettings {
                enable: connect.map(SwitchState::is_on),
                ..Default::default()
            };
            if auto_connect.is_some() || roaming.is_some() {
                let current = client.wwan_iface().await?;
                settings.auto_connect = auto_connect
                    .map(SwitchState::is_on)
                    .or(current.connect_mode.map(|m| m == 1));
                settings.roaming = roaming.map(SwitchState::is_on).or(current.roam_enable);
            }
            client.set_wwan_iface(settings).await?;
            ok()
        }
        Cmd::Limit { pretty } => print_json(&client.traffic_limit_raw().await?, pretty),
        Cmd::SetLimit {
            state,
            limit_type,
            value,
            alert,
        } => {
            let current = client.traffic_limit().await?;
            let limit = TrafficLimit {
                enabled: state.map(SwitchState::is_on).unwrap_or(current.enabled),
                limit_type: limit_type.map(Into::into).unwrap_or(current.limit_type),
                value: value.unwrap_or(current.value),
                alert_percent: alert.unwrap_or(current.alert_percent),
            };
            client.set_traffic_limit(&limit).await?;
            ok()
        }
        Cmd::ClearDay { pretty } => print_json(&client.traffic_clear_day().await?, pretty),
        Cmd::SetClearDay { state, day } => {
            let current = client.traffic_clear_day().await?;
            let enabled = state
                .map(SwitchState::is_on)
                .or(current.enable)
                .unwrap_or(false);
            let day = match day {
                Some(d) => d,
                None => current
                    .clearday
                    .and_then(|d| u8::try_from(d).ok())
                    .unwrap_or(1),
            };
            client.set_traffic_clear_day(enabled, day).await?;
            ok()
        }
        Cmd::Calibrate { kind, value } => {
            client.calibrate_traffic(kind.into(), value).await?;
            ok()
        }
    }
}
