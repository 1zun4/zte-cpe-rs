//! `zwrt_apn_object`: APN profiles.
//!
//! The web UI sends `pdpType` (1 = IPv4, 2 = IPv6, 3 = IPv4v6) and
//! `pppAuthMode` (0 = none, 1 = PAP, 2 = CHAP) as numbers.

use serde::Serialize;

/// 0 = auto, 1 = manual.
#[derive(Serialize, Default, Debug, Clone)]
pub struct GetApnModeCommand {}
ubus_command!(GetApnModeCommand => "zwrt_apn_object", "get_apn_mode");

/// 0 = auto, 1 = manual.
#[derive(Serialize, Debug, Clone)]
pub struct SetApnModeCommand {
    pub apn_mode: i32,
}
ubus_command!(SetApnModeCommand => "zwrt_apn_object", "set_apn_mode");

#[derive(Serialize, Default, Debug, Clone)]
pub struct GetManuApnListCommand {}
ubus_command!(GetManuApnListCommand => "zwrt_apn_object", "getManuApnList");

#[derive(Serialize, Default, Debug, Clone)]
pub struct GetAutoApnListCommand {}
ubus_command!(GetAutoApnListCommand => "zwrt_apn_object", "getAutoApnList");

#[derive(Serialize, Debug, Clone)]
pub struct GetApnAtCidCommand {
    pub cid: i32,
}

impl Default for GetApnAtCidCommand {
    fn default() -> Self {
        Self { cid: 1 }
    }
}
ubus_command!(GetApnAtCidCommand => "zwrt_apn_object", "getApnAtCid");

#[derive(Serialize, Debug, Clone)]
pub struct EditManuApnCommand {
    pub profilename: String,
    #[serde(rename = "pdpType")]
    pub pdp_type: i32,
    pub wanapn: String,
    #[serde(rename = "pppAuthMode")]
    pub ppp_auth_mode: i32,
    pub username: String,
    /// AES-GCM encrypted.
    pub password: String,
    #[serde(rename = "profileId")]
    pub profile_id: String,
}
ubus_command!(EditManuApnCommand => "zwrt_apn_object", "modifyManuApn");

#[derive(Serialize, Debug, Clone)]
pub struct AddManuApnCommand {
    pub profilename: String,
    #[serde(rename = "pdpType")]
    pub pdp_type: i32,
    pub wanapn: String,
    #[serde(rename = "pppAuthMode")]
    pub ppp_auth_mode: i32,
    pub username: String,
    /// AES-GCM encrypted.
    pub password: String,
}
ubus_command!(AddManuApnCommand => "zwrt_apn_object", "addManuApn");

#[derive(Serialize, Debug, Clone)]
pub struct DeleteManuApnCommand {
    #[serde(rename = "profileId")]
    pub profile_id: String,
}
ubus_command!(DeleteManuApnCommand => "zwrt_apn_object", "delete_manu_apn");

#[derive(Serialize, Debug, Clone)]
pub struct EnableManuApnCommand {
    #[serde(rename = "profileId")]
    pub profile_id: String,
}
ubus_command!(EnableManuApnCommand => "zwrt_apn_object", "enable_manu_apn_id");

#[cfg(test)]
mod tests {
    use super::*;
    use crate::g5ts::commands::UbusCommand;
    use serde_json::json;

    fn check<C: UbusCommand>(cmd: C, method: &str, args: serde_json::Value) {
        assert_eq!(cmd.module(), "zwrt_apn_object");
        assert_eq!(cmd.method(), method);
        assert_eq!(serde_json::to_value(&cmd).unwrap(), args);
    }

    #[test]
    fn commands() {
        check(GetApnModeCommand::default(), "get_apn_mode", json!({}));
        check(
            SetApnModeCommand { apn_mode: 1 },
            "set_apn_mode",
            json!({"apn_mode": 1}),
        );
        check(
            GetManuApnListCommand::default(),
            "getManuApnList",
            json!({}),
        );
        check(
            GetAutoApnListCommand::default(),
            "getAutoApnList",
            json!({}),
        );
        check(
            GetApnAtCidCommand::default(),
            "getApnAtCid",
            json!({"cid": 1}),
        );
        check(
            EditManuApnCommand {
                profilename: "Test".into(),
                pdp_type: 3,
                wanapn: "internet".into(),
                ppp_auth_mode: 1,
                username: "user".into(),
                password: "enc".into(),
                profile_id: "manu1".into(),
            },
            "modifyManuApn",
            json!({"profilename": "Test", "pdpType": 3, "wanapn": "internet", "pppAuthMode": 1,
                   "username": "user", "password": "enc", "profileId": "manu1"}),
        );
        check(
            AddManuApnCommand {
                profilename: "Test".into(),
                pdp_type: 1,
                wanapn: "internet".into(),
                ppp_auth_mode: 0,
                username: String::new(),
                password: "enc".into(),
            },
            "addManuApn",
            json!({"profilename": "Test", "pdpType": 1, "wanapn": "internet", "pppAuthMode": 0,
                   "username": "", "password": "enc"}),
        );
        check(
            DeleteManuApnCommand {
                profile_id: "manu2".into(),
            },
            "delete_manu_apn",
            json!({"profileId": "manu2"}),
        );
        check(
            EnableManuApnCommand {
                profile_id: "manu2".into(),
            },
            "enable_manu_apn_id",
            json!({"profileId": "manu2"}),
        );
    }
}
