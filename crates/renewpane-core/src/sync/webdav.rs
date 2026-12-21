use std::io::Read;
use std::net::IpAddr;
use std::time::Duration;

use reqwest::header::{ETAG, IF_MATCH, IF_NONE_MATCH};
use reqwest::StatusCode;
use url::Url;

use crate::crypto::{CryptoError, RecoveryMnemonic};
use crate::domain::ids::IsoTimestamp;

use super::merge::{merge_vault_snapshots, VaultMergeOutcome};
use super::payload::{
    open_vault_payload, seal_vault_payload, VaultPayload, VAULT_PAYLOAD_SCHEMA_VERSION,
};
use super::wifi::is_rfc1918_ipv4;
use super::SyncError;

pub const WEBDAV_VAULT_FILENAME: &str = "renewpane.vault.renewpane";
pub const MAX_WEBDAV_BYTES: usize = 5 * 1024 * 1024; // 5 MiB cap

/// Validates a WebDAV folder URL strictly:
/// - Blocked 100% when `strict_offline` is true.
/// - Rejects embedded credentials (`user:pass@host`).
/// - Rejects control characters and non-HTTP(S) schemes.
/// - Rejects link-local `169.254.0.0/16` (cloud metadata SSRF) and `0.0.0.0`.
/// - Allows `https://` to any non-link-local host.
/// - Allows `http://` ONLY for `localhost`, `127.0.0.1`, `[::1]`, or RFC1918 private LAN IPs.
pub fn validate_webdav_url(raw: &str, strict_offline: bool) -> Result<String, SyncError> {
    if strict_offline {
        return Err(SyncError::OfflineBlocked);
    }
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.chars().any(|c| c.is_control()) {
        return Err(SyncError::InvalidWebDavUrl(
            "Enter a valid WebDAV folder URL.".to_string(),
        ));
    }
    let parsed = Url::parse(trimmed)
        .map_err(|_| SyncError::InvalidWebDavUrl("Enter a valid WebDAV folder URL.".to_string()))?;

    let scheme = parsed.scheme();
    if scheme != "https" && scheme != "http" {
        return Err(SyncError::InvalidWebDavUrl(
            "WebDAV URL must start with https:// (or http:// on your home Wi-Fi).".to_string(),
        ));
    }

    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(SyncError::InvalidWebDavUrl(
            "Do not put your username or password inside the URL.".to_string(),
        ));
    }

    let Some(host_str) = parsed.host_str() else {
        return Err(SyncError::InvalidWebDavUrl(
            "WebDAV URL must include a server address.".to_string(),
        ));
    };

    let host_unbracketed = host_str.trim_start_matches('[').trim_end_matches(']');
    let parsed_ip = host_unbracketed.parse::<IpAddr>().ok();

    if let Some(ip) = parsed_ip {
        match ip {
            IpAddr::V4(v4) => {
                let oct = v4.octets();
                if oct[0] == 169 && oct[1] == 254 {
                    return Err(SyncError::InvalidWebDavUrl(
                        "Link-local addresses (169.254.x.x) are not allowed.".to_string(),
                    ));
                }
                if v4.is_unspecified() {
                    return Err(SyncError::InvalidWebDavUrl(
                        "Invalid server IP address.".to_string(),
                    ));
                }
                if scheme == "http" && !(v4.is_loopback() || is_rfc1918_ipv4(v4)) {
                    return Err(SyncError::InvalidWebDavUrl(
                        "Use https:// for internet servers. http:// is only allowed on your home LAN."
                            .to_string(),
                    ));
                }
            }
            IpAddr::V6(v6) => {
                let seg0 = v6.segments()[0];
                if (seg0 & 0xffc0) == 0xfe80 || v6.is_unspecified() {
                    return Err(SyncError::InvalidWebDavUrl(
                        "Link-local IPv6 addresses are not allowed.".to_string(),
                    ));
                }
                if scheme == "http" && !v6.is_loopback() {
                    return Err(SyncError::InvalidWebDavUrl(
                        "Use https:// for internet servers. http:// is only allowed on localhost."
                            .to_string(),
                    ));
                }
            }
        }
    } else if scheme == "http" && !host_str.eq_ignore_ascii_case("localhost") {
        return Err(SyncError::InvalidWebDavUrl(
            "Use https:// for internet servers. http:// is only allowed on localhost or home LAN IPs."
                .to_string(),
        ));
    }

    let mut normalized = parsed.to_string();
    while normalized.ends_with('/') {
        normalized.pop();
    }
    Ok(normalized)
}

fn vault_object_url(normalized_base: &str) -> String {
    if normalized_base.ends_with(WEBDAV_VAULT_FILENAME) {
        normalized_base.to_string()
    } else {
        format!("{normalized_base}/{WEBDAV_VAULT_FILENAME}")
    }
}

