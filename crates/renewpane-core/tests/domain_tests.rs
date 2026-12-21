use chrono::{TimeZone, Utc};
use renewpane_core::domain::billing_math::{
    compute_committed_monthly_total_minor, compute_committed_yearly_total_minor,
    compute_trial_bomb_exposure_minor, format_hours_of_work, get_next_7_days_radar,
    get_next_billing_date, normalize_monthly_minor, normalize_yearly_minor, to_hours_of_work,
    HoursUnit,
};
use renewpane_core::domain::ids::{
    HexColor, IsoCurrencyCode, IsoDate, IsoTimestamp, MinorUnitAmount, PositiveHourlyRateMinor,
    SafeHttpUrl, ServiceSlug, SubscriptionId, ValidationError,
};
use renewpane_core::domain::merge::{merge_subscriptions, merge_user_settings};
use renewpane_core::domain::settings::{
    palette, AlertSchedule, GlassAccentId, GlassPresetId, GlassUniformConfig, HoursOfWorkConfig,
    LegacyThemeWire, SyncedUserSettings, TextScale, UserSettings, DEFAULT_SUPPORT_URL,
};
use renewpane_core::domain::subscription::{
    BillingCycle, RecurringCycleKind, ServiceCategory, Subscription, SubscriptionStatus,
};
use renewpane_core::domain::trial_fuse::{
    convert_trial_to_recurring, derive_trial_fuse, mark_subscription_cancelled, DefuseReason,
    TrialState,
};
use renewpane_core::export::backup_json::{
    export_backup_json, import_and_merge_backup, parse_backup_json, BackupError,
    MAX_BACKUP_FILE_BYTES, MAX_CANCEL_STEPS_HINT_LEN, MAX_SUBSCRIPTION_NOTES_LEN,
};
use renewpane_core::export::ics::{escape_ics_text, fold_ics_line, generate_ics_calendar};
use renewpane_core::fx::convert::{
    convert_minor_amount, format_minor_amount, to_minor_units, FxRateSnapshot, FxSource,
};
use renewpane_core::fx::staleness::{derive_fx_staleness, FxStalenessState};
use renewpane_core::parser::quick_parse::{parse_quick_input, ParseConfidence, QuickParseError};

fn date(s: &str) -> IsoDate {
    IsoDate::parse(s).unwrap()
}

fn ts(s: &str) -> IsoTimestamp {
    IsoTimestamp::parse(s).unwrap()
}

fn curr(s: &str) -> IsoCurrencyCode {
    IsoCurrencyCode::parse(s).unwrap()
}

fn minor(v: i64) -> MinorUnitAmount {
    MinorUnitAmount::new(v).unwrap()
}

fn make_sub(
    name: &str,
    amount: i64,
    currency: &str,
    cycle: BillingCycle,
    status: SubscriptionStatus,
) -> Subscription {
    Subscription {
        id: SubscriptionId::new_v4(),
        name: name.to_string(),
        service_slug: Some(ServiceSlug::parse("netflix").unwrap()),
        category: ServiceCategory::Streaming,
        amount_minor: minor(amount),
        currency_code: curr(currency),
        cycle,
        status,
        cancel_url: Some(SafeHttpUrl::parse("https://www.netflix.com/cancelplan").unwrap()),
        cancel_steps_hint: Some("Account -> Cancel Membership".to_string()),
        notes: String::new(),
        brand_color: HexColor::parse("#E50914").unwrap(),
        created_at: ts("2026-12-01T00:00:00Z"),
        updated_at: ts("2026-12-01T00:00:00Z"),
        deleted_at: None,
    }
}

#[test]
fn safe_http_url_allows_http_https_and_rejects_dangerous_schemes() {
    assert!(SafeHttpUrl::parse("https://netflix.com/cancel").is_ok());
    assert!(SafeHttpUrl::parse("http://localhost:8080/cancel").is_ok());

    for bad in [
        "",
        "javascript:alert(1)",
        "file:///C:/Windows/System32/cmd.exe",
        "data:text/html,<script>alert(1)</script>",
        "cmd:calc",
        "powershell:Start-Process",
        "ms-msdt:id",
        "https://example.com/\nInjected",
        "https:///no-host",
    ] {
        assert!(
            matches!(SafeHttpUrl::parse(bad), Err(ValidationError::UnsafeUrl(_))),
            "expected UnsafeUrl for {bad:?}"
        );
    }
}

