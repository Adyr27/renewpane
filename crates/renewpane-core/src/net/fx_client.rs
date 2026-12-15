use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use serde::Deserialize;

use super::guard::{NetworkError, NetworkGuard};
use crate::domain::ids::{IsoDate, IsoTimestamp};
use crate::fx::convert::{FxRateSnapshot, FxSource};

pub const OPEN_ER_API_USD_URL: &str = "https://open.er-api.com/v6/latest/USD";

#[derive(Debug, Deserialize)]
struct OpenErApiResponse {
    result: String,
    base_code: String,
    #[serde(default)]
    time_last_update_unix: Option<i64>,
    rates: BTreeMap<String, f64>,
}

pub fn parse_open_er_api_response(
    json: &str,
    fetched_at: IsoTimestamp,
) -> Result<FxRateSnapshot, NetworkError> {
    let parsed: OpenErApiResponse =
        serde_json::from_str(json).map_err(|e| NetworkError::InvalidResponse(e.to_string()))?;
    if parsed.result != "success" || parsed.base_code != "USD" {
        return Err(NetworkError::InvalidResponse(
            "unexpected FX response status or base_code".to_string(),
        ));
    }
    let as_of_date = parsed
        .time_last_update_unix
        .and_then(|secs| DateTime::<Utc>::from_timestamp(secs, 0))
        .map(|dt| IsoDate::from_naive(dt.date_naive()))
        .unwrap_or_else(|| IsoDate::from_naive(fetched_at.as_utc().date_naive()));

    let valid_rates: BTreeMap<String, f64> = parsed
        .rates
        .into_iter()
        .filter(|(_, v)| v.is_finite() && *v > 0.0)
        .collect();

    if valid_rates.is_empty() {
        return Err(NetworkError::InvalidResponse(
            "FX response contained no positive rates".to_string(),
        ));
    }

    Ok(FxRateSnapshot {
        base: "USD".to_string(),
        as_of_date,
        fetched_at,
        source: FxSource::Live,
        rates: valid_rates,
    })
}

pub async fn fetch_daily_fx(
    guard: &NetworkGuard,
    strict_offline: bool,
    now: IsoTimestamp,
) -> Result<FxRateSnapshot, NetworkError> {
    let client = guard.checked_client(strict_offline)?;
    let resp = client
        .get(OPEN_ER_API_USD_URL)
        .send()
        .await?
        .error_for_status()?;
    let body = resp.text().await?;
    parse_open_er_api_response(&body, now)
}
