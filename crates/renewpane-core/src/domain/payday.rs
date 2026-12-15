use chrono::NaiveDate;

use super::billing_math::{cycle_occurrences_in_month, days_in_month, is_committed_subscription};
use super::ids::{IsoCurrencyCode, IsoDate, MinorUnitAmount, SubscriptionId};
use super::settings::PaydaySplitConfig;
use super::subscription::{BillingCycle, Subscription};
use crate::fx::convert::{convert_minor_amount, FxRateSnapshot};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaydayItem {
    pub id: SubscriptionId,
    pub due: IsoDate,
    pub amount_minor: MinorUnitAmount,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaydayBucket {
    pub pay_day: IsoDate,
    pub covers_from: IsoDate,
    pub covers_to: IsoDate,
    pub items: Vec<PaydayItem>,
    pub total_minor: MinorUnitAmount,
}

pub fn ordinal_day(day: u32) -> String {
    let suffix = match (day % 100, day % 10) {
        (11..=13, _) => "th",
        (_, 1) => "st",
        (_, 2) => "nd",
        (_, 3) => "rd",
        _ => "th",
    };
    format!("{day}{suffix}")
}

fn make_date(year: i32, month: u32, day: u32) -> IsoDate {
    IsoDate::from_naive(NaiveDate::from_ymd_opt(year, month, day).expect("valid ymd"))
}

fn next_month(year: i32, month: u32) -> (i32, u32) {
    if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    }
}

fn sub_occurrence_home_amount(
    sub: &Subscription,
    home: IsoCurrencyCode,
    fx: &FxRateSnapshot,
) -> Option<MinorUnitAmount> {
    let raw = match sub.cycle {
        BillingCycle::Trial {
            post_trial_amount_minor,
            auto_renews,
            ..
        } => {
            if !auto_renews {
                return None;
            }
            post_trial_amount_minor
        }
        _ => sub.amount_minor,
    };
    Some(convert_minor_amount(raw, sub.currency_code, home, fx).unwrap_or(raw))
}

pub fn split_month_by_payday(
    subs: &[Subscription],
    year: i32,
    month: u32,
    cfg: PaydaySplitConfig,
    home: IsoCurrencyCode,
    fx: &FxRateSnapshot,
) -> [PaydayBucket; 2] {
    let month_len = days_in_month(year, month);
    let a = u32::from(cfg.day_a).clamp(1, month_len);
    let mut b = u32::from(cfg.day_b).clamp(1, month_len);

    if a >= month_len {
        let last = make_date(year, month, month_len);
        let mut items_a = Vec::new();
        let mut total_a: i64 = 0;

        for sub in subs {
            if !is_committed_subscription(sub) {
                continue;
            }
            let Some(amt) = sub_occurrence_home_amount(sub, home, fx) else {
                continue;
            };
            for day in cycle_occurrences_in_month(&sub.cycle, year, month) {
                if day == month_len {
                    items_a.push(PaydayItem {
                        id: sub.id,
                        due: last,
                        amount_minor: amt,
                    });
                    total_a = total_a.saturating_add(amt.get());
                }
            }
        }

        items_a.sort_by(|x, y| x.due.cmp(&y.due).then_with(|| x.id.cmp(&y.id)));

        return [
            PaydayBucket {
                pay_day: last,
                covers_from: last,
                covers_to: last,
                items: items_a,
                total_minor: MinorUnitAmount::new(total_a).unwrap_or(MinorUnitAmount::ZERO),
            },
            PaydayBucket {
                pay_day: last,
                covers_from: last,
                covers_to: last,
                items: Vec::new(),
                total_minor: MinorUnitAmount::ZERO,
            },
        ];
    }

    if a == b {
        b = (a + 1).min(month_len);
    }

    let (ny, nm) = next_month(year, month);
    let next_len = days_in_month(ny, nm);
    let a_next = u32::from(cfg.day_a).clamp(1, next_len);

    let pay_a = make_date(year, month, a);
    let pay_b = make_date(year, month, b);
    let covers_to_a = make_date(year, month, b - 1);
    let covers_to_b = if a_next > 1 {
        make_date(ny, nm, a_next - 1)
    } else {
        make_date(year, month, month_len)
    };

    let mut items_a = Vec::new();
    let mut items_b = Vec::new();
    let mut total_a: i64 = 0;
    let mut total_b: i64 = 0;

    for sub in subs {
        if !is_committed_subscription(sub) {
            continue;
        }
        let Some(amt) = sub_occurrence_home_amount(sub, home, fx) else {
            continue;
        };

        for day in cycle_occurrences_in_month(&sub.cycle, year, month) {
            let due = make_date(year, month, day);
            if day >= a && day < b {
                items_a.push(PaydayItem {
                    id: sub.id,
                    due,
                    amount_minor: amt,
                });
                total_a = total_a.saturating_add(amt.get());
            } else if day >= b {
                items_b.push(PaydayItem {
                    id: sub.id,
                    due,
                    amount_minor: amt,
                });
                total_b = total_b.saturating_add(amt.get());
            }
        }

        if a_next > 1 {
            for day in cycle_occurrences_in_month(&sub.cycle, ny, nm) {
                if day < a_next {
                    let due = make_date(ny, nm, day);
                    items_b.push(PaydayItem {
                        id: sub.id,
                        due,
                        amount_minor: amt,
                    });
                    total_b = total_b.saturating_add(amt.get());
                }
            }
        }
    }

    items_a.sort_by(|x, y| x.due.cmp(&y.due).then_with(|| x.id.cmp(&y.id)));
    items_b.sort_by(|x, y| x.due.cmp(&y.due).then_with(|| x.id.cmp(&y.id)));

    [
        PaydayBucket {
            pay_day: pay_a,
            covers_from: pay_a,
            covers_to: covers_to_a,
            items: items_a,
            total_minor: MinorUnitAmount::new(total_a).unwrap_or(MinorUnitAmount::ZERO),
        },
        PaydayBucket {
            pay_day: pay_b,
            covers_from: pay_b,
            covers_to: covers_to_b,
            items: items_b,
            total_minor: MinorUnitAmount::new(total_b).unwrap_or(MinorUnitAmount::ZERO),
        },
    ]
}
