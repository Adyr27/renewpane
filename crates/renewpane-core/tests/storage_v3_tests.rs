use std::fs;

use renewpane_core::domain::ids::{
    HexColor, IsoCurrencyCode, IsoDate, IsoTimestamp, MinorUnitAmount, SafeHttpUrl, ServiceSlug,
    SubscriptionId,
};
use renewpane_core::domain::settings::{GlassUniformConfig, QualityTierOverride, UserSettings};
use renewpane_core::domain::subscription::{
    BillingCycle, CustomIntervalUnit, ServiceCategory, Subscription, SubscriptionStatus,
};
use renewpane_core::export::backup_json::{
    export_backup_json, parse_backup_json, BackupError, CURRENT_BACKUP_SCHEMA_VERSION,
};
use renewpane_core::storage::migrations::LATEST_SCHEMA_VERSION;
use renewpane_core::storage::sqlite_repo::{AlertType, SqliteRepo};

fn ts(s: &str) -> IsoTimestamp {
    IsoTimestamp::parse(s).unwrap()
}

fn date(s: &str) -> IsoDate {
    IsoDate::parse(s).unwrap()
}

fn curr(s: &str) -> IsoCurrencyCode {
    IsoCurrencyCode::parse(s).unwrap()
}

#[test]
fn migration_v2_to_v3_preserves_all_existing_rows_and_alert_logs() {
    let path = std::env::temp_dir().join(format!(
        "renewpane_v2_to_v3_{}.db",
        SubscriptionId::new_v4()
    ));

    let sub_id = SubscriptionId::new_v4();
    let alert_id = SubscriptionId::new_v4();

    {
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute_batch(
            "PRAGMA foreign_keys = ON;
            CREATE TABLE schema_migrations (
                version     INTEGER PRIMARY KEY,
                applied_at  TEXT NOT NULL
            );
            INSERT INTO schema_migrations (version, applied_at) VALUES (1, '2026-12-01T00:00:00.000Z');
            INSERT INTO schema_migrations (version, applied_at) VALUES (2, '2026-12-10T00:00:00.000Z');

            CREATE TABLE subscriptions (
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

            CREATE TABLE user_settings (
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

            CREATE TABLE alert_logs (
                id                   TEXT PRIMARY KEY,
                subscription_id      TEXT NOT NULL REFERENCES subscriptions(id) ON DELETE CASCADE,
                alert_type           TEXT NOT NULL CHECK (alert_type IN ('renewal_3d', 'trial_bomb_3d', 'trial_bomb_1d')),
                target_billing_date  TEXT NOT NULL,
                channel              TEXT NOT NULL DEFAULT 'win_toast' CHECK (channel IN ('win_toast', 'email')),
                sent_at              TEXT NOT NULL,
                snoozed_until        TEXT,
                UNIQUE (subscription_id, alert_type, target_billing_date, channel)
            );

            CREATE TABLE fx_cache (
                base_currency  TEXT PRIMARY KEY CHECK (base_currency = 'USD'),
                as_of_date     TEXT NOT NULL,
                fetched_at     TEXT NOT NULL,
                source         TEXT NOT NULL CHECK (source IN ('live', 'cache', 'bundled_offline')),
                rates_json     TEXT NOT NULL
            );

            CREATE TABLE sync_queue (
                id            INTEGER PRIMARY KEY AUTOINCREMENT,
                entity_type   TEXT NOT NULL CHECK (entity_type IN ('subscription', 'user_settings')),
                entity_id     TEXT NOT NULL,
                op            TEXT NOT NULL CHECK (op IN ('upsert', 'delete')),
                payload_json  TEXT NOT NULL,
                queued_at     TEXT NOT NULL,
                attempts      INTEGER NOT NULL DEFAULT 0,
                last_error    TEXT,
                UNIQUE (entity_type, entity_id)
            );",
        )
        .unwrap();

        conn.execute(
            "INSERT INTO subscriptions (
                id, name, service_slug, category, amount_minor, currency_code,
                cycle_json, status_json, cancel_url, cancel_steps_hint, notes,
                brand_color, created_at, updated_at, deleted_at
             ) VALUES (
                ?1, 'Adobe CC', 'adobe-cc', 'productivity', 0, 'USD',
                '{\"kind\":\"trial\",\"durationDays\":7,\"trialEndsOn\":\"2026-12-20\",\"postTrialCycle\":\"monthly\",\"postTrialAmountMinor\":5999}',
                '{\"kind\":\"active\"}',
                'https://account.adobe.com/plans', 'Cancel plan', 'Existing v2 trial',
                '#FF0000', '2026-12-01T00:00:00.000Z', '2026-12-01T00:00:00.000Z', NULL
             )",
            rusqlite::params![sub_id.to_string()],
        )
        .unwrap();

        conn.execute(
            "INSERT INTO alert_logs (
                id, subscription_id, alert_type, target_billing_date, channel, sent_at, snoozed_until
             ) VALUES (
                ?1, ?2, 'trial_bomb_3d', '2026-12-20', 'win_toast', '2026-12-17T09:00:00.000Z', NULL
             )",
            rusqlite::params![alert_id.to_string(), sub_id.to_string()],
        )
        .unwrap();

        let uniforms_json = serde_json::to_string(&GlassUniformConfig::default()).unwrap();
        conn.execute(
            "INSERT INTO user_settings (
                id, home_currency, theme, hourly_rate_minor, hours_enabled,
                alerts_enabled, alert_email, timezone, updated_at,
                glass_preset, glass_uniforms_json, glass_accent, radar_backdrop, text_scale,
                quality_tier_override, ascii_mode, strict_offline, close_behavior,
                start_with_windows, global_hotkey, quiet_hours_start, quiet_hours_end, tutorial_step
             ) VALUES (
                1, 'PHP', 'cockpit', NULL, 0,
                0, NULL, 'Asia/Manila', '2026-12-10T00:00:00.000Z',
                'liquid_glass', ?1, 'sage', 1, 'large',
                'tier3', 1, 0, 'minimize_to_tray',
                0, 'Ctrl+Shift+R', NULL, NULL, 'completed'
             )",
            rusqlite::params![uniforms_json],
        )
        .unwrap();
    }

    let repo = SqliteRepo::open(&path).unwrap();
    assert_eq!(LATEST_SCHEMA_VERSION, 4);
    assert_eq!(repo.schema_version().unwrap(), LATEST_SCHEMA_VERSION);

    // Existing v2 subscription survived & Trial deserializes with auto_renews: true
    let subs = repo.list_active_subscriptions().unwrap();
    assert_eq!(subs.len(), 1);
    assert_eq!(subs[0].id, sub_id);
    assert!(matches!(
        subs[0].cycle,
        BillingCycle::Trial {
            auto_renews: true,
            ..
        }
    ));

    // Existing alert_logs row survived (NOT wiped by ON DELETE CASCADE during subscriptions rebuild!)
    let should_send = repo
        .should_send_alert(
            sub_id,
            AlertType::TrialBomb3d,
            date("2026-12-20"),
            "win_toast",
            ts("2026-12-17T10:00:00Z"),
        )
        .unwrap();
    assert!(
        !should_send,
        "alert_logs row must survive v2->v3 migration so duplicate alert is suppressed"
    );

    // User settings survived, auto_check_updates defaults to true, and removed v1 toggles are unstuck
    let settings = repo.load_user_settings().unwrap().unwrap();
    assert_eq!(settings.synced.home_currency, curr("PHP"));
    assert!(settings.auto_check_updates);
    assert!(!settings.ascii_mode);
    assert_eq!(settings.quality_tier_override, QualityTierOverride::Auto);

    // Roundtrip auto_check_updates = false
    let mut updated_settings = settings;
    updated_settings.auto_check_updates = false;
    repo.save_user_settings(&updated_settings).unwrap();
    assert!(
        !repo
            .load_user_settings()
            .unwrap()
            .unwrap()
            .auto_check_updates
    );

    drop(repo);

    // Verify PRAGMA foreign_key_check is empty and foreign_keys = ON
    let raw_conn = rusqlite::Connection::open(&path).unwrap();
    let fk_violations: i64 = raw_conn
        .query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(fk_violations, 0);

    drop(raw_conn);
    let _ = fs::remove_file(&path);
}

