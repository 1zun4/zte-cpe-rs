//! APN profiles: automatic (from the SIM) and manual ones, mode selection.

use anyhow::{Context, Result, anyhow, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::g5ts::G5tsClient;
use crate::g5ts::commands::{
    AddManuApnCommand, DeleteManuApnCommand, EditManuApnCommand, EnableManuApnCommand,
    GetApnAtCidCommand, GetApnModeCommand, GetAutoApnListCommand, GetManuApnListCommand,
    SetApnModeCommand,
};
use crate::g5ts::serde_util::{lenient_vec, opt_bool, opt_i64, opt_string};

/// `password` is decrypted by the client methods.
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct ApnEntry {
    #[serde(rename = "profileId", default, deserialize_with = "opt_string")]
    pub profile_id: Option<String>,
    #[serde(rename = "profilename", default, deserialize_with = "opt_string")]
    pub profile_name: Option<String>,
    #[serde(rename = "wanapn", default, deserialize_with = "opt_string")]
    pub apn: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub username: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub password: Option<String>,
    /// 1 = IPv4, 2 = IPv6, 3 = IPv4v6.
    #[serde(rename = "pdpType", default, deserialize_with = "opt_i64")]
    pub pdp_type: Option<i64>,
    /// PDP type used while roaming, same values as `pdp_type`.
    #[serde(rename = "roamingPdpType", default, deserialize_with = "opt_i64")]
    pub roaming_pdp_type: Option<i64>,
    /// 0 = none, 1 = PAP, 2 = CHAP.
    #[serde(rename = "pppAuthMode", default, deserialize_with = "opt_i64")]
    pub auth_mode: Option<i64>,
    /// The profile in use.
    #[serde(rename = "isEnable", default, deserialize_with = "opt_bool")]
    pub enabled: Option<bool>,
    #[serde(default, deserialize_with = "opt_i64")]
    pub cid: Option<i64>,
    #[serde(rename = "isValid", default, deserialize_with = "opt_i64")]
    pub is_valid: Option<i64>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Deserialize, Debug, Clone, Default)]
struct ApnList {
    #[serde(rename = "apnListArray", default, deserialize_with = "lenient_vec")]
    list: Vec<ApnEntry>,
}

#[derive(Deserialize, Debug, Clone, Default)]
struct ApnModeResponse {
    #[serde(default, deserialize_with = "opt_i64")]
    apn_mode: Option<i64>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct ManualApn {
    pub profile_name: String,
    pub apn: String,
    /// 1 = IPv4, 2 = IPv6, 3 = IPv4v6.
    pub pdp_type: i32,
    /// 0 = none, 1 = PAP, 2 = CHAP.
    pub auth_mode: i32,
    pub username: String,
    pub password: String,
}

impl ManualApn {
    fn validate(&self) -> Result<()> {
        if self.profile_name.is_empty() {
            bail!("profile name must not be empty");
        }
        if !(1..=3).contains(&self.pdp_type) {
            bail!("PDP type must be 1 (IPv4), 2 (IPv6) or 3 (IPv4v6)");
        }
        if !(0..=2).contains(&self.auth_mode) {
            bail!("authentication must be 0 (none), 1 (PAP) or 2 (CHAP)");
        }
        Ok(())
    }
}

impl From<&ApnEntry> for ManualApn {
    fn from(e: &ApnEntry) -> Self {
        Self {
            profile_name: e.profile_name.clone().unwrap_or_default(),
            apn: e.apn.clone().unwrap_or_default(),
            pdp_type: e.pdp_type.and_then(|v| i32::try_from(v).ok()).unwrap_or(1),
            auth_mode: e.auth_mode.and_then(|v| i32::try_from(v).ok()).unwrap_or(0),
            username: e.username.clone().unwrap_or_default(),
            password: e.password.clone().unwrap_or_default(),
        }
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct ApnSettings {
    pub manual_mode: bool,
    pub auto: Vec<ApnEntry>,
    pub manual: Vec<ApnEntry>,
}

/// Profile to use, see [`G5tsClient::select_apn`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApnSelection {
    Auto,
    Manual(String),
}

impl G5tsClient {
    fn decrypt_apns(&self, list: Vec<ApnEntry>) -> Vec<ApnEntry> {
        list.into_iter()
            .map(|mut e| {
                e.password = e.password.map(|p| self.decrypt_lossy(&p));
                e
            })
            .collect()
    }

    pub async fn apn_manual_mode(&self) -> Result<bool> {
        let r: ApnModeResponse = self
            .call(&GetApnModeCommand::default())
            .await
            .context("Failed to get APN mode")?;
        Ok(r.apn_mode == Some(1))
    }

    /// Profiles provisioned for the SIM.
    pub async fn auto_apns(&self) -> Result<Vec<ApnEntry>> {
        let r: ApnList = self
            .call(&GetAutoApnListCommand::default())
            .await
            .context("Failed to get automatic APN list")?;
        Ok(self.decrypt_apns(r.list))
    }

    pub async fn manual_apns(&self) -> Result<Vec<ApnEntry>> {
        let r: ApnList = self
            .call(&GetManuApnListCommand::default())
            .await
            .context("Failed to get manual APN list")?;
        Ok(self.decrypt_apns(r.list))
    }

    pub async fn apn_settings(&self) -> Result<ApnSettings> {
        Ok(ApnSettings {
            manual_mode: self.apn_manual_mode().await?,
            auto: self.auto_apns().await?,
            manual: self.manual_apns().await?,
        })
    }

