//! ZTE G5TS CPE client
//!
//! Uses ubus JSON-RPC 2.0 over HTTPS, completely different from the MF289F goform API.
//!
//! ## HTTP Workflow
//!
//! All requests are POST to `https://<ip>/ubus/?t=<unix_timestamp>` with:
//! - `Content-Type: application/json`
//! - `Referer: https://<ip>/` (required or router returns 307 redirect)
//!
//! Request body is a JSON array of RPC calls:
//! ```json
//! [{"jsonrpc":"2.0","id":<n>,"method":"call","params":["<session>","<module>","<method>",{<args>}]}]
//! ```
//!
//! ### Authentication
//! 1. Fetch salt: `["00...0", "zwrt_web", "web_login_info", {}]`
//!    → `{"zte_web_sault": "<hex>", "login_fail_num": <n>}`
//! 2. Compute password: `SHA256(SHA256(password).UPPER + salt).UPPER`
//! 3. Login: `["00...0", "zwrt_web", "web_login", {"password": "<hash>"}]`
//!    → `{"result": 0, "ubus_rpc_session": "<32hex>", "timeout": 300}`
//! 4. Use returned session token for all subsequent calls.
//!
//! ### Encryption
//! After login the client exchanges an AES-256-GCM key with the router
//! (`web_crt_get` + `web_http_enstr_set`). Sensitive fields (SMS bodies and
//! numbers, passwords, Wi-Fi keys, IMSI, …) are encrypted with that key.
//!
//! ## API layout
//! Feature groups live in their own modules ([`sms`], [`network`], [`wlan`], …)
//! as `impl G5tsClient` blocks with their response types. The request structs
//! are in [`commands`].

#[cfg(test)]
mod tests;

mod aes;
pub mod api;
pub mod commands;
mod router_client;
pub(crate) mod serde_util;

pub use api::*;

use std::sync::RwLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, anyhow, bail};
use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use reqwest::header::{CONTENT_TYPE, COOKIE, REFERER, SET_COOKIE};
use rsa::Pkcs1v15Encrypt;
use rsa::pkcs8::DecodePublicKey;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::normalize_router_url;
use commands::UbusCommand;

pub(crate) const NULL_SESSION: &str = "00000000000000000000000000000000";

/// Module name the web UI sends as `source_module` / `moduleName`.
pub(crate) const RPC_MODULE_NAME: &str = "web";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UbusError {
    /// Non-zero ubus status code in `result[0]`.
    Status {
        code: i64,
        object: String,
        method: String,
    },
    /// JSON-RPC level error (e.g. object not found, access denied).
    Rpc {
        code: i64,
        message: String,
        object: String,
        method: String,
    },
}

impl UbusError {
    /// `true` if the router rejected the session (expired or replaced by another login).
    pub fn is_access_denied(&self) -> bool {
        matches!(self, UbusError::Rpc { code: -32002, .. })
    }

    /// `true` if the ubus object or method does not exist on this firmware.
    pub fn is_not_found(&self) -> bool {
        matches!(
            self,
            UbusError::Rpc {
                code: -32000 | -32601,
                ..
            } | UbusError::Status { code: 3 | 4, .. }
        )
    }
}

fn ubus_status_name(code: i64) -> &'static str {
    match code {
        1 => "invalid command",
        2 => "invalid argument",
        3 => "method not found",
        4 => "not found",
        5 => "no data",
        6 => "permission denied",
        7 => "timeout",
        8 => "not supported",
        9 => "unknown error",
        10 => "connection failed",
        _ => "error",
    }
}

impl std::fmt::Display for UbusError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            UbusError::Status {
                code,
                object,
                method,
            } => write!(
                f,
                "ubus {object}.{method} failed: {} (code {code})",
                ubus_status_name(*code)
            ),
            UbusError::Rpc {
                code,
                message,
                object,
                method,
            } => {
                write!(f, "ubus {object}.{method} failed: {message} (code {code})")
            }
        }
    }
}

impl std::error::Error for UbusError {}

#[derive(Serialize)]
struct UbusRequest<'a> {
    jsonrpc: &'static str,
    id: u64,
    method: &'static str,
    params: (&'a str, &'a str, &'a str, Value),
}

#[derive(Deserialize)]
struct RpcError {
    code: i64,
    #[serde(default)]
    message: String,
}

#[derive(Deserialize)]
struct UbusResponse {
    /// Result is `[code]` or `[code, data]`.
    result: Option<Value>,
    error: Option<RpcError>,
}

