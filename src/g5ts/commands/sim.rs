//! `zwrt_zte_mdm.api`: SIM card, PIN/PUK and SIM lock.

use serde::Serialize;

#[derive(Serialize, Default, Debug, Clone)]
pub struct GetSimInfoCommand {}
ubus_command!(GetSimInfoCommand => "zwrt_zte_mdm.api", "get_sim_info");

/// Enter the PIN, or the PUK together with a new PIN.
#[derive(Serialize, Debug, Clone)]
pub struct SimVerifyPinPukCommand {
    /// Encrypted PUK, or empty (not encrypted) when entering the PIN.
    pub puk_num: String,
    /// Encrypted PIN (the new PIN when a PUK is given).
    pub pin_num: String,
}
ubus_command!(SimVerifyPinPukCommand => "zwrt_zte_mdm.api", "sim_verify_pin_puk");

#[derive(Serialize, Debug, Clone)]
pub struct SimChangePinCommand {
    /// Encrypted current PIN.
    pub pin_num: String,
    /// Encrypted.
    pub new_pin_num: String,
}
ubus_command!(SimChangePinCommand => "zwrt_zte_mdm.api", "sim_change_pin");

#[derive(Serialize, Debug, Clone)]
pub struct SimChangePinModeCommand {
    /// Encrypted current PIN.
    pub pin_num_m: String,
    /// 1 = PIN required, 0 = not required.
    pub pin_mode: i32,
}
ubus_command!(SimChangePinModeCommand => "zwrt_zte_mdm.api", "sim_change_pin_mode");

#[derive(Serialize, Default, Debug, Clone)]
pub struct GetSimlockAvailableTrialsCommand {}
ubus_command!(GetSimlockAvailableTrialsCommand => "zwrt_zte_mdm.api", "get_simlock_available_trials");

/// Enter the network unlock code.
#[derive(Serialize, Debug, Clone)]
pub struct SetSimlockNckCommand {
    pub nck: String,
}
ubus_command!(SetSimlockNckCommand => "zwrt_zte_mdm.api", "set_simlock_nck");

#[cfg(test)]
mod tests {
    use super::*;
    use crate::g5ts::commands::UbusCommand;
    use serde_json::json;

    fn check<C: UbusCommand>(cmd: C, method: &str, args: serde_json::Value) {
        assert_eq!(cmd.module(), "zwrt_zte_mdm.api");
        assert_eq!(cmd.method(), method);
        assert_eq!(serde_json::to_value(&cmd).unwrap(), args);
    }

    #[test]
    fn commands() {
        check(GetSimInfoCommand::default(), "get_sim_info", json!({}));
        check(
            SimVerifyPinPukCommand {
                puk_num: String::new(),
                pin_num: "enc".into(),
            },
            "sim_verify_pin_puk",
            json!({"puk_num": "", "pin_num": "enc"}),
        );
        check(
            SimChangePinCommand {
                pin_num: "a".into(),
                new_pin_num: "b".into(),
            },
            "sim_change_pin",
            json!({"pin_num": "a", "new_pin_num": "b"}),
        );
        check(
            SimChangePinModeCommand {
                pin_num_m: "a".into(),
                pin_mode: 0,
            },
            "sim_change_pin_mode",
            json!({"pin_num_m": "a", "pin_mode": 0}),
        );
        check(
            GetSimlockAvailableTrialsCommand::default(),
            "get_simlock_available_trials",
            json!({}),
        );
        check(
            SetSimlockNckCommand {
                nck: "12345678".into(),
            },
            "set_simlock_nck",
            json!({"nck": "12345678"}),
        );
    }
}
