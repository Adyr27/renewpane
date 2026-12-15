use std::fs;

use chrono::{NaiveDateTime, NaiveTime};
use renewpane_core::catalog::services::CatalogRegistry;
use renewpane_core::domain::alert_plan::{plan_alerts, still_using_eligible, AckLookup};
use renewpane_core::domain::ids::{
    HexColor, IsoCurrencyCode, IsoDate, IsoTimestamp, MinorUnitAmount, SubscriptionId,
};
use renewpane_core::domain::payday::{ordinal_day, split_month_by_payday};
use renewpane_core::domain::samples::{is_sample_bill, sample_bill_uuid_ids, sample_bills};
use renewpane_core::domain::settings::{
    GlassUniformConfig, OnboardingStep, PaydaySplitConfig, UserSettings,
};
use renewpane_core::domain::subscription::{
    BillingCycle, RecurringCycleKind, ServiceCategory, Subscription, SubscriptionStatus,
};
use renewpane_core::export::backup_json::{export_backup_json, import_and_merge_backup};
use renewpane_core::fx::convert::FxRateSnapshot;
use renewpane_core::storage::migrations::LATEST_SCHEMA_VERSION;
use renewpane_core::storage::sqlite_repo::{AlertType, SqliteRepo};

fn ts(s: &str) -> IsoTimestamp {
    IsoTimestamp::parse(s).unwrap()
}

fn d(s: &str) -> IsoDate {
    IsoDate::parse(s).unwrap()
}

fn c(s: &str) -> IsoCurrencyCode {
    IsoCurrencyCode::parse(s).unwrap()
}

fn dt(s: &str) -> NaiveDateTime {
    NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S").unwrap()
}

fn make_sub(
    name: &str,
    cat: ServiceCategory,
    minor: i64,
    ccy: &str,
    cycle: BillingCycle,
) -> Subscription {
    let now = ts("2026-12-01T00:00:00Z");
    Subscription {
        id: SubscriptionId::new_v4(),
        name: name.to_string(),
        service_slug: None,
        category: cat,
        amount_minor: MinorUnitAmount::new(minor).unwrap(),
        currency_code: c(ccy),
        cycle,
        status: SubscriptionStatus::Active,
        cancel_url: None,
        cancel_steps_hint: None,
        notes: String::new(),
        brand_color: HexColor::parse("#4C93C9").unwrap(),
        created_at: now,
        updated_at: now,
        deleted_at: None,
    }
}