#[derive(Deserialize)]
struct LoginInfo {
    zte_web_sault: String,
    #[serde(deserialize_with = "serde_util::opt_i64", default)]
    login_fail_num: Option<i64>,
}

#[derive(Deserialize)]
struct LoginResult {
    #[serde(deserialize_with = "serde_util::opt_i64", default)]
    result: Option<i64>,
    ubus_rpc_session: Option<String>,
}

#[derive(Default)]
struct Session {
    token: Option<String>,
    aes_key: Option<[u8; 32]>,
    /// Kept so the client can log in again when the router drops the session.
    password: Option<String>,
    /// `webtoken="..."` exactly as set by the router. Plain HTTP paths (logs, backups)
    /// answer 405 unless the value is sent back with its quotes, which reqwest's cookie
    /// store strips.
    web_token: Option<String>,
}

/// ZTE G5TS Client
///
/// Uses ubus JSON-RPC 2.0 over HTTPS to communicate with the router.
pub struct G5tsClient {
    target: String,
    client: reqwest::Client,
    session: RwLock<Session>,
    request_id: AtomicU64,
    relogin: tokio::sync::Mutex<()>,
}

impl G5tsClient {
    /// Connect over HTTPS using the TLS backend's default trust store.
    pub fn new(url: &str) -> Result<Self> {
        Self::build(url, None, false)
    }

    /// Trust a PEM-encoded CA certificate (or trusted self-signed router certificate)
    /// in place of the default trust store. The server name is still verified.
    pub fn with_ca(url: &str, ca: &std::path::Path) -> Result<Self> {
        Self::build(url, Some(ca), false)
    }

    /// Connect over HTTPS without verifying the server certificate or hostname.
    ///
    /// This permits man-in-the-middle attacks. Prefer [Self::with_ca] for
    /// routers with a privately issued or self-signed certificate.
    pub fn insecure(url: &str) -> Result<Self> {
        Self::build(url, None, true)
    }

    fn build(url: &str, ca: Option<&std::path::Path>, insecure: bool) -> Result<Self> {
        let parsed = reqwest::Url::parse(url).map_err(|_| anyhow!("Invalid router URL"))?;
        if parsed.scheme() != "https"
            || !parsed.username().is_empty()
            || parsed.password().is_some()
        {
            bail!("G5TS requires an HTTPS URL without embedded credentials");
        }
        let target = normalize_router_url(url)?;
        let builder = reqwest::ClientBuilder::new()
            .https_only(true)
            .redirect(reqwest::redirect::Policy::none());

        #[cfg(any(feature = "tls-native", feature = "tls-rustls"))]
        let builder = if insecure {
            #[cfg(feature = "tls-native")]
            let builder = builder.danger_accept_invalid_hostnames(true);
            builder.danger_accept_invalid_certs(true)
        } else if let Some(path) = ca {
            let pem = std::fs::read(path).context("Failed to read the CA certificate")?;
            let cert = reqwest::Certificate::from_pem(&pem).context("Invalid PEM certificate")?;
            builder
                .tls_built_in_root_certs(false)
                .add_root_certificate(cert)
        } else {
            builder
        };

        #[cfg(not(any(feature = "tls-native", feature = "tls-rustls")))]
        if ca.is_some() || insecure {
            bail!("A TLS backend must be enabled to use a custom CA or insecure mode");
        }

        let client = builder.build()?;

        Ok(G5tsClient {
            target,
            client,
            session: RwLock::new(Session::default()),
            request_id: AtomicU64::new(1),
            relogin: tokio::sync::Mutex::new(()),
        })
    }

    pub fn is_logged_in(&self) -> bool {
        self.session.read().unwrap().token.is_some()
    }

    /// `true` if the AES key exchange succeeded (needed for SMS, passwords, keys).
    pub fn has_encryption(&self) -> bool {
        self.session.read().unwrap().aes_key.is_some()
    }

    fn token(&self) -> String {
        self.session
            .read()
            .unwrap()
            .token
            .clone()
            .unwrap_or_else(|| NULL_SESSION.to_string())
    }

    fn aes_key(&self) -> Result<[u8; 32]> {
        self.session.read().unwrap().aes_key.ok_or_else(|| {
            anyhow!(
                "encryption not established with the router (key exchange failed or not logged in)"
            )
        })
    }

    pub(crate) fn encrypt(&self, plaintext: &str) -> Result<String> {
        aes::encrypt_base64(&self.aes_key()?, plaintext)
    }

