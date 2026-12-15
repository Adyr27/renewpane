use chrono::NaiveTime;
use renewpane_core::domain::ids::{IsoCurrencyCode, IsoTimestamp};
use renewpane_core::domain::settings::{
    AlertSchedule, GlassAccentId, GlassPresetId, OnboardingStep, PaydaySplitConfig, TextScale,
    ThemeMode,
};
use serde::{Deserialize, Deserializer};
use serde_json::Value;

use crate::dto::AppSettingsDto;
use crate::engine::with_engine;
use crate::error::FfiError;

fn deserialize_double_option<'de, T, D>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: Deserializer<'de>,
{
    Deserialize::deserialize(deserializer).map(Some)
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SettingsPatch {
    home_currency: Option<String>,
    glass_preset: Option<String>,
    glass_accent: Option<String>,
    text_scale: Option<String>,
    strict_offline: Option<bool>,
    auto_check_updates: Option<bool>,
    alerts_enabled: Option<bool>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    quiet_hours_start: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    quiet_hours_end: Option<Option<String>>,
    onboarding_step: Option<String>,
    payday_split: Option<PaydaySplitConfig>,
    still_using_prompts: Option<bool>,
    privacy_frost: Option<bool>,
}

#[derive(Debug, Deserialize)]
struct UpdateReq {
    patch: SettingsPatch,
}

fn validate_hh_mm(raw: &str) -> Result<String, FfiError> {
    let trimmed = raw.trim();
    if trimmed.len() != 5 {
        return Err(FfiError::invalid("Time must be HH:MM (24-hour)."));
    }
    NaiveTime::parse_from_str(trimmed, "%H:%M")
        .map_err(|_| FfiError::invalid("Time must be HH:MM (24-hour)."))?;
    Ok(trimmed.to_string())
}

pub fn get(_req: &str) -> Result<Value, FfiError> {
    with_engine(|engine| {
        Ok(serde_json::to_value(AppSettingsDto::from_core(
            &engine.settings,
        ))?)
    })
}

pub fn update(req_json: &str) -> Result<Value, FfiError> {
    let req: UpdateReq = serde_json::from_str(req_json)?;
    let patch = req.patch;

    with_engine(|engine| {
        let mut next = engine.settings.clone();
        let now = IsoTimestamp::now();
        let mut synced_changed = false;

        if let Some(code) = patch.home_currency {
            next.synced.home_currency = IsoCurrencyCode::parse(&code)?;
            synced_changed = true;
        }
        if let Some(preset_s) = patch.glass_preset {
            let preset = GlassPresetId::parse(&preset_s)
                .ok_or_else(|| FfiError::invalid("Unknown theme look."))?;
            let spec = preset.spec();
            next.glass_preset = preset;
            next.glass_uniforms = (&spec).into();
            next.synced.theme = if spec.is_light {
                ThemeMode::Paper
            } else {
                ThemeMode::Cockpit
            };
            synced_changed = true;
        }
        if let Some(accent_s) = patch.glass_accent {
            next.glass_accent = GlassAccentId::parse(&accent_s)
                .ok_or_else(|| FfiError::invalid("Unknown accent color."))?;
        }
        if let Some(scale_s) = patch.text_scale {
            next.text_scale = TextScale::parse(&scale_s)
                .ok_or_else(|| FfiError::invalid("Unknown text size."))?;
        }
        if let Some(v) = patch.strict_offline {
            next.strict_offline = v;
        }
        if let Some(v) = patch.auto_check_updates {
            next.auto_check_updates = v;
        }
        if let Some(enabled) = patch.alerts_enabled {
            let email = next.synced.alerts.email().map(ToString::to_string);
            let timezone = next.synced.alerts.timezone().to_string();
            next.synced.alerts = if enabled {
                AlertSchedule::Enabled {
                    enabled: true,
                    lead_days: [3, 1],
                    email: email.unwrap_or_default(),
                    timezone,
                }
            } else {
                AlertSchedule::Disabled {
                    enabled: false,
                    email,
                    timezone,
                }
            };
            synced_changed = true;
        }
        if let Some(qh_s) = patch.quiet_hours_start {
            next.quiet_hours_start = match qh_s {
                None => None,
                Some(s) if s.trim().is_empty() => None,
                Some(s) => Some(validate_hh_mm(&s)?),
            };
        }
        if let Some(qh_e) = patch.quiet_hours_end {
            next.quiet_hours_end = match qh_e {
                None => None,
                Some(s) if s.trim().is_empty() => None,
                Some(s) => Some(validate_hh_mm(&s)?),
            };
        }
        if let Some(step_s) = patch.onboarding_step {
            next.onboarding_step = OnboardingStep::parse(&step_s)
                .ok_or_else(|| FfiError::invalid("Unknown setup step."))?;
        }
        if let Some(payday) = patch.payday_split {
            payday.validate()?;
            next.payday_split = payday;
        }
        if let Some(v) = patch.still_using_prompts {
            next.still_using_prompts = v;
        }
        if let Some(v) = patch.privacy_frost {
            next.privacy_frost = v;
        }

        if synced_changed {
            next.synced.updated_at = now;
        }

        engine.repo.save_user_settings(&next)?;
        engine.settings = next;
        Ok(serde_json::to_value(AppSettingsDto::from_core(
            &engine.settings,
        ))?)
    })
}
