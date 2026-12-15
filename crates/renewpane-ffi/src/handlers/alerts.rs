use chrono::{NaiveDateTime, NaiveTime};
use renewpane_core::domain::alert_plan::plan_alerts;
use renewpane_core::domain::ids::{IsoDate, IsoTimestamp, SubscriptionId};
use renewpane_core::storage::sqlite_repo::AlertType;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::engine::with_engine;
use crate::error::FfiError;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PlanReq {
    now_local: String,
    #[serde(default = "default_horizon")]
    horizon_days: u16,
    #[serde(default = "default_max")]
    max_alarms: usize,
}

fn default_horizon() -> u16 {
    120
}
fn default_max() -> usize {
    64
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AckReq {
    action: String,
    subscription_id: String,
    alert_type: String,
    target_date: String,
}

fn parse_quiet(start: Option<&str>, end: Option<&str>) -> Option<(NaiveTime, NaiveTime)> {
    let s = NaiveTime::parse_from_str(start?, "%H:%M").ok()?;
    let e = NaiveTime::parse_from_str(end?, "%H:%M").ok()?;
    Some((s, e))
}

pub fn plan(req_json: &str) -> Result<Value, FfiError> {
    let req: PlanReq = serde_json::from_str(req_json)?;
    let now_local = NaiveDateTime::parse_from_str(req.now_local.trim(), "%Y-%m-%dT%H:%M:%S")
        .map_err(|_| FfiError::invalid("Invalid local date/time."))?;

    with_engine(|engine| {
        let subs = engine.repo.list_active_subscriptions()?;
        let acks = engine.repo.load_alert_acks("android_notif")?;
        let quiet = parse_quiet(
            engine.settings.quiet_hours_start.as_deref(),
            engine.settings.quiet_hours_end.as_deref(),
        );
        let alarms = plan_alerts(
            &subs,
            &acks,
            now_local,
            engine.settings.synced.home_currency,
            &engine.fx,
            quiet,
            engine.settings.synced.alerts.is_enabled(),
            engine.settings.still_using_prompts,
            engine.settings.privacy_frost,
            req.horizon_days,
            req.max_alarms.min(64),
        );
        Ok(json!({
            "version": 1,
            "frosted": engine.settings.privacy_frost,
            "alarms": alarms,
        }))
    })
}

pub fn ack(req_json: &str) -> Result<Value, FfiError> {
    let req: AckReq = serde_json::from_str(req_json)?;
    let sub_id = SubscriptionId::parse(&req.subscription_id)
        .map_err(|_| FfiError::invalid("Invalid bill id."))?;
    let target_date = IsoDate::parse(&req.target_date)?;
    let alert_type = match req.action.as_str() {
        "keep" => AlertType::StillUsingKeep,
        "shown" => AlertType::parse(&req.alert_type)
            .ok_or_else(|| FfiError::invalid("Unknown alert type."))?,
        _ => return Err(FfiError::invalid("Unknown alert action.")),
    };
    let now = IsoTimestamp::now();

    with_engine(|engine| {
        if engine.repo.get_subscription(sub_id)?.is_some() {
            engine
                .repo
                .record_alert_sent(sub_id, alert_type, target_date, "android_notif", now)?;
        }
        Ok(json!({}))
    })
}
