use std::collections::BTreeMap;

use renewpane_core::domain::billing_math::{
    compute_committed_monthly_total_minor, compute_committed_yearly_total_minor,
    compute_trial_bomb_exposure_minor, get_next_7_days_radar, is_committed_subscription,
};
use renewpane_core::domain::ids::IsoDate;
use renewpane_core::domain::samples::is_sample_bill;
use renewpane_core::domain::subscription::{BillingCycle, SubscriptionStatus};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::dto::{MoneyDto, SubscriptionDto};
use crate::engine::with_engine;
use crate::error::FfiError;
use crate::format::format_relative_day;

#[derive(Debug, Deserialize)]
struct HomeReq {
    today: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Next7DayItemDto {
    sub: SubscriptionDto,
    amount_due: MoneyDto,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Next7DayGroupDto {
    date_text: String,
    date: String,
    items: Vec<Next7DayItemDto>,
}

pub fn home(req_json: &str) -> Result<Value, FfiError> {
    let req: HomeReq = serde_json::from_str(req_json)?;
    let today = IsoDate::parse(&req.today)?;

    with_engine(|engine| {
        let all = engine.repo.list_active_subscriptions()?;
        let active: Vec<_> = all
            .into_iter()
            .filter(|s| !matches!(s.status, SubscriptionStatus::Cancelled { .. }))
            .collect();

        let home = engine.settings.synced.home_currency;
        let fx = &engine.fx;

        let monthly_minor = compute_committed_monthly_total_minor(&active, home, fx);
        let yearly_minor = compute_committed_yearly_total_minor(&active, home, fx);
        let exposure_minor = compute_trial_bomb_exposure_minor(&active, home, fx);

        let mut trial_items: Vec<_> = active
            .iter()
            .filter(|s| {
                is_committed_subscription(s) && matches!(s.cycle, BillingCycle::Trial { .. })
            })
            .cloned()
            .collect();
        trial_items.sort_by_key(|s| match s.cycle {
            BillingCycle::Trial { trial_ends_on, .. } => trial_ends_on,
            _ => today,
        });
        let trial_alerts: Vec<SubscriptionDto> = trial_items
            .into_iter()
            .map(|s| SubscriptionDto::from_core(s, today))
            .collect();

        let radar = get_next_7_days_radar(&active, today);
        let mut grouped: BTreeMap<IsoDate, Vec<Next7DayItemDto>> = BTreeMap::new();
        for occ in radar {
            let sub = occ.subscription.clone();
            let amount_due = MoneyDto::from_minor(occ.amount_due_minor, sub.currency_code);
            let sub_dto = SubscriptionDto::from_core(sub, today);
            grouped
                .entry(occ.due_date)
                .or_default()
                .push(Next7DayItemDto {
                    sub: sub_dto,
                    amount_due,
                });
        }

        let next7_days: Vec<Next7DayGroupDto> = grouped
            .into_iter()
            .map(|(date, items)| Next7DayGroupDto {
                date_text: format_relative_day(date, today),
                date: date.format_iso(),
                items,
            })
            .collect();

        let samples_present = active.iter().any(|s| is_sample_bill(&s.id));

        Ok(json!({
            "monthlyTotal": MoneyDto::from_minor(monthly_minor, home),
            "yearlyTotal": MoneyDto::from_minor(yearly_minor, home),
            "trialExposure": MoneyDto::from_minor(exposure_minor, home),
            "trialAlerts": trial_alerts,
            "next7Days": next7_days,
            "samplesPresent": samples_present,
            "billCount": active.len(),
        }))
    })
}
