use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::domain::ids::{IsoCurrencyCode, IsoDate, IsoTimestamp, MinorUnitAmount};
use crate::fx::bundled_rates::{
    bundled_rate, BUNDLED_FX_AS_OF_DATE, BUNDLED_FX_FETCHED_AT, BUNDLED_FX_RATES,
};
use crate::fx::currencies::get_currency_info;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FxSource {
    Live,
    Cache,
    BundledOffline,
}

impl FxSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Live => "live",
            Self::Cache => "cache",
            Self::BundledOffline => "bundled_offline",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "live" => Some(Self::Live),
            "cache" => Some(Self::Cache),
            "bundled_offline" => Some(Self::BundledOffline),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FxRateSnapshot {
    pub base: String,
    pub as_of_date: IsoDate,
    pub fetched_at: IsoTimestamp,
    pub source: FxSource,
    pub rates: BTreeMap<String, f64>,
}

impl FxRateSnapshot {
    pub fn bundled() -> Self {
        let mut rates = BTreeMap::new();
        for &(code, rate) in BUNDLED_FX_RATES {
            rates.insert(code.to_string(), rate);
        }
        Self {
            base: "USD".to_string(),
            as_of_date: IsoDate::parse(BUNDLED_FX_AS_OF_DATE).expect("valid bundled date"),
            fetched_at: IsoTimestamp::parse(BUNDLED_FX_FETCHED_AT)
                .expect("valid bundled timestamp"),
            source: FxSource::BundledOffline,
            rates,
        }
    }
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum FxError {
    #[error("invalid major amount")]
    InvalidMajorAmount,
    #[error("missing FX rate for {from} -> {to}")]
    MissingRate { from: String, to: String },
    #[error("unknown currency code: {0}")]
    UnknownCurrency(String),
}

pub fn to_minor_units(major: f64, code: IsoCurrencyCode) -> Result<MinorUnitAmount, FxError> {
    if !major.is_finite() || major < 0.0 {
        return Err(FxError::InvalidMajorAmount);
    }
    let info = get_currency_info(code.as_str())
        .ok_or_else(|| FxError::UnknownCurrency(code.to_string()))?;
    let factor = 10_f64.powi(i32::from(info.decimals));
    let minor = (major * factor).round() as i64;
    MinorUnitAmount::new(minor).map_err(|_| FxError::InvalidMajorAmount)
}

pub fn from_minor_units(minor: MinorUnitAmount, code: IsoCurrencyCode) -> f64 {
    let decimals = get_currency_info(code.as_str())
        .map(|i| i.decimals)
        .unwrap_or(2);
    let factor = 10_f64.powi(i32::from(decimals));
    (minor.get() as f64) / factor
}

pub fn convert_minor_amount(
    amount_minor: MinorUnitAmount,
    from_code: IsoCurrencyCode,
    to_code: IsoCurrencyCode,
    snapshot: &FxRateSnapshot,
) -> Result<MinorUnitAmount, FxError> {
    if from_code == to_code {
        return Ok(amount_minor);
    }
    let from_rate = snapshot
        .rates
        .get(from_code.as_str())
        .copied()
        .or_else(|| bundled_rate(from_code.as_str()));
    let to_rate = snapshot
        .rates
        .get(to_code.as_str())
        .copied()
        .or_else(|| bundled_rate(to_code.as_str()));

    let (Some(fr), Some(tr)) = (from_rate, to_rate) else {
        return Err(FxError::MissingRate {
            from: from_code.to_string(),
            to: to_code.to_string(),
        });
    };
    if !fr.is_finite() || !tr.is_finite() || fr <= 0.0 || tr <= 0.0 {
        return Err(FxError::MissingRate {
            from: from_code.to_string(),
            to: to_code.to_string(),
        });
    }

    let from_major = from_minor_units(amount_minor, from_code);
    let usd_major = from_major / fr;
    let to_major = usd_major * tr;
    to_minor_units(to_major, to_code)
}

pub fn format_minor_amount(amount_minor: MinorUnitAmount, code: IsoCurrencyCode) -> String {
    let info = get_currency_info(code.as_str());
    let decimals = info.map(|i| i.decimals).unwrap_or(2);
    let symbol = info.map(|i| i.symbol).unwrap_or("$");

    let factor = 10_i64.pow(u32::from(decimals));
    let raw = amount_minor.get();
    let whole = raw / factor;
    let frac = (raw % factor).abs();

    let whole_str = format_with_commas(whole);
    if decimals == 0 {
        format!("{symbol}{whole_str}")
    } else {
        format!(
            "{symbol}{whole_str}.{frac:0width$}",
            width = usize::from(decimals)
        )
    }
}

fn format_with_commas(n: i64) -> String {
    let s = n.abs().to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (idx, ch) in s.chars().rev().enumerate() {
        if idx > 0 && idx % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    if n < 0 {
        out.push('-');
    }
    out.chars().rev().collect()
}
