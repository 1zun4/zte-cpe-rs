//! Firewall: port forwarding/mapping, filters, NAT, ALG, DMZ, UPnP, remote access, guest isolation.
//! Switches live in UCI `zwrt_router.firewall`, rules in UCI `firewall` and `zwrt_router`.

use anyhow::{Context, Result, bail};
use serde::de::Deserializer;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::g5ts::G5tsClient;
use crate::g5ts::commands::{
    RouterGetWifiIsolateCommand, RouterSetAlgSwitchCommand, RouterSetDomainFilterCommand,
    RouterSetMacipportFilterCommand, RouterSetMacipportFilterSwitchCommand,
    RouterSetNatSwitchCommand, RouterSetPortforwardCommand, RouterSetPortforwardSwitchCommand,
    RouterSetPortmappingCommand, RouterSetPortmappingSwitchCommand, RouterSetRemoteAclCommand,
    RouterSetWifiIsolateCommand, SetDmzCommand, SetUpnpCommand,
};
use crate::g5ts::serde_util::{opt_bool, opt_string};

/// UCI list option: a JSON array, or a single string for one value.
fn str_list<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    Ok(match Option::<Value>::deserialize(d)? {
        Some(Value::Array(a)) => a
            .into_iter()
            .filter_map(|v| match v {
                Value::String(s) => Some(s),
                Value::Null => None,
                other => Some(other.to_string()),
            })
            .collect(),
        Some(Value::String(s)) if s.is_empty() => Vec::new(),
        Some(Value::String(s)) => s.split_whitespace().map(str::to_string).collect(),
        Some(Value::Number(n)) => vec![n.to_string()],
        _ => Vec::new(),
    })
}

