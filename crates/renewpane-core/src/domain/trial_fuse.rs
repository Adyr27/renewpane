use chrono::{DateTime, NaiveTime, Utc};

use super::ids::IsoTimestamp;
use super::subscription::{BillingCycle, RecurringCycleKind, Subscription, SubscriptionStatus};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DefuseReason {
    Cancelled { at: IsoTimestamp },
    ConvertedToRecurring { at: IsoTimestamp },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrialState {
    NotTrial,
    Active {
        days_remaining: u32,
    },
    EndingSoon {
        hours_remaining: u32,
        days_remaining: u32,
        critical: bool,
    },
    Expired {
        overdue_days: u32,
    },
    Defused(DefuseReason),
}

pub fn is_trial_bomb(sub: &Subscription) -> bool {
    super::billing_math::is_committed_subscription(sub)
        && matches!(
            sub.cycle,
            BillingCycle::Trial {
                auto_renews: true,
                ..
            }
        )
}

pub fn derive_trial_fuse(sub: &Subscription, now: DateTime<Utc>) -> TrialState {
    let BillingCycle::Trial { trial_ends_on, .. } = &sub.cycle else {
        return TrialState::NotTrial;
    };
    if let SubscriptionStatus::Cancelled { cancelled_at } = sub.status {
        return TrialState::Defused(DefuseReason::Cancelled { at: cancelled_at });
    }

    let end_naive = trial_ends_on
        .as_naive()
        .and_time(NaiveTime::from_hms_opt(23, 59, 59).expect("valid eod time"));
    let end_utc = DateTime::<Utc>::from_naive_utc_and_offset(end_naive, Utc);
    let diff_ms = (end_utc - now).num_milliseconds();

    if diff_ms < 0 {
        let overdue_days = ((-diff_ms as f64) / 86_400_000.0).ceil().max(1.0) as u32;
        return TrialState::Expired { overdue_days };
    }

    let hours_remaining = (diff_ms / 3_600_000) as u32;
    let days_remaining = ((diff_ms as f64) / 86_400_000.0).ceil() as u32;

    if hours_remaining <= 24 {
        TrialState::EndingSoon {
            hours_remaining,
            days_remaining,
            critical: true,
        }
    } else if days_remaining <= 3 {
        TrialState::EndingSoon {
            hours_remaining,
            days_remaining,
            critical: false,
        }
    } else {
        TrialState::Active { days_remaining }
    }
}

pub fn convert_trial_to_recurring(sub: &Subscription, now: IsoTimestamp) -> Subscription {
    let BillingCycle::Trial {
        trial_ends_on,
        post_trial_cycle,
        post_trial_amount_minor,
        ..
    } = &sub.cycle
    else {
        return sub.clone();
    };

    let naive = trial_ends_on.as_naive();
    let month = naive.month() as u8;
    let day_of_month = naive.day() as u8;

    let next_cycle = match post_trial_cycle {
        RecurringCycleKind::Weekly => BillingCycle::Weekly {
            anchor_date: *trial_ends_on,
        },
        RecurringCycleKind::Monthly => BillingCycle::Monthly {
            day_of_month,
            anchor_date: *trial_ends_on,
        },
        RecurringCycleKind::Quarterly => BillingCycle::Quarterly {
            day_of_month,
            anchor_date: *trial_ends_on,
        },
        RecurringCycleKind::Yearly => BillingCycle::Yearly {
            month,
            day_of_month,
            anchor_date: *trial_ends_on,
        },
    };

    let mut updated = sub.clone();
    updated.amount_minor = *post_trial_amount_minor;
    updated.cycle = next_cycle;
    updated.status = SubscriptionStatus::Active;
    updated.updated_at = now;
    updated
}

pub fn mark_subscription_cancelled(sub: &Subscription, now: IsoTimestamp) -> Subscription {
    let mut updated = sub.clone();
    updated.status = SubscriptionStatus::Cancelled { cancelled_at: now };
    updated.updated_at = now;
    updated
}

pub fn queue_subscription_cancel(sub: &Subscription, now: IsoTimestamp) -> Subscription {
    let mut updated = sub.clone();
    updated.status = SubscriptionStatus::CancelQueued { queued_at: now };
    updated.updated_at = now;
    updated
}

use chrono::Datelike;
