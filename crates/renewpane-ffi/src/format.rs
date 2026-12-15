use chrono::Datelike;
use renewpane_core::domain::billing_math::days_between;
use renewpane_core::domain::ids::IsoDate;
use renewpane_core::domain::subscription::{BillingCycle, RecurringCycleKind};

pub fn format_short_date(date: IsoDate) -> String {
    let d = date.as_naive();
    format!("{}, {} {}", d.format("%a"), d.format("%b"), d.day())
}

pub fn format_month_day(date: IsoDate) -> String {
    let d = date.as_naive();
    format!("{} {}", d.format("%b"), d.day())
}

pub fn format_relative_day(date: IsoDate, today: IsoDate) -> String {
    match days_between(today, date) {
        0 => "Today".to_string(),
        1 => "Tomorrow".to_string(),
        _ => format_short_date(date),
    }
}

pub fn format_month_title(year: i32, month: u32) -> String {
    let name = match month {
        1 => "January",
        2 => "February",
        3 => "March",
        4 => "April",
        5 => "May",
        6 => "June",
        7 => "July",
        8 => "August",
        9 => "September",
        10 => "October",
        11 => "November",
        12 => "December",
        _ => "Month",
    };
    format!("{name} {year}")
}

pub fn format_cycle_text(cycle: &BillingCycle) -> String {
    match cycle {
        BillingCycle::Trial {
            auto_renews: true, ..
        } => "free trial".to_string(),
        BillingCycle::Trial {
            auto_renews: false, ..
        } => "free trial (stops automatically)".to_string(),
        BillingCycle::Weekly { .. } => "every week".to_string(),
        BillingCycle::Monthly { .. } => "every month".to_string(),
        BillingCycle::Quarterly { .. } => "every 3 months".to_string(),
        BillingCycle::Yearly { .. } => "every year".to_string(),
        BillingCycle::CustomInterval { every, unit, .. } => {
            if *every == 1 {
                format!("every {}", unit.label_singular())
            } else {
                format!("every {every} {}", unit.label_plural())
            }
        }
    }
}

pub fn format_recurring_phrase(kind: RecurringCycleKind) -> &'static str {
    match kind {
        RecurringCycleKind::Weekly => "a week",
        RecurringCycleKind::Monthly => "a month",
        RecurringCycleKind::Quarterly => "every 3 months",
        RecurringCycleKind::Yearly => "a year",
    }
}
