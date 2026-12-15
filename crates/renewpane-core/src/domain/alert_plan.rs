use std::collections::{BTreeMap, HashSet};

use chrono::{Datelike, Duration, NaiveDateTime, NaiveTime};
use serde::Serialize;

use super::billing_math::{
    add_days, days_between, get_next_billing_date, is_committed_subscription,
};
use super::ids::{IsoCurrencyCode, IsoDate, MinorUnitAmount, SubscriptionId};
use super::samples::is_sample_bill;
use super::subscription::{
    BillingCycle, RecurringCycleKind, ServiceCategory, Subscription, SubscriptionStatus,
};
use crate::fx::convert::{convert_minor_amount, format_minor_amount, FxRateSnapshot};
use crate::storage::sqlite_repo::AlertType;

pub const FROSTED_ALARM_TITLE: &str = "A bill is coming up";
pub const FROSTED_ALARM_BODY: &str = "Open Renewpane to see the details.";

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct AckLookup {
    sent: HashSet<(SubscriptionId, AlertType, IsoDate)>,
}

impl AckLookup {
    pub fn insert(&mut self, sub_id: SubscriptionId, alert_type: AlertType, target_date: IsoDate) {
        self.sent.insert((sub_id, alert_type, target_date));
    }

    pub fn is_sent(
        &self,
        sub_id: SubscriptionId,
        alert_type: AlertType,
        target_date: IsoDate,
    ) -> bool {
        self.sent.contains(&(sub_id, alert_type, target_date))
    }

    pub fn is_keep_acked(&self, sub_id: SubscriptionId, target_date: IsoDate) -> bool {
        self.sent
            .contains(&(sub_id, AlertType::StillUsingKeep, target_date))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlannedAlarm {
    pub alarm_id: i32,
    pub fire_at_local: String,
    pub channel: &'static str,
    pub title: String,
    pub body: String,
    pub big_text: Option<String>,
    pub actions: &'static str,
    pub subscription_ids: Vec<SubscriptionId>,
    pub alert_type: &'static str,
    pub target_date: IsoDate,
    pub frosted_title: &'static str,
    pub frosted_body: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum AlarmGroupKind {
    Trial,
    Renewal,
}

impl AlarmGroupKind {
    fn tag(self) -> &'static str {
        match self {
            Self::Trial => "trial",
            Self::Renewal => "renewal",
        }
    }

    fn channel(self) -> &'static str {
        match self {
            Self::Trial => "free_trial_alerts",
            Self::Renewal => "bill_reminders",
        }
    }
}

pub fn still_using_eligible(sub: &Subscription) -> bool {
    matches!(sub.status, SubscriptionStatus::Active)
        && sub.deleted_at.is_none()
        && !is_sample_bill(&sub.id)
        && (matches!(sub.cycle, BillingCycle::Trial { .. })
            || matches!(
                sub.category,
                ServiceCategory::Streaming
                    | ServiceCategory::Music
                    | ServiceCategory::Ai
                    | ServiceCategory::Productivity
                    | ServiceCategory::Cloud
                    | ServiceCategory::Gaming
                    | ServiceCategory::News
                    | ServiceCategory::Shopping
            ))
}

fn format_short_weekday_month_day(date: IsoDate) -> String {
    let d = date.as_naive();
    format!("{}, {} {}", d.format("%a"), d.format("%b"), d.day())
}

fn post_trial_cycle_phrase(kind: RecurringCycleKind) -> &'static str {
    match kind {
        RecurringCycleKind::Weekly => "a week",
        RecurringCycleKind::Monthly => "a month",
        RecurringCycleKind::Quarterly => "every 3 months",
        RecurringCycleKind::Yearly => "a year",
    }
}

fn adjust_for_quiet_hours(
    fire_at: NaiveDateTime,
    quiet: Option<(NaiveTime, NaiveTime)>,
) -> NaiveDateTime {
    let Some((start, end)) = quiet else {
        return fire_at;
    };
    if start == end {
        return fire_at;
    }
    let t = fire_at.time();
    if start < end {
        if t >= start && t < end {
            fire_at.date().and_time(end)
        } else {
            fire_at
        }
    } else if t >= start {
        (fire_at.date() + Duration::days(1)).and_time(end)
    } else if t < end {
        fire_at.date().and_time(end)
    } else {
        fire_at
    }
}

