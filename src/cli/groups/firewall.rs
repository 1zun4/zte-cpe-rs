use crate::cli::client::Client;
use anyhow::{Context, Result, bail};
use clap::{Subcommand, ValueEnum};
use serde_json::json;
use zte_cpe_rs::g5ts::firewall::{
    FilterProtocol, IpFamily, PortFilter, PortForward, PortMapping, Protocol,
};

use crate::cli::args::SwitchState;
use crate::cli::output::{ok, print_json};

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ProtocolArg {
    Tcp,
    Udp,
    Both,
}

impl From<ProtocolArg> for Protocol {
    fn from(p: ProtocolArg) -> Self {
        match p {
            ProtocolArg::Tcp => Protocol::Tcp,
            ProtocolArg::Udp => Protocol::Udp,
            ProtocolArg::Both => Protocol::Both,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum FilterProtocolArg {
    All,
    Tcp,
    Udp,
    Icmp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum FamilyArg {
    Ipv4,
    Ipv6,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum PolicyArg {
    Accept,
    Drop,
}

#[derive(Subcommand, Debug, Clone, PartialEq, Eq)]
pub enum Cmd {
    /// Show firewall switches (UCI zwrt_router.firewall, zwrt_router.alg, upnpd.config)
    Config {
        #[arg(long)]
        pretty: bool,
    },
    /// List port forwarding rules
    Forwards {
        #[arg(long)]
        pretty: bool,
    },
    /// Add a port forwarding rule
    AddForward {
        /// LAN host
        #[arg(long)]
        ip: String,
        /// Port or range `start-end`
        #[arg(long)]
        ports: String,
        #[arg(long, value_enum, default_value = "both")]
        proto: ProtocolArg,
        #[arg(long, default_value = "")]
        comment: String,
    },
    /// Delete port forwarding rules by section name
    DeleteForwards {
        #[arg(required = true)]
        sections: Vec<String>,
    },
    /// Switch port forwarding
    SetForwarding {
        #[arg(value_enum)]
        state: SwitchState,
    },
    /// List port mapping rules
    Mappings {
        #[arg(long)]
        pretty: bool,
    },
    /// Add a port mapping rule (external port to a different LAN port)
    AddMapping {
        #[arg(long)]
        src_port: u16,
        #[arg(long)]
        dest_ip: String,
        #[arg(long)]
        dest_port: u16,
        #[arg(long, value_enum, default_value = "both")]
        proto: ProtocolArg,
        #[arg(long, default_value = "")]
        comment: String,
    },
    /// Delete port mapping rules by section name
    DeleteMappings {
        #[arg(required = true)]
        sections: Vec<String>,
    },
    /// Switch port mapping
    SetMapping {
        #[arg(value_enum)]
        state: SwitchState,
    },
    /// List MAC/IP/port filter rules
    Filters {
        #[arg(long)]
        pretty: bool,
    },
    /// Add a MAC/IP/port filter rule
    AddFilter {
        #[arg(long, value_enum, default_value = "ipv4")]
        family: FamilyArg,
        #[arg(long, value_enum, default_value = "all")]
        proto: FilterProtocolArg,
        #[arg(long, value_enum)]
        action: PolicyArg,
        #[arg(long)]
        mac: Option<String>,
        #[arg(long)]
        src_ip: Option<String>,
        #[arg(long)]
        dest_ip: Option<String>,
        /// TCP/UDP only: port or `start-end` (default 1-65535)
        #[arg(long)]
        src_ports: Option<String>,
        #[arg(long)]
        dest_ports: Option<String>,
        #[arg(long, default_value = "")]
        comment: String,
    },
    /// Delete filter rules by section name
    DeleteFilters {
        #[arg(required = true)]
        sections: Vec<String>,
    },
    /// Switch the filter and set the policy for unmatched traffic
    SetFilter {
        #[arg(long, value_enum)]
        state: Option<SwitchState>,
        #[arg(long, value_enum)]
        default_policy: Option<PolicyArg>,
    },
    /// List blocked domains
    UrlFilters {
        /// Also show per-device rules
        #[arg(long)]
        all: bool,
        #[arg(long)]
        pretty: bool,
    },
    /// Block a domain
    AddUrlFilter { domain: String },
    /// Delete blocked domains by section name
    DeleteUrlFilters {
        #[arg(required = true)]
        sections: Vec<String>,
    },
    /// Switch NAT
    SetNat {
        #[arg(value_enum)]
        state: SwitchState,
    },
    /// Switch the SIP ALG
    SetSipAlg {
        #[arg(value_enum)]
        state: SwitchState,
    },
    /// Allow the web UI and ping from the WAN side
    SetRemoteAccess {
        #[arg(long, value_enum)]
        web: Option<SwitchState>,
        #[arg(long, value_enum)]
        ping: Option<SwitchState>,
    },
    /// Set the DMZ host or turn DMZ off
    SetDmz {
        #[arg(long, conflicts_with = "off", required_unless_present = "off")]
        ip: Option<String>,
        #[arg(long)]
        off: bool,
    },
    /// Switch UPnP
    SetUpnp {
        #[arg(value_enum)]
        state: SwitchState,
    },
    /// Show Wi-Fi isolation flags
    WifiIsolate {
        #[arg(long)]
        pretty: bool,
    },
    /// Keep guest Wi-Fi clients away from the LAN
    SetGuestIsolation {
        #[arg(value_enum)]
        state: SwitchState,
    },
}

fn parse_ports(s: &str) -> Result<(u16, u16)> {
    let (a, b) = s.split_once('-').unwrap_or((s, s));
    let a: u16 = a
        .trim()
        .parse()
        .with_context(|| format!("invalid port in {s:?}"))?;
    let b: u16 = b
        .trim()
        .parse()
        .with_context(|| format!("invalid port in {s:?}"))?;
    if a == 0 || a > b {
        bail!("invalid port range {s:?}");
    }
    Ok((a, b))
}

pub async fn run(client: &mut Client, cmd: Cmd) -> Result<()> {
    if matches!(client, Client::Mf289f(_)) {
        let router = client.router();
        match cmd {
            Cmd::SetDmz { ip, off } => router.set_dmz(if off { None } else { ip }).await?,
            Cmd::SetUpnp { state } => router.set_upnp(state.is_on()).await?,
            _ => bail!("not supported on mf289f"),
        }
        return ok();
    }
    let client = client.g5ts()?;
    match cmd {
        Cmd::Config { pretty } => print_json(
            &json!({
                "firewall": client.firewall_config().await?,
                "alg": client.firewall_alg_config().await?,
                "upnp": client.firewall_upnp_config().await?,
            }),
            pretty,
        ),
        Cmd::Forwards { pretty } => print_json(&client.firewall_port_forwards().await?, pretty),
        Cmd::AddForward {
            ip,
            ports,
            proto,
            comment,
        } => {
            let (port_start, port_end) = parse_ports(&ports)?;
            client
                .firewall_add_port_forward(&PortForward {
                    ip_address: ip,
                    port_start,
                    port_end,
                    protocol: proto.into(),
                    comment,
                })
                .await?;
            ok()
        }
        Cmd::DeleteForwards { sections } => {
            client.firewall_delete_port_forwards(&sections).await?;
            ok()
        }
        Cmd::SetForwarding { state } => {
            client.firewall_set_port_forwarding(state.is_on()).await?;
            ok()
        }
        Cmd::Mappings { pretty } => print_json(&client.firewall_port_mappings().await?, pretty),
        Cmd::AddMapping {
            src_port,
            dest_ip,
            dest_port,
            proto,
            comment,
        } => {
            client
                .firewall_add_port_mapping(&PortMapping {
                    source_port: src_port,
                    dest_ip,
                    dest_port,
                    protocol: proto.into(),
                    comment,
                })
                .await?;
            ok()
        }
        Cmd::DeleteMappings { sections } => {
            client.firewall_delete_port_mappings(&sections).await?;
            ok()
        }
        Cmd::SetMapping { state } => {
            client.firewall_set_port_mapping(state.is_on()).await?;
            ok()
        }
        Cmd::Filters { pretty } => print_json(&client.firewall_port_filters().await?, pretty),
        Cmd::AddFilter {
            family,
            proto,
            action,
            mac,
            src_ip,
            dest_ip,
            src_ports,
            dest_ports,
            comment,
        } => {
            let protocol = match proto {
                FilterProtocolArg::All => FilterProtocol::All,
                FilterProtocolArg::Tcp => FilterProtocol::Tcp,
                FilterProtocolArg::Udp => FilterProtocol::Udp,
                FilterProtocolArg::Icmp => FilterProtocol::Icmp,
            };
            if matches!(protocol, FilterProtocol::All | FilterProtocol::Icmp)
                && (src_ports.is_some() || dest_ports.is_some())
            {
                bail!("ports only apply to tcp and udp");
            }
            if mac.is_none()
                && src_ip.is_none()
                && dest_ip.is_none()
                && src_ports.is_none()
                && dest_ports.is_none()
            {
                bail!("give at least one of --mac, --src-ip, --dest-ip, --src-ports, --dest-ports");
            }
            client
                .firewall_add_port_filter(&PortFilter {
                    family: match family {
                        FamilyArg::Ipv4 => IpFamily::Ipv4,
                        FamilyArg::Ipv6 => IpFamily::Ipv6,
                    },
                    protocol,
                    accept: action == PolicyArg::Accept,
                    src_mac: mac,
                    src_ip,
                    dest_ip,
                    src_ports: src_ports.as_deref().map(parse_ports).transpose()?,
                    dest_ports: dest_ports.as_deref().map(parse_ports).transpose()?,
                    comment,
                })
                .await?;
            ok()
        }
        Cmd::DeleteFilters { sections } => {
            client.firewall_delete_port_filters(&sections).await?;
            ok()
        }
        Cmd::SetFilter {
            state,
            default_policy,
        } => {
            if state.is_none() && default_policy.is_none() {
                bail!("give --state and/or --default-policy");
            }
            let cur = client.firewall_config().await?;
            let enabled = state
                .map(SwitchState::is_on)
                .unwrap_or(cur.macipport_filter_enable.unwrap_or(false));
            let accept = match default_policy {
                Some(p) => p == PolicyArg::Accept,
                None => cur.macipport_filter_policy.as_deref() != Some("DROP"),
            };
            client.firewall_set_port_filter(enabled, accept).await?;
            ok()
        }
        Cmd::UrlFilters { all, pretty } => {
            let mut rules = client.firewall_domain_filters().await?;
            if !all {
                rules.retain(|r| r.is_url_filter());
            }
            print_json(&rules, pretty)
        }
        Cmd::AddUrlFilter { domain } => {
            client.firewall_add_url_filter(&domain).await?;
            ok()
        }
        Cmd::DeleteUrlFilters { sections } => {
            client.firewall_delete_domain_filters(&sections).await?;
            ok()
        }
        Cmd::SetNat { state } => {
            client.firewall_set_nat(state.is_on()).await?;
            ok()
        }
        Cmd::SetSipAlg { state } => {
            client.firewall_set_sip_alg(state.is_on()).await?;
            ok()
        }
        Cmd::SetRemoteAccess { web, ping } => {
            if web.is_none() && ping.is_none() {
                bail!("give --web and/or --ping");
            }
            let cur = client.firewall_config().await?;
            client
                .firewall_set_remote_access(
                    web.map(SwitchState::is_on)
                        .unwrap_or(cur.remote_web_access_enable.unwrap_or(false)),
                    ping.map(SwitchState::is_on)
                        .unwrap_or(cur.wan_ping_enable.unwrap_or(false)),
                )
                .await?;
            ok()
        }
        Cmd::SetDmz { ip, off } => {
            client
                .firewall_set_dmz(if off { None } else { ip.as_deref() })
                .await?;
            ok()
        }
        Cmd::SetUpnp { state } => {
            client.firewall_set_upnp(state.is_on()).await?;
            ok()
        }
        Cmd::WifiIsolate { pretty } => print_json(&client.firewall_wifi_isolate().await?, pretty),
        Cmd::SetGuestIsolation { state } => {
            client.firewall_set_guest_isolation(state.is_on()).await?;
            ok()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ports() {
        assert_eq!(parse_ports("80").unwrap(), (80, 80));
        assert_eq!(parse_ports("80-90").unwrap(), (80, 90));
        assert!(parse_ports("90-80").is_err());
        assert!(parse_ports("0").is_err());
        assert!(parse_ports("x").is_err());
    }
}
