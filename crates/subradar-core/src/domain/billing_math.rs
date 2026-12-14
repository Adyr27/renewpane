use chrono::{Datelike, NaiveDate};

use super::ids::{IsoCurrencyCode, IsoDate, MinorUnitAmount, PositiveHourlyRateMinor};
use super::subscription::{BillingCycle, Subscription, SubscriptionStatus};
use crate::fx::convert::{convert_minor_amount, FxRateSnapshot};

pub fn days_in_month(year: i32, month: u32) -> u32 {
    // Next month's day 0 = last day of `month`
    let (ny, nm) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    NaiveDate::from_ymd_opt(ny, nm, 1)
        .expect("valid first of next month")
        .pred_opt()
        .expect("valid last day")
        .day()
}

fn clamp_day(year: i32, month: u32, target_day: u8) -> IsoDate {
    let max_day = days_in_month(year, month);
    let clamped = (target_day as u32).clamp(1, max_day);
    IsoDate::from_naive(NaiveDate::from_ymd_opt(year, month, clamped).expect("valid clamped date"))
}

pub fn add_days(date: IsoDate, days: i64) -> IsoDate {
    let shifted = date.as_naive() + chrono::Duration::days(days);
    IsoDate::from_naive(shifted)
}

pub fn days_between(from_date: IsoDate, to_date: IsoDate) -> i64 {
    (to_date.as_naive() - from_date.as_naive()).num_days()
}

pub fn get_next_billing_date(cycle: &BillingCycle, from_date: IsoDate) -> IsoDate {
    match cycle {
        BillingCycle::Trial { trial_ends_on, .. } => *trial_ends_on,
        BillingCycle::Weekly { anchor_date } => {
            let diff = days_between(*anchor_date, from_date);
            if diff <= 0 {
                *anchor_date
            } else {
                let weeks = (diff + 6) / 7;
                add_days(*anchor_date, weeks * 7)
            }
        }
        BillingCycle::Monthly {
            day_of_month,
            anchor_date,
        } => {
            let from = from_date.as_naive();
            let anchor = anchor_date.as_naive();
            let mut year = from.year().max(anchor.year());
            let mut month = if year == anchor.year() {
                from.month().max(anchor.month())
            } else {
                from.month()
            };
            let mut candidate = clamp_day(year, month, *day_of_month);
            if candidate < from_date || candidate < *anchor_date {
                month += 1;
                if month > 12 {
                    month = 1;
                    year += 1;
                }
                candidate = clamp_day(year, month, *day_of_month);
            }
            candidate
        }
        BillingCycle::Quarterly {
            day_of_month,
            anchor_date,
        } => {
            let anchor = anchor_date.as_naive();
            let mut year = anchor.year();
            let mut month = anchor.month();
            let mut candidate = clamp_day(year, month, *day_of_month);
            while candidate < from_date {
                month += 3;
                while month > 12 {
                    month -= 12;
                    year += 1;
                }
                candidate = clamp_day(year, month, *day_of_month);
            }
            candidate
        }
        BillingCycle::Yearly {
            month,
            day_of_month,
            anchor_date,
        } => {
            let from = from_date.as_naive();
            let anchor = anchor_date.as_naive();
            let mut year = from.year().max(anchor.year());
            let target_month = u32::from((*month).clamp(1, 12));
            let mut candidate = clamp_day(year, target_month, *day_of_month);
            if candidate < from_date || candidate < *anchor_date {
                year += 1;
                candidate = clamp_day(year, target_month, *day_of_month);
            }
            candidate
        }
    }
}

pub fn normalize_monthly_minor(amount: MinorUnitAmount, cycle: &BillingCycle) -> MinorUnitAmount {
    let raw = amount.get();
    let val = match cycle {
        BillingCycle::Trial { .. } => 0,
        BillingCycle::Weekly { .. } => ((raw as f64) * 52.0 / 12.0).round() as i64,
        BillingCycle::Monthly { .. } => raw,
        BillingCycle::Quarterly { .. } => ((raw as f64) / 3.0).round() as i64,
        BillingCycle::Yearly { .. } => ((raw as f64) / 12.0).round() as i64,
    };
    MinorUnitAmount::new(val.max(0)).unwrap_or(MinorUnitAmount::ZERO)
}

pub fn normalize_yearly_minor(amount: MinorUnitAmount, cycle: &BillingCycle) -> MinorUnitAmount {
    let raw = amount.get();
    let val = match cycle {
        BillingCycle::Trial { .. } => 0,
        BillingCycle::Weekly { .. } => raw.saturating_mul(52),
        BillingCycle::Monthly { .. } => raw.saturating_mul(12),
        BillingCycle::Quarterly { .. } => raw.saturating_mul(4),
        BillingCycle::Yearly { .. } => raw,
    };
    MinorUnitAmount::new(val.max(0)).unwrap_or(MinorUnitAmount::ZERO)
}

