use renewpane_core::domain::billing_math::{
    add_days, compute_trial_bomb_exposure_minor, cycle_occurrences_in_month, get_next_7_days_radar,
    get_next_billing_date, monthly_equivalent_minor, normalize_monthly_minor,
    normalize_yearly_minor, occurrences_in_month,
};
use renewpane_core::domain::ids::{
    HexColor, IsoCurrencyCode, IsoDate, IsoTimestamp, MinorUnitAmount, SafeHttpUrl, ServiceSlug,
    SubscriptionId,
};
use renewpane_core::domain::subscription::{
    BillingCycle, CustomIntervalUnit, RecurringCycleKind, ServiceCategory, Subscription,
    SubscriptionStatus,
};
use renewpane_core::export::ics::generate_ics_calendar;
use renewpane_core::fx::convert::FxRateSnapshot;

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
        cancel_steps_hint: None,
        notes: String::new(),
        brand_color: HexColor::parse("#E50914").unwrap(),
        created_at: ts("2026-01-01T00:00:00Z"),
        updated_at: ts("2026-01-01T00:00:00Z"),
        deleted_at: None,
    }
}

#[test]
fn occurrences_in_month_weekly_returns_4_or_5_days() {
    let sub = make_sub(
        "Weekly Box",
        500,
        "USD",
        BillingCycle::Weekly {
            anchor_date: date("2026-01-01"),
        },
        SubscriptionStatus::Active,
    );
    assert_eq!(occurrences_in_month(&sub, 2026, 1), vec![1, 8, 15, 22, 29]);
    assert_eq!(occurrences_in_month(&sub, 2026, 2), vec![5, 12, 19, 26]);
}

#[test]
fn occurrences_in_month_biweekly_custom_interval() {
    let cycle = BillingCycle::CustomInterval {
        every: 2,
        unit: CustomIntervalUnit::Weeks,
        anchor_date: date("2026-01-01"),
    };
    assert_eq!(cycle_occurrences_in_month(&cycle, 2026, 1), vec![1, 15, 29]);
    assert_eq!(cycle_occurrences_in_month(&cycle, 2026, 2), vec![12, 26]);
}

#[test]
fn occurrences_in_month_every_n_days() {
    let cycle = BillingCycle::CustomInterval {
        every: 10,
        unit: CustomIntervalUnit::Days,
        anchor_date: date("2026-01-01"),
    };
    assert_eq!(
        cycle_occurrences_in_month(&cycle, 2026, 1),
        vec![1, 11, 21, 31]
    );
    assert_eq!(cycle_occurrences_in_month(&cycle, 2026, 2), vec![10, 20]);
    assert_eq!(cycle_occurrences_in_month(&cycle, 2026, 3), vec![2, 12, 22]);
}

#[test]
fn occurrences_in_month_clamps_month_end_and_leap_years() {
    let monthly_31 = BillingCycle::Monthly {
        day_of_month: 31,
        anchor_date: date("2026-01-31"),
    };
    assert_eq!(cycle_occurrences_in_month(&monthly_31, 2026, 2), vec![28]);
    assert_eq!(cycle_occurrences_in_month(&monthly_31, 2026, 4), vec![30]);
    assert_eq!(cycle_occurrences_in_month(&monthly_31, 2028, 2), vec![29]);

    let yearly_leap = BillingCycle::Yearly {
        month: 2,
        day_of_month: 29,
        anchor_date: date("2024-02-29"),
    };
    assert_eq!(cycle_occurrences_in_month(&yearly_leap, 2024, 2), vec![29]);
    assert_eq!(cycle_occurrences_in_month(&yearly_leap, 2025, 2), vec![28]);
    assert_eq!(cycle_occurrences_in_month(&yearly_leap, 2028, 2), vec![29]);

    let every_2_mo = BillingCycle::CustomInterval {
        every: 2,
        unit: CustomIntervalUnit::Months,
        anchor_date: date("2026-01-31"),
    };
    assert_eq!(cycle_occurrences_in_month(&every_2_mo, 2026, 1), vec![31]);
    assert_eq!(
        cycle_occurrences_in_month(&every_2_mo, 2026, 2),
        Vec::<u32>::new()
    );
    assert_eq!(cycle_occurrences_in_month(&every_2_mo, 2026, 3), vec![31]);
    assert_eq!(
        cycle_occurrences_in_month(&every_2_mo, 2026, 4),
        Vec::<u32>::new()
    );

    let every_1_mo = BillingCycle::CustomInterval {
        every: 1,
        unit: CustomIntervalUnit::Months,
        anchor_date: date("2026-01-31"),
    };
    assert_eq!(cycle_occurrences_in_month(&every_1_mo, 2026, 2), vec![28]);
    assert_eq!(cycle_occurrences_in_month(&every_1_mo, 2028, 2), vec![29]);
}

