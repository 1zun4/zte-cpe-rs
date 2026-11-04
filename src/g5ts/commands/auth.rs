use serde::{Deserialize, Serialize};

/// Returns the salt and remaining attempts.
#[derive(Serialize, Default)]
pub struct LoginInfoCommand {}

ubus_command!(LoginInfoCommand => "zwrt_web", "web_login_info", unauthenticated);

/// `password` is pre-hashed.
#[derive(Serialize)]
pub struct LoginCommand {
    pub password: String,
}

ubus_command!(LoginCommand => "zwrt_web", "web_login", unauthenticated);

#[derive(Serialize, Default)]
pub struct LogoutCommand {}

ubus_command!(LogoutCommand => "zwrt_web", "web_logout");

/// RSA public key for the AES key exchange.
#[derive(Serialize, Default)]
pub struct GetCertificateCommand {}

ubus_command!(GetCertificateCommand => "zwrt_web", "web_crt_get");

/// `web_enstr` is the RSA encrypted AES key.
#[derive(Serialize)]
pub struct SetEncryptionKeyCommand {
    pub web_enstr: String,
}

ubus_command!(SetEncryptionKeyCommand => "zwrt_web", "web_http_enstr_set");

/// Response of [`GetCertificateCommand`]: PEM public key in `result`.
#[derive(Deserialize, Debug, Clone)]
pub struct CertificateResponse {
    pub result: String,
}
