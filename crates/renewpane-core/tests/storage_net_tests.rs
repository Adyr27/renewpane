use renewpane_core::domain::ids::{
    HexColor, IsoCurrencyCode, IsoDate, IsoTimestamp, MinorUnitAmount, SafeHttpUrl, ServiceSlug,
    SubscriptionId, UserId,
};
use renewpane_core::domain::settings::{
    AppCloseBehavior, GlassAccentId, GlassPresetId, GlassUniformConfig, GuidedTutorialStep,
    QualityTierOverride, TextScale, UserSettings,
};
use renewpane_core::domain::subscription::{
    BillingCycle, ServiceCategory, Subscription, SubscriptionStatus,
};
use renewpane_core::fx::convert::{FxRateSnapshot, FxSource};
use renewpane_core::net::fx_client::parse_open_er_api_response;
use renewpane_core::net::guard::{
    validate_allowlisted_https_url, NetworkError, NetworkGuard, GITHUB_ALLOWLIST_HOSTS,
};
use renewpane_core::net::supabase::{SupabaseSession, SupabaseSyncClient};
use renewpane_core::ports::{CredentialStore, InMemoryCredentialStore};
use renewpane_core::storage::migrations::LATEST_SCHEMA_VERSION;
use renewpane_core::storage::sqlite_repo::{resolve_default_db_path, AlertType, SqliteRepo};

fn ts(s: &str) -> IsoTimestamp {
    IsoTimestamp::parse(s).unwrap()
}

fn date(s: &str) -> IsoDate {
    IsoDate::parse(s).unwrap()
}

fn sample_sub(name: &str) -> Subscription {
    Subscription {
        id: SubscriptionId::new_v4(),
        name: name.to_string(),
        service_slug: Some(ServiceSlug::parse("spotify").unwrap()),
        category: ServiceCategory::Music,
        amount_minor: MinorUnitAmount::new(14900).unwrap(),
        currency_code: IsoCurrencyCode::parse("PHP").unwrap(),
        cycle: BillingCycle::Monthly {
            day_of_month: 16,
            anchor_date: date("2026-12-16"),
        },
        status: SubscriptionStatus::Active,
        cancel_url: Some(SafeHttpUrl::parse("https://www.spotify.com/account").unwrap()),
        cancel_steps_hint: Some("Account -> Cancel plan".to_string()),
        notes: "Family".to_string(),
        brand_color: HexColor::parse("#1DB954").unwrap(),
        created_at: ts("2026-12-01T00:00:00Z"),
        updated_at: ts("2026-12-01T00:00:00Z"),
        deleted_at: None,
    }
}

#[test]
fn sqlite_migrations_and_subscription_crud_roundtrip() {
    let repo = SqliteRepo::open_in_memory().unwrap();
    assert_eq!(repo.schema_version().unwrap(), LATEST_SCHEMA_VERSION);

    let mut sub = sample_sub("Spotify");
    repo.upsert_subscription(&sub).unwrap();

    let active = repo.list_active_subscriptions().unwrap();
    assert_eq!(active.len(), 1);
    assert_eq!(active[0], sub);

    // Update
    sub.name = "Spotify Duo".to_string();
    sub.updated_at = ts("2026-12-02T00:00:00Z");
    repo.upsert_subscription(&sub).unwrap();
    assert_eq!(
        repo.list_active_subscriptions().unwrap()[0].name,
        "Spotify Duo"
    );

    // Soft delete
    let deleted = repo
        .soft_delete_subscription(sub.id, ts("2026-12-03T00:00:00Z"))
        .unwrap();
    assert!(deleted);
    assert!(repo.list_active_subscriptions().unwrap().is_empty());
    assert_eq!(repo.list_all_subscriptions().unwrap().len(), 1);
}

