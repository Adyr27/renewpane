use chrono::Datelike;
use renewpane_core::catalog::brand_icons::default_icon_slug_for_category;
use renewpane_core::domain::billing_math::add_days;
use renewpane_core::domain::ids::{
    HexColor, IsoCurrencyCode, IsoDate, IsoTimestamp, MinorUnitAmount, SafeHttpUrl, ServiceSlug,
    SubscriptionId,
};
use renewpane_core::domain::subscription::{
    BillingCycle, CustomIntervalUnit, RecurringCycleKind, ServiceCategory, Subscription,
    SubscriptionStatus,
};

#[allow(clippy::too_many_arguments)]
fn sub_with_slug(
    name: &str,
    slug: &str,
    cat: ServiceCategory,
    minor: i64,
    ccy: &str,
    cycle: BillingCycle,
    status: SubscriptionStatus,
    cancel_url: Option<&str>,
    notes: &str,
    brand_hex: &str,
    now: IsoTimestamp,
) -> Subscription {
    Subscription {
        id: SubscriptionId::new_v4(),
        name: name.to_string(),
        service_slug: Some(ServiceSlug::parse(slug).expect("valid fixture slug")),
        category: cat,
        amount_minor: MinorUnitAmount::new(minor).expect("non-negative"),
        currency_code: IsoCurrencyCode::parse(ccy).expect("valid ccy"),
        cycle,
        status,
        cancel_url: cancel_url.map(|u| SafeHttpUrl::parse(u).expect("valid url")),
        cancel_steps_hint: None,
        notes: notes.to_string(),
        brand_color: HexColor::parse(brand_hex).expect("valid hex"),
        created_at: now,
        updated_at: now,
        deleted_at: None,
    }
}

