use reqwest::header::{ETAG, IF_NONE_MATCH};
use reqwest::StatusCode;

use super::guard::{
    validate_allowlisted_https_url, NetworkError, NetworkGuard, GITHUB_ALLOWLIST_HOSTS,
};
use crate::catalog::services::{MAX_CATALOG_JSON_BYTES, REMOTE_CATALOG_URL};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CatalogFetchOutcome {
    Updated { json: String, etag: Option<String> },
    NotModified,
}

pub async fn fetch_remote_catalog_conditional(
    guard: &NetworkGuard,
    strict_offline: bool,
    url: &str,
    if_none_match: Option<&str>,
) -> Result<CatalogFetchOutcome, NetworkError> {
    let client = guard.checked_github_client(strict_offline)?;
    validate_allowlisted_https_url(url, GITHUB_ALLOWLIST_HOSTS)?;

    let mut req = client.get(url);
    if let Some(etag) = if_none_match {
        let trimmed = etag.trim();
        if !trimmed.is_empty() && !trimmed.chars().any(|c| c.is_control()) {
            req = req.header(IF_NONE_MATCH, trimmed);
        }
    }

    let mut resp = req.send().await?;
    if resp.status() == StatusCode::NOT_MODIFIED {
        return Ok(CatalogFetchOutcome::NotModified);
    }
    resp = resp.error_for_status()?;

    let etag = resp
        .headers()
        .get(ETAG)
        .and_then(|v| v.to_str().ok())
        .map(ToString::to_string);

    let mut buf = Vec::new();
    while let Some(chunk) = resp.chunk().await? {
        if buf.len() + chunk.len() > MAX_CATALOG_JSON_BYTES {
            return Err(NetworkError::InvalidResponse(format!(
                "catalog JSON exceeds {MAX_CATALOG_JSON_BYTES} byte limit"
            )));
        }
        buf.extend_from_slice(&chunk);
    }

    let json = String::from_utf8(buf).map_err(|_| {
        NetworkError::InvalidResponse("catalog JSON is not valid UTF-8".to_string())
    })?;
    Ok(CatalogFetchOutcome::Updated { json, etag })
}

pub async fn fetch_remote_catalog_json(
    guard: &NetworkGuard,
    strict_offline: bool,
) -> Result<String, NetworkError> {
    match fetch_remote_catalog_conditional(guard, strict_offline, REMOTE_CATALOG_URL, None).await? {
        CatalogFetchOutcome::Updated { json, .. } => Ok(json),
        CatalogFetchOutcome::NotModified => Err(NetworkError::InvalidResponse(
            "unexpected 304 Not Modified without ETag".to_string(),
        )),
    }
}
