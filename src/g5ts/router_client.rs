//! [`RouterClient`] implementation for the G5TS.

use std::collections::HashSet;

use anyhow::{Context, Result, anyhow, bail};
use serde_json::{Value, json};

use crate::bands::LteBand;
use crate::g5ts::G5tsClient;
use crate::g5ts::apn::{ApnEntry, ManualApn};
use crate::g5ts::commands;
use crate::g5ts::lan::WanMtu;
use crate::{
    ApnAuthMode, ApnProfile, BearerPreference, ConnectionMode, DhcpSettings, MtuSettings, PdpType,
    RouterClient, SmsCapacity, SmsFilter, SmsMessage, SmsSettings,
};

pub(crate) fn net_select_value(preference: BearerPreference) -> Result<&'static str> {
    match preference {
        // Keep legacy `Auto` behavior aligned with current G5TS UI default.
        BearerPreference::Auto | BearerPreference::LteAndNr5g => Ok("4G_AND_5G"),
        BearerPreference::Nr5gNsa => Ok("LTE_AND_5G"),
        BearerPreference::OnlyNr5g => Ok("Only_5G"),
        BearerPreference::OnlyLte => Ok("Only_LTE"),
        BearerPreference::OnlyGsm | BearerPreference::OnlyWcdma => {
            bail!("GSM/WCDMA-only bearer preferences are not supported on G5TS")
        }
    }
}

fn str_field<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key).and_then(Value::as_str)
}

impl G5tsClient {
    pub(crate) async fn uci_values(&self, config: &str, section: &str) -> Result<Value> {
        self.uci_section(config, section).await
    }
}

fn apn_profile(entry: ApnEntry) -> ApnProfile {
    ApnProfile {
        profile_id: entry.profile_id,
        profile_name: entry.profile_name.unwrap_or_default(),
        apn: entry.apn.unwrap_or_default(),
        pdp_type: match entry.pdp_type {
            Some(1) => PdpType::IPv4,
            Some(2) => PdpType::IPv6,
            _ => PdpType::IPv4v6,
        },
        auth_mode: match entry.auth_mode {
            Some(1) => ApnAuthMode::Pap,
            Some(2) => ApnAuthMode::Chap,
            _ => ApnAuthMode::None,
        },
        username: entry.username.unwrap_or_default(),
        password: entry.password.unwrap_or_default(),
    }
}

fn manual_apn(profile: &ApnProfile) -> Result<ManualApn> {
    Ok(ManualApn {
        profile_name: profile.profile_name.clone(),
        apn: profile.apn.clone(),
        pdp_type: match profile.pdp_type {
            PdpType::IPv4 => 1,
            PdpType::IPv6 => 2,
            PdpType::IPv4v6 => 3,
        },
        auth_mode: match profile.auth_mode {
            ApnAuthMode::None => 0,
            ApnAuthMode::Pap => 1,
            ApnAuthMode::Chap => 2,
            ApnAuthMode::PapChap => bail!("G5TS supports only none, PAP or CHAP authentication"),
        },
        username: profile.username.clone(),
        password: profile.password.clone(),
    })
}

#[async_trait::async_trait]
impl RouterClient for G5tsClient {
    async fn login(&mut self, password: &str) -> Result<()> {
        self.do_login(password).await
    }

    async fn logout(&mut self) -> Result<()> {
        self.do_logout().await
    }

    async fn disconnect_network(&self) -> Result<()> {
        self.set_wwan_enable(false).await
    }

    async fn connect_network(&self) -> Result<()> {
        self.set_wwan_enable(true).await
    }

    async fn reboot(&self) -> Result<()> {
        self.send(&commands::RebootCommand::default())
            .await
            .context("Failed to reboot")?;
        Ok(())
    }