pub fn seed_rich_fixture(today: IsoDate, now: IsoTimestamp) -> Vec<Subscription> {
    let t_naive = today.as_naive();
    let day1 = IsoDate::from_naive(
        chrono::NaiveDate::from_ymd_opt(t_naive.year(), t_naive.month(), 1).unwrap_or(t_naive),
    );
    let day3 = IsoDate::from_naive(
        chrono::NaiveDate::from_ymd_opt(t_naive.year(), t_naive.month(), 3).unwrap_or(t_naive),
    );
    let d1 = add_days(today, 1);
    let d2 = add_days(today, 2);
    let d4 = add_days(today, 4);
    let d6 = add_days(today, 6);
    let d9 = add_days(today, 9);
    let d12 = add_days(today, 12);
    let d18 = add_days(today, 18);

    vec![
        sub_with_slug(
            "Adobe Creative Cloud",
            "adobe-cc",
            ServiceCategory::Productivity,
            0,
            "USD",
            BillingCycle::Trial {
                duration_days: 7,
                trial_ends_on: d2,
                post_trial_cycle: RecurringCycleKind::Monthly,
                post_trial_amount_minor: MinorUnitAmount::new(5999).unwrap(),
                auto_renews: true,
            },
            SubscriptionStatus::Active,
            Some("https://account.adobe.com/plans"),
            "Annual photography & apps trial.",
            "#FF0000",
            now,
        ),
        sub_with_slug(
            "Netflix Standard",
            "netflix",
            ServiceCategory::Streaming,
            1799,
            "USD",
            BillingCycle::Monthly {
                day_of_month: d1.as_naive().day() as u8,
                anchor_date: d1,
            },
            SubscriptionStatus::Active,
            Some("https://www.netflix.com/cancelplan"),
            "",
            "#E50914",
            now,
        ),
        sub_with_slug(
            "Spotify Duo",
            "spotify",
            ServiceCategory::Music,
            1499,
            "USD",
            BillingCycle::Monthly {
                day_of_month: d4.as_naive().day() as u8,
                anchor_date: d4,
            },
            SubscriptionStatus::Active,
            Some("https://www.spotify.com/account"),
            "",
            "#1DB954",
            now,
        ),
        sub_with_slug(
            "ChatGPT Plus",
            "openai-chatgpt",
            ServiceCategory::Ai,
            2000,
            "USD",
            BillingCycle::Monthly {
                day_of_month: d6.as_naive().day() as u8,
                anchor_date: d6,
            },
            SubscriptionStatus::Active,
            Some("https://chatgpt.com/"),
            "",
            "#10A37F",
            now,
        ),
        sub_with_slug(
            "YouTube Premium",
            "youtube-premium",
            ServiceCategory::Streaming,
            1399,
            "USD",
            BillingCycle::Monthly {
                day_of_month: d9.as_naive().day() as u8,
                anchor_date: d9,
            },
            SubscriptionStatus::Active,
            Some("https://www.youtube.com/paid_memberships"),
            "",
            "#FF0000",
            now,
        ),
        sub_with_slug(
            "Disney+",
            "disney-plus",
            ServiceCategory::Streaming,
            1599,
            "USD",
            BillingCycle::Monthly {
                day_of_month: d12.as_naive().day() as u8,
                anchor_date: d12,
            },
            SubscriptionStatus::Active,
            Some("https://www.disneyplus.com/account"),
            "",
            "#113CCF",
            now,
        ),
        sub_with_slug(
            "Canva Pro",
            "canva",
            ServiceCategory::Productivity,
            11999,
            "USD",
            BillingCycle::Yearly {
                month: d18.as_naive().month() as u8,
                day_of_month: d18.as_naive().day() as u8,
                anchor_date: d18,
            },
            SubscriptionStatus::Active,
            Some("https://www.canva.com/settings/billing-and-plans"),
            "",
            "#00C4CC",
            now,
        ),
        sub_with_slug(
            "Monthly Rent",
            "icon-home",
            ServiceCategory::Housing,
            125000,
            "USD",
            BillingCycle::Monthly {
                day_of_month: 1,
                anchor_date: day1,
            },
            SubscriptionStatus::Active,
            None,
            "Apartment lease",
            "#6E8A6A",
            now,
        ),
        sub_with_slug(
            "Gym Membership",
            "icon-dumbbell",
            ServiceCategory::Fitness,
            2500,
            "USD",
            BillingCycle::CustomInterval {
                every: 2,
                unit: CustomIntervalUnit::Weeks,
                anchor_date: day3,
            },
            SubscriptionStatus::Active,
            None,
            "",
            "#E2664B",
            now,
        ),
        sub_with_slug(
            "Electricity",
            default_icon_slug_for_category(ServiceCategory::Utilities),
            ServiceCategory::Utilities,
            8500,
            "USD",
            BillingCycle::Monthly {
                day_of_month: 18,
                anchor_date: IsoDate::from_naive(
                    chrono::NaiveDate::from_ymd_opt(t_naive.year(), t_naive.month(), 18)
                        .unwrap_or(t_naive),
                ),
            },
            SubscriptionStatus::Active,
            None,
            "",
            "#E0A23A",
            now,
        ),
        sub_with_slug(
            "Phone Plan",
            default_icon_slug_for_category(ServiceCategory::Telecom),
            ServiceCategory::Telecom,
            4500,
            "USD",
            BillingCycle::Monthly {
                day_of_month: 22,
                anchor_date: IsoDate::from_naive(
                    chrono::NaiveDate::from_ymd_opt(t_naive.year(), t_naive.month(), 22)
                        .unwrap_or(t_naive),
                ),
            },
            SubscriptionStatus::Active,
            None,
            "",
            "#4C93C9",
            now,
        ),
        sub_with_slug(
            "Hulu",
            "hulu",
            ServiceCategory::Streaming,
            999,
            "USD",
            BillingCycle::Monthly {
                day_of_month: 25,
                anchor_date: IsoDate::from_naive(
                    chrono::NaiveDate::from_ymd_opt(t_naive.year(), t_naive.month(), 25)
                        .unwrap_or(t_naive),
                ),
            },
            SubscriptionStatus::CancelQueued { queued_at: now },
            Some("https://secure.hulu.com/account"),
            "Cancel before next cycle.",
            "#1CE783",
            now,
        ),
    ]
}

