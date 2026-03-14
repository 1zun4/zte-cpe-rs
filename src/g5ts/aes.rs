use aes_gcm::aead::Aead;
use aes_gcm::{Aes256Gcm, KeyInit, Nonce};
use anyhow::{anyhow, Context, Result};
use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use rand::RngCore;

/// Decrypt an AES-GCM encrypted base64 string.
///
/// Router format: base64(hex(iv) + hex(tag) + hex(ciphertext)).
pub(crate) fn decrypt_base64(key: &[u8; 32], b64: &str) -> Result<String> {
    let bytes = BASE64.decode(b64).context("Base64 decode failed")?;
    if bytes.len() < 12 + 16 {
        anyhow::bail!("Encrypted payload too short")
    }

    let iv = &bytes[..12];
    let tag = &bytes[12..28];
    let ct = &bytes[28..];

    let mut combined = Vec::with_capacity(ct.len() + tag.len());
    combined.extend_from_slice(ct);
    combined.extend_from_slice(tag);

    let cipher = Aes256Gcm::new_from_slice(key)
        .map_err(|e| anyhow!("Failed to create AES cipher: {}", e))?;
    let nonce = Nonce::from_slice(iv);
    let decrypted = cipher
        .decrypt(nonce, combined.as_ref())
        .map_err(|e| anyhow!("AES-GCM decrypt failed: {}", e))?;

    Ok(String::from_utf8(decrypted).map_err(|e| anyhow!("UTF-8 decode failed: {}", e))?)
}

/// Encrypt plaintext using AES-256-GCM and return router-compatible base64.
pub(crate) fn encrypt_base64(key: &[u8; 32], plaintext: &str) -> Result<String> {
    let cipher = Aes256Gcm::new_from_slice(key)
        .map_err(|e| anyhow!("Failed to create AES cipher: {}", e))?;

    let mut iv = [0u8; 12];
    rand::thread_rng().fill_bytes(&mut iv);
    let nonce = Nonce::from_slice(&iv);

    let ciphertext = cipher
        .encrypt(nonce, plaintext.as_bytes())
        .map_err(|e| anyhow!("AES-GCM encryption failed: {}", e))?;

    // AES-GCM appends tag to ciphertext
    let ct_len = ciphertext.len() - 16;
    let tag = &ciphertext[ct_len..];
    let ct = &ciphertext[..ct_len];

    let iv_hex: String = iv.iter().map(|b| format!("{:02x}", b)).collect();
    let tag_hex: String = tag.iter().map(|b| format!("{:02x}", b)).collect();
    let ct_hex: String = ct.iter().map(|b| format!("{:02x}", b)).collect();

    // Convert hex string to bytes for base64
    let combined_hex = format!("{}{}{}", iv_hex, tag_hex, ct_hex);
    let combined_bytes: Vec<u8> = (0..combined_hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&combined_hex[i..i + 2], 16).unwrap())
        .collect();

    Ok(BASE64.encode(&combined_bytes))
}