#[test]
fn occurrences_in_month_empty_before_anchor_and_for_paused_or_cancelled() {
    let active = make_sub(
        "Rent",
        150000,
        "PHP",
        BillingCycle::Monthly {
            day_of_month: 15,
            anchor_date: date("2026-03-15"),
        },
        SubscriptionStatus::Active,
    );
    assert!(occurrences_in_month(&active, 2026, 2).is_empty());
    assert_eq!(occurrences_in_month(&active, 2026, 3), vec![15]);

    let paused = make_sub(
        "Paused",
        1000,
        "USD",
        BillingCycle::Weekly {
            anchor_date: date("2026-01-01"),
        },
        SubscriptionStatus::Paused {
            paused_at: ts("2026-01-05T00:00:00Z"),
        },
    );
    assert!(occurrences_in_month(&paused, 2026, 1).is_empty());

    let cancelled = make_sub(
        "Cancelled",
        1000,
        "USD",
        BillingCycle::Weekly {
            anchor_date: date("2026-01-01"),
        },
        SubscriptionStatus::Cancelled {
            cancelled_at: ts("2026-01-05T00:00:00Z"),
        },
    );
    assert!(occurrences_in_month(&cancelled, 2026, 1).is_empty());

    let mut deleted = active.clone();
    deleted.deleted_at = Some(ts("2026-03-01T00:00:00Z"));
    assert!(occurrences_in_month(&deleted, 2026, 3).is_empty());
}

#[test]
fn next_billing_date_agrees_with_occurrences_in_month_property() {
    use chrono::Datelike;

    let cycles = [
        BillingCycle::Weekly {
            anchor_date: date("2026-01-03"),
        },
        BillingCycle::CustomInterval {
            every: 2,
            unit: CustomIntervalUnit::Weeks,
            anchor_date: date("2026-01-05"),
        },
        BillingCycle::CustomInterval {
            every: 10,
            unit: CustomIntervalUnit::Days,
            anchor_date: date("2026-01-01"),
        },
        BillingCycle::Monthly {
            day_of_month: 31,
            anchor_date: date("2026-01-31"),
        },
        BillingCycle::Quarterly {
            day_of_month: 31,
            anchor_date: date("2026-01-31"),
        },
        BillingCycle::CustomInterval {
            every: 2,
            unit: CustomIntervalUnit::Months,
            anchor_date: date("2026-01-31"),
        },
        BillingCycle::Yearly {
            month: 2,
            day_of_month: 29,
            anchor_date: date("2024-02-29"),
        },
    ];

    let start = date("2026-01-01");
    for cycle in &cycles {
        for offset in 0..365 {
            let d = add_days(start, offset);
            let nd = d.as_naive();
            let occs = cycle_occurrences_in_month(cycle, nd.year(), nd.month());
            let next = get_next_billing_date(cycle, d);
            assert_eq!(
                next == d,
                occs.contains(&nd.day()),
                "parity mismatch on {d} for {cycle:?}: next={next}, occs={occs:?}"
            );
        }
    }
}

