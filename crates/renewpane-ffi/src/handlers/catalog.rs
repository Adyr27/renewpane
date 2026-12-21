use renewpane_core::catalog::brand_icons::{
    default_icon_slug_for_category, find_brand_icon, BRAND_ICONS, CUSTOM_ICONS,
};
use renewpane_core::catalog::eclipse_fold::{
    ECLIPSE_FOLD_MICRO_DARK, ECLIPSE_FOLD_MICRO_LIGHT, ECLIPSE_FOLD_SVG_DARK,
    ECLIPSE_FOLD_SVG_LIGHT,
};
use renewpane_core::catalog::services::{CatalogCategoryFilter, CatalogRegistry};
use renewpane_core::domain::subscription::ServiceCategory;
use renewpane_core::fx::convert::format_minor_amount;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::dto::MoneyDto;
use crate::engine::with_engine;
use crate::error::FfiError;
use crate::format::format_recurring_phrase;

#[derive(Debug, Deserialize)]
struct SearchReq {
    #[serde(default)]
    query: String,
    #[serde(default = "default_cat")]
    category: String,
}

fn default_cat() -> String {
    "all".to_string()
}

#[derive(Debug, Deserialize)]
struct ServiceReq {
    slug: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ApplyRemoteReq {
    raw_json: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct CatalogServiceSummaryDto {
    slug: String,
    name: String,
    category: String,
    icon_slug: String,
    from_text: String,
}

fn parse_category_filter(raw: &str) -> (Option<ServiceCategory>, CatalogCategoryFilter) {
    let trimmed = raw.trim().to_ascii_lowercase();
    if trimmed.is_empty() || trimmed == "all" {
        return (None, CatalogCategoryFilter::All);
    }
    if let Some(cat) = ServiceCategory::parse(&trimmed) {
        return (Some(cat), CatalogCategoryFilter::All);
    }
    let filter = match trimmed.as_str() {
        "rent_and_bills" => CatalogCategoryFilter::RentAndBills,
        "gym_and_health" => CatalogCategoryFilter::GymAndHealth,
        _ => CatalogCategoryFilter::All,
    };
    (None, filter)
}

pub fn search(req_json: &str) -> Result<Value, FfiError> {
    let req: SearchReq = serde_json::from_str(req_json)?;
    let (exact_cat, cat_filter) = parse_category_filter(&req.category);

    with_engine(|engine| {
        let home = engine.settings.synced.home_currency;
        let fx = &engine.fx;
        let matches = engine.catalog.search(&req.query, cat_filter);

        let services: Vec<CatalogServiceSummaryDto> = matches
            .into_iter()
            .filter(|svc| exact_cat.is_none_or(|c| svc.category == c))
            .map(|svc| {
                let plan = CatalogRegistry::primary_plan_for_currency(svc, home);
                let resolved = plan.resolve_price(home, fx);
                let amt = format_minor_amount(resolved.amount_minor, resolved.currency);
                let phrase = format_recurring_phrase(plan.cycle);
                let icon_slug = if find_brand_icon(&svc.slug).is_some() {
                    svc.slug.clone()
                } else {
                    default_icon_slug_for_category(svc.category).to_string()
                };
                CatalogServiceSummaryDto {
                    slug: svc.slug.clone(),
                    name: svc.name.clone(),
                    category: svc.category.as_str().to_string(),
                    icon_slug,
                    from_text: format!("from {amt} {phrase}"),
                }
            })
            .collect();

        Ok(json!({ "services": services }))
    })
}

pub fn service(req_json: &str) -> Result<Value, FfiError> {
    let req: ServiceReq = serde_json::from_str(req_json)?;
    with_engine(|engine| {
        let svc = engine
            .catalog
            .find_by_slug(req.slug.trim())
            .ok_or_else(|| FfiError::not_found("That service was not found."))?;
        let home = engine.settings.synced.home_currency;
        let fx = &engine.fx;

        let plans: Vec<Value> = svc
            .plans
            .iter()
            .map(|p| {
                let resolved = p.resolve_price(home, fx);
                json!({
                    "id": p.id,
                    "label": p.label,
                    "cycle": p.cycle,
                    "price": MoneyDto::from_minor(resolved.amount_minor, resolved.currency),
                    "trialDays": p.trial_days,
                    "trialAutoRenews": p.trial_auto_renews,
                    "popular": p.popular,
                })
            })
            .collect();

        Ok(json!({
            "slug": svc.slug,
            "name": svc.name,
            "category": svc.category.as_str(),
            "brandColor": svc.brand_color,
            "cancelUrl": svc.cancel_url,
            "cancelStepsHint": svc.cancel_steps_hint,
            "plans": plans,
        }))
    })
}

pub fn icons(_req_json: &str) -> Result<Value, FfiError> {
    let brand: Vec<Value> = BRAND_ICONS
        .iter()
        .map(|entry| {
            json!({
                "slug": entry.slug,
                "viewBox": entry.view_box,
                "path": entry.path,
                "officialHex": entry.official_hex,
                "darkHex": entry.dark_hex,
                "lightHex": entry.light_hex,
            })
        })
        .collect();

    let custom: Vec<Value> = CUSTOM_ICONS
        .iter()
        .map(|entry| {
            json!({
                "slug": entry.slug,
                "label": entry.label,
                "category": entry.category_hint.as_str(),
                "viewBox": entry.view_box,
                "path": entry.path,
            })
        })
        .collect();

    Ok(json!({
        "brand": brand,
        "custom": custom,
        "eclipseFold": {
            "dark": ECLIPSE_FOLD_SVG_DARK,
            "light": ECLIPSE_FOLD_SVG_LIGHT,
            "microDark": ECLIPSE_FOLD_MICRO_DARK,
            "microLight": ECLIPSE_FOLD_MICRO_LIGHT,
        }
    }))
}

pub fn apply_remote(req_json: &str) -> Result<Value, FfiError> {
    let req: ApplyRemoteReq = serde_json::from_str(req_json)?;
    with_engine(|engine| {
        if engine.settings.strict_offline {
            return Err(FfiError::offline_blocked());
        }
        let count = engine
            .catalog
            .apply_remote_json(&req.raw_json, engine.catalog_cache_path.as_deref())?;
        Ok(json!({
            "count": count,
            "revision": engine.catalog.revision(),
        }))
    })
}
