use crate::cli::client::Client;
use anyhow::{Result, bail};
use clap::{Subcommand, ValueEnum};
use serde_json::json;
use zte_cpe_rs::g5ts::lan::{LanSettings, PppoeCredentials, StaticWanInfo, WanMtu, WanSource};

use crate::cli::args::SwitchState;
use crate::cli::output::{ok, print_json};

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum DeviceKind {
    All,
    Cable,
    Wireless,
    Offline,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum WanSourceArg {
    /// Mobile network with routing
    Mobile,
    /// Mobile network in bridge mode
    Bridge,
    /// Cable if connected, else mobile
    Auto,
    /// Cable WAN port
    Cable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum CableModeArg {
    Dhcp,
    Static,
    Pppoe,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum UciSectionArg {
    /// zwrt_router.dhcp
    RouterDhcp,
    /// zwrt_router.network
    RouterNetwork,
    /// network.lan
    NetworkLan,
    /// dhcp.lan
    DhcpLan,
}

#[derive(Subcommand, Debug, Clone, PartialEq, Eq)]
pub enum Cmd {
    /// Show router status (WAN mode, cable WAN state)
    Status {
        /// Use the call that works without logging in
        #[arg(long)]
        no_auth: bool,
        #[arg(long)]
        pretty: bool,
    },
    /// Show the number of connected and offline devices
    Counts {
        #[arg(long)]
        pretty: bool,
    },
    /// List devices
    Devices {
        #[arg(long, value_enum, default_value = "all")]
        kind: DeviceKind,
        #[arg(long)]
        pretty: bool,
    },
    /// Forget an offline device
    ForgetOffline { mac: String },
    /// Show the ARP table
    Arp {
        #[arg(long)]
        pretty: bool,
    },
    /// List hostnames renamed by the user
    Hostnames {
        #[arg(long)]
        pretty: bool,
    },
    /// Rename a device
    SetHostname { mac: String, hostname: String },
    /// Show or change the LAN address and DHCP server
    Settings {
        #[arg(long)]
        ip: Option<String>,
        #[arg(long)]
        netmask: Option<String>,
        #[arg(long, value_enum)]
        dhcp: Option<SwitchState>,
        /// First DHCP address
        #[arg(long)]
        dhcp_start: Option<String>,
        /// Last DHCP address
        #[arg(long)]
        dhcp_end: Option<String>,
        #[arg(long)]
        lease_hours: Option<u32>,
    },
    /// Show or change MTU and MSS
    Mtu {
        #[arg(long)]
        mtu: Option<u32>,
        #[arg(long)]
        mss: Option<u32>,
    },
    /// Show WAN mode parameters (cable static/PPPoE settings, passwords decrypted)
    Wan {
        #[arg(long)]
        pretty: bool,
    },
    /// Select the WAN source
    SetWanSource {
        #[arg(value_enum)]
        source: WanSourceArg,
    },
    /// Configure the cable WAN port; unset options keep their current value
    SetCable {
        #[arg(value_enum)]
        mode: CableModeArg,
        #[arg(long)]
        ip: Option<String>,
        #[arg(long)]
        netmask: Option<String>,
        #[arg(long)]
        gateway: Option<String>,
        #[arg(long)]
        dns1: Option<String>,
        #[arg(long)]
        dns2: Option<String>,
        #[arg(long)]
        username: Option<String>,
        #[arg(long)]
        password: Option<String>,
    },
    /// Read PPPoE credentials from an old router on the WAN port (up to 90 s)
    PppoeMove,
    /// Show MAC/IP binding state and DHCP static leases
    Leases {
        #[arg(long)]
        pretty: bool,
    },
    /// Add a DHCP static lease
    AddLease { mac: String, ip: String },
    /// Delete DHCP static leases by section name (see `leases`)
    DeleteLeases {
        #[arg(required = true)]
        sections: Vec<String>,
    },
    /// Only let devices with a static lease use the LAN
    SetMacIpBinding {
        #[arg(value_enum)]
        state: SwitchState,
    },
    /// Set DNS servers, or `auto` (MF289F)
    SetDns {
        /// `auto` or two servers `<primary> <secondary>`
        #[arg(num_args = 1..=2, required = true)]
        servers: Vec<String>,
    },
    /// Show a raw UCI section
    Uci {
        #[arg(value_enum)]
        section: UciSectionArg,
        #[arg(long)]
        pretty: bool,
    },
}

pub async fn run(client: &mut Client, cmd: Cmd) -> Result<()> {
    if let Cmd::SetDns { servers } = cmd {
        let manual = match servers.as_slice() {
            [auto] if auto == "auto" => None,
            [primary, secondary] => Some([primary.clone(), secondary.clone()]),
            _ => bail!("give `auto` or two DNS servers"),
        };
        client.router().set_dns(manual).await?;
        return ok();
    }
    let client = client.g5ts()?;
    match cmd {
        Cmd::Status { no_auth, pretty } => {
            let s = if no_auth {
                client.lan_router_status_no_auth().await?
            } else {
                client.lan_router_status().await?
            };
            print_json(&s, pretty)
        }
        Cmd::Counts { pretty } => print_json(&client.lan_user_count().await?, pretty),
        Cmd::Devices { kind, pretty } => match kind {
            DeviceKind::Cable => print_json(&client.lan_cable_devices().await?, pretty),
            DeviceKind::Wireless => print_json(&client.lan_wireless_devices().await?, pretty),
            DeviceKind::Offline => print_json(&client.lan_offline_devices().await?, pretty),
            DeviceKind::All => print_json(
                &json!({
                    "cable": client.lan_cable_devices().await?,
                    "wireless": client.lan_wireless_devices().await?,
                    "offline": client.lan_offline_devices().await?,
                }),
                pretty,
            ),
        },
        Cmd::ForgetOffline { mac } => {
            client.lan_delete_offline_device(&mac).await?;
            ok()
        }
        Cmd::Arp { pretty } => print_json(&client.lan_arp_table().await?, pretty),
        Cmd::Hostnames { pretty } => print_json(&client.lan_hostname_overrides().await?, pretty),
        Cmd::SetHostname { mac, hostname } => {
            client.lan_set_hostname(&mac, &hostname).await?;
            ok()
        }
        Cmd::Settings {
            ip,
            netmask,
            dhcp,
            dhcp_start,
            dhcp_end,
            lease_hours,
        } => {
            let current = client.lan_settings().await?;
            if ip.is_none()
                && netmask.is_none()
                && dhcp.is_none()
                && dhcp_start.is_none()
                && dhcp_end.is_none()
                && lease_hours.is_none()
            {
                return print_json(&current, true);
            }
            let settings = LanSettings {
                ip_address: ip.unwrap_or(current.ip_address),
                subnet_mask: netmask.unwrap_or(current.subnet_mask),
                dhcp_enabled: dhcp.map(SwitchState::is_on).unwrap_or(current.dhcp_enabled),
                dhcp_start: dhcp_start.unwrap_or(current.dhcp_start),
                dhcp_end: dhcp_end.unwrap_or(current.dhcp_end),
                lease_hours: lease_hours.unwrap_or(current.lease_hours),
            };
            if settings.lease_hours == 0 {
                bail!("lease time must be at least one hour");
            }
            client.lan_set_settings(&settings).await?;
            ok()
        }
        Cmd::Mtu { mtu, mss } => {
            let current = client.lan_wan_mtu().await?;
            if mtu.is_none() && mss.is_none() {
                return print_json(&current, true);
            }
            client
                .lan_set_wan_mtu(WanMtu {
                    mtu: mtu.unwrap_or(current.mtu),
                    mss: mss.unwrap_or(current.mss),
                })
                .await?;
            ok()
        }
        Cmd::Wan { pretty } => print_json(&client.lan_wan_mode_para().await?, pretty),
        Cmd::SetWanSource { source } => {
            client
                .lan_set_wan_source(match source {
                    WanSourceArg::Mobile => WanSource::Mobile,
                    WanSourceArg::Bridge => WanSource::Bridge,
                    WanSourceArg::Auto => WanSource::Auto,
                    WanSourceArg::Cable => WanSource::Cable,
                })
                .await?;
            ok()
        }
        Cmd::SetCable {
            mode,
            ip,
            netmask,
            gateway,
            dns1,
            dns2,
            username,
            password,
        } => {
            match mode {
                CableModeArg::Dhcp => client.lan_set_cable_dhcp().await?,
                CableModeArg::Static => {
                    let cur = client.lan_wan_mode_para().await?.static_wan_mode_info;
                    let s = StaticWanInfo {
                        ipaddr: ip.or(cur.ipaddr),
                        netmask: netmask.or(cur.netmask),
                        gateway: gateway.or(cur.gateway),
                        predns: dns1.or(cur.predns),
                        stbdns: dns2.or(cur.stbdns),
                    };
                    if [&s.ipaddr, &s.netmask, &s.gateway]
                        .iter()
                        .any(|v| v.as_deref().is_none_or(|v| v.is_empty() || v == "0.0.0.0"))
                    {
                        bail!("--ip, --netmask and --gateway are required for static mode");
                    }
                    client.lan_set_cable_static(&s).await?
                }
                CableModeArg::Pppoe => {
                    let cur = client.lan_wan_mode_para().await?.pppoe_wan_mode_info;
                    let creds = PppoeCredentials {
                        username: username.or(cur.username).unwrap_or_default(),
                        password: password.or(cur.password).unwrap_or_default(),
                    };
                    if creds.username.is_empty() {
                        bail!("--username is required for PPPoE");
                    }
                    client.lan_set_cable_pppoe(&creds).await?
                }
            }
            ok()
        }
        Cmd::PppoeMove => print_json(&client.lan_pppoe_move().await?, true),
        Cmd::Leases { pretty } => print_json(
            &json!({
                "mac_ip_binding": client.lan_mac_ip_binding_enabled().await?,
                "leases": client.lan_static_leases().await?,
            }),
            pretty,
        ),
        Cmd::AddLease { mac, ip } => {
            client.lan_add_static_lease(&mac, &ip).await?;
            ok()
        }
        Cmd::DeleteLeases { sections } => {
            client.lan_delete_static_leases(&sections).await?;
            ok()
        }
        Cmd::SetMacIpBinding { state } => {
            client.lan_set_mac_ip_binding(state.is_on()).await?;
            ok()
        }
        Cmd::SetDns { .. } => unreachable!(),
        Cmd::Uci { section, pretty } => match section {
            UciSectionArg::RouterDhcp => print_json(&client.lan_uci_router_dhcp().await?, pretty),
            UciSectionArg::RouterNetwork => {
                print_json(&client.lan_uci_router_network().await?, pretty)
            }
            UciSectionArg::NetworkLan => print_json(&client.lan_uci_network_lan().await?, pretty),
            UciSectionArg::DhcpLan => print_json(&client.lan_uci_dhcp_lan().await?, pretty),
        },
    }
}
