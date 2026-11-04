//! `zte_nwinfo_api`: radio info, network selection, band/cell locks, antennas
//! and signal quality detection.

use serde::Serialize;

/// 4G/5G mode selection.
#[derive(Serialize, Debug, Clone)]
pub struct SetNetSelectCommand {
    pub net_select: &'static str,
}
ubus_command!(SetNetSelectCommand => "zte_nwinfo_api", "nwinfo_set_netselect");

#[derive(Serialize, Default, Debug, Clone)]
pub struct GetNetInfoCommand {}
ubus_command!(GetNetInfoCommand => "zte_nwinfo_api", "nwinfo_get_netinfo");

/// Progress via `nwinfo_m_netselect_status`.
#[derive(Serialize, Default, Debug, Clone)]
pub struct NwinfoManualScanCommand {}
ubus_command!(NwinfoManualScanCommand => "zte_nwinfo_api", "nwinfo_manual_scan");

/// State of a manual scan: `"manual_selecting"`, `"manual_search_fail"` or done.
#[derive(Serialize, Default, Debug, Clone)]
pub struct NwinfoMNetselectStatusCommand {}
ubus_command!(NwinfoMNetselectStatusCommand => "zte_nwinfo_api", "nwinfo_m_netselect_status");

#[derive(Serialize, Default, Debug, Clone)]
pub struct NwinfoMNetselectContentsCommand {}
ubus_command!(NwinfoMNetselectContentsCommand => "zte_nwinfo_api", "nwinfo_m_netselect_contents");

/// Result via `nwinfo_m_netselect_result`.
#[derive(Serialize, Debug, Clone)]
pub struct NwinfoManualRegisterCommand {
    /// Numeric operator ID, e.g. `"26201"`.
    pub m_mcc_mnc: String,
    /// Access technology from the scan result as a string (`"7"` = LTE, `"12"` = NR).
    pub m_rat: String,
}
ubus_command!(NwinfoManualRegisterCommand => "zte_nwinfo_api", "nwinfo_manual_register");

/// `"manual_success"`, `"manual_fail"` or pending.
#[derive(Serialize, Default, Debug, Clone)]
pub struct NwinfoMNetselectResultCommand {}
ubus_command!(NwinfoMNetselectResultCommand => "zte_nwinfo_api", "nwinfo_m_netselect_result");

#[derive(Serialize, Debug, Clone)]
pub struct NwinfoLockNrCellCommand {
    pub lock_nr_pci: String,
    pub lock_nr_earfcn: String,
    pub lock_nr_cell_band: String,
}
ubus_command!(NwinfoLockNrCellCommand => "zte_nwinfo_api", "nwinfo_lock_nr_cell");

/// The UI sends either the SA form or the NSA form.
#[derive(Serialize, Default, Debug, Clone)]
pub struct NwinfoSetSaBandlockCommand {
    /// SA bands, `"1,3,78"`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nr5g_sa_band_lock: Option<String>,
    /// NSA bands, `"1,3,78"`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nr5g_band: Option<String>,
    /// `"1"` together with `nr5g_band`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nr5g_type: Option<&'static str>,
}

impl NwinfoSetSaBandlockCommand {
    pub fn sa(bands: String) -> Self {
        Self {
            nr5g_sa_band_lock: Some(bands),
            ..Default::default()
        }
    }

    pub fn nsa(bands: String) -> Self {
        Self {
            nr5g_band: Some(bands),
            nr5g_type: Some("1"),
            ..Default::default()
        }
    }
}
ubus_command!(NwinfoSetSaBandlockCommand => "zte_nwinfo_api", "nwinfo_set_sa_bandlock");

#[derive(Serialize, Debug, Clone)]
pub struct NwinfoSetLteExtBandCommand {
    /// Band numbers, `"1,3,7"`.
    pub lte_band: String,
}
ubus_command!(NwinfoSetLteExtBandCommand => "zte_nwinfo_api", "nwinfo_set_lte_ext_band");