/// Performs an optimistic E2E-encrypted WebDAV sync (`GET` -> decrypt -> merge -> `PUT` with ETag).
/// Retries once automatically on `412 Precondition Failed`.
pub async fn sync_webdav(
    base_url: &str,
    username: &str,
    password: &str,
    mnemonic: &RecoveryMnemonic,
    strict_offline: bool,
    local_payload: &VaultPayload,
) -> Result<(VaultPayload, VaultMergeOutcome), SyncError> {
    let normalized = validate_webdav_url(base_url, strict_offline)?;
    let target_url = vault_object_url(&normalized);

    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(30))
        .redirect(reqwest::redirect::Policy::none())
        .user_agent(format!("Renewpane/{}", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| SyncError::ProtocolError(format!("HTTP client init failed: {e}")))?;

    for attempt in 0..2 {
        let mut get_req = client.get(&target_url);
        if !username.is_empty() || !password.is_empty() {
            get_req = get_req.basic_auth(username, Some(password));
        }

        let mut resp = get_req
            .send()
            .await
            .map_err(|e| SyncError::ProtocolError(format!("Could not reach WebDAV server: {e}")))?;

        let (remote_payload, etag) = match resp.status() {
            StatusCode::NOT_FOUND => (None, None),
            s if s.is_success() => {
                if let Some(len) = resp.content_length() {
                    if len as usize > MAX_WEBDAV_BYTES {
                        return Err(SyncError::Crypto(CryptoError::InvalidSize));
                    }
                }
                let etag_val = resp
                    .headers()
                    .get(ETAG)
                    .and_then(|v| v.to_str().ok())
                    .map(ToString::to_string);
                let mut bytes = Vec::new();
                while let Some(chunk) = resp
                    .chunk()
                    .await
                    .map_err(|e| SyncError::ProtocolError(format!("WebDAV read error: {e}")))?
                {
                    if bytes.len().saturating_add(chunk.len()) > MAX_WEBDAV_BYTES {
                        return Err(SyncError::Crypto(CryptoError::InvalidSize));
                    }
                    bytes.extend_from_slice(&chunk);
                }
                let opened = open_vault_payload(&bytes, mnemonic)?;
                (Some(opened), etag_val)
            }
            StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => {
                return Err(SyncError::AuthenticationFailed);
            }
            other => {
                return Err(SyncError::ProtocolError(format!(
                    "WebDAV server returned HTTP {other}."
                )));
            }
        };

        let (merged_payload, outcome) = match &remote_payload {
            None => (
                local_payload.clone(),
                VaultMergeOutcome {
                    merged_subscriptions: local_payload.subscriptions.clone(),
                    merged_settings: local_payload.settings.clone(),
                    added: 0,
                    updated: 0,
                    deleted: 0,
                    local_changed: false,
                    remote_changed: true,
                },
            ),
            Some(remote) => {
                let o = merge_vault_snapshots(local_payload, remote);
                let now = IsoTimestamp::now();
                let merged = VaultPayload {
                    schema_version: VAULT_PAYLOAD_SCHEMA_VERSION,
                    app: "renewpane".to_string(),
                    exported_at: now,
                    exported_at_ms: now.as_utc().timestamp_millis(),
                    device_id: local_payload.device_id.clone(),
                    settings: o.merged_settings.clone(),
                    subscriptions: o.merged_subscriptions.clone(),
                };
                (merged, o)
            }
        };

        if !outcome.remote_changed && remote_payload.is_some() {
            return Ok((merged_payload, outcome));
        }

        let sealed = seal_vault_payload(&merged_payload, mnemonic)?;
        let mut put_req = client
            .put(&target_url)
            .header(reqwest::header::CONTENT_TYPE, "application/octet-stream")
            .body(sealed);
        if !username.is_empty() || !password.is_empty() {
            put_req = put_req.basic_auth(username, Some(password));
        }
        if let Some(tag) = etag {
            put_req = put_req.header(IF_MATCH, tag);
        } else if remote_payload.is_none() {
            put_req = put_req.header(IF_NONE_MATCH, "*");
        }

        let put_resp = put_req
            .send()
            .await
            .map_err(|e| SyncError::ProtocolError(format!("WebDAV upload failed: {e}")))?;

        match put_resp.status() {
            s if s.is_success() => return Ok((merged_payload, outcome)),
            StatusCode::PRECONDITION_FAILED if attempt == 0 => continue,
            StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => {
                return Err(SyncError::AuthenticationFailed);
            }
            other => {
                return Err(SyncError::ProtocolError(format!(
                    "WebDAV upload returned HTTP {other}."
                )));
            }
        }
    }

    Err(SyncError::ProtocolError(
        "Another device updated the vault twice in a row. Please try again.".to_string(),
    ))
}

