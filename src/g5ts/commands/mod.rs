//! Request structs for every G5TS ubus call. Each serializes to the exact
//! argument object the web UI sends.

/// ```ignore
/// ubus_command!(GetSimInfoCommand => "zwrt_zte_mdm.api", "get_sim_info");
/// ubus_command!(LoginInfoCommand => "zwrt_web", "web_login_info", unauthenticated);
/// ```
macro_rules! ubus_command {
    ($ty:ty => $module:literal, $method:literal) => {
        impl $crate::g5ts::commands::UbusCommand for $ty {
            fn module(&self) -> &'static str {
                $module
            }
            fn method(&self) -> &'static str {
                $method
            }
        }
    };
    ($ty:ty => $module:literal, $method:literal, unauthenticated) => {
        impl $crate::g5ts::commands::UbusCommand for $ty {
            fn module(&self) -> &'static str {
                $module
            }
            fn method(&self) -> &'static str {
                $method
            }
            fn authenticated(&self) -> bool {
                false
            }
        }
    };
}

pub mod apn;
pub mod auth;
pub mod data;
pub mod ddns;
pub mod device;
pub mod diagnostics;
pub mod firewall;
pub mod mesh;
pub mod network;
pub mod parental;
pub mod qos;
pub mod router;
pub mod sim;
pub mod sms;
pub mod system;
pub mod time;
pub mod update;
pub mod voip;
pub mod vpn;
pub mod web;
pub mod wlan;

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub use {
    apn::*, auth::*, data::*, ddns::*, device::*, diagnostics::*, firewall::*, mesh::*, network::*,
    parental::*, qos::*, router::*, sim::*, sms::*, system::*, time::*, update::*, voip::*, vpn::*,
    web::*, wlan::*,
};

pub trait UbusCommand: Serialize {
    fn module(&self) -> &'static str;

    fn method(&self) -> &'static str;

    /// False for commands sent with `NULL_SESSION`.
    fn authenticated(&self) -> bool {
        true
    }
}

#[derive(Serialize, Debug, Clone)]
pub struct UciGetCommand {
    pub config: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub section: Option<String>,
}
ubus_command!(UciGetCommand => "uci", "get");

#[derive(Deserialize, Debug, Clone)]
pub struct UciGetResponse {
    #[serde(default)]
    pub values: Value,
}

#[derive(Serialize, Default, Debug, Clone, Copy)]
pub struct NoArgs {}
