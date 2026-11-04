//! `<group> <action>` commands. Most of them are G5TS only.

use crate::cli::client::Client;
use anyhow::Result;
use clap::Subcommand;

mod adb;
mod apn;
mod data;
mod ddns;
mod device;
mod diagnostics;
mod firewall;
mod lan;
mod mesh;
mod network;
mod parental;
mod qos;
mod shell;
mod sim;
mod system;
mod time;
mod update;
mod voip;
mod vpn;
mod web;
mod wlan;

#[derive(Subcommand, Debug, Clone, PartialEq, Eq)]
pub enum GroupCommand {
    /// Enable, disable or check persistent adb root access
    #[command(subcommand)]
    Adb(adb::Cmd),
    /// Run a root shell command, or open an interactive shell
    Shell(shell::Cmd),
    /// Mobile network: signal, network selection, band and cell locks, antennas
    #[command(subcommand)]
    Network(network::Cmd),
    /// Data usage statistics, monthly limit and WAN interface
    #[command(subcommand)]
    Data(data::Cmd),
    /// APN profiles (automatic and manual)
    #[command(subcommand)]
    Apn(apn::Cmd),
    /// SIM card: info, PIN/PUK, SIM lock
    #[command(subcommand)]
    Sim(sim::Cmd),
    /// Device: info, reboot, power off, factory reset, backup/restore, schedules
    #[command(subcommand)]
    Device(device::Cmd),
    /// LAN, DHCP, WAN mode, connected devices, hostnames, MAC/IP binding
    #[command(subcommand)]
    Lan(lan::Cmd),
    /// Firewall: port forwarding/mapping, filters, NAT, ALG, DMZ, UPnP, remote access
    #[command(subcommand)]
    Firewall(firewall::Cmd),
    /// Quality of service
    #[command(subcommand)]
    Qos(qos::Cmd),
    /// Parental control
    #[command(subcommand)]
    Parental(parental::Cmd),
    /// Dynamic DNS
    #[command(subcommand)]
    Ddns(ddns::Cmd),
    /// Ping, traceroute, system log, watchdog, log capture
    #[command(subcommand)]
    Diagnostics(diagnostics::Cmd),
    /// Wi-Fi: SSIDs, keys, WPS, scanning, guest access
    #[command(subcommand)]
    Wlan(wlan::Cmd),
    /// Mesh network and LEDs
    #[command(subcommand)]
    Mesh(mesh::Cmd),
    /// Web UI account: password, language, flags, session info
    #[command(subcommand)]
    Web(web::Cmd),
    /// System time and SNTP
    #[command(subcommand)]
    Time(time::Cmd),
    /// VPN client tunnels (PPTP, L2TP, IPsec, GRE)
    #[command(subcommand)]
    Vpn(vpn::Cmd),
    /// VoIP / voice
    #[command(subcommand)]
    Voip(voip::Cmd),
    /// Firmware updates (FOTA)
    #[command(subcommand)]
    Update(update::Cmd),
    /// TR-069, sleep schedule, thermal policy, NFC, apps, telemetry
    #[command(subcommand)]
    System(system::Cmd),
}

pub async fn run(client: &mut Client, command: GroupCommand) -> Result<()> {
    match command {
        GroupCommand::Adb(cmd) => adb::run(client, cmd).await,
        GroupCommand::Shell(cmd) => shell::run(client, cmd).await,
        GroupCommand::Network(cmd) => network::run(client, cmd).await,
        GroupCommand::Data(cmd) => data::run(client, cmd).await,
        GroupCommand::Apn(cmd) => apn::run(client, cmd).await,
        GroupCommand::Sim(cmd) => sim::run(client, cmd).await,
        GroupCommand::Device(cmd) => device::run(client, cmd).await,
        GroupCommand::Lan(cmd) => lan::run(client, cmd).await,
        GroupCommand::Firewall(cmd) => firewall::run(client, cmd).await,
        GroupCommand::Qos(cmd) => qos::run(client, cmd).await,
        GroupCommand::Parental(cmd) => parental::run(client, cmd).await,
        GroupCommand::Ddns(cmd) => ddns::run(client, cmd).await,
        GroupCommand::Diagnostics(cmd) => diagnostics::run(client, cmd).await,
        GroupCommand::Wlan(cmd) => wlan::run(client, cmd).await,
        GroupCommand::Mesh(cmd) => mesh::run(client, cmd).await,
        GroupCommand::Web(cmd) => web::run(client, cmd).await,
        GroupCommand::Time(cmd) => time::run(client, cmd).await,
        GroupCommand::Vpn(cmd) => vpn::run(client, cmd).await,
        GroupCommand::Voip(cmd) => voip::run(client, cmd).await,
        GroupCommand::Update(cmd) => update::run(client, cmd).await,
        GroupCommand::System(cmd) => system::run(client, cmd).await,
    }
}