    async fn get_version(&self) -> Result<(String, String)> {
        let values = self
            .uci_values("zwrt_common_info", "common_config")
            .await
            .context("Failed to get version info")?;
        Ok((
            str_field(&values, "hardware_version")
                .unwrap_or_default()
                .to_string(),
            str_field(&values, "wa_inner_version")
                .unwrap_or_default()
                .to_string(),
        ))
    }

    async fn set_connection_mode(&self, connection_mode: ConnectionMode, roam: bool) -> Result<()> {
        self.send(&commands::SetWwanIfaceCommand {
            connect_mode: Some(match connection_mode {
                ConnectionMode::Auto => 0,
                ConnectionMode::Manual => 1,
            }),
            roam_enable: Some(roam as i32),
            ..Default::default()
        })
        .await
        .context("Failed to set connection mode")?;
        Ok(())
    }

    async fn set_network_bearer_preference(
        &self,
        bearer_preference: BearerPreference,
    ) -> Result<()> {
        self.set_bearer_preference(bearer_preference).await
    }

    async fn set_upnp(&self, enabled: bool) -> Result<()> {
        self.send(&commands::SetUpnpCommand {
            enable_upnp: enabled as i32,
        })
        .await
        .context("Failed to set UPnP")?;
        Ok(())
    }

    async fn set_dmz(&self, ip_address: Option<String>) -> Result<()> {
        self.send(&commands::SetDmzCommand {
            dmz_enable: ip_address.is_some() as i32,
            dmz_ip: ip_address,
        })
        .await
        .context("Failed to set DMZ")?;
        Ok(())
    }

    async fn select_lte_band(&self, lte_band: Option<HashSet<LteBand>>) -> Result<()> {
        self.lock_lte_bands(lte_band).await
    }

    async fn set_dns(&self, _manual: Option<[String; 2]>) -> Result<()> {
        bail!(
            "set_dns is not directly supported on G5TS (DNS is managed by the connection profile)"
        )
    }

    async fn get_status(&self) -> Result<Value> {
        let sim_info = self.get_sim_info().await.unwrap_or(json!({}));
        let wwan = self
            .send(&commands::GetWwanIfaceCommand::default())
            .await
            .unwrap_or(json!({}));
        let device_info = self
            .uci_values("zwrt_zte_mdm", "device_info")
            .await
            .unwrap_or(json!({}));
        let common_config = self
            .uci_values("zwrt_common_info", "common_config")
            .await
            .unwrap_or(json!({}));
        let router_status = self
            .send(&commands::GetRouterStatusCommand::default())
            .await
            .unwrap_or(json!({}));

        Ok(json!({
            "sim_info": sim_info,
            "wwan": wwan,
            "device_info": device_info,
            "common_config": common_config,
            "router_status": router_status,
        }))
    }

    async fn get_apn_mode(&self) -> Result<bool> {
        self.apn_manual_mode().await
    }

    async fn set_apn_mode(&self, manual: bool) -> Result<()> {
        self.send(&commands::SetApnModeCommand {
            apn_mode: manual as i32,
        })
        .await
        .context("Failed to set APN mode")?;
        Ok(())
    }

    async fn get_apn_profiles(&self) -> Result<Vec<ApnProfile>> {
        Ok(self
            .manual_apns()
            .await?
            .into_iter()
            .map(apn_profile)
            .collect())
    }

    async fn set_apn_profile(&self, profile: &ApnProfile) -> Result<()> {
        let profile_id = profile
            .profile_id
            .as_deref()
            .ok_or_else(|| anyhow!("profile_id is required for modifying an APN profile"))?;
        self.modify_manual_apn(profile_id, &manual_apn(profile)?)
            .await
    }

    async fn enable_apn_profile(&self, profile_id: &str) -> Result<()> {
        self.send(&commands::EnableManuApnCommand {
            profile_id: profile_id.to_string(),
        })
        .await
        .context("Failed to enable APN profile")?;
        Ok(())
    }