#[test]
fn v3_accepts_new_real_life_categories_and_custom_interval_roundtrip() {
    let repo = SqliteRepo::open_in_memory().unwrap();

    for (idx, cat) in [
        ServiceCategory::Housing,
        ServiceCategory::Utilities,
        ServiceCategory::Family,
        ServiceCategory::Insurance,
        ServiceCategory::Transport,
    ]
    .into_iter()
    .enumerate()
    {
        let sub = Subscription {
            id: SubscriptionId::new_v4(),
            name: format!("Real Life Bill {idx}"),
            service_slug: None,
            category: cat,
            amount_minor: MinorUnitAmount::new(150000).unwrap(),
            currency_code: curr("PHP"),
            cycle: BillingCycle::CustomInterval {
                every: 2,
                unit: CustomIntervalUnit::Weeks,
                anchor_date: date("2026-12-15"),
            },
            status: SubscriptionStatus::Active,
            cancel_url: None,
            cancel_steps_hint: None,
            notes: String::new(),
            brand_color: HexColor::parse("#64748B").unwrap(),
            created_at: ts("2026-12-15T00:00:00Z"),
            updated_at: ts("2026-12-15T00:00:00Z"),
            deleted_at: None,
        };
        repo.upsert_subscription(&sub).unwrap();
    }

    let loaded = repo.list_active_subscriptions().unwrap();
    assert_eq!(loaded.len(), 5);
    assert!(matches!(
        loaded[0].cycle,
        BillingCycle::CustomInterval {
            every: 2,
            unit: CustomIntervalUnit::Weeks,
            ..
        }
    ));
}

