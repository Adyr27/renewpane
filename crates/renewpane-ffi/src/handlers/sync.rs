use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use renewpane_core::crypto::{parse_recovery_mnemonic, MAX_VAULT_BYTES};
use renewpane_core::domain::ids::IsoTimestamp;
use renewpane_core::sync::folder::merge_vault_bytes;
use renewpane_core::sync::payload::build_vault_payload_from_repo;
use renewpane_core::sync::webdav::{sync_webdav_blocking, validate_webdav_url};
use renewpane_core::sync::wifi::{
    join_wifi_sync, start_wifi_host, WifiHostHandle, WifiHostState, DEFAULT_HOST_TIMEOUT_SECS,
};
use serde::Deserialize;
use serde_json::{json, Value};
use zeroize::Zeroizing;

use crate::engine::with_engine;
use crate::error::FfiError;

static WIFI_HOSTS: OnceLock<Mutex<HashMap<String, WifiHostHandle>>> = OnceLock::new();

fn wifi_hosts() -> &'static Mutex<HashMap<String, WifiHostHandle>> {
    WIFI_HOSTS.get_or_init(|| Mutex::new(HashMap::new()))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StartHostReq {
    #[serde(default = "default_timeout")]
    timeout_secs: u64,
}

fn default_timeout() -> u64 {
    DEFAULT_HOST_TIMEOUT_SECS
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SessionIdReq {
    session_id: String,
}

#[derive(Debug, Deserialize)]
struct JoinReq {
    uri: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FolderMergeReq {
    remote_bytes_base64: Option<String>,
    #[serde(deserialize_with = "crate::handlers::crypto::deserialize_zeroizing_string")]
    mnemonic: Zeroizing<String>,
}

#[derive(Debug, Deserialize)]
struct WebDavValidateReq {
    url: String,
}

#[derive(Deserialize)]
struct WebDavSyncReq {
    url: String,
    #[serde(default)]
    username: String,
    #[serde(
        default,
        deserialize_with = "crate::handlers::crypto::deserialize_zeroizing_string_default"
    )]
    password: Zeroizing<String>,
    #[serde(deserialize_with = "crate::handlers::crypto::deserialize_zeroizing_string")]
    mnemonic: Zeroizing<String>,
}

pub fn wifi_start_host(req_json: &str) -> Result<Value, FfiError> {
    let req: StartHostReq = serde_json::from_str(req_json)?;
    let (info, handle) = with_engine(|engine| {
        let now = IsoTimestamp::now();
        let local_payload = build_vault_payload_from_repo(&engine.repo, &engine.settings, now)?;
        let res = start_wifi_host(
            engine.settings.strict_offline,
            local_payload,
            req.timeout_secs,
        )?;
        Ok(res)
    })?;

    let mut map = wifi_hosts().lock().unwrap_or_else(|p| p.into_inner());
    // Stop any lingering old host session so at most one ephemeral port exists
    for (_, mut old) in map.drain() {
        old.stop();
    }
    let session_id = info.session_id.clone();
    map.insert(session_id.clone(), handle);

    Ok(json!({
        "sessionId": session_id,
        "uri": info.uri,
        "qrSvg": info.qr_svg,
        "hostIp": info.host_ip.to_string(),
        "port": info.port,
        "expiresAtMs": info.expires_at_ms,
    }))
}

