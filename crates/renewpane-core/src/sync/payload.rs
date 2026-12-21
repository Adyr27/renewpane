use serde::{Deserialize, Serialize};

use crate::crypto::{is_rpnv_vault, open_vault, seal_vault, CryptoError, RecoveryMnemonic};
use crate::domain::ids::IsoTimestamp;
use crate::domain::samples::is_sample_bill;
use crate::domain::settings::{
    AlertSchedule, GlassAccentId, HoursOfWorkConfig, LegacyThemeWire, PaydaySplitConfig,
    SurfaceStyle, ThemeMode, UserSettings,
};
use crate::domain::subscription::Subscription;
use crate::export::backup_json::{
    parse_backup_json, BackupError, MAX_BACKUP_SUBSCRIPTIONS, MAX_CANCEL_STEPS_HINT_LEN,
    MAX_SUBSCRIPTION_NOTES_LEN,
};
use crate::storage::sqlite_repo::SqliteRepo;

pub const VAULT_PAYLOAD_SCHEMA_VERSION: u32 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VaultImportFormat {
    RpnvV1,
    JsonV2,
}

impl VaultImportFormat {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::RpnvV1 => "rpnv_v1",
            Self::JsonV2 => "json_v2",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultSettings {
    pub home_currency: crate::domain::ids::IsoCurrencyCode,
    pub theme: LegacyThemeWire,
    #[serde(default)]
    pub theme_mode: ThemeMode,
    #[serde(default)]
    pub surface_style: SurfaceStyle,
    #[serde(default = "default_glass_accent")]
    pub glass_accent: GlassAccentId,
    pub hours_of_work: HoursOfWorkConfig,
    pub alerts: AlertSchedule,
    #[serde(default)]
    pub payday_split: PaydaySplitConfig,
    #[serde(default = "default_true")]
    pub still_using_prompts: bool,
    pub updated_at: IsoTimestamp,
    #[serde(default)]
    pub updated_at_ms: i64,
    #[serde(default)]
    pub sync_device_id: String,
}

fn default_glass_accent() -> GlassAccentId {
    GlassAccentId::ClearGlass
}

fn default_true() -> bool {
    true
}

impl VaultSettings {
    pub fn from_user_settings(s: &UserSettings) -> Self {
        let updated_at_ms = if s.settings_updated_at_ms > 0 {
            s.settings_updated_at_ms
        } else {
            s.synced.updated_at.as_utc().timestamp_millis()
        };
        Self {
            home_currency: s.synced.home_currency,
            theme: s.synced.theme,
            theme_mode: s.theme_mode,
            surface_style: s.surface_style,
            glass_accent: s.glass_accent,
            hours_of_work: s.synced.hours_of_work.clone(),
            alerts: s.synced.alerts.clone(),
            payday_split: s.payday_split,
            still_using_prompts: s.still_using_prompts,
            updated_at: s.synced.updated_at,
            updated_at_ms,
            sync_device_id: s.sync_device_id.clone(),
        }
    }

