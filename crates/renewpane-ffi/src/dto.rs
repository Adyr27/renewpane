use renewpane_core::catalog::brand_icons::{default_icon_slug_for_category, find_brand_icon};
use renewpane_core::domain::alert_plan::still_using_eligible;
use renewpane_core::domain::billing_math::{days_between, get_next_billing_date};
use renewpane_core::domain::ids::{
    HexColor, IsoCurrencyCode, IsoDate, MinorUnitAmount, SafeHttpUrl, ServiceSlug, SubscriptionId,
};
use renewpane_core::domain::samples::is_sample_bill;
use renewpane_core::domain::settings::{PaydaySplitConfig, UserSettings, DEFAULT_SUPPORT_URL};
use renewpane_core::domain::subscription::{
    BillingCycle, ServiceCategory, Subscription, SubscriptionStatus,
};
use renewpane_core::fx::convert::format_minor_amount;
use serde::{Deserialize, Serialize};

use crate::format::{format_cycle_text, format_recurring_phrase, format_short_date};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MoneyDto {
    pub minor: i64,
    pub currency: String,
    pub text: String,
}

impl MoneyDto {
    pub fn from_minor(minor: MinorUnitAmount, currency: IsoCurrencyCode) -> Self {
        Self {
            minor: minor.get(),
            currency: currency.as_str().to_string(),
            text: format_minor_amount(minor, currency),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubscriptionViewDto {
    pub is_sample: bool,
    pub icon_slug: String,
    pub amount_text: String,
    pub cycle_text: String,
    pub next_due_date: String,
    pub next_due_text: String,
    pub is_trial: bool,
    pub trial_text: Option<String>,
    pub trial_urgent: bool,
    pub still_using_eligible: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubscriptionDto {
    #[serde(flatten)]
    pub sub: Subscription,
    pub view: SubscriptionViewDto,
}

impl SubscriptionDto {
    pub fn from_core(sub: Subscription, today: IsoDate) -> Self {
        let icon_slug = sub
            .service_slug
            .as_ref()
            .filter(|s| find_brand_icon(s.as_str()).is_some())
            .map(|s| s.as_str().to_string())
            .unwrap_or_else(|| default_icon_slug_for_category(sub.category).to_string());

        let next_due = get_next_billing_date(&sub.cycle, today);
        let next_due_date = next_due.format_iso();
        let next_due_text = format_short_date(next_due);

        let (amount_text, is_trial, trial_text, trial_urgent) = match &sub.cycle {
            BillingCycle::Trial {
                trial_ends_on,
                post_trial_cycle,
                post_trial_amount_minor,
                auto_renews,
                ..
            } => {
                let diff = days_between(today, *trial_ends_on);
                let post_amt = format_minor_amount(*post_trial_amount_minor, sub.currency_code);
                let post_phrase = format_recurring_phrase(*post_trial_cycle);
                let when = if diff < 0 {
                    let overdue = (-diff).max(1);
                    if overdue == 1 {
                        "Ended 1 day ago".to_string()
                    } else {
                        format!("Ended {overdue} days ago")
                    }
                } else if diff == 0 {
                    "Ends today".to_string()
                } else if diff == 1 {
                    "Ends tomorrow".to_string()
                } else {
                    format!("Ends in {diff} days")
                };
                let text = if *auto_renews {
                    format!("{when}, then {post_amt} {post_phrase}")
                } else {
                    format!("{when}, stops automatically")
                };
                let urgent = *auto_renews && diff <= 3;
                ("Free".to_string(), true, Some(text), urgent)
            }
            _ => (
                format_minor_amount(sub.amount_minor, sub.currency_code),
                false,
                None,
                false,
            ),
        };

        let eligible = still_using_eligible(&sub);
        let view = SubscriptionViewDto {
            is_sample: is_sample_bill(&sub.id),
            icon_slug,
            amount_text,
            cycle_text: format_cycle_text(&sub.cycle),
            next_due_date,
            next_due_text,
            is_trial,
            trial_text,
            trial_urgent,
            still_using_eligible: eligible,
        };

        Self { sub, view }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubscriptionDraft {
    pub id: Option<SubscriptionId>,
    pub name: String,
    pub service_slug: Option<ServiceSlug>,
    pub category: ServiceCategory,
    pub amount_minor: MinorUnitAmount,
    pub currency_code: IsoCurrencyCode,
    pub cycle: BillingCycle,
    pub status: Option<SubscriptionStatus>,
    pub cancel_url: Option<String>,
    pub cancel_steps_hint: Option<String>,
    #[serde(default)]
    pub notes: String,
    pub brand_color: Option<HexColor>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettingsDto {
    pub home_currency: String,
    pub glass_preset: String,
    pub glass_accent: String,
    pub theme_mode: String,
    pub surface_style: String,
    pub text_scale: String,
    pub strict_offline: bool,
    pub auto_check_updates: bool,
    pub alerts_enabled: bool,
    pub quiet_hours_start: Option<String>,
    pub quiet_hours_end: Option<String>,
    pub onboarding_step: String,
    pub payday_split: PaydaySplitConfig,
    pub still_using_prompts: bool,
    pub privacy_frost: bool,
    pub e2e_key_verified: bool,
    pub sync_device_id: String,
    pub vault_folder_path: Option<String>,
    pub webdav_url: Option<String>,
    pub webdav_username: Option<String>,
    pub last_sync_at_ms: Option<i64>,
    pub support_url: Option<String>,
}

impl AppSettingsDto {
    pub fn from_core(s: &UserSettings) -> Self {
        Self {
            home_currency: s.synced.home_currency.as_str().to_string(),
            glass_preset: s.glass_preset.as_str().to_string(),
            glass_accent: s.glass_accent.as_str().to_string(),
            theme_mode: s.theme_mode.as_str().to_string(),
            surface_style: s.surface_style.as_str().to_string(),
            text_scale: s.text_scale.as_str().to_string(),
            strict_offline: s.strict_offline,
            auto_check_updates: s.auto_check_updates,
            alerts_enabled: s.synced.alerts.is_enabled(),
            quiet_hours_start: s.quiet_hours_start.clone(),
            quiet_hours_end: s.quiet_hours_end.clone(),
            onboarding_step: s.onboarding_step.as_str().to_string(),
            payday_split: s.payday_split,
            still_using_prompts: s.still_using_prompts,
            privacy_frost: s.privacy_frost,
            e2e_key_verified: s.e2e_key_verified,
            sync_device_id: s.sync_device_id.clone(),
            vault_folder_path: s.vault_folder_path.clone(),
            webdav_url: s.webdav_url.clone(),
            webdav_username: s.webdav_username.clone(),
            last_sync_at_ms: s.last_sync_at_ms,
            support_url: s
                .support_url
                .clone()
                .or_else(|| DEFAULT_SUPPORT_URL.map(str::to_string)),
        }
    }
}

pub fn parse_optional_safe_url(
    raw: Option<&str>,
) -> Result<Option<SafeHttpUrl>, renewpane_core::domain::ids::ValidationError> {
    match raw {
        None => Ok(None),
        Some(s) => {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                Ok(None)
            } else {
                SafeHttpUrl::parse(trimmed).map(Some)
            }
        }
    }
}