pub fn seed_stress_fixture(today: IsoDate, now: IsoTimestamp) -> Vec<Subscription> {
    let t_naive = today.as_naive();
    let day18 = IsoDate::from_naive(
        chrono::NaiveDate::from_ymd_opt(t_naive.year(), t_naive.month(), 18).unwrap_or(t_naive),
    );
    let long_notes: String =
        "Detailed billing note for stress testing text wrapping across small Android screens. "
            .repeat(4)
            .chars()
            .take(300)
            .collect();

    let mut out = vec![
        sub_with_slug(
            "Super Long Streaming Service Name That Keeps Going Premium Family Plan Extra 123",
            "netflix",
            ServiceCategory::Streaming,
            2499,
            "USD",
            BillingCycle::Monthly {
                day_of_month: 18,
                anchor_date: day18,
            },
            SubscriptionStatus::Active,
            Some("https://www.netflix.com/cancelplan"),
            &long_notes,
            "#E50914",
            now,
        ),
        sub_with_slug(
            "Tokyo Fiber Annual",
            "icon-wifi",
            ServiceCategory::Telecom,
            1234567,
            "JPY",
            BillingCycle::Monthly {
                day_of_month: 18,
                anchor_date: day18,
            },
            SubscriptionStatus::Active,
            None,
            "",
            "#4C93C9",
            now,
        ),
        sub_with_slug(
            "Kuwait Cloud Vault",
            "icloud",
            ServiceCategory::Cloud,
            12345,
            "KWD",
            BillingCycle::Monthly {
                day_of_month: 18,
                anchor_date: day18,
            },
            SubscriptionStatus::Active,
            None,
            "",
            "#3693F3",
            now,
        ),
        sub_with_slug(
            "Free Tier Monitor",
            "github-copilot",
            ServiceCategory::Productivity,
            0,
            "USD",
            BillingCycle::CustomInterval {
                every: 365,
                unit: CustomIntervalUnit::Days,
                anchor_date: day18,
            },
            SubscriptionStatus::Active,
            None,
            "",
            "#1F1E1C",
            now,
        ),
    ];

    // Add 3 overlapping trials + 5 more bills on day18 so day18 has 12 total bills (+10 badge in calendar)
    let trial_slugs = [
        ("Adobe Creative Cloud Trial", "adobe-cc", 1_i64, 5999_i64),
        ("Figma Pro Trial", "figma", 2_i64, 1500_i64),
        ("Cursor Pro Trial", "cursor", 3_i64, 2000_i64),
    ];
    for (name, slug, offset, post_amt) in trial_slugs {
        let end = add_days(today, offset);
        out.push(sub_with_slug(
            name,
            slug,
            ServiceCategory::Productivity,
            0,
            "USD",
            BillingCycle::Trial {
                duration_days: 7,
                trial_ends_on: end,
                post_trial_cycle: RecurringCycleKind::Monthly,
                post_trial_amount_minor: MinorUnitAmount::new(post_amt).unwrap(),
                auto_renews: true,
            },
            SubscriptionStatus::Active,
            None,
            "",
            "#FA0F00",
            now,
        ));
    }

    // Ensure at least 12 bills fall on day18 (we already have 4 on day18, plus any trials whose end happens to be day18).
    let on_18_now = out
        .iter()
        .filter(|s| {
            !renewpane_core::domain::billing_math::cycle_occurrences_in_month(
                &s.cycle,
                t_naive.year(),
                t_naive.month(),
            )
            .into_iter()
            .filter(|&d| d == 18)
            .collect::<Vec<_>>()
            .is_empty()
        })
        .count();

    let extra_slugs = [
        ("Spotify", "spotify", ServiceCategory::Music, 1199),
        ("Claude Pro", "anthropic-claude", ServiceCategory::Ai, 2000),
        ("Notion Plus", "notion", ServiceCategory::Productivity, 1000),
        ("1Password", "1password", ServiceCategory::Cloud, 299),
        ("Bitwarden", "bitwarden", ServiceCategory::Cloud, 100),
        (
            "Discord Nitro",
            "discord-nitro",
            ServiceCategory::Gaming,
            999,
        ),
        ("Google One", "google-one", ServiceCategory::Cloud, 199),
        ("Dropbox Plus", "dropbox", ServiceCategory::Cloud, 1199),
        ("Canva Pro", "canva", ServiceCategory::Productivity, 1499),
    ];

    let needed = 12usize.saturating_sub(on_18_now);
    for (name, slug, cat, amt) in extra_slugs.into_iter().take(needed) {
        out.push(sub_with_slug(
            name,
            slug,
            cat,
            amt,
            "USD",
            BillingCycle::Monthly {
                day_of_month: 18,
                anchor_date: day18,
            },
            SubscriptionStatus::Active,
            None,
            "",
            "#4C93C9",
            now,
        ));
    }

    out
}
