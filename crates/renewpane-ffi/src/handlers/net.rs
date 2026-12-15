use renewpane_core::domain::ids::SafeHttpUrl;
use renewpane_core::net::guard::validate_allowlisted_https_url;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::engine::with_engine;
use crate::error::FfiError;

const ANDROID_NET_ALLOWLIST: &[&str] =
    &["github.com", "raw.githubusercontent.com", "open.er-api.com"];

#[derive(Debug, Deserialize)]
struct UrlReq {
    url: String,
}

pub fn check(req_json: &str) -> Result<Value, FfiError> {
    let req: UrlReq = serde_json::from_str(req_json)?;
    with_engine(|engine| {
        if engine.settings.strict_offline {
            return Ok(json!({ "allowed": false, "reason": "offline" }));
        }
        match validate_allowlisted_https_url(&req.url, ANDROID_NET_ALLOWLIST) {
            Ok(_) => Ok(json!({ "allowed": true, "reason": null })),
            Err(_) => Ok(json!({ "allowed": false, "reason": "host" })),
        }
    })
}

pub fn validate_cancel(req_json: &str) -> Result<Value, FfiError> {
    let req: UrlReq = serde_json::from_str(req_json)?;
    let safe = SafeHttpUrl::parse(&req.url)?;
    Ok(json!({ "url": safe.as_str() }))
}