#[test]
fn monthly_and_yearly_normalization_parity() {
    let amt = minor(1200);
    let anchor = date("2026-01-01");

    assert_eq!(
        monthly_equivalent_minor(
            amt,
            &BillingCycle::CustomInterval {
                every: 1,
                unit: CustomIntervalUnit::Weeks,
                anchor_date: anchor,
            }
        ),
        normalize_monthly_minor(
            amt,
            &BillingCycle::Weekly {
                anchor_date: anchor
            }
        )
    );

    // Every 2 weeks = 26 times/year -> 26/12 per month, 26*amt per year
    let biweekly = BillingCycle::CustomInterval {
        every: 2,
        unit: CustomIntervalUnit::Weeks,
        anchor_date: anchor,
    };
    assert_eq!(normalize_yearly_minor(amt, &biweekly), minor(1200 * 26));
    assert_eq!(
        normalize_monthly_minor(amt, &biweekly),
        minor(((1200_f64 * 26.0) / 12.0).round() as i64)
    );

    assert_eq!(
        normalize_monthly_minor(
            amt,
            &BillingCycle::CustomInterval {
                every: 1,
                unit: CustomIntervalUnit::Months,
                anchor_date: anchor,
            }
        ),
        normalize_monthly_minor(
            amt,
            &BillingCycle::Monthly {
                day_of_month: 1,
                anchor_date: anchor,
            }
        )
    );

    assert_eq!(
        normalize_monthly_minor(
            amt,
            &BillingCycle::CustomInterval {
                every: 3,
                unit: CustomIntervalUnit::Months,
                anchor_date: anchor,
            }
        ),
        normalize_monthly_minor(
            amt,
            &BillingCycle::Quarterly {
                day_of_month: 1,
                anchor_date: anchor,
            }
        )
    );

    assert_eq!(
        normalize_monthly_minor(
            amt,
            &BillingCycle::CustomInterval {
                every: 12,
                unit: CustomIntervalUnit::Months,
                anchor_date: anchor,
            }
        ),
        normalize_monthly_minor(
            amt,
            &BillingCycle::Yearly {
                month: 1,
                day_of_month: 1,
                anchor_date: anchor,
            }
        )
    );

    assert_eq!(
        normalize_yearly_minor(
            amt,
            &BillingCycle::CustomInterval {
                every: 365,
                unit: CustomIntervalUnit::Days,
                anchor_date: anchor,
            }
        ),
        normalize_yearly_minor(
            amt,
            &BillingCycle::Yearly {
                month: 1,
                day_of_month: 1,
                anchor_date: anchor,
            }
        )
    );

    // Invalid every=0 fails validate() and never panics / divides by zero
    let zero_days = BillingCycle::CustomInterval {
        every: 0,
        unit: CustomIntervalUnit::Days,
        anchor_date: anchor,
    };
    assert!(zero_days.validate().is_err());
    let _ = normalize_monthly_minor(amt, &zero_days);
    let _ = normalize_yearly_minor(amt, &zero_days);
    let _ = cycle_occurrences_in_month(&zero_days, 2026, 1);
}

#[test]
fn trial_v2_json_without_auto_renews_defaults_to_true() {
    let legacy_trial_json = r#"{
        "kind": "trial",
        "durationDays": 7,
        "trialEndsOn": "2026-12-20",
        "postTrialCycle": "monthly",
        "postTrialAmountMinor": 1549
    }"#;
    let parsed: BillingCycle = serde_json::from_str(legacy_trial_json).unwrap();
    assert!(matches!(
        parsed,
        BillingCycle::Trial {
            auto_renews: true,
            ..
        }
    ));

    let auto_stop_json = r#"{
        "kind": "trial",
        "durationDays": 14,
        "trialEndsOn": "2026-12-29",
        "postTrialCycle": "monthly",
        "postTrialAmountMinor": 0,
        "autoRenews": false
    }"#;
    let parsed_stop: BillingCycle = serde_json::from_str(auto_stop_json).unwrap();
    assert!(matches!(
        parsed_stop,
        BillingCycle::Trial {
            auto_renews: false,
            ..
        }
    ));
}

