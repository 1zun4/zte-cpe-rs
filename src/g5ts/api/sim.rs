//! SIM card: status, IMSI/MSISDN, PIN/PUK handling, network unlock (SIM lock)
//! and modem identity (UCI `zwrt_zte_mdm.device_info`).

use std::time::Duration;

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::g5ts::G5tsClient;
use crate::g5ts::commands::{
    GetSimInfoCommand, GetSimlockAvailableTrialsCommand, SetSimlockNckCommand, SimChangePinCommand,
    SimChangePinModeCommand, SimVerifyPinPukCommand,
};
use crate::g5ts::serde_util::{opt_bool, opt_i64, opt_string};
use crate::g5ts::sms::decode_sms_text;

const NCK_POLL_INTERVAL: Duration = Duration::from_secs(1);
/// The web UI polls 20 times.
const NCK_POLLS: u32 = 20;

/// Response of `get_sim_info`. `sim_imsi` and `msisdn` are decrypted by [`G5tsClient::sim_info`].
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct SimInfo {
    /// e.g. `"modem_init_complete"`, `"modem_waitpin"`, `"modem_waitpuk"`,
    /// `"modem_imsi_waitnck"`, `"modem_sim_undetected"`.
    #[serde(default, deserialize_with = "opt_string")]
    pub modem_main_state: Option<String>,
    /// e.g. `"sim ready"`.
    #[serde(default, deserialize_with = "opt_string")]
    pub sim_states: Option<String>,
    /// PIN request enabled.
    #[serde(default, deserialize_with = "opt_bool")]
    pub pin_status: Option<bool>,
    /// Remaining PIN attempts.
    #[serde(default, deserialize_with = "opt_i64")]
    pub pinnumber: Option<i64>,
    /// Remaining PUK attempts.
    #[serde(default, deserialize_with = "opt_i64")]
    pub puknumber: Option<i64>,
    #[serde(default, deserialize_with = "opt_string")]
    pub sim_iccid: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub sim_imsi: Option<String>,
    /// Own phone number, if stored on the SIM.
    #[serde(default, deserialize_with = "opt_string")]
    pub msisdn: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub mdm_mcc: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub mdm_mnc: Option<String>,
    /// Service provider name as hex UTF-16, see [`SimInfo::spn`].
    #[serde(default, deserialize_with = "opt_string")]
    pub spn_name_data: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub spn_b1_flag: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub spn_b2_flag: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub sim_gid1: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub current_sim_slot: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub wlan_mac_address: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl SimInfo {
    pub fn spn(&self) -> Option<String> {
        self.spn_name_data
            .as_deref()
            .filter(|s| !s.is_empty())
            .map(decode_sms_text)
    }

    pub fn waiting_for_pin(&self) -> bool {
        self.modem_main_state.as_deref() == Some("modem_waitpin")
    }

    pub fn waiting_for_puk(&self) -> bool {
        self.modem_main_state.as_deref() == Some("modem_waitpuk")
    }
}

/// Response of `get_simlock_available_trials`.
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct SimlockTrials {
    /// 0 on success; other values mean no SIM lock information.
    #[serde(default, deserialize_with = "opt_i64")]
    pub ret: Option<i64>,
    #[serde(default, deserialize_with = "opt_i64")]
    pub available_trials: Option<i64>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl SimlockTrials {
    /// Remaining unlock attempts, 0 when unknown (as in the web UI).
    pub fn remaining(&self) -> i64 {
        if self.ret == Some(0) {
            self.available_trials.unwrap_or(0)
        } else {
            0
        }
    }
}

#[derive(Deserialize, Debug, Clone, Default)]
struct NckResult {
    #[serde(default, deserialize_with = "opt_i64")]
    ret: Option<i64>,
}

/// UCI `zwrt_zte_mdm.device_info`.
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct MdmDeviceInfo {
    #[serde(default, deserialize_with = "opt_string")]
    pub imei: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub manufacturer: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub model_name: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub wa_inner_version: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub integrate_version: Option<String>,
    /// Spelled `hardware_verson` by the firmware.
    #[serde(rename = "hardware_verson", default, deserialize_with = "opt_string")]
    pub hardware_version: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub modem_msn: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub wa_zm_module_version: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub swdate: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub chipset_name: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub os_version: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub amss_version: Option<String>,
    #[serde(default, deserialize_with = "opt_string")]
    pub wlan_mac_address: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

fn check_code(name: &str, code: &str) -> Result<()> {
    if code.is_empty() || !code.bytes().all(|b| b.is_ascii_digit()) {
        bail!("{name} must consist of digits");
    }
    Ok(())
}

impl G5tsClient {
    /// SIM status with IMSI and MSISDN decrypted.
    pub async fn sim_info(&self) -> Result<SimInfo> {
        let mut info: SimInfo = self
            .call(&GetSimInfoCommand::default())
            .await
            .context("Failed to get SIM info")?;
        info.sim_imsi = info.sim_imsi.map(|v| self.decrypt_lossy(&v));
        info.msisdn = info.msisdn.map(|v| self.decrypt_lossy(&v));
        Ok(info)
    }

    pub async fn enter_sim_pin(&self, pin: &str) -> Result<()> {
        check_code("PIN", pin)?;
        self.send(&SimVerifyPinPukCommand {
            puk_num: String::new(),
            pin_num: self.encrypt(pin)?,
        })
        .await
        .context("Failed to verify PIN")?;
        Ok(())
    }

    pub async fn enter_sim_puk(&self, puk: &str, new_pin: &str) -> Result<()> {
        check_code("PUK", puk)?;
        check_code("PIN", new_pin)?;
        self.send(&SimVerifyPinPukCommand {
            puk_num: self.encrypt(puk)?,
            pin_num: self.encrypt(new_pin)?,
        })
        .await
        .context("Failed to verify PUK")?;
        Ok(())
    }

    pub async fn change_sim_pin(&self, old_pin: &str, new_pin: &str) -> Result<()> {
        check_code("PIN", old_pin)?;
        check_code("PIN", new_pin)?;
        self.send(&SimChangePinCommand {
            pin_num: self.encrypt(old_pin)?,
            new_pin_num: self.encrypt(new_pin)?,
        })
        .await
        .context("Failed to change PIN")?;
        Ok(())
    }

    pub async fn set_sim_pin_required(&self, required: bool, pin: &str) -> Result<()> {
        check_code("PIN", pin)?;
        self.send(&SimChangePinModeCommand {
            pin_num_m: self.encrypt(pin)?,
            pin_mode: required.into(),
        })
        .await
        .context("Failed to change PIN mode")?;
        Ok(())
    }

    pub async fn simlock_trials(&self) -> Result<SimlockTrials> {
        self.call(&GetSimlockAvailableTrialsCommand::default())
            .await
            .context("Failed to get SIM lock attempts")
    }

    /// Enter the network unlock code and wait until the modem leaves the NCK state.
    pub async fn unlock_simlock(&self, nck: &str) -> Result<()> {
        check_code("unlock code", nck)?;
        let r: NckResult = self
            .call(&SetSimlockNckCommand {
                nck: nck.to_string(),
            })
            .await
            .context("Failed to send unlock code")?;
        if r.ret != Some(0) {
            bail!("router rejected the unlock code (ret {:?})", r.ret);
        }
        for _ in 0..=NCK_POLLS {
            tokio::time::sleep(NCK_POLL_INTERVAL).await;
            if self.sim_info().await?.modem_main_state.as_deref() != Some("modem_imsi_waitnck") {
                return Ok(());
            }
        }
        bail!("SIM is still network locked")
    }

    /// Modem identity: IMEI, model, firmware versions.
    pub async fn mdm_device_info(&self) -> Result<MdmDeviceInfo> {
        self.uci_section("zwrt_zte_mdm", "device_info")
            .await
            .context("Failed to get modem device info")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn sim_info_sample() {
        let s: SimInfo = serde_json::from_value(json!({
            "pin_status": "0", "pinnumber": "3", "puknumber": "10", "pin_puk_at_wait": "",
            "sim_states": "sim ready", "sim_iccid": "89490000000000000000", "sim_gid1": "1",
            "sim_imsi": "ENCRYPTED==", "msisdn": "ENCRYPTED==", "mdm_mcc": "262", "mdm_mnc": "01",
            "spn_name_data": "004F0070", "spn_b1_flag": "0", "spn_b2_flag": "0",
            "modem_main_state": "modem_init_complete", "wlan_mac_address": "00:11:22:33:44:55",
            "current_sim_slot": "1", "seecom_card_flag": "0"
        }))
        .unwrap();
        assert_eq!(s.pin_status, Some(false));
        assert_eq!(s.pinnumber, Some(3));
        assert_eq!(s.puknumber, Some(10));
        assert_eq!(s.spn().as_deref(), Some("Op"));
        assert!(!s.waiting_for_pin());
        assert!(s.extra.contains_key("seecom_card_flag"));
    }

    #[test]
    fn trials_sample() {
        let t: SimlockTrials =
            serde_json::from_value(json!({"ret": -1, "available_trials": ""})).unwrap();
        assert_eq!(t.remaining(), 0);
        let t: SimlockTrials =
            serde_json::from_value(json!({"ret": 0, "available_trials": "5"})).unwrap();
        assert_eq!(t.remaining(), 5);
    }

    #[test]
    fn device_info_sample() {
        let d: MdmDeviceInfo = serde_json::from_value(json!({
            "imei": "000000000000000", "model_name": "G5TS", "hardware_verson": "HW1",
            "wlan_mac_address": "00:11:22:33:44:55", ".name": "device_info"
        }))
        .unwrap();
        assert_eq!(d.hardware_version.as_deref(), Some("HW1"));
        assert_eq!(d.model_name.as_deref(), Some("G5TS"));
    }

    #[test]
    fn codes() {
        assert!(check_code("PIN", "1234").is_ok());
        assert!(check_code("PIN", "").is_err());
        assert!(check_code("PIN", "12a4").is_err());
    }
}
