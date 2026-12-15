use renewpane_core::domain::ids::{IsoDate, IsoTimestamp};
use renewpane_core::domain::samples::{sample_bill_uuid_ids, sample_bills};
use renewpane_core::domain::settings::OnboardingStep;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::dto::{AppSettingsDto, SubscriptionDto};
use crate::engine::with_engine;
use crate::error::FfiError;

#[derive(Debug, Deserialize)]
struct SetReq {
    step: String,
}

#[derive(Debug, Deserialize)]
struct LoadSamplesReq {
    today: String,
}

pub fn set(req_json: &str) -> Result<Value, FfiError> {
    let req: SetReq = serde_json::from_str(req_json)?;
    let step =
        OnboardingStep::parse(&req.step).ok_or_else(|| FfiError::invalid("Unknown setup step."))?;

    with_engine(|engine| {
        engine.settings.onboarding_step = step;
        engine.repo.save_user_settings(&engine.settings)?;
        Ok(serde_json::to_value(AppSettingsDto::from_core(
            &engine.settings,
        ))?)
    })
}

pub fn load_samples(req_json: &str) -> Result<Value, FfiError> {
    let req: LoadSamplesReq = serde_json::from_str(req_json)?;
    let today = IsoDate::parse(&req.today)?;
    let now = IsoTimestamp::now();

    with_engine(|engine| {
        let bills = sample_bills(
            today,
            engine.settings.synced.home_currency,
            &engine.catalog,
            now,
        );
        let mut dtos = Vec::with_capacity(bills.len());
        for sub in bills {
            engine.repo.upsert_subscription(&sub)?;
            dtos.push(SubscriptionDto::from_core(sub, today));
        }
        engine.settings.onboarding_step = OnboardingStep::Completed;
        engine.repo.save_user_settings(&engine.settings)?;
        Ok(json!({
            "added": dtos.len(),
            "subscriptions": dtos,
        }))
    })
}

pub fn clear_samples(_req_json: &str) -> Result<Value, FfiError> {
    let now = IsoTimestamp::now();
    with_engine(|engine| {
        let ids = sample_bill_uuid_ids();
        let removed = engine.repo.soft_delete_many(&ids, now)?;
        Ok(json!({ "removed": removed }))
    })
}