#[test]
fn v3_rejects_invalid_custom_interval_zero() {
    let repo = SqliteRepo::open_in_memory().unwrap();
    let invalid = Subscription {
        id: SubscriptionId::new_v4(),
        name: "Bad Interval".to_string(),
        service_slug: None,
        category: ServiceCategory::Housing,
        amount_minor: MinorUnitAmount::new(1000).unwrap(),
        currency_code: curr("USD"),
        cycle: BillingCycle::CustomInterval {
            every: 0,
            unit: CustomIntervalUnit::Days,
            anchor_date: date("2026-12-15"),
        },
        status: SubscriptionStatus::Active,
        cancel_url: None,
        cancel_steps_hint: None,
        notes: String::new(),
        brand_color: HexColor::parse("#64748B").unwrap(),
        created_at: ts("2026-12-15T00:00:00Z"),
        updated_at: ts("2026-12-15T00:00:00Z"),
        deleted_at: None,
    };

    assert!(repo.upsert_subscription(&invalid).is_err());
}

#[test]
fn backup_json_imports_v1_and_v2_and_rejects_v3_or_invalid_cycle() {
    assert_eq!(CURRENT_BACKUP_SCHEMA_VERSION, 2);

    let now = ts("2026-12-15T00:00:00Z");
    let settings = UserSettings::default_new(now).synced;
    let sub = Subscription {
        id: SubscriptionId::new_v4(),
        name: "Rent".to_string(),
        service_slug: Some(ServiceSlug::parse("starlink").unwrap()),
        category: ServiceCategory::Housing,
        amount_minor: MinorUnitAmount::new(250000).unwrap(),
        currency_code: curr("PHP"),
        cycle: BillingCycle::CustomInterval {
            every: 2,
            unit: CustomIntervalUnit::Weeks,
            anchor_date: date("2026-12-15"),
        },
        status: SubscriptionStatus::Active,
        cancel_url: Some(SafeHttpUrl::parse("https://www.starlink.com/").unwrap()),
        cancel_steps_hint: None,
        notes: String::new(),
        brand_color: HexColor::parse("#64748B").unwrap(),
        created_at: now,
        updated_at: now,
        deleted_at: None,
    };

    // v2 export -> parse succeeds
    let v2_json = export_backup_json(&settings, std::slice::from_ref(&sub), now).unwrap();
    let parsed_v2 = parse_backup_json(&v2_json).unwrap();
    assert_eq!(parsed_v2.schema_version, 2);

    // v1 backup with legacy trial (no autoRenews) -> imports with auto_renews: true
    let v1_json = format!(
        r##"{{
            "schemaVersion": 1,
            "app": "renewpane",
            "exportedAt": "2026-12-13T00:00:00.000Z",
            "settings": {},
            "subscriptions": [{{
                "id": "{}",
                "name": "Legacy Trial",
                "serviceSlug": "adobe-cc",
                "category": "productivity",
                "amountMinor": 0,
                "currencyCode": "USD",
                "cycle": {{
                    "kind": "trial",
                    "durationDays": 7,
                    "trialEndsOn": "2026-12-20",
                    "postTrialCycle": "monthly",
                    "postTrialAmountMinor": 5999
                }},
                "status": {{"kind": "active"}},
                "cancelUrl": "https://account.adobe.com/plans",
                "cancelStepsHint": null,
                "notes": "",
                "brandColor": "#FF0000",
                "createdAt": "2026-12-13T00:00:00.000Z",
                "updatedAt": "2026-12-13T00:00:00.000Z",
                "deletedAt": null
            }}]
        }}"##,
        serde_json::to_string(&settings).unwrap(),
        SubscriptionId::new_v4()
    );
    let parsed_v1 = parse_backup_json(&v1_json).unwrap();
    assert_eq!(parsed_v1.schema_version, 1);
    assert!(matches!(
        parsed_v1.subscriptions[0].cycle,
        BillingCycle::Trial {
            auto_renews: true,
            ..
        }
    ));

    // Reject schemaVersion 3 and 0
    let v3_json = v2_json.replace("\"schemaVersion\": 2", "\"schemaVersion\": 3");
    assert!(matches!(
        parse_backup_json(&v3_json),
        Err(BackupError::UnsupportedSchemaVersion(3))
    ));
    let v0_json = v2_json.replace("\"schemaVersion\": 2", "\"schemaVersion\": 0");
    assert!(matches!(
        parse_backup_json(&v0_json),
        Err(BackupError::UnsupportedSchemaVersion(0))
    ));

    // Reject every: 0 custom interval in backup
    let bad_cycle_json = v2_json.replace("\"every\": 2", "\"every\": 0");
    assert!(matches!(
        parse_backup_json(&bad_cycle_json),
        Err(BackupError::InvalidBillingCycle { .. })
    ));
}