#[test]
fn sqlite_user_settings_and_fx_cache_roundtrip() {
    let repo = SqliteRepo::open_in_memory().unwrap();
    assert!(repo.load_user_settings().unwrap().is_none());

    let mut settings = UserSettings::default_new(ts("2026-12-13T00:00:00Z"));
    settings.strict_offline = true;
    settings.glass_preset = GlassPresetId::WarmPaper;
    settings.glass_accent = GlassAccentId::Coral;
    settings.radar_backdrop = true;
    settings.text_scale = TextScale::Large;
    settings.quality_tier_override = QualityTierOverride::Tier2;
    settings.close_behavior = AppCloseBehavior::Quit;
    settings.tutorial_step = GuidedTutorialStep::Completed;
    settings.quiet_hours_start = Some("22:00".to_string());
    settings.quiet_hours_end = Some("08:00".to_string());

    repo.save_user_settings(&settings).unwrap();
    let loaded = repo.load_user_settings().unwrap().unwrap();
    assert_eq!(loaded, settings);

    let fx = FxRateSnapshot::bundled();
    repo.save_fx_cache(&fx).unwrap();
    let loaded_fx = repo.load_fx_cache().unwrap().unwrap();
    assert_eq!(loaded_fx.base, "USD");
    assert_eq!(loaded_fx.rates.get("PHP"), fx.rates.get("PHP"));
}

#[test]
fn sqlite_alert_logs_dedup_snooze_and_sync_queue() {
    let repo = SqliteRepo::open_in_memory().unwrap();
    let sub = sample_sub("Netflix");
    repo.upsert_subscription(&sub).unwrap();

    let target = date("2026-12-16");
    let t0 = ts("2026-12-13T09:00:00Z");

    assert!(repo
        .should_send_alert(sub.id, AlertType::Renewal3d, target, "win_toast", t0)
        .unwrap());

    repo.record_alert_sent(sub.id, AlertType::Renewal3d, target, "win_toast", t0)
        .unwrap();
    assert!(!repo
        .should_send_alert(sub.id, AlertType::Renewal3d, target, "win_toast", t0)
        .unwrap());

    // Snooze until t2
    let t2 = ts("2026-12-14T09:00:00Z");
    assert!(repo
        .snooze_alert(sub.id, AlertType::Renewal3d, target, "win_toast", t2)
        .unwrap());
    assert!(!repo
        .should_send_alert(
            sub.id,
            AlertType::Renewal3d,
            target,
            "win_toast",
            ts("2026-12-14T08:00:00Z")
        )
        .unwrap());
    assert!(repo
        .should_send_alert(sub.id, AlertType::Renewal3d, target, "win_toast", t2)
        .unwrap());

    // Sync queue
    repo.enqueue_sync("subscription", &sub.id.to_string(), "upsert", "{}", t0)
        .unwrap();
    let queue = repo.list_sync_queue().unwrap();
    assert_eq!(queue.len(), 1);
    repo.remove_sync_queue_item(queue[0].id).unwrap();
    assert!(repo.list_sync_queue().unwrap().is_empty());
}

#[test]
fn default_db_path_resolves_under_renewpane_folder() {
    let path = resolve_default_db_path();
    assert!(path.ends_with("Renewpane\\renewpane.db") || path.ends_with("Renewpane/renewpane.db"));
}

#[test]
fn network_guard_blocks_strict_offline_mode_and_parses_fx() {
    let guard = NetworkGuard::new().unwrap();
    assert!(matches!(
        guard.checked_client(true),
        Err(NetworkError::OfflineModeBlocked)
    ));
    assert!(guard.checked_client(false).is_ok());

    let sample_json = r#"{
        "result": "success",
        "base_code": "USD",
        "time_last_update_unix": 1797120000,
        "rates": { "USD": 1.0, "PHP": 58.75, "EUR": 0.93 }
    }"#;
    let snap = parse_open_er_api_response(sample_json, ts("2026-12-13T12:00:00Z")).unwrap();
    assert_eq!(snap.source, FxSource::Live);
    assert_eq!(snap.rates.get("PHP").copied(), Some(58.75));

    let bad_json = r#"{"result":"error","base_code":"USD","rates":{}}"#;
    assert!(matches!(
        parse_open_er_api_response(bad_json, ts("2026-12-13T12:00:00Z")),
        Err(NetworkError::InvalidResponse(_))
    ));
}