#[test]
fn default_support_url_is_set_and_parses_as_safe_http_url() {
    let url = DEFAULT_SUPPORT_URL.expect("DEFAULT_SUPPORT_URL must be Some");
    let parsed = SafeHttpUrl::parse(url).expect("DEFAULT_SUPPORT_URL must parse cleanly");
    assert_eq!(parsed.as_str(), "https://buymeacoffee.com/adyyyyr");
}

#[test]
fn billing_math_normalization_and_next_due_date() {
    let monthly = BillingCycle::Monthly {
        day_of_month: 31,
        anchor_date: date("2026-01-31"),
    };
    // Feb 2026 has 28 days -> clamps to Feb 28
    assert_eq!(
        get_next_billing_date(&monthly, date("2026-02-01")),
        date("2026-02-28")
    );
    // Weekly
    let weekly = BillingCycle::Weekly {
        anchor_date: date("2026-12-01"),
    };
    assert_eq!(
        get_next_billing_date(&weekly, date("2026-12-10")),
        date("2026-12-15")
    );
    // Quarterly
    let quarterly = BillingCycle::Quarterly {
        day_of_month: 15,
        anchor_date: date("2026-01-15"),
    };
    assert_eq!(
        get_next_billing_date(&quarterly, date("2026-02-01")),
        date("2026-04-15")
    );
    // Yearly
    let yearly = BillingCycle::Yearly {
        month: 12,
        day_of_month: 20,
        anchor_date: date("2025-12-20"),
    };
    assert_eq!(
        get_next_billing_date(&yearly, date("2026-12-21")),
        date("2027-12-20")
    );

    assert_eq!(normalize_monthly_minor(minor(1200), &yearly), minor(100));
    assert_eq!(normalize_yearly_minor(minor(100), &monthly), minor(1200));
}

#[test]
fn billing_math_totals_radar_and_hours_of_work() {
    let fx = FxRateSnapshot::bundled();
    let s1 = make_sub(
        "Netflix",
        54900,
        "PHP",
        BillingCycle::Monthly {
            day_of_month: 14,
            anchor_date: date("2026-12-14"),
        },
        SubscriptionStatus::Active,
    );
    let s2 = make_sub(
        "Adobe Trial",
        0,
        "USD",
        BillingCycle::Trial {
            duration_days: 7,
            trial_ends_on: date("2026-12-15"),
            post_trial_cycle: RecurringCycleKind::Monthly,
            post_trial_amount_minor: minor(1999),
            auto_renews: true,
        },
        SubscriptionStatus::Active,
    );
    let items = vec![s1, s2];

    let monthly_php = compute_committed_monthly_total_minor(&items, curr("PHP"), &fx);
    assert_eq!(monthly_php, minor(54900));

    let yearly_php = compute_committed_yearly_total_minor(&items, curr("PHP"), &fx);
    assert_eq!(yearly_php, minor(54900 * 12));

    let exposure_usd = compute_trial_bomb_exposure_minor(&items, curr("USD"), &fx);
    assert_eq!(exposure_usd, minor(1999));

    let radar = get_next_7_days_radar(&items, date("2026-12-13"));
    assert_eq!(radar.len(), 2);
    assert_eq!(radar[0].subscription.name, "Netflix"); // 1 day away
    assert_eq!(radar[1].subscription.name, "Adobe Trial"); // 2 days away

    let rate = PositiveHourlyRateMinor::new(25000).unwrap(); // 250 PHP/hr
    let hrs = to_hours_of_work(minor(50000), rate);
    assert!((hrs - 2.0).abs() < 1e-9);
    assert_eq!(format_hours_of_work(hrs, HoursUnit::Month), "2.0 hrs/mo");
}

