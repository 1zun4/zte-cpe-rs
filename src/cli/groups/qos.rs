use crate::cli::client::Client;
use anyhow::Result;
use clap::Subcommand;
use zte_cpe_rs::g5ts::qos::QosSettings;

use crate::cli::args::SwitchState;
use crate::cli::output::{ok, print_json};

#[derive(Subcommand, Debug, Clone, PartialEq, Eq)]
pub enum Cmd {
    /// Show QoS settings (empty if the firmware has none)
    Show {
        #[arg(long)]
        pretty: bool,
    },
    /// Change QoS settings; unset options keep their current value
    Set {
        #[arg(long)]
        upload_rate: Option<String>,
        /// Raw unit code
        #[arg(long)]
        upload_unit: Option<String>,
        #[arg(long)]
        download_rate: Option<String>,
        /// Raw unit code
        #[arg(long)]
        download_unit: Option<String>,
        #[arg(long, value_enum)]
        smart: Option<SwitchState>,
        /// Raw smart QoS priority type
        #[arg(long)]
        smart_type: Option<String>,
    },
}

pub async fn run(client: &mut Client, cmd: Cmd) -> Result<()> {
    let client = client.g5ts()?;
    match cmd {
        Cmd::Show { pretty } => print_json(&client.qos_settings().await?, pretty),
        Cmd::Set {
            upload_rate,
            upload_unit,
            download_rate,
            download_unit,
            smart,
            smart_type,
        } => {
            let cur = client.qos_settings().await?;
            let settings = QosSettings {
                upload_total_limit_rate: upload_rate.or(cur.upload_total_limit_rate),
                upload_total_limit_unit: upload_unit.or(cur.upload_total_limit_unit),
                download_total_limit_rate: download_rate.or(cur.download_total_limit_rate),
                download_total_limit_unit: download_unit.or(cur.download_total_limit_unit),
                qos_smart_switch: smart
                    .map(|s| if s.is_on() { "1" } else { "0" }.to_string())
                    .or(cur.qos_smart_switch),
                qos_smart_pri_type: smart_type.or(cur.qos_smart_pri_type),
                extra: Default::default(),
            };
            client.qos_set_settings(&settings).await?;
            ok()
        }
    }
}
