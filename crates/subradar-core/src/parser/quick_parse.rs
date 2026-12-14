use chrono::{Datelike, NaiveDate};

use crate::catalog::services::{CatalogRegistry, CatalogService};
use crate::domain::billing_math::{add_days, days_in_month};
use crate::domain::ids::{
    HexColor, IsoCurrencyCode, IsoDate, MinorUnitAmount, SafeHttpUrl, ServiceSlug,
};
use crate::domain::settings::palette;
use crate::domain::subscription::{BillingCycle, RecurringCycleKind, ServiceCategory};
use crate::fx::convert::{to_minor_units, FxRateSnapshot};
use crate::fx::currencies::is_known_currency_code;

#[derive(Debug, Clone, PartialEq)]
pub enum QuickToken {
    TrialDuration {
        days: u16,
        raw: String,
    },
    Cycle {
        kind: RecurringCycleKind,
        raw: String,
    },
    Date {
        iso: IsoDate,
        month: Option<u8>,
        day_of_month: Option<u8>,
        raw: String,
    },
    Money {
        major: f64,
        currency: IsoCurrencyCode,
        explicit_currency: bool,
        raw: String,
    },
    CatalogMatch {
        slug: ServiceSlug,
        raw: String,
    },
    RemainderName(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseConfidence {
    High,
    Medium,
    Low,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParsedSubscriptionDraft {
    pub name: String,
    pub service_slug: Option<ServiceSlug>,
    pub category: ServiceCategory,
    pub amount_minor: MinorUnitAmount,
    pub currency_code: IsoCurrencyCode,
    pub cycle: BillingCycle,
    pub cancel_url: Option<SafeHttpUrl>,
    pub cancel_steps_hint: Option<String>,
    pub brand_color: HexColor,
    pub confidence: ParseConfidence,
    pub tokens: Vec<QuickToken>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuickParseError {
    Empty,
    MissingName,
    InvalidAmount,
}

const SYMBOL_CURRENCY_MAP: &[(&str, &str)] = &[
    ("NZ$", "NZD"),
    ("HK$", "HKD"),
    ("NT$", "TWD"),
    ("A$", "AUD"),
    ("C$", "CAD"),
    ("S$", "SGD"),
    ("$", "USD"),
    ("₱", "PHP"),
    ("€", "EUR"),
    ("£", "GBP"),
    ("¥", "JPY"),
    ("₩", "KRW"),
    ("₹", "INR"),
    ("฿", "THB"),
    ("₫", "VND"),
];

fn deterministic_brand_color(name: &str) -> HexColor {
    const ACCENTS: [&str; 6] = [
        palette::INDIGO_600,
        palette::SKY_500,
        palette::CORAL_500,
        palette::AMBER_400,
        palette::SAGE_500,
        palette::SLATE_600,
    ];
    let mut hash: i32 = 0;
    for ch in name.encode_utf16() {
        hash = hash.wrapping_mul(31).wrapping_add(i32::from(ch));
    }
    let idx = (hash.unsigned_abs() as usize) % ACCENTS.len();
    HexColor::parse(ACCENTS[idx]).expect("valid palette hex")
}

fn next_occurrence_of_day(today: IsoDate, day_of_month: u8) -> IsoDate {
    let t = today.as_naive();
    let mut year = t.year();
    let mut month = t.month();
    let clamped = u32::from(day_of_month).clamp(1, days_in_month(year, month));
    let mut candidate =
        IsoDate::from_naive(NaiveDate::from_ymd_opt(year, month, clamped).expect("valid date"));
    if candidate < today {
        month += 1;
        if month > 12 {
            month = 1;
            year += 1;
        }
        let clamped = u32::from(day_of_month).clamp(1, days_in_month(year, month));
        candidate =
            IsoDate::from_naive(NaiveDate::from_ymd_opt(year, month, clamped).expect("valid date"));
    }
    candidate
}

fn next_occurrence_of_month_day(today: IsoDate, month: u32, day_of_month: u8) -> IsoDate {
    let t = today.as_naive();
    let mut year = t.year();
    let clamped = u32::from(day_of_month).clamp(1, days_in_month(year, month));
    let mut candidate =
        IsoDate::from_naive(NaiveDate::from_ymd_opt(year, month, clamped).expect("valid date"));
    if candidate < today {
        year += 1;
        let clamped = u32::from(day_of_month).clamp(1, days_in_month(year, month));
        candidate =
            IsoDate::from_naive(NaiveDate::from_ymd_opt(year, month, clamped).expect("valid date"));
    }
    candidate
}

fn normalize_spaces(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn strip_connectors(text: &str) -> String {
    let mut s = normalize_spaces(text);
    loop {
        let lower = s.to_ascii_lowercase();
        let mut changed = false;
        for prefix in ["for ", "at ", "on ", "every "] {
            if lower.starts_with(prefix) {
                s = s[prefix.len()..].trim().to_string();
                changed = true;
                break;
            }
        }
        if changed {
            continue;
        }
        let lower = s.to_ascii_lowercase();
        for suffix in [" for", " at", " on", " every"] {
            if lower.ends_with(suffix) {
                s = s[..s.len() - suffix.len()].trim().to_string();
                changed = true;
                break;
            }
        }
        if !changed {
            break;
        }
    }
    s
}

fn has_negative_standalone_number(text: &str) -> bool {
    for tok in text.split_whitespace() {
        if let Some(rest) = tok.strip_prefix('-') {
            if !rest.is_empty() && parse_number_token(rest).is_some() {
                return true;
            }
        }
    }
    false
}

fn parse_number_token(raw: &str) -> Option<f64> {
    if raw.is_empty() {
        return None;
    }
    let clean: String = raw.chars().filter(|&c| c != ',').collect();
    if !clean.chars().all(|c| c.is_ascii_digit() || c == '.') {
        return None;
    }
    if clean.matches('.').count() > 1 || clean.starts_with('.') || clean.ends_with('.') {
        return None;
    }
    clean.parse::<f64>().ok().filter(|v| v.is_finite())
}

fn trial_unit_multiplier(unit: &str) -> Option<u16> {
    match unit.to_ascii_lowercase().as_str() {
        "d" | "day" | "days" => Some(1),
        "w" | "wk" | "wks" | "week" | "weeks" => Some(7),
        "m" | "mo" | "mos" | "month" | "months" => Some(30),
        _ => None,
    }
}

fn parse_num_and_unit(tok: &str) -> Option<(u16, u16)> {
    let idx = tok.find(|c: char| !c.is_ascii_digit())?;
    if idx == 0 {
        return None;
    }
    let num: u16 = tok[..idx].parse().ok()?;
    let mult = trial_unit_multiplier(&tok[idx..])?;
    Some((num, mult))
}

fn extract_trial(words: &mut Vec<String>) -> Option<(u16, String)> {
    // 1. "<N><unit> trial" (e.g. "7d trial", "2w trial")
    for i in 0..words.len() {
        if i + 1 < words.len() && words[i + 1].eq_ignore_ascii_case("trial") {
            if let Some((n, mult)) = parse_num_and_unit(&words[i]) {
                let raw = format!("{} {}", words[i], words[i + 1]);
                words.drain(i..=i + 1);
                let days = n.saturating_mul(mult).clamp(1, 365);
                return Some((days, raw));
            }
        }
        // "<N> <unit> trial"
        if i + 2 < words.len() && words[i + 2].eq_ignore_ascii_case("trial") {
            if let Ok(n) = words[i].parse::<u16>() {
                if let Some(mult) = trial_unit_multiplier(&words[i + 1]) {
                    let raw = format!("{} {} {}", words[i], words[i + 1], words[i + 2]);
                    words.drain(i..=i + 2);
                    let days = n.saturating_mul(mult).clamp(1, 365);
                    return Some((days, raw));
                }
            }
        }
    }

    // 2. "trial <N><unit>" or "trial <N> <unit>"
    for i in 0..words.len() {
        if words[i].eq_ignore_ascii_case("trial") {
            if i + 1 < words.len() {
                if let Some((n, mult)) = parse_num_and_unit(&words[i + 1]) {
                    let raw = format!("{} {}", words[i], words[i + 1]);
                    words.drain(i..=i + 1);
                    let days = n.saturating_mul(mult).clamp(1, 365);
                    return Some((days, raw));
                }
            }
            if i + 2 < words.len() {
                if let Ok(n) = words[i + 1].parse::<u16>() {
                    if let Some(mult) = trial_unit_multiplier(&words[i + 2]) {
                        let raw = format!("{} {} {}", words[i], words[i + 1], words[i + 2]);
                        words.drain(i..=i + 2);
                        let days = n.saturating_mul(mult).clamp(1, 365);
                        return Some((days, raw));
                    }
                }
            }
        }
    }

    // 3. Bare "trial"
    if let Some(idx) = words.iter().position(|w| w.eq_ignore_ascii_case("trial")) {
        let raw = words.remove(idx);
        return Some((7, raw));
    }

    None
}

fn extract_cycle(words: &mut Vec<String>) -> Option<(RecurringCycleKind, String)> {
    // Multi-word patterns first
    for i in 0..words.len() {
        if i + 2 < words.len()
            && words[i].eq_ignore_ascii_case("every")
            && words[i + 1] == "3"
            && words[i + 2].eq_ignore_ascii_case("months")
        {
            let raw = format!("{} {} {}", words[i], words[i + 1], words[i + 2]);
            words.drain(i..=i + 2);
            return Some((RecurringCycleKind::Quarterly, raw));
        }
        if i + 1 < words.len() && words[i].eq_ignore_ascii_case("per") {
            let kind = match words[i + 1].to_ascii_lowercase().as_str() {
                "week" => Some(RecurringCycleKind::Weekly),
                "month" => Some(RecurringCycleKind::Monthly),
                "year" => Some(RecurringCycleKind::Yearly),
                _ => None,
            };
            if let Some(k) = kind {
                let raw = format!("{} {}", words[i], words[i + 1]);
                words.drain(i..=i + 1);
                return Some((k, raw));
            }
        }
    }

    // Single-word patterns
    for i in 0..words.len() {
        let lower = words[i].to_ascii_lowercase();
        let kind = match lower.as_str() {
            "quarterly" | "qtr" | "/qtr" => Some(RecurringCycleKind::Quarterly),
            "weekly" | "/wk" | "wk" => Some(RecurringCycleKind::Weekly),
            "monthly" | "/mo" | "mo" => Some(RecurringCycleKind::Monthly),
            "annually" | "annual" | "yearly" | "/yr" | "yr" => Some(RecurringCycleKind::Yearly),
            _ => None,
        };
        if let Some(k) = kind {
            let raw = words.remove(i);
            return Some((k, raw));
        }
    }
    None
}

fn parse_month_name(tok: &str) -> Option<u32> {
    let lower = tok.to_ascii_lowercase();
    if lower.len() < 3 {
        return None;
    }
    match &lower[..3] {
        "jan" => Some(1),
        "feb" => Some(2),
        "mar" => Some(3),
        "apr" => Some(4),
        "may" => Some(5),
        "jun" => Some(6),
        "jul" => Some(7),
        "aug" => Some(8),
        "sep" => Some(9),
        "oct" => Some(10),
        "nov" => Some(11),
        "dec" => Some(12),
        _ => None,
    }
}

fn parse_ordinal_day(tok: &str) -> Option<u8> {
    let lower = tok.to_ascii_lowercase();
    let num_str = lower
        .strip_suffix("st")
        .or_else(|| lower.strip_suffix("nd"))
        .or_else(|| lower.strip_suffix("rd"))
        .or_else(|| lower.strip_suffix("th"))?;
    let n: u8 = num_str.parse().ok()?;
    if (1..=31).contains(&n) {
        Some(n)
    } else {
        None
    }
}

fn extract_date(
    words: &mut Vec<String>,
    today: IsoDate,
) -> Option<(IsoDate, Option<u8>, Option<u8>, String)> {
    // 1. ISO date YYYY-MM-DD
    for i in 0..words.len() {
        if words[i].starts_with("20") && words[i].len() == 10 {
            if let Ok(iso) = IsoDate::parse(&words[i]) {
                let raw = words.remove(i);
                return Some((iso, None, None, raw));
            }
        }
    }

    // 2. Month + day (e.g. "Jan 14")
    for i in 0..words.len() {
        if i + 1 < words.len() {
            if let Some(month) = parse_month_name(&words[i]) {
                if let Ok(day) = words[i + 1].parse::<u8>() {
                    if (1..=31).contains(&day) {
                        let iso = next_occurrence_of_month_day(today, month, day);
                        let raw = format!("{} {}", words[i], words[i + 1]);
                        words.drain(i..=i + 1);
                        return Some((iso, Some(month as u8), Some(day), raw));
                    }
                }
            }
        }
    }

    // 3. Ordinal ("on the 14th", "every 14th", "14th")
    for i in 0..words.len() {
        if i + 2 < words.len()
            && words[i].eq_ignore_ascii_case("on")
            && words[i + 1].eq_ignore_ascii_case("the")
        {
            if let Some(day) = parse_ordinal_day(&words[i + 2]) {
                let iso = next_occurrence_of_day(today, day);
                let raw = format!("{} {} {}", words[i], words[i + 1], words[i + 2]);
                words.drain(i..=i + 2);
                return Some((iso, None, Some(day), raw));
            }
        }
        if i + 1 < words.len() && words[i].eq_ignore_ascii_case("every") {
            if let Some(day) = parse_ordinal_day(&words[i + 1]) {
                let iso = next_occurrence_of_day(today, day);
                let raw = format!("{} {}", words[i], words[i + 1]);
                words.drain(i..=i + 1);
                return Some((iso, None, Some(day), raw));
            }
        }
        if let Some(day) = parse_ordinal_day(&words[i]) {
            let iso = next_occurrence_of_day(today, day);
            let raw = words.remove(i);
            return Some((iso, None, Some(day), raw));
        }
    }

    None
}

fn extract_explicit_currency_amount(
    words: &mut Vec<String>,
) -> Option<(f64, IsoCurrencyCode, String)> {
    // 1. Symbol-prefixed token e.g. "$15.99", "₱549", "A$20" or "$ 15.99"
    for i in 0..words.len() {
        for &(sym, code) in SYMBOL_CURRENCY_MAP {
            if let Some(rest) = words[i].strip_prefix(sym) {
                if !rest.is_empty() {
                    if let Some(major) = parse_number_token(rest) {
                        if let Ok(curr) = IsoCurrencyCode::parse(code) {
                            let raw = words.remove(i);
                            return Some((major, curr, raw));
                        }
                    }
                } else if i + 1 < words.len() {
                    if let Some(major) = parse_number_token(&words[i + 1]) {
                        if let Ok(curr) = IsoCurrencyCode::parse(code) {
                            let raw = format!("{} {}", words[i], words[i + 1]);
                            words.drain(i..=i + 1);
                            return Some((major, curr, raw));
                        }
                    }
                }
            }
        }
    }

    // 2. "549 PHP" (number followed by 3-letter ISO code)
    for i in 0..words.len() {
        if i + 1 < words.len() && words[i + 1].len() == 3 {
            if let Some(major) = parse_number_token(&words[i]) {
                if is_known_currency_code(&words[i + 1]) {
                    let curr = IsoCurrencyCode::parse(&words[i + 1]).expect("known currency");
                    let raw = format!("{} {}", words[i], words[i + 1]);
                    words.drain(i..=i + 1);
                    return Some((major, curr, raw));
                }
            }
        }
    }

    // 3. "PHP 549" or "PHP549"
    for i in 0..words.len() {
        if i + 1 < words.len() && words[i].len() == 3 && is_known_currency_code(&words[i]) {
            if let Some(major) = parse_number_token(&words[i + 1]) {
                let curr = IsoCurrencyCode::parse(&words[i]).expect("known currency");
                let raw = format!("{} {}", words[i], words[i + 1]);
                words.drain(i..=i + 1);
                return Some((major, curr, raw));
            }
        }
        if words[i].len() > 3 && words[i].is_char_boundary(3) {
            let prefix = &words[i][..3];
            let rest = &words[i][3..];
            if prefix.bytes().all(|b| b.is_ascii_alphabetic()) && is_known_currency_code(prefix) {
                if let Some(major) = parse_number_token(rest) {
                    let curr = IsoCurrencyCode::parse(prefix).expect("known currency");
                    let raw = words.remove(i);
                    return Some((major, curr, raw));
                }
            }
        }
    }

    None
}

fn match_catalog_in_text<'a>(
    text: &str,
    catalog: &'a [CatalogService],
) -> Option<&'a CatalogService> {
    let lower = text.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return None;
    }

    // Exact match on name, slug, or alias
    for s in catalog {
        if s.name.to_ascii_lowercase() == lower
            || s.slug == lower
            || s.aliases.iter().any(|a| a.to_ascii_lowercase() == lower)
        {
            return Some(s);
        }
    }

    // Word-boundary match sorted by longest name first
    let mut sorted: Vec<&CatalogService> = catalog.iter().collect();
    sorted.sort_by_key(|a| std::cmp::Reverse(a.name.len()));

    let padded = format!(" {lower} ");
    for s in &sorted {
        let mut names: Vec<&str> = Vec::with_capacity(1 + s.aliases.len());
        names.push(s.name.as_str());
        names.extend(s.aliases.iter().map(String::as_str));
        names.sort_by_key(|a| std::cmp::Reverse(a.len()));
        for candidate in names {
            let needle = format!(" {} ", candidate.to_ascii_lowercase());
            if padded.contains(&needle) {
                return Some(s);
            }
        }
    }

    // Prefix match fallback
    sorted.into_iter().find(|s| {
        s.name.to_ascii_lowercase().starts_with(&lower)
            || s.aliases
                .iter()
                .any(|a| a.to_ascii_lowercase().starts_with(&lower))
    })
}

fn is_exact_catalog_match(s: &CatalogService, cleaned: &str) -> bool {
    let lower = cleaned.to_ascii_lowercase();
    s.name.to_ascii_lowercase() == lower
        || s.aliases.iter().any(|a| a.to_ascii_lowercase() == lower)
}

pub fn parse_quick_input(
    raw: &str,
    default_currency: IsoCurrencyCode,
    today: IsoDate,
) -> Result<ParsedSubscriptionDraft, QuickParseError> {
    parse_quick_input_with_catalog(
        raw,
        CatalogRegistry::embedded_static().services(),
        default_currency,
        today,
    )
}

pub fn parse_quick_input_with_registry(
    raw: &str,
    registry: &CatalogRegistry,
    fx: &FxRateSnapshot,
    default_currency: IsoCurrencyCode,
    today: IsoDate,
) -> Result<ParsedSubscriptionDraft, QuickParseError> {
    parse_quick_input_inner(
        raw,
        registry.services(),
        Some((default_currency, fx)),
        default_currency,
        today,
    )
}

pub fn parse_quick_input_with_catalog(
    raw: &str,
    catalog: &[CatalogService],
    default_currency: IsoCurrencyCode,
    today: IsoDate,
) -> Result<ParsedSubscriptionDraft, QuickParseError> {
    parse_quick_input_inner(raw, catalog, None, default_currency, today)
}

fn parse_quick_input_inner(
    raw: &str,
    catalog: &[CatalogService],
    fx_ctx: Option<(IsoCurrencyCode, &FxRateSnapshot)>,
    default_currency: IsoCurrencyCode,
    today: IsoDate,
) -> Result<ParsedSubscriptionDraft, QuickParseError> {
    let normalized = normalize_spaces(raw);
    if normalized.is_empty() {
        return Err(QuickParseError::Empty);
    }
    if has_negative_standalone_number(&normalized) {
        return Err(QuickParseError::InvalidAmount);
    }

    let mut words: Vec<String> = normalized.split(' ').map(ToString::to_string).collect();
    let mut tokens = Vec::new();

    let trial_days = extract_trial(&mut words).map(|(days, raw_tok)| {
        tokens.push(QuickToken::TrialDuration { days, raw: raw_tok });
        days
    });

    let parsed_cycle_kind = extract_cycle(&mut words).map(|(kind, raw_tok)| {
        tokens.push(QuickToken::Cycle { kind, raw: raw_tok });
        kind
    });

    let mut explicit_date = None;
    let mut parsed_day_of_month = None;
    let mut parsed_month = None;
    if let Some((iso, month, day_of_month, raw_tok)) = extract_date(&mut words, today) {
        explicit_date = Some(iso);
        parsed_month = month;
        parsed_day_of_month = day_of_month;
        tokens.push(QuickToken::Date {
            iso,
            month,
            day_of_month,
            raw: raw_tok,
        });
    }

    let mut parsed_major: Option<f64> = None;
    let mut parsed_currency: Option<IsoCurrencyCode> = None;

    if let Some((major, curr, raw_tok)) = extract_explicit_currency_amount(&mut words) {
        parsed_major = Some(major);
        parsed_currency = Some(curr);
        tokens.push(QuickToken::Money {
            major,
            currency: curr,
            explicit_currency: true,
            raw: raw_tok,
        });
    }

    // Match known catalog brands BEFORE bare-number fallback so "1Password" / "Microsoft 365" keep their digits
    let pre_number_cleaned = strip_connectors(&words.join(" "));
    let pre_matched_catalog = match_catalog_in_text(&pre_number_cleaned, catalog);

    if parsed_major.is_none() {
        let skip_bare_number = pre_matched_catalog
            .map(|s| is_exact_catalog_match(s, &pre_number_cleaned))
            .unwrap_or(false);

        if !skip_bare_number {
            if let Some(idx) = words.iter().position(|w| parse_number_token(w).is_some()) {
                let raw_tok = words.remove(idx);
                let major = parse_number_token(&raw_tok).expect("checked");
                parsed_major = Some(major);
                parsed_currency = Some(default_currency);
                tokens.push(QuickToken::Money {
                    major,
                    currency: default_currency,
                    explicit_currency: false,
                    raw: raw_tok,
                });
            }
        }
    }

    let remaining_name = strip_connectors(&words.join(" "));
    if remaining_name.is_empty() {
        return Err(QuickParseError::MissingName);
    }

    let matched_catalog =
        pre_matched_catalog.or_else(|| match_catalog_in_text(&remaining_name, catalog));

    if let Some(svc) = matched_catalog {
        if let Ok(slug) = ServiceSlug::parse(&svc.slug) {
            tokens.push(QuickToken::CatalogMatch {
                slug,
                raw: svc.name.clone(),
            });
        }
    } else {
        tokens.push(QuickToken::RemainderName(remaining_name.clone()));
    }

    let primary_plan = matched_catalog.map(CatalogRegistry::primary_plan);
    let resolved_plan_price =
        primary_plan.and_then(|plan| fx_ctx.map(|(home, fx)| plan.resolve_price(home, fx)));

    let currency_code = parsed_currency
        .or_else(|| resolved_plan_price.map(|r| r.currency))
        .or_else(|| primary_plan.and_then(|p| IsoCurrencyCode::parse(&p.default_currency).ok()))
        .unwrap_or(default_currency);

    let resolved_cycle_kind = parsed_cycle_kind
        .or_else(|| primary_plan.map(|p| p.cycle))
        .unwrap_or(RecurringCycleKind::Monthly);

    let amount_minor = if let Some(major) = parsed_major {
        to_minor_units(major, currency_code).map_err(|_| QuickParseError::InvalidAmount)?
    } else if let Some(resolved) = resolved_plan_price {
        resolved.amount_minor
    } else if let Some(plan) = primary_plan {
        MinorUnitAmount::new(plan.default_price_minor).unwrap_or(MinorUnitAmount::ZERO)
    } else {
        MinorUnitAmount::ZERO
    };

    let anchor = explicit_date.unwrap_or(today);
    let anchor_naive = anchor.as_naive();
    let day_of_month = parsed_day_of_month.unwrap_or(anchor_naive.day() as u8);
    let month = parsed_month.unwrap_or(anchor_naive.month() as u8);

    let (cycle, final_amount_minor) = if let Some(days) = trial_days {
        let trial_ends_on = add_days(today, i64::from(days));
        let post_trial_amount_minor = if parsed_major.is_some() {
            amount_minor
        } else if let Some(resolved) = resolved_plan_price {
            resolved.amount_minor
        } else {
            primary_plan
                .and_then(|p| MinorUnitAmount::new(p.default_price_minor).ok())
                .unwrap_or(MinorUnitAmount::ZERO)
        };
        (
            BillingCycle::Trial {
                duration_days: days,
                trial_ends_on,
                post_trial_cycle: resolved_cycle_kind,
                post_trial_amount_minor,
                auto_renews: primary_plan.is_none_or(|p| p.trial_auto_renews),
            },
            MinorUnitAmount::ZERO,
        )
    } else {
        let cycle = match resolved_cycle_kind {
            RecurringCycleKind::Weekly => BillingCycle::Weekly {
                anchor_date: anchor,
            },
            RecurringCycleKind::Monthly => BillingCycle::Monthly {
                day_of_month,
                anchor_date: anchor,
            },
            RecurringCycleKind::Quarterly => BillingCycle::Quarterly {
                day_of_month,
                anchor_date: anchor,
            },
            RecurringCycleKind::Yearly => BillingCycle::Yearly {
                month,
                day_of_month,
                anchor_date: anchor,
            },
        };
        (cycle, amount_minor)
    };

    let name = matched_catalog
        .map(|s| s.name.clone())
        .unwrap_or_else(|| remaining_name.clone());

    let confidence =
        if matched_catalog.is_some() && (parsed_major.is_some() || trial_days.is_some()) {
            ParseConfidence::High
        } else if matched_catalog.is_some() || parsed_major.is_some() {
            ParseConfidence::Medium
        } else {
            ParseConfidence::Low
        };

    let service_slug = matched_catalog.and_then(|s| ServiceSlug::parse(&s.slug).ok());
    let category = matched_catalog
        .map(|s| s.category)
        .unwrap_or(ServiceCategory::Other);
    let cancel_url = matched_catalog.and_then(|s| SafeHttpUrl::parse(&s.cancel_url).ok());
    let cancel_steps_hint = matched_catalog.map(|s| s.cancel_steps_hint.clone());
    let brand_color = matched_catalog
        .and_then(|s| HexColor::parse(&s.brand_color).ok())
        .unwrap_or_else(|| deterministic_brand_color(&remaining_name));

    Ok(ParsedSubscriptionDraft {
        name,
        service_slug,
        category,
        amount_minor: final_amount_minor,
        currency_code,
        cycle,
        cancel_url,
        cancel_steps_hint,
        brand_color,
        confidence,
        tokens,
    })
}