#[test]
fn trial_fuse_state_transitions_and_defuse() {
    let trial = make_sub(
        "Adobe CC",
        0,
        "USD",
        BillingCycle::Trial {
            duration_days: 7,
            trial_ends_on: date("2026-12-15"),
            post_trial_cycle: RecurringCycleKind::Monthly,
            post_trial_amount_minor: minor(5999),
            auto_renews: true,
        },
        SubscriptionStatus::Active,
    );

    // > 3 days left -> Active
    let t_active = Utc.with_ymd_and_hms(2026, 12, 10, 12, 0, 0).unwrap();
    assert!(matches!(
        derive_trial_fuse(&trial, t_active),
        TrialState::Active { days_remaining } if days_remaining > 3
    ));

    // <= 3 days left, > 24h -> EndingSoon { critical: false }
    let t_warn = Utc.with_ymd_and_hms(2026, 12, 13, 12, 0, 0).unwrap();
    assert!(matches!(
        derive_trial_fuse(&trial, t_warn),
        TrialState::EndingSoon {
            critical: false,
            ..
        }
    ));

    // <= 24h left -> EndingSoon { critical: true }
    let t_crit = Utc.with_ymd_and_hms(2026, 12, 15, 10, 0, 0).unwrap();
    assert!(matches!(
        derive_trial_fuse(&trial, t_crit),
        TrialState::EndingSoon { critical: true, .. }
    ));

    // Past 23:59:59Z -> Expired
    let t_exp = Utc.with_ymd_and_hms(2026, 12, 16, 1, 0, 0).unwrap();
    assert!(matches!(
        derive_trial_fuse(&trial, t_exp),
        TrialState::Expired { overdue_days: 1 }
    ));

    // Cancelled -> Defused
    let cancel_ts = ts("2026-12-14T00:00:00Z");
    let cancelled = mark_subscription_cancelled(&trial, cancel_ts);
    assert_eq!(
        derive_trial_fuse(&cancelled, t_crit),
        TrialState::Defused(DefuseReason::Cancelled { at: cancel_ts })
    );

    // Converted to recurring -> NotTrial with post-trial amount
    let converted = convert_trial_to_recurring(&trial, ts("2026-12-15T00:00:00Z"));
    assert_eq!(converted.amount_minor, minor(5999));
    assert_eq!(derive_trial_fuse(&converted, t_crit), TrialState::NotTrial);
}

#[test]
fn quick_parse_handles_trials_currencies_dates_and_numbered_brands() {
    let today = date("2026-12-13");
    let php = curr("PHP");
    let usd = curr("USD");

    // 1. "Adobe 7d trial"
    let d1 = parse_quick_input("Adobe 7d trial", usd, today).unwrap();
    assert_eq!(d1.name, "Adobe Creative Cloud");
    assert_eq!(d1.amount_minor, minor(0));
    assert_eq!(d1.confidence, ParseConfidence::High);
    assert!(matches!(
        d1.cycle,
        BillingCycle::Trial {
            duration_days: 7,
            trial_ends_on,
            ..
        } if trial_ends_on == date("2026-12-20")
    ));

    // 2. "Netflix 549 PHP 14th"
    let d2 = parse_quick_input("Netflix 549 PHP 14th", usd, today).unwrap();
    assert_eq!(d2.name, "Netflix");
    assert_eq!(d2.amount_minor, minor(54900));
    assert_eq!(d2.currency_code, php);
    assert_eq!(d2.confidence, ParseConfidence::High);
    assert!(matches!(
        d2.cycle,
        BillingCycle::Monthly {
            day_of_month: 14,
            ..
        }
    ));

    // 3. "1Password" & "Microsoft 365" must NOT lose their digits to bare-number fallback
    let d3 = parse_quick_input("1Password", usd, today).unwrap();
    assert_eq!(d3.name, "1Password");
    assert!(d3.service_slug.as_ref().unwrap().as_str() == "1password");
    assert!(d3.amount_minor.get() > 0);

    let d4 = parse_quick_input("Microsoft 365", usd, today).unwrap();
    assert_eq!(d4.name, "Microsoft 365");
    assert!(d4.service_slug.as_ref().unwrap().as_str() == "microsoft-365");
    assert!(d4.amount_minor.get() > 0);

    // 4. Error cases
    assert_eq!(
        parse_quick_input("   ", usd, today),
        Err(QuickParseError::Empty)
    );
    assert_eq!(
        parse_quick_input("Netflix -10", usd, today),
        Err(QuickParseError::InvalidAmount)
    );
    assert_eq!(
        parse_quick_input("$15.99 monthly", usd, today),
        Err(QuickParseError::MissingName)
    );
}

