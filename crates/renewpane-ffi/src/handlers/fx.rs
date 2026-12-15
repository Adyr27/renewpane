use renewpane_core::domain::ids::IsoTimestamp;
use renewpane_core::fx::currencies::CURRENCIES;
use renewpane_core::net::fx_client::parse_open_er_api_response;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::engine::with_engine;
use crate::error::FfiError;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct FxGetReq {
    now_utc: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ApplyRemoteReq {
    raw_json: String,
    fetched_at: String,
}

pub fn get(req_json: &str) -> Result<Value, FfiError> {
    let req: FxGetReq = serde_json::from_str(req_json)?;
    let now = IsoTimestamp::parse(&req.now_utc)?;

    with_engine(|engine| {
        let elapsed_secs = (now.as_utc() - engine.fx.fetched_at.as_utc())
            .num_seconds()
            .max(0);
        let age_hours = (elapsed_secs / 3600) as u32;
        Ok(json!({
            "asOfDate": engine.fx.as_of_date.format_iso(),
            "source": engine.fx.source.as_str(),
            "ageHours": age_hours,
        }))
    })
}

pub fn apply_remote(req_json: &str) -> Result<Value, FfiError> {
    let req: ApplyRemoteReq = serde_json::from_str(req_json)?;
    let fetched_at = IsoTimestamp::parse(&req.fetched_at)?;

    with_engine(|engine| {
        if engine.settings.strict_offline {
            return Err(FfiError::offline_blocked());
        }
        let snapshot = parse_open_er_api_response(&req.raw_json, fetched_at)?;
        engine.repo.save_fx_cache(&snapshot)?;
        engine.fx = snapshot;
        Ok(json!({
            "asOfDate": engine.fx.as_of_date.format_iso(),
            "source": engine.fx.source.as_str(),
        }))
    })
}

pub fn list_currencies(_req_json: &str) -> Result<Value, FfiError> {
    let items: Vec<Value> = CURRENCIES
        .iter()
        .map(|c| {
            json!({
                "code": c.code,
                "name": c.name,
                "symbol": c.symbol,
                "decimals": c.decimals,
                "popularRank": c.popular_rank,
            })
        })
        .collect();
    Ok(json!({ "currencies": items }))
}
