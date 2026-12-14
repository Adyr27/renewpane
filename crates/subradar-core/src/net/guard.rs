use thiserror::Error;

#[derive(Debug, Error)]
pub enum NetworkError {
    #[error("network request blocked because Strict Offline Mode is enabled")]
    OfflineModeBlocked,
    #[error("HTTP client error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("unexpected response: {0}")]
    InvalidResponse(String),
}

/// Central gatekeeper for all outbound HTTP requests.
/// Enforces Strict Offline Mode before any `reqwest::Client` call can execute.
#[derive(Debug, Clone)]
pub struct NetworkGuard {
    client: reqwest::Client,
}

impl NetworkGuard {
    pub fn new() -> Result<Self, NetworkError> {
        let client = reqwest::Client::builder()
            .user_agent("SubRadar-Windows/1.0")
            .build()?;
        Ok(Self { client })
    }

    pub fn checked_client(&self, strict_offline: bool) -> Result<&reqwest::Client, NetworkError> {
        if strict_offline {
            return Err(NetworkError::OfflineModeBlocked);
        }
        Ok(&self.client)
    }
}
