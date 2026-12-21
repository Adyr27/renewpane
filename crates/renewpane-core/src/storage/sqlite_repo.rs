use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rusqlite::{params, Connection, OptionalExtension};
use thiserror::Error;

use super::migrations::{apply_migrations, MigrationError};
use crate::domain::alert_plan::AckLookup;
use crate::domain::ids::{
    HexColor, IsoCurrencyCode, IsoDate, IsoTimestamp, MinorUnitAmount, PositiveHourlyRateMinor,
    SafeHttpUrl, ServiceSlug, SubscriptionId,
};
use crate::domain::settings::{
    AlertSchedule, AppCloseBehavior, GlassAccentId, GlassPresetId, GlassUniformConfig,
    GuidedTutorialStep, HoursOfWorkConfig, LegacyThemeWire, OnboardingStep, PaydaySplitConfig,
    QualityTierOverride, SurfaceStyle, SyncedUserSettings, TextScale, ThemeMode, UserSettings,
};
use crate::domain::subscription::{
    BillingCycle, ServiceCategory, Subscription, SubscriptionStatus,
};
use crate::fx::convert::{FxRateSnapshot, FxSource};

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("sqlite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("migration error: {0}")]
    Migration(#[from] MigrationError),
    #[error("serialization error: {0}")]
    Serde(#[from] serde_json::Error),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("corrupt row in {table}: {reason}")]
    CorruptRow { table: &'static str, reason: String },
    #[error("domain validation error: {0}")]
    InvalidDomain(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AlertType {
    Renewal3d,
    TrialBomb3d,
    TrialBomb1d,
    StillUsingKeep,
}

impl AlertType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Renewal3d => "renewal_3d",
            Self::TrialBomb3d => "trial_bomb_3d",
            Self::TrialBomb1d => "trial_bomb_1d",
            Self::StillUsingKeep => "still_using_keep",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "renewal_3d" => Some(Self::Renewal3d),
            "trial_bomb_3d" => Some(Self::TrialBomb3d),
            "trial_bomb_1d" => Some(Self::TrialBomb1d),
            "still_using_keep" => Some(Self::StillUsingKeep),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncQueueItem {
    pub id: i64,
    pub entity_type: String,
    pub entity_id: String,
    pub op: String,
    pub payload_json: String,
    pub queued_at: String,
    pub attempts: i64,
    pub last_error: Option<String>,
}

/// Resolves `%APPDATA%\Renewpane\renewpane.db` on Windows (or a local fallback if `APPDATA` is unset).
pub fn resolve_default_db_path() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("Renewpane").join("renewpane.db")
}

pub type SyncRecordRow = (Subscription, i64, Option<i64>, String);

pub struct SqliteRepo {
    conn: Connection,
}

impl SqliteRepo {
    pub fn open(path: &Path) -> Result<Self, StorageError> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        let mut conn = Connection::open(path)?;
        Self::init_connection(&mut conn)?;
        Ok(Self { conn })
    }

    pub fn open_in_memory() -> Result<Self, StorageError> {
        let mut conn = Connection::open_in_memory()?;
        Self::init_connection(&mut conn)?;
        Ok(Self { conn })
    }

    fn init_connection(conn: &mut Connection) -> Result<(), StorageError> {
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA foreign_keys = ON;
             PRAGMA busy_timeout = 5000;",
        )?;
        apply_migrations(conn)?;
        Ok(())
    }

    pub fn schema_version(&self) -> Result<i64, StorageError> {
        let v = self.conn.query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
            [],
            |r| r.get(0),
        )?;
        Ok(v)
    }

    pub fn upsert_subscription(&self, sub: &Subscription) -> Result<(), StorageError> {
        let device_id: String = self
            .conn
            .query_row(
                "SELECT sync_device_id FROM user_settings WHERE id = 1",
                [],
                |r| r.get(0),
            )
            .optional()?
            .unwrap_or_default();
        self.upsert_subscription_with_meta(
            sub,
            sub.updated_at.as_utc().timestamp_millis(),
            sub.deleted_at.map(|d| d.as_utc().timestamp_millis()),
            &device_id,
        )
    }

    pub fn upsert_subscription_with_meta(
        &self,
        sub: &Subscription,
        updated_at_ms: i64,
        deleted_at_ms: Option<i64>,
        sync_device_id: &str,
    ) -> Result<(), StorageError> {
        sub.cycle
            .validate()
            .map_err(|e| StorageError::InvalidDomain(e.to_string()))?;
        let cycle_json = serde_json::to_string(&sub.cycle)?;
        let status_json = serde_json::to_string(&sub.status)?;
        self.conn.execute(
            "INSERT INTO subscriptions (
                id, name, service_slug, category, amount_minor, currency_code,
                cycle_json, status_json, cancel_url, cancel_steps_hint, notes,
                brand_color, created_at, updated_at, deleted_at,
                updated_at_ms, deleted_at_ms, sync_device_id
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)
             ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                service_slug = excluded.service_slug,
                category = excluded.category,
                amount_minor = excluded.amount_minor,
                currency_code = excluded.currency_code,
                cycle_json = excluded.cycle_json,
                status_json = excluded.status_json,
                cancel_url = excluded.cancel_url,
                cancel_steps_hint = excluded.cancel_steps_hint,
                notes = excluded.notes,
                brand_color = excluded.brand_color,
                updated_at = excluded.updated_at,
                deleted_at = excluded.deleted_at,
                updated_at_ms = excluded.updated_at_ms,
                deleted_at_ms = excluded.deleted_at_ms,
                sync_device_id = excluded.sync_device_id",
            params![
                sub.id.to_string(),
                sub.name.trim(),
                sub.service_slug.as_ref().map(|s| s.as_str()),
                sub.category.as_str(),
                sub.amount_minor.get(),
                sub.currency_code.as_str(),
                cycle_json,
                status_json,
                sub.cancel_url.as_ref().map(|u| u.as_str()),
                sub.cancel_steps_hint.as_deref(),
                sub.notes,
                sub.brand_color.to_hex(),
                sub.created_at.to_rfc3339_utc(),
                sub.updated_at.to_rfc3339_utc(),
                sub.deleted_at.map(|d| d.to_rfc3339_utc()),
                updated_at_ms,
                deleted_at_ms,
                sync_device_id,
            ],
        )?;
        Ok(())
    }

    pub fn list_active_subscriptions(&self) -> Result<Vec<Subscription>, StorageError> {
        self.query_subscriptions(
            "SELECT id, name, service_slug, category, amount_minor, currency_code,
                    cycle_json, status_json, cancel_url, cancel_steps_hint, notes,
                    brand_color, created_at, updated_at, deleted_at
             FROM subscriptions
             WHERE deleted_at IS NULL
             ORDER BY created_at ASC",
        )
    }

    pub fn list_all_subscriptions(&self) -> Result<Vec<Subscription>, StorageError> {
        self.query_subscriptions(
            "SELECT id, name, service_slug, category, amount_minor, currency_code,
                    cycle_json, status_json, cancel_url, cancel_steps_hint, notes,
                    brand_color, created_at, updated_at, deleted_at
             FROM subscriptions
             ORDER BY created_at ASC",
        )
    }

    pub fn get_subscription(
        &self,
        id: SubscriptionId,
    ) -> Result<Option<Subscription>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, service_slug, category, amount_minor, currency_code,
                    cycle_json, status_json, cancel_url, cancel_steps_hint, notes,
                    brand_color, created_at, updated_at, deleted_at
             FROM subscriptions
             WHERE id = ?1",
        )?;
        let rows = stmt.query_map(params![id.to_string()], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, i64>(4)?,
                row.get::<_, String>(5)?,
                row.get::<_, String>(6)?,
                row.get::<_, String>(7)?,
                row.get::<_, Option<String>>(8)?,
                row.get::<_, Option<String>>(9)?,
                row.get::<_, String>(10)?,
                row.get::<_, String>(11)?,
                row.get::<_, String>(12)?,
                row.get::<_, String>(13)?,
                row.get::<_, Option<String>>(14)?,
            ))
        })?;
        let mut out = Self::decode_subscription_rows(rows)?;
        Ok(out.pop())
    }

    pub fn list_all_sync_records(&self) -> Result<Vec<SyncRecordRow>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, service_slug, category, amount_minor, currency_code,
                    cycle_json, status_json, cancel_url, cancel_steps_hint, notes,
                    brand_color, created_at, updated_at, deleted_at,
                    updated_at_ms, deleted_at_ms, sync_device_id
             FROM subscriptions
             ORDER BY created_at ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok((
                (
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, Option<String>>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, i64>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, String>(6)?,
                    row.get::<_, String>(7)?,
                    row.get::<_, Option<String>>(8)?,
                    row.get::<_, Option<String>>(9)?,
                    row.get::<_, String>(10)?,
                    row.get::<_, String>(11)?,
                    row.get::<_, String>(12)?,
                    row.get::<_, String>(13)?,
                    row.get::<_, Option<String>>(14)?,
                ),
                row.get::<_, i64>(15)?,
                row.get::<_, Option<i64>>(16)?,
                row.get::<_, String>(17)?,
            ))
        })?;
        let mut out = Vec::new();
        for item in rows {
            let (base, updated_ms, deleted_ms, device_id) = item?;
            let mut decoded = Self::decode_subscription_rows(std::iter::once(Ok(base)))?;
            if let Some(sub) = decoded.pop() {
                let effective_upd = if updated_ms > 0 {
                    updated_ms
                } else {
                    sub.updated_at.as_utc().timestamp_millis()
                };
                let effective_del =
                    deleted_ms.or_else(|| sub.deleted_at.map(|d| d.as_utc().timestamp_millis()));
                out.push((sub, effective_upd, effective_del, device_id));
            }
        }
        Ok(out)
    }

    pub fn soft_delete_subscription(
        &self,
        id: SubscriptionId,
        deleted_at: IsoTimestamp,
    ) -> Result<bool, StorageError> {
        let ts = deleted_at.to_rfc3339_utc();
        let ts_ms = deleted_at.as_utc().timestamp_millis();
        let device_id: String = self
            .conn
            .query_row(
                "SELECT sync_device_id FROM user_settings WHERE id = 1",
                [],
                |r| r.get(0),
            )
            .optional()?
            .unwrap_or_default();
        let rows = self.conn.execute(
            "UPDATE subscriptions
             SET deleted_at = ?2, updated_at = ?2, deleted_at_ms = ?3, updated_at_ms = ?3, sync_device_id = ?4
             WHERE id = ?1 AND deleted_at IS NULL",
            params![id.to_string(), ts, ts_ms, device_id],
        )?;
        Ok(rows > 0)
    }

    pub fn soft_delete_many(
        &mut self,
        ids: &[SubscriptionId],
        at: IsoTimestamp,
    ) -> Result<usize, StorageError> {
        let ts = at.to_rfc3339_utc();
        let ts_ms = at.as_utc().timestamp_millis();
        let device_id: String = self
            .conn
            .query_row(
                "SELECT sync_device_id FROM user_settings WHERE id = 1",
                [],
                |r| r.get(0),
            )
            .optional()?
            .unwrap_or_default();
        let tx = self.conn.transaction()?;
        let mut total = 0usize;
        {
            let mut stmt = tx.prepare(
                "UPDATE subscriptions
                 SET deleted_at = ?2, updated_at = ?2, deleted_at_ms = ?3, updated_at_ms = ?3, sync_device_id = ?4
                 WHERE id = ?1 AND deleted_at IS NULL",
            )?;
            for id in ids {
                total += stmt.execute(params![id.to_string(), ts, ts_ms, device_id])?;
            }
        }
        tx.commit()?;
        Ok(total)
    }

    fn query_subscriptions(&self, sql: &str) -> Result<Vec<Subscription>, StorageError> {
        let mut stmt = self.conn.prepare(sql)?;
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, i64>(4)?,
                row.get::<_, String>(5)?,
                row.get::<_, String>(6)?,
                row.get::<_, String>(7)?,
                row.get::<_, Option<String>>(8)?,
                row.get::<_, Option<String>>(9)?,
                row.get::<_, String>(10)?,
                row.get::<_, String>(11)?,
                row.get::<_, String>(12)?,
                row.get::<_, String>(13)?,
                row.get::<_, Option<String>>(14)?,
            ))
        })?;
        Self::decode_subscription_rows(rows)
    }

    #[allow(clippy::type_complexity)]
    fn decode_subscription_rows<I>(rows: I) -> Result<Vec<Subscription>, StorageError>
    where
        I: Iterator<
            Item = rusqlite::Result<(
                String,
                String,
                Option<String>,
                String,
                i64,
                String,
                String,
                String,
                Option<String>,
                Option<String>,
                String,
                String,
                String,
                String,
                Option<String>,
            )>,
        >,
    {
        let mut out = Vec::new();
        for item in rows {
            let (
                id_s,
                name,
                slug_s,
                cat_s,
                amt,
                curr_s,
                cycle_s,
                status_s,
                url_s,
                steps,
                notes,
                color_s,
                created_s,
                updated_s,
                deleted_s,
            ) = item?;

            let map_err = |msg: String| StorageError::CorruptRow {
                table: "subscriptions",
                reason: msg,
            };

            let id = SubscriptionId::parse(&id_s).map_err(|e| map_err(e.to_string()))?;
            let service_slug = slug_s
                .map(|s| ServiceSlug::parse(&s))
                .transpose()
                .map_err(|e| map_err(e.to_string()))?;
            let category = ServiceCategory::parse(&cat_s)
                .ok_or_else(|| map_err(format!("invalid category: {cat_s}")))?;
            let amount_minor = MinorUnitAmount::new(amt).map_err(|e| map_err(e.to_string()))?;
            let currency_code =
                IsoCurrencyCode::parse(&curr_s).map_err(|e| map_err(e.to_string()))?;
            let cycle: BillingCycle = serde_json::from_str(&cycle_s)?;
            let status: SubscriptionStatus = serde_json::from_str(&status_s)?;
            let cancel_url = url_s
                .map(|u| SafeHttpUrl::parse(&u))
                .transpose()
                .map_err(|e| map_err(e.to_string()))?;
            let brand_color = HexColor::parse(&color_s).map_err(|e| map_err(e.to_string()))?;
            let created_at = IsoTimestamp::parse(&created_s).map_err(|e| map_err(e.to_string()))?;
            let updated_at = IsoTimestamp::parse(&updated_s).map_err(|e| map_err(e.to_string()))?;
            let deleted_at = deleted_s
                .map(|d| IsoTimestamp::parse(&d))
                .transpose()
                .map_err(|e| map_err(e.to_string()))?;

            out.push(Subscription {
                id,
                name,
                service_slug,
                category,
                amount_minor,
                currency_code,
                cycle,
                status,
                cancel_url,
                cancel_steps_hint: steps,
                notes,
                brand_color,
                created_at,
                updated_at,
                deleted_at,
            });
        }
        Ok(out)
    }

    pub fn save_user_settings(&self, settings: &UserSettings) -> Result<(), StorageError> {
        let uniforms_json = serde_json::to_string(&settings.glass_uniforms)?;
        let hours_enabled: i64 = i64::from(settings.synced.hours_of_work.enabled);
        let hourly_rate_minor = settings
            .synced
            .hours_of_work
            .hourly_rate_minor
            .map(|r| r.get());
        let alerts_enabled: i64 = i64::from(settings.synced.alerts.is_enabled());
        let alert_email = settings.synced.alerts.email().map(ToString::to_string);
        let timezone = settings.synced.alerts.timezone().to_string();
        let effective_updated_ms = if settings.settings_updated_at_ms > 0 {
            settings.settings_updated_at_ms
        } else {
            settings.synced.updated_at.as_utc().timestamp_millis()
        };

        self.conn.execute(
            "INSERT INTO user_settings (
                id, home_currency, theme, hourly_rate_minor, hours_enabled,
                alerts_enabled, alert_email, timezone, updated_at,
                glass_preset, glass_uniforms_json, glass_accent, theme_mode, surface_style,
                radar_backdrop, text_scale, quality_tier_override, ascii_mode, strict_offline,
                close_behavior, start_with_windows, global_hotkey, quiet_hours_start, quiet_hours_end,
                tutorial_step, auto_check_updates, onboarding_step,
                payday_split_enabled, payday_day_a, payday_day_b, still_using_prompts, privacy_frost,
                e2e_key_verified, sync_device_id, vault_folder_path, webdav_url, webdav_username,
                last_sync_at_ms, support_url, settings_updated_at_ms
             ) VALUES (
                1, ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8,
                ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25,
                ?26, ?27, ?28, ?29, ?30, ?31, ?32, ?33, ?34, ?35, ?36, ?37, ?38, ?39
             )
             ON CONFLICT(id) DO UPDATE SET
                home_currency = excluded.home_currency,
                theme = excluded.theme,
                hourly_rate_minor = excluded.hourly_rate_minor,
                hours_enabled = excluded.hours_enabled,
                alerts_enabled = excluded.alerts_enabled,
                alert_email = excluded.alert_email,
                timezone = excluded.timezone,
                updated_at = excluded.updated_at,
                glass_preset = excluded.glass_preset,
                glass_uniforms_json = excluded.glass_uniforms_json,
                glass_accent = excluded.glass_accent,
                theme_mode = excluded.theme_mode,
                surface_style = excluded.surface_style,
                radar_backdrop = excluded.radar_backdrop,
                text_scale = excluded.text_scale,
                quality_tier_override = excluded.quality_tier_override,
                ascii_mode = excluded.ascii_mode,
                strict_offline = excluded.strict_offline,
                close_behavior = excluded.close_behavior,
                start_with_windows = excluded.start_with_windows,
                global_hotkey = excluded.global_hotkey,
                quiet_hours_start = excluded.quiet_hours_start,
                quiet_hours_end = excluded.quiet_hours_end,
                tutorial_step = excluded.tutorial_step,
                auto_check_updates = excluded.auto_check_updates,
                onboarding_step = excluded.onboarding_step,
                payday_split_enabled = excluded.payday_split_enabled,
                payday_day_a = excluded.payday_day_a,
                payday_day_b = excluded.payday_day_b,
                still_using_prompts = excluded.still_using_prompts,
                privacy_frost = excluded.privacy_frost,
                e2e_key_verified = excluded.e2e_key_verified,
                sync_device_id = excluded.sync_device_id,
                vault_folder_path = excluded.vault_folder_path,
                webdav_url = excluded.webdav_url,
                webdav_username = excluded.webdav_username,
                last_sync_at_ms = excluded.last_sync_at_ms,
                support_url = excluded.support_url,
                settings_updated_at_ms = excluded.settings_updated_at_ms",
            params![
                settings.synced.home_currency.as_str(),
                settings.synced.theme.as_str(),
                hourly_rate_minor,
                hours_enabled,
                alerts_enabled,
                alert_email,
                timezone,
                settings.synced.updated_at.to_rfc3339_utc(),
                settings.glass_preset.as_str(),
                uniforms_json,
                settings.glass_accent.as_str(),
                settings.theme_mode.as_str(),
                settings.surface_style.as_str(),
                i64::from(settings.radar_backdrop),
                settings.text_scale.as_str(),
                settings.quality_tier_override.as_str(),
                i64::from(settings.ascii_mode),
                i64::from(settings.strict_offline),
                settings.close_behavior.as_str(),
                i64::from(settings.start_with_windows),
                settings.global_hotkey,
                settings.quiet_hours_start,
                settings.quiet_hours_end,
                settings.tutorial_step.as_str(),
                i64::from(settings.auto_check_updates),
                settings.onboarding_step.as_str(),
                i64::from(settings.payday_split.enabled),
                i64::from(settings.payday_split.day_a),
                i64::from(settings.payday_split.day_b),
                i64::from(settings.still_using_prompts),
                i64::from(settings.privacy_frost),
                i64::from(settings.e2e_key_verified),
                settings.sync_device_id,
                settings.vault_folder_path,
                settings.webdav_url,
                settings.webdav_username,
                settings.last_sync_at_ms,
                settings.support_url,
                effective_updated_ms,
            ],
        )?;
        Ok(())
    }

    pub fn load_user_settings(&self) -> Result<Option<UserSettings>, StorageError> {
        #[allow(clippy::type_complexity)]
        let row = self
            .conn
            .query_row(
                "SELECT home_currency, theme, hourly_rate_minor, hours_enabled,
                        alerts_enabled, alert_email, timezone, updated_at,
                        glass_preset, glass_uniforms_json, glass_accent, theme_mode, surface_style,
                        radar_backdrop, text_scale, quality_tier_override, ascii_mode, strict_offline,
                        close_behavior, start_with_windows, global_hotkey, quiet_hours_start, quiet_hours_end,
                        tutorial_step, auto_check_updates, onboarding_step,
                        payday_split_enabled, payday_day_a, payday_day_b, still_using_prompts, privacy_frost,
                        e2e_key_verified, sync_device_id, vault_folder_path, webdav_url, webdav_username,
                        last_sync_at_ms, support_url, settings_updated_at_ms
                 FROM user_settings WHERE id = 1",
                [],
                |r| {
                    Ok((
                        (
                            r.get::<_, String>(0)?,
                            r.get::<_, String>(1)?,
                            r.get::<_, Option<i64>>(2)?,
                            r.get::<_, i64>(3)?,
                            r.get::<_, i64>(4)?,
                            r.get::<_, Option<String>>(5)?,
                            r.get::<_, String>(6)?,
                            r.get::<_, String>(7)?,
                            r.get::<_, String>(8)?,
                            r.get::<_, String>(9)?,
                            r.get::<_, String>(10)?,
                            r.get::<_, String>(11)?,
                            r.get::<_, String>(12)?,
                        ),
                        (
                            r.get::<_, i64>(13)?,
                            r.get::<_, String>(14)?,
                            r.get::<_, String>(15)?,
                            r.get::<_, i64>(16)?,
                            r.get::<_, i64>(17)?,
                            r.get::<_, String>(18)?,
                            r.get::<_, i64>(19)?,
                            r.get::<_, String>(20)?,
                            r.get::<_, Option<String>>(21)?,
                            r.get::<_, Option<String>>(22)?,
                            r.get::<_, String>(23)?,
                            r.get::<_, i64>(24)?,
                            r.get::<_, String>(25)?,
                        ),
                        (
                            r.get::<_, i64>(26)?,
                            r.get::<_, i64>(27)?,
                            r.get::<_, i64>(28)?,
                            r.get::<_, i64>(29)?,
                            r.get::<_, i64>(30)?,
                            r.get::<_, i64>(31)?,
                            r.get::<_, String>(32)?,
                            r.get::<_, Option<String>>(33)?,
                            r.get::<_, Option<String>>(34)?,
                            r.get::<_, Option<String>>(35)?,
                            r.get::<_, Option<i64>>(36)?,
                            r.get::<_, Option<String>>(37)?,
                            r.get::<_, i64>(38)?,
                        ),
                    ))
                },
            )
            .optional()?;

        let Some((
            (
                home_curr_s,
                theme_s,
                rate_opt,
                hours_en,
                alerts_en,
                alert_email,
                timezone,
                updated_s,
                preset_s,
                uniforms_json,
                accent_s,
                theme_mode_s,
                surface_style_s,
            ),
            (
                radar_backdrop_i,
                text_scale_s,
                tier_s,
                ascii_i,
                offline_i,
                close_s,
                autostart_i,
                hotkey,
                qh_start,
                qh_end,
                tutorial_s,
                auto_check_i,
                onboarding_s,
            ),
            (
                payday_enabled_i,
                payday_day_a_i,
                payday_day_b_i,
                still_using_i,
                privacy_frost_i,
                e2e_verified_i,
                sync_device_id,
                vault_folder_path,
                webdav_url,
                webdav_username,
                last_sync_at_ms,
                support_url,
                settings_updated_at_ms,
            ),
        )) = row
        else {
            return Ok(None);
        };

        let map_err = |msg: String| StorageError::CorruptRow {
            table: "user_settings",
            reason: msg,
        };

        let home_currency =
            IsoCurrencyCode::parse(&home_curr_s).map_err(|e| map_err(e.to_string()))?;
        let theme = LegacyThemeWire::parse(&theme_s)
            .ok_or_else(|| map_err(format!("invalid theme: {theme_s}")))?;
        let hourly_rate_minor = rate_opt
            .map(PositiveHourlyRateMinor::new)
            .transpose()
            .map_err(|e| map_err(e.to_string()))?;
        let alerts = if alerts_en != 0 {
            AlertSchedule::Enabled {
                enabled: true,
                lead_days: [3, 1],
                email: alert_email.unwrap_or_default(),
                timezone,
            }
        } else {
            AlertSchedule::Disabled {
                enabled: false,
                email: alert_email,
                timezone,
            }
        };
        let updated_at = IsoTimestamp::parse(&updated_s).map_err(|e| map_err(e.to_string()))?;
        let glass_preset = GlassPresetId::parse(&preset_s)
            .ok_or_else(|| map_err(format!("invalid glass preset: {preset_s}")))?;
        let glass_uniforms: GlassUniformConfig = serde_json::from_str(&uniforms_json)?;
        let glass_accent = GlassAccentId::parse(&accent_s)
            .ok_or_else(|| map_err(format!("invalid glass accent: {accent_s}")))?;
        let theme_mode = ThemeMode::parse(&theme_mode_s)
            .ok_or_else(|| map_err(format!("invalid theme_mode: {theme_mode_s}")))?;
        let surface_style = SurfaceStyle::parse(&surface_style_s)
            .ok_or_else(|| map_err(format!("invalid surface_style: {surface_style_s}")))?;
        let text_scale = TextScale::parse(&text_scale_s)
            .ok_or_else(|| map_err(format!("invalid text scale: {text_scale_s}")))?;
        let quality_tier_override = QualityTierOverride::parse(&tier_s)
            .ok_or_else(|| map_err(format!("invalid quality tier: {tier_s}")))?;
        let close_behavior = AppCloseBehavior::parse(&close_s)
            .ok_or_else(|| map_err(format!("invalid close behavior: {close_s}")))?;
        let tutorial_step = GuidedTutorialStep::parse(&tutorial_s)
            .ok_or_else(|| map_err(format!("invalid tutorial step: {tutorial_s}")))?;
        let onboarding_step = OnboardingStep::parse(&onboarding_s)
            .ok_or_else(|| map_err(format!("invalid onboarding step: {onboarding_s}")))?;
        let day_a = u8::try_from(payday_day_a_i)
            .map_err(|_| map_err(format!("invalid payday_day_a: {payday_day_a_i}")))?;
        let day_b = u8::try_from(payday_day_b_i)
            .map_err(|_| map_err(format!("invalid payday_day_b: {payday_day_b_i}")))?;
        let payday_split = PaydaySplitConfig {
            enabled: payday_enabled_i != 0,
            day_a,
            day_b,
        };
        payday_split
            .validate()
            .map_err(|e| map_err(e.to_string()))?;

        let effective_updated_ms = if settings_updated_at_ms > 0 {
            settings_updated_at_ms
        } else {
            updated_at.as_utc().timestamp_millis()
        };

        Ok(Some(UserSettings {
            synced: SyncedUserSettings {
                home_currency,
                theme,
                hours_of_work: HoursOfWorkConfig {
                    enabled: hours_en != 0,
                    hourly_rate_minor,
                },
                alerts,
                updated_at,
            },
            glass_preset,
            glass_uniforms,
            glass_accent,
            theme_mode,
            surface_style,
            radar_backdrop: radar_backdrop_i != 0,
            text_scale,
            quality_tier_override,
            ascii_mode: ascii_i != 0,
            strict_offline: offline_i != 0,
            auto_check_updates: auto_check_i != 0,
            close_behavior,
            start_with_windows: autostart_i != 0,
            global_hotkey: hotkey,
            quiet_hours_start: qh_start,
            quiet_hours_end: qh_end,
            tutorial_step,
            onboarding_step,
            payday_split,
            still_using_prompts: still_using_i != 0,
            privacy_frost: privacy_frost_i != 0,
            e2e_key_verified: e2e_verified_i != 0,
            sync_device_id,
            vault_folder_path,
            webdav_url,
            webdav_username,
            last_sync_at_ms,
            support_url,
            settings_updated_at_ms: effective_updated_ms,
        }))
    }

    pub fn apply_vault_merge_tx(
        &mut self,
        records: &[SyncRecordRow],
        settings: &UserSettings,
    ) -> Result<(), StorageError> {
        let tx = self.conn.transaction()?;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO subscriptions (
                    id, name, service_slug, category, amount_minor, currency_code,
                    cycle_json, status_json, cancel_url, cancel_steps_hint, notes,
                    brand_color, created_at, updated_at, deleted_at,
                    updated_at_ms, deleted_at_ms, sync_device_id
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)
                 ON CONFLICT(id) DO UPDATE SET
                    name = excluded.name,
                    service_slug = excluded.service_slug,
                    category = excluded.category,
                    amount_minor = excluded.amount_minor,
                    currency_code = excluded.currency_code,
                    cycle_json = excluded.cycle_json,
                    status_json = excluded.status_json,
                    cancel_url = excluded.cancel_url,
                    cancel_steps_hint = excluded.cancel_steps_hint,
                    notes = excluded.notes,
                    brand_color = excluded.brand_color,
                    updated_at = excluded.updated_at,
                    deleted_at = excluded.deleted_at,
                    updated_at_ms = excluded.updated_at_ms,
                    deleted_at_ms = excluded.deleted_at_ms,
                    sync_device_id = excluded.sync_device_id",
            )?;
            for (sub, updated_ms, deleted_ms, device_id) in records {
                sub.cycle
                    .validate()
                    .map_err(|e| StorageError::InvalidDomain(e.to_string()))?;
                let cycle_json = serde_json::to_string(&sub.cycle)?;
                let status_json = serde_json::to_string(&sub.status)?;
                stmt.execute(params![
                    sub.id.to_string(),
                    sub.name.trim(),
                    sub.service_slug.as_ref().map(|s| s.as_str()),
                    sub.category.as_str(),
                    sub.amount_minor.get(),
                    sub.currency_code.as_str(),
                    cycle_json,
                    status_json,
                    sub.cancel_url.as_ref().map(|u| u.as_str()),
                    sub.cancel_steps_hint.as_deref(),
                    sub.notes,
                    sub.brand_color.to_hex(),
                    sub.created_at.to_rfc3339_utc(),
                    sub.updated_at.to_rfc3339_utc(),
                    sub.deleted_at.map(|d| d.to_rfc3339_utc()),
                    updated_ms,
                    deleted_ms,
                    device_id,
                ])?;
            }
        }
        Self::save_user_settings_on_conn(&tx, settings)?;
        tx.commit()?;
        Ok(())
    }

    fn save_user_settings_on_conn(
        conn: &Connection,
        settings: &UserSettings,
    ) -> Result<(), StorageError> {
        let uniforms_json = serde_json::to_string(&settings.glass_uniforms)?;
        let hours_enabled: i64 = i64::from(settings.synced.hours_of_work.enabled);
        let hourly_rate_minor = settings
            .synced
            .hours_of_work
            .hourly_rate_minor
            .map(|r| r.get());
        let alerts_enabled: i64 = i64::from(settings.synced.alerts.is_enabled());
        let alert_email = settings.synced.alerts.email().map(ToString::to_string);
        let timezone = settings.synced.alerts.timezone().to_string();
        let effective_updated_ms = if settings.settings_updated_at_ms > 0 {
            settings.settings_updated_at_ms
        } else {
            settings.synced.updated_at.as_utc().timestamp_millis()
        };

        conn.execute(
            "INSERT INTO user_settings (
                id, home_currency, theme, hourly_rate_minor, hours_enabled,
                alerts_enabled, alert_email, timezone, updated_at,
                glass_preset, glass_uniforms_json, glass_accent, theme_mode, surface_style,
                radar_backdrop, text_scale, quality_tier_override, ascii_mode, strict_offline,
                close_behavior, start_with_windows, global_hotkey, quiet_hours_start, quiet_hours_end,
                tutorial_step, auto_check_updates, onboarding_step,
                payday_split_enabled, payday_day_a, payday_day_b, still_using_prompts, privacy_frost,
                e2e_key_verified, sync_device_id, vault_folder_path, webdav_url, webdav_username,
                last_sync_at_ms, support_url, settings_updated_at_ms
             ) VALUES (
                1, ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8,
                ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25,
                ?26, ?27, ?28, ?29, ?30, ?31, ?32, ?33, ?34, ?35, ?36, ?37, ?38, ?39
             )
             ON CONFLICT(id) DO UPDATE SET
                home_currency = excluded.home_currency,
                theme = excluded.theme,
                hourly_rate_minor = excluded.hourly_rate_minor,
                hours_enabled = excluded.hours_enabled,
                alerts_enabled = excluded.alerts_enabled,
                alert_email = excluded.alert_email,
                timezone = excluded.timezone,
                updated_at = excluded.updated_at,
                glass_preset = excluded.glass_preset,
                glass_uniforms_json = excluded.glass_uniforms_json,
                glass_accent = excluded.glass_accent,
                theme_mode = excluded.theme_mode,
                surface_style = excluded.surface_style,
                radar_backdrop = excluded.radar_backdrop,
                text_scale = excluded.text_scale,
                quality_tier_override = excluded.quality_tier_override,
                ascii_mode = excluded.ascii_mode,
                strict_offline = excluded.strict_offline,
                close_behavior = excluded.close_behavior,
                start_with_windows = excluded.start_with_windows,
                global_hotkey = excluded.global_hotkey,
                quiet_hours_start = excluded.quiet_hours_start,
                quiet_hours_end = excluded.quiet_hours_end,
                tutorial_step = excluded.tutorial_step,
                auto_check_updates = excluded.auto_check_updates,
                onboarding_step = excluded.onboarding_step,
                payday_split_enabled = excluded.payday_split_enabled,
                payday_day_a = excluded.payday_day_a,
                payday_day_b = excluded.payday_day_b,
                still_using_prompts = excluded.still_using_prompts,
                privacy_frost = excluded.privacy_frost,
                e2e_key_verified = excluded.e2e_key_verified,
                sync_device_id = excluded.sync_device_id,
                vault_folder_path = excluded.vault_folder_path,
                webdav_url = excluded.webdav_url,
                webdav_username = excluded.webdav_username,
                last_sync_at_ms = excluded.last_sync_at_ms,
                support_url = excluded.support_url,
                settings_updated_at_ms = excluded.settings_updated_at_ms",
            params![
                settings.synced.home_currency.as_str(),
                settings.synced.theme.as_str(),
                hourly_rate_minor,
                hours_enabled,
                alerts_enabled,
                alert_email,
                timezone,
                settings.synced.updated_at.to_rfc3339_utc(),
                settings.glass_preset.as_str(),
                uniforms_json,
                settings.glass_accent.as_str(),
                settings.theme_mode.as_str(),
                settings.surface_style.as_str(),
                i64::from(settings.radar_backdrop),
                settings.text_scale.as_str(),
                settings.quality_tier_override.as_str(),
                i64::from(settings.ascii_mode),
                i64::from(settings.strict_offline),
                settings.close_behavior.as_str(),
                i64::from(settings.start_with_windows),
                settings.global_hotkey,
                settings.quiet_hours_start,
                settings.quiet_hours_end,
                settings.tutorial_step.as_str(),
                i64::from(settings.auto_check_updates),
                settings.onboarding_step.as_str(),
                i64::from(settings.payday_split.enabled),
                i64::from(settings.payday_split.day_a),
                i64::from(settings.payday_split.day_b),
                i64::from(settings.still_using_prompts),
                i64::from(settings.privacy_frost),
                i64::from(settings.e2e_key_verified),
                settings.sync_device_id,
                settings.vault_folder_path,
                settings.webdav_url,
                settings.webdav_username,
                settings.last_sync_at_ms,
                settings.support_url,
                effective_updated_ms,
            ],
        )?;
        Ok(())
    }

    pub fn load_alert_acks(&self, channel: &str) -> Result<AckLookup, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT subscription_id, alert_type, target_billing_date
             FROM alert_logs
             WHERE channel = ?1",
        )?;
        let rows = stmt.query_map(params![channel], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })?;
        let mut acks = AckLookup::default();
        for row in rows {
            let (sub_s, type_s, date_s) = row?;
            if let (Ok(sub_id), Some(alert_type), Ok(target_date)) = (
                SubscriptionId::parse(&sub_s),
                AlertType::parse(&type_s),
                IsoDate::parse(&date_s),
            ) {
                acks.insert(sub_id, alert_type, target_date);
            }
        }
        Ok(acks)
    }

    pub fn should_send_alert(
        &self,
        subscription_id: SubscriptionId,
        alert_type: AlertType,
        target_billing_date: IsoDate,
        channel: &str,
        now: IsoTimestamp,
    ) -> Result<bool, StorageError> {
        let row: Option<(String, Option<String>)> = self
            .conn
            .query_row(
                "SELECT sent_at, snoozed_until FROM alert_logs
                 WHERE subscription_id = ?1
                   AND alert_type = ?2
                   AND target_billing_date = ?3
                   AND channel = ?4",
                params![
                    subscription_id.to_string(),
                    alert_type.as_str(),
                    target_billing_date.format_iso(),
                    channel,
                ],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;

        match row {
            None => Ok(true),
            Some((_sent, Some(snoozed_s))) => {
                if let Ok(snoozed) = IsoTimestamp::parse(&snoozed_s) {
                    Ok(now >= snoozed)
                } else {
                    Ok(false)
                }
            }
            Some((_sent, None)) => Ok(false),
        }
    }

    pub fn record_alert_sent(
        &self,
        subscription_id: SubscriptionId,
        alert_type: AlertType,
        target_billing_date: IsoDate,
        channel: &str,
        sent_at: IsoTimestamp,
    ) -> Result<(), StorageError> {
        let id = uuid::Uuid::new_v4().to_string();
        self.conn.execute(
            "INSERT INTO alert_logs (
                id, subscription_id, alert_type, target_billing_date, channel, sent_at, snoozed_until
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, NULL)
             ON CONFLICT(subscription_id, alert_type, target_billing_date, channel) DO UPDATE SET
                sent_at = excluded.sent_at,
                snoozed_until = NULL",
            params![
                id,
                subscription_id.to_string(),
                alert_type.as_str(),
                target_billing_date.format_iso(),
                channel,
                sent_at.to_rfc3339_utc(),
            ],
        )?;
        Ok(())
    }

    pub fn snooze_alert(
        &self,
        subscription_id: SubscriptionId,
        alert_type: AlertType,
        target_billing_date: IsoDate,
        channel: &str,
        snoozed_until: IsoTimestamp,
    ) -> Result<bool, StorageError> {
        let rows = self.conn.execute(
            "UPDATE alert_logs
             SET snoozed_until = ?5
             WHERE subscription_id = ?1
               AND alert_type = ?2
               AND target_billing_date = ?3
               AND channel = ?4",
            params![
                subscription_id.to_string(),
                alert_type.as_str(),
                target_billing_date.format_iso(),
                channel,
                snoozed_until.to_rfc3339_utc(),
            ],
        )?;
        Ok(rows > 0)
    }

    pub fn save_fx_cache(&self, snapshot: &FxRateSnapshot) -> Result<(), StorageError> {
        let rates_json = serde_json::to_string(&snapshot.rates)?;
        self.conn.execute(
            "INSERT INTO fx_cache (base_currency, as_of_date, fetched_at, source, rates_json)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(base_currency) DO UPDATE SET
                as_of_date = excluded.as_of_date,
                fetched_at = excluded.fetched_at,
                source = excluded.source,
                rates_json = excluded.rates_json",
            params![
                snapshot.base,
                snapshot.as_of_date.format_iso(),
                snapshot.fetched_at.to_rfc3339_utc(),
                snapshot.source.as_str(),
                rates_json,
            ],
        )?;
        Ok(())
    }

    pub fn load_fx_cache(&self) -> Result<Option<FxRateSnapshot>, StorageError> {
        let row = self
            .conn
            .query_row(
                "SELECT base_currency, as_of_date, fetched_at, source, rates_json
                 FROM fx_cache WHERE base_currency = 'USD'",
                [],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, String>(3)?,
                        r.get::<_, String>(4)?,
                    ))
                },
            )
            .optional()?;

        let Some((base, as_of_s, fetched_s, source_s, rates_json)) = row else {
            return Ok(None);
        };
        let map_err = |msg: String| StorageError::CorruptRow {
            table: "fx_cache",
            reason: msg,
        };
        let as_of_date = IsoDate::parse(&as_of_s).map_err(|e| map_err(e.to_string()))?;
        let fetched_at = IsoTimestamp::parse(&fetched_s).map_err(|e| map_err(e.to_string()))?;
        let source = FxSource::parse(&source_s)
            .ok_or_else(|| map_err(format!("invalid fx source: {source_s}")))?;
        let rates: BTreeMap<String, f64> = serde_json::from_str(&rates_json)?;

        Ok(Some(FxRateSnapshot {
            base,
            as_of_date,
            fetched_at,
            source,
            rates,
        }))
    }

    pub fn enqueue_sync(
        &self,
        entity_type: &str,
        entity_id: &str,
        op: &str,
        payload_json: &str,
        queued_at: IsoTimestamp,
    ) -> Result<(), StorageError> {
        self.conn.execute(
            "INSERT INTO sync_queue (entity_type, entity_id, op, payload_json, queued_at, attempts, last_error)
             VALUES (?1, ?2, ?3, ?4, ?5, 0, NULL)
             ON CONFLICT(entity_type, entity_id) DO UPDATE SET
                op = excluded.op,
                payload_json = excluded.payload_json,
                queued_at = excluded.queued_at",
            params![
                entity_type,
                entity_id,
                op,
                payload_json,
                queued_at.to_rfc3339_utc(),
            ],
        )?;
        Ok(())
    }

    pub fn list_sync_queue(&self) -> Result<Vec<SyncQueueItem>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, entity_type, entity_id, op, payload_json, queued_at, attempts, last_error
             FROM sync_queue
             ORDER BY id ASC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(SyncQueueItem {
                id: r.get(0)?,
                entity_type: r.get(1)?,
                entity_id: r.get(2)?,
                op: r.get(3)?,
                payload_json: r.get(4)?,
                queued_at: r.get(5)?,
                attempts: r.get(6)?,
                last_error: r.get(7)?,
            })
        })?;
        let mut out = Vec::new();
        for item in rows {
            out.push(item?);
        }
        Ok(out)
    }

    pub fn remove_sync_queue_item(&self, id: i64) -> Result<(), StorageError> {
        self.conn
            .execute("DELETE FROM sync_queue WHERE id = ?1", params![id])?;
        Ok(())
    }
}
