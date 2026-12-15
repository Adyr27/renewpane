use std::sync::{Mutex, OnceLock};

use chrono::{DateTime, Duration, Local, NaiveTime, Utc};
use renewpane_core::domain::billing_math::{
    days_between, get_next_billing_date, is_committed_subscription,
};
use renewpane_core::domain::ids::{IsoDate, IsoTimestamp, SubscriptionId};
use renewpane_core::domain::subscription::{BillingCycle, Subscription};
use renewpane_core::domain::trial_fuse::{derive_trial_fuse, TrialState};
use renewpane_core::fx::convert::format_minor_amount;
use renewpane_core::storage::sqlite_repo::{AlertType, SqliteRepo};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToastSnoozeRequest {
    pub subscription_id: SubscriptionId,
    pub alert_type: AlertType,
    pub target_billing_date: IsoDate,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToastActionSpecs {
    pub cancel_url: Option<String>,
    pub snooze_arg: String,
}

fn snooze_queue() -> &'static Mutex<Vec<ToastSnoozeRequest>> {
    static QUEUE: OnceLock<Mutex<Vec<ToastSnoozeRequest>>> = OnceLock::new();
    QUEUE.get_or_init(|| Mutex::new(Vec::new()))
}

pub fn build_toast_action_specs(
    sub: &Subscription,
    alert_type: AlertType,
    due_date: IsoDate,
) -> ToastActionSpecs {
    ToastActionSpecs {
        cancel_url: sub.cancel_url.as_ref().map(|u| u.as_str().to_string()),
        snooze_arg: format!(
            "snooze24h|{}|{}|{}",
            sub.id,
            alert_type.as_str(),
            due_date.format_iso()
        ),
    }
}

pub fn parse_snooze_button_arg(raw: &str) -> Option<ToastSnoozeRequest> {
    let mut parts = raw.trim().split('|');
    if parts.next()? != "snooze24h" {
        return None;
    }
    let subscription_id = SubscriptionId::parse(parts.next()?).ok()?;
    let alert_type = match parts.next()? {
        "renewal_3d" => AlertType::Renewal3d,
        "trial_bomb_3d" => AlertType::TrialBomb3d,
        "trial_bomb_1d" => AlertType::TrialBomb1d,
        _ => return None,
    };
    let target_billing_date = IsoDate::parse(parts.next()?).ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some(ToastSnoozeRequest {
        subscription_id,
        alert_type,
        target_billing_date,
    })
}

pub fn drain_toast_snooze_requests(repo: &SqliteRepo, now_utc: DateTime<Utc>) -> usize {
    let pending = {
        let Ok(mut guard) = snooze_queue().lock() else {
            return 0;
        };
        std::mem::take(&mut *guard)
    };
    let snoozed_until = IsoTimestamp::from_utc(now_utc + Duration::hours(24));
    let mut applied = 0usize;
    for req in pending {
        if repo
            .snooze_alert(
                req.subscription_id,
                req.alert_type,
                req.target_billing_date,
                "win_toast",
                snoozed_until,
            )
            .unwrap_or(false)
        {
            applied += 1;
        }
    }
    applied
}

pub fn parse_hhmm(raw: &str) -> Option<NaiveTime> {
    NaiveTime::parse_from_str(raw.trim(), "%H:%M").ok()
}

pub fn is_in_quiet_hours(now_local: NaiveTime, start: Option<&str>, end: Option<&str>) -> bool {
    let (Some(s), Some(e)) = (start.and_then(parse_hhmm), end.and_then(parse_hhmm)) else {
        return false;
    };
    if s == e {
        return false;
    }
    if s < e {
        now_local >= s && now_local < e
    } else {
        // Midnight wrap, e.g. 22:00 .. 08:00
        now_local >= s || now_local < e
    }
}

