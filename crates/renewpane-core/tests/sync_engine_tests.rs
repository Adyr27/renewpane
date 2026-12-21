use std::fs;

use renewpane_core::crypto::parse_recovery_mnemonic;
use renewpane_core::domain::ids::{
    HexColor, IsoCurrencyCode, IsoDate, IsoTimestamp, MinorUnitAmount, SubscriptionId,
};
use renewpane_core::domain::settings::{GlassAccentId, SurfaceStyle, ThemeMode, UserSettings};
use renewpane_core::domain::subscription::{
    BillingCycle, ServiceCategory, Subscription, SubscriptionStatus,
};
use renewpane_core::storage::migrations::LATEST_SCHEMA_VERSION;
use renewpane_core::storage::sqlite_repo::{AlertType, SqliteRepo};
use renewpane_core::sync::folder::{merge_vault_bytes, sync_vault_file, VAULT_FILE_NAME};
use renewpane_core::sync::merge::merge_vault_snapshots;
use renewpane_core::sync::payload::{
    build_vault_payload_from_repo, SyncSubscription, VaultPayload, VaultSettings,
    VAULT_PAYLOAD_SCHEMA_VERSION,
};
use renewpane_core::sync::webdav::validate_webdav_url;
use renewpane_core::sync::wifi::{is_rfc1918_ipv4, parse_sync_uri, start_wifi_host};
use renewpane_core::sync::SyncError;

const TEST_MNEMONIC: &str = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon art";

fn ts(s: &str) -> IsoTimestamp {
    IsoTimestamp::parse(s).unwrap()
}

fn sub_with(id: SubscriptionId, name: &str, amount: i64, upd: IsoTimestamp) -> Subscription {
    Subscription {
        id,
        name: name.to_string(),
        service_slug: None,
        category: ServiceCategory::Streaming,
        amount_minor: MinorUnitAmount::new(amount).unwrap(),
        currency_code: IsoCurrencyCode::parse("USD").unwrap(),
        cycle: BillingCycle::Monthly {
            day_of_month: 10,
            anchor_date: IsoDate::parse("2026-12-10").unwrap(),
        },
        status: SubscriptionStatus::Active,
        cancel_url: None,
        cancel_steps_hint: None,
        notes: String::new(),
        brand_color: HexColor::parse("#6E8A6A").unwrap(),
        created_at: ts("2026-12-01T00:00:00Z"),
        updated_at: upd,
        deleted_at: None,
    }
}

