use std::collections::BTreeMap;

use chrono::{Datelike, NaiveDate};
use renewpane_core::catalog::brand_icons::{default_icon_slug_for_category, find_brand_icon};
use renewpane_core::domain::billing_math::{
    cycle_occurrences_in_month, days_in_month, is_committed_subscription,
};
use renewpane_core::domain::ids::{IsoDate, MinorUnitAmount};
use renewpane_core::domain::subscription::BillingCycle;
use renewpane_core::fx::convert::convert_minor_amount;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::dto::MoneyDto;
use crate::engine::with_engine;
use crate::error::FfiError;
use crate::format::format_month_title;

#[derive(Debug, Deserialize)]
struct MonthReq {
    year: i32,
    month: u32,
    today: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct CalendarItemDto {
    id: String,
    name: String,
    icon_slug: String,
    amount: MoneyDto,
    is_trial: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct CalendarDayDto {
    day: u32,
    items: Vec<CalendarItemDto>,
}

pub fn month(req_json: &str) -> Result<Value, FfiError> {
    let req: MonthReq = serde_json::from_str(req_json)?;
    let _today = IsoDate::parse(&req.today)?;
    if !(1..=12).contains(&req.month) || !(1970..=2100).contains(&req.year) {
        return Err(FfiError::invalid("Please pick a valid month and year."));
    }

    let first_weekday = NaiveDate::from_ymd_opt(req.year, req.month, 1)
        .ok_or_else(|| FfiError::invalid("Invalid month."))?
        .weekday()
        .num_days_from_sunday();
    let total_days = days_in_month(req.year, req.month);

    with_engine(|engine| {
        let active = engine.repo.list_active_subscriptions()?;
        let home = engine.settings.synced.home_currency;
        let fx = &engine.fx;

        let mut day_map: BTreeMap<u32, Vec<CalendarItemDto>> = BTreeMap::new();
        let mut month_total: i64 = 0;

        for sub in active {
            if !is_committed_subscription(&sub) {
                continue;
            }
            let days = cycle_occurrences_in_month(&sub.cycle, req.year, req.month);
            if days.is_empty() {
                continue;
            }
            let icon_slug = sub
                .service_slug
                .as_ref()
                .filter(|s| find_brand_icon(s.as_str()).is_some())
                .map(|s| s.as_str().to_string())
                .unwrap_or_else(|| default_icon_slug_for_category(sub.category).to_string());

            let (occ_minor, is_trial) = match sub.cycle {
                BillingCycle::Trial {
                    post_trial_amount_minor,
                    auto_renews,
                    ..
                } => (
                    if auto_renews {
                        post_trial_amount_minor
                    } else {
                        MinorUnitAmount::ZERO
                    },
                    true,
                ),
                _ => (sub.amount_minor, false),
            };

            let converted =
                convert_minor_amount(occ_minor, sub.currency_code, home, fx).unwrap_or(occ_minor);

            for day in days {
                month_total = month_total.saturating_add(converted.get());
                day_map.entry(day).or_default().push(CalendarItemDto {
                    id: sub.id.to_string(),
                    name: sub.name.clone(),
                    icon_slug: icon_slug.clone(),
                    amount: MoneyDto::from_minor(occ_minor, sub.currency_code),
                    is_trial,
                });
            }
        }

        let days: Vec<CalendarDayDto> = day_map
            .into_iter()
            .map(|(day, items)| CalendarDayDto { day, items })
            .collect();

        Ok(json!({
            "title": format_month_title(req.year, req.month),
            "firstWeekday": first_weekday,
            "daysInMonth": total_days,
            "monthTotal": MoneyDto::from_minor(
                MinorUnitAmount::new(month_total).unwrap_or(MinorUnitAmount::ZERO),
                home
            ),
            "days": days,
        }))
    })
}
