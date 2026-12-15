use std::fs;
use std::path::PathBuf;

use renewpane_core::domain::ids::{
    HexColor, IsoCurrencyCode, IsoDate, IsoTimestamp, MinorUnitAmount, SubscriptionId,
};
use renewpane_core::domain::settings::UserSettings;
use renewpane_core::domain::subscription::{
    BillingCycle, ServiceCategory, Subscription, SubscriptionStatus,
};
use renewpane_core::export::backup_json::{
    export_backup_json, import_and_merge_backup, parse_backup_json, BackupError,
};
use renewpane_core::storage::legacy_migration::{
    migrate_legacy_db_if_needed, resolve_legacy_db_path, LegacyMigrationOutcome,
};
use renewpane_core::storage::sqlite_repo::SqliteRepo;

fn temp_dir_root(label: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "renewpane_legacy_migration_{}_{}",
        label,
        SubscriptionId::new_v4()
    ))
}

fn sample_sub(name: &str, amount_minor: i64, currency: &str) -> Subscription {
    let now = IsoTimestamp::parse("2026-12-15T10:00:00Z").unwrap();
    Subscription {
        id: SubscriptionId::new_v4(),
        name: name.to_string(),
        service_slug: None,
        category: ServiceCategory::Streaming,
        amount_minor: MinorUnitAmount::new(amount_minor).unwrap(),
        currency_code: IsoCurrencyCode::parse(currency).unwrap(),
        cycle: BillingCycle::Monthly {
            day_of_month: 15,
            anchor_date: IsoDate::parse("2026-12-15").unwrap(),
        },
        status: SubscriptionStatus::Active,
        cancel_url: None,
        cancel_steps_hint: None,
        notes: String::new(),
        brand_color: HexColor::parse("#1F1E1C").unwrap(),
        created_at: now,
        updated_at: now,
        deleted_at: None,
    }
}

#[test]
fn legacy_db_path_resolves_under_subradar_folder() {
    let path = resolve_legacy_db_path();
    assert!(
        path.ends_with("SubRadar\\subradar.db") || path.ends_with("SubRadar/subradar.db"),
        "unexpected legacy db path: {}",
        path.display()
    );
}