#[test]
fn migration_v4_to_v5_is_non_destructive_and_maps_presets_and_accent() {
    let path = std::env::temp_dir().join(format!(
        "renewpane_v4_to_v5_{}.db",
        SubscriptionId::new_v4()
    ));
    let sub_id = SubscriptionId::new_v4();
    let alert_id = SubscriptionId::new_v4();
    let uniforms_json =
        serde_json::to_string(&renewpane_core::domain::settings::GlassUniformConfig::default())
            .unwrap();

    {
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute_batch(
            "CREATE TABLE schema_migrations (version INTEGER PRIMARY KEY, applied_at TEXT NOT NULL);
             INSERT INTO schema_migrations VALUES (1, '2026-12-01T00:00:00Z');
             INSERT INTO schema_migrations VALUES (2, '2026-12-05T00:00:00Z');
             INSERT INTO schema_migrations VALUES (3, '2026-12-10T00:00:00Z');
             INSERT INTO schema_migrations VALUES (4, '2026-12-15T00:00:00Z');
             CREATE TABLE subscriptions (
                 id TEXT PRIMARY KEY,
                 name TEXT NOT NULL,
                 service_slug TEXT,
                 category TEXT NOT NULL,
                 amount_minor INTEGER NOT NULL,
                 currency_code TEXT NOT NULL,
                 cycle_json TEXT NOT NULL,
                 status_json TEXT NOT NULL,
                 cancel_url TEXT,
                 cancel_steps_hint TEXT,
                 notes TEXT NOT NULL DEFAULT '',
                 brand_color TEXT NOT NULL,
                 created_at TEXT NOT NULL,
                 updated_at TEXT NOT NULL,
                 deleted_at TEXT
             );
             CREATE TABLE user_settings (
                 id INTEGER PRIMARY KEY CHECK (id = 1),
                 home_currency TEXT NOT NULL DEFAULT 'USD',
                 theme TEXT NOT NULL DEFAULT 'cockpit',
                 hourly_rate_minor INTEGER,
                 hours_enabled INTEGER NOT NULL DEFAULT 0,
                 alerts_enabled INTEGER NOT NULL DEFAULT 0,
                 alert_email TEXT,
                 timezone TEXT NOT NULL DEFAULT 'UTC',
                 updated_at TEXT NOT NULL,
                 glass_preset TEXT NOT NULL DEFAULT 'warm_paper',
                 glass_uniforms_json TEXT NOT NULL,
                 glass_accent TEXT NOT NULL DEFAULT 'liquid_glass',
                 radar_backdrop INTEGER NOT NULL DEFAULT 0,
                 text_scale TEXT NOT NULL DEFAULT 'normal',
                 quality_tier_override TEXT NOT NULL DEFAULT 'auto',
                 ascii_mode INTEGER NOT NULL DEFAULT 0,
                 strict_offline INTEGER NOT NULL DEFAULT 0,
                 close_behavior TEXT NOT NULL DEFAULT 'minimize_to_tray',
                 start_with_windows INTEGER NOT NULL DEFAULT 0,
                 global_hotkey TEXT NOT NULL DEFAULT 'Ctrl+Shift+R',
                 quiet_hours_start TEXT,
                 quiet_hours_end TEXT,
                 tutorial_step TEXT NOT NULL DEFAULT 'completed',
                 auto_check_updates INTEGER NOT NULL DEFAULT 1,
                 onboarding_step TEXT NOT NULL DEFAULT 'completed',
                 payday_split_enabled INTEGER NOT NULL DEFAULT 0,
                 payday_day_a INTEGER NOT NULL DEFAULT 15,
                 payday_day_b INTEGER NOT NULL DEFAULT 30,
                 still_using_prompts INTEGER NOT NULL DEFAULT 1,
                 privacy_frost INTEGER NOT NULL DEFAULT 0
             );
             CREATE TABLE alert_logs (
                 id TEXT PRIMARY KEY,
                 subscription_id TEXT NOT NULL REFERENCES subscriptions(id) ON DELETE CASCADE,
                 alert_type TEXT NOT NULL,
                 target_billing_date TEXT NOT NULL,
                 channel TEXT NOT NULL,
                 sent_at TEXT NOT NULL,
                 snoozed_until TEXT,
                 UNIQUE (subscription_id, alert_type, target_billing_date, channel)
             );
             CREATE TABLE fx_cache (
                 base_currency TEXT PRIMARY KEY,
                 as_of_date TEXT NOT NULL,
                 fetched_at TEXT NOT NULL,
                 source TEXT NOT NULL,
                 rates_json TEXT NOT NULL
             );
             CREATE TABLE sync_queue (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 entity_type TEXT NOT NULL,
                 entity_id TEXT NOT NULL,
                 op TEXT NOT NULL,
                 payload_json TEXT NOT NULL,
                 queued_at TEXT NOT NULL,
                 attempts INTEGER NOT NULL DEFAULT 0,
                 last_error TEXT,
                 UNIQUE (entity_type, entity_id)
             );",
        )
        .unwrap();

        let cycle_json = serde_json::to_string(&BillingCycle::Monthly {
            day_of_month: 20,
            anchor_date: IsoDate::parse("2026-12-20").unwrap(),
        })
        .unwrap();
        let status_json = serde_json::to_string(&SubscriptionStatus::Active).unwrap();
        conn.execute(
            "INSERT INTO subscriptions VALUES (?1, 'Spotify', 'spotify', 'music', 14900, 'PHP', ?2, ?3, NULL, NULL, '', '#1DB954', '2026-12-01T00:00:00.000Z', '2026-12-10T12:34:56.789Z', NULL)",
            rusqlite::params![sub_id.to_string(), cycle_json, status_json],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO alert_logs VALUES (?1, ?2, 'renewal_3d', '2026-12-20', 'win_toast', '2026-12-17T09:00:00Z', NULL)",
            rusqlite::params![alert_id.to_string(), sub_id.to_string()],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO user_settings (id, home_currency, theme, updated_at, glass_preset, glass_uniforms_json, glass_accent) VALUES (1, 'PHP', 'paper', '2026-12-12T08:00:00.000Z', 'warm_paper', ?1, 'liquid_glass')",
            rusqlite::params![uniforms_json],
        )
        .unwrap();
    }

    let repo = SqliteRepo::open(&path).unwrap();
    assert_eq!(LATEST_SCHEMA_VERSION, 5);
    assert_eq!(repo.schema_version().unwrap(), 5);

    let settings = repo.load_user_settings().unwrap().unwrap();
    assert_eq!(settings.theme_mode, ThemeMode::Light);
    assert_eq!(settings.surface_style, SurfaceStyle::LiquidGlass);
    assert_eq!(settings.glass_accent, GlassAccentId::ClearGlass);
    assert!(!settings.e2e_key_verified);
    assert!(!settings.sync_device_id.is_empty());
    assert_eq!(
        settings.settings_updated_at_ms,
        ts("2026-12-12T08:00:00.000Z").as_utc().timestamp_millis()
    );

    // Subscriptions backfilled exact updated_at_ms and device id
    let records = repo.list_all_sync_records().unwrap();
    assert_eq!(records.len(), 1);
    assert_eq!(
        records[0].1,
        ts("2026-12-10T12:34:56.789Z").as_utc().timestamp_millis()
    );
    assert_eq!(records[0].3, settings.sync_device_id);

    // alert_logs survived intact
    assert!(!repo
        .should_send_alert(
            sub_id,
            AlertType::Renewal3d,
            IsoDate::parse("2026-12-20").unwrap(),
            "win_toast",
            ts("2026-12-17T10:00:00Z")
        )
        .unwrap());

    drop(repo);
    let _ = fs::remove_file(&path);
}

