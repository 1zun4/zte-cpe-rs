use std::collections::HashSet;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Result, bail};
use clap::{Subcommand, ValueEnum};
use zte_cpe_rs::BearerPreference;
use zte_cpe_rs::bands::LteBand;

use crate::cli::client::Client;
use zte_cpe_rs::g5ts::network::{AntennaMode, NetSelect, NrCellLock};

use crate::cli::output::{ok, print_json};

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ModeArg {
    /// Router default (NETWORK_auto)
    Auto,
    /// 5G and 4G
    LteNr,
    /// 5G NSA
    Nsa,
    /// 5G SA only
    Sa,
    /// 4G only
    Lte,
    /// 2G only (MF289F)
    Gsm,
    /// 3G only (MF289F)
    Wcdma,
}

fn net_select(m: ModeArg) -> Result<NetSelect> {
    Ok(match m {
        ModeArg::Auto => NetSelect::Auto,
        ModeArg::LteNr => NetSelect::LteAndNr,
        ModeArg::Nsa => NetSelect::Nsa,
        ModeArg::Sa => NetSelect::OnlyNr,
        ModeArg::Lte => NetSelect::OnlyLte,
        ModeArg::Gsm | ModeArg::Wcdma => bail!("GSM/WCDMA only modes are not supported on g5ts"),
    })
}

fn bearer(m: ModeArg) -> BearerPreference {
    match m {
        ModeArg::Auto => BearerPreference::Auto,
        ModeArg::LteNr => BearerPreference::LteAndNr5g,
        ModeArg::Nsa => BearerPreference::Nr5gNsa,
        ModeArg::Sa => BearerPreference::OnlyNr5g,
        ModeArg::Lte => BearerPreference::OnlyLte,
        ModeArg::Gsm => BearerPreference::OnlyGsm,
        ModeArg::Wcdma => BearerPreference::OnlyWcdma,
    }
}

fn mf289f_bands(list: &str) -> Result<Option<HashSet<LteBand>>> {
    if list.eq_ignore_ascii_case("all") {
        return Ok(None);
    }
    list.split(',')
        .map(|b| match b.trim().trim_start_matches(['b', 'B']) {
            "1" => Ok(LteBand::Band1),
            "3" => Ok(LteBand::Band3),
            "7" => Ok(LteBand::Band7),
            "8" => Ok(LteBand::Band8),
            "20" => Ok(LteBand::Band20),
            "28" => Ok(LteBand::Band28),
            "32" => Ok(LteBand::Band32),
            "38" => Ok(LteBand::Band38),
            other => bail!("band {other:?} is not supported on mf289f"),
        })
        .collect::<Result<HashSet<_>>>()
        .map(Some)
}