#[test]
fn migration_v3_to_v4_backfills_completed_preserves_alert_logs_and_passes_fk_check() {
    let dir = std::env::temp_dir();
    let path = dir.join(format!(
        "renewpane_v3_to_v4_{}.db",
        SubscriptionId::new_v4()
    ));
    let sub_id = SubscriptionId::new_v4();
    let alert_id = SubscriptionId::new_v4();
    {
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute_batch(
            "CREATE TABLE schema_migrations (version INTEGER PRIMARY KEY, applied_at TEXT NOT NULL);
             INSERT INTO schema_migrations (version, applied_at) VALUES (1, '2026-12-01T00:00:00Z');
             INSERT INTO schema_migrations (version, applied_at) VALUES (2, '2026-12-01T00:00:00Z');
             INSERT INTO schema_migrations (version, applied_at) VALUES (3, '2026-12-01T00:00:00Z');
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
                 glass_preset TEXT NOT NULL DEFAULT 'liquid_glass',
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
                 auto_check_updates INTEGER NOT NULL DEFAULT 1
             );
             CREATE TABLE alert_logs (
                 id TEXT PRIMARY KEY,
                 subscription_id TEXT NOT NULL REFERENCES subscriptions(id) ON DELETE CASCADE,
                 alert_type TEXT NOT NULL CHECK (alert_type IN ('renewal_3d', 'trial_bomb_3d', 'trial_bomb_1d')),
                 target_billing_date TEXT NOT NULL,
                 channel TEXT NOT NULL DEFAULT 'win_toast' CHECK (channel IN ('win_toast', 'email')),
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
            day_of_month: 18,
            anchor_date: d("2026-12-18"),
        })
        .unwrap();
        let status_json = serde_json::to_string(&SubscriptionStatus::Active).unwrap();
        conn.execute(
            "INSERT INTO subscriptions VALUES (?1, 'Netflix', 'netflix', 'streaming', 1799, 'USD', ?2, ?3, NULL, NULL, '', '#E50914', '2026-12-01T00:00:00Z', '2026-12-01T00:00:00Z', NULL)",
            rusqlite::params![sub_id.to_string(), cycle_json, status_json],
        )
        .unwrap();

        conn.execute(
            "INSERT INTO alert_logs VALUES (?1, ?2, 'renewal_3d', '2026-12-18', 'win_toast', '2026-12-15T09:00:00Z', NULL)",
            rusqlite::params![alert_id.to_string(), sub_id.to_string()],
        )
        .unwrap();

        let uniforms_json = serde_json::to_string(&GlassUniformConfig::default()).unwrap();
        conn.execute(
            "INSERT INTO user_settings (id, updated_at, glass_uniforms_json) VALUES (1, '2026-12-01T00:00:00Z', ?1)",
            rusqlite::params![uniforms_json],
        )
        .unwrap();
    }

    let repo = SqliteRepo::open(&path).unwrap();
    assert_eq!(repo.schema_version().unwrap(), LATEST_SCHEMA_VERSION);
    let settings = repo.load_user_settings().unwrap().unwrap();
    assert_eq!(settings.onboarding_step, OnboardingStep::Completed);
    assert!(!settings.payday_split.enabled);
    assert_eq!(settings.payday_split.day_a, 15);
    assert_eq!(settings.payday_split.day_b, 30);
    assert!(settings.still_using_prompts);
    assert!(!settings.privacy_frost);

    // Existing alert_logs row survived rebuild, and new android_notif + still_using_keep work
    assert!(!repo
        .should_send_alert(
            sub_id,
            AlertType::Renewal3d,
            d("2026-12-18"),
            "win_toast",
            ts("2026-12-15T10:00:00Z")
        )
        .unwrap());
    repo.record_alert_sent(
        sub_id,
        AlertType::StillUsingKeep,
        d("2026-12-18"),
        "android_notif",
        ts("2026-12-15T10:00:00Z"),
    )
    .unwrap();

    drop(repo);
    let raw_conn = rusqlite::Connection::open(&path).unwrap();
    let fk: i64 = raw_conn
        .query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(fk, 0);
    drop(raw_conn);
    let _ = fs::remove_file(&path);

    // Fresh DB gives no row, then default_new starts at PickCurrency
    let fresh = SqliteRepo::open_in_memory().unwrap();
    assert!(fresh.load_user_settings().unwrap().is_none());
    let def = UserSettings::default_new(ts("2026-12-15T00:00:00Z"));
    assert_eq!(def.onboarding_step, OnboardingStep::PickCurrency);
    assert_eq!(def.onboarding_step.next(), OnboardingStep::PickTheme);
    assert_eq!(def.onboarding_step.next().next(), OnboardingStep::FirstBill);
    assert_eq!(
        def.onboarding_step.next().next().next(),
        OnboardingStep::Completed
    );
}