#[test]
fn lww_merge_is_commutative_idempotent_and_preserves_tombstones() {
    let now = ts("2026-12-21T10:00:00.000Z");
    let t1 = ts("2026-12-21T09:00:00.000Z");
    let t2 = ts("2026-12-21T10:00:00.000Z");

    let id_common = SubscriptionId::new_v4();
    let id_only_a = SubscriptionId::new_v4();
    let id_only_b = SubscriptionId::new_v4();
    let id_tie = SubscriptionId::new_v4();

    let mut sa = UserSettings::default_new(t1);
    sa.sync_device_id = "dev-a".to_string();
    sa.settings_updated_at_ms = t1.as_utc().timestamp_millis();

    let mut sb = UserSettings::default_new(t2);
    sb.sync_device_id = "dev-b".to_string();
    sb.synced.home_currency = IsoCurrencyCode::parse("PHP").unwrap();
    sb.settings_updated_at_ms = t2.as_utc().timestamp_millis();

    let live_common = sub_with(id_common, "Netflix", 1599, t1);
    let mut tomb_common = sub_with(id_common, "Netflix", 1599, t2);
    tomb_common.deleted_at = Some(t2);

    let only_a = sub_with(id_only_a, "Only A", 500, t1);
    let only_b = sub_with(id_only_b, "Only B", 700, t1);

    // Same timestamp tie: tombstone MUST win over live record!
    let tie_live = sub_with(id_tie, "Zombie", 999, t1);
    let mut tie_tomb = sub_with(id_tie, "Zombie", 999, t1);
    tie_tomb.deleted_at = Some(t1);

    let payload_a = VaultPayload {
        schema_version: VAULT_PAYLOAD_SCHEMA_VERSION,
        app: "renewpane".to_string(),
        exported_at: now,
        exported_at_ms: now.as_utc().timestamp_millis(),
        device_id: "dev-a".to_string(),
        settings: VaultSettings::from_user_settings(&sa),
        subscriptions: vec![
            SyncSubscription::from_row(
                live_common,
                t1.as_utc().timestamp_millis(),
                None,
                "dev-a".into(),
            ),
            SyncSubscription::from_row(
                only_a,
                t1.as_utc().timestamp_millis(),
                None,
                "dev-a".into(),
            ),
            SyncSubscription::from_row(
                tie_live,
                t1.as_utc().timestamp_millis(),
                None,
                "dev-z".into(),
            ),
        ],
    };

    let payload_b = VaultPayload {
        schema_version: VAULT_PAYLOAD_SCHEMA_VERSION,
        app: "renewpane".to_string(),
        exported_at: now,
        exported_at_ms: now.as_utc().timestamp_millis(),
        device_id: "dev-b".to_string(),
        settings: VaultSettings::from_user_settings(&sb),
        subscriptions: vec![
            SyncSubscription::from_row(
                tomb_common,
                t2.as_utc().timestamp_millis(),
                Some(t2.as_utc().timestamp_millis()),
                "dev-b".into(),
            ),
            SyncSubscription::from_row(
                only_b,
                t1.as_utc().timestamp_millis(),
                None,
                "dev-b".into(),
            ),
            SyncSubscription::from_row(
                tie_tomb,
                t1.as_utc().timestamp_millis(),
                Some(t1.as_utc().timestamp_millis()),
                "dev-a".into(),
            ),
        ],
    };

    // Commutativity: merge(A, B) == merge(B, A)
    let ab = merge_vault_snapshots(&payload_a, &payload_b);
    let ba = merge_vault_snapshots(&payload_b, &payload_a);
    assert_eq!(ab.merged_subscriptions, ba.merged_subscriptions);
    assert_eq!(ab.merged_settings, ba.merged_settings);
    assert_eq!(ab.merged_subscriptions.len(), 4); // Tombstones preserved!

    let res_common = ab
        .merged_subscriptions
        .iter()
        .find(|r| r.subscription.id == id_common)
        .unwrap();
    assert!(res_common.is_deleted());

    let res_tie = ab
        .merged_subscriptions
        .iter()
        .find(|r| r.subscription.id == id_tie)
        .unwrap();
    assert!(
        res_tie.is_deleted(),
        "tombstone must win exact timestamp tie"
    );

    // Idempotency: merge(merged, merged) changes nothing
    let merged_p = VaultPayload {
        schema_version: VAULT_PAYLOAD_SCHEMA_VERSION,
        app: "renewpane".to_string(),
        exported_at: now,
        exported_at_ms: now.as_utc().timestamp_millis(),
        device_id: "dev-a".to_string(),
        settings: ab.merged_settings.clone(),
        subscriptions: ab.merged_subscriptions.clone(),
    };
    let idem = merge_vault_snapshots(&merged_p, &merged_p);
    assert!(!idem.local_changed);
    assert!(!idem.remote_changed);
    assert_eq!(idem.added, 0);
    assert_eq!(idem.updated, 0);
    assert_eq!(idem.deleted, 0);

    // Device-local settings MUST NOT be overwritten
    let mut local_prefs = sa.clone();
    local_prefs.global_hotkey = "Ctrl+Alt+X".to_string();
    local_prefs.strict_offline = true;
    local_prefs.e2e_key_verified = true;
    local_prefs.vault_folder_path = Some("C:\\Sync".to_string());
    let applied = ab.merged_settings.apply_onto_local(&local_prefs);
    assert_eq!(applied.synced.home_currency.as_str(), "PHP"); // synced!
    assert_eq!(applied.global_hotkey, "Ctrl+Alt+X"); // preserved!
    assert!(applied.strict_offline); // preserved!
    assert!(applied.e2e_key_verified); // preserved!
    assert_eq!(applied.vault_folder_path.as_deref(), Some("C:\\Sync")); // preserved!
}