/// UCI `zwrt_router.firewall`.
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct FirewallConfig {
    #[serde(default, deserialize_with = "opt_bool")]
    pub portforward_enable: Option<bool>,
    #[serde(default, deserialize_with = "opt_bool")]
    pub portmapping_enable: Option<bool>,
    #[serde(default, deserialize_with = "opt_bool")]
    pub macipport_filter_enable: Option<bool>,
    /// `ACCEPT` or `DROP` for traffic no filter rule matches.
    #[serde(default, deserialize_with = "opt_string")]
    pub macipport_filter_policy: Option<String>,
    #[serde(default, deserialize_with = "opt_bool")]
    pub nat_enable: Option<bool>,
    #[serde(default, deserialize_with = "opt_bool")]
    pub dmz_enable: Option<bool>,
    #[serde(default, deserialize_with = "opt_string")]
    pub dmz_ip: Option<String>,
    #[serde(default, deserialize_with = "opt_bool")]
    pub remote_web_access_enable: Option<bool>,
    #[serde(default, deserialize_with = "opt_bool")]
    pub wan_ping_enable: Option<bool>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// UCI `zwrt_router.alg`.
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct AlgConfig {
    #[serde(default, deserialize_with = "opt_bool")]
    pub alg_sip_enable: Option<bool>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// UCI `upnpd.config`. UPnP is on only when both flags are set.
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct UpnpConfig {
    #[serde(default, deserialize_with = "opt_bool")]
    pub enabled: Option<bool>,
    #[serde(default, deserialize_with = "opt_bool")]
    pub enable_upnp: Option<bool>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl UpnpConfig {
    pub fn is_on(&self) -> bool {
        self.enabled == Some(true) && self.enable_upnp == Some(true)
    }
}

/// `router_get_wifi_isolate`.
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct WifiIsolate {
    #[serde(default, deserialize_with = "opt_bool")]
    pub wifi_isolate_enable: Option<bool>,
    #[serde(default, deserialize_with = "opt_bool")]
    pub main_guest_enable: Option<bool>,
    #[serde(default, deserialize_with = "opt_bool")]
    pub lan_wifi_main_enable: Option<bool>,
    #[serde(default, deserialize_with = "opt_bool")]
    pub lan_wifi_guest_enable: Option<bool>,
    #[serde(default, deserialize_with = "opt_bool")]
    pub wifimain24_wifimain5_enable: Option<bool>,
    #[serde(default, deserialize_with = "opt_bool")]
    pub wifiguest24_wifiguest5_enable: Option<bool>,
    /// Guest Wi-Fi clients cannot reach the LAN. The only flag the web UI changes.
    #[serde(default, deserialize_with = "opt_bool")]
    pub guest_access_restrict_enable: Option<bool>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// A port forwarding or port mapping rule (UCI `firewall` section of type `redirect`).
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct RedirectRule {
    /// UCI section name, used to delete the rule.
    #[serde(default)]
    pub section: String,
    /// Comment.
    #[serde(default, deserialize_with = "opt_string")]
    pub name: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub dest_ip: Option<String>,
    /// External port or `start-end`.
    #[serde(default, deserialize_with = "opt_string")]
    pub src_dport: Option<String>,
    /// Internal port (port mapping only).
    #[serde(default, deserialize_with = "opt_string")]
    pub dest_port: Option<String>,
    #[serde(default, deserialize_with = "str_list")]
    pub proto: Vec<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub target: Option<String>,
    #[serde(default, deserialize_with = "opt_bool")]
    pub enabled: Option<bool>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// A MAC/IP/port filter rule (UCI `firewall` rule with `zte_type=zte_macipport_filter`).
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct PortFilterRule {
    #[serde(default)]
    pub section: String,
    /// Comment.
    #[serde(default, deserialize_with = "opt_string")]
    pub name: Option<String>,
    #[serde(default, deserialize_with = "str_list")]
    pub src_mac: Vec<String>,
    #[serde(default, deserialize_with = "str_list")]
    pub src_ip: Vec<String>,
    #[serde(default, deserialize_with = "str_list")]
    pub dest_ip: Vec<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub src_port: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub dest_port: Option<String>,
    #[serde(default, deserialize_with = "str_list")]
    pub proto: Vec<String>,
    /// `ACCEPT` or `DROP`.
    #[serde(default, deserialize_with = "opt_string")]
    pub target: Option<String>,
    /// `ipv4` or `ipv6`.
    #[serde(default, deserialize_with = "opt_string")]
    pub family: Option<String>,
    #[serde(default, deserialize_with = "opt_bool")]
    pub enabled: Option<bool>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// A blocked domain (UCI `zwrt_router` section of type `domain_filter`).
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct DomainFilterRule {
    #[serde(default)]
    pub section: String,
    #[serde(default, deserialize_with = "opt_string")]
    pub fqdn: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub target: Option<String>,
    /// Set on per-device rules, which the URL filter page does not show.
    #[serde(default, deserialize_with = "opt_string")]
    pub mac: Option<String>,
    #[serde(default, deserialize_with = "opt_bool")]
    pub enable: Option<bool>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl DomainFilterRule {
    /// Whether the URL filter page lists this rule.
    pub fn is_url_filter(&self) -> bool {
        self.target.as_deref() == Some("DROP")
            && self.fqdn.as_deref().is_some_and(|f| !f.is_empty())
            && self.mac.as_deref().is_none_or(str::is_empty)
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Protocol {
    Tcp,
    Udp,
    Both,
}

impl Protocol {
    fn wire(self) -> &'static str {
        match self {
            Protocol::Tcp => "tcp",
            Protocol::Udp => "udp",
            Protocol::Both => "tcp udp",
        }
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct PortForward {
    pub ip_address: String,
    pub port_start: u16,
    pub port_end: u16,
    pub protocol: Protocol,
    pub comment: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct PortMapping {
    pub source_port: u16,
    pub dest_ip: String,
    pub dest_port: u16,
    pub protocol: Protocol,
    pub comment: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum FilterProtocol {
    All,
    Tcp,
    Udp,
    Icmp,
}

impl FilterProtocol {
    fn wire(self) -> &'static str {
        match self {
            FilterProtocol::All => "all",
            FilterProtocol::Tcp => "tcp",
            FilterProtocol::Udp => "udp",
            FilterProtocol::Icmp => "icmp",
        }
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum IpFamily {
    Ipv4,
    Ipv6,
}

/// New MAC/IP/port filter rule. Ports only apply to TCP and UDP.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct PortFilter {
    pub family: IpFamily,
    pub protocol: FilterProtocol,
    pub accept: bool,
    pub src_mac: Option<String>,
    pub src_ip: Option<String>,
    pub dest_ip: Option<String>,
    /// `(start, end)`, default 1-65535.
    pub src_ports: Option<(u16, u16)>,
    pub dest_ports: Option<(u16, u16)>,
    pub comment: String,
}

fn non_empty(v: &Option<String>) -> Option<String> {
    v.clone().filter(|s| !s.is_empty())
}

fn port_range(r: Option<(u16, u16)>) -> String {
    let (a, b) = r.unwrap_or((1, 65535));
    format!("{a}-{b}")
}

fn with_sections<R>(sections: Vec<(String, R)>, set: impl Fn(&mut R, String)) -> Vec<R> {
    sections
        .into_iter()
        .map(|(name, mut r)| {
            set(&mut r, name);
            r
        })
        .collect()
}

/// Redirects without a target are placeholders the web UI skips.
fn has_target(target: &Option<String>) -> bool {
    target.as_deref().is_some_and(|t| !t.is_empty())
}

impl G5tsClient {
    pub async fn firewall_config(&self) -> Result<FirewallConfig> {
        self.uci_section("zwrt_router", "firewall").await
    }

    pub async fn firewall_alg_config(&self) -> Result<AlgConfig> {
        self.uci_section("zwrt_router", "alg").await
    }

    pub async fn firewall_upnp_config(&self) -> Result<UpnpConfig> {
        self.uci_section("upnpd", "config").await
    }

    pub async fn firewall_port_forwards(&self) -> Result<Vec<RedirectRule>> {
        self.firewall_redirects("portforward").await
    }

    pub async fn firewall_port_mappings(&self) -> Result<Vec<RedirectRule>> {
        self.firewall_redirects("portmapping").await
    }

    async fn firewall_redirects(&self, src: &str) -> Result<Vec<RedirectRule>> {
        let sections = self
            .router_uci_sections::<RedirectRule>("firewall", "redirect", Some(json!({"src": src})))
            .await?;
        let mut rules = with_sections(sections, |r, s| r.section = s);
        rules.retain(|r| has_target(&r.target));
        Ok(rules)
    }

    pub async fn firewall_port_filters(&self) -> Result<Vec<PortFilterRule>> {
        let sections = self
            .router_uci_sections::<PortFilterRule>(
                "firewall",
                "rule",
                Some(json!({"zte_type": "zte_macipport_filter"})),
            )
            .await?;
        let mut rules = with_sections(sections, |r, s| r.section = s);
        rules.retain(|r| has_target(&r.target));
        Ok(rules)
    }

    /// All `domain_filter` sections; see [`DomainFilterRule::is_url_filter`].
    pub async fn firewall_domain_filters(&self) -> Result<Vec<DomainFilterRule>> {
        let sections = self
            .router_uci_sections::<DomainFilterRule>("zwrt_router", "domain_filter", None)
            .await?;
        Ok(with_sections(sections, |r, s| r.section = s))
    }

    pub async fn firewall_add_port_forward(&self, rule: &PortForward) -> Result<()> {
        if rule.port_start > rule.port_end {
            bail!("port range start must not be greater than its end");
        }
        self.send(&RouterSetPortforwardCommand::Add {
            dest_ip: rule.ip_address.clone(),
            src_dport: format!("{}-{}", rule.port_start, rule.port_end),
            proto: rule.protocol.wire().to_string(),
            comment: rule.comment.clone(),
            enabled: true,
        })
        .await
        .context("Failed to add port forwarding rule")?;
        Ok(())
    }

    pub async fn firewall_delete_port_forwards(&self, sections: &[String]) -> Result<()> {
        self.send(&RouterSetPortforwardCommand::Delete {
            section_id: sections.to_vec(),
        })
        .await
        .context("Failed to delete port forwarding rules")?;
        Ok(())
    }

    pub async fn firewall_set_port_forwarding(&self, enabled: bool) -> Result<()> {
        self.send(&RouterSetPortforwardSwitchCommand {
            portforward_enable: enabled,
        })
        .await
        .context("Failed to switch port forwarding")?;
        Ok(())
    }

    pub async fn firewall_add_port_mapping(&self, rule: &PortMapping) -> Result<()> {
        self.send(&RouterSetPortmappingCommand::Add {
            src_dport: format!("{0}-{0}", rule.source_port),
            dest_port: format!("{0}-{0}", rule.dest_port),
            dest_ip: rule.dest_ip.clone(),
            proto: rule.protocol.wire().to_string(),
            comment: rule.comment.clone(),
            enabled: true,
        })
        .await
        .context("Failed to add port mapping rule")?;
        Ok(())
    }

    pub async fn firewall_delete_port_mappings(&self, sections: &[String]) -> Result<()> {
        self.send(&RouterSetPortmappingCommand::Delete {
            section_id: sections.to_vec(),
        })
        .await
        .context("Failed to delete port mapping rules")?;
        Ok(())
    }

    pub async fn firewall_set_port_mapping(&self, enabled: bool) -> Result<()> {
        self.send(&RouterSetPortmappingSwitchCommand {
            portmapping_enable: enabled,
        })
        .await
        .context("Failed to switch port mapping")?;
        Ok(())
    }

    pub async fn firewall_add_port_filter(&self, rule: &PortFilter) -> Result<()> {
        let ports = matches!(rule.protocol, FilterProtocol::Tcp | FilterProtocol::Udp);
        self.send(&RouterSetMacipportFilterCommand::Add {
            comment: rule.comment.clone(),
            proto: rule.protocol.wire().to_string(),
            src_port: ports.then(|| port_range(rule.src_ports)),
            dest_port: ports.then(|| port_range(rule.dest_ports)),
            src: "lan".to_string(),
            dest: "wan".to_string(),
            src_ip: non_empty(&rule.src_ip),
            dest_ip: non_empty(&rule.dest_ip),
            src_mac: non_empty(&rule.src_mac),
            target: if rule.accept { "ACCEPT" } else { "DROP" }.to_string(),
            family: match rule.family {
                IpFamily::Ipv4 => "ipv4",
                IpFamily::Ipv6 => "ipv6",
            }
            .to_string(),
            enabled: true,
        })
        .await
        .context("Failed to add filter rule")?;
        Ok(())
    }

    pub async fn firewall_delete_port_filters(&self, sections: &[String]) -> Result<()> {
        self.send(&RouterSetMacipportFilterCommand::Delete {
            section_id: sections.to_vec(),
        })
        .await
        .context("Failed to delete filter rules")?;
        Ok(())
    }

    /// Switch the MAC/IP/port filter. `default_accept` is the policy for
    /// traffic no rule matches.
    pub async fn firewall_set_port_filter(
        &self,
        enabled: bool,
        default_accept: bool,
    ) -> Result<()> {
        self.send(&RouterSetMacipportFilterSwitchCommand {
            macipport_filter_enable: enabled,
            default_firewall_policy: if default_accept { "ACCEPT" } else { "DROP" }.to_string(),
        })
        .await
        .context("Failed to switch filter")?;
        Ok(())
    }

    pub async fn firewall_add_url_filter(&self, domain: &str) -> Result<()> {
        self.send(&RouterSetDomainFilterCommand::Add {
            enable: true,
            target: "DROP".to_string(),
            fqdn: domain.to_string(),
        })
        .await
        .context("Failed to add URL filter")?;
        Ok(())
    }

    pub async fn firewall_delete_domain_filters(&self, sections: &[String]) -> Result<()> {
        self.send(&RouterSetDomainFilterCommand::Delete {
            section_id: sections.to_vec(),
        })
        .await
        .context("Failed to delete URL filters")?;
        Ok(())
    }

    pub async fn firewall_set_nat(&self, enabled: bool) -> Result<()> {
        self.send(&RouterSetNatSwitchCommand { enable: enabled })
            .await
            .context("Failed to switch NAT")?;
        Ok(())
    }

    pub async fn firewall_set_sip_alg(&self, enabled: bool) -> Result<()> {
        self.send(&RouterSetAlgSwitchCommand {
            alg_sip_enable: enabled,
        })
        .await
        .context("Failed to switch SIP ALG")?;
        Ok(())
    }

    pub async fn firewall_set_remote_access(&self, web: bool, ping: bool) -> Result<()> {
        self.send(&RouterSetRemoteAclCommand {
            is_test: false,
            remote_web_access_enable: web,
            wan_ping_enable: ping,
        })
        .await
        .context("Failed to set remote access")?;
        Ok(())
    }

    pub async fn firewall_set_dmz(&self, ip: Option<&str>) -> Result<()> {
        self.send(&SetDmzCommand {
            dmz_enable: ip.is_some() as i32,
            dmz_ip: ip.map(str::to_string),
        })
        .await
        .context("Failed to set DMZ")?;
        Ok(())
    }

    pub async fn firewall_set_upnp(&self, enabled: bool) -> Result<()> {
        self.send(&SetUpnpCommand {
            enable_upnp: enabled as i32,
        })
        .await
        .context("Failed to switch UPnP")?;
        Ok(())
    }

    pub async fn firewall_wifi_isolate(&self) -> Result<WifiIsolate> {
        self.call(&RouterGetWifiIsolateCommand::default())
            .await
            .context("Failed to get Wi-Fi isolation")
    }

    pub async fn firewall_set_guest_isolation(&self, restrict: bool) -> Result<()> {
        self.send(&RouterSetWifiIsolateCommand {
            guest_access_restrict_enable: restrict,
        })
        .await
        .context("Failed to set guest isolation")?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::g5ts::api::lan::uci_sections;

    #[test]
    fn wifi_isolate() {
        let w: WifiIsolate = serde_json::from_value(json!({
            "wifi_isolate_enable": 1, "main_guest_enable": 1, "lan_wifi_main_enable": 0,
            "lan_wifi_guest_enable": 0, "wifimain24_wifimain5_enable": 0,
            "wifiguest24_wifiguest5_enable": 0, "guest_access_restrict_enable": 1
        }))
        .unwrap();
        assert_eq!(w.guest_access_restrict_enable, Some(true));
        assert_eq!(w.lan_wifi_main_enable, Some(false));
    }

    #[test]
    fn config_sections() {
        let f: FirewallConfig = serde_json::from_value(json!({
            "portforward_enable": "1", "macipport_filter_policy": "ACCEPT",
            "dmz_enable": "0", "dmz_ip": "", "nat_enable": "1", "other": "x"
        }))
        .unwrap();
        assert_eq!(f.portforward_enable, Some(true));
        assert_eq!(f.dmz_enable, Some(false));
        assert_eq!(f.extra["other"], "x");

        let u: UpnpConfig =
            serde_json::from_value(json!({"enabled": "1", "enable_upnp": "0"})).unwrap();
        assert!(!u.is_on());
    }

    #[test]
    fn rules() {
        let r: Vec<(String, RedirectRule)> = uci_sections(json!({
            "cfg1": {".name": "cfg1", ".index": 1, "name": "web", "src": "portforward",
                     "dest_ip": "192.168.0.5", "src_dport": "80-81", "proto": ["tcp", "udp"],
                     "target": "DNAT"},
            "cfg2": {".name": "cfg2", ".index": 2, "src": "portforward", "target": ""}
        }))
        .unwrap();
        let rules: Vec<RedirectRule> = with_sections(r, |r, s| r.section = s);
        assert_eq!(rules[0].section, "cfg1");
        assert_eq!(rules[0].proto, vec!["tcp", "udp"]);
        assert!(has_target(&rules[0].target));
        assert!(!has_target(&rules[1].target));

        let f: PortFilterRule = serde_json::from_value(json!({
            "name": "c", "src_mac": ["AA:BB:CC:DD:EE:FF"], "dest_ip": "1.2.3.4",
            "proto": ["tcp"], "target": "DROP", "family": "ipv4"
        }))
        .unwrap();
        assert_eq!(f.src_mac, vec!["AA:BB:CC:DD:EE:FF"]);
        assert_eq!(f.dest_ip, vec!["1.2.3.4"]);
        assert!(f.src_ip.is_empty());

        let d: DomainFilterRule =
            serde_json::from_value(json!({"fqdn": "example.com", "target": "DROP", "enable": "1"}))
                .unwrap();
        assert!(d.is_url_filter());
        let d: DomainFilterRule = serde_json::from_value(
            json!({"fqdn": "example.com", "target": "DROP", "mac": "AA:BB:CC:DD:EE:FF"}),
        )
        .unwrap();
        assert!(!d.is_url_filter());
    }

    #[test]
    fn helpers() {
        assert_eq!(Protocol::Both.wire(), "tcp udp");
        assert_eq!(port_range(None), "1-65535");
        assert_eq!(port_range(Some((80, 80))), "80-80");
        assert_eq!(non_empty(&Some(String::new())), None);
    }
}
