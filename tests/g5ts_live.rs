//! Live tests against a real G5TS. Ignored by default.
//!
//! ```sh
//! ZTE_G5TS_URL=https://192.168.0.1 ZTE_G5TS_PASSWORD=... cargo test --test g5ts_live -- --ignored --test-threads=1
//! ```
//! For privately issued certificates, set ZTE_G5TS_CA_CERT to a trusted PEM certificate.
//! Only read-only calls and writes that are restored right away are made here.

#![cfg(feature = "g5ts")]

use zte_cpe_rs::RouterClient;
use zte_cpe_rs::g5ts::{G5tsClient, UbusError};

async fn client() -> Option<G5tsClient> {
    let url = std::env::var("ZTE_G5TS_URL").ok()?;
    let password = std::env::var("ZTE_G5TS_PASSWORD").ok()?;
    let mut client = match std::env::var_os("ZTE_G5TS_CA_CERT") {
        Some(path) => G5tsClient::with_ca(&url, std::path::Path::new(&path)),
        None => G5tsClient::new(&url),
    }
    .expect("client");
    client.login(&password).await.expect("login");
    Some(client)
}

macro_rules! live {
    ($c:ident) => {
        let Some(mut $c) = client().await else {
            eprintln!("ZTE_G5TS_URL / ZTE_G5TS_PASSWORD not set, skipping");
            return;
        };
    };
}

#[tokio::test]
#[ignore]
async fn sms_read() {
    live!(c);
    assert!(c.has_encryption());
    let caps = c.sms_capacity().await.unwrap();
    let msgs = c.sms_messages(Default::default()).await.unwrap();
    println!("{caps:?}");
    for m in &msgs {
        println!(
            "{} {:?} {} {:?}: {}",
            m.id, m.tag, m.number, m.timestamp, m.content
        );
    }
    assert_eq!(msgs.len() as u32, caps.device_used());
    println!("{:?}", c.sms_settings().await.unwrap());
    println!("{:?}", c.sms_status_reports().await.unwrap());
    assert!(c.sms_ready().await.unwrap());
    c.logout().await.unwrap();
}

macro_rules! check {
    ($c:ident, $m:ident) => {{
        let r = $c.$m().await;
        let line = match &r {
            Ok(v) => format!(
                "OK   {:<32} {}",
                stringify!($m),
                format!("{v:?}").chars().take(140).collect::<String>()
            ),
            Err(e) => format!("ERR  {:<32} {e:#}", stringify!($m)),
        };
        println!("{line}");
        // Objects missing from this firmware (VoIP, app management, ...) don't count.
        r.is_ok()
            || r.as_ref()
                .err()
                .and_then(|e| e.downcast_ref::<UbusError>())
                .is_some_and(UbusError::is_not_found)
    }};
}

#[tokio::test]
#[ignore]
async fn all_getters() {
    live!(c);
    let results = [
        check!(c, active_apn),
        check!(c, antenna_rsrp),
        check!(c, antenna_state),
        check!(c, apn_manual_mode),
        check!(c, apn_settings),
        check!(c, auto_apns),
        check!(c, band_locks),
        check!(c, ddns_info),
        check!(c, diag_capture_status),
        check!(c, diag_ping_log),
        check!(c, diag_syslog_config),
        check!(c, diag_traceroute_log),
        check!(c, diag_watchdog),
        check!(c, firewall_alg_config),
        check!(c, firewall_config),
        check!(c, firewall_domain_filters),
        check!(c, firewall_port_filters),
        check!(c, firewall_port_forwards),
        check!(c, firewall_port_mappings),
        check!(c, firewall_upnp_config),
        check!(c, firewall_wifi_isolate),
        check!(c, high_temp_status),
        check!(c, installed_apps),
        check!(c, lan_arp_table),
        check!(c, lan_cable_devices),
        check!(c, lan_cable_mode),
        check!(c, lan_hostname_overrides),
        check!(c, lan_mac_ip_binding_enabled),
        check!(c, lan_offline_devices),
        check!(c, lan_router_status),
        check!(c, lan_router_status_no_auth),
        check!(c, lan_settings),
        check!(c, lan_static_leases),
        check!(c, lan_uci_dhcp_lan),
        check!(c, lan_uci_network_lan),
        check!(c, lan_uci_router_dhcp),
        check!(c, lan_uci_router_network),
        check!(c, lan_user_count),
        check!(c, lan_wan_mode_para),
        check!(c, lan_wan_mtu),
        check!(c, lan_wireless_devices),
        check!(c, led_mesh_settings),
        check!(c, manual_apns),
        check!(c, mdm_device_info),
        check!(c, mesh_agent_history),
        check!(c, mesh_agents),
        check!(c, net_info),
        check!(c, network_scan_status),
        check!(c, nfc_info),
        check!(c, night_mode),
        check!(c, parental_macs),
        check!(c, power_settings),
        check!(c, qos_settings),
        check!(c, reboot_schedule),
        check!(c, signal_detect_progress),
        check!(c, signal_quality_records),
        check!(c, sim_info),
        check!(c, simlock_trials),
        check!(c, sleep_parameters),
        check!(c, sms_capacity),
        check!(c, sms_ready),
        check!(c, sms_settings),
        check!(c, sms_status_reports),
        check!(c, sntp_settings),
        check!(c, sntp_status),
        check!(c, sntp_sync_state),
        check!(c, system_time),
        check!(c, system_time_mode),
        check!(c, thermal_policy),
        check!(c, tr069_switch),
        check!(c, traffic_clear_day),
        check!(c, traffic_limit),
        check!(c, traffic_stats),
        check!(c, update_config),
        check!(c, update_result),
        check!(c, version_info),
        check!(c, voice_config),
        check!(c, voip_config),
        check!(c, voip_reg_status),
        check!(c, voip_sip_account),
        check!(c, vpn_config),
        check!(c, web_info),
        check!(c, web_language),
        check!(c, web_privacy_read_flag),
        check!(c, web_quick_settings_init_flag),
        check!(c, wifi_moving_info),
        check!(c, wlan_dfs_status),
        check!(c, wlan_guest_left_time),
        check!(c, wlan_ifaces),
        check!(c, wlan_keys),
        check!(c, wlan_mbb),
        check!(c, wlan_report),
        check!(c, wlan_scan_results),
        check!(c, wlan_wps_status),
        check!(c, wwan_iface),
        check!(c, tr069_acs_info),
    ];
    c.logout().await.unwrap();
    let failed = results.iter().filter(|ok| !**ok).count();
    println!("{} getters, {failed} failed", results.len());
    assert_eq!(failed, 0);
}

#[tokio::test]
#[ignore]
async fn diag_ping() {
    live!(c);
    c.diag_start_ping("1.1.1.1").await.unwrap();
    tokio::time::sleep(std::time::Duration::from_secs(5)).await;
    let log = c.diag_ping_log().await;
    c.diag_clear_ping().await.unwrap();
    c.logout().await.unwrap();
    let log = log.unwrap();
    println!("{log}");
    assert!(log.contains("1.1.1.1"));
}