#[test]
fn folder_vault_atomic_sync_and_merge_bytes_roundtrip() {
    let dir = std::env::temp_dir().join(format!(
        "renewpane_folder_sync_{}",
        SubscriptionId::new_v4()
    ));
    fs::create_dir_all(&dir).unwrap();

    let mnemonic = parse_recovery_mnemonic(TEST_MNEMONIC).unwrap();
    let now = ts("2026-12-21T10:00:00.000Z");

    let mut repo_a = SqliteRepo::open_in_memory().unwrap();
    let mut settings_a = UserSettings::default_new(now);
    repo_a.save_user_settings(&settings_a).unwrap();
    repo_a
        .upsert_subscription(&sub_with(
            SubscriptionId::new_v4(),
            "Device A Bill",
            999,
            now,
        ))
        .unwrap();

    // First push creates encrypted vault file atomically
    let o1 = sync_vault_file(&dir, &mnemonic, &mut repo_a, &mut settings_a, now).unwrap();
    assert!(o1.remote_changed);
    assert!(dir.join(VAULT_FILE_NAME).exists());

    // Second device syncs against same folder and receives Device A's bill
    let mut repo_b = SqliteRepo::open_in_memory().unwrap();
    let mut settings_b = UserSettings::default_new(now);
    repo_b.save_user_settings(&settings_b).unwrap();
    let b_bill_id = SubscriptionId::new_v4();
    repo_b
        .upsert_subscription(&sub_with(b_bill_id, "Device B Bill", 1999, now))
        .unwrap();

    let o2 = sync_vault_file(&dir, &mnemonic, &mut repo_b, &mut settings_b, now).unwrap();
    assert_eq!(o2.added, 1);
    assert_eq!(repo_b.list_active_subscriptions().unwrap().len(), 2);

    // Pure-bytes merge API for Android SAF works cleanly
    let local_p = build_vault_payload_from_repo(&repo_a, &settings_a, now).unwrap();
    let vault_bytes = fs::read(dir.join(VAULT_FILE_NAME)).unwrap();
    let (merged_bytes, o3, should_write) =
        merge_vault_bytes(Some(&vault_bytes), &mnemonic, &local_p).unwrap();
    assert_eq!(o3.added, 1);
    assert!(!should_write);
    assert!(merged_bytes.starts_with(b"RPNV"));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn webdav_url_validation_and_wifi_strict_offline_guards() {
    // Offline blocks everything
    assert!(matches!(
        validate_webdav_url("https://dav.example.com/dav", true),
        Err(SyncError::OfflineBlocked)
    ));
    let now = ts("2026-12-21T10:00:00.000Z");
    let repo = SqliteRepo::open_in_memory().unwrap();
    let settings = UserSettings::default_new(now);
    let payload = build_vault_payload_from_repo(&repo, &settings, now).unwrap();
    assert!(matches!(
        start_wifi_host(true, payload, 30),
        Err(SyncError::OfflineBlocked)
    ));

    // HTTPS allowed (and trailing slashes normalized)
    assert_eq!(
        validate_webdav_url("https://cloud.example.com/remote.php/webdav///", false).unwrap(),
        "https://cloud.example.com/remote.php/webdav"
    );

    // HTTP allowed ONLY on localhost / loopback / RFC1918 LAN
    let lan_url = format!(
        "http://{}:8080/dav",
        std::net::Ipv4Addr::new(192, 168, 1, 50)
    );
    assert!(validate_webdav_url(&lan_url, false).is_ok());
    assert!(validate_webdav_url("http://10.0.0.5/dav", false).is_ok());
    assert!(validate_webdav_url("http://127.0.0.1:8080/dav", false).is_ok());
    assert!(validate_webdav_url("http://localhost:8080/dav", false).is_ok());

    // Public HTTP, cloud metadata 169.254.0.0/16, embedded creds, javascript: REJECTED
    assert!(validate_webdav_url("http://dav.example.com/dav", false).is_err());
    assert!(validate_webdav_url("https://169.254.169.254/latest/meta-data", false).is_err());
    assert!(validate_webdav_url("http://169.254.169.254/latest", false).is_err());
    assert!(validate_webdav_url("https://user:pass@cloud.example.com/dav", false).is_err());
    assert!(validate_webdav_url("ftp://cloud.example.com/dav", false).is_err());

    // RFC1918 check
    assert!(is_rfc1918_ipv4(std::net::Ipv4Addr::new(192, 168, 1, 1)));
    assert!(is_rfc1918_ipv4("10.20.30.40".parse().unwrap()));
    assert!(is_rfc1918_ipv4("172.16.0.1".parse().unwrap()));
    assert!(!is_rfc1918_ipv4("8.8.8.8".parse().unwrap()));
    assert!(!is_rfc1918_ipv4("127.0.0.1".parse().unwrap()));
    assert!(!is_rfc1918_ipv4("169.254.1.1".parse().unwrap()));

    // Prod URI parser rejects loopback & public IPs
    assert!(matches!(
        parse_sync_uri("renewpane-sync://v1?h=8.8.8.8&p=5000&k=AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA&t=AAAAAAAAAAAAAAAAAAAAAA"),
        Err(SyncError::InvalidLanAddress)
    ));
    assert!(matches!(
        parse_sync_uri("renewpane-sync://v1?h=127.0.0.1&p=5000&k=AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA&t=AAAAAAAAAAAAAAAAAAAAAA"),
        Err(SyncError::InvalidLanAddress)
    ));
}
