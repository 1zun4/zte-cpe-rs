//! Mobile network: signal and cell info, network mode, manual operator
//! selection, band and cell locks, antenna selection and signal quality detection.

use std::collections::HashSet;
use std::time::Duration;

use anyhow::{Context, Result, anyhow, bail};
use serde::de::Deserializer;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::bands::LteBand;
use crate::g5ts::G5tsClient;
use crate::g5ts::commands::{
    GetNetInfoCommand, NwinfoAddItemSignalQualityCommand, NwinfoDeleteItemSignalQualityCommand,
    NwinfoEndDetectSignalQualityCommand, NwinfoGetDetectRecordsCommand,
    NwinfoGetProgressAndQualityCommand, NwinfoLockNrCellCommand, NwinfoMNetselectContentsCommand,
    NwinfoMNetselectResultCommand, NwinfoMNetselectStatusCommand, NwinfoManualRegisterCommand,
    NwinfoManualScanCommand, NwinfoModifyItemSignalQualityCommand,
    NwinfoResetBandCellSettingCommand, NwinfoSetExternalAntCommand, NwinfoSetLteExtBandCommand,
    NwinfoSetSaBandlockCommand, NwinfoStartDetectSignalQualityCommand, SetNetSelectCommand,
    UciGetResponse,
};
use crate::g5ts::serde_util::{opt_i64, opt_string};

/// LTE bands offered by the web UI for band locking.
pub const LTE_BANDS: &[u16] = &[1, 3, 7, 8, 20, 28, 32, 38, 40, 41, 42, 43];
/// NR bands offered by the web UI for SA and NSA band locking.
pub const NR_BANDS: &[u16] = &[1, 3, 7, 8, 20, 28, 38, 40, 41, 75, 77, 78];

const POLL_INTERVAL: Duration = Duration::from_secs(1);
const SCAN_TIMEOUT: Duration = Duration::from_secs(180);
/// The web UI gives up after 120 polls.
const REGISTER_TIMEOUT: Duration = Duration::from_secs(120);
/// The web UI waits this long before checking the external antenna signal.
const ANTENNA_SETTLE: Duration = Duration::from_secs(2);
/// RSRP at or below this counts as no signal on an antenna.
const ANTENNA_NO_SIGNAL_DBM: i64 = -140;

fn opt_f64<'de, D: Deserializer<'de>>(d: D) -> Result<Option<f64>, D::Error> {
    Ok(match Option::<Value>::deserialize(d)? {
        Some(Value::Number(n)) => n.as_f64(),
        Some(Value::String(s)) => s.trim().parse().ok(),
        _ => None,
    })
}