#[test]
fn trial_auto_stop_has_zero_bomb_exposure_and_zero_radar_due() {
    let fx = FxRateSnapshot::bundled();
    let bomb = make_sub(
        "Adobe Bomb",
        0,
        "USD",
        BillingCycle::Trial {
            duration_days: 7,
            trial_ends_on: date("2026-12-16"),
            post_trial_cycle: RecurringCycleKind::Monthly,
            post_trial_amount_minor: minor(5999),
            auto_renews: true,
        },
        SubscriptionStatus::Active,
    );
    let auto_stop = make_sub(
        "Kindle Free Trial",
        0,
        "USD",
        BillingCycle::Trial {
            duration_days: 14,
            trial_ends_on: date("2026-12-17"),
            post_trial_cycle: RecurringCycleKind::Monthly,
            post_trial_amount_minor: minor(1199),
            auto_renews: false,
        },
        SubscriptionStatus::Active,
    );

    let items = vec![bomb, auto_stop];
    assert_eq!(
        compute_trial_bomb_exposure_minor(&items, curr("USD"), &fx),
        minor(5999)
    );

    let radar = get_next_7_days_radar(&items, date("2026-12-15"));
    assert_eq!(radar.len(), 2);
    assert_eq!(radar[0].subscription.name, "Adobe Bomb");
    assert_eq!(radar[0].amount_due_minor, minor(5999));
    assert_eq!(radar[1].subscription.name, "Kindle Free Trial");
    assert_eq!(radar[1].amount_due_minor, minor(0));
}

#[test]
fn ics_export_emits_interval_rrule_for_custom_interval_and_auto_stop_trial() {
    let s1 = make_sub(
        "Biweekly Gym",
        2500,
        "USD",
        BillingCycle::CustomInterval {
            every: 2,
            unit: CustomIntervalUnit::Weeks,
            anchor_date: date("2026-12-15"),
        },
        SubscriptionStatus::Active,
    );
    let s2 = make_sub(
        "Filter Refill",
        1500,
        "USD",
        BillingCycle::CustomInterval {
            every: 10,
            unit: CustomIntervalUnit::Days,
            anchor_date: date("2026-12-15"),
        },
        SubscriptionStatus::Active,
    );
    let s3 = make_sub(
        "Car Insurance",
        35000,
        "USD",
        BillingCycle::CustomInterval {
            every: 6,
            unit: CustomIntervalUnit::Months,
            anchor_date: date("2026-12-15"),
        },
        SubscriptionStatus::Active,
    );
    let s4 = make_sub(
        "Safe Trial",
        0,
        "USD",
        BillingCycle::Trial {
            duration_days: 7,
            trial_ends_on: date("2026-12-18"),
            post_trial_cycle: RecurringCycleKind::Monthly,
            post_trial_amount_minor: minor(999),
            auto_renews: false,
        },
        SubscriptionStatus::Active,
    );

    let ics = generate_ics_calendar(
        &[s1, s2, s3, s4],
        date("2026-12-15"),
        ts("2026-12-15T00:00:00Z"),
    );
    assert!(ics.contains("RRULE:FREQ=WEEKLY;INTERVAL=2"));
    assert!(ics.contains("RRULE:FREQ=DAILY;INTERVAL=10"));
    assert!(ics.contains("RRULE:FREQ=MONTHLY;INTERVAL=6"));
    assert!(ics.contains("SUMMARY:Free Trial Ends: Safe Trial (auto-stops)"));
}

#[test]
fn service_category_supports_real_life_variants_and_serde_other_fallback() {
    for (raw, expected) in [
        ("housing", ServiceCategory::Housing),
        ("utilities", ServiceCategory::Utilities),
        ("family", ServiceCategory::Family),
        ("insurance", ServiceCategory::Insurance),
        ("transport", ServiceCategory::Transport),
    ] {
        assert_eq!(ServiceCategory::parse(raw), Some(expected));
        assert_eq!(expected.as_str(), raw);
        assert!(!expected.display_label().is_empty());
    }

    let unknown: ServiceCategory = serde_json::from_str("\"future_category\"").unwrap();
    assert_eq!(unknown, ServiceCategory::Other);
}
