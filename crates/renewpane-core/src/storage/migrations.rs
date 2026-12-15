use chrono::Utc;
use rusqlite::{params, Connection};
use thiserror::Error;

pub const LATEST_SCHEMA_VERSION: i64 = 4;

#[derive(Debug, Error)]
pub enum MigrationError {
    #[error("sqlite migration error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("foreign key check failed after migration with {0} violation(s)")]
    ForeignKeyViolation(i64),
}

const MIGRATION_V1_DDL: &str = r#"
CREATE TABLE IF NOT EXISTS subscriptions (
    id                TEXT PRIMARY KEY,
    name              TEXT NOT NULL CHECK (length(trim(name)) BETWEEN 1 AND 80),
    service_slug      TEXT,
    category          TEXT NOT NULL CHECK (category IN (
                        'streaming','music','ai','productivity','cloud','telecom',
                        'gaming','fitness','news','shopping','other'
                      )),
    amount_minor      INTEGER NOT NULL CHECK (amount_minor >= 0),
    currency_code     TEXT NOT NULL CHECK (length(currency_code) = 3),
    cycle_json        TEXT NOT NULL,
    status_json       TEXT NOT NULL,
    cancel_url        TEXT CHECK (cancel_url IS NULL OR cancel_url LIKE 'http://%' OR cancel_url LIKE 'https://%'),
    cancel_steps_hint TEXT CHECK (cancel_steps_hint IS NULL OR length(cancel_steps_hint) <= 300),
    notes             TEXT NOT NULL DEFAULT '' CHECK (length(notes) <= 500),
    brand_color       TEXT NOT NULL CHECK (length(brand_color) = 7 AND brand_color LIKE '#%'),
    created_at        TEXT NOT NULL,
    updated_at        TEXT NOT NULL,
    deleted_at        TEXT
);

CREATE INDEX IF NOT EXISTS idx_subscriptions_updated ON subscriptions (updated_at DESC);
CREATE INDEX IF NOT EXISTS idx_subscriptions_active ON subscriptions (id) WHERE deleted_at IS NULL;

CREATE TABLE IF NOT EXISTS user_settings (
    id                     INTEGER PRIMARY KEY CHECK (id = 1),
    home_currency          TEXT NOT NULL DEFAULT 'USD' CHECK (length(home_currency) = 3),
    theme                  TEXT NOT NULL DEFAULT 'cockpit' CHECK (theme IN ('paper', 'cockpit')),
    hourly_rate_minor      INTEGER CHECK (hourly_rate_minor IS NULL OR hourly_rate_minor > 0),
    hours_enabled          INTEGER NOT NULL DEFAULT 0 CHECK (hours_enabled IN (0, 1)),
    alerts_enabled         INTEGER NOT NULL DEFAULT 0 CHECK (alerts_enabled IN (0, 1)),
    alert_email            TEXT,
    timezone               TEXT NOT NULL DEFAULT 'UTC',
    updated_at             TEXT NOT NULL,
    glass_preset           TEXT NOT NULL DEFAULT 'smoked_obsidian'
                           CHECK (glass_preset IN ('smoked_obsidian','warm_paper','graphite_frost','stone_studio')),
    glass_uniforms_json    TEXT NOT NULL,
    quality_tier_override  TEXT NOT NULL DEFAULT 'auto'
                           CHECK (quality_tier_override IN ('auto','tier1','tier2','tier3')),
    ascii_mode             INTEGER NOT NULL DEFAULT 1 CHECK (ascii_mode IN (0, 1)),
    strict_offline         INTEGER NOT NULL DEFAULT 0 CHECK (strict_offline IN (0, 1)),
    close_behavior         TEXT NOT NULL DEFAULT 'minimize_to_tray'
                           CHECK (close_behavior IN ('minimize_to_tray','quit')),
    start_with_windows     INTEGER NOT NULL DEFAULT 0 CHECK (start_with_windows IN (0, 1)),
    global_hotkey          TEXT NOT NULL DEFAULT 'Ctrl+Shift+R',
    quiet_hours_start      TEXT,
    quiet_hours_end        TEXT,
    tutorial_step          TEXT NOT NULL DEFAULT 'step1_add_first_bill',
    CHECK (hours_enabled = 0 OR hourly_rate_minor IS NOT NULL)
);

