//! G5TS feature groups. Each module adds methods to [`G5tsClient`](crate::g5ts::G5tsClient)
//! and defines the response types for its group.

pub mod adb;
pub mod apn;
pub mod data;
pub mod ddns;
pub mod device;
pub mod diagnostics;
pub mod firewall;
pub mod lan;
pub mod mesh;
pub mod network;
pub mod parental;
pub mod qos;
pub mod shell;
pub mod sim;
pub mod sms;
pub mod system;
pub mod time;
pub mod update;
pub mod voip;
pub mod vpn;
pub mod web;
pub mod wlan;
