use renewpane_core::domain::billing_math::is_committed_subscription;
use renewpane_core::domain::ids::IsoDate;
use renewpane_core::domain::subscription::{BillingCycle, SubscriptionStatus};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::dto::SubscriptionDto;
use crate::engine::with_engine;
use crate::error::FfiError;

#[derive(Debug, Deserialize)]
struct ListReq {
    #[serde(default)]
    query: String,
    #[serde(default = "default_filter")]
    filter: String,
    today: String,
}

fn default_filter() -> String {
    "all".to_string()
}

pub fn list(req_json: &str) -> Result<Value, FfiError> {
    let req: ListReq = serde_json::from_str(req_json)?;
    let today = IsoDate::parse(&req.today)?;
    let q = req.query.trim().to_ascii_lowercase();

    with_engine(|engine| {
        let all_rows = engine.repo.list_active_subscriptions()?;
        let active: Vec<_> = all_rows
            .into_iter()
            .filter(|s| !matches!(s.status, SubscriptionStatus::Cancelled { .. }))
            .collect();

        let count_all = active.len();
        let count_trials = active
            .iter()
            .filter(|s| {
                is_committed_subscription(s) && matches!(s.cycle, BillingCycle::Trial { .. })
            })
            .count();
        let count_cancel = active
            .iter()
            .filter(|s| matches!(s.status, SubscriptionStatus::CancelQueued { .. }))
            .count();

        let items: Vec<SubscriptionDto> = active
            .into_iter()
            .filter(|s| match req.filter.as_str() {
                "all" => true,
                "trials" => {
                    is_committed_subscription(s) && matches!(s.cycle, BillingCycle::Trial { .. })
                }
                "cancel_list" => matches!(s.status, SubscriptionStatus::CancelQueued { .. }),
                _ => true,
            })
            .filter(|s| {
                if q.is_empty() {
                    return true;
                }
                s.name.to_ascii_lowercase().contains(&q)
                    || s.notes.to_ascii_lowercase().contains(&q)
                    || s.category.display_label().to_ascii_lowercase().contains(&q)
            })
            .map(|s| SubscriptionDto::from_core(s, today))
            .collect();

        Ok(json!({
            "items": items,
            "counts": {
                "all": count_all,
                "trials": count_trials,
                "cancelList": count_cancel,
            }
        }))
    })
}