#[test]
fn fx_conversion_formatting_and_staleness() {
    let fx = FxRateSnapshot::bundled();
    // 10.00 USD -> PHP (bundled 58.5) = 585.00 PHP = 58500 minor
    let php_minor = convert_minor_amount(minor(1000), curr("USD"), curr("PHP"), &fx).unwrap();
    assert_eq!(php_minor, minor(58500));
    assert_eq!(format_minor_amount(php_minor, curr("PHP")), "₱585.00");

    // JPY has 0 decimals
    let jpy_minor = to_minor_units(1500.0, curr("JPY")).unwrap();
    assert_eq!(jpy_minor, minor(1500));
    assert_eq!(format_minor_amount(jpy_minor, curr("JPY")), "¥1,500");

    // Staleness states
    let now = Utc.with_ymd_and_hms(2026, 12, 13, 12, 0, 0).unwrap();
    assert_eq!(
        derive_fx_staleness(&fx, now, true),
        FxStalenessState::RefreshBlockedStrictOffline
    );
    assert_eq!(
        derive_fx_staleness(&fx, now, false),
        FxStalenessState::BundledOffline
    );

    let mut live_fx = fx.clone();
    live_fx.source = FxSource::Live;
    live_fx.fetched_at = ts("2026-12-13T10:00:00Z");
    assert_eq!(
        derive_fx_staleness(&live_fx, now, false),
        FxStalenessState::Fresh { age_hours: 2 }
    );
}

#[test]
fn ics_export_enforces_crlf_escaping_75_octet_fold_and_valarms() {
    assert_eq!(escape_ics_text("a,b;c\\d\ne"), "a\\,b\\;c\\\\d\\ne");

    let long = "SUMMARY:".to_string() + &"é".repeat(50);
    let folded = fold_ics_line(&long);
    for segment in folded.split("\r\n ") {
        assert!(segment.len() <= 75);
    }

    let sub = make_sub(
        "Netflix, Family; Plan",
        54900,
        "PHP",
        BillingCycle::Monthly {
            day_of_month: 14,
            anchor_date: date("2026-12-14"),
        },
        SubscriptionStatus::Active,
    );
    let paused = make_sub(
        "Paused Service",
        1000,
        "USD",
        BillingCycle::Monthly {
            day_of_month: 1,
            anchor_date: date("2026-12-01"),
        },
        SubscriptionStatus::Paused {
            paused_at: ts("2026-12-02T00:00:00Z"),
        },
    );

    let ics = generate_ics_calendar(
        &[sub, paused],
        date("2026-12-13"),
        ts("2026-12-13T08:09:10Z"),
    );
    assert!(ics.ends_with("\r\n"));
    // Every line ending is CRLF (no bare LF)
    assert!(!ics.replace("\r\n", "").contains('\n'));
    // H-01 regression: DTSTAMP must match RFC 5545 UTC DATE-TIME ^\d{8}T\d{6}Z$
    let dtstamp_line = ics
        .split("\r\n")
        .find(|line| line.starts_with("DTSTAMP:"))
        .expect("DTSTAMP line present");
    let dtstamp_val = dtstamp_line.strip_prefix("DTSTAMP:").unwrap();
    assert_eq!(dtstamp_val.len(), 16);
    assert!(
        dtstamp_val.as_bytes()[..8].iter().all(u8::is_ascii_digit)
            && dtstamp_val.as_bytes()[8] == b'T'
            && dtstamp_val.as_bytes()[9..15].iter().all(u8::is_ascii_digit)
            && dtstamp_val.as_bytes()[15] == b'Z',
        "invalid DTSTAMP format: {dtstamp_val}"
    );
    assert_eq!(dtstamp_val, "20261213T080910Z");
    assert!(ics.contains("SUMMARY:Netflix\\, Family\\; Plan (₱549.00)"));
    assert!(ics.contains("TRIGGER:-P3D"));
    assert!(ics.contains("TRIGGER:-P1D"));
    assert!(!ics.contains("Paused Service"));
}

