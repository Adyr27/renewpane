use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::Path;

use rand::rngs::OsRng;
use rand::RngCore;

use crate::crypto::{CryptoError, RecoveryMnemonic, MAX_VAULT_BYTES};
use crate::domain::ids::IsoTimestamp;
use crate::domain::settings::UserSettings;
use crate::storage::sqlite_repo::SqliteRepo;

use super::merge::{merge_vault_snapshots, VaultMergeOutcome};
use super::payload::{
    build_vault_payload_from_repo, open_vault_payload, seal_vault_payload, VaultPayload,
    VAULT_PAYLOAD_SCHEMA_VERSION,
};
use super::SyncError;

pub const VAULT_FILE_NAME: &str = "renewpane.vault.renewpane";

/// Pure-bytes merge API for Android SAF (`sync.folder.mergeBytes`) and unit tests.
/// Returns `(merged_encrypted_vault_bytes, outcome, should_write_remote)`.
pub fn merge_vault_bytes(
    remote_bytes: Option<&[u8]>,
    mnemonic: &RecoveryMnemonic,
    local_payload: &VaultPayload,
) -> Result<(Vec<u8>, VaultMergeOutcome, bool), SyncError> {
    match remote_bytes {
        None => {
            let sealed = seal_vault_payload(local_payload, mnemonic)?;
            let outcome = VaultMergeOutcome {
                merged_subscriptions: local_payload.subscriptions.clone(),
                merged_settings: local_payload.settings.clone(),
                added: 0,
                updated: 0,
                deleted: 0,
                local_changed: false,
                remote_changed: true,
            };
            Ok((sealed, outcome, true))
        }
        Some(bytes) => {
            if bytes.len() > MAX_VAULT_BYTES {
                return Err(SyncError::Crypto(CryptoError::InvalidSize));
            }
            let remote = open_vault_payload(bytes, mnemonic)?;
            let outcome = merge_vault_snapshots(local_payload, &remote);
            let now = IsoTimestamp::now();
            let merged_payload = VaultPayload {
                schema_version: VAULT_PAYLOAD_SCHEMA_VERSION,
                app: "renewpane".to_string(),
                exported_at: now,
                exported_at_ms: now.as_utc().timestamp_millis(),
                device_id: local_payload.device_id.clone(),
                settings: outcome.merged_settings.clone(),
                subscriptions: outcome.merged_subscriptions.clone(),
            };
            let should_write = outcome.remote_changed;
            let sealed = seal_vault_payload(&merged_payload, mnemonic)?;
            Ok((sealed, outcome, should_write))
        }
    }
}

/// Syncs the local SQLite repo with `<folder>/renewpane.vault.renewpane` using atomic tmp+fsync+rename.
pub fn sync_vault_file(
    folder_path: &Path,
    mnemonic: &RecoveryMnemonic,
    repo: &mut SqliteRepo,
    settings: &mut UserSettings,
    now: IsoTimestamp,
) -> Result<VaultMergeOutcome, SyncError> {
    if !folder_path.is_dir() {
        return Err(SyncError::InvalidPayload(
            "Selected sync folder does not exist.".to_string(),
        ));
    }

    let target = folder_path.join(VAULT_FILE_NAME);
    let remote_bytes = if target.exists() {
        let meta = fs::metadata(&target)?;
        if meta.len() as usize > MAX_VAULT_BYTES {
            return Err(SyncError::Crypto(CryptoError::InvalidSize));
        }
        let mut buf = Vec::with_capacity((meta.len() as usize).min(MAX_VAULT_BYTES));
        let file = File::open(&target)?;
        file.take((MAX_VAULT_BYTES as u64) + 1)
            .read_to_end(&mut buf)?;
        if buf.len() > MAX_VAULT_BYTES {
            return Err(SyncError::Crypto(CryptoError::InvalidSize));
        }
        Some(buf)
    } else {
        None
    };

    let local_payload = build_vault_payload_from_repo(repo, settings, now)?;
    let (sealed, outcome, should_write) =
        merge_vault_bytes(remote_bytes.as_deref(), mnemonic, &local_payload)?;

    let mut next_settings = outcome.merged_settings.apply_onto_local(settings);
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
    repo.apply_vault_merge_tx(&records, &next_settings)?;
    *settings = next_settings;

    if should_write {
        let mut suffix = [0u8; 8];
        OsRng.fill_bytes(&mut suffix);
        let hex: String = suffix.iter().map(|b| format!("{b:02x}")).collect();
        let tmp_path = folder_path.join(format!(".renewpane.vault.{hex}.tmp"));
        let mut tmp_file = File::create(&tmp_path)?;
        tmp_file.write_all(&sealed)?;
        tmp_file.sync_all()?;
        drop(tmp_file);
        fs::rename(&tmp_path, &target)?;
    }

    Ok(outcome)
}
