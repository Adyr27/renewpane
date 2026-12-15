use std::time::Duration;

use thiserror::Error;
use url::Url;

pub const GITHUB_ALLOWLIST_HOSTS: &[&str] = &[
    "github.com",
    "api.github.com",
    "raw.githubusercontent.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
];

#[derive(Debug, Error)]
pub enum NetworkError {
    #[error("network request blocked because Strict Offline Mode is enabled")]
    OfflineModeBlocked,
    #[error("disallowed or unsafe URL: {0}")]
    DisallowedUrl(String),
    #[error("HTTP client error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("unexpected response: {0}")]
    InvalidResponse(String),
}

pub fn validate_allowlisted_https_url(
    raw: &str,
    allowed_hosts: &[&str],
) -> Result<Url, NetworkError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.chars().any(|c| c.is_control()) {
        return Err(NetworkError::DisallowedUrl(raw.to_string()));
    }
    let parsed = Url::parse(trimmed).map_err(|_| NetworkError::DisallowedUrl(raw.to_string()))?;
    if parsed.scheme() != "https" {
        return Err(NetworkError::DisallowedUrl(raw.to_string()));
    }
    if parsed.port().is_some() {
        return Err(NetworkError::DisallowedUrl(raw.to_string()));
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(NetworkError::DisallowedUrl(raw.to_string()));
    }
    let Some(host) = parsed.host_str() else {
        return Err(NetworkError::DisallowedUrl(raw.to_string()));
    };
    let host_lower = host.to_ascii_lowercase();
    if !allowed_hosts.iter().any(|allowed| *allowed == host_lower) {
        return Err(NetworkError::DisallowedUrl(raw.to_string()));
    }
    Ok(parsed)
}

/// Central gatekeeper for all outbound HTTP requests.
/// Enforces Strict Offline Mode before any `reqwest::Client` call can execute.
#[derive(Debug, Clone)]
pub struct NetworkGuard {
    client: reqwest::Client,
    github_client: reqwest::Client,
    github_no_redirect_client: reqwest::Client,
}

impl NetworkGuard {
    pub fn new() -> Result<Self, NetworkError> {
        let user_agent = format!("Renewpane-Windows/{}", env!("CARGO_PKG_VERSION"));

        let client = reqwest::Client::builder()
            .https_only(true)
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(30))
            .user_agent(&user_agent)
            .build()?;

        let github_client = reqwest::Client::builder()
            .https_only(true)
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(300))
            .user_agent(&user_agent)
            .redirect(reqwest::redirect::Policy::custom(|attempt| {
                if attempt.previous().len() >= 5 {
                    return attempt.error("too many redirects");
                }
                if validate_allowlisted_https_url(attempt.url().as_str(), GITHUB_ALLOWLIST_HOSTS)
                    .is_err()
                {
                    return attempt.error("redirect to disallowed host or scheme");
                }
                attempt.follow()
            }))
            .build()?;

        let github_no_redirect_client = reqwest::Client::builder()
            .https_only(true)
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(15))
            .user_agent(&user_agent)
            .redirect(reqwest::redirect::Policy::none())
            .build()?;

        Ok(Self {
            client,
            github_client,
            github_no_redirect_client,
        })
    }

    pub fn checked_client(&self, strict_offline: bool) -> Result<&reqwest::Client, NetworkError> {
        if strict_offline {
            return Err(NetworkError::OfflineModeBlocked);
        }
        Ok(&self.client)
    }

    pub fn checked_github_client(
        &self,
        strict_offline: bool,
    ) -> Result<&reqwest::Client, NetworkError> {
        if strict_offline {
            return Err(NetworkError::OfflineModeBlocked);
        }
        Ok(&self.github_client)
    }

    pub fn checked_github_no_redirect_client(
        &self,
        strict_offline: bool,
    ) -> Result<&reqwest::Client, NetworkError> {
        if strict_offline {
            return Err(NetworkError::OfflineModeBlocked);
        }
        Ok(&self.github_no_redirect_client)
    }
}
