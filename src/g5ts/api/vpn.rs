//! VPN client tunnels: PPTP, L2TP, GRE and IPsec.

use std::fmt;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::g5ts::G5tsClient;
use crate::g5ts::commands::{
    GreConfigSetCommand, GreHandleCommand, IpsecConfigSetCommand, IpsecHandleCommand,
    L2tpConfigSetCommand, L2tpHandleCommand, PptpConfigSetCommand, PptpHandleCommand,
    TunnelConfigGetCommand,
};
use crate::g5ts::serde_util::{opt_bool, opt_string};

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum VpnType {
    Pptp,
    L2tp,
    Gre,
    Ipsec,
}

impl VpnType {
    pub fn as_str(self) -> &'static str {
        match self {
            VpnType::Pptp => "pptp",
            VpnType::L2tp => "l2tp",
            VpnType::Gre => "gre",
            VpnType::Ipsec => "ipsec",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "pptp" => Some(VpnType::Pptp),
            "l2tp" => Some(VpnType::L2tp),
            "gre" => Some(VpnType::Gre),
            "ipsec" => Some(VpnType::Ipsec),
            _ => None,
        }
    }
}

impl fmt::Display for VpnType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Configuration of all tunnel types (`zwrt_tunnel.config get`), passwords decrypted.
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct VpnConfig {
    /// Selected tunnel type: `pptp`, `l2tp`, `gre` or `ipsec`.
    #[serde(default, deserialize_with = "opt_string")]
    pub cur_type: Option<String>,
    #[serde(default)]
    pub pptp: PptpConfig,
    #[serde(default)]
    pub l2tp: L2tpConfig,
    #[serde(default)]
    pub gre: GreConfig,
    #[serde(default)]
    pub ipsec: IpsecConfig,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl VpnConfig {
    pub fn current_type(&self) -> Option<VpnType> {
        VpnType::parse(self.cur_type.as_deref()?)
    }

    /// `connect_status` of the selected tunnel: `connected`, `connecting`, `disconnecting`
    /// or `disconnected` (empty when never connected).
    pub fn connect_status(&self) -> Option<&str> {
        match self.current_type()? {
            VpnType::Pptp => self.pptp.connect_status.as_deref(),
            VpnType::L2tp => self.l2tp.connect_status.as_deref(),
            VpnType::Gre => self.gre.connect_status.as_deref(),
            VpnType::Ipsec => self.ipsec.connect_status.as_deref(),
        }
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct PptpConfig {
    #[serde(default, deserialize_with = "opt_string")]
    pub server_address: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub username: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub password: Option<String>,
    #[serde(default, deserialize_with = "opt_bool")]
    pub auto_start: Option<bool>,
    #[serde(default, deserialize_with = "opt_string")]
    pub local_address: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub remote_address: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub connect_status: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct L2tpConfig {
    /// LNS address.
    #[serde(default, deserialize_with = "opt_string")]
    pub server_address: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub tunnel_password: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub username: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub password: Option<String>,
    #[serde(default, deserialize_with = "opt_bool")]
    pub auto_start: Option<bool>,
    #[serde(default, deserialize_with = "opt_string")]
    pub local_address: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub remote_address: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub connect_status: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct GreConfig {
    #[serde(default, deserialize_with = "opt_string")]
    pub server_address: Option<String>,
    #[serde(default, deserialize_with = "opt_bool")]
    pub auto_start: Option<bool>,
    /// GRE layer, `"2"` or `"3"`.
    #[serde(default, deserialize_with = "opt_string")]
    pub level: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub host: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub remote: Option<String>,
    /// Remote private network address.
    #[serde(default, deserialize_with = "opt_string")]
    pub remote_ip: Option<String>,
    /// Remote private network mask.
    #[serde(default, deserialize_with = "opt_string")]
    pub remote_mask: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub connect_status: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct IpsecConfig {
    #[serde(default, deserialize_with = "opt_string")]
    pub server_address: Option<String>,
    /// Pre-shared key.
    #[serde(default, deserialize_with = "opt_string")]
    pub password: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub remote_address: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub remote_netmask: Option<String>,
    /// Advanced settings (lifetime, proposals) are in use.
    #[serde(default, deserialize_with = "opt_bool")]
    pub show_adv: Option<bool>,
    #[serde(default, deserialize_with = "opt_bool")]
    pub auto_start: Option<bool>,
    #[serde(default, deserialize_with = "opt_string")]
    pub lifetime: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub key_exchange: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub cipher_p1: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub hash_p1: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub dh_p1: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub cipher_p2: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub hash_p2: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub connect_status: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq, Eq)]
pub struct PptpSettings {
    pub auto_start: bool,
    pub server_address: String,
    pub username: String,
    pub password: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq, Eq)]
pub struct L2tpSettings {
    pub auto_start: bool,
    pub server_address: String,
    pub username: String,
    pub password: String,
    pub tunnel_password: String,
}

/// GRE settings. `host`, `remote`, `remote_ip` and `remote_mask` are only sent for level `"3"`.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq, Eq)]
pub struct GreSettings {
    pub auto_start: bool,
    pub level: String,
    pub server_address: String,
    pub host: String,
    pub remote: String,
    pub remote_ip: String,
    pub remote_mask: String,
}

/// IPsec settings. The `advanced` values are only sent when present.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq, Eq)]
pub struct IpsecSettings {
    pub auto_start: bool,
    pub server_address: String,
    pub password: String,
    pub remote_address: String,
    pub remote_netmask: String,
    pub advanced: Option<IpsecAdvanced>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq, Eq)]
pub struct IpsecAdvanced {
    pub lifetime: String,
    pub key_exchange: String,
    pub cipher_p1: String,
    pub hash_p1: String,
    pub dh_p1: String,
    pub cipher_p2: String,
    pub hash_p2: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum VpnClientSettings {
    Pptp(PptpSettings),
    L2tp(L2tpSettings),
    Gre(GreSettings),
    Ipsec(IpsecSettings),
}

impl VpnClientSettings {
    pub fn vpn_type(&self) -> VpnType {
        match self {
            VpnClientSettings::Pptp(_) => VpnType::Pptp,
            VpnClientSettings::L2tp(_) => VpnType::L2tp,
            VpnClientSettings::Gre(_) => VpnType::Gre,
            VpnClientSettings::Ipsec(_) => VpnType::Ipsec,
        }
    }

    /// Current settings of one tunnel type from a (decrypted) [`VpnConfig`].
    pub fn from_config(config: &VpnConfig, vpn_type: VpnType) -> Self {
        let s = |v: &Option<String>| v.clone().unwrap_or_default();
        let auto = |v: Option<bool>| v.unwrap_or(true);
        match vpn_type {
            VpnType::Pptp => {
                let c = &config.pptp;
                VpnClientSettings::Pptp(PptpSettings {
                    auto_start: auto(c.auto_start),
                    server_address: s(&c.server_address),
                    username: s(&c.username),
                    password: s(&c.password),
                })
            }
            VpnType::L2tp => {
                let c = &config.l2tp;
                VpnClientSettings::L2tp(L2tpSettings {
                    auto_start: auto(c.auto_start),
                    server_address: s(&c.server_address),
                    username: s(&c.username),
                    password: s(&c.password),
                    tunnel_password: s(&c.tunnel_password),
                })
            }
            VpnType::Gre => {
                let c = &config.gre;
                VpnClientSettings::Gre(GreSettings {
                    auto_start: auto(c.auto_start),
                    level: s(&c.level),
                    server_address: s(&c.server_address),
                    host: s(&c.host),
                    remote: s(&c.remote),
                    remote_ip: s(&c.remote_ip),
                    remote_mask: s(&c.remote_mask),
                })
            }
            VpnType::Ipsec => {
                let c = &config.ipsec;
                VpnClientSettings::Ipsec(IpsecSettings {
                    auto_start: auto(c.auto_start),
                    server_address: s(&c.server_address),
                    password: s(&c.password),
                    remote_address: s(&c.remote_address),
                    remote_netmask: s(&c.remote_netmask),
                    advanced: c.show_adv.unwrap_or(false).then(|| IpsecAdvanced {
                        lifetime: s(&c.lifetime),
                        key_exchange: s(&c.key_exchange),
                        cipher_p1: s(&c.cipher_p1),
                        hash_p1: s(&c.hash_p1),
                        dh_p1: s(&c.dh_p1),
                        cipher_p2: s(&c.cipher_p2),
                        hash_p2: s(&c.hash_p2),
                    }),
                })
            }
        }
    }
}

impl G5tsClient {
    pub async fn vpn_config(&self) -> Result<VpnConfig> {
        let mut c: VpnConfig = self
            .call(&TunnelConfigGetCommand {})
            .await
            .context("Failed to get VPN configuration")?;
        for field in [
            &mut c.pptp.password,
            &mut c.l2tp.password,
            &mut c.l2tp.tunnel_password,
            &mut c.ipsec.password,
        ] {
            if let Some(v) = field.as_mut() {
                *v = self.decrypt(v).context("Failed to decrypt VPN password")?;
            }
        }
        Ok(c)
    }

    pub async fn vpn_connect(&self, vpn_type: VpnType) -> Result<()> {
        self.vpn_handle(vpn_type, "connect").await
    }

    pub async fn vpn_disconnect(&self, vpn_type: VpnType) -> Result<()> {
        self.vpn_handle(vpn_type, "disconnect").await
    }

    async fn vpn_handle(&self, vpn_type: VpnType, action: &'static str) -> Result<()> {
        match vpn_type {
            VpnType::Pptp => self.send(&PptpHandleCommand { action }).await,
            VpnType::L2tp => self.send(&L2tpHandleCommand { action }).await,
            VpnType::Gre => self.send(&GreHandleCommand { action }).await,
            VpnType::Ipsec => self.send(&IpsecHandleCommand { action }).await,
        }
        .with_context(|| format!("Failed to {action} {vpn_type} tunnel"))?;
        Ok(())
    }

    /// Like the web UI, a connected tunnel is disconnected first.
    pub async fn set_vpn_client(&self, settings: &VpnClientSettings) -> Result<()> {
        let current = self
            .call::<_, VpnConfig>(&TunnelConfigGetCommand {})
            .await
            .context("Failed to get VPN configuration")?;
        if let (Some(t), Some("connected")) = (current.current_type(), current.connect_status()) {
            self.vpn_disconnect(t).await?;
        }

        match settings {
            VpnClientSettings::Pptp(s) => {
                self.send(&PptpConfigSetCommand {
                    auto_start: s.auto_start,
                    server_address: s.server_address.clone(),
                    username: s.username.clone(),
                    password: self.encrypt(&s.password)?,
                })
                .await
            }
            VpnClientSettings::L2tp(s) => {
                self.send(&L2tpConfigSetCommand {
                    auto_start: s.auto_start,
                    server_address: s.server_address.clone(),
                    username: s.username.clone(),
                    password: self.encrypt(&s.password)?,
                    tunnel_password: self.encrypt(&s.tunnel_password)?,
                })
                .await
            }
            VpnClientSettings::Gre(s) => {
                let l3 = |v: &String| (s.level == "3").then(|| v.clone());
                self.send(&GreConfigSetCommand {
                    auto_start: s.auto_start,
                    level: s.level.clone(),
                    server_address: s.server_address.clone(),
                    host: l3(&s.host),
                    remote: l3(&s.remote),
                    remote_ip: l3(&s.remote_ip),
                    remote_mask: l3(&s.remote_mask),
                })
                .await
            }
            VpnClientSettings::Ipsec(s) => {
                let adv = s.advanced.as_ref();
                let a = |f: fn(&IpsecAdvanced) -> &String| adv.map(|a| f(a).clone());
                self.send(&IpsecConfigSetCommand {
                    auto_start: s.auto_start,
                    server_address: s.server_address.clone(),
                    password: self.encrypt(&s.password)?,
                    show_adv: adv.is_some(),
                    remote_address: s.remote_address.clone(),
                    remote_netmask: s.remote_netmask.clone(),
                    lifetime: a(|a| &a.lifetime),
                    key_exchange: a(|a| &a.key_exchange),
                    cipher_p1: a(|a| &a.cipher_p1),
                    hash_p1: a(|a| &a.hash_p1),
                    dh_p1: a(|a| &a.dh_p1),
                    cipher_p2: a(|a| &a.cipher_p2),
                    hash_p2: a(|a| &a.hash_p2),
                })
                .await
            }
        }
        .with_context(|| format!("Failed to set {} settings", settings.vpn_type()))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample() -> VpnConfig {
        serde_json::from_value(json!({
            "cur_type": "pptp",
            "pptp": {
                "server_address": "", "username": "", "password": "ENC1", "auto_start": "1",
                "local_address": "", "connect_status": "", "remote_address": ""
            },
            "l2tp": {
                "server_address": "", "tunnel_password": "ENC2", "username": "", "password": "ENC3",
                "auto_start": "1", "hostname": ""
            },
            "gre": {
                "server_address": "", "auto_start": "1", "level": "", "host": "", "remote": "",
                "remote_ip": "", "remote_mask": ""
            },
            "ipsec": {
                "server_address": "", "password": "ENC4", "remote_address": "", "remote_netmask": "",
                "show_adv": "", "auto_start": "1"
            },
            "vxlan": {"auto_start": "1", "vni": "", "remote": "", "dstport": ""}
        }))
        .unwrap()
    }

    #[test]
    fn parse_config() {
        let c = sample();
        assert_eq!(c.current_type(), Some(VpnType::Pptp));
        assert_eq!(c.connect_status(), Some(""));
        assert_eq!(c.l2tp.tunnel_password.as_deref(), Some("ENC2"));
        assert_eq!(c.l2tp.extra.get("hostname"), Some(&json!("")));
        assert_eq!(c.ipsec.show_adv, None);
        assert!(c.extra.contains_key("vxlan"));
    }

    #[test]
    fn settings_from_config() {
        let c = sample();
        let VpnClientSettings::L2tp(l) = VpnClientSettings::from_config(&c, VpnType::L2tp) else {
            panic!("wrong type");
        };
        assert!(l.auto_start);
        assert_eq!(l.password, "ENC3");
        let VpnClientSettings::Ipsec(i) = VpnClientSettings::from_config(&c, VpnType::Ipsec) else {
            panic!("wrong type");
        };
        assert!(i.advanced.is_none());
    }
}
