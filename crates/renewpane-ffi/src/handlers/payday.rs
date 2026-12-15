use std::collections::HashMap;

use chrono::Datelike;
use renewpane_core::domain::ids::IsoDate;
use renewpane_core::domain::payday::{ordinal_day, split_month_by_payday};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::dto::{MoneyDto, SubscriptionDto};
use crate::engine::with_engine;
use crate::error::FfiError;
use crate::format::{format_month_day, format_short_date};

#[derive(Debug, Deserialize)]
struct SplitReq {
    year: i32,
    month: u32,
    today: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct PaydayItemDto {
    sub: SubscriptionDto,
    due_text: String,
    amount: MoneyDto,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct PaydayBucketDto {
    label: String,
    range_text: String,
    total: MoneyDto,
    items: Vec<PaydayItemDto>,
}

pub fn split(req_json: &str) -> Result<Value, FfiError> {
    let req: SplitReq = serde_json::from_str(req_json)?;
    let today = IsoDate::parse(&req.today)?;
    if !(1..=12).contains(&req.month) || !(1970..=2100).contains(&req.year) {
        return Err(FfiError::invalid("Please pick a valid month and year."));
    }

    with_engine(|engine| {
        let cfg = engine.settings.payday_split;
        let home = engine.settings.synced.home_currency;
        let active = engine.repo.list_active_subscriptions()?;
        let sub_map: HashMap<_, _> = active.iter().map(|s| (s.id, s)).collect();

        let buckets = split_month_by_payday(&active, req.year, req.month, cfg, home, &engine.fx);

        let bucket_dtos: Vec<PaydayBucketDto> = buckets
            .into_iter()
            .map(|b| {
                let label = format!(
                    "Paycheck on the {}",
                    ordinal_day(b.pay_day.as_naive().day())
                );
                let range_text = format!(
                    "{} to {}",
                    format_month_day(b.covers_from),
                    format_month_day(b.covers_to)
                );
                let items = b
                    .items
                    .into_iter()
                    .filter_map(|item| {
                        sub_map.get(&item.id).map(|sub| PaydayItemDto {
                            sub: SubscriptionDto::from_core((*sub).clone(), today),
                            due_text: format_short_date(item.due),
                            amount: MoneyDto::from_minor(item.amount_minor, home),
                        })
                    })
                    .collect();

                PaydayBucketDto {
                    label,
                    range_text,
                    total: MoneyDto::from_minor(b.total_minor, home),
                    items,
                }
            })
            .collect();

        Ok(json!({
            "enabled": cfg.enabled,
            "dayA": cfg.day_a,
            "dayB": cfg.day_b,
            "buckets": bucket_dtos,
        }))
    })
}
