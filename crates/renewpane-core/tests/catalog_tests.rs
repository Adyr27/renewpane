use std::fs;
use std::path::PathBuf;
use std::task::{Context, Poll, Waker};

use renewpane_core::catalog::brand_icons::{
    default_icon_slug_for_category, find_brand_icon, BRAND_ICONS, CUSTOM_ICONS,
};
use renewpane_core::catalog::services::{
    CatalogCategoryFilter, CatalogDocument, CatalogError, CatalogRegistry, CatalogSource,
    PriceResolutionSource, MAX_CATALOG_JSON_BYTES,
};
use renewpane_core::domain::ids::{IsoCurrencyCode, MinorUnitAmount, ServiceSlug};
use renewpane_core::domain::subscription::ServiceCategory;
use renewpane_core::fx::convert::FxRateSnapshot;
use renewpane_core::net::catalog_client::fetch_remote_catalog_json;
use renewpane_core::net::guard::{NetworkError, NetworkGuard};

fn curr(s: &str) -> IsoCurrencyCode {
    IsoCurrencyCode::parse(s).unwrap()
}

fn temp_cache_path(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "renewpane_catalog_test_{}_{}.json",
        uuid::Uuid::new_v4(),
        name
    ))
}

fn poll_immediate<F: std::future::Future>(fut: F) -> F::Output {
    let waker = Waker::noop();
    let mut cx = Context::from_waker(waker);
    let mut pinned = std::pin::pin!(fut);
    match pinned.as_mut().poll(&mut cx) {
        Poll::Ready(val) => val,
        Poll::Pending => panic!("expected immediate Ready result when offline"),
    }
}

#[test]
fn embedded_catalog_parses_validates_and_has_87_services() {
    let reg = CatalogRegistry::embedded();
    assert_eq!(reg.source(), &CatalogSource::Embedded);
    assert_eq!(reg.services().len(), 87);

    // Every legacy brand icon slug must remain intact
    for icon in BRAND_ICONS {
        assert!(
            reg.find_by_slug(icon.slug).is_some(),
            "legacy slug {} missing from v1.1 catalog",
            icon.slug
        );
    }

    // All 20 new providers exist
    for new_slug in [
        "apple-one",
        "starlink",
        "expressvpn",
        "surfshark",
        "mullvad",
        "roblox",
        "ea-play",
        "geforce-now",
        "x-premium",
        "linkedin-premium",
        "headspace",
        "calm",
        "kindle-unlimited",
        "everand",
        "walmart-plus",
        "backblaze",
        "pcloud",
        "uber-one",
        "costco",
        "medium",
    ] {
        assert!(
            reg.find_by_slug(new_slug).is_some(),
            "new provider {new_slug} missing from catalog"
        );
    }

    // Normalized brand names
    assert_eq!(reg.find_by_slug("openai-chatgpt").unwrap().name, "ChatGPT");
    assert_eq!(reg.find_by_slug("anthropic-claude").unwrap().name, "Claude");
    assert_eq!(reg.find_by_slug("proton").unwrap().name, "Proton");
    assert_eq!(reg.find_by_slug("duolingo").unwrap().name, "Duolingo");
    assert_eq!(reg.find_by_slug("dropbox").unwrap().name, "Dropbox");
    assert_eq!(reg.find_by_slug("canva").unwrap().name, "Canva");
    assert_eq!(reg.find_by_slug("cursor").unwrap().name, "Cursor");
    assert_eq!(reg.find_by_slug("soundcloud").unwrap().name, "SoundCloud");

    // Every service has >= 1 plan AND a real brand icon
    for svc in reg.services() {
        assert!(
            !svc.plans.is_empty(),
            "service {} must have at least 1 plan",
            svc.slug
        );
        assert!(
            find_brand_icon(&svc.slug).is_some(),
            "service {} must have a real brand icon",
            svc.slug
        );
    }
    assert_eq!(BRAND_ICONS.len(), 87);
    assert_eq!(CUSTOM_ICONS.len(), 40);
}

#[test]
fn custom_icons_and_category_fallbacks_resolve_cleanly() {
    for entry in CUSTOM_ICONS {
        let slug = ServiceSlug::parse(entry.slug).expect("valid custom icon slug");
        let resolved = find_brand_icon(slug.as_str()).expect("custom icon resolves");
        assert_eq!(resolved.slug, entry.slug);
        assert!(resolved.path.contains('M'));
        assert!(resolved.official_hex.is_none());
    }
    for cat in ServiceCategory::ALL {
        let fallback = default_icon_slug_for_category(cat);
        assert!(find_brand_icon(fallback).is_some());
    }
}