#[derive(Serialize, Default, Debug, Clone)]
pub struct NwinfoResetBandCellSettingCommand {}
ubus_command!(NwinfoResetBandCellSettingCommand => "zte_nwinfo_api", "nwinfo_reset_band_cell_setting");

#[derive(Serialize, Debug, Clone)]
pub struct NwinfoSetExternalAntCommand {
    /// `"internal"` or `"external"`.
    pub ant_ext_inter_state: &'static str,
}
ubus_command!(NwinfoSetExternalAntCommand => "zte_nwinfo_api", "nwinfo_set_external_ant");

#[derive(Serialize, Default, Debug, Clone)]
pub struct NwinfoStartDetectSignalQualityCommand {}
ubus_command!(NwinfoStartDetectSignalQualityCommand => "zte_nwinfo_api", "nwinfo_start_detect_signal_quality");

#[derive(Serialize, Default, Debug, Clone)]
pub struct NwinfoEndDetectSignalQualityCommand {}
ubus_command!(NwinfoEndDetectSignalQualityCommand => "zte_nwinfo_api", "nwinfo_end_detect_signal_quality");

/// Progress 0-4 (4 = done) and quality.
#[derive(Serialize, Default, Debug, Clone)]
pub struct NwinfoGetProgressAndQualityCommand {}
ubus_command!(NwinfoGetProgressAndQualityCommand => "zte_nwinfo_api", "nwinfo_get_progress_and_quality");

#[derive(Serialize, Debug, Clone)]
pub struct NwinfoAddItemSignalQualityCommand {
    pub location: String,
    /// Quality as reported by `nwinfo_get_progress_and_quality`.
    pub quality: String,
    /// Unix time in milliseconds, as a string.
    pub date: String,
}
ubus_command!(NwinfoAddItemSignalQualityCommand => "zte_nwinfo_api", "nwinfo_add_item_signal_quality");

#[derive(Serialize, Debug, Clone)]
pub struct NwinfoModifyItemSignalQualityCommand {
    /// UCI section name of the record, as a one-element list.
    pub section_id: Vec<String>,
    pub location: String,
}
ubus_command!(NwinfoModifyItemSignalQualityCommand => "zte_nwinfo_api", "nwinfo_modify_item_signal_quality");

#[derive(Serialize, Debug, Clone)]
pub struct NwinfoDeleteItemSignalQualityCommand {
    /// UCI section name of the record, as a one-element list.
    pub section_id: Vec<String>,
}
ubus_command!(NwinfoDeleteItemSignalQualityCommand => "zte_nwinfo_api", "nwinfo_delete_item_signal_quality");

/// `uci get` of all `detect_quality_recorder` sections of `zte_nwinfo` (saved positions).
#[derive(Serialize, Debug, Clone)]
pub struct NwinfoGetDetectRecordsCommand {
    pub config: &'static str,
    #[serde(rename = "type")]
    pub section_type: &'static str,
}

impl Default for NwinfoGetDetectRecordsCommand {
    fn default() -> Self {
        Self {
            config: "zte_nwinfo",
            section_type: "detect_quality_recorder",
        }
    }
}
ubus_command!(NwinfoGetDetectRecordsCommand => "uci", "get");

#[cfg(test)]
mod tests {
    use super::*;
    use crate::g5ts::commands::UbusCommand;
    use serde_json::json;

    fn check<C: UbusCommand>(cmd: C, module: &str, method: &str, args: serde_json::Value) {
        assert_eq!(cmd.module(), module);
        assert_eq!(cmd.method(), method);
        assert_eq!(serde_json::to_value(&cmd).unwrap(), args);
    }

