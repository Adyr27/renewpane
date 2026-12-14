use crate::domain::billing_math::{add_days, get_next_billing_date, is_committed_subscription};
use crate::domain::ids::{IsoDate, IsoTimestamp};
use crate::domain::subscription::{BillingCycle, Subscription};
use crate::fx::convert::format_minor_amount;

pub fn escape_ics_text(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                out.push_str("\\n");
            }
            '\n' => out.push_str("\\n"),
            ',' => out.push_str("\\,"),
            ';' => out.push_str("\\;"),
            other => out.push(other),
        }
    }
    out
}

pub fn fold_ics_line(line: &str) -> String {
    const MAX_BYTES: usize = 75;
    if line.len() <= MAX_BYTES {
        return line.to_string();
    }

    let mut chunks = Vec::new();
    let mut current = String::new();
    for ch in line.chars() {
        let limit = if chunks.is_empty() {
            MAX_BYTES
        } else {
            MAX_BYTES - 1
        };
        if current.len() + ch.len_utf8() > limit {
            chunks.push(current);
            current = String::new();
        }
        current.push(ch);
    }
    if !current.is_empty() {
        chunks.push(current);
    }
    chunks.join("\r\n ")
}

fn to_compact_date(date: IsoDate) -> String {
    date.format_iso().replace('-', "")
}

fn cycle_rrule(cycle: &BillingCycle) -> Option<&'static str> {
    match cycle {
        BillingCycle::Trial { .. } => None,
        BillingCycle::Weekly { .. } => Some("RRULE:FREQ=WEEKLY"),
        BillingCycle::Monthly { .. } => Some("RRULE:FREQ=MONTHLY"),
        BillingCycle::Quarterly { .. } => Some("RRULE:FREQ=MONTHLY;INTERVAL=3"),
        BillingCycle::Yearly { .. } => Some("RRULE:FREQ=YEARLY"),
    }
}

pub fn generate_ics_calendar(
    items: &[Subscription],
    today: IsoDate,
    now_utc: IsoTimestamp,
) -> String {
    let dtstamp = now_utc.as_utc().format("%Y%m%dT%H%M%SZ").to_string();
    let mut lines: Vec<String> = vec![
        "BEGIN:VCALENDAR".to_string(),
        "VERSION:2.0".to_string(),
        "PRODID:-//SubRadar//Subscription Radar v1//EN".to_string(),
        "CALSCALE:GREGORIAN".to_string(),
        "METHOD:PUBLISH".to_string(),
        "X-WR-CALNAME:SubRadar Bills & Trials".to_string(),
    ];

    for sub in items {
        if !is_committed_subscription(sub) {
            continue;
        }
        let due = get_next_billing_date(&sub.cycle, today);
        let dt_start = to_compact_date(due);
        let dt_end = to_compact_date(add_days(due, 1));

        let is_trial = matches!(sub.cycle, BillingCycle::Trial { .. });
        let due_amount = match sub.cycle {
            BillingCycle::Trial {
                post_trial_amount_minor,
                ..
            } => post_trial_amount_minor,
            _ => sub.amount_minor,
        };
        let formatted_amount = format_minor_amount(due_amount, sub.currency_code);
        let summary = if is_trial {
            format!("Trial Bomb: {} ({formatted_amount} after trial)", sub.name)
        } else {
            format!("{} ({formatted_amount})", sub.name)
        };

        let mut desc_parts = vec![if is_trial {
            format!("Free trial ends on {due}. Post-trial charge: {formatted_amount}.")
        } else {
            format!("Subscription renewal: {formatted_amount}.")
        }];
        if let Some(url) = &sub.cancel_url {
            desc_parts.push(format!("Cancel URL: {url}"));
        }
        if let Some(steps) = &sub.cancel_steps_hint {
            desc_parts.push(format!("Steps: {steps}"));
        }

        lines.push("BEGIN:VEVENT".to_string());
        lines.push(format!("UID:{}@subradar.app", sub.id));
        lines.push(format!("DTSTAMP:{dtstamp}"));
        lines.push(format!("DTSTART;VALUE=DATE:{dt_start}"));
        lines.push(format!("DTEND;VALUE=DATE:{dt_end}"));
        lines.push(fold_ics_line(&format!(
            "SUMMARY:{}",
            escape_ics_text(&summary)
        )));
        lines.push(fold_ics_line(&format!(
            "DESCRIPTION:{}",
            escape_ics_text(&desc_parts.join(" | "))
        )));

        if let Some(rrule) = cycle_rrule(&sub.cycle) {
            lines.push(rrule.to_string());
        }

        lines.push("BEGIN:VALARM".to_string());
        lines.push("ACTION:DISPLAY".to_string());
        lines.push("TRIGGER:-P3D".to_string());
        lines.push("DESCRIPTION:3-day reminder from SubRadar".to_string());
        lines.push("END:VALARM".to_string());

        lines.push("BEGIN:VALARM".to_string());
        lines.push("ACTION:DISPLAY".to_string());
        lines.push("TRIGGER:-P1D".to_string());
        lines.push("DESCRIPTION:Tomorrow! Review or cancel before charge".to_string());
        lines.push("END:VALARM".to_string());

        lines.push("END:VEVENT".to_string());
    }

    lines.push("END:VCALENDAR".to_string());
    format!("{}\r\n", lines.join("\r\n"))
}