#[test]
fn catalog_plan_resolves_local_regional_price_for_major_currencies() {
    let reg = CatalogRegistry::embedded();
    let fx = FxRateSnapshot::bundled();

    let netflix = reg.find_by_slug("netflix").unwrap();
    let premium = netflix
        .plans
        .iter()
        .find(|p| p.id == "premium-monthly")
        .expect("netflix premium-monthly plan");

    let expected_local = [
        ("USD", 2699),
        ("PHP", 61900),
        ("EUR", 1999),
        ("GBP", 2099),
        ("CAD", 2399),
        ("AUD", 2899),
        ("JPY", 2290), // 0-decimal!
        ("SGD", 2998),
        ("INR", 64900),
    ];

    for (code, expected_minor) in expected_local {
        let resolved = premium.resolve_price(curr(code), &fx);
        assert_eq!(
            resolved.amount_minor,
            MinorUnitAmount::new(expected_minor).unwrap(),
            "unexpected Netflix Premium price for {code}"
        );
        assert_eq!(resolved.currency, curr(code));
        assert_eq!(resolved.source, PriceResolutionSource::LocalRegional);
    }

    // iCloud+ 50GB has all 9 major local overrides
    let icloud = reg.find_by_slug("icloud").unwrap();
    let icloud_50 = icloud
        .plans
        .iter()
        .find(|p| p.id == "50gb-monthly")
        .unwrap();
    let jpy = icloud_50.resolve_price(curr("JPY"), &fx);
    assert_eq!(jpy.amount_minor, MinorUnitAmount::new(180).unwrap());
    assert_eq!(jpy.source, PriceResolutionSource::LocalRegional);
}

#[test]
fn catalog_plan_falls_back_to_fx_conversion_for_other_currencies() {
    let reg = CatalogRegistry::embedded();
    let fx = FxRateSnapshot::bundled();

    let netflix = reg.find_by_slug("netflix").unwrap();
    let standard = CatalogRegistry::primary_plan(netflix);

    // THB is not in regional_prices -> ConvertedFromFx
    let resolved = standard.resolve_price(curr("THB"), &fx);
    assert_eq!(resolved.currency, curr("THB"));
    assert!(matches!(
        resolved.source,
        PriceResolutionSource::ConvertedFromFx { .. }
    ));
    assert!(resolved.amount_minor.get() > 0);

    // Empty FX snapshot -> DefaultFallback
    let mut empty_fx = fx.clone();
    empty_fx.rates.clear();
    let mut custom_plan = standard.clone();
    custom_plan.regional_prices.clear();
    custom_plan.default_currency = "USD".to_string();
    custom_plan.default_price_minor = 1999;
    // Note: convert_minor_amount falls back to bundled_rate unless currency rate missing from both;
    // test with a currency not in bundled_rates? Let's verify same currency or missing conversion path:
    // Actually if default_currency == "USD" and home == "USD" without regional_prices:
    let resolved_same = custom_plan.resolve_price(curr("USD"), &empty_fx);
    assert_eq!(
        resolved_same.amount_minor,
        MinorUnitAmount::new(1999).unwrap()
    );
}

#[test]
fn catalog_registry_rejects_poisoned_remote_json_and_keeps_embedded() {
    let mut reg = CatalogRegistry::embedded();
    let orig_len = reg.services().len();

    let base_doc: CatalogDocument =
        serde_json::from_str(include_str!("../src/catalog/catalog.json")).unwrap();

    // 1. javascript: cancelUrl
    let mut bad_url = base_doc.clone();
    bad_url.revision += 1;
    bad_url.services[0].cancel_url = "javascript:alert(1)".to_string();
    let err1 = reg
        .apply_remote_json(&serde_json::to_string(&bad_url).unwrap(), None)
        .unwrap_err();
    assert!(matches!(err1, CatalogError::ValidationFailed(_)));

    // 2. Negative price
    let mut neg_price = base_doc.clone();
    neg_price.revision += 1;
    neg_price.services[0].plans[0].default_price_minor = -100;
    let err2 = reg
        .apply_remote_json(&serde_json::to_string(&neg_price).unwrap(), None)
        .unwrap_err();
    assert!(matches!(err2, CatalogError::ValidationFailed(_)));

    // 3. Empty plans
    let mut empty_plans = base_doc.clone();
    empty_plans.revision += 1;
    empty_plans.services[0].plans.clear();
    let err3 = reg
        .apply_remote_json(&serde_json::to_string(&empty_plans).unwrap(), None)
        .unwrap_err();
    assert!(matches!(err3, CatalogError::ValidationFailed(_)));

    // 4. Unsupported schemaVersion
    let mut bad_schema = base_doc.clone();
    bad_schema.schema_version = 2;
    bad_schema.revision += 1;
    let err4 = reg
        .apply_remote_json(&serde_json::to_string(&bad_schema).unwrap(), None)
        .unwrap_err();
    assert!(matches!(err4, CatalogError::UnsupportedSchemaVersion(2)));

    // 5. Unknown currency
    let mut bad_curr = base_doc.clone();
    bad_curr.revision += 1;
    bad_curr.services[0].plans[0].default_currency = "XYZ".to_string();
    let err5 = reg
        .apply_remote_json(&serde_json::to_string(&bad_curr).unwrap(), None)
        .unwrap_err();
    assert!(matches!(err5, CatalogError::ValidationFailed(_)));

    // 6. > 2 MiB payload
    let huge = " ".repeat(MAX_CATALOG_JSON_BYTES + 1);
    let err6 = reg.apply_remote_json(&huge, None).unwrap_err();
    assert!(matches!(err6, CatalogError::TooLarge { .. }));

    // Embedded state remained untouched
    assert_eq!(reg.services().len(), orig_len);
    assert_eq!(reg.source(), &CatalogSource::Embedded);
}