#[test]
fn migrates_legacy_db_safely_when_new_db_missing_and_keeps_legacy_intact() {
    let root = temp_dir_root("copy");
    let legacy_db = root.join("SubRadar").join("subradar.db");
    let new_db = root.join("Renewpane").join("renewpane.db");

    {
        let repo = SqliteRepo::open(&legacy_db).unwrap();
        let sub = sample_sub("Legacy Netflix", 1599, "USD");
        repo.upsert_subscription(&sub).unwrap();
        let mut settings =
            UserSettings::default_new(IsoTimestamp::parse("2026-12-15T10:00:00Z").unwrap());
        settings.synced.home_currency = IsoCurrencyCode::parse("PHP").unwrap();
        settings.start_with_windows = true;
        repo.save_user_settings(&settings).unwrap();
    }

    assert!(legacy_db.exists());
    assert!(!new_db.exists());

    let outcome = migrate_legacy_db_if_needed(&legacy_db, &new_db).unwrap();
    assert_eq!(outcome, LegacyMigrationOutcome::Migrated);
    assert!(new_db.exists(), "migrated database must exist at new path");
    assert!(
        legacy_db.exists(),
        "legacy database must remain intact as backup"
    );

    let migrated_repo = SqliteRepo::open(&new_db).unwrap();
    let migrated_subs = migrated_repo.list_active_subscriptions().unwrap();
    assert_eq!(migrated_subs.len(), 1);
    assert_eq!(migrated_subs[0].name, "Legacy Netflix");
    let migrated_settings = migrated_repo.load_user_settings().unwrap().unwrap();
    assert_eq!(migrated_settings.synced.home_currency.as_str(), "PHP");
    assert!(migrated_settings.start_with_windows);

    let legacy_repo = SqliteRepo::open(&legacy_db).unwrap();
    let legacy_subs = legacy_repo.list_active_subscriptions().unwrap();
    assert_eq!(legacy_subs.len(), 1);
    assert_eq!(legacy_subs[0].name, "Legacy Netflix");

    drop(migrated_repo);
    drop(legacy_repo);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn does_not_overwrite_existing_new_db() {
    let root = temp_dir_root("no_overwrite");
    let legacy_db = root.join("SubRadar").join("subradar.db");
    let new_db = root.join("Renewpane").join("renewpane.db");

    {
        let legacy_repo = SqliteRepo::open(&legacy_db).unwrap();
        legacy_repo
            .upsert_subscription(&sample_sub("Old SubRadar Bill", 999, "USD"))
            .unwrap();

        let new_repo = SqliteRepo::open(&new_db).unwrap();
        new_repo
            .upsert_subscription(&sample_sub("Existing Renewpane Bill", 1999, "USD"))
            .unwrap();
    }

    let outcome = migrate_legacy_db_if_needed(&legacy_db, &new_db).unwrap();
    assert_eq!(outcome, LegacyMigrationOutcome::TargetAlreadyExists);

    let new_repo = SqliteRepo::open(&new_db).unwrap();
    let subs = new_repo.list_active_subscriptions().unwrap();
    assert_eq!(subs.len(), 1);
    assert_eq!(subs[0].name, "Existing Renewpane Bill");

    drop(new_repo);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn returns_no_legacy_db_when_nothing_to_migrate() {
    let root = temp_dir_root("missing");
    let legacy_db = root.join("SubRadar").join("subradar.db");
    let new_db = root.join("Renewpane").join("renewpane.db");

    let outcome = migrate_legacy_db_if_needed(&legacy_db, &new_db).unwrap();
    assert_eq!(outcome, LegacyMigrationOutcome::NoLegacyDb);
    assert!(!new_db.exists());
}

#[test]
fn imports_legacy_subradar_json_backups_v1_and_v2_and_exports_renewpane() {
    let now = IsoTimestamp::parse("2026-12-15T12:00:00Z").unwrap();
    let sub_id = SubscriptionId::new_v4();

    let legacy_v2_json = format!(
        r##"{{
            "schemaVersion": 2,
            "app": "subradar",
            "exportedAt": "2026-12-15T12:00:00.000Z",
            "settings": {{
                "homeCurrency": "PHP",
                "theme": "cockpit",
                "hoursOfWork": {{ "enabled": false, "hourlyRateMinor": null }},
                "alerts": {{ "enabled": false, "email": null, "timezone": "UTC" }},
                "updatedAt": "2026-12-15T12:00:00.000Z"
            }},
            "subscriptions": [{{
                "id": "{sub_id}",
                "name": "Legacy SubRadar Export",
                "serviceSlug": null,
                "category": "streaming",
                "amountMinor": 54900,
                "currencyCode": "PHP",
                "cycle": {{
                    "kind": "monthly",
                    "dayOfMonth": 15,
                    "anchorDate": "2026-12-15"
                }},
                "status": {{ "kind": "active" }},
                "cancelUrl": "https://www.netflix.com/cancelplan",
                "cancelStepsHint": null,
                "notes": "",
                "brandColor": "#E50914",
                "createdAt": "2026-12-15T12:00:00.000Z",
                "updatedAt": "2026-12-15T12:00:00.000Z",
                "deletedAt": null
            }}]
        }}"##
    );

    let parsed_v2 = parse_backup_json(&legacy_v2_json).unwrap();
    assert_eq!(parsed_v2.app, "subradar");
    assert_eq!(parsed_v2.subscriptions[0].name, "Legacy SubRadar Export");

    let current_settings = UserSettings::default_new(now).synced;
    let merged = import_and_merge_backup(&legacy_v2_json, &[], &current_settings).unwrap();
    assert_eq!(merged.merged_subscriptions.len(), 1);
    assert_eq!(
        merged.merged_subscriptions[0].name,
        "Legacy SubRadar Export"
    );

    let legacy_v1_json = format!(
        r##"{{
            "schemaVersion": 1,
            "app": "subradar",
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
        serde_json::to_string(&current_settings).unwrap(),
        SubscriptionId::new_v4()
    );
    let parsed_v1 = parse_backup_json(&legacy_v1_json).unwrap();
    assert_eq!(parsed_v1.schema_version, 1);
    assert_eq!(parsed_v1.app, "subradar");

    let exported =
        export_backup_json(&current_settings, &merged.merged_subscriptions, now).unwrap();
    let parsed_new = parse_backup_json(&exported).unwrap();
    assert_eq!(parsed_new.app, "renewpane");

    let bad_app = exported.replace("\"app\": \"renewpane\"", "\"app\": \"unknown-app\"");
    assert!(matches!(
        parse_backup_json(&bad_app),
        Err(BackupError::InvalidApp(_))
    ));
}

#[test]
fn migrates_legacy_db_with_wal_sidecar_cleanly() {
    let root = temp_dir_root("wal");
    let legacy_db = root.join("SubRadar").join("subradar.db");
    let new_db = root.join("Renewpane").join("renewpane.db");

    // Open in WAL mode and keep handle alive during migration so `-wal` exists on disk.
    let legacy_repo = SqliteRepo::open(&legacy_db).unwrap();
    legacy_repo
        .upsert_subscription(&sample_sub("WAL-Backed Bill", 2999, "USD"))
        .unwrap();

    let outcome = migrate_legacy_db_if_needed(&legacy_db, &new_db).unwrap();
    assert_eq!(outcome, LegacyMigrationOutcome::Migrated);

    let migrated_repo = SqliteRepo::open(&new_db).unwrap();
    let subs = migrated_repo.list_active_subscriptions().unwrap();
    assert_eq!(subs.len(), 1);
    assert_eq!(subs[0].name, "WAL-Backed Bill");

    drop(migrated_repo);
    drop(legacy_repo);
    let _ = fs::remove_dir_all(&root);
}
