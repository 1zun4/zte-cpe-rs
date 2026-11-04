//! Diagnostics: ping, traceroute, logs, watchdog, packet capture.
//! Ping, traceroute and key log output is not returned by ubus; the web UI
//! fetches it as plain files below the web root (`log/...`).

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::g5ts::G5tsClient;
use crate::g5ts::commands::{
    RouterAfterSalesSaveLogCommand, RouterGetSyslogCommand, RouterSetPingDiagnoseCommand,
    RouterSetSyslogCommand, RouterSetTracerouteDiagnoseCommand, RouterSetWatchdogCommand,
    RouterWebuiCatchModemlogCommand, RouterWebuiCatchTcpdumpCommand,
    RouterWebuiCatchlogCheckKeyCommand,
};
use crate::g5ts::serde_util::{opt_bool, opt_i64, opt_string};

const PING_LOG: &str = "log/PingMessages";
const TRACEROUTE_LOG: &str = "log/TracerouteMessages";
const KEYLOG_TEXT: &str = "log/keylog/keylog.type";
const KEYLOG_DIR: &str = "log/keylog/";
const TAR_POLL: Duration = Duration::from_secs(1);
const TAR_TIMEOUT: Duration = Duration::from_secs(120);
/// The web UI re-reads the watchdog settings this long after enabling it.
const WATCHDOG_VERIFY_DELAY: Duration = Duration::from_secs(10);