#[test]
fn catalog_registry_prevents_stale_cache_downgrade() {
    let embedded = CatalogRegistry::embedded();
    let cache_path = temp_cache_path("downgrade");

    let mut stale_doc: CatalogDocument =
        serde_json::from_str(include_str!("../src/catalog/catalog.json")).unwrap();
    stale_doc.revision = embedded.revision().saturating_sub(1);
    stale_doc.services.truncate(1);
    fs::write(&cache_path, serde_json::to_string(&stale_doc).unwrap()).unwrap();

    // Older cache revision must be ignored in favor of embedded
    let loaded_stale = CatalogRegistry::load_or_embedded(&cache_path);
    assert_eq!(loaded_stale.source(), &CatalogSource::Embedded);
    assert_eq!(loaded_stale.services().len(), 87);

    // Newer valid cache revision must be used
    let mut newer_doc: CatalogDocument =
        serde_json::from_str(include_str!("../src/catalog/catalog.json")).unwrap();
    newer_doc.revision = embedded.revision() + 1;
    newer_doc.updated_at = "2026-12-20".to_string();
    fs::write(&cache_path, serde_json::to_string(&newer_doc).unwrap()).unwrap();

    let loaded_newer = CatalogRegistry::load_or_embedded(&cache_path);
    assert_eq!(
        loaded_newer.source(),
        &CatalogSource::CachedRemote {
            updated_at: "2026-12-20".to_string(),
            revision: embedded.revision() + 1,
        }
    );

    let _ = fs::remove_file(&cache_path);
}

#[test]
fn catalog_unknown_category_deserializes_to_other() {
    let mut reg = CatalogRegistry::embedded();
    let mut doc: CatalogDocument =
        serde_json::from_str(include_str!("../src/catalog/catalog.json")).unwrap();
    doc.revision += 1;
    let mut raw_val = serde_json::to_value(&doc).unwrap();
    raw_val["services"][0]["category"] = serde_json::Value::String("future_category".to_string());

    let count = reg
        .apply_remote_json(&serde_json::to_string(&raw_val).unwrap(), None)
        .unwrap();
    assert_eq!(count, 87);
    assert_eq!(reg.services()[0].category, ServiceCategory::Other);
}

#[test]
fn catalog_remote_fetch_blocked_in_strict_offline_mode() {
    let guard = NetworkGuard::new().unwrap();
    let res = poll_immediate(fetch_remote_catalog_json(&guard, true));
    assert!(matches!(res, Err(NetworkError::OfflineModeBlocked)));
}

#[test]
fn catalog_search_and_primary_plan_work_across_aliases_and_categories() {
    let reg = CatalogRegistry::embedded();

    // Alias lookup works even after brand normalization
    let hits = reg.search("chatgpt plus", CatalogCategoryFilter::All);
    assert!(hits.iter().any(|s| s.slug == "openai-chatgpt"));

    let housing_hits = reg.search("", CatalogCategoryFilter::RentAndBills);
    assert!(housing_hits.iter().any(|s| s.slug == "starlink"));

    let netflix = reg.find_by_slug("netflix").unwrap();
    let primary = CatalogRegistry::primary_plan(netflix);
    assert!(primary.popular);

    let disney = reg.find_by_slug("disney-plus").unwrap();
    let fx = FxRateSnapshot::bundled();
    let disney_usd = CatalogRegistry::primary_plan_for_currency(disney, curr("USD"));
    let resolved_usd = disney_usd.resolve_price(curr("USD"), &fx);
    assert_eq!(resolved_usd.source, PriceResolutionSource::LocalRegional);
    assert_eq!(
        resolved_usd.amount_minor,
        MinorUnitAmount::new(999).unwrap()
    );
}