pub fn run_due_toast_checks(
    repo: &SqliteRepo,
    subs: &[Subscription],
    now_utc: DateTime<Utc>,
    quiet_start: Option<&str>,
    quiet_end: Option<&str>,
) -> usize {
    let now_local = Local::now().time();
    if is_in_quiet_hours(now_local, quiet_start, quiet_end) {
        return 0;
    }

    let today = IsoDate::from_naive(now_utc.date_naive());
    let mut sent_count = 0usize;

    for sub in subs {
        if renewpane_core::domain::samples::is_sample_bill(&sub.id) {
            continue;
        }
        if !is_committed_subscription(sub) {
            continue;
        }
        let due_date = get_next_billing_date(&sub.cycle, today);
        let days_away = days_between(today, due_date);

        let (alert_type, title, body) = match &sub.cycle {
            BillingCycle::Trial {
                post_trial_amount_minor,
                auto_renews: true,
                ..
            } => match derive_trial_fuse(sub, now_utc) {
                TrialState::EndingSoon {
                    hours_remaining,
                    critical,
                    ..
                } => {
                    let atype = if critical {
                        AlertType::TrialBomb1d
                    } else {
                        AlertType::TrialBomb3d
                    };
                    let price = format_minor_amount(*post_trial_amount_minor, sub.currency_code);
                    (
                        atype,
                        format!("Free Trial Ending: {} ({hours_remaining}h left)", sub.name),
                        format!(
                            "Renews at {price} on {}. Click to cancel.",
                            due_date.format_human()
                        ),
                    )
                }
                _ => continue,
            },
            _ if (0..=3).contains(&days_away) => {
                let price = format_minor_amount(sub.amount_minor, sub.currency_code);
                let when = if days_away == 0 {
                    "today".to_string()
                } else if days_away == 1 {
                    "tomorrow".to_string()
                } else {
                    format!("in {days_away} days")
                };
                (
                    AlertType::Renewal3d,
                    format!("{} renews {when}", sub.name),
                    format!("{price} due on {}.", due_date.format_human()),
                )
            }
            _ => continue,
        };

        let now_ts = IsoTimestamp::from_utc(now_utc);
        let Ok(should) = repo.should_send_alert(sub.id, alert_type, due_date, "win_toast", now_ts)
        else {
            continue;
        };
        if !should {
            continue;
        }

        let actions = build_toast_action_specs(sub, alert_type, due_date);
        if dispatch_windows_toast(&title, &body, &actions).is_ok() {
            let _ = repo.record_alert_sent(sub.id, alert_type, due_date, "win_toast", now_ts);
            sent_count += 1;
        }
    }

    sent_count
}