pub fn wifi_poll_host(req_json: &str) -> Result<Value, FfiError> {
    let req: SessionIdReq = serde_json::from_str(req_json)?;
    let (state, merged_opt) = {
        let map = wifi_hosts().lock().unwrap_or_else(|p| p.into_inner());
        let Some(handle) = map.get(req.session_id.trim()) else {
            return Ok(json!({
                "state": "expired",
                "added": 0,
                "updated": 0,
                "deleted": 0,
                "error": null,
            }));
        };
        let status = handle.poll();
        let merged = if matches!(status.state, WifiHostState::Completed { .. }) {
            handle.take_merged_payload()
        } else {
            None
        };
        (status.state, merged)
    };

    if let Some(merged_payload) = merged_opt {
        with_engine(|engine| {
            let now = IsoTimestamp::now();
            let mut next_settings = merged_payload.settings.apply_onto_local(&engine.settings);
            next_settings.last_sync_at_ms = Some(now.as_utc().timestamp_millis());
            let records: Vec<_> = merged_payload
                .subscriptions
                .iter()
                .map(|r| {
                    (
                        r.subscription.clone(),
                        r.updated_at_ms,
                        r.deleted_at_ms,
                        r.sync_device_id.clone(),
                    )
                })
                .collect();
            engine.repo.apply_vault_merge_tx(&records, &next_settings)?;
            engine.settings = next_settings;
            Ok(())
        })?;
    }

    let payload = match state {
        WifiHostState::Waiting => json!({
            "state": "waiting",
            "added": 0,
            "updated": 0,
            "deleted": 0,
            "error": null,
        }),
        WifiHostState::Syncing => json!({
            "state": "syncing",
            "added": 0,
            "updated": 0,
            "deleted": 0,
            "error": null,
        }),
        WifiHostState::Completed {
            added,
            updated,
            deleted,
        } => {
            let mut map = wifi_hosts().lock().unwrap_or_else(|p| p.into_inner());
            map.remove(req.session_id.trim());
            json!({
                "state": "completed",
                "added": added,
                "updated": updated,
                "deleted": deleted,
                "error": null,
            })
        }
        WifiHostState::Expired => {
            let mut map = wifi_hosts().lock().unwrap_or_else(|p| p.into_inner());
            map.remove(req.session_id.trim());
            json!({
                "state": "expired",
                "added": 0,
                "updated": 0,
                "deleted": 0,
                "error": null,
            })
        }
        WifiHostState::Failed(msg) => {
            let mut map = wifi_hosts().lock().unwrap_or_else(|p| p.into_inner());
            map.remove(req.session_id.trim());
            json!({
                "state": "failed",
                "added": 0,
                "updated": 0,
                "deleted": 0,
                "error": msg,
            })
        }
    };
    Ok(payload)
}

pub fn wifi_stop_host(req_json: &str) -> Result<Value, FfiError> {
    let req: SessionIdReq = serde_json::from_str(req_json)?;
    let mut map = wifi_hosts().lock().unwrap_or_else(|p| p.into_inner());
    if let Some(mut handle) = map.remove(req.session_id.trim()) {
        handle.stop();
    }
    Ok(json!({ "stopped": true }))
}

pub fn wifi_join(req_json: &str) -> Result<Value, FfiError> {
    let req: JoinReq = serde_json::from_str(req_json)?;
    with_engine(|engine| {
        let now = IsoTimestamp::now();
        let local_payload = build_vault_payload_from_repo(&engine.repo, &engine.settings, now)?;
        let (merged_payload, outcome) =
            join_wifi_sync(engine.settings.strict_offline, &req.uri, &local_payload)?;

        let mut next_settings = outcome.merged_settings.apply_onto_local(&engine.settings);
        next_settings.last_sync_at_ms = Some(now.as_utc().timestamp_millis());
        let records: Vec<_> = merged_payload
            .subscriptions
            .iter()
            .map(|r| {
                (
                    r.subscription.clone(),
                    r.updated_at_ms,
                    r.deleted_at_ms,
                    r.sync_device_id.clone(),
                )
            })
            .collect();
        engine.repo.apply_vault_merge_tx(&records, &next_settings)?;
        engine.settings = next_settings;

        let active_total = merged_payload
            .subscriptions
            .iter()
            .filter(|r| !r.is_deleted())
            .count();

        Ok(json!({
            "added": outcome.added,
            "updated": outcome.updated,
            "deleted": outcome.deleted,
            "total": active_total,
        }))
    })
}