    #[test]
    fn commands() {
        let nw = "zte_nwinfo_api";
        check(
            SetNetSelectCommand {
                net_select: "Only_5G",
            },
            nw,
            "nwinfo_set_netselect",
            json!({"net_select": "Only_5G"}),
        );
        check(
            GetNetInfoCommand::default(),
            nw,
            "nwinfo_get_netinfo",
            json!({}),
        );
        check(
            NwinfoManualScanCommand::default(),
            nw,
            "nwinfo_manual_scan",
            json!({}),
        );
        check(
            NwinfoMNetselectStatusCommand::default(),
            nw,
            "nwinfo_m_netselect_status",
            json!({}),
        );
        check(
            NwinfoMNetselectContentsCommand::default(),
            nw,
            "nwinfo_m_netselect_contents",
            json!({}),
        );
        check(
            NwinfoManualRegisterCommand {
                m_mcc_mnc: "26201".into(),
                m_rat: "7".into(),
            },
            nw,
            "nwinfo_manual_register",
            json!({"m_mcc_mnc": "26201", "m_rat": "7"}),
        );
        check(
            NwinfoMNetselectResultCommand::default(),
            nw,
            "nwinfo_m_netselect_result",
            json!({}),
        );
        check(
            NwinfoLockNrCellCommand {
                lock_nr_pci: "897".into(),
                lock_nr_earfcn: "431070".into(),
                lock_nr_cell_band: "1".into(),
            },
            nw,
            "nwinfo_lock_nr_cell",
            json!({"lock_nr_pci": "897", "lock_nr_earfcn": "431070", "lock_nr_cell_band": "1"}),
        );
        check(
            NwinfoSetSaBandlockCommand::sa("1,78".into()),
            nw,
            "nwinfo_set_sa_bandlock",
            json!({"nr5g_sa_band_lock": "1,78"}),
        );
        check(
            NwinfoSetSaBandlockCommand::nsa("3,78".into()),
            nw,
            "nwinfo_set_sa_bandlock",
            json!({"nr5g_band": "3,78", "nr5g_type": "1"}),
        );
        check(
            NwinfoSetLteExtBandCommand {
                lte_band: "1,3,7".into(),
            },
            nw,
            "nwinfo_set_lte_ext_band",
            json!({"lte_band": "1,3,7"}),
        );
        check(
            NwinfoResetBandCellSettingCommand::default(),
            nw,
            "nwinfo_reset_band_cell_setting",
            json!({}),
        );
        check(
            NwinfoSetExternalAntCommand {
                ant_ext_inter_state: "internal",
            },
            nw,
            "nwinfo_set_external_ant",
            json!({"ant_ext_inter_state": "internal"}),
        );
        check(
            NwinfoStartDetectSignalQualityCommand::default(),
            nw,
            "nwinfo_start_detect_signal_quality",
            json!({}),
        );
        check(
            NwinfoEndDetectSignalQualityCommand::default(),
            nw,
            "nwinfo_end_detect_signal_quality",
            json!({}),
        );
        check(
            NwinfoGetProgressAndQualityCommand::default(),
            nw,
            "nwinfo_get_progress_and_quality",
            json!({}),
        );
        check(
            NwinfoAddItemSignalQualityCommand {
                location: "Kitchen".into(),
                quality: "3".into(),
                date: "1760000000000".into(),
            },
            nw,
            "nwinfo_add_item_signal_quality",
            json!({"location": "Kitchen", "quality": "3", "date": "1760000000000"}),
        );
        check(
            NwinfoModifyItemSignalQualityCommand {
                section_id: vec!["cfg01".into()],
                location: "Attic".into(),
            },
            nw,
            "nwinfo_modify_item_signal_quality",
            json!({"section_id": ["cfg01"], "location": "Attic"}),
        );
        check(
            NwinfoDeleteItemSignalQualityCommand {
                section_id: vec!["cfg01".into()],
            },
            nw,
            "nwinfo_delete_item_signal_quality",
            json!({"section_id": ["cfg01"]}),
        );
        check(
            NwinfoGetDetectRecordsCommand::default(),
            "uci",
            "get",
            json!({"config": "zte_nwinfo", "type": "detect_quality_recorder"}),
        );
    }
}
