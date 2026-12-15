use renewpane_core::net::updater::{parse_latest_redirect_location, SemVer, UpdateCheckOutcome};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::error::FfiError;

#[derive(Debug, Deserialize)]
struct ParseLocationReq {
    location: String,
}

pub fn parse_location(req_json: &str) -> Result<Value, FfiError> {
    let req: ParseLocationReq = serde_json::from_str(req_json)?;
    let current = SemVer::parse_stable(env!("CARGO_PKG_VERSION"))?;
    let outcome = parse_latest_redirect_location(&req.location, current)?;

    match outcome {
        UpdateCheckOutcome::UpToDate { latest, .. } => Ok(json!({
            "status": "up_to_date",
            "latest": latest.to_string(),
            "releasePageUrl": null,
        })),
        UpdateCheckOutcome::UpdateAvailable(manifest) => Ok(json!({
            "status": "update_available",
            "latest": manifest.version.to_string(),
            "releasePageUrl": manifest.release_page_url,
        })),
    }
}