    async fn get_dhcp_settings(&self) -> Result<DhcpSettings> {
        let lan = self.lan_settings().await?;
        Ok(DhcpSettings {
            ip_address: lan.ip_address,
            subnet_mask: lan.subnet_mask,
            dhcp_enabled: lan.dhcp_enabled,
            lease_time: lan.lease_hours,
        })
    }

    async fn set_dhcp_settings(&self, settings: &DhcpSettings) -> Result<()> {
        let mut lan = self.lan_settings().await?;
        lan.ip_address = settings.ip_address.clone();
        lan.subnet_mask = settings.subnet_mask.clone();
        lan.dhcp_enabled = settings.dhcp_enabled;
        lan.lease_hours = settings.lease_time;
        self.lan_set_settings(&lan).await
    }

    async fn get_mtu_settings(&self) -> Result<MtuSettings> {
        let v = self.lan_wan_mtu().await?;
        Ok(MtuSettings {
            mtu: v.mtu,
            mss: v.mss,
        })
    }

    async fn set_mtu_settings(&self, settings: &MtuSettings) -> Result<()> {
        self.lan_set_wan_mtu(WanMtu {
            mtu: settings.mtu,
            mss: settings.mss,
        })
        .await
    }

    async fn get_sms_settings(&self) -> Result<SmsSettings> {
        self.sms_settings().await
    }

    async fn set_sms_settings(&self, settings: &SmsSettings) -> Result<()> {
        G5tsClient::set_sms_settings(self, settings).await
    }

    async fn get_sms_messages(&self, filter: SmsFilter) -> Result<Vec<SmsMessage>> {
        self.sms_messages(filter).await
    }

    async fn send_sms(&self, numbers: &[String], message: &str) -> Result<()> {
        G5tsClient::send_sms(self, numbers, message).await
    }

    async fn delete_sms(&self, ids: &[u64]) -> Result<()> {
        G5tsClient::delete_sms(self, ids).await
    }

    async fn mark_sms_read(&self, ids: &[u64]) -> Result<()> {
        G5tsClient::mark_sms_read(self, ids).await
    }

    async fn get_sms_capacity(&self) -> Result<SmsCapacity> {
        self.sms_capacity().await
    }

    async fn get_network_info(&self) -> Result<Value> {
        self.send(&commands::GetNetInfoCommand::default())
            .await
            .context("Failed to get network info")
    }

    async fn get_sim_info(&self) -> Result<Value> {
        let mut sim_info = self
            .send(&commands::GetSimInfoCommand::default())
            .await
            .context("Failed to get SIM info")?;
        for key in ["sim_imsi", "msisdn"] {
            if let Some(val) = str_field(&sim_info, key).and_then(|s| self.decrypt(s).ok()) {
                sim_info[key] = json!(val);
            }
        }
        Ok(sim_info)
    }

    async fn get_device_info(&self) -> Result<Value> {
        let device_info = self
            .uci_values("zwrt_zte_mdm", "device_info")
            .await
            .unwrap_or(json!({}));
        let common_config = self
            .uci_values("zwrt_common_info", "common_config")
            .await
            .unwrap_or(json!({}));
        Ok(json!({
            "device_info": device_info,
            "common_config": common_config,
        }))
    }

    async fn get_connected_devices(&self) -> Result<Value> {
        self.send(&commands::GetLanAccessListCommand::default())
            .await
            .context("Failed to get LAN access list")
    }
}

impl G5tsClient {
    async fn set_wwan_enable(&self, enable: bool) -> Result<()> {
        self.send(&commands::SetWwanIfaceCommand {
            enable: Some(enable as i32),
            ..Default::default()
        })
        .await
        .context("Failed to set WWAN interface")?;
        Ok(())
    }

    pub async fn set_bearer_preference(&self, preference: BearerPreference) -> Result<()> {
        let net_select = net_select_value(preference)?;
        self.send(&commands::SetNetSelectCommand { net_select })
            .await
            .context("Failed to set G5TS bearer preference")?;
        Ok(())
    }
}