pub fn is_committed_subscription(sub: &Subscription) -> bool {
    sub.deleted_at.is_none()
        && matches!(
            sub.status,
            SubscriptionStatus::Active | SubscriptionStatus::CancelQueued { .. }
        )
}

pub fn compute_committed_monthly_total_minor(
    items: &[Subscription],
    home_currency: IsoCurrencyCode,
    fx: &FxRateSnapshot,
) -> MinorUnitAmount {
    let mut total: i64 = 0;
    for sub in items {
        if !is_committed_subscription(sub) || matches!(sub.cycle, BillingCycle::Trial { .. }) {
            continue;
        }
        let monthly = normalize_monthly_minor(sub.amount_minor, &sub.cycle);
        if let Ok(converted) = convert_minor_amount(monthly, sub.currency_code, home_currency, fx) {
            total = total.saturating_add(converted.get());
        }
    }
    MinorUnitAmount::new(total).unwrap_or(MinorUnitAmount::ZERO)
}

pub fn compute_committed_yearly_total_minor(
    items: &[Subscription],
    home_currency: IsoCurrencyCode,
    fx: &FxRateSnapshot,
) -> MinorUnitAmount {
    let mut total: i64 = 0;
    for sub in items {
        if !is_committed_subscription(sub) || matches!(sub.cycle, BillingCycle::Trial { .. }) {
            continue;
        }
        let yearly = normalize_yearly_minor(sub.amount_minor, &sub.cycle);
        if let Ok(converted) = convert_minor_amount(yearly, sub.currency_code, home_currency, fx) {
            total = total.saturating_add(converted.get());
        }
    }
    MinorUnitAmount::new(total).unwrap_or(MinorUnitAmount::ZERO)
}

pub fn compute_trial_bomb_exposure_minor(
    items: &[Subscription],
    home_currency: IsoCurrencyCode,
    fx: &FxRateSnapshot,
) -> MinorUnitAmount {
    let mut total: i64 = 0;
    for sub in items {
        if !is_committed_subscription(sub) {
            continue;
        }
        if let BillingCycle::Trial {
            post_trial_amount_minor,
            ..
        } = sub.cycle
        {
            if let Ok(converted) = convert_minor_amount(
                post_trial_amount_minor,
                sub.currency_code,
                home_currency,
                fx,
            ) {
                total = total.saturating_add(converted.get());
            }
        }
    }
    MinorUnitAmount::new(total).unwrap_or(MinorUnitAmount::ZERO)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RadarOccurrence<'a> {
    pub subscription: &'a Subscription,
    pub due_date: IsoDate,
    pub days_away: i64,
    pub amount_due_minor: MinorUnitAmount,
}

pub fn get_next_7_days_radar(items: &[Subscription], today: IsoDate) -> Vec<RadarOccurrence<'_>> {
    let mut occurrences = Vec::new();
    for sub in items {
        if !is_committed_subscription(sub) {
            continue;
        }
        let due_date = get_next_billing_date(&sub.cycle, today);
        let days_away = days_between(today, due_date);
        if (0..=7).contains(&days_away) {
            let amount_due_minor = match sub.cycle {
                BillingCycle::Trial {
                    post_trial_amount_minor,
                    ..
                } => post_trial_amount_minor,
                _ => sub.amount_minor,
            };
            occurrences.push(RadarOccurrence {
                subscription: sub,
                due_date,
                days_away,
                amount_due_minor,
            });
        }
    }
    occurrences.sort_by(|a, b| {
        a.days_away
            .cmp(&b.days_away)
            .then_with(|| b.amount_due_minor.cmp(&a.amount_due_minor))
    });
    occurrences
}

pub fn to_hours_of_work(
    amount_minor: MinorUnitAmount,
    hourly_rate_minor: PositiveHourlyRateMinor,
) -> f64 {
    (amount_minor.get() as f64) / (hourly_rate_minor.get() as f64)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HoursUnit {
    Month,
    Year,
    Bill,
}

pub fn format_hours_of_work(hours: f64, unit: HoursUnit) -> String {
    match unit {
        HoursUnit::Bill => format!("{hours:.1} hrs"),
        HoursUnit::Month => format!("{hours:.1} hrs/mo"),
        HoursUnit::Year => format!("{hours:.1} hrs/yr"),
    }
}