#[test]
fn validate_allowlisted_https_url_rejects_non_default_ports() {
    assert!(validate_allowlisted_https_url(
        "https://github.com/Adyr27/renewpane/releases/latest",
        GITHUB_ALLOWLIST_HOSTS
    )
    .is_ok());

    assert!(validate_allowlisted_https_url(
        "https://github.com:443/Adyr27/renewpane/releases/latest",
        GITHUB_ALLOWLIST_HOSTS
    )
    .is_ok());

    assert!(matches!(
        validate_allowlisted_https_url(
            "https://github.com:8443/Adyr27/renewpane/releases/latest",
            GITHUB_ALLOWLIST_HOSTS
        ),
        Err(NetworkError::DisallowedUrl(_))
    ));

    assert!(matches!(
        validate_allowlisted_https_url(
            "https://api.github.com:8080/repos/Adyr27/renewpane",
            GITHUB_ALLOWLIST_HOSTS
        ),
        Err(NetworkError::DisallowedUrl(_))
    ));
}

#[test]
fn credential_store_trait_and_supabase_session_roundtrip() {
    let store = InMemoryCredentialStore::new();
    assert_eq!(store.load_session().unwrap(), None);

    let session = SupabaseSession {
        user_id: UserId::parse("11111111-1111-4111-8111-111111111111").unwrap(),
        email: "user@example.com".to_string(),
        access_token: "access-123".to_string(),
        refresh_token: "refresh-456".to_string(),
    };
    SupabaseSyncClient::save_stored_session(&store, &session).unwrap();
    let loaded = SupabaseSyncClient::load_stored_session(&store)
        .unwrap()
        .unwrap();
    assert_eq!(loaded, session);

    store.clear_session().unwrap();
    assert_eq!(store.load_session().unwrap(), None);
}

#[test]
fn sqlite_v1_to_v2_migration_maps_graphite_frost_and_adds_v2_columns() {
    let dir = std::env::temp_dir();
    let path = dir.join(format!(
        "renewpane_v1_to_v2_{}.db",
        SubscriptionId::new_v4()
    ));
    {
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute_batch(
            "CREATE TABLE schema_migrations (
                version     INTEGER PRIMARY KEY,
                applied_at  TEXT NOT NULL
            );
            INSERT INTO schema_migrations (version, applied_at) VALUES (1, '2026-12-01T00:00:00.000Z');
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
            );",
        )
        .unwrap();

        let uniforms_json = serde_json::to_string(&GlassUniformConfig::default()).unwrap();
        conn.execute(
            "INSERT INTO user_settings (
                id, home_currency, theme, hourly_rate_minor, hours_enabled,
                alerts_enabled, alert_email, timezone, updated_at,
                glass_preset, glass_uniforms_json, quality_tier_override,
                ascii_mode, strict_offline, close_behavior, start_with_windows,
                global_hotkey, quiet_hours_start, quiet_hours_end, tutorial_step
            ) VALUES (
                1, 'PHP', 'cockpit', NULL, 0,
                0, NULL, 'Asia/Manila', '2026-12-01T00:00:00Z',
                'graphite_frost', ?1, 'auto',
                0, 0, 'minimize_to_tray', 0,
                'Ctrl+Shift+R', NULL, NULL, 'completed'
            )",
            rusqlite::params![uniforms_json],
        )
        .unwrap();
    }

    let repo = SqliteRepo::open(&path).unwrap();
    assert_eq!(repo.schema_version().unwrap(), LATEST_SCHEMA_VERSION);

    let loaded = repo.load_user_settings().unwrap().unwrap();
    assert_eq!(loaded.glass_preset, GlassPresetId::LiquidGlass);
    assert_eq!(loaded.glass_accent, GlassAccentId::LiquidGlass);
    assert!(!loaded.radar_backdrop);
    assert_eq!(loaded.text_scale, TextScale::Normal);
    assert_eq!(loaded.synced.home_currency.as_str(), "PHP");

    // Verify new v2 CHECK constraints permit all v2 values after migration
    let mut updated = loaded;
    updated.glass_accent = GlassAccentId::Sage;
    updated.radar_backdrop = true;
    updated.text_scale = TextScale::Large;
    repo.save_user_settings(&updated).unwrap();
    assert_eq!(repo.load_user_settings().unwrap().unwrap(), updated);

    drop(repo);
    let _ = std::fs::remove_file(&path);
}