#[test]
fn quick_parse_handles_apostrophes_and_dates_format_human_and_local() {
    let today = date("2026-12-15");
    let mcd = parse_quick_input("McDonald's $12 monthly", curr("USD"), today).unwrap();
    assert_eq!(mcd.name, "McDonald's");
    assert_eq!(mcd.amount_minor.get(), 1200);

    let oreilly = parse_quick_input("O'Reilly Media 49 monthly", curr("USD"), today).unwrap();
    assert_eq!(oreilly.name, "O'Reilly Media");
    assert_eq!(oreilly.amount_minor.get(), 4900);

    let d = date("2026-12-05");
    assert_eq!(d.format_human(), "Dec 5, 2026");

    let utc_ts = ts("2026-12-15T12:00:00Z");
    assert_eq!(utc_ts.to_rfc3339_utc(), "2026-12-15T12:00:00.000Z");
    let local_str = utc_ts.format_local_12h();
    assert!(local_str.ends_with("AM") || local_str.ends_with("PM"));
}

#[test]
fn backup_json_roundtrip_and_strict_validation() {
    let now = ts("2026-12-13T12:00:00Z");
    let settings = SyncedUserSettings {
        home_currency: curr("PHP"),
        theme: LegacyThemeWire::Cockpit,
        hours_of_work: HoursOfWorkConfig {
            enabled: false,
            hourly_rate_minor: None,
        },
        alerts: AlertSchedule::disabled("Asia/Manila"),
        updated_at: now,
    };
    let sub = make_sub(
        "Spotify",
        14900,
        "PHP",
        BillingCycle::Monthly {
            day_of_month: 16,
            anchor_date: date("2026-12-16"),
        },
        SubscriptionStatus::Active,
    );
    let json = export_backup_json(&settings, std::slice::from_ref(&sub), now).unwrap();
    let parsed = parse_backup_json(&json).unwrap();
    assert_eq!(parsed.schema_version, 2);
    assert_eq!(parsed.app, "renewpane");
    assert_eq!(parsed.subscriptions.len(), 1);
    assert_eq!(parsed.subscriptions[0].name, "Spotify");

    // Reject wrong schemaVersion
    let bad_ver = json.replace("\"schemaVersion\": 2", "\"schemaVersion\": 3");
    assert!(matches!(
        parse_backup_json(&bad_ver),
        Err(BackupError::UnsupportedSchemaVersion(3))
    ));

    // Reject wrong app
    let bad_app = json.replace("\"app\": \"renewpane\"", "\"app\": \"other\"");
    assert!(matches!(
        parse_backup_json(&bad_app),
        Err(BackupError::InvalidApp(_))
    ));

    // Reject javascript: URL
    let bad_url = json.replace("https://www.netflix.com/cancelplan", "javascript:alert(1)");
    assert!(matches!(
        parse_backup_json(&bad_url),
        Err(BackupError::InvalidJson(_))
    ));

    // M-03 regression: reject oversized JSON (> 10 MiB)
    let oversized = " ".repeat((MAX_BACKUP_FILE_BYTES as usize) + 1);
    assert!(matches!(
        parse_backup_json(&oversized),
        Err(BackupError::FileTooLarge { .. })
    ));

    // M-03 regression: reject malformed JSON
    assert!(matches!(
        parse_backup_json("{not valid json"),
        Err(BackupError::InvalidJson(_))
    ));

    // M-03 regression: reject unknown currency code
    let bad_curr = json.replace("\"PHP\"", "\"XYZ\"");
    assert!(matches!(
        parse_backup_json(&bad_curr),
        Err(BackupError::InvalidJson(_))
    ));

    // M-03 regression: reject notes > 500 chars
    let mut sub_bad_notes = sub.clone();
    sub_bad_notes.notes = "n".repeat(MAX_SUBSCRIPTION_NOTES_LEN + 1);
    let bad_notes = export_backup_json(&settings, &[sub_bad_notes], now).unwrap();
    assert!(matches!(
        parse_backup_json(&bad_notes),
        Err(BackupError::InvalidSubscriptionNotes { .. })
    ));

    // M-03 regression: reject cancelStepsHint > 300 chars
    let mut sub_bad_hint = sub.clone();
    sub_bad_hint.cancel_steps_hint = Some("h".repeat(MAX_CANCEL_STEPS_HINT_LEN + 1));
    let bad_hint = export_backup_json(&settings, &[sub_bad_hint], now).unwrap();
    assert!(matches!(
        parse_backup_json(&bad_hint),
        Err(BackupError::InvalidCancelStepsHint { .. })
    ));

    // M-03 regression: reject hoursOfWork enabled with null hourlyRateMinor
    let bad_hours = json.replace("\"enabled\": false", "\"enabled\": true");
    assert!(matches!(
        parse_backup_json(&bad_hours),
        Err(BackupError::InvalidHoursOfWorkConfig)
    ));

    // Import merge preserves newer local edit
    let mut newer_local = sub.clone();
    newer_local.name = "Spotify Duo".to_string();
    newer_local.updated_at = ts("2026-12-14T00:00:00Z");
    let merged = import_and_merge_backup(&json, &[newer_local], &settings).unwrap();
    assert_eq!(merged.merged_subscriptions[0].name, "Spotify Duo");
}

