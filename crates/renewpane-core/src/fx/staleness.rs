use chrono::{DateTime, Utc};

use super::convert::{FxRateSnapshot, FxSource};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FxStalenessState {
    Fresh { age_hours: u32 },
    Stale { age_hours: u32 },
    BundledOffline,
    Refreshing,
    RefreshBlockedStrictOffline,
    RefreshFailed { last_error: String },
}

pub fn derive_fx_staleness(
    snapshot: &FxRateSnapshot,
    now: DateTime<Utc>,
    strict_offline: bool,
) -> FxStalenessState {
    if strict_offline {
        return FxStalenessState::RefreshBlockedStrictOffline;
    }
    if snapshot.source == FxSource::BundledOffline {
        return FxStalenessState::BundledOffline;
    }
    let elapsed_secs = (now - snapshot.fetched_at.as_utc()).num_seconds().max(0);
    let age_hours = (elapsed_secs / 3600) as u32;
    if age_hours < 24 {
        FxStalenessState::Fresh { age_hours }
    } else {
        FxStalenessState::Stale { age_hours }
    }
}