#[test]
fn payday_split_dec_feb_clamp_extreme_bounds_trial_and_fx() {
    let fx = FxRateSnapshot::bundled();
    let usd = c("USD");
    let cfg = PaydaySplitConfig {
        enabled: true,
        day_a: 15,
        day_b: 30,
    };

    let s1 = make_sub(
        "Mid month",
        ServiceCategory::Streaming,
        1000,
        "USD",
        BillingCycle::Monthly {
            day_of_month: 18,
            anchor_date: d("2026-11-18"),
        },
    );
    let s2 = make_sub(
        "Late month",
        ServiceCategory::Music,
        500,
        "USD",
        BillingCycle::Monthly {
            day_of_month: 31,
            anchor_date: d("2026-10-31"),
        },
    );
    let s3 = make_sub(
        "Early next month",
        ServiceCategory::Housing,
        10000,
        "USD",
        BillingCycle::Monthly {
            day_of_month: 5,
            anchor_date: d("2026-11-05"),
        },
    );
    let trial = make_sub(
        "Trial",
        ServiceCategory::Productivity,
        0,
        "USD",
        BillingCycle::Trial {
            duration_days: 7,
            trial_ends_on: d("2026-12-20"),
            post_trial_cycle: RecurringCycleKind::Monthly,
            post_trial_amount_minor: MinorUnitAmount::new(2000).unwrap(),
            auto_renews: true,
        },
    );
    let eur = make_sub(
        "Euro bill",
        ServiceCategory::Cloud,
        1000,
        "EUR",
        BillingCycle::Monthly {
            day_of_month: 16,
            anchor_date: d("2026-11-16"),
        },
    );

    let buckets = split_month_by_payday(&[s1, s2, s3, trial, eur], 2026, 12, cfg, usd, &fx);
    assert_eq!(buckets[0].covers_from, d("2026-12-15"));
    assert_eq!(buckets[0].covers_to, d("2026-12-29"));
    assert_eq!(buckets[0].items.len(), 3); // s1 + trial + eur
    assert!(buckets[0].total_minor.get() > 3000);

    assert_eq!(buckets[1].covers_from, d("2026-12-30"));
    assert_eq!(buckets[1].covers_to, d("2027-01-14"));
    assert_eq!(buckets[1].items.len(), 2); // s2 (Dec 31) + s3 (Jan 5)
    assert_eq!(buckets[1].total_minor.get(), 10500);

    // Feb non-leap clamp (dayB=30 -> Feb 28)
    let feb = split_month_by_payday(&[], 2026, 2, cfg, usd, &fx);
    assert_eq!(feb[0].pay_day, d("2026-02-15"));
    assert_eq!(feb[0].covers_to, d("2026-02-27"));
    assert_eq!(feb[1].pay_day, d("2026-02-28"));
    assert_eq!(feb[1].covers_to, d("2026-03-14"));

    // dayA=1, dayB=31 in Feb
    let extreme = PaydaySplitConfig {
        enabled: true,
        day_a: 1,
        day_b: 31,
    };
    let feb_ext = split_month_by_payday(&[], 2026, 2, extreme, usd, &fx);
    assert_eq!(feb_ext[0].covers_from, d("2026-02-01"));
    assert_eq!(feb_ext[0].covers_to, d("2026-02-27"));
    assert_eq!(feb_ext[1].covers_from, d("2026-02-28"));
    assert_eq!(feb_ext[1].covers_to, d("2026-02-28"));

    assert_eq!(ordinal_day(1), "1st");
    assert_eq!(ordinal_day(2), "2nd");
    assert_eq!(ordinal_day(3), "3rd");
    assert_eq!(ordinal_day(11), "11th");
    assert_eq!(ordinal_day(21), "21st");
    assert_eq!(ordinal_day(30), "30th");
}

#[test]
fn alert_plan_grouping_eligibility_acks_quiet_hours_and_cap() {
    let fx = FxRateSnapshot::bundled();
    let usd = c("USD");
    let now = dt("2026-12-15T10:00:00");

    // 3 same-day renewals on Dec 20 (fire Dec 17 09:00) -> 1 grouped alarm, actions = "review"
    let r1 = make_sub(
        "Netflix",
        ServiceCategory::Streaming,
        1799,
        "USD",
        BillingCycle::Monthly {
            day_of_month: 20,
            anchor_date: d("2026-12-20"),
        },
    );
    let r2 = make_sub(
        "Spotify",
        ServiceCategory::Music,
        1199,
        "USD",
        BillingCycle::Monthly {
            day_of_month: 20,
            anchor_date: d("2026-12-20"),
        },
    );
    let rent = make_sub(
        "Rent",
        ServiceCategory::Housing,
        125000,
        "USD",
        BillingCycle::Monthly {
            day_of_month: 20,
            anchor_date: d("2026-12-20"),
        },
    );
    assert!(!still_using_eligible(&rent));
    assert!(still_using_eligible(&r1));

    let grouped = plan_alerts(
        &[r1.clone(), r2, rent.clone()],
        &AckLookup::default(),
        now,
        usd,
        &fx,
        None,
        true,
        true,
        false,
        30,
        64,
    );
    assert_eq!(grouped[0].actions, "review");
    assert!(grouped[0].big_text.as_ref().unwrap().contains("Netflix"));
    assert!(grouped[0].title.contains("3 bills"));

    // Single Rent -> never eligible -> actions = "none"
    let rent_only = plan_alerts(
        &[rent],
        &AckLookup::default(),
        now,
        usd,
        &fx,
        None,
        true,
        true,
        false,
        30,
        64,
    );
    assert_eq!(rent_only[0].actions, "none");

    // Single Netflix with keep-ack -> actions = "none"
    let mut acks = AckLookup::default();
    acks.insert(r1.id, AlertType::StillUsingKeep, d("2026-12-20"));
    let acked = plan_alerts(
        std::slice::from_ref(&r1),
        &acks,
        now,
        usd,
        &fx,
        None,
        true,
        true,
        false,
        30,
        64,
    );
    assert_eq!(acked[0].actions, "none");

    // Quiet hours 08:00..11:30 shifts 09:00 -> 11:30
    let quiet = Some((
        NaiveTime::from_hms_opt(8, 0, 0).unwrap(),
        NaiveTime::from_hms_opt(11, 30, 0).unwrap(),
    ));
    let shifted = plan_alerts(
        &[r1],
        &AckLookup::default(),
        now,
        usd,
        &fx,
        quiet,
        true,
        true,
        false,
        30,
        64,
    );
    assert!(shifted[0].fire_at_local.ends_with("T11:30:00"));

    // Past fire times dropped (due Dec 18 -> fire Dec 15 09:00 <= 10:00)
    let past_sub = make_sub(
        "PastFire",
        ServiceCategory::Streaming,
        999,
        "USD",
        BillingCycle::Monthly {
            day_of_month: 18,
            anchor_date: d("2026-12-18"),
        },
    );
    let past_out = plan_alerts(
        &[past_sub],
        &AckLookup::default(),
        now,
        usd,
        &fx,
        None,
        true,
        true,
        false,
        5,
        64,
    );
    assert!(past_out.is_empty());

    // Cap at 64 alarms
    let mut distinct_trials = Vec::new();
    for day_offset in 5..80 {
        let end = renewpane_core::domain::billing_math::add_days(d("2026-12-15"), day_offset);
        distinct_trials.push(make_sub(
            &format!("Trial {day_offset}"),
            ServiceCategory::Ai,
            0,
            "USD",
            BillingCycle::Trial {
                duration_days: 7,
                trial_ends_on: end,
                post_trial_cycle: RecurringCycleKind::Monthly,
                post_trial_amount_minor: MinorUnitAmount::new(1000).unwrap(),
                auto_renews: true,
            },
        ));
    }
    let capped = plan_alerts(
        &distinct_trials,
        &AckLookup::default(),
        now,
        usd,
        &fx,
        None,
        true,
        true,
        false,
        120,
        64,
    );
    assert_eq!(capped.len(), 64);
}