#[test]
fn lww_merge_handles_tombstones_and_settings() {
    let mut local = make_sub(
        "Local",
        100,
        "USD",
        BillingCycle::Monthly {
            day_of_month: 1,
            anchor_date: date("2026-12-01"),
        },
        SubscriptionStatus::Active,
    );
    let mut cloud = local.clone();
    cloud.name = "Cloud".to_string();
    cloud.updated_at = ts("2026-12-05T00:00:00Z");

    // Cloud newer -> Cloud wins
    let r1 = merge_subscriptions(std::slice::from_ref(&local), std::slice::from_ref(&cloud));
    assert_eq!(r1.merged[0].name, "Cloud");
    assert!(r1.to_push_ids.is_empty());

    // Local deleted later -> Local tombstone wins and is queued for push
    local.deleted_at = Some(ts("2026-12-06T00:00:00Z"));
    local.updated_at = ts("2026-12-06T00:00:00Z");
    let r2 = merge_subscriptions(std::slice::from_ref(&local), std::slice::from_ref(&cloud));
    assert!(r2.merged.is_empty());
    assert_eq!(r2.to_push_ids, vec![local.id]);

    // Settings LWW
    let s_local = SyncedUserSettings {
        home_currency: curr("PHP"),
        theme: LegacyThemeWire::Cockpit,
        hours_of_work: HoursOfWorkConfig {
            enabled: false,
            hourly_rate_minor: None,
        },
        alerts: AlertSchedule::disabled("UTC"),
        updated_at: ts("2026-12-02T00:00:00Z"),
    };
    let mut s_cloud = s_local.clone();
    s_cloud.home_currency = curr("USD");
    s_cloud.updated_at = ts("2026-12-02T00:00:00Z");
    let ms = merge_user_settings(&s_local, Some(&s_cloud));
    assert_eq!(ms.settings.home_currency, curr("USD"));
    assert!(!ms.should_push);
}