async fn run_mf289f(client: &mut Client, cmd: Cmd) -> Result<()> {
    let router = client.router();
    match cmd {
        Cmd::SetMode { mode } => router.set_network_bearer_preference(bearer(mode)).await?,
        Cmd::LockLte { bands } => router.select_lte_band(mf289f_bands(&bands)?).await?,
        Cmd::Unlock => router.select_lte_band(None).await?,
        _ => bail!("not supported on mf289f"),
    }
    ok()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum AntennaArg {
    Internal,
    External,
}

#[derive(Subcommand, Debug, Clone, PartialEq, Eq)]
pub enum Cmd {
    /// Show signal, cell and band information
    Info {
        #[arg(long)]
        pretty: bool,
    },
    /// Set the network mode
    SetMode {
        #[arg(value_enum)]
        mode: ModeArg,
    },
    /// Scan for operators (takes a while)
    Scan {
        #[arg(long)]
        pretty: bool,
    },
    /// Register manually on an operator from a scan
    Register {
        /// MCC+MNC, e.g. 26201
        numeric: String,
        /// Access technology from the scan (7 = LTE, 12 = NR)
        rat: i32,
    },
    /// Show the current band and cell locks
    Bands {
        #[arg(long)]
        pretty: bool,
    },
    /// Restrict LTE to these bands (comma separated, or "all")
    LockLte { bands: String },
    /// Restrict 5G SA to these bands (comma separated, or "all")
    LockNrSa { bands: String },
    /// Restrict 5G NSA to these bands (comma separated, or "all")
    LockNrNsa { bands: String },
    /// Lock to one 5G cell
    LockNrCell {
        #[arg(long)]
        pci: u16,
        #[arg(long)]
        arfcn: u32,
        /// NR band number without the "n"
        #[arg(long)]
        band: u16,
    },
    /// Remove all band and cell locks
    Unlock,
    /// Show antenna selection and RSRP per antenna
    Antenna {
        #[arg(long)]
        pretty: bool,
    },
    /// Select internal or external antennas
    SetAntenna {
        #[arg(value_enum)]
        mode: AntennaArg,
        /// Keep the external antennas even without signal
        #[arg(long)]
        no_check: bool,
    },
    /// Measure the signal quality at the current position (0-4)
    Detect {
        /// Save the result under this location name
        #[arg(long)]
        save: Option<String>,
    },
    /// Cancel a running signal quality measurement
    DetectCancel,
    /// Show the progress of a running measurement
    DetectProgress {
        #[arg(long)]
        pretty: bool,
    },
    /// List saved signal quality measurements
    Records {
        #[arg(long)]
        pretty: bool,
    },
    /// Rename a saved measurement
    RenameRecord { id: String, location: String },
    /// Delete a saved measurement
    DeleteRecord { id: String },
}

fn parse_bands(list: &str, all: &[u16]) -> Result<Vec<u16>> {
    if list.eq_ignore_ascii_case("all") {
        return Ok(all.to_vec());
    }
    let bands = list
        .split(',')
        .map(|b| {
            let b = b.trim().trim_start_matches(['b', 'B', 'n', 'N']);
            b.parse::<u16>()
                .map_err(|_| anyhow::anyhow!("invalid band {b:?}"))
        })
        .collect::<Result<Vec<_>>>()?;
    if let Some(b) = bands.iter().find(|b| !all.contains(b)) {
        bail!("band {b} is not supported (supported: {all:?})");
    }
    Ok(bands)
}

pub async fn run(client: &mut Client, cmd: Cmd) -> Result<()> {
    if matches!(client, Client::Mf289f(_)) {
        return run_mf289f(client, cmd).await;
    }
    let client = client.g5ts()?;
    use zte_cpe_rs::g5ts::network::{LTE_BANDS, NR_BANDS};
    match cmd {
        Cmd::Info { pretty } => print_json(&client.net_info().await?, pretty),
        Cmd::SetMode { mode } => {
            client.set_net_select(net_select(mode)?).await?;
            ok()
        }
        Cmd::Scan { pretty } => print_json(&client.scan_networks().await?, pretty),
        Cmd::Register { numeric, rat } => {
            client.register_network(&numeric, rat).await?;
            ok()
        }
        Cmd::Bands { pretty } => print_json(&client.band_locks().await?, pretty),
        Cmd::LockLte { bands } => {
            client
                .set_lte_bands(&parse_bands(&bands, LTE_BANDS)?)
                .await?;
            ok()
        }
        Cmd::LockNrSa { bands } => {
            client
                .set_nr_sa_bands(&parse_bands(&bands, NR_BANDS)?)
                .await?;
            ok()
        }
        Cmd::LockNrNsa { bands } => {
            client
                .set_nr_nsa_bands(&parse_bands(&bands, NR_BANDS)?)
                .await?;
            ok()
        }
        Cmd::LockNrCell { pci, arfcn, band } => {
            if pci > 1007 {
                bail!("PCI must be 0-1007");
            }
            client.lock_nr_cell(NrCellLock { pci, arfcn, band }).await?;
            ok()
        }
        Cmd::Unlock => {
            client.reset_band_cell_locks().await?;
            ok()
        }
        Cmd::Antenna { pretty } => {
            let state = client.antenna_state().await?;
            let rsrp = client.antenna_rsrp().await?;
            print_json(&serde_json::json!({ "state": state, "rsrp": rsrp }), pretty)
        }
        Cmd::SetAntenna { mode, no_check } => {
            match (mode, no_check) {
                (AntennaArg::Internal, _) => client.set_antenna(AntennaMode::Internal).await?,
                (AntennaArg::External, true) => client.set_antenna(AntennaMode::External).await?,
                (AntennaArg::External, false) => {
                    client.use_external_antenna().await?;
                }
            }
            ok()
        }
        Cmd::Detect { save } => {
            let quality = client.detect_signal_quality().await?;
            println!("{quality}");
            if let Some(location) = save {
                let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis() as i64;
                client
                    .add_signal_quality_record(&location, quality, now)
                    .await?;
            }
            Ok(())
        }
        Cmd::DetectCancel => {
            client.signal_detect_cancel().await?;
            ok()
        }
        Cmd::DetectProgress { pretty } => {
            print_json(&client.signal_detect_progress().await?, pretty)
        }
        Cmd::Records { pretty } => print_json(&client.signal_quality_records().await?, pretty),
        Cmd::RenameRecord { id, location } => {
            client.rename_signal_quality_record(&id, &location).await?;
            ok()
        }
        Cmd::DeleteRecord { id } => {
            client.delete_signal_quality_record(&id).await?;
            ok()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bands() {
        assert_eq!(
            parse_bands("1, b3,20", &[1, 3, 20]).unwrap(),
            vec![1, 3, 20]
        );
        assert_eq!(parse_bands("all", &[1, 3]).unwrap(), vec![1, 3]);
        assert!(parse_bands("2", &[1, 3]).is_err());
        assert!(parse_bands("x", &[1, 3]).is_err());
    }
}