/// UCI `zwrt_router.syslog`.
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct SyslogConfig {
    /// `"1"` emergency, `"4"` error, `"5"` warning, `"6"` notice.
    #[serde(default, deserialize_with = "opt_string")]
    pub syslog_level: Option<String>,
    /// Last key log type shown: `all`, `user`, `system` or `security`.
    #[serde(default, deserialize_with = "opt_string")]
    pub keylog_get_type: Option<String>,
    /// Logs are collected for after-sales support.
    #[serde(default, deserialize_with = "opt_bool")]
    pub zte_after_sales_improv_switch: Option<bool>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// UCI `zwrt_router.watchdog`.
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct WatchdogConfig {
    #[serde(default, deserialize_with = "opt_bool")]
    pub enable: Option<bool>,
    /// Host pinged to check the link.
    #[serde(default, deserialize_with = "opt_string")]
    pub url: Option<String>,
    /// Failed pings before reboot.
    #[serde(default, deserialize_with = "opt_i64")]
    pub ping_times: Option<i64>,
    /// Interval between checks.
    #[serde(default, deserialize_with = "opt_i64")]
    pub time_gap: Option<i64>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct WatchdogSettings {
    pub enabled: bool,
    pub url: String,
    pub ping_times: u32,
    pub time_gap: u32,
}

/// State of the log captures (from `router_get_status`).
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub struct CaptureStatus {
    pub tcpdump_running: bool,
    pub modem_log_running: bool,
}

/// Result of a tracing tool license check.
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct LicenseCheck {
    /// 1 = key accepted.
    #[serde(default, deserialize_with = "opt_i64")]
    pub result: Option<i64>,
    /// `YYYY-MM-DD hh:mm:ss`
    #[serde(default, deserialize_with = "opt_string")]
    pub expire_time: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TcpdumpInterface {
    Lan,
    WanInternet,
    Any,
}

impl TcpdumpInterface {
    pub fn as_str(self) -> &'static str {
        match self {
            TcpdumpInterface::Lan => "lan",
            TcpdumpInterface::WanInternet => "wan_internet",
            TcpdumpInterface::Any => "any",
        }
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum KeyLogType {
    All,
    User,
    System,
    Security,
}

impl KeyLogType {
    pub fn as_str(self) -> &'static str {
        match self {
            KeyLogType::All => "all",
            KeyLogType::User => "user",
            KeyLogType::System => "system",
            KeyLogType::Security => "security",
        }
    }
}

impl G5tsClient {
    /// GET a file below the web root.
    async fn diag_fetch(&self, path: &str) -> Result<Vec<u8>> {
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        let bytes = self
            .http(reqwest::Method::GET, &format!("{path}?_={ts}"))
            .send()
            .await
            .with_context(|| format!("Failed to fetch {path}"))?
            .error_for_status()
            .with_context(|| format!("Failed to fetch {path}"))?
            .bytes()
            .await
            .with_context(|| format!("Failed to read {path}"))?;
        Ok(bytes.to_vec())
    }

    async fn diag_fetch_text(&self, path: &str) -> Result<String> {
        Ok(String::from_utf8_lossy(&self.diag_fetch(path).await?).into_owned())
    }

    /// Start pinging `target` (host name or IP). Read the output with [`Self::diag_ping_log`].
    pub async fn diag_start_ping(&self, target: &str) -> Result<()> {
        self.send(&RouterSetPingDiagnoseCommand {
            ping_target: target.to_string(),
            ping_action: "check".to_string(),
        })
        .await
        .context("Failed to start ping")?;
        Ok(())
    }

    pub async fn diag_clear_ping(&self) -> Result<()> {
        self.send(&RouterSetPingDiagnoseCommand {
            ping_target: String::new(),
            ping_action: "clear".to_string(),
        })
        .await
        .context("Failed to clear ping log")?;
        Ok(())
    }

    /// Output of the last ping so far.
    pub async fn diag_ping_log(&self) -> Result<String> {
        self.diag_fetch_text(PING_LOG).await
    }

    /// Start a traceroute. Read the output with [`Self::diag_traceroute_log`].
    pub async fn diag_start_traceroute(&self, target: &str) -> Result<()> {
        self.send(&RouterSetTracerouteDiagnoseCommand {
            traceroute_target: target.to_string(),
            traceroute_action: "check".to_string(),
        })
        .await
        .context("Failed to start traceroute")?;
        Ok(())
    }

    pub async fn diag_clear_traceroute(&self) -> Result<()> {
        self.send(&RouterSetTracerouteDiagnoseCommand {
            traceroute_target: String::new(),
            traceroute_action: "clear".to_string(),
        })
        .await
        .context("Failed to clear traceroute log")?;
        Ok(())
    }

    pub async fn diag_traceroute_log(&self) -> Result<String> {
        self.diag_fetch_text(TRACEROUTE_LOG).await
    }

    pub async fn diag_syslog_config(&self) -> Result<SyslogConfig> {
        self.uci_section("zwrt_router", "syslog").await
    }

    /// `level`: `"1"` emergency, `"4"` error, `"5"` warning, `"6"` notice.
    pub async fn diag_set_syslog_level(&self, level: &str) -> Result<()> {
        self.send(&RouterSetSyslogCommand {
            syslog_level: level.to_string(),
        })
        .await
        .context("Failed to set system log level")?;
        Ok(())
    }

    pub async fn diag_key_log(&self, kind: KeyLogType) -> Result<String> {
        self.send(&RouterGetSyslogCommand {
            keylog_type: Some(kind.as_str().to_string()),
            ..Default::default()
        })
        .await
        .context("Failed to prepare key log")?;
        self.diag_fetch_text(KEYLOG_TEXT).await
    }

    pub async fn diag_clear_key_log(&self) -> Result<()> {
        self.send(&RouterGetSyslogCommand {
            clear_filter_keylog: Some("clear".to_string()),
            ..Default::default()
        })
        .await
        .context("Failed to clear key log")?;
        Ok(())
    }

    /// Pack the key logs and download the archive. Returns `(file name, contents)`.
    pub async fn diag_download_key_logs(&self) -> Result<(String, Vec<u8>)> {
        self.send(&RouterGetSyslogCommand {
            tar_keylog: Some("tar".to_string()),
            ..Default::default()
        })
        .await
        .context("Failed to pack key logs")?;
        let deadline = tokio::time::Instant::now() + TAR_TIMEOUT;
        loop {
            tokio::time::sleep(TAR_POLL).await;
            let status = self.lan_router_status().await?;
            if status.tar_keylog_result.as_deref() == Some("complete") {
                let name = status
                    .tar_keylog_name
                    .filter(|n| !n.is_empty())
                    .context("router did not report the key log archive name")?;
                if name.contains(['/', '\\']) || name.starts_with('.') {
                    bail!("unexpected key log archive name {name:?}");
                }
                let data = self.diag_fetch(&format!("{KEYLOG_DIR}{name}")).await?;
                return Ok((name, data));
            }
            if tokio::time::Instant::now() >= deadline {
                bail!("timed out waiting for the key log archive");
            }
        }
    }

    pub async fn diag_set_after_sales_log(&self, enabled: bool) -> Result<()> {
        self.send(&RouterAfterSalesSaveLogCommand { enable: enabled })
            .await
            .context("Failed to switch after-sales logging")?;
        Ok(())
    }

    pub async fn diag_watchdog(&self) -> Result<WatchdogConfig> {
        self.uci_section("zwrt_router", "watchdog").await
    }

    /// Apply watchdog settings. When enabling, waits 10 s and checks that the
    /// router kept it on, like the web UI.
    pub async fn diag_set_watchdog(&self, s: &WatchdogSettings) -> Result<()> {
        let cmd = if s.enabled {
            RouterSetWatchdogCommand {
                enable: true,
                url: Some(s.url.clone()),
                ping_times: Some(s.ping_times),
                time_gap: Some(s.time_gap),
            }
        } else {
            RouterSetWatchdogCommand::default()
        };
        self.send(&cmd).await.context("Failed to set watchdog")?;
        if s.enabled {
            tokio::time::sleep(WATCHDOG_VERIFY_DELAY).await;
            if self.diag_watchdog().await?.enable != Some(true) {
                bail!("router did not enable the watchdog");
            }
        }
        Ok(())
    }

    pub async fn diag_capture_status(&self) -> Result<CaptureStatus> {
        let s = self.lan_router_status().await?;
        Ok(CaptureStatus {
            tcpdump_running: s.tcpdump_running.as_deref() == Some("1"),
            modem_log_running: s.modem_log_running.as_deref() == Some("1"),
        })
    }

    pub async fn diag_set_modem_log(&self, running: bool) -> Result<()> {
        self.send(&RouterWebuiCatchModemlogCommand {
            action: running as i32,
        })
        .await
        .context("Failed to switch modem log capture")?;
        Ok(())
    }

    /// Start a packet capture. `size` is the limit the web UI accepts as 128 to 1500.
    pub async fn diag_start_tcpdump(&self, interface: TcpdumpInterface, size: u32) -> Result<()> {
        self.send(&RouterWebuiCatchTcpdumpCommand {
            action: 1,
            ifname: Some(interface.as_str().to_string()),
            size: Some(size),
        })
        .await
        .context("Failed to start packet capture")?;
        Ok(())
    }

    pub async fn diag_stop_tcpdump(&self) -> Result<()> {
        self.send(&RouterWebuiCatchTcpdumpCommand {
            action: 0,
            ..Default::default()
        })
        .await
        .context("Failed to stop packet capture")?;
        Ok(())
    }

    pub async fn diag_check_license_key(&self, key: &str) -> Result<LicenseCheck> {
        self.call(&RouterWebuiCatchlogCheckKeyCommand {
            keyvalue: key.to_string(),
        })
        .await
        .context("Failed to check license key")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parse() {
        let s: SyslogConfig = serde_json::from_value(json!({
            "syslog_level": "4", "keylog_get_type": "", "zte_after_sales_improv_switch": "1"
        }))
        .unwrap();
        assert_eq!(s.syslog_level.as_deref(), Some("4"));
        assert_eq!(s.zte_after_sales_improv_switch, Some(true));

        let w: WatchdogConfig = serde_json::from_value(json!({
            "enable": "1", "url": "8.8.8.8", "ping_times": "5", "time_gap": "10"
        }))
        .unwrap();
        assert_eq!(w.ping_times, Some(5));
        assert_eq!(w.enable, Some(true));

        let l: LicenseCheck =
            serde_json::from_value(json!({"result": 1, "expire_time": "2024-08-15 15:44:50"}))
                .unwrap();
        assert_eq!(l.result, Some(1));
    }

    #[test]
    fn names() {
        assert_eq!(TcpdumpInterface::WanInternet.as_str(), "wan_internet");
        assert_eq!(KeyLogType::Security.as_str(), "security");
    }
}