    pub(crate) fn decrypt(&self, ciphertext: &str) -> Result<String> {
        if ciphertext.is_empty() {
            return Ok(String::new());
        }
        aes::decrypt_base64(&self.aes_key()?, ciphertext)
    }

    pub(crate) fn decrypt_lossy(&self, ciphertext: &str) -> String {
        self.decrypt(ciphertext)
            .unwrap_or_else(|_| ciphertext.to_string())
    }

    pub(crate) async fn do_login(&self, password: &str) -> Result<()> {
        let info: LoginInfo = self
            .call_with_session(NULL_SESSION, &commands::LoginInfoCommand::default())
            .await
            .context("Failed to get login info")?;

        if info.login_fail_num.is_some_and(|n| n <= 0) {
            bail!("Account is locked due to too many failed login attempts");
        }

        let hash = g5ts_password_hash(password, &info.zte_web_sault);
        let login: LoginResult = self
            .call_with_session(NULL_SESSION, &commands::LoginCommand { password: hash })
            .await
            .context("Failed to send login request")?;

        match login.result {
            Some(0) => {
                let token = login
                    .ubus_rpc_session
                    .ok_or_else(|| anyhow!("Login succeeded but no session token returned"))?;
                {
                    let mut s = self.session.write().unwrap();
                    s.token = Some(token);
                    s.password = Some(password.to_string());
                }
                if let Err(e) = self.setup_encryption().await {
                    log::warn!("encryption setup failed: {e:#}");
                }
                Ok(())
            }
            Some(3) => bail!("Another user is already logged in"),
            other => bail!("Login failed (result={:?})", other),
        }
    }

    pub(crate) async fn do_logout(&self) -> Result<()> {
        let result = self.send(&commands::LogoutCommand::default()).await;
        *self.session.write().unwrap() = Session::default();
        result.map(|_| ()).context("Failed to logout")
    }

    /// Exchange an AES-256-GCM key with the router via its RSA public key.
    ///
    /// Reuses the existing key after a re-login, so values encrypted earlier stay valid.
    async fn setup_encryption(&self) -> Result<()> {
        let cert: commands::CertificateResponse = self
            .call(&commands::GetCertificateCommand::default())
            .await
            .context("Failed to get RSA certificate")?;

        // Router returns PEM without line breaks; extract the base64 body and decode as DER
        let pem_body = cert
            .result
            .trim()
            .strip_prefix("-----BEGIN PUBLIC KEY-----")
            .and_then(|s| s.strip_suffix("-----END PUBLIC KEY-----"))
            .ok_or_else(|| anyhow!("Unexpected PEM format"))?
            .trim()
            .replace(['\n', '\r'], "");
        let der = BASE64
            .decode(pem_body)
            .context("Failed to decode PEM base64")?;
        let pub_key = rsa::RsaPublicKey::from_public_key_der(&der)
            .context("Failed to parse RSA public key DER")?;

        let existing = self.session.read().unwrap().aes_key;
        let (key, encrypted_b64) = {
            use rand::RngCore;
            let key = existing.unwrap_or_else(|| {
                let mut k = [0u8; 32];
                rand::thread_rng().fill_bytes(&mut k);
                k
            });
            let key_hex: String = key.iter().map(|b| format!("{b:02x}")).collect();
            let encrypted = pub_key
                .encrypt(&mut rand::thread_rng(), Pkcs1v15Encrypt, key_hex.as_bytes())
                .context("Failed to RSA-encrypt AES key")?;
            (key, BASE64.encode(encrypted))
        };

        self.send(&commands::SetEncryptionKeyCommand {
            web_enstr: encrypted_b64,
        })
        .await
        .context("Failed to set encryption key")?;

        self.session.write().unwrap().aes_key = Some(key);
        Ok(())
    }

    pub async fn call<C: UbusCommand, R: DeserializeOwned>(&self, command: &C) -> Result<R> {
        let data = self.send(command).await?;
        parse_response(command, data)
    }

    async fn call_with_session<C: UbusCommand, R: DeserializeOwned>(
        &self,
        session: &str,
        command: &C,
    ) -> Result<R> {
        let data = self.send_with_session(session, command).await?;
        parse_response(command, data)
    }

    /// If the router dropped the session, logs in again once and retries.
    pub async fn send<C: UbusCommand>(&self, command: &C) -> Result<Value> {
        let token = if command.authenticated() {
            self.token()
        } else {
            NULL_SESSION.to_string()
        };

        match self.send_with_session(&token, command).await {
            Err(e)
                if command.authenticated()
                    && e.downcast_ref::<UbusError>()
                        .is_some_and(UbusError::is_access_denied) =>
            {
                self.relogin_after_denied(&token).await?;
                self.send_with_session(&self.token(), command).await
            }
            other => other,
        }
    }