pub fn folder_merge_bytes(req_json: &str) -> Result<Value, FfiError> {
    let req: FolderMergeReq = serde_json::from_str(req_json)?;
    let mnemonic = parse_recovery_mnemonic(&req.mnemonic)?;

    let remote_bytes: Option<Zeroizing<Vec<u8>>> = match req
        .remote_bytes_base64
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(b64) => {
            if b64.len() > (MAX_VAULT_BYTES * 4) / 3 + 16 {
                return Err(FfiError::too_large());
            }
            let decoded = Zeroizing::new(
                STANDARD
                    .decode(b64)
                    .map_err(|_| FfiError::invalid("Could not decode vault bytes."))?,
            );
            if decoded.len() > MAX_VAULT_BYTES {
                return Err(FfiError::too_large());
            }
            Some(decoded)
        }
        None => None,
    };

    with_engine(|engine| {
        let now = IsoTimestamp::now();
        let local_payload = build_vault_payload_from_repo(&engine.repo, &engine.settings, now)?;
        let (merged_bytes, outcome, should_write) = merge_vault_bytes(
            remote_bytes.as_deref().map(|v| v.as_slice()),
            &mnemonic,
            &local_payload,
        )?;

        let mut next_settings = outcome.merged_settings.apply_onto_local(&engine.settings);
        next_settings.last_sync_at_ms = Some(now.as_utc().timestamp_millis());
        let records: Vec<_> = outcome
            .merged_subscriptions
            .iter()
            .map(|r| {
                (
                    r.subscription.clone(),
                    r.updated_at_ms,
                    r.deleted_at_ms,
                    r.sync_device_id.clone(),
                )
            })
            .collect();
        engine.repo.apply_vault_merge_tx(&records, &next_settings)?;
        engine.settings = next_settings;

        Ok(json!({
            "mergedBytesBase64": STANDARD.encode(&merged_bytes),
            "added": outcome.added,
            "updated": outcome.updated,
            "deleted": outcome.deleted,
            "changed": should_write || outcome.local_changed,
        }))
    })
}

pub fn webdav_validate_url(req_json: &str) -> Result<Value, FfiError> {
    let req: WebDavValidateReq = serde_json::from_str(req_json)?;
    with_engine(
        |engine| match validate_webdav_url(&req.url, engine.settings.strict_offline) {
            Ok(normalized) => Ok(json!({
                "allowed": true,
                "normalizedUrl": normalized,
                "reason": null,
            })),
            Err(err) => Ok(json!({
                "allowed": false,
                "normalizedUrl": null,
                "reason": err.to_string(),
            })),
        },
    )
}

pub fn webdav_sync_now(req_json: &str) -> Result<Value, FfiError> {
    let req: WebDavSyncReq = serde_json::from_str(req_json)?;
    let mnemonic = parse_recovery_mnemonic(&req.mnemonic)?;
    let password = req.password;

    with_engine(|engine| {
        let now = IsoTimestamp::now();
        let synced_at_ms = now.as_utc().timestamp_millis();
        let local_payload = build_vault_payload_from_repo(&engine.repo, &engine.settings, now)?;
        let (merged_payload, outcome) = sync_webdav_blocking(
            &req.url,
            &req.username,
            &password,
            &mnemonic,
            engine.settings.strict_offline,
            &local_payload,
        )?;

        let mut next_settings = outcome.merged_settings.apply_onto_local(&engine.settings);
        next_settings.last_sync_at_ms = Some(synced_at_ms);
        let records: Vec<_> = merged_payload
            .subscriptions
            .iter()
            .map(|r| {
                (
                    r.subscription.clone(),
                    r.updated_at_ms,
                    r.deleted_at_ms,
                    r.sync_device_id.clone(),
                )
            })
            .collect();
        engine.repo.apply_vault_merge_tx(&records, &next_settings)?;
        engine.settings = next_settings;

        let active_total = merged_payload
            .subscriptions
            .iter()
            .filter(|r| !r.is_deleted())
            .count();

        Ok(json!({
            "added": outcome.added,
            "updated": outcome.updated,
            "deleted": outcome.deleted,
            "total": active_total,
            "syncedAtMs": synced_at_ms,
        }))
    })
}