    /// Applies synced settings onto a local `UserSettings` WITHOUT overwriting device-local prefs.
    pub fn apply_onto_local(&self, local: &UserSettings) -> UserSettings {
        let mut next = local.clone();
        next.synced.home_currency = self.home_currency;
        next.synced.theme = self.theme;
        next.synced.hours_of_work = self.hours_of_work.clone();
        next.synced.alerts = self.alerts.clone();
        next.synced.updated_at = self.updated_at;
        next.theme_mode = self.theme_mode;
        next.surface_style = self.surface_style;
        next.glass_accent = self.glass_accent;
        next.payday_split = self.payday_split;
        next.still_using_prompts = self.still_using_prompts;
        next.settings_updated_at_ms = self.updated_at_ms;
        // Strictly preserve device-local settings:
        // start_with_windows, global_hotkey, close_behavior, quality_tier_override,
        // vault_folder_path, webdav_url, webdav_username, e2e_key_verified,
        // strict_offline, support_url, sync_device_id, privacy_frost, onboarding_step.
        next
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncSubscription {
    #[serde(flatten)]
    pub subscription: Subscription,
    #[serde(default)]
    pub updated_at_ms: i64,
    #[serde(default)]
    pub deleted_at_ms: Option<i64>,
    #[serde(default)]
    pub sync_device_id: String,
}

impl SyncSubscription {
    pub fn from_row(
        subscription: Subscription,
        updated_at_ms: i64,
        deleted_at_ms: Option<i64>,
        sync_device_id: String,
    ) -> Self {
        let effective_upd = if updated_at_ms > 0 {
            updated_at_ms
        } else {
            subscription.updated_at.as_utc().timestamp_millis()
        };
        let effective_del = deleted_at_ms.or_else(|| {
            subscription
                .deleted_at
                .map(|d| d.as_utc().timestamp_millis())
        });
        Self {
            subscription,
            updated_at_ms: effective_upd,
            deleted_at_ms: effective_del,
            sync_device_id,
        }
    }

    pub fn from_legacy_subscription(subscription: Subscription) -> Self {
        let upd = subscription.updated_at.as_utc().timestamp_millis();
        let del = subscription
            .deleted_at
            .map(|d| d.as_utc().timestamp_millis());
        Self {
            subscription,
            updated_at_ms: upd,
            deleted_at_ms: del,
            sync_device_id: String::new(),
        }
    }

    pub fn is_deleted(&self) -> bool {
        self.deleted_at_ms.is_some() || self.subscription.deleted_at.is_some()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultPayload {
    pub schema_version: u32,
    pub app: String,
    pub exported_at: IsoTimestamp,
    pub exported_at_ms: i64,
    pub device_id: String,
    pub settings: VaultSettings,
    pub subscriptions: Vec<SyncSubscription>,
}

/// Builds a v2.0 `VaultPayload` from the local repo, INCLUDING tombstones and EXCLUDING sample bills.
pub fn build_vault_payload_from_repo(
    repo: &SqliteRepo,
    settings: &UserSettings,
    exported_at: IsoTimestamp,
) -> Result<VaultPayload, super::SyncError> {
    let rows = repo.list_all_sync_records()?;
    let subscriptions: Vec<SyncSubscription> = rows
        .into_iter()
        .filter(|(sub, _, _, _)| !is_sample_bill(&sub.id))
        .map(|(sub, upd_ms, del_ms, dev)| SyncSubscription::from_row(sub, upd_ms, del_ms, dev))
        .collect();

    Ok(VaultPayload {
        schema_version: VAULT_PAYLOAD_SCHEMA_VERSION,
        app: "renewpane".to_string(),
        exported_at,
        exported_at_ms: exported_at.as_utc().timestamp_millis(),
        device_id: settings.sync_device_id.clone(),
        settings: VaultSettings::from_user_settings(settings),
        subscriptions,
    })
}

pub fn validate_vault_payload(payload: &VaultPayload) -> Result<(), super::SyncError> {
    if payload.schema_version != VAULT_PAYLOAD_SCHEMA_VERSION {
        return Err(super::SyncError::InvalidPayload(format!(
            "Unsupported vault payload schema version: {}",
            payload.schema_version
        )));
    }
    if payload.app != "renewpane" {
        return Err(super::SyncError::InvalidPayload(
            "Invalid vault app identifier.".to_string(),
        ));
    }
    if payload.settings.hours_of_work.enabled
        && payload.settings.hours_of_work.hourly_rate_minor.is_none()
    {
        return Err(super::SyncError::InvalidPayload(
            "hoursOfWork cannot be enabled without a positive hourlyRateMinor.".to_string(),
        ));
    }
    if payload.subscriptions.len() > MAX_BACKUP_SUBSCRIPTIONS {
        return Err(super::SyncError::InvalidPayload(format!(
            "Too many subscriptions (max {MAX_BACKUP_SUBSCRIPTIONS})."
        )));
    }
    for rec in &payload.subscriptions {
        let sub = &rec.subscription;
        let trimmed = sub.name.trim();
        if trimmed.is_empty() || trimmed.len() > 80 {
            return Err(super::SyncError::InvalidPayload(
                "Invalid subscription name length.".to_string(),
            ));
        }
        if sub.notes.len() > MAX_SUBSCRIPTION_NOTES_LEN {
            return Err(super::SyncError::InvalidPayload(
                "Subscription notes exceed allowed limit.".to_string(),
            ));
        }
        if sub
            .cancel_steps_hint
            .as_deref()
            .is_some_and(|s| s.len() > MAX_CANCEL_STEPS_HINT_LEN)
        {
            return Err(super::SyncError::InvalidPayload(
                "Cancel hint exceeds allowed limit.".to_string(),
            ));
        }
        sub.cycle
            .validate()
            .map_err(|e| super::SyncError::InvalidPayload(e.to_string()))?;
    }
    Ok(())
}

pub fn seal_vault_payload(
    payload: &VaultPayload,
    mnemonic: &RecoveryMnemonic,
) -> Result<Vec<u8>, super::SyncError> {
    validate_vault_payload(payload)?;
    let json = serde_json::to_vec(payload)?;
    Ok(seal_vault(&json, mnemonic)?)
}

pub fn open_vault_payload(
    bytes: &[u8],
    mnemonic: &RecoveryMnemonic,
) -> Result<VaultPayload, super::SyncError> {
    let plaintext = open_vault(bytes, mnemonic)?;
    let payload: VaultPayload = serde_json::from_slice(plaintext.as_slice())?;
    validate_vault_payload(&payload)?;
    Ok(payload)
}

/// Auto-detects an encrypted `.renewpane` (`RPNV` v1) vault or a plain v1.3 `.json` backup.
pub fn parse_auto_import(
    bytes: &[u8],
    mnemonic: Option<&RecoveryMnemonic>,
    fallback_settings: &UserSettings,
) -> Result<(VaultImportFormat, VaultPayload), super::SyncError> {
    if is_rpnv_vault(bytes) {
        let key = mnemonic.ok_or(CryptoError::InvalidMnemonic)?;
        let payload = open_vault_payload(bytes, key)?;
        return Ok((VaultImportFormat::RpnvV1, payload));
    }

    // Strip optional UTF-8 BOM and leading ASCII whitespace before checking '{'
    let stripped = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    let trimmed_start = stripped
        .iter()
        .position(|b| !b.is_ascii_whitespace())
        .map(|i| &stripped[i..])
        .unwrap_or(&[]);

    if trimmed_start.starts_with(b"{") {
        let raw_json = std::str::from_utf8(stripped).map_err(|_| {
            super::SyncError::InvalidPayload("File is not valid UTF-8.".to_string())
        })?;
        let envelope = parse_backup_json(raw_json).map_err(|e| match e {
            BackupError::FileTooLarge { .. } => super::SyncError::Crypto(CryptoError::InvalidSize),
            other => super::SyncError::InvalidPayload(other.to_string()),
        })?;
        let subs: Vec<SyncSubscription> = envelope
            .subscriptions
            .into_iter()
            .filter(|s| !is_sample_bill(&s.id))
            .map(SyncSubscription::from_legacy_subscription)
            .collect();
        let upd_ms = envelope.settings.updated_at.as_utc().timestamp_millis();
        let theme_mode = envelope.settings.theme.to_theme_mode();
        let settings = VaultSettings {
            home_currency: envelope.settings.home_currency,
            theme: envelope.settings.theme,
            theme_mode,
            surface_style: fallback_settings.surface_style,
            glass_accent: fallback_settings.glass_accent,
            hours_of_work: envelope.settings.hours_of_work,
            alerts: envelope.settings.alerts,
            payday_split: fallback_settings.payday_split,
            still_using_prompts: fallback_settings.still_using_prompts,
            updated_at: envelope.settings.updated_at,
            updated_at_ms: upd_ms,
            sync_device_id: String::new(),
        };
        let payload = VaultPayload {
            schema_version: VAULT_PAYLOAD_SCHEMA_VERSION,
            app: "renewpane".to_string(),
            exported_at: envelope.exported_at,
            exported_at_ms: envelope.exported_at.as_utc().timestamp_millis(),
            device_id: String::new(),
            settings,
            subscriptions: subs,
        };
        return Ok((VaultImportFormat::JsonV2, payload));
    }

    Err(super::SyncError::Crypto(CryptoError::InvalidMagic))
}