CREATE TABLE IF NOT EXISTS alert_logs (
    id                   TEXT PRIMARY KEY,
    subscription_id      TEXT NOT NULL REFERENCES subscriptions(id) ON DELETE CASCADE,
    alert_type           TEXT NOT NULL CHECK (alert_type IN ('renewal_3d', 'trial_bomb_3d', 'trial_bomb_1d')),
    target_billing_date  TEXT NOT NULL,
    channel              TEXT NOT NULL DEFAULT 'win_toast' CHECK (channel IN ('win_toast', 'email')),
    sent_at              TEXT NOT NULL,
    snoozed_until        TEXT,
    UNIQUE (subscription_id, alert_type, target_billing_date, channel)
);

CREATE INDEX IF NOT EXISTS idx_alert_logs_sent ON alert_logs (sent_at DESC);

CREATE TABLE IF NOT EXISTS fx_cache (
    base_currency  TEXT PRIMARY KEY CHECK (base_currency = 'USD'),
    as_of_date     TEXT NOT NULL,
    fetched_at     TEXT NOT NULL,
    source         TEXT NOT NULL CHECK (source IN ('live', 'cache', 'bundled_offline')),
    rates_json     TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS sync_queue (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    entity_type   TEXT NOT NULL CHECK (entity_type IN ('subscription', 'user_settings')),
    entity_id     TEXT NOT NULL,
    op            TEXT NOT NULL CHECK (op IN ('upsert', 'delete')),
    payload_json  TEXT NOT NULL,
    queued_at     TEXT NOT NULL,
    attempts      INTEGER NOT NULL DEFAULT 0,
    last_error    TEXT,
    UNIQUE (entity_type, entity_id)
);
"#;

const MIGRATION_V2_DDL: &str = r#"
CREATE TABLE user_settings_v2 (
    id                     INTEGER PRIMARY KEY CHECK (id = 1),
    home_currency          TEXT NOT NULL DEFAULT 'USD' CHECK (length(home_currency) = 3),
    theme                  TEXT NOT NULL DEFAULT 'cockpit' CHECK (theme IN ('paper', 'cockpit')),
    hourly_rate_minor      INTEGER CHECK (hourly_rate_minor IS NULL OR hourly_rate_minor > 0),
    hours_enabled          INTEGER NOT NULL DEFAULT 0 CHECK (hours_enabled IN (0, 1)),
    alerts_enabled         INTEGER NOT NULL DEFAULT 0 CHECK (alerts_enabled IN (0, 1)),
    alert_email            TEXT,
    timezone               TEXT NOT NULL DEFAULT 'UTC',
    updated_at             TEXT NOT NULL,
    glass_preset           TEXT NOT NULL DEFAULT 'liquid_glass'
                           CHECK (glass_preset IN ('liquid_glass','smoked_obsidian','warm_paper','stone_studio')),
    glass_uniforms_json    TEXT NOT NULL,
    glass_accent           TEXT NOT NULL DEFAULT 'liquid_glass'
                           CHECK (glass_accent IN ('liquid_glass','coral','sage','sky','amber')),
    radar_backdrop         INTEGER NOT NULL DEFAULT 0 CHECK (radar_backdrop IN (0, 1)),
    text_scale             TEXT NOT NULL DEFAULT 'normal'
                           CHECK (text_scale IN ('normal','large')),
    quality_tier_override  TEXT NOT NULL DEFAULT 'auto'
                           CHECK (quality_tier_override IN ('auto','tier1','tier2','tier3')),
    ascii_mode             INTEGER NOT NULL DEFAULT 1 CHECK (ascii_mode IN (0, 1)),
    strict_offline         INTEGER NOT NULL DEFAULT 0 CHECK (strict_offline IN (0, 1)),
    close_behavior         TEXT NOT NULL DEFAULT 'minimize_to_tray'
                           CHECK (close_behavior IN ('minimize_to_tray','quit')),
    start_with_windows     INTEGER NOT NULL DEFAULT 0 CHECK (start_with_windows IN (0, 1)),
    global_hotkey          TEXT NOT NULL DEFAULT 'Ctrl+Shift+R',
    quiet_hours_start      TEXT,
    quiet_hours_end        TEXT,
    tutorial_step          TEXT NOT NULL DEFAULT 'step1_add_first_bill',
    CHECK (hours_enabled = 0 OR hourly_rate_minor IS NOT NULL)
);

INSERT INTO user_settings_v2 (
    id, home_currency, theme, hourly_rate_minor, hours_enabled,
    alerts_enabled, alert_email, timezone, updated_at,
    glass_preset, glass_uniforms_json, glass_accent, radar_backdrop, text_scale,
    quality_tier_override, ascii_mode, strict_offline, close_behavior,
    start_with_windows, global_hotkey, quiet_hours_start, quiet_hours_end, tutorial_step
)
SELECT
    id, home_currency, theme, hourly_rate_minor, hours_enabled,
    alerts_enabled, alert_email, timezone, updated_at,
    CASE WHEN glass_preset = 'graphite_frost' THEN 'liquid_glass' ELSE glass_preset END,
    glass_uniforms_json, 'liquid_glass', 0, 'normal',
    quality_tier_override, ascii_mode, strict_offline, close_behavior,
    start_with_windows, global_hotkey, quiet_hours_start, quiet_hours_end, tutorial_step
FROM user_settings;

DROP TABLE user_settings;
ALTER TABLE user_settings_v2 RENAME TO user_settings;
"#;

const MIGRATION_V3_DDL: &str = r#"
CREATE TABLE IF NOT EXISTS subscriptions (
    id                TEXT PRIMARY KEY,
    name              TEXT NOT NULL CHECK (length(trim(name)) BETWEEN 1 AND 80),
    service_slug      TEXT,
    category          TEXT NOT NULL CHECK (category IN (
                        'streaming','music','ai','productivity','cloud','telecom',
                        'gaming','fitness','news','shopping','other'
                      )),
    amount_minor      INTEGER NOT NULL CHECK (amount_minor >= 0),
    currency_code     TEXT NOT NULL CHECK (length(currency_code) = 3),
    cycle_json        TEXT NOT NULL,
    status_json       TEXT NOT NULL,
    cancel_url        TEXT CHECK (cancel_url IS NULL OR cancel_url LIKE 'http://%' OR cancel_url LIKE 'https://%'),
    cancel_steps_hint TEXT CHECK (cancel_steps_hint IS NULL OR length(cancel_steps_hint) <= 300),
    notes             TEXT NOT NULL DEFAULT '' CHECK (length(notes) <= 500),
    brand_color       TEXT NOT NULL CHECK (length(brand_color) = 7 AND brand_color LIKE '#%'),
    created_at        TEXT NOT NULL,
    updated_at        TEXT NOT NULL,
    deleted_at        TEXT
);

CREATE TABLE subscriptions_v3 (
    id                TEXT PRIMARY KEY,
    name              TEXT NOT NULL CHECK (length(trim(name)) BETWEEN 1 AND 80),
    service_slug      TEXT,
    category          TEXT NOT NULL CHECK (category IN (
                        'streaming','music','ai','productivity','cloud','telecom',
                        'gaming','fitness','news','shopping','housing','utilities',
                        'family','insurance','transport','other'
                      )),
    amount_minor      INTEGER NOT NULL CHECK (amount_minor >= 0),
    currency_code     TEXT NOT NULL CHECK (length(currency_code) = 3),
    cycle_json        TEXT NOT NULL,
    status_json       TEXT NOT NULL,
    cancel_url        TEXT CHECK (cancel_url IS NULL OR cancel_url LIKE 'http://%' OR cancel_url LIKE 'https://%'),
    cancel_steps_hint TEXT CHECK (cancel_steps_hint IS NULL OR length(cancel_steps_hint) <= 300),
    notes             TEXT NOT NULL DEFAULT '' CHECK (length(notes) <= 500),
    brand_color       TEXT NOT NULL CHECK (length(brand_color) = 7 AND brand_color LIKE '#%'),
    created_at        TEXT NOT NULL,
    updated_at        TEXT NOT NULL,
    deleted_at        TEXT
);

INSERT INTO subscriptions_v3 (
    id, name, service_slug, category, amount_minor, currency_code,
    cycle_json, status_json, cancel_url, cancel_steps_hint, notes,
    brand_color, created_at, updated_at, deleted_at
)
SELECT
    id, name, service_slug, category, amount_minor, currency_code,
    cycle_json, status_json, cancel_url, cancel_steps_hint, notes,
    brand_color, created_at, updated_at, deleted_at
FROM subscriptions;

DROP TABLE subscriptions;
ALTER TABLE subscriptions_v3 RENAME TO subscriptions;

CREATE INDEX IF NOT EXISTS idx_subscriptions_updated ON subscriptions (updated_at DESC);
CREATE INDEX IF NOT EXISTS idx_subscriptions_active ON subscriptions (id) WHERE deleted_at IS NULL;

ALTER TABLE user_settings
    ADD COLUMN auto_check_updates INTEGER NOT NULL DEFAULT 1 CHECK (auto_check_updates IN (0, 1));

UPDATE user_settings
SET ascii_mode = 0,
    quality_tier_override = 'auto';
"#;

const MIGRATION_V4_DDL: &str = r#"
CREATE TABLE IF NOT EXISTS alert_logs (
    id                   TEXT PRIMARY KEY,
    subscription_id      TEXT NOT NULL REFERENCES subscriptions(id) ON DELETE CASCADE,
    alert_type           TEXT NOT NULL CHECK (alert_type IN ('renewal_3d', 'trial_bomb_3d', 'trial_bomb_1d')),
    target_billing_date  TEXT NOT NULL,
    channel              TEXT NOT NULL DEFAULT 'win_toast' CHECK (channel IN ('win_toast', 'email')),
    sent_at              TEXT NOT NULL,
    snoozed_until        TEXT,
    UNIQUE (subscription_id, alert_type, target_billing_date, channel)
);

ALTER TABLE user_settings ADD COLUMN onboarding_step TEXT NOT NULL DEFAULT 'completed'
    CHECK (onboarding_step IN ('pick_currency','pick_theme','first_bill','completed','skipped'));
ALTER TABLE user_settings ADD COLUMN payday_split_enabled INTEGER NOT NULL DEFAULT 0 CHECK (payday_split_enabled IN (0,1));
ALTER TABLE user_settings ADD COLUMN payday_day_a INTEGER NOT NULL DEFAULT 15 CHECK (payday_day_a BETWEEN 1 AND 31);
ALTER TABLE user_settings ADD COLUMN payday_day_b INTEGER NOT NULL DEFAULT 30 CHECK (payday_day_b BETWEEN 1 AND 31);
ALTER TABLE user_settings ADD COLUMN still_using_prompts INTEGER NOT NULL DEFAULT 1 CHECK (still_using_prompts IN (0,1));
ALTER TABLE user_settings ADD COLUMN privacy_frost INTEGER NOT NULL DEFAULT 0 CHECK (privacy_frost IN (0,1));

CREATE TABLE alert_logs_v4 (
    id                   TEXT PRIMARY KEY,
    subscription_id      TEXT NOT NULL REFERENCES subscriptions(id) ON DELETE CASCADE,
    alert_type           TEXT NOT NULL CHECK (alert_type IN ('renewal_3d','trial_bomb_3d','trial_bomb_1d','still_using_keep')),
    target_billing_date  TEXT NOT NULL,
    channel              TEXT NOT NULL DEFAULT 'win_toast' CHECK (channel IN ('win_toast','email','android_notif','in_app')),
    sent_at              TEXT NOT NULL,
    snoozed_until        TEXT,
    UNIQUE (subscription_id, alert_type, target_billing_date, channel)
);
INSERT INTO alert_logs_v4
    SELECT id, subscription_id, alert_type, target_billing_date, channel, sent_at, snoozed_until
    FROM alert_logs;
DROP TABLE alert_logs;
ALTER TABLE alert_logs_v4 RENAME TO alert_logs;
CREATE INDEX IF NOT EXISTS idx_alert_logs_sent ON alert_logs (sent_at DESC);
"#;

pub fn apply_migrations(conn: &mut Connection) -> Result<i64, MigrationError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
            version     INTEGER PRIMARY KEY,
            applied_at  TEXT NOT NULL
        );",
    )?;

    let current: i64 = conn.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
        [],
        |row| row.get(0),
    )?;

    if current < 1 {
        let tx = conn.transaction()?;
        tx.execute_batch(MIGRATION_V1_DDL)?;
        let now = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
        tx.execute(
            "INSERT INTO schema_migrations (version, applied_at) VALUES (?1, ?2)",
            params![1_i64, now],
        )?;
        tx.commit()?;
    }

    if current < 2 {
        let tx = conn.transaction()?;
        tx.execute_batch(MIGRATION_V2_DDL)?;
        let now = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
        tx.execute(
            "INSERT INTO schema_migrations (version, applied_at) VALUES (?1, ?2)",
            params![2_i64, now],
        )?;
        tx.commit()?;
    }

    if current < 3 {
        // Must be disabled OUTSIDE the transaction so DROP TABLE subscriptions
        // does not trigger ON DELETE CASCADE on alert_logs.
        conn.execute_batch("PRAGMA foreign_keys = OFF;")?;
        let res: Result<(), MigrationError> = (|| {
            let tx = conn.transaction()?;
            tx.execute_batch(MIGRATION_V3_DDL)?;
            let fk_violations: i64 =
                tx.query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |row| {
                    row.get(0)
                })?;
            if fk_violations != 0 {
                return Err(MigrationError::ForeignKeyViolation(fk_violations));
            }
            let now = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
            tx.execute(
                "INSERT INTO schema_migrations (version, applied_at) VALUES (?1, ?2)",
                params![3_i64, now],
            )?;
            tx.commit()?;
            Ok(())
        })();
        let reenable = conn.execute_batch("PRAGMA foreign_keys = ON;");
        res?;
        reenable?;
    }

    if current < 4 {
        conn.execute_batch("PRAGMA foreign_keys = OFF;")?;
        let res: Result<(), MigrationError> = (|| {
            let tx = conn.transaction()?;
            tx.execute_batch(MIGRATION_V4_DDL)?;
            let fk_violations: i64 =
                tx.query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |row| {
                    row.get(0)
                })?;
            if fk_violations != 0 {
                return Err(MigrationError::ForeignKeyViolation(fk_violations));
            }
            let now = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
            tx.execute(
                "INSERT INTO schema_migrations (version, applied_at) VALUES (?1, ?2)",
                params![4_i64, now],
            )?;
            tx.commit()?;
            Ok(())
        })();
        let reenable = conn.execute_batch("PRAGMA foreign_keys = ON;");
        res?;
        reenable?;
    }

    let final_version: i64 = conn.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
        [],
        |row| row.get(0),
    )?;
    Ok(final_version)
}