    async fn relogin_after_denied(&self, failed_token: &str) -> Result<()> {
        let _guard = self.relogin.lock().await;
        if self.token() != failed_token {
            return Ok(());
        }
        let password = self
            .session
            .read()
            .unwrap()
            .password
            .clone()
            .ok_or_else(|| {
                anyhow!("router session expired and no password is stored; log in first")
            })?;
        log::debug!("router session expired, logging in again");
        Box::pin(self.do_login(&password))
            .await
            .context("re-login after expired session failed")
    }

    async fn send_with_session<C: UbusCommand>(&self, session: &str, command: &C) -> Result<Value> {
        let params = serde_json::to_value(command).context("Failed to serialize command")?;
        let params = if params.is_null() { json!({}) } else { params };

        let id = self.request_id.fetch_add(1, Ordering::Relaxed);
        let request = UbusRequest {
            jsonrpc: "2.0",
            id,
            method: "call",
            params: (session, command.module(), command.method(), params),
        };

        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let response = self
            .http(reqwest::Method::POST, &format!("ubus/?t={ts}"))
            .header(CONTENT_TYPE, "application/json")
            .json(&[&request])
            .send()
            .await
            .context("Failed to send ubus request")?;
        if let Some(token) = response
            .headers()
            .get_all(SET_COOKIE)
            .iter()
            .filter_map(|v| v.to_str().ok())
            .find(|v| v.starts_with("webtoken="))
        {
            let token = token.split(';').next().unwrap_or(token).to_string();
            self.session.write().unwrap().web_token = Some(token);
        }
        let bytes = response
            .bytes()
            .await
            .context("Failed to read ubus response")?;

        // Some UCI values contain invalid UTF-8; don't fail the whole response.
        let text = String::from_utf8_lossy(&bytes);
        let response: Vec<UbusResponse> =
            serde_json::from_str(&text).context("Failed to parse ubus response")?;

        let resp = response
            .into_iter()
            .next()
            .ok_or_else(|| anyhow!("Empty ubus response"))?;

        if let Some(err) = resp.error {
            return Err(UbusError::Rpc {
                code: err.code,
                message: err.message,
                object: command.module().to_string(),
                method: command.method().to_string(),
            }
            .into());
        }

        let result = resp
            .result
            .ok_or_else(|| anyhow!("Missing result in ubus response"))?;
        let arr = result
            .as_array()
            .ok_or_else(|| anyhow!("ubus result is not an array"))?;
        let code = arr
            .first()
            .and_then(Value::as_i64)
            .ok_or_else(|| anyhow!("Missing status code in ubus result"))?;

        if code != 0 {
            return Err(UbusError::Status {
                code,
                object: command.module().to_string(),
                method: command.method().to_string(),
            }
            .into());
        }

        Ok(arr.get(1).cloned().unwrap_or_else(|| json!({})))
    }

    /// Request to a path below the router URL with the headers the web UI sends.
    pub(crate) fn http(&self, method: reqwest::Method, path: &str) -> reqwest::RequestBuilder {
        let builder = self
            .client
            .request(method, format!("{}{path}", self.target))
            .header(REFERER, &self.target);
        match self.session.read().unwrap().web_token.clone() {
            Some(token) => builder.header(COOKIE, token),
            None => builder,
        }
    }

    pub async fn uci_section<R: DeserializeOwned>(&self, config: &str, section: &str) -> Result<R> {
        let resp: commands::UciGetResponse = self
            .call(&commands::UciGetCommand {
                config: config.to_string(),
                section: Some(section.to_string()),
            })
            .await?;
        serde_json::from_value(resp.values)
            .with_context(|| format!("Failed to parse UCI section {config}.{section}"))
    }
}

fn parse_response<C: UbusCommand, R: DeserializeOwned>(command: &C, data: Value) -> Result<R> {
    serde_json::from_value(data).with_context(|| {
        format!(
            "Failed to parse response of {}.{}",
            command.module(),
            command.method()
        )
    })
}

/// Compute the G5TS password hash: `SHA256(SHA256(password).UPPER + salt).UPPER`
pub fn g5ts_password_hash(password: &str, salt: &str) -> String {
    let hash1 = sha256::digest(password.as_bytes()).to_uppercase();
    let concat = format!("{}{}", hash1, salt);
    sha256::digest(concat.as_bytes()).to_uppercase()
}
