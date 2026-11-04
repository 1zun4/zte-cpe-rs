//! Persistent root access over the stock adb daemon.
//!
//! The firmware's `adbd` starts at boot (`S17adbd`) and binds the TCP port held
//! in the `persist.adb.tcp.port` NV key, serving an unauthenticated root shell.
//! Setting and saving that key exposes adbd on the LAN across reboots; clearing
//! it restores the loopback default. All of it runs over [`shell`](Self::shell).

use anyhow::{Result, bail};
use serde::Serialize;

use crate::g5ts::G5tsClient;

const ADB_PORT: u16 = 5555;
const NV_KEY: &str = "persist.adb.tcp.port";

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct AdbStatus {
    /// Port held in `persist.adb.tcp.port`; `None` is the loopback default.
    pub port: Option<u16>,
    /// Whether adbd is listening on all interfaces at [`ADB_PORT`].
    pub listening: bool,
}

impl G5tsClient {
    /// Expose adbd on all interfaces at TCP 5555 and persist it across reboots.
    pub async fn enable_adb(&self) -> Result<()> {
        self.shell(&format!(
            "nv set {NV_KEY}={ADB_PORT}; nv save; /etc/init.d/adbd restart; sleep 2"
        ))
        .await?;
        let status = self.adb_status().await?;
        if status.port != Some(ADB_PORT) || !status.listening {
            bail!("adb enable did not take effect: {status:?}");
        }
        Ok(())
    }

    /// Restore the loopback-only adbd default and persist it across reboots.
    pub async fn disable_adb(&self) -> Result<()> {
        self.shell(&format!(
            "nv set {NV_KEY}=; nv save; /etc/init.d/adbd restart; sleep 2"
        ))
        .await?;
        let status = self.adb_status().await?;
        if status.port.is_some() || status.listening {
            bail!("adb disable did not take effect: {status:?}");
        }
        Ok(())
    }

    pub async fn adb_status(&self) -> Result<AdbStatus> {
        let output = self
            .shell(&format!(
                "echo PORT=$(nv get {NV_KEY}); \
                 netstat -ltn 2>/dev/null | grep -q '0.0.0.0:{ADB_PORT} ' && echo LISTEN=1 || echo LISTEN=0"
            ))
            .await?;

        let mut port = None;
        let mut listening = false;
        for line in output.lines() {
            if let Some(value) = line.strip_prefix("PORT=") {
                let value = value.trim();
                if !value.is_empty() {
                    port = Some(value.parse()?);
                }
            } else if let Some(value) = line.strip_prefix("LISTEN=") {
                listening = value.trim() == "1";
            }
        }

        Ok(AdbStatus { port, listening })
    }
}
