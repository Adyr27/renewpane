use std::sync::{Arc, Mutex};

use chrono::{DateTime, Utc};
use thiserror::Error;

use crate::domain::ids::IsoDate;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum CredentialStoreError {
    #[error("credential store backend error: {0}")]
    Backend(String),
}

pub trait CredentialStore: Send + Sync {
    fn load_session(&self) -> Result<Option<String>, CredentialStoreError>;
    fn save_session(&self, json: &str) -> Result<(), CredentialStoreError>;
    fn clear_session(&self) -> Result<(), CredentialStoreError>;
}

#[derive(Debug, Default, Clone)]
pub struct InMemoryCredentialStore {
    inner: Arc<Mutex<Option<String>>>,
}

impl InMemoryCredentialStore {
    pub fn new() -> Self {
        Self::default()
    }
}

impl CredentialStore for InMemoryCredentialStore {
    fn load_session(&self) -> Result<Option<String>, CredentialStoreError> {
        let guard = self
            .inner
            .lock()
            .map_err(|e| CredentialStoreError::Backend(e.to_string()))?;
        Ok(guard.clone())
    }

    fn save_session(&self, json: &str) -> Result<(), CredentialStoreError> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|e| CredentialStoreError::Backend(e.to_string()))?;
        *guard = Some(json.to_string());
        Ok(())
    }

    fn clear_session(&self) -> Result<(), CredentialStoreError> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|e| CredentialStoreError::Backend(e.to_string()))?;
        *guard = None;
        Ok(())
    }
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum AutoStartError {
    #[error("autostart registry error: {0}")]
    Registry(String),
}

pub trait AutoStartManager: Send + Sync {
    fn is_enabled(&self) -> Result<bool, AutoStartError>;
    fn set_enabled(&self, enabled: bool) -> Result<(), AutoStartError>;
}

pub trait Clock: Send + Sync {
    fn now_utc(&self) -> DateTime<Utc>;
    fn today_utc(&self) -> IsoDate {
        IsoDate::from_naive(self.now_utc().date_naive())
    }
}

#[derive(Debug, Default, Clone, Copy)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now_utc(&self) -> DateTime<Utc> {
        Utc::now()
    }
}
