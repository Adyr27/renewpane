use chrono::Datelike;

use super::billing_math::add_days;
use super::ids::{
    HexColor, IsoCurrencyCode, IsoDate, IsoTimestamp, MinorUnitAmount, SafeHttpUrl, ServiceSlug,
    SubscriptionId,
};
use super::subscription::{
    BillingCycle, RecurringCycleKind, ServiceCategory, Subscription, SubscriptionStatus,
};
use crate::catalog::services::CatalogRegistry;
use crate::fx::convert::FxRateSnapshot;

pub const SAMPLE_BILL_IDS: [&str; 3] = [
    "5a3b1e00-0000-4000-8000-000000000001",
    "5a3b1e00-0000-4000-8000-000000000002",
    "5a3b1e00-0000-4000-8000-000000000003",
];

pub fn sample_bill_uuid_ids() -> [SubscriptionId; 3] {
    [
        SubscriptionId::parse(SAMPLE_BILL_IDS[0]).expect("valid sample id 1"),
        SubscriptionId::parse(SAMPLE_BILL_IDS[1]).expect("valid sample id 2"),
        SubscriptionId::parse(SAMPLE_BILL_IDS[2]).expect("valid sample id 3"),
    ]
}

pub fn is_sample_bill(id: &SubscriptionId) -> bool {
    let raw = id.to_string();
    SAMPLE_BILL_IDS.contains(&raw.as_str())
}

pub fn sample_bills(
    today: IsoDate,
    home: IsoCurrencyCode,
    catalog: &CatalogRegistry,
    now: IsoTimestamp,
) -> Vec<Subscription> {
    let fx = FxRateSnapshot::bundled();
    let notes = "Sample bill. Clear it anytime in Settings.".to_string();

    let netflix_due = add_days(today, 3);
    let spotify_due = add_days(today, 10);
    let adobe_ends = add_days(today, 5);

    let resolve = |slug: &str,
                   fallback_name: &str,
                   fallback_cat: ServiceCategory,
                   fallback_hex: &str,
                   fallback_minor: i64| {
        if let Some(svc) = catalog.find_by_slug(slug) {
            let plan = CatalogRegistry::primary_plan_for_currency(svc, home);
            let resolved = plan.resolve_price(home, &fx);
            let color = HexColor::parse(&svc.brand_color)
                .unwrap_or_else(|_| HexColor::parse(fallback_hex).expect("valid fallback hex"));
            let cancel_url = if svc.cancel_url.is_empty() {
                None
            } else {
                SafeHttpUrl::parse(&svc.cancel_url).ok()
            };
            let hint = if svc.cancel_steps_hint.is_empty() {
                None
            } else {
                Some(svc.cancel_steps_hint.clone())
            };
            (
                svc.name.clone(),
                svc.category,
                resolved.amount_minor,
                resolved.currency,
                plan.cycle,
                color,
                cancel_url,
                hint,
            )
        } else {
            (
                fallback_name.to_string(),
                fallback_cat,
                MinorUnitAmount::new(fallback_minor).unwrap_or(MinorUnitAmount::ZERO),
                home,
                RecurringCycleKind::Monthly,
                HexColor::parse(fallback_hex).expect("valid fallback hex"),
                None,
                None,
            )
        }
    };

    let (nf_name, nf_cat, nf_amt, nf_ccy, _nf_cycle, nf_color, nf_url, nf_hint) = resolve(
        "netflix",
        "Netflix",
        ServiceCategory::Streaming,
        "#E50914",
        1799,
    );
    let (sp_name, sp_cat, sp_amt, sp_ccy, _sp_cycle, sp_color, sp_url, sp_hint) = resolve(
        "spotify",
        "Spotify",
        ServiceCategory::Music,
        "#1DB954",
        1199,
    );
    let (ad_name, ad_cat, ad_amt, ad_ccy, ad_cycle, ad_color, ad_url, ad_hint) = resolve(
        "adobe-cc",
        "Adobe Creative Cloud",
        ServiceCategory::Productivity,
        "#FA0F00",
        5999,
    );

    let ids = sample_bill_uuid_ids();

    vec![
        Subscription {
            id: ids[0],
            name: nf_name,
            service_slug: Some(ServiceSlug::parse("netflix").expect("valid slug")),
            category: nf_cat,
            amount_minor: nf_amt,
            currency_code: nf_ccy,
            cycle: BillingCycle::Monthly {
                day_of_month: netflix_due.as_naive().day() as u8,
                anchor_date: netflix_due,
            },
            status: SubscriptionStatus::Active,
            cancel_url: nf_url,
            cancel_steps_hint: nf_hint,
            notes: notes.clone(),
            brand_color: nf_color,
            created_at: now,
            updated_at: now,
            deleted_at: None,
        },
        Subscription {
            id: ids[1],
            name: sp_name,
            service_slug: Some(ServiceSlug::parse("spotify").expect("valid slug")),
            category: sp_cat,
            amount_minor: sp_amt,
            currency_code: sp_ccy,
            cycle: BillingCycle::Monthly {
                day_of_month: spotify_due.as_naive().day() as u8,
                anchor_date: spotify_due,
            },
            status: SubscriptionStatus::Active,
            cancel_url: sp_url,
            cancel_steps_hint: sp_hint,
            notes: notes.clone(),
            brand_color: sp_color,
            created_at: now,
            updated_at: now,
            deleted_at: None,
        },
        Subscription {
            id: ids[2],
            name: ad_name,
            service_slug: Some(ServiceSlug::parse("adobe-cc").expect("valid slug")),
            category: ad_cat,
            amount_minor: MinorUnitAmount::ZERO,
            currency_code: ad_ccy,
            cycle: BillingCycle::Trial {
                duration_days: 7,
                trial_ends_on: adobe_ends,
                post_trial_cycle: ad_cycle,
                post_trial_amount_minor: ad_amt,
                auto_renews: true,
            },
            status: SubscriptionStatus::Active,
            cancel_url: ad_url,
            cancel_steps_hint: ad_hint,
            notes,
            brand_color: ad_color,
            created_at: now,
            updated_at: now,
            deleted_at: None,
        },
    ]
}