    /// APN active on the default PDP context (cid 1).
    pub async fn active_apn(&self) -> Result<ApnEntry> {
        let mut e: ApnEntry = self
            .call(&GetApnAtCidCommand::default())
            .await
            .context("Failed to get active APN")?;
        e.password = e.password.map(|p| self.decrypt_lossy(&p));
        Ok(e)
    }

    pub async fn add_manual_apn(&self, apn: &ManualApn) -> Result<String> {
        apn.validate()?;
        if self
            .manual_apns()
            .await?
            .iter()
            .any(|e| e.profile_name.as_deref() == Some(&apn.profile_name))
        {
            bail!("a profile named {:?} already exists", apn.profile_name);
        }
        self.send(&AddManuApnCommand {
            profilename: apn.profile_name.clone(),
            pdp_type: apn.pdp_type,
            wanapn: apn.apn.clone(),
            ppp_auth_mode: apn.auth_mode,
            username: apn.username.clone(),
            password: self.encrypt(&apn.password)?,
        })
        .await
        .context("Failed to add APN profile")?;
        self.manual_apns()
            .await?
            .into_iter()
            .find(|e| e.profile_name.as_deref() == Some(&apn.profile_name))
            .and_then(|e| e.profile_id)
            .ok_or_else(|| anyhow!("added profile {:?} not found", apn.profile_name))
    }

    pub async fn modify_manual_apn(&self, profile_id: &str, apn: &ManualApn) -> Result<()> {
        apn.validate()?;
        self.send(&EditManuApnCommand {
            profilename: apn.profile_name.clone(),
            pdp_type: apn.pdp_type,
            wanapn: apn.apn.clone(),
            ppp_auth_mode: apn.auth_mode,
            username: apn.username.clone(),
            password: self.encrypt(&apn.password)?,
            profile_id: profile_id.to_string(),
        })
        .await
        .context("Failed to modify APN profile")?;
        Ok(())
    }

    /// The profile in use cannot be deleted.
    pub async fn delete_manual_apn(&self, profile_id: &str) -> Result<()> {
        let manual = self.manual_apns().await?;
        let entry = manual
            .iter()
            .find(|e| e.profile_id.as_deref() == Some(profile_id))
            .ok_or_else(|| anyhow!("no manual APN profile {profile_id:?}"))?;
        if entry.enabled == Some(true) && self.apn_manual_mode().await? {
            bail!("profile {profile_id:?} is in use");
        }
        self.send(&DeleteManuApnCommand {
            profile_id: profile_id.to_string(),
        })
        .await
        .context("Failed to delete APN profile")?;
        Ok(())
    }

    /// Use the automatic profiles, or switch to manual mode with the given profile.
    pub async fn select_apn(&self, selection: &ApnSelection) -> Result<()> {
        match selection {
            ApnSelection::Auto => {
                self.send(&SetApnModeCommand { apn_mode: 0 })
                    .await
                    .context("Failed to set APN mode")?;
            }
            ApnSelection::Manual(id) => {
                self.send(&SetApnModeCommand { apn_mode: 1 })
                    .await
                    .context("Failed to set APN mode")?;
                self.send(&EnableManuApnCommand {
                    profile_id: id.clone(),
                })
                .await
                .context("Failed to enable APN profile")?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn list_sample() {
        let l: ApnList = serde_json::from_value(json!({"apnListArray": [{
            "profilename": "Internet", "wanapn": "internet.example", "username": "user",
            "password": "ENCRYPTED==", "pdpType": 3, "pppAuthMode": 1, "profileId": "auto329",
            "isEnable": true, "cid": 0, "isValid": 0, "extraInt1": 0, "roamingPdpType": 2
        }]}))
        .unwrap();
        let e = &l.list[0];
        assert_eq!(e.profile_id.as_deref(), Some("auto329"));
        assert_eq!(e.apn.as_deref(), Some("internet.example"));
        assert_eq!(e.pdp_type, Some(3));
        assert_eq!(e.auth_mode, Some(1));
        assert_eq!(e.enabled, Some(true));
        assert_eq!(e.roaming_pdp_type, Some(2));
        assert!(e.extra.contains_key("extraInt1"));

        let m = ManualApn::from(e);
        assert_eq!(m.pdp_type, 3);
        assert!(m.validate().is_ok());

        let l: ApnList = serde_json::from_value(json!({"apnListArray": ""})).unwrap();
        assert!(l.list.is_empty());
    }

    #[test]
    fn at_cid_sample() {
        let e: ApnEntry = serde_json::from_value(json!({
            "profilename": "", "wanapn": "", "username": "", "password": "ENCRYPTED==",
            "pdpType": 0, "pppAuthMode": 0, "profileId": "", "isEnable": false, "cid": 0
        }))
        .unwrap();
        assert_eq!(e.enabled, Some(false));
        assert_eq!(e.pdp_type, Some(0));
    }

    #[test]
    fn mode_sample() {
        let m: ApnModeResponse = serde_json::from_value(json!({"apn_mode": 1})).unwrap();
        assert_eq!(m.apn_mode, Some(1));
    }

    #[test]
    fn validation() {
        let mut m = ManualApn {
            profile_name: "x".into(),
            apn: "internet".into(),
            pdp_type: 4,
            auth_mode: 0,
            username: String::new(),
            password: String::new(),
        };
        assert!(m.validate().is_err());
        m.pdp_type = 1;
        assert!(m.validate().is_ok());
        m.auth_mode = 3;
        assert!(m.validate().is_err());
    }
}
