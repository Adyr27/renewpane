use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::domain::ids::IsoTimestamp;
use crate::domain::merge::{merge_subscriptions, merge_user_settings};
use crate::domain::samples::is_sample_bill;
use crate::domain::settings::SyncedUserSettings;
use crate::domain::subscription::Subscription;
use crate::storage::legacy_migration::LEGACY_BACKUP_APP_ID;

pub const CURRENT_BACKUP_SCHEMA_VERSION: u32 = 2;
pub const MAX_BACKUP_SUBSCRIPTIONS: usize = 1000;
pub const MAX_BACKUP_FILE_BYTES: u64 = 10 * 1024 * 1024;
pub const MAX_SUBSCRIPTION_NOTES_LEN: usize = 500;
pub const MAX_CANCEL_STEPS_HINT_LEN: usize = 300;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupEnvelope {
    pub schema_version: u32,
    pub app: String,
    pub exported_at: IsoTimestamp,
    pub settings: SyncedUserSettings,
    pub subscriptions: Vec<Subscription>,
}

#[derive(Debug, Error)]
pub enum BackupError {
    #[error("invalid JSON: {0}")]
    InvalidJson(#[from] serde_json::Error),
    #[error("unsupported schemaVersion: {0} (expected 1 or 2)")]
    UnsupportedSchemaVersion(u32),
    #[error("invalid app identifier: {0} (expected \"renewpane\")")]
    InvalidApp(String),
    #[error("too many subscriptions: {0} (max {MAX_BACKUP_SUBSCRIPTIONS})")]
    TooManySubscriptions(usize),
    #[error("backup file too large: {size} bytes (max {max} bytes)")]
    FileTooLarge { size: usize, max: u64 },
    #[error("subscription {id} has invalid name length")]
    InvalidSubscriptionName { id: String },
    #[error("subscription {id} notes exceed {MAX_SUBSCRIPTION_NOTES_LEN} characters")]
    InvalidSubscriptionNotes { id: String },
    #[error("subscription {id} cancelStepsHint exceeds {MAX_CANCEL_STEPS_HINT_LEN} characters")]
    InvalidCancelStepsHint { id: String },
    #[error("subscription {id} has invalid billing cycle: {reason}")]
    InvalidBillingCycle { id: String, reason: &'static str },
    #[error("hoursOfWork cannot be enabled without a positive hourlyRateMinor")]
    InvalidHoursOfWorkConfig,
}

pub fn export_backup_json(
    settings: &SyncedUserSettings,
    subscriptions: &[Subscription],
    exported_at: IsoTimestamp,
) -> Result<String, BackupError> {
    let non_sample: Vec<Subscription> = subscriptions
        .iter()
        .filter(|sub| !is_sample_bill(&sub.id))
        .cloned()
        .collect();
    if non_sample.len() > MAX_BACKUP_SUBSCRIPTIONS {
        return Err(BackupError::TooManySubscriptions(non_sample.len()));
    }
    let envelope = BackupEnvelope {
        schema_version: CURRENT_BACKUP_SCHEMA_VERSION,
        app: "renewpane".to_string(),
        exported_at,
        settings: settings.clone(),
        subscriptions: non_sample,
    };
    Ok(serde_json::to_string_pretty(&envelope)?)
}

pub fn parse_backup_json(raw_json: &str) -> Result<BackupEnvelope, BackupError> {
    if raw_json.len() as u64 > MAX_BACKUP_FILE_BYTES {
        return Err(BackupError::FileTooLarge {
            size: raw_json.len(),
            max: MAX_BACKUP_FILE_BYTES,
        });
    }
    let envelope: BackupEnvelope = serde_json::from_str(raw_json)?;
    if !matches!(envelope.schema_version, 1 | 2) {
        return Err(BackupError::UnsupportedSchemaVersion(
            envelope.schema_version,
        ));
    }
    if envelope.app != "renewpane" && envelope.app != LEGACY_BACKUP_APP_ID {
        return Err(BackupError::InvalidApp(envelope.app));
    }
    if envelope.settings.hours_of_work.enabled
        && envelope.settings.hours_of_work.hourly_rate_minor.is_none()
    {
        return Err(BackupError::InvalidHoursOfWorkConfig);
    }
    if envelope.subscriptions.len() > MAX_BACKUP_SUBSCRIPTIONS {
        return Err(BackupError::TooManySubscriptions(
            envelope.subscriptions.len(),
        ));
    }
    for sub in &envelope.subscriptions {
        let trimmed = sub.name.trim();
        if trimmed.is_empty() || trimmed.len() > 80 {
            return Err(BackupError::InvalidSubscriptionName {
                id: sub.id.to_string(),
            });
        }
        if sub.notes.len() > MAX_SUBSCRIPTION_NOTES_LEN {
            return Err(BackupError::InvalidSubscriptionNotes {
                id: sub.id.to_string(),
            });
        }
        if sub
            .cancel_steps_hint
            .as_deref()
            .is_some_and(|s| s.len() > MAX_CANCEL_STEPS_HINT_LEN)
        {
            return Err(BackupError::InvalidCancelStepsHint {
                id: sub.id.to_string(),
            });
        }
        if let Err(err) = sub.cycle.validate() {
            let reason = match err {
                crate::domain::ids::ValidationError::InvalidBillingInterval { reason, .. } => {
                    reason
                }
                _ => "invalid billing cycle",
            };
            return Err(BackupError::InvalidBillingCycle {
                id: sub.id.to_string(),
                reason,
            });
        }
    }
    Ok(envelope)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportMergeOutcome {
    pub merged_subscriptions: Vec<Subscription>,
    pub merged_settings: SyncedUserSettings,
}

pub fn import_and_merge_backup(
    raw_json: &str,
    existing_subscriptions: &[Subscription],
    existing_settings: &SyncedUserSettings,
) -> Result<ImportMergeOutcome, BackupError> {
    let envelope = parse_backup_json(raw_json)?;
    let incoming: Vec<Subscription> = envelope
        .subscriptions
        .into_iter()
        .filter(|sub| !is_sample_bill(&sub.id))
        .collect();
    let existing_non_sample: Vec<Subscription> = existing_subscriptions
        .iter()
        .filter(|sub| !is_sample_bill(&sub.id))
        .cloned()
        .collect();
    let sub_merge = merge_subscriptions(&existing_non_sample, &incoming);
    let settings_merge = merge_user_settings(existing_settings, Some(&envelope.settings));
    Ok(ImportMergeOutcome {
        merged_subscriptions: sub_merge.merged,
        merged_settings: settings_merge.settings,
    })
}