/// Response of `nwinfo_get_netinfo`. Signal values are dBm (RSRP, RSSI) and dB (RSRQ, SNR).
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct NetInfo {
    /// Network mode, see [`NetSelect`].
    #[serde(default, deserialize_with = "opt_string")]
    pub net_select: Option<String>,
    /// `"manual_select"` after manual operator registration, else empty.
    #[serde(default, deserialize_with = "opt_string")]
    pub net_select_mode: Option<String>,
    /// e.g. `"LTE"`, `"ENDC"` (NSA), `"SA"`, `"limited_service"`.
    #[serde(default, deserialize_with = "opt_string")]
    pub network_type: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub domain_stat: Option<String>,
    /// 0-5
    #[serde(default, deserialize_with = "opt_i64")]
    pub signalbar: Option<i64>,
    /// `"Home"` or `"Roaming"`.
    #[serde(default, deserialize_with = "opt_string")]
    pub simcard_roam: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub network_provider: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub network_provider_fullname: Option<String>,
    #[serde(default, deserialize_with = "opt_i64")]
    pub rmcc: Option<i64>,
    #[serde(default, deserialize_with = "opt_i64")]
    pub rmnc: Option<i64>,
    #[serde(default, deserialize_with = "opt_i64")]
    pub lac_code: Option<i64>,

    /// e.g. `"LTE BAND 3"`.
    #[serde(default, deserialize_with = "opt_string")]
    pub wan_active_band: Option<String>,
    /// LTE EARFCN.
    #[serde(default, deserialize_with = "opt_i64")]
    pub wan_active_channel: Option<i64>,
    #[serde(default, deserialize_with = "opt_i64")]
    pub cell_id: Option<i64>,
    #[serde(default, deserialize_with = "opt_i64")]
    pub lte_pci: Option<i64>,
    #[serde(default, deserialize_with = "opt_string")]
    pub bandwidth: Option<String>,
    #[serde(default, deserialize_with = "opt_i64")]
    pub lte_rsrp: Option<i64>,
    #[serde(default, deserialize_with = "opt_i64")]
    pub lte_rsrq: Option<i64>,
    #[serde(default, deserialize_with = "opt_i64")]
    pub lte_rssi: Option<i64>,
    #[serde(default, deserialize_with = "opt_f64")]
    pub lte_snr: Option<f64>,
    /// Carrier aggregation, one `pci,band,?,earfcn,bandwidth;` entry per carrier.
    #[serde(default, deserialize_with = "opt_string")]
    pub lteca: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub ltecasig: Option<String>,
    #[serde(default, deserialize_with = "opt_i64")]
    pub lteca_state: Option<i64>,
    /// `pci,earfcn;` per neighbor.
    #[serde(default, deserialize_with = "opt_string")]
    pub lte_neighbor_cell: Option<String>,

    /// e.g. `"n78"`.
    #[serde(default, deserialize_with = "opt_string")]
    pub nr5g_action_band: Option<String>,
    /// NR ARFCN.
    #[serde(default, deserialize_with = "opt_i64")]
    pub nr5g_action_channel: Option<i64>,
    #[serde(default, deserialize_with = "opt_i64")]
    pub nr5g_cell_id: Option<i64>,
    #[serde(default, deserialize_with = "opt_i64")]
    pub nr5g_pci: Option<i64>,
    /// MHz
    #[serde(default, deserialize_with = "opt_string")]
    pub nr5g_bandwidth: Option<String>,
    #[serde(default, deserialize_with = "opt_i64")]
    pub nr5g_rsrp: Option<i64>,
    #[serde(default, deserialize_with = "opt_i64")]
    pub nr5g_rsrq: Option<i64>,
    #[serde(default, deserialize_with = "opt_i64")]
    pub nr5g_rssi: Option<i64>,
    #[serde(default, deserialize_with = "opt_f64")]
    pub nr5g_snr: Option<f64>,
    #[serde(default, deserialize_with = "opt_string")]
    pub nrca: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub nr_neighbor_cell: Option<String>,

    /// 3G values, unused on LTE/NR.
    #[serde(default, deserialize_with = "opt_i64")]
    pub rssi: Option<i64>,
    #[serde(default, deserialize_with = "opt_i64")]
    pub rscp: Option<i64>,
    #[serde(default, deserialize_with = "opt_string")]
    pub ecio: Option<String>,

    #[serde(default, deserialize_with = "opt_string")]
    pub lock_lte_cell: Option<String>,
    /// `pci,arfcn,band` while an NR cell lock is active.
    #[serde(default, deserialize_with = "opt_string")]
    pub lock_nr_cell: Option<String>,
    /// Hex bit mask of the allowed LTE bands (bit n-1 = band n).
    #[serde(default, deserialize_with = "opt_string")]
    pub lte_band_lock: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub gw_band_lock: Option<String>,
    /// Allowed LTE bands, `"1,3,7"`.
    #[serde(default, deserialize_with = "opt_string")]
    pub lte_band: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub nr5g_nsa_band_lock: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub nr5g_sa_band_lock: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub nr5g_nrdc_band_lock: Option<String>,

    #[serde(default, deserialize_with = "opt_i64")]
    pub nitz_sync_flag: Option<i64>,
    /// Hours from UTC, e.g. `"1.0"`.
    #[serde(default, deserialize_with = "opt_string")]
    pub nitz_timezone: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

fn parse_band_list(list: Option<&str>) -> Vec<u16> {
    list.unwrap_or_default()
        .split(',')
        .filter_map(|b| b.trim().trim_start_matches(['n', 'N']).parse().ok())
        .collect()
}

fn join_bands(bands: &[u16]) -> Result<String> {
    if bands.is_empty() {
        bail!("at least one band is required");
    }
    Ok(bands
        .iter()
        .map(u16::to_string)
        .collect::<Vec<_>>()
        .join(","))
}

impl NetInfo {
    pub fn lte_bands(&self) -> Vec<u16> {
        parse_band_list(self.lte_band.as_deref())
    }

    pub fn nr_sa_bands(&self) -> Vec<u16> {
        parse_band_list(self.nr5g_sa_band_lock.as_deref())
    }

    pub fn nr_nsa_bands(&self) -> Vec<u16> {
        parse_band_list(self.nr5g_nsa_band_lock.as_deref())
    }

    pub fn nr_cell_lock(&self) -> Option<NrCellLock> {
        let lock = self.lock_nr_cell.as_deref()?.trim();
        let mut parts = lock.split(',').map(str::trim);
        let pci = parts.next()?.parse().ok()?;
        let arfcn = parts.next()?.parse().ok()?;
        let band = parts
            .next()
            .and_then(|b| b.trim_start_matches(['n', 'N']).parse().ok())?;
        Some(NrCellLock { pci, arfcn, band })
    }

    pub fn band_locks(&self) -> BandLocks {
        BandLocks {
            lte_bands: self.lte_bands(),
            lte_band_mask: self.lte_band_lock.clone().filter(|s| !s.is_empty()),
            nr_sa_bands: self.nr_sa_bands(),
            nr_nsa_bands: self.nr_nsa_bands(),
            nr_cell: self.nr_cell_lock(),
            lte_cell: self.lock_lte_cell.clone().filter(|s| !s.is_empty()),
        }
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq, Eq)]
pub struct BandLocks {
    pub lte_bands: Vec<u16>,
    pub lte_band_mask: Option<String>,
    pub nr_sa_bands: Vec<u16>,
    pub nr_nsa_bands: Vec<u16>,
    pub nr_cell: Option<NrCellLock>,
    /// Raw `lock_lte_cell` value (LTE cell lock is not settable over ubus).
    pub lte_cell: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub struct NrCellLock {
    /// 0-1007
    pub pci: u16,
    pub arfcn: u32,
    /// NR band number without the `n`.
    pub band: u16,
}

/// Network mode (`net_select`).
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetSelect {
    /// `NETWORK_auto`, reported by the router by default.
    Auto,
    /// `4G_AND_5G`
    LteAndNr,
    /// `LTE_AND_5G` (5G NSA)
    Nsa,
    /// `Only_5G` (5G SA)
    OnlyNr,
    /// `Only_LTE`
    OnlyLte,
}

impl NetSelect {
    pub fn as_str(self) -> &'static str {
        match self {
            NetSelect::Auto => "NETWORK_auto",
            NetSelect::LteAndNr => "4G_AND_5G",
            NetSelect::Nsa => "LTE_AND_5G",
            NetSelect::OnlyNr => "Only_5G",
            NetSelect::OnlyLte => "Only_LTE",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        [
            Self::Auto,
            Self::LteAndNr,
            Self::Nsa,
            Self::OnlyNr,
            Self::OnlyLte,
        ]
        .into_iter()
        .find(|m| m.as_str() == s)
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct ScannedNetwork {
    /// 0 = unknown, 1 = available, 2 = current, 3 = forbidden.
    pub state: i32,
    pub short_name: String,
    /// MCC+MNC, e.g. `"26201"`.
    pub numeric: String,
    /// 0 = 2G, 2 = 3G, 7/13 = 4G, 9/11/12 = 5G.
    pub rat: i32,
}

/// Parse `nwinfo_m_netselect_contents`: `state,"name",numeric,rat;...`.
pub fn parse_scan_results(contents: &str) -> Vec<ScannedNetwork> {
    contents
        .split(';')
        .filter_map(|entry| {
            let f: Vec<&str> = entry.split(',').collect();
            if f.len() < 4 {
                return None;
            }
            Some(ScannedNetwork {
                state: f[0].trim().parse().ok()?,
                short_name: f[1].replace('"', ""),
                numeric: f[2].chars().filter(char::is_ascii_digit).collect(),
                rat: f[3].trim().parse().ok()?,
            })
        })
        .collect()
}

#[derive(Deserialize, Debug, Clone, Default)]
struct NetselectStatus {
    #[serde(default, deserialize_with = "opt_string")]
    m_netselect_status: Option<String>,
}

#[derive(Deserialize, Debug, Clone, Default)]
struct NetselectContents {
    #[serde(default, deserialize_with = "opt_string")]
    m_netselect_contents: Option<String>,
}

#[derive(Deserialize, Debug, Clone, Default)]
struct NetselectResult {
    #[serde(default, deserialize_with = "opt_string")]
    m_netselect_result: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum AntennaMode {
    Internal,
    External,
}

impl AntennaMode {
    pub fn as_str(self) -> &'static str {
        match self {
            AntennaMode::Internal => "internal",
            AntennaMode::External => "external",
        }
    }
}

/// UCI `zte_nwinfo.ant_ext_inter_state`.
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct AntennaState {
    /// `"internal"` or `"external"`.
    #[serde(default, deserialize_with = "opt_string")]
    pub ant_state: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub ant_ext_to_inter_flag: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// UCI `zte_nwinfo.ant_ext_int_ant_rsrp`: RSRP per antenna port in dBm.
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct AntennaRsrp {
    #[serde(default, deserialize_with = "opt_i64")]
    pub int_rsrp0: Option<i64>,
    #[serde(default, deserialize_with = "opt_i64")]
    pub int_rsrp1: Option<i64>,
    #[serde(default, deserialize_with = "opt_i64")]
    pub ext_rsrp0: Option<i64>,
    #[serde(default, deserialize_with = "opt_i64")]
    pub ext_rsrp1: Option<i64>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl AntennaRsrp {
    /// Same check as the web UI before keeping the external antennas.
    pub fn external_usable(&self) -> bool {
        [self.ext_rsrp0, self.ext_rsrp1]
            .iter()
            .all(|r| r.is_some_and(|r| r > ANTENNA_NO_SIGNAL_DBM))
    }
}

/// Response of `nwinfo_get_progress_and_quality`.
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct SignalDetectProgress {
    /// 0-3 = 0-75 %, 4 = done.
    #[serde(default, deserialize_with = "opt_i64")]
    pub progress: Option<i64>,
    /// Quality level 0-4, higher is better.
    #[serde(default, deserialize_with = "opt_i64")]
    pub quality: Option<i64>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl SignalDetectProgress {
    pub fn done(&self) -> bool {
        self.progress == Some(4)
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct SignalQualityRecord {
    /// UCI section name, used to modify or delete the record.
    pub id: String,
    pub location: String,
    pub quality: Option<i64>,
    /// Unix time in milliseconds.
    pub date: Option<i64>,
}

#[derive(Deserialize, Debug, Clone, Default)]
struct RawSignalQualityRecord {
    #[serde(default, deserialize_with = "opt_string")]
    location: Option<String>,
    #[serde(default, deserialize_with = "opt_i64")]
    quality: Option<i64>,
    #[serde(default, deserialize_with = "opt_i64")]
    date: Option<i64>,
}

fn parse_detect_records(values: Value) -> Result<Vec<SignalQualityRecord>> {
    let sections: Map<String, Value> = match values {
        Value::Null => Map::new(),
        v => serde_json::from_value(v).context("unexpected UCI response")?,
    };
    let mut records = sections
        .into_iter()
        .map(|(id, v)| {
            let raw: RawSignalQualityRecord = serde_json::from_value(v).unwrap_or_default();
            SignalQualityRecord {
                id,
                location: raw.location.unwrap_or_default(),
                quality: raw.quality,
                date: raw.date,
            }
        })
        .collect::<Vec<_>>();
    records.sort_by_key(|r| r.date);
    Ok(records)
}

impl G5tsClient {
    pub async fn net_info(&self) -> Result<NetInfo> {
        self.call(&GetNetInfoCommand::default())
            .await
            .context("Failed to get network info")
    }

    pub async fn set_net_select(&self, mode: NetSelect) -> Result<()> {
        self.send(&SetNetSelectCommand {
            net_select: mode.as_str(),
        })
        .await
        .context("Failed to set network mode")?;
        Ok(())
    }

    pub async fn band_locks(&self) -> Result<BandLocks> {
        Ok(self.net_info().await?.band_locks())
    }

    /// See [`LTE_BANDS`].
    pub async fn set_lte_bands(&self, bands: &[u16]) -> Result<()> {
        self.send(&NwinfoSetLteExtBandCommand {
            lte_band: join_bands(bands)?,
        })
        .await
        .context("Failed to set LTE bands")?;
        Ok(())
    }

    /// `None` allows all bands the web UI offers.
    pub async fn lock_lte_bands(&self, bands: Option<HashSet<LteBand>>) -> Result<()> {
        let mut list: Vec<u16> = match bands {
            Some(set) => set.into_iter().map(|b| b as u16).collect(),
            None => LTE_BANDS.to_vec(),
        };
        list.sort_unstable();
        self.set_lte_bands(&list).await
    }

    /// See [`NR_BANDS`].
    pub async fn set_nr_sa_bands(&self, bands: &[u16]) -> Result<()> {
        self.send(&NwinfoSetSaBandlockCommand::sa(join_bands(bands)?))
            .await
            .context("Failed to set NR SA bands")?;
        Ok(())
    }

    pub async fn set_nr_nsa_bands(&self, bands: &[u16]) -> Result<()> {
        self.send(&NwinfoSetSaBandlockCommand::nsa(join_bands(bands)?))
            .await
            .context("Failed to set NR NSA bands")?;
        Ok(())
    }

    pub async fn lock_nr_cell(&self, cell: NrCellLock) -> Result<()> {
        self.send(&NwinfoLockNrCellCommand {
            lock_nr_pci: cell.pci.to_string(),
            lock_nr_earfcn: cell.arfcn.to_string(),
            lock_nr_cell_band: cell.band.to_string(),
        })
        .await
        .context("Failed to lock NR cell")?;
        Ok(())
    }

    /// The router needs about 25 s to apply this.
    pub async fn reset_band_cell_locks(&self) -> Result<()> {
        self.send(&NwinfoResetBandCellSettingCommand::default())
            .await
            .context("Failed to reset band and cell locks")?;
        Ok(())
    }

    pub async fn network_scan_start(&self) -> Result<()> {
        self.send(&NwinfoManualScanCommand::default())
            .await
            .context("Failed to start network scan")?;
        Ok(())
    }

    /// `"manual_selecting"` while scanning, `"manual_search_fail"` on failure.
    pub async fn network_scan_status(&self) -> Result<String> {
        let r: NetselectStatus = self
            .call(&NwinfoMNetselectStatusCommand::default())
            .await
            .context("Failed to get network scan status")?;
        Ok(r.m_netselect_status.unwrap_or_default())
    }

    pub async fn network_scan_results(&self) -> Result<Vec<ScannedNetwork>> {
        let r: NetselectContents = self
            .call(&NwinfoMNetselectContentsCommand::default())
            .await
            .context("Failed to get network scan results")?;
        Ok(parse_scan_results(
            &r.m_netselect_contents.unwrap_or_default(),
        ))
    }

    /// Takes up to a few minutes.
    pub async fn scan_networks(&self) -> Result<Vec<ScannedNetwork>> {
        self.network_scan_start().await?;
        let deadline = tokio::time::Instant::now() + SCAN_TIMEOUT;
        loop {
            tokio::time::sleep(POLL_INTERVAL).await;
            match self.network_scan_status().await?.as_str() {
                "manual_selecting" if tokio::time::Instant::now() >= deadline => {
                    bail!("timed out waiting for network scan")
                }
                "manual_selecting" => {}
                "manual_search_fail" => bail!("network scan failed"),
                _ => return self.network_scan_results().await,
            }
        }
    }

    pub async fn network_register_start(&self, numeric: &str, rat: i32) -> Result<()> {
        self.send(&NwinfoManualRegisterCommand {
            m_mcc_mnc: numeric.to_string(),
            m_rat: rat.to_string(),
        })
        .await
        .context("Failed to start network registration")?;
        Ok(())
    }

    /// `"manual_success"`, `"manual_fail"` or pending.
    pub async fn network_register_result(&self) -> Result<String> {
        let r: NetselectResult = self
            .call(&NwinfoMNetselectResultCommand::default())
            .await
            .context("Failed to get network registration result")?;
        Ok(r.m_netselect_result.unwrap_or_default())
    }

    /// Takes `numeric` and `rat` from [`scan_networks`](Self::scan_networks). Waits for the result.
    pub async fn register_network(&self, numeric: &str, rat: i32) -> Result<()> {
        if numeric.is_empty() || ![0, 2, 7, 9, 11, 12, 13, 14].contains(&rat) {
            bail!("invalid operator {numeric:?} or access technology {rat}");
        }
        self.network_register_start(numeric, rat).await?;
        let deadline = tokio::time::Instant::now() + REGISTER_TIMEOUT;
        loop {
            tokio::time::sleep(POLL_INTERVAL).await;
            match self.network_register_result().await?.as_str() {
                "manual_success" => return Ok(()),
                "manual_fail" => bail!("registration on {numeric} failed"),
                _ if tokio::time::Instant::now() >= deadline => {
                    bail!("timed out waiting for registration on {numeric}")
                }
                _ => {}
            }
        }
    }

    pub async fn antenna_state(&self) -> Result<AntennaState> {
        self.uci_section("zte_nwinfo", "ant_ext_inter_state")
            .await
            .context("Failed to get antenna state")
    }

    pub async fn antenna_rsrp(&self) -> Result<AntennaRsrp> {
        self.uci_section("zte_nwinfo", "ant_ext_int_ant_rsrp")
            .await
            .context("Failed to get antenna RSRP")
    }

    pub async fn set_antenna(&self, mode: AntennaMode) -> Result<()> {
        self.send(&NwinfoSetExternalAntCommand {
            ant_ext_inter_state: mode.as_str(),
        })
        .await
        .context("Failed to set antenna")?;
        Ok(())
    }

    /// Switch to the external antennas like the web UI: if they have no signal
    /// after two seconds, switch back to internal and fail.
    pub async fn use_external_antenna(&self) -> Result<AntennaRsrp> {
        self.set_antenna(AntennaMode::External).await?;
        tokio::time::sleep(ANTENNA_SETTLE).await;
        let rsrp = self.antenna_rsrp().await?;
        if !rsrp.external_usable() {
            self.set_antenna(AntennaMode::Internal).await?;
            bail!(
                "no signal on the external antennas (RSRP {:?} / {:?}), switched back to internal",
                rsrp.ext_rsrp0,
                rsrp.ext_rsrp1
            );
        }
        Ok(rsrp)
    }

    pub async fn signal_detect_start(&self) -> Result<()> {
        self.send(&NwinfoStartDetectSignalQualityCommand::default())
            .await
            .context("Failed to start signal quality detection")?;
        Ok(())
    }

    pub async fn signal_detect_cancel(&self) -> Result<()> {
        self.send(&NwinfoEndDetectSignalQualityCommand::default())
            .await
            .context("Failed to cancel signal quality detection")?;
        Ok(())
    }

    pub async fn signal_detect_progress(&self) -> Result<SignalDetectProgress> {
        self.call(&NwinfoGetProgressAndQualityCommand::default())
            .await
            .context("Failed to get signal quality detection progress")
    }

    /// Returns the quality level (0-4).
    pub async fn detect_signal_quality(&self) -> Result<i64> {
        self.signal_detect_start().await?;
        let deadline = tokio::time::Instant::now() + SCAN_TIMEOUT;
        loop {
            tokio::time::sleep(POLL_INTERVAL).await;
            let p = self.signal_detect_progress().await?;
            if p.done() {
                return p
                    .quality
                    .ok_or_else(|| anyhow!("router reported no quality value"));
            }
            if tokio::time::Instant::now() >= deadline {
                let _ = self.signal_detect_cancel().await;
                bail!("timed out waiting for signal quality detection");
            }
        }
    }

    /// Oldest first.
    pub async fn signal_quality_records(&self) -> Result<Vec<SignalQualityRecord>> {
        let resp: UciGetResponse = self
            .call(&NwinfoGetDetectRecordsCommand::default())
            .await
            .context("Failed to get signal quality records")?;
        parse_detect_records(resp.values)
    }

    /// `date_ms` is Unix time in milliseconds.
    pub async fn add_signal_quality_record(
        &self,
        location: &str,
        quality: i64,
        date_ms: i64,
    ) -> Result<()> {
        if location.contains("($)") {
            bail!("location must not contain \"($)\"");
        }
        self.send(&NwinfoAddItemSignalQualityCommand {
            location: location.to_string(),
            quality: quality.to_string(),
            date: date_ms.to_string(),
        })
        .await
        .context("Failed to save signal quality record")?;
        Ok(())
    }

    pub async fn rename_signal_quality_record(&self, id: &str, location: &str) -> Result<()> {
        self.send(&NwinfoModifyItemSignalQualityCommand {
            section_id: vec![id.to_string()],
            location: location.to_string(),
        })
        .await
        .context("Failed to modify signal quality record")?;
        Ok(())
    }

    pub async fn delete_signal_quality_record(&self, id: &str) -> Result<()> {
        self.send(&NwinfoDeleteItemSignalQualityCommand {
            section_id: vec![id.to_string()],
        })
        .await
        .context("Failed to delete signal quality record")?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn netinfo_sample() {
        let n: NetInfo = serde_json::from_value(json!({
            "net_select": "NETWORK_auto", "net_select_mode": "", "network_type": "ENDC",
            "signalbar": "5", "simcard_roam": "Home", "wan_active_band": "LTE BAND 3",
            "rmcc": 262, "rmnc": 1, "network_provider": "Operator", "cell_id": 12345,
            "lte_pci": 300, "wan_active_channel": 1300, "nr5g_pci": 897,
            "nr5g_action_channel": 431070, "nr5g_action_band": "n1", "nr5g_bandwidth": "20",
            "lteca": "300,3,3010,1300,20.0;", "lock_lte_cell": "", "lock_nr_cell": "",
            "lte_band_lock": "0x7a0880800c5", "lte_band": "1,3,7,8,20,28,32,38,40,41,42,43",
            "nr5g_nsa_band_lock": "", "nr5g_sa_band_lock": "1,3,8,28,41,77,78,7,20,38,40,75",
            "nitz_timezone": "1.0", "nr5g_rsrp": -92, "nr5g_rsrq": -11, "nr5g_snr": "16.5",
            "lte_rsrp": -95, "lte_snr": "12.0", "rscp": 0, "ecio": "", "new_field": 1
        }))
        .unwrap();
        assert_eq!(n.signalbar, Some(5));
        assert_eq!(n.nr5g_snr, Some(16.5));
        assert_eq!(n.lte_rsrp, Some(-95));
        assert_eq!(
            NetSelect::parse(n.net_select.as_deref().unwrap()),
            Some(NetSelect::Auto)
        );
        assert!(n.extra.contains_key("new_field"));
        let locks = n.band_locks();
        assert_eq!(locks.lte_bands, LTE_BANDS);
        assert_eq!(locks.nr_sa_bands.len(), 12);
        assert!(locks.nr_nsa_bands.is_empty());
        assert_eq!(locks.nr_cell, None);
        assert_eq!(locks.lte_cell, None);
    }

    #[test]
    fn nr_cell_lock() {
        let n = NetInfo {
            lock_nr_cell: Some("897,431070,1".into()),
            ..Default::default()
        };
        assert_eq!(
            n.nr_cell_lock(),
            Some(NrCellLock {
                pci: 897,
                arfcn: 431070,
                band: 1
            })
        );
        let n = NetInfo {
            lock_nr_cell: Some(",,".into()),
            ..Default::default()
        };
        assert_eq!(n.nr_cell_lock(), None);
    }

    #[test]
    fn scan_results() {
        let r = parse_scan_results(
            "2,\"Telekom.de\",26201,7;1,\"vodafone\",\"26202\",12;3,\"o2\",26203,0;",
        );
        assert_eq!(r.len(), 3);
        assert_eq!(
            r[0],
            ScannedNetwork {
                state: 2,
                short_name: "Telekom.de".into(),
                numeric: "26201".into(),
                rat: 7
            }
        );
        assert_eq!(r[1].numeric, "26202");
        assert_eq!(r[1].rat, 12);
        assert!(parse_scan_results("").is_empty());
    }

    #[test]
    fn progress_sample() {
        let p: SignalDetectProgress =
            serde_json::from_value(json!({"progress": "", "quality": ""})).unwrap();
        assert_eq!(p.progress, None);
        assert!(!p.done());
        let p: SignalDetectProgress =
            serde_json::from_value(json!({"progress": "4", "quality": "3"})).unwrap();
        assert!(p.done());
        assert_eq!(p.quality, Some(3));
    }

    #[test]
    fn antenna_samples() {
        let s: AntennaState =
            serde_json::from_value(json!({"ant_state": "internal", "ant_ext_to_inter_flag": ""}))
                .unwrap();
        assert_eq!(s.ant_state.as_deref(), Some("internal"));
        let r: AntennaRsrp = serde_json::from_value(
            json!({"int_rsrp0": "-83", "int_rsrp1": "-75", "ext_rsrp0": "-82", "ext_rsrp1": "-75"}),
        )
        .unwrap();
        assert_eq!(r.int_rsrp0, Some(-83));
        assert!(r.external_usable());
        let r: AntennaRsrp =
            serde_json::from_value(json!({"ext_rsrp0": "-140", "ext_rsrp1": "-75"})).unwrap();
        assert!(!r.external_usable());
        let r: AntennaRsrp =
            serde_json::from_value(json!({"ext_rsrp0": "", "ext_rsrp1": "-75"})).unwrap();
        assert!(!r.external_usable());
    }

    #[test]
    fn detect_records() {
        let r = parse_detect_records(json!({
            "cfg02": {".type": "detect_quality_recorder", "location": "Attic", "quality": "4", "date": "1760000001000"},
            "cfg01": {".type": "detect_quality_recorder", "location": "Kitchen", "quality": "2", "date": "1760000000000"}
        }))
        .unwrap();
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].id, "cfg01");
        assert_eq!(r[0].quality, Some(2));
        assert_eq!(r[1].location, "Attic");
        assert!(parse_detect_records(Value::Null).unwrap().is_empty());
    }

    #[test]
    fn band_helpers() {
        assert_eq!(join_bands(&[1, 3, 78]).unwrap(), "1,3,78");
        assert!(join_bands(&[]).is_err());
        assert_eq!(parse_band_list(Some("n1, n78")), vec![1, 78]);
    }
}