fn fnv1a32(input: &str) -> u32 {
    let mut hash: u32 = 0x811c_9dc5;
    for &b in input.as_bytes() {
        hash ^= u32::from(b);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    hash
}

fn compute_alarm_id(kind: &str, target: IsoDate, ids: &[SubscriptionId]) -> i32 {
    let mut sorted: Vec<String> = ids.iter().map(ToString::to_string).collect();
    sorted.sort();
    let payload = format!("{kind}|{}|{}", target.format_iso(), sorted.join(","));
    (fnv1a32(&payload) & 0x7FFF_FFFF) as i32
}

struct Candidate<'a> {
    sub: &'a Subscription,
    alert_type: AlertType,
    target_date: IsoDate,
    group: AlarmGroupKind,
    amount_minor: MinorUnitAmount,
    post_trial_cycle: Option<RecurringCycleKind>,
}

#[allow(clippy::too_many_arguments)]
pub fn plan_alerts(
    subs: &[Subscription],
    acks: &AckLookup,
    now_local: NaiveDateTime,
    home: IsoCurrencyCode,
    fx: &FxRateSnapshot,
    quiet: Option<(NaiveTime, NaiveTime)>,
    alerts_enabled: bool,
    prompts_on: bool,
    frost: bool,
    horizon_days: u16,
    max_alarms: usize,
) -> Vec<PlannedAlarm> {
    if !alerts_enabled || max_alarms == 0 {
        return Vec::new();
    }

    let today = IsoDate::from_naive(now_local.date());
    let horizon_end = add_days(today, i64::from(horizon_days));
    let nine_am = NaiveTime::from_hms_opt(9, 0, 0).expect("valid 09:00");

    let mut groups: BTreeMap<(NaiveDateTime, AlarmGroupKind), Vec<Candidate<'_>>> = BTreeMap::new();

    for sub in subs {
        if !is_committed_subscription(sub) || is_sample_bill(&sub.id) {
            continue;
        }

        let mut raw_events: Vec<(
            AlertType,
            IsoDate,
            IsoDate,
            MinorUnitAmount,
            Option<RecurringCycleKind>,
        )> = Vec::new();

        match sub.cycle {
            BillingCycle::Trial {
                trial_ends_on,
                post_trial_cycle,
                post_trial_amount_minor,
                auto_renews,
                ..
            } => {
                if !auto_renews || trial_ends_on > horizon_end {
                    continue;
                }
                raw_events.push((
                    AlertType::TrialBomb3d,
                    add_days(trial_ends_on, -3),
                    trial_ends_on,
                    post_trial_amount_minor,
                    Some(post_trial_cycle),
                ));
                raw_events.push((
                    AlertType::TrialBomb1d,
                    add_days(trial_ends_on, -1),
                    trial_ends_on,
                    post_trial_amount_minor,
                    Some(post_trial_cycle),
                ));
            }
            _ => {
                let mut cursor = get_next_billing_date(&sub.cycle, today);
                while cursor <= horizon_end {
                    raw_events.push((
                        AlertType::Renewal3d,
                        add_days(cursor, -3),
                        cursor,
                        sub.amount_minor,
                        None,
                    ));
                    let next = get_next_billing_date(&sub.cycle, add_days(cursor, 1));
                    if next <= cursor {
                        break;
                    }
                    cursor = next;
                }
            }
        }

        for (alert_type, fire_date, target_date, raw_amt, post_cycle) in raw_events {
            let base_fire = fire_date.as_naive().and_time(nine_am);
            let fire_at = adjust_for_quiet_hours(base_fire, quiet);
            if fire_at <= now_local {
                continue;
            }
            if acks.is_sent(sub.id, alert_type, target_date) {
                continue;
            }
            let group = match alert_type {
                AlertType::TrialBomb3d | AlertType::TrialBomb1d => AlarmGroupKind::Trial,
                AlertType::Renewal3d | AlertType::StillUsingKeep => AlarmGroupKind::Renewal,
            };
            let converted =
                convert_minor_amount(raw_amt, sub.currency_code, home, fx).unwrap_or(raw_amt);

            groups.entry((fire_at, group)).or_default().push(Candidate {
                sub,
                alert_type,
                target_date,
                group,
                amount_minor: converted,
                post_trial_cycle: post_cycle,
            });
        }
    }

    let mut planned = Vec::new();
    for ((fire_at, group), mut items) in groups {
        items.sort_by(|a, b| {
            a.target_date
                .cmp(&b.target_date)
                .then_with(|| a.sub.name.cmp(&b.sub.name))
                .then_with(|| a.sub.id.cmp(&b.sub.id))
        });

        let sub_ids: Vec<SubscriptionId> = items.iter().map(|c| c.sub.id).collect();
        let primary_target = items[0].target_date;
        let primary_alert_type = items[0].alert_type;
        let alarm_id = compute_alarm_id(group.tag(), primary_target, &sub_ids);
        let fire_at_local = fire_at.format("%Y-%m-%dT%H:%M:%S").to_string();
        let days_diff = days_between(IsoDate::from_naive(fire_at.date()), primary_target).max(0);
        let days_phrase = if days_diff == 1 {
            "1 day".to_string()
        } else {
            format!("{days_diff} days")
        };

        let (mut title, mut body, mut big_text, mut actions) = if items.len() == 1 {
            let item = &items[0];
            let amount_str = format_minor_amount(item.amount_minor, home);
            let date_str = format_short_weekday_month_day(item.target_date);
            let eligible = prompts_on
                && still_using_eligible(item.sub)
                && !acks.is_keep_acked(item.sub.id, item.target_date);

            match item.group {
                AlarmGroupKind::Trial => {
                    let cycle_word = item
                        .post_trial_cycle
                        .map(post_trial_cycle_phrase)
                        .unwrap_or("a month");
                    let t = format!("Your {} free trial ends in {}", item.sub.name, days_phrase);
                    let (b, act) = if eligible {
                        (
                            format!(
                                "After that it costs {amount_str} {cycle_word}. Still using it?"
                            ),
                            "keep_cancel",
                        )
                    } else {
                        (
                            format!("After that it costs {amount_str} {cycle_word}."),
                            "none",
                        )
                    };
                    (t, b, None, act)
                }
                AlarmGroupKind::Renewal => {
                    if eligible {
                        (
                            format!("Still using {}?", item.sub.name),
                            format!("It renews in {days_phrase} for {amount_str} on {date_str}."),
                            None,
                            "keep_cancel",
                        )
                    } else {
                        (
                            format!("{} is due in {}", item.sub.name, days_phrase),
                            format!("{amount_str} on {date_str}."),
                            None,
                            "none",
                        )
                    }
                }
            }
        } else {
            let t = match group {
                AlarmGroupKind::Trial => {
                    format!("{} free trials end in {}", items.len(), days_phrase)
                }
                AlarmGroupKind::Renewal => {
                    format!("{} bills are coming up in {}", items.len(), days_phrase)
                }
            };
            let lines: Vec<String> = items
                .iter()
                .map(|c| {
                    format!(
                        "{} {}",
                        c.sub.name,
                        format_minor_amount(c.amount_minor, home)
                    )
                })
                .collect();
            let b = format!("Tap to review {} upcoming bills.", items.len());
            (t, b, Some(lines.join("\n")), "review")
        };

        if frost {
            title = FROSTED_ALARM_TITLE.to_string();
            body = FROSTED_ALARM_BODY.to_string();
            big_text = None;
            if actions == "keep_cancel" {
                actions = "review";
            }
        }

        planned.push(PlannedAlarm {
            alarm_id,
            fire_at_local,
            channel: group.channel(),
            title,
            body,
            big_text,
            actions,
            subscription_ids: sub_ids,
            alert_type: primary_alert_type.as_str(),
            target_date: primary_target,
            frosted_title: FROSTED_ALARM_TITLE,
            frosted_body: FROSTED_ALARM_BODY,
        });

        if planned.len() >= max_alarms {
            break;
        }
    }

    planned
}