fn dispatch_windows_toast(
    title: &str,
    body: &str,
    actions: &ToastActionSpecs,
) -> Result<(), String> {
    #[cfg(windows)]
    {
        use win32_notif::{
            notification::actions::{action::ActivationType, ActionButton},
            notification::visual::Text,
            NotificationActivatedEventHandler, NotificationBuilder, ToastsNotifier,
        };
        let notifier = ToastsNotifier::new(Some("Renewpane.Desktop.v1"))
            .or_else(|_| ToastsNotifier::new(None::<&str>))
            .map_err(|e| e.to_string())?;
        let mut builder = NotificationBuilder::new()
            .visual(Text::create(0, title))
            .visual(Text::create(1, body));

        if let Some(cancel_url) = &actions.cancel_url {
            builder = builder.action(
                ActionButton::create("Open Cancel Page")
                    .with_id(cancel_url)
                    .with_activation_type(ActivationType::Protocol),
            );
        }
        builder = builder.action(
            ActionButton::create("Snooze 24h")
                .with_id(&actions.snooze_arg)
                .with_activation_type(ActivationType::Foreground),
        );
        builder = builder.on_activated(NotificationActivatedEventHandler::new(|_notif, args| {
            if let Some(arg_str) = args.and_then(|a| a.button_id) {
                if let Some(req) = parse_snooze_button_arg(&arg_str) {
                    if let Ok(mut guard) = snooze_queue().lock() {
                        guard.push(req);
                    }
                }
            }
            Ok(())
        }));

        let notif = builder
            .build(1, &notifier, "renewpane", "alerts")
            .map_err(|e| e.to_string())?;
        notif.show().map_err(|e| e.to_string())?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = (title, body, actions);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quiet_hours_handles_normal_and_midnight_wrap() {
        let t_23 = NaiveTime::from_hms_opt(23, 0, 0).unwrap();
        let t_03 = NaiveTime::from_hms_opt(3, 0, 0).unwrap();
        let t_12 = NaiveTime::from_hms_opt(12, 0, 0).unwrap();

        assert!(is_in_quiet_hours(t_23, Some("22:00"), Some("08:00")));
        assert!(is_in_quiet_hours(t_03, Some("22:00"), Some("08:00")));
        assert!(!is_in_quiet_hours(t_12, Some("22:00"), Some("08:00")));
        assert!(is_in_quiet_hours(t_12, Some("09:00"), Some("17:00")));
        assert!(!is_in_quiet_hours(t_23, Some("09:00"), Some("17:00")));
        assert!(!is_in_quiet_hours(t_12, None, None));
    }

    #[test]
    fn toast_action_specs_and_snooze_arg_roundtrip() {
        use renewpane_core::domain::ids::{
            HexColor, IsoCurrencyCode, MinorUnitAmount, SafeHttpUrl,
        };
        use renewpane_core::domain::subscription::{ServiceCategory, SubscriptionStatus};

        let now = IsoTimestamp::parse("2026-12-13T12:00:00Z").unwrap();
        let mut sub = Subscription {
            id: SubscriptionId::new_v4(),
            name: "Netflix".to_string(),
            service_slug: None,
            category: ServiceCategory::Streaming,
            amount_minor: MinorUnitAmount::new(54900).unwrap(),
            currency_code: IsoCurrencyCode::parse("PHP").unwrap(),
            cycle: BillingCycle::Monthly {
                day_of_month: 15,
                anchor_date: IsoDate::parse("2026-12-15").unwrap(),
            },
            status: SubscriptionStatus::Active,
            cancel_url: Some(SafeHttpUrl::parse("https://www.netflix.com/cancelplan").unwrap()),
            cancel_steps_hint: None,
            notes: String::new(),
            brand_color: HexColor::parse("#C23B3B").unwrap(),
            created_at: now,
            updated_at: now,
            deleted_at: None,
        };

        let due = IsoDate::parse("2026-12-15").unwrap();
        let specs = build_toast_action_specs(&sub, AlertType::Renewal3d, due);
        assert_eq!(
            specs.cancel_url.as_deref(),
            Some("https://www.netflix.com/cancelplan")
        );
        let parsed = parse_snooze_button_arg(&specs.snooze_arg).expect("valid snooze arg");
        assert_eq!(parsed.subscription_id, sub.id);
        assert_eq!(parsed.alert_type, AlertType::Renewal3d);
        assert_eq!(parsed.target_billing_date, due);

        sub.cancel_url = None;
        let specs_no_url = build_toast_action_specs(&sub, AlertType::TrialBomb1d, due);
        assert!(specs_no_url.cancel_url.is_none());
        assert!(parse_snooze_button_arg("invalid").is_none());
    }

    #[test]
    fn run_due_toast_checks_skips_sample_bills() {
        let repo = SqliteRepo::open_in_memory().expect("in-memory sqlite");
        let now_utc = chrono::DateTime::parse_from_rfc3339("2026-12-15T12:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        let today = IsoDate::from_naive(now_utc.date_naive());
        let now_ts = IsoTimestamp::from_utc(now_utc);
        let catalog = renewpane_core::catalog::services::CatalogRegistry::embedded();
        let home = renewpane_core::domain::ids::IsoCurrencyCode::parse("USD").unwrap();
        let samples = renewpane_core::domain::samples::sample_bills(today, home, &catalog, now_ts);
        for s in &samples {
            repo.upsert_subscription(s).unwrap();
        }

        // Even with quiet hours off and Netflix due in 3 days, sample bills never trigger toasts.
        let sent = run_due_toast_checks(&repo, &samples, now_utc, None, None);
        assert_eq!(sent, 0);
    }
}