#[test]
fn sample_bills_load_clear_reload_and_backup_exclusion() {
    let mut repo = SqliteRepo::open_in_memory().unwrap();
    let catalog = CatalogRegistry::embedded();
    let now = ts("2026-12-15T10:00:00Z");
    let today = d("2026-12-15");

    let samples = sample_bills(today, c("USD"), &catalog, now);
    assert_eq!(samples.len(), 3);
    assert!(samples.iter().all(|s| is_sample_bill(&s.id)));

    for s in &samples {
        repo.upsert_subscription(s).unwrap();
    }
    assert_eq!(repo.list_active_subscriptions().unwrap().len(), 3);

    // Clear samples
    let sample_ids = sample_bill_uuid_ids();
    let removed = repo.soft_delete_many(&sample_ids, now).unwrap();
    assert_eq!(removed, 3);
    assert!(repo.list_active_subscriptions().unwrap().is_empty());

    // Reload samples (deleted_at resets to None)
    for s in &samples {
        repo.upsert_subscription(s).unwrap();
    }
    assert_eq!(repo.list_active_subscriptions().unwrap().len(), 3);

    // Export excludes samples
    let settings = UserSettings::default_new(now).synced;
    let real = make_sub(
        "Real Bill",
        ServiceCategory::Cloud,
        999,
        "USD",
        BillingCycle::Monthly {
            day_of_month: 20,
            anchor_date: d("2026-12-20"),
        },
    );
    let mut all = samples.clone();
    all.push(real.clone());
    let exported = export_backup_json(&settings, &all, now).unwrap();
    assert!(!exported.contains("5a3b1e00-0000-4000-8000-000000000001"));
    assert!(exported.contains("Real Bill"));

    // Import also ignores any sample bill ID injected into a backup file
    let raw_with_sample = serde_json::json!({
        "schemaVersion": 2,
        "app": "renewpane",
        "exportedAt": "2026-12-15T10:00:00.000Z",
        "settings": settings,
        "subscriptions": [samples[0], real]
    })
    .to_string();
    let imported = import_and_merge_backup(&raw_with_sample, &[], &settings).unwrap();
    assert_eq!(imported.merged_subscriptions.len(), 1);
    assert_eq!(imported.merged_subscriptions[0].name, "Real Bill");
}
