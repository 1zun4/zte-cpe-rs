//! Dynamic DNS. Account and password are base64 encoded and then AES-GCM
//! encrypted in both directions.

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::g5ts::G5tsClient;
use crate::g5ts::commands::{RouterGetDdnsCommand, RouterSetDdnsCommand};
use crate::g5ts::serde_util::{lenient_vec, opt_bool, opt_string};

#[derive(Deserialize, Debug, Clone, Default)]
struct RawDdns {
    #[serde(default, deserialize_with = "opt_bool")]
    enable: Option<bool>,
    #[serde(default, deserialize_with = "opt_string")]
    accout: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    password: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    mode: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    service: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    domain: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    hash: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    status: Option<String>,
    #[serde(default, deserialize_with = "lenient_vec")]
    providers: Vec<String>,
    #[serde(flatten)]
    extra: Map<String, Value>,
}

/// Credentials decrypted.
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct DdnsInfo {
    pub enabled: bool,
    /// `"auto"` or `"manual"`.
    pub mode: Option<String>,
    /// Provider, one of `providers`.
    pub service: Option<String>,
    pub account: String,
    pub password: String,
    pub domain: Option<String>,
    /// freedns.afraid.org update hash.
    pub hash: Option<String>,
    /// e.g. `not_registered`.
    pub status: Option<String>,
    pub providers: Vec<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, Default)]
pub struct DdnsSettings {
    pub enabled: bool,
    /// `"auto"` or `"manual"`.
    pub mode: String,
    pub service: String,
    pub account: String,
    pub password: String,
    pub domain: String,
    /// Only used for `freedns.afraid.org`.
    pub hash: String,
}

impl G5tsClient {
    pub async fn ddns_info(&self) -> Result<DdnsInfo> {
        let r: RawDdns = self
            .call(&RouterGetDdnsCommand::default())
            .await
            .context("Failed to get DDNS settings")?;
        let dec = |v: Option<String>| -> Result<String> {
            match v.as_deref() {
                None | Some("") => Ok(String::new()),
                Some(v) => self.router_decrypt_b64(v),
            }
        };
        Ok(DdnsInfo {
            enabled: r.enable.unwrap_or(false),
            mode: r.mode,
            service: r.service,
            account: dec(r.accout).context("Failed to decrypt DDNS account")?,
            password: dec(r.password).context("Failed to decrypt DDNS password")?,
            domain: r.domain,
            hash: r.hash,
            status: r.status,
            providers: r.providers,
            extra: r.extra,
        })
    }

    /// Disabling only sends the switch, like the web UI.
    pub async fn ddns_set(&self, s: &DdnsSettings) -> Result<()> {
        let cmd = if s.enabled {
            RouterSetDdnsCommand {
                enable: true,
                accout: Some(self.router_encrypt_b64(&s.account)?),
                password: Some(self.router_encrypt_b64(&s.password)?),
                mode: Some(s.mode.clone()),
                service: Some(s.service.clone()),
                domain: Some(s.domain.clone()),
                hash: (s.service == "freedns.afraid.org").then(|| s.hash.clone()),
            }
        } else {
            RouterSetDdnsCommand::default()
        };
        self.send(&cmd).await.context("Failed to set DDNS")?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parse() {
        let r: RawDdns = serde_json::from_value(json!({
            "enable": 0,
            "accout": "ENCRYPTED==",
            "password": "",
            "mode": "auto",
            "service": "",
            "domain": "",
            "hash": "",
            "status": "not_registered",
            "providers": ["no-ip.com", "zoneedit.com", "dyndns.org", "freedns.afraid.org"]
        }))
        .unwrap();
        assert_eq!(r.enable, Some(false));
        assert_eq!(r.accout.as_deref(), Some("ENCRYPTED=="));
        assert_eq!(r.providers.len(), 4);
        assert_eq!(r.status.as_deref(), Some("not_registered"));
    }
}