#[test]
fn palette_and_4_glass_presets_are_valid_and_zero_neon() {
    assert_eq!(palette::TEN_COLOR_ANCHORS.len(), 10);
    for hex in palette::TEN_COLOR_ANCHORS {
        assert!(HexColor::parse(hex).is_ok());
    }
    assert!(HexColor::parse(palette::STONE_400).is_ok());
    assert_eq!(palette::STONE_400, "#BFBCB6");

    let presets = GlassPresetId::all();
    assert_eq!(
        presets,
        [
            GlassPresetId::LiquidGlass,
            GlassPresetId::SmokedObsidian,
            GlassPresetId::WarmPaper,
            GlassPresetId::StoneStudio,
        ]
    );
    for p in presets {
        let spec = p.spec();
        assert!(spec.ior >= 1.0 && spec.ior <= 1.55);
        assert!(spec.smoke_alpha >= 0.25 && spec.smoke_alpha <= 0.92);
        assert_eq!(GlassPresetId::parse(p.as_str()), Some(p));
    }

    // Legacy graphite_frost must parse to LiquidGlass
    assert_eq!(
        GlassPresetId::parse("graphite_frost"),
        Some(GlassPresetId::LiquidGlass)
    );
    assert_eq!(GlassPresetId::parse("unknown"), None);

    // Default GlassUniformConfig uses LiquidGlass
    let default_cfg = GlassUniformConfig::default();
    let liquid_spec = GlassPresetId::LiquidGlass.spec();
    assert_eq!(default_cfg.smoke_alpha, liquid_spec.smoke_alpha);
    assert_eq!(default_cfg.rim_intensity, liquid_spec.rim_intensity);
    assert_eq!(liquid_spec.muted_ink.to_hex(), palette::STONE_300);

    // GlassAccentId (5 variants, zero Indigo)
    let accents = GlassAccentId::all();
    assert_eq!(
        accents,
        [
            GlassAccentId::ClearGlass,
            GlassAccentId::Coral,
            GlassAccentId::Sage,
            GlassAccentId::Sky,
            GlassAccentId::Amber,
        ]
    );
    assert_eq!(GlassAccentId::ClearGlass.hex(), None);
    assert_eq!(GlassAccentId::Coral.hex(), Some(palette::CORAL_500));
    assert_eq!(GlassAccentId::Sage.hex(), Some(palette::SAGE_500));
    assert_eq!(GlassAccentId::Sky.hex(), Some(palette::SKY_500));
    assert_eq!(GlassAccentId::Amber.hex(), Some(palette::AMBER_400));
    for a in accents {
        assert_eq!(GlassAccentId::parse(a.as_str()), Some(a));
        assert!(!a.label().is_empty());
    }

    // TextScale
    assert_eq!(TextScale::Normal.as_str(), "normal");
    assert_eq!(TextScale::Normal.label(), "Normal");
    assert!((TextScale::Normal.factor() - 1.0).abs() < 1e-6);
    assert_eq!(TextScale::Large.as_str(), "large");
    assert_eq!(TextScale::Large.label(), "Large");
    assert!((TextScale::Large.factor() - 1.125).abs() < 1e-6);
    assert_eq!(TextScale::parse("normal"), Some(TextScale::Normal));
    assert_eq!(TextScale::parse("large"), Some(TextScale::Large));
    assert_eq!(TextScale::parse("other"), None);

    // UserSettings defaults
    let defaults = UserSettings::default_new(ts("2026-12-13T12:00:00Z"));
    assert_eq!(defaults.glass_preset, GlassPresetId::LiquidGlass);
    assert_eq!(defaults.glass_accent, GlassAccentId::ClearGlass);
    assert!(!defaults.radar_backdrop);
    assert_eq!(defaults.text_scale, TextScale::Normal);
    assert!((defaults.glass_uniforms.corner_radius - 14.0).abs() < 1e-6);

    // Preset corner_radius, rim_intensity, and dispersion defaults
    assert!((liquid_spec.rim_intensity - 0.34).abs() < 1e-6);
    assert!((liquid_spec.dispersion - 0.05).abs() < 1e-6);
    assert!((liquid_spec.corner_radius - 14.0).abs() < 1e-6);
    assert!((GlassPresetId::SmokedObsidian.spec().rim_intensity - 0.30).abs() < 1e-6);
    assert!((GlassPresetId::SmokedObsidian.spec().dispersion - 0.04).abs() < 1e-6);
    assert!((GlassPresetId::WarmPaper.spec().rim_intensity - 0.26).abs() < 1e-6);
    assert!((GlassPresetId::WarmPaper.spec().dispersion - 0.02).abs() < 1e-6);
    assert!((GlassPresetId::StoneStudio.spec().rim_intensity - 0.28).abs() < 1e-6);
    assert!((GlassPresetId::StoneStudio.spec().dispersion - 0.02).abs() < 1e-6);
}

#[test]
fn glass_uniform_config_deserializes_legacy_json_without_corner_radius() {
    let legacy_json = r#"{
        "ior": 1.42,
        "dispersion": 0.05,
        "blurPx": 18.0,
        "smokeAlpha": 0.48,
        "rimIntensity": 0.34,
        "grainAmount": 0.025,
        "lightAngleRad": 5.4978,
        "cursorTrack": true
    }"#;
    let parsed: GlassUniformConfig = serde_json::from_str(legacy_json).expect("legacy json parses");
    assert!((parsed.corner_radius - 14.0).abs() < 1e-6);
}
