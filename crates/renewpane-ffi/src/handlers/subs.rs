use renewpane_core::domain::ids::{HexColor, IsoDate, IsoTimestamp, SubscriptionId};
use renewpane_core::domain::settings::OnboardingStep;
use renewpane_core::domain::subscription::{Subscription, SubscriptionStatus};
use renewpane_core::domain::trial_fuse::{
    convert_trial_to_recurring, mark_subscription_cancelled, queue_subscription_cancel,
};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::dto::{parse_optional_safe_url, SubscriptionDraft, SubscriptionDto};
use crate::engine::with_engine;
use crate::error::FfiError;

#[derive(Debug, Deserialize)]
struct ListReq {
    today: String,
}

#[derive(Debug, Deserialize)]
struct UpsertReq {
    draft: SubscriptionDraft,
    today: String,
}

#[derive(Debug, Deserialize)]
struct DeleteReq {
    id: String,
}

#[derive(Debug, Deserialize)]
struct ActionReq {
    id: String,
    today: String,
}

pub fn list(req_json: &str) -> Result<Value, FfiError> {
    let req: ListReq = serde_json::from_str(req_json)?;
    let today = IsoDate::parse(&req.today)?;

    with_engine(|engine| {
        let active = engine.repo.list_active_subscriptions()?;
        let items: Vec<SubscriptionDto> = active
            .into_iter()
            .filter(|s| !matches!(s.status, SubscriptionStatus::Cancelled { .. }))
            .map(|s| SubscriptionDto::from_core(s, today))
            .collect();
        Ok(json!({ "items": items }))
    })
}

pub fn upsert(req_json: &str) -> Result<Value, FfiError> {
    let req: UpsertReq = serde_json::from_str(req_json)?;
    let today = IsoDate::parse(&req.today)?;
    let draft = req.draft;

    let trimmed_name = draft.name.trim();
    if trimmed_name.is_empty() || trimmed_name.chars().count() > 80 {
        return Err(FfiError::invalid(
            "Please enter a bill name (up to 80 characters).",
        ));
    }
    if draft.notes.chars().count() > 500 {
        return Err(FfiError::invalid("Notes can be up to 500 characters."));
    }
    let cancel_steps_hint = draft
        .cancel_steps_hint
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    if cancel_steps_hint
        .as_deref()
        .is_some_and(|s| s.chars().count() > 300)
    {
        return Err(FfiError::invalid(
            "Cancel steps hint can be up to 300 characters.",
        ));
    }
    let cancel_url = parse_optional_safe_url(draft.cancel_url.as_deref())?;
    draft.cycle.validate()?;

    let now = IsoTimestamp::now();

    with_engine(|engine| {
        let id = draft.id.unwrap_or_else(SubscriptionId::new_v4);
        let existing = if draft.id.is_some() {
            engine.repo.get_subscription(id)?
        } else {
            None
        };

        let created_at = existing.as_ref().map(|e| e.created_at).unwrap_or(now);
        let status = draft
            .status
            .or_else(|| existing.as_ref().map(|e| e.status.clone()))
            .unwrap_or(SubscriptionStatus::Active);

        let brand_color = draft
            .brand_color
            .or_else(|| {
                draft
                    .service_slug
                    .as_ref()
                    .and_then(|slug| engine.catalog.find_by_slug(slug.as_str()))
                    .and_then(|svc| HexColor::parse(&svc.brand_color).ok())
            })
            .or_else(|| existing.as_ref().map(|e| e.brand_color))
            .unwrap_or_else(|| HexColor::parse("#4C93C9").expect("valid fallback color"));

        let sub = Subscription {
            id,
            name: trimmed_name.to_string(),
            service_slug: draft.service_slug,
            category: draft.category,
            amount_minor: draft.amount_minor,
            currency_code: draft.currency_code,
            cycle: draft.cycle,
            status,
            cancel_url,
            cancel_steps_hint,
            notes: draft.notes,
            brand_color,
            created_at,
            updated_at: now,
            deleted_at: None,
        };

        engine.repo.upsert_subscription(&sub)?;
        if engine.settings.onboarding_step == OnboardingStep::FirstBill {
            engine.settings.onboarding_step = OnboardingStep::Completed;
            engine.repo.save_user_settings(&engine.settings)?;
        }

        Ok(serde_json::to_value(SubscriptionDto::from_core(
            sub, today,
        ))?)
    })
}

pub fn delete(req_json: &str) -> Result<Value, FfiError> {
    let req: DeleteReq = serde_json::from_str(req_json)?;
    let id = SubscriptionId::parse(&req.id).map_err(|_| FfiError::invalid("Invalid bill id."))?;
    let now = IsoTimestamp::now();

    with_engine(|engine| {
        let deleted = engine.repo.soft_delete_subscription(id, now)?;
        if !deleted {
            return Err(FfiError::not_found("That bill was not found."));
        }
        Ok(json!({ "deleted": true }))
    })
}

fn mutate_sub(
    req_json: &str,
    transform: impl FnOnce(&Subscription, IsoTimestamp) -> Subscription,
) -> Result<Value, FfiError> {
    let req: ActionReq = serde_json::from_str(req_json)?;
    let id = SubscriptionId::parse(&req.id).map_err(|_| FfiError::invalid("Invalid bill id."))?;
    let today = IsoDate::parse(&req.today)?;
    let now = IsoTimestamp::now();

    with_engine(|engine| {
        let existing = engine
            .repo
            .get_subscription(id)?
            .filter(|s| s.deleted_at.is_none())
            .ok_or_else(|| FfiError::not_found("That bill was not found."))?;
        let updated = transform(&existing, now);
        engine.repo.upsert_subscription(&updated)?;
        Ok(serde_json::to_value(SubscriptionDto::from_core(
            updated, today,
        ))?)
    })
}

pub fn queue_cancel(req_json: &str) -> Result<Value, FfiError> {
    mutate_sub(req_json, queue_subscription_cancel)
}

pub fn mark_cancelled(req_json: &str) -> Result<Value, FfiError> {
    mutate_sub(req_json, mark_subscription_cancelled)
}

pub fn convert_trial(req_json: &str) -> Result<Value, FfiError> {
    mutate_sub(req_json, convert_trial_to_recurring)
}

pub fn reactivate(req_json: &str) -> Result<Value, FfiError> {
    mutate_sub(req_json, |sub, now| {
        let mut updated = sub.clone();
        updated.status = SubscriptionStatus::Active;
        updated.updated_at = now;
        updated
    })
}