/// Blocking WebDAV sync helper for synchronous FFI boundaries (call from Dart `Isolate.run`).
pub fn sync_webdav_blocking(
    base_url: &str,
    username: &str,
    password: &str,
    mnemonic: &RecoveryMnemonic,
    strict_offline: bool,
    local_payload: &VaultPayload,
) -> Result<(VaultPayload, VaultMergeOutcome), SyncError> {
    let normalized = validate_webdav_url(base_url, strict_offline)?;
    let target_url = vault_object_url(&normalized);

    let client = reqwest::blocking::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(30))
        .redirect(reqwest::redirect::Policy::none())
        .user_agent(format!("Renewpane/{}", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| SyncError::ProtocolError(format!("HTTP client init failed: {e}")))?;

    for attempt in 0..2 {
        let mut get_req = client.get(&target_url);
        if !username.is_empty() || !password.is_empty() {
            get_req = get_req.basic_auth(username, Some(password));
        }

        let resp = get_req
            .send()
            .map_err(|e| SyncError::ProtocolError(format!("Could not reach WebDAV server: {e}")))?;

        let (remote_payload, etag) = match resp.status() {
            StatusCode::NOT_FOUND => (None, None),
            s if s.is_success() => {
                if let Some(len) = resp.content_length() {
                    if len as usize > MAX_WEBDAV_BYTES {
                        return Err(SyncError::Crypto(CryptoError::InvalidSize));
                    }
                }
                let etag_val = resp
                    .headers()
                    .get(ETAG)
                    .and_then(|v| v.to_str().ok())
                    .map(ToString::to_string);
                let mut bytes = Vec::new();
                std::io::Read::take(resp, MAX_WEBDAV_BYTES as u64 + 1)
                    .read_to_end(&mut bytes)
                    .map_err(|e| SyncError::ProtocolError(format!("WebDAV read error: {e}")))?;
                if bytes.len() > MAX_WEBDAV_BYTES {
                    return Err(SyncError::Crypto(CryptoError::InvalidSize));
                }
                let opened = open_vault_payload(&bytes, mnemonic)?;
                (Some(opened), etag_val)
            }
            StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => {
                return Err(SyncError::AuthenticationFailed);
            }
            other => {
                return Err(SyncError::ProtocolError(format!(
                    "WebDAV server returned HTTP {other}."
                )));
            }
        };

        let (merged_payload, outcome) = match &remote_payload {
            None => (
                local_payload.clone(),
                VaultMergeOutcome {
                    merged_subscriptions: local_payload.subscriptions.clone(),
                    merged_settings: local_payload.settings.clone(),
                    added: 0,
                    updated: 0,
                    deleted: 0,
                    local_changed: false,
                    remote_changed: true,
                },
            ),
            Some(remote) => {
                let o = merge_vault_snapshots(local_payload, remote);
                let now = IsoTimestamp::now();
                let merged = VaultPayload {
                    schema_version: VAULT_PAYLOAD_SCHEMA_VERSION,
                    app: "renewpane".to_string(),
                    exported_at: now,
                    exported_at_ms: now.as_utc().timestamp_millis(),
                    device_id: local_payload.device_id.clone(),
                    settings: o.merged_settings.clone(),
                    subscriptions: o.merged_subscriptions.clone(),
                };
                (merged, o)
            }
        };

        if !outcome.remote_changed && remote_payload.is_some() {
            return Ok((merged_payload, outcome));
        }

        let sealed = seal_vault_payload(&merged_payload, mnemonic)?;
        let mut put_req = client
            .put(&target_url)
            .header(reqwest::header::CONTENT_TYPE, "application/octet-stream")
            .body(sealed);
        if !username.is_empty() || !password.is_empty() {
            put_req = put_req.basic_auth(username, Some(password));
        }
        if let Some(tag) = etag {
            put_req = put_req.header(IF_MATCH, tag);
        } else if remote_payload.is_none() {
            put_req = put_req.header(IF_NONE_MATCH, "*");
        }

        let put_resp = put_req
            .send()
            .map_err(|e| SyncError::ProtocolError(format!("WebDAV upload failed: {e}")))?;

        match put_resp.status() {
            s if s.is_success() => return Ok((merged_payload, outcome)),
            StatusCode::PRECONDITION_FAILED if attempt == 0 => continue,
            StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => {
                return Err(SyncError::AuthenticationFailed);
            }
            other => {
                return Err(SyncError::ProtocolError(format!(
                    "WebDAV upload returned HTTP {other}."
                )));
            }
        }
    }

    Err(SyncError::ProtocolError(
        "Another device updated the vault twice in a row. Please try again.".to_string(),
    ))
}
