use anyhow::{Result, bail};
use clap::{Subcommand, ValueEnum};
use serde_json::{Map, Value};
use crate::cli::client::Client;
use zte_cpe_rs::g5ts::commands::WlanStaConnectCommand;
use zte_cpe_rs::g5ts::wlan::{
    WlanApSettings, WlanCoverage, WlanInitialSettings, WlanMacFilterMode, WlanRadioSettings,
    WpsAction,
};

use crate::cli::args::SwitchState;
use crate::cli::output::{ok, print_json};

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ApArg {
    #[value(name = "main_2g")]
    Main2g,
    #[value(name = "main_5g")]
    Main5g,
    #[value(name = "guest_2g")]
    Guest2g,
    #[value(name = "guest_5g")]
    Guest5g,
}

impl ApArg {
    fn section(self) -> &'static str {
        match self {
            ApArg::Main2g => "main_2g",
            ApArg::Main5g => "main_5g",
            ApArg::Guest2g => "guest_2g",
            ApArg::Guest5g => "guest_5g",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum BandArg {
    #[value(name = "2g")]
    G2,
    #[value(name = "5g")]
    G5,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum CoverageArg {
    Long,
    Medium,
    Short,
}

impl From<CoverageArg> for WlanCoverage {
    fn from(c: CoverageArg) -> Self {
        match c {
            CoverageArg::Long => WlanCoverage::Long,
            CoverageArg::Medium => WlanCoverage::Medium,
            CoverageArg::Short => WlanCoverage::Short,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum MacFilterArg {
    Allow,
    Deny,
    Disable,
}

impl From<MacFilterArg> for WlanMacFilterMode {
    fn from(m: MacFilterArg) -> Self {
        match m {
            MacFilterArg::Allow => WlanMacFilterMode::Allow,
            MacFilterArg::Deny => WlanMacFilterMode::Deny,
            MacFilterArg::Disable => WlanMacFilterMode::Disable,
        }
    }
}

#[derive(Subcommand, Debug, Clone, PartialEq, Eq)]
pub enum Cmd {
    /// Show the Wi-Fi module state
    Status {
        #[arg(long)]
        pretty: bool,
    },
    /// List all interfaces with their decrypted keys
    Ifaces {
        #[arg(long)]
        pretty: bool,
    },
    /// Show the decrypted Wi-Fi keys
    Keys {
        #[arg(long)]
        pretty: bool,
    },
    /// Show a raw zwrt_wlan section (main_2g, guest_5g, radio2, zte_mbb, ...)
    Section {
        name: String,
        #[arg(long)]
        pretty: bool,
    },
    /// Show or change an access point; unspecified options keep their current values
    Ap {
        #[arg(value_enum)]
        section: ApArg,
        /// Only switch the access point on or off
        #[arg(long, value_enum)]
        enabled: Option<SwitchState>,
        #[arg(long)]
        ssid: Option<String>,
        #[arg(long)]
        password: Option<String>,
        /// none, psk2+ccmp, psk-mixed+tkip+ccmp, sae, sae-mixed
        #[arg(long)]
        encryption: Option<String>,
        #[arg(long, value_enum)]
        hidden: Option<SwitchState>,
        /// Client isolation
        #[arg(long, value_enum)]
        isolate: Option<SwitchState>,
        /// Protected management frames (psk2 modes only)
        #[arg(long, value_enum)]
        pmf: Option<SwitchState>,
        /// Show the QR code in the web UI
        #[arg(long, value_enum)]
        qr: Option<SwitchState>,
        #[arg(long)]
        pretty: bool,
    },
    /// First-login Wi-Fi setup (SSID and password of the main networks)
    InitialSetup {
        #[arg(long)]
        ssid: String,
        #[arg(long)]
        password: String,
        #[arg(long, default_value = "sae-mixed")]
        encryption: String,
        /// Separate 5 GHz SSID; without it band steering is enabled and 5 GHz uses the 2.4 GHz settings
        #[arg(long)]
        ssid_5g: Option<String>,
        #[arg(long)]
        password_5g: Option<String>,
    },
    /// Show or change global switches; unspecified options keep their current values
    Switch {
        #[arg(long, value_enum)]
        wifi: Option<SwitchState>,
        #[arg(long, value_enum)]
        band_steering: Option<SwitchState>,
        #[arg(long)]
        pretty: bool,
    },
    /// Write raw zte_mbb fields (key=value)
    SetMbb {
        #[arg(required = true)]
        fields: Vec<String>,
    },
    /// Show or change a chip; unspecified options keep their current values
    Radio {
        #[arg(value_enum)]
        band: BandArg,
        /// e.g. 11beg, 11axa
        #[arg(long)]
        mode: Option<String>,
        /// 0 = auto
        #[arg(long)]
        channel: Option<String>,
        /// e.g. HT20, HT40, VHT80, VHT160
        #[arg(long)]
        bandwidth: Option<String>,
        #[arg(long)]
        max_clients: Option<String>,
        #[arg(long, value_enum)]
        wifi6: Option<SwitchState>,
        #[arg(long)]
        pretty: bool,
    },
    /// Set the country code of both chips
    Country { code: String },
    /// Set the transmit power of both chips
    Coverage {
        #[arg(value_enum)]
        coverage: CoverageArg,
    },
    /// Switch beamforming
    Beamforming {
        #[arg(value_enum)]
        state: SwitchState,
    },
    /// Switch automatic channel optimization
    AutoChannel {
        #[arg(value_enum)]
        state: SwitchState,
    },
    /// Optimize the channel once now
    OptimizeChannel,
    /// Show or change guest access; unspecified options keep their current values
    Guest {
        #[arg(long, value_enum)]
        enabled: Option<SwitchState>,
        /// Active time in minutes, 0 = unlimited
        #[arg(long)]
        minutes: Option<u32>,
        #[arg(long)]
        pretty: bool,
    },
    /// Show the remaining guest access time
    GuestLeftTime {
        #[arg(long)]
        pretty: bool,
    },
    /// Show or change the MAC filter of all access points
    MacFilter {
        #[arg(long, value_enum)]
        mode: Option<MacFilterArg>,
        #[arg(long)]
        add: Vec<String>,
        #[arg(long)]
        remove: Vec<String>,
        #[arg(long)]
        pretty: bool,
    },
    /// Show the WPS state
    Wps {
        #[arg(long)]
        pretty: bool,
    },
    /// Start WPS (push button, or with --pin of the client)
    WpsStart {
        #[arg(value_enum, default_value = "main_2g")]
        section: ApArg,
        #[arg(long)]
        pin: Option<String>,
        /// Also start on the matching 5 GHz access point (default: when band steering is on)
        #[arg(long, value_enum)]
        both_bands: Option<SwitchState>,
    },
    /// Start an AP bridge scan
    Scan,
    /// Show the AP bridge scan results
    ScanResults {
        #[arg(long)]
        pretty: bool,
    },
    /// Connect the AP bridge to an upstream network
    StaConnect {
        #[arg(long)]
        ssid: String,
        #[arg(long)]
        psk: Option<String>,
        /// BSSID
        #[arg(long)]
        mac: Option<String>,
        #[arg(long)]
        encryption: Option<String>,
    },
    /// Disconnect the AP bridge
    StaDisconnect,
    /// Show the DFS scan state
    Dfs {
        #[arg(long)]
        pretty: bool,
    },
    /// List connected mesh satellites
    MeshAgents {
        #[arg(long)]
        pretty: bool,
    },
    /// List mesh satellites seen before
    MeshHistory {
        #[arg(long)]
        pretty: bool,
    },
    /// Forget an offline mesh satellite
    MeshRemove { mac: String },
    /// Build a mesh as controller and wait for the result
    MeshDeploy,
    /// Import SSID and key from the previous router
    WifiMove {
        #[arg(long)]
        pretty: bool,
    },
    /// Show the Wi-Fi moving state
    WifiMoveStatus {
        #[arg(long)]
        pretty: bool,
    },
    /// Set the NFC Wi-Fi tag
    Nfc {
        #[arg(value_enum)]
        state: SwitchState,
        #[arg(long, default_value_t = 1)]
        flag: i64,
    },
}

fn on(s: Option<SwitchState>) -> Option<bool> {
    s.map(SwitchState::is_on)
}

fn parse_fields(fields: &[String]) -> Result<Map<String, Value>> {
    fields
        .iter()
        .map(|f| match f.split_once('=') {
            Some((k, v)) => Ok((k.to_string(), Value::String(v.to_string()))),
            None => bail!("expected key=value, got {f}"),
        })
        .collect()
}

pub async fn run(client: &mut Client, cmd: Cmd) -> Result<()> {
    let client = client.g5ts()?;
    match cmd {
        Cmd::Status { pretty } => print_json(&client.wlan_report().await?, pretty),
        Cmd::Ifaces { pretty } => print_json(&client.wlan_ifaces().await?, pretty),
        Cmd::Keys { pretty } => print_json(&client.wlan_keys().await?, pretty),
        Cmd::Section { name, pretty } => {
            print_json(&client.wlan_section::<Value>(&name).await?, pretty)
        }
        Cmd::Ap {
            section,
            enabled,
            ssid,
            password,
            encryption,
            hidden,
            isolate,
            pmf,
            qr,
            pretty,
        } => {
            let name = section.section();
            let current = client.wlan_ap(name).await?;
            let other = ssid.is_some()
                || password.is_some()
                || encryption.is_some()
                || hidden.is_some()
                || isolate.is_some()
                || pmf.is_some()
                || qr.is_some();
            if !other {
                return match enabled {
                    Some(state) => {
                        client.set_wlan_ap_enabled(&[name], state.is_on()).await?;
                        ok()
                    }
                    None => print_json(&current, pretty),
                };
            }
            let password = match password {
                Some(p) => Some(p),
                None => client.wlan_keys().await?.remove(name),
            };
            let settings = WlanApSettings {
                enabled: on(enabled).unwrap_or(current.disabled != Some(true)),
                ssid: ssid.or(current.ssid).unwrap_or_default(),
                hidden: on(hidden).unwrap_or(current.hidden == Some(true)),
                isolate: on(isolate).unwrap_or(current.isolate == Some(true)),
                encryption: encryption
                    .or(current.encryption)
                    .unwrap_or_else(|| "none".into()),
                password,
                pmf: on(pmf).unwrap_or(current.pmf == Some(true)),
                qr_image_show: on(qr).or(current.qr_image_show),
                sync_params: None,
            };
            if settings.ssid.is_empty() {
                bail!("SSID must not be empty");
            }
            client.set_wlan_aps(&[(name, &settings)]).await?;
            ok()
        }
        Cmd::InitialSetup {
            ssid,
            password,
            encryption,
            ssid_5g,
            password_5g,
        } => {
            let band_steering = ssid_5g.is_none();
            client
                .set_wlan_initial(&WlanInitialSettings {
                    band_steering,
                    ssid_2g: ssid.clone(),
                    encryption_2g: encryption.clone(),
                    password_2g: password.clone(),
                    sync_params: band_steering,
                    ssid_5g: ssid_5g.unwrap_or(ssid),
                    encryption_5g: encryption,
                    password_5g: password_5g.unwrap_or(password),
                })
                .await?;
            ok()
        }
        Cmd::Switch {
            wifi,
            band_steering,
            pretty,
        } => {
            let current = client.wlan_mbb().await?;
            if wifi.is_none() && band_steering.is_none() {
                return print_json(&current, pretty);
            }
            let enabled = on(wifi).unwrap_or(current.wifi_onoff != Some(false));
            client
                .set_wlan_enabled(enabled, on(band_steering).or(current.lbd))
                .await?;
            ok()
        }
        Cmd::SetMbb { fields } => {
            client.set_wlan_mbb_fields(parse_fields(&fields)?).await?;
            ok()
        }
        Cmd::Radio {
            band,
            mode,
            channel,
            bandwidth,
            max_clients,
            wifi6,
            pretty,
        } => {
            let report = client.wlan_report().await?;
            let c2 = client.wlan_radio(&report.radio_2g()).await?;
            let c5 = client.wlan_radio(&report.radio_5g()).await?;
            let unchanged = mode.is_none()
                && channel.is_none()
                && bandwidth.is_none()
                && max_clients.is_none()
                && wifi6.is_none();
            if unchanged {
                return print_json(if band == BandArg::G2 { &c2 } else { &c5 }, pretty);
            }
            let to_settings = |c: zte_cpe_rs::g5ts::wlan::WlanRadioConfig| WlanRadioSettings {
                hwmode: c.hwmode.unwrap_or_default(),
                country: c.country.unwrap_or_default(),
                channel: c.channel.unwrap_or_else(|| "0".into()),
                max_clients: c.maxassoc.unwrap_or_else(|| "32".into()),
                htmode: c.htmode,
            };
            let mut s2 = to_settings(c2);
            let mut s5 = to_settings(c5);
            let target = if band == BandArg::G2 {
                &mut s2
            } else {
                &mut s5
            };
            if let Some(m) = mode {
                target.hwmode = m;
            }
            if let Some(c) = channel {
                target.channel = c;
            }
            if let Some(b) = bandwidth {
                target.htmode = Some(b);
            }
            if let Some(m) = max_clients {
                target.max_clients = m;
            }
            let wifi6 = match on(wifi6) {
                Some(w) => w,
                None => client.wlan_mbb().await?.wifi6_switch != Some(false),
            };
            client.set_wlan_radios(&s2, &s5, wifi6).await?;
            ok()
        }
        Cmd::Country { code } => {
            client.set_wlan_country(&code).await?;
            ok()
        }
        Cmd::Coverage { coverage } => {
            client.set_wlan_coverage(coverage.into()).await?;
            ok()
        }
        Cmd::Beamforming { state } => {
            client.set_wlan_beamforming(state.is_on()).await?;
            ok()
        }
        Cmd::AutoChannel { state } => {
            client.set_wlan_auto_channel(state.is_on()).await?;
            ok()
        }
        Cmd::OptimizeChannel => {
            client.optimize_wlan_channel().await?;
            ok()
        }
        Cmd::Guest {
            enabled,
            minutes,
            pretty,
        } => {
            let current = client.wlan_ap("guest_2g").await?;
            if enabled.is_none() && minutes.is_none() {
                return print_json(&current, pretty);
            }
            let enabled = on(enabled).unwrap_or(current.disabled == Some(false));
            let minutes = minutes.unwrap_or_else(|| {
                current
                    .guest_active_time
                    .map(|m| m.max(0) as u32)
                    .unwrap_or(0)
            });
            client.set_wlan_guest(enabled, minutes).await?;
            ok()
        }
        Cmd::GuestLeftTime { pretty } => print_json(&client.wlan_guest_left_time().await?, pretty),
        Cmd::MacFilter {
            mode,
            add,
            remove,
            pretty,
        } => {
            let current = client.wlan_ap("main_2g").await?;
            if mode.is_none() && add.is_empty() && remove.is_empty() {
                return print_json(&current, pretty);
            }
            let current_mode = current
                .macfilter
                .as_deref()
                .and_then(WlanMacFilterMode::parse)
                .unwrap_or(WlanMacFilterMode::Disable);
            let new_mode = mode.map(Into::into).unwrap_or(current_mode);
            if add.is_empty() && remove.is_empty() {
                client.set_wlan_mac_filter_mode(new_mode).await?;
                return ok();
            }
            if new_mode == WlanMacFilterMode::Disable {
                bail!("choose --mode allow or deny to edit the MAC list");
            }
            let mut list: Vec<String> = current.acl_list;
            list.retain(|m| !remove.iter().any(|r| r.eq_ignore_ascii_case(m)));
            for mac in add {
                if !list.iter().any(|m| m.eq_ignore_ascii_case(&mac)) {
                    list.push(mac);
                }
            }
            client.set_wlan_mac_filter(new_mode, &list).await?;
            ok()
        }
        Cmd::Wps { pretty } => print_json(&client.wlan_wps_status().await?, pretty),
        Cmd::WpsStart {
            section,
            pin,
            both_bands,
        } => {
            let both = match on(both_bands) {
                Some(b) => b,
                None => {
                    matches!(section, ApArg::Main2g | ApArg::Guest2g)
                        && client.wlan_mbb().await?.lbd == Some(true)
                }
            };
            let action = match pin {
                Some(p) => WpsAction::StationPin(p),
                None => WpsAction::PushButton,
            };
            client.start_wps(section.section(), &action, both).await?;
            ok()
        }
        Cmd::Scan => {
            client.wlan_sta_start_scan().await?;
            ok()
        }
        Cmd::ScanResults { pretty } => print_json(&client.wlan_scan_results().await?, pretty),
        Cmd::StaConnect {
            ssid,
            psk,
            mac,
            encryption,
        } => {
            client
                .wlan_sta_connect(&WlanStaConnectCommand {
                    ssid: Some(ssid),
                    mac,
                    encryption,
                    psk,
                    extra: Map::new(),
                })
                .await?;
            ok()
        }
        Cmd::StaDisconnect => {
            client.wlan_sta_disconnect().await?;
            ok()
        }
        Cmd::Dfs { pretty } => print_json(&client.wlan_dfs_status().await?, pretty),
        Cmd::MeshAgents { pretty } => print_json(&client.mesh_agents().await?, pretty),
        Cmd::MeshHistory { pretty } => print_json(&client.mesh_agent_history().await?, pretty),
        Cmd::MeshRemove { mac } => {
            client.delete_mesh_agent(&mac).await?;
            ok()
        }
        Cmd::MeshDeploy => {
            client.start_mesh_deploy().await?;
            ok()
        }
        Cmd::WifiMove { pretty } => print_json(&client.start_wifi_moving().await?, pretty),
        Cmd::WifiMoveStatus { pretty } => print_json(&client.wifi_moving_info().await?, pretty),
        Cmd::Nfc { state, flag } => {
            client.set_nfc_wifi(state.is_on(), flag).await?;
            ok()
        }
    }
}
