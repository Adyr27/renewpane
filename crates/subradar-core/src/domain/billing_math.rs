use chrono::{Datelike, NaiveDate};

use super::ids::{IsoCurrencyCode, IsoDate, MinorUnitAmount, PositiveHourlyRateMinor};
use super::subscription::{BillingCycle, CustomIntervalUnit, Subscription, SubscriptionStatus};
use crate::fx::convert::{convert_minor_amount, FxRateSnapshot};

pub fn days_in_month(year: i32, month: u32) -> u32 {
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

fn add_months_clamped(
    anchor_year: i32,
    anchor_month: u32,
    target_day: u8,
    delta_months: i64,
) -> IsoDate {
    let total_zero_based = (anchor_year as i64) * 12 + (anchor_month as i64 - 1) + delta_months;
    let year = total_zero_based.div_euclid(12) as i32;
    let month = (total_zero_based.rem_euclid(12) + 1) as u32;
    clamp_day(year, month, target_day)
}

pub fn add_days(date: IsoDate, days: i64) -> IsoDate {
    let shifted = date.as_naive() + chrono::Duration::days(days);
    IsoDate::from_naive(shifted)
}

pub fn days_between(from_date: IsoDate, to_date: IsoDate) -> i64 {
    (to_date.as_naive() - from_date.as_naive()).num_days()
}

fn next_day_step_date(anchor_date: IsoDate, from_date: IsoDate, day_step: i64) -> IsoDate {
    let step = day_step.max(1);
    let diff = days_between(anchor_date, from_date);
    if diff <= 0 {
        anchor_date
    } else {
        let k = (diff + step - 1) / step;
        add_days(anchor_date, k.saturating_mul(step))
    }
}

fn next_monthly_step_date(
    anchor_date: IsoDate,
    target_day: u8,
    step_months: i64,
    from_date: IsoDate,
) -> IsoDate {
    let step = step_months.max(1);
    let anchor = anchor_date.as_naive();
    let from = from_date.as_naive();
    let months_diff = (from.year() as i64 - anchor.year() as i64) * 12
        + (from.month() as i64 - anchor.month() as i64);
    let mut k = if months_diff <= 0 {
        0
    } else {
        months_diff / step
    };
    let mut candidate = add_months_clamped(anchor.year(), anchor.month(), target_day, k * step);
    while candidate < from_date || candidate < anchor_date {
        k += 1;
        candidate = add_months_clamped(anchor.year(), anchor.month(), target_day, k * step);
    }
    candidate
}

fn monthly_step_occurrence_in_month(
    anchor_date: IsoDate,
    target_day: u8,
    step_months: i64,
    year: i32,
    month: u32,
) -> Vec<u32> {
    let step = step_months.max(1);
    let anchor = anchor_date.as_naive();
    let months_diff =
        (year as i64 - anchor.year() as i64) * 12 + (month as i64 - anchor.month() as i64);
    if months_diff < 0 || months_diff % step != 0 {
        return Vec::new();
    }
    let candidate = clamp_day(year, month, target_day);
    if candidate >= anchor_date {
        vec![candidate.as_naive().day()]
    } else {
        Vec::new()
    }
}

fn step_day_occurrences(
    anchor_date: IsoDate,
    day_step: i64,
    month_start: IsoDate,
    month_end: IsoDate,
) -> Vec<u32> {
    let step = day_step.max(1);
    if anchor_date > month_end {
        return Vec::new();
    }
    let first = next_day_step_date(anchor_date, month_start, step);
    let mut out = Vec::new();
    let mut cur = first;
    while cur <= month_end {
        out.push(cur.as_naive().day());
        cur = add_days(cur, step);
    }
    out
}

/// Returns sorted, unique 1-based day numbers (`1..=days_in_month(year, month)`)
/// on which `sub` occurs in `(year, month)`. Returns empty for paused/cancelled/deleted subs.
pub fn occurrences_in_month(sub: &Subscription, year: i32, month: u32) -> Vec<u32> {
    if !is_committed_subscription(sub) {
        return Vec::new();
    }
    cycle_occurrences_in_month(&sub.cycle, year, month)
}

pub fn cycle_occurrences_in_month(cycle: &BillingCycle, year: i32, month: u32) -> Vec<u32> {
    if !(1..=12).contains(&month) {
        return Vec::new();
    }
    let Some(first_naive) = NaiveDate::from_ymd_opt(year, month, 1) else {
        return Vec::new();
    };
    let month_len = days_in_month(year, month);
    let Some(last_naive) = NaiveDate::from_ymd_opt(year, month, month_len) else {
        return Vec::new();
    };
    let month_start = IsoDate::from_naive(first_naive);
    let month_end = IsoDate::from_naive(last_naive);

    match cycle {
        BillingCycle::Trial { trial_ends_on, .. } => {
            let d = trial_ends_on.as_naive();
            if d.year() == year && d.month() == month {
                vec![d.day()]
            } else {
                Vec::new()
            }
        }
        BillingCycle::Weekly { anchor_date } => {
            step_day_occurrences(*anchor_date, 7, month_start, month_end)
        }
        BillingCycle::Monthly {
            day_of_month,
            anchor_date,
        } => monthly_step_occurrence_in_month(*anchor_date, *day_of_month, 1, year, month),
        BillingCycle::Quarterly {
            day_of_month,
            anchor_date,
        } => monthly_step_occurrence_in_month(*anchor_date, *day_of_month, 3, year, month),
        BillingCycle::Yearly {
            month: target_month,
            day_of_month,
            anchor_date,
        } => {
            let tm = u32::from((*target_month).clamp(1, 12));
            if month != tm {
                return Vec::new();
            }
            let candidate = clamp_day(year, tm, *day_of_month);
            if candidate >= *anchor_date {
                vec![candidate.as_naive().day()]
            } else {
                Vec::new()
            }
        }
        BillingCycle::CustomInterval {
            every,
            unit,
            anchor_date,
        } => {
            let step = i64::from((*every).max(1));
            match unit {
                CustomIntervalUnit::Days => {
                    step_day_occurrences(*anchor_date, step, month_start, month_end)
                }
                CustomIntervalUnit::Weeks => step_day_occurrences(
                    *anchor_date,
                    step.saturating_mul(7),
                    month_start,
                    month_end,
                ),
                CustomIntervalUnit::Months => monthly_step_occurrence_in_month(
                    *anchor_date,
                    anchor_date.as_naive().day() as u8,
                    step,
                    year,
                    month,
                ),
            }
        }
    }
}

pub fn get_next_billing_date(cycle: &BillingCycle, from_date: IsoDate) -> IsoDate {
    match cycle {
        BillingCycle::Trial { trial_ends_on, .. } => *trial_ends_on,
        BillingCycle::Weekly { anchor_date } => next_day_step_date(*anchor_date, from_date, 7),
        BillingCycle::Monthly {
            day_of_month,
            anchor_date,
        } => next_monthly_step_date(*anchor_date, *day_of_month, 1, from_date),
        BillingCycle::Quarterly {
            day_of_month,
            anchor_date,
        } => next_monthly_step_date(*anchor_date, *day_of_month, 3, from_date),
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
        BillingCycle::CustomInterval {
            every,
            unit,
            anchor_date,
        } => {
            let step = i64::from((*every).max(1));
            match unit {
                CustomIntervalUnit::Days => next_day_step_date(*anchor_date, from_date, step),
                CustomIntervalUnit::Weeks => {
                    next_day_step_date(*anchor_date, from_date, step.saturating_mul(7))
                }
                CustomIntervalUnit::Months => next_monthly_step_date(
                    *anchor_date,
                    anchor_date.as_naive().day() as u8,
                    step,
                    from_date,
                ),
            }
        }
    }
}

pub fn monthly_equivalent_minor(amount: MinorUnitAmount, cycle: &BillingCycle) -> MinorUnitAmount {
    normalize_monthly_minor(amount, cycle)
}

pub fn normalize_monthly_minor(amount: MinorUnitAmount, cycle: &BillingCycle) -> MinorUnitAmount {
    let raw = amount.get() as f64;
    let val = match cycle {
        BillingCycle::Trial { .. } => 0.0,
        BillingCycle::Weekly { .. } => raw * 52.0 / 12.0,
        BillingCycle::Monthly { .. } => raw,
        BillingCycle::Quarterly { .. } => raw / 3.0,
        BillingCycle::Yearly { .. } => raw / 12.0,
        BillingCycle::CustomInterval { every, unit, .. } => {
            let step = f64::from((*every).max(1));
            match unit {
                CustomIntervalUnit::Days => raw * (365.0 / (12.0 * step)),
                CustomIntervalUnit::Weeks => raw * (52.0 / (12.0 * step)),
                CustomIntervalUnit::Months => raw / step,
            }
        }
    };
    MinorUnitAmount::new(val.round().max(0.0) as i64).unwrap_or(MinorUnitAmount::ZERO)
}

pub fn normalize_yearly_minor(amount: MinorUnitAmount, cycle: &BillingCycle) -> MinorUnitAmount {
    let raw = amount.get();
    let val = match cycle {
        BillingCycle::Trial { .. } => 0,
        BillingCycle::Weekly { .. } => raw.saturating_mul(52),
        BillingCycle::Monthly { .. } => raw.saturating_mul(12),
        BillingCycle::Quarterly { .. } => raw.saturating_mul(4),
        BillingCycle::Yearly { .. } => raw,
        BillingCycle::CustomInterval { every, unit, .. } => {
            let step = f64::from((*every).max(1));
            match unit {
                CustomIntervalUnit::Days => ((raw as f64) * (365.0 / step)).round() as i64,
                CustomIntervalUnit::Weeks => ((raw as f64) * (52.0 / step)).round() as i64,
                CustomIntervalUnit::Months => ((raw as f64) * (12.0 / step)).round() as i64,
            }
        }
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
            auto_renews: true,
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
                    auto_renews,
                    ..
                } => {
                    if auto_renews {
                        post_trial_amount_minor
                    } else {
                        MinorUnitAmount::ZERO
                    }
                }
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
