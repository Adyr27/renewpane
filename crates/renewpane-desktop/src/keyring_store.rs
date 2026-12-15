#![allow(dead_code)]

use keyring::Entry;
use renewpane_core::ports::{CredentialStore, CredentialStoreError};

const SERVICE_NAME: &str = "com.renewpane.desktop";
const ACCOUNT_NAME: &str = "supabase_session";

#[derive(Debug, Default, Clone, Copy)]
pub struct KeyringCredentialStore;

impl KeyringCredentialStore {
    fn entry() -> Result<Entry, CredentialStoreError> {
        Entry::new(SERVICE_NAME, ACCOUNT_NAME)
            .map_err(|e| CredentialStoreError::Backend(e.to_string()))
    }
}

impl CredentialStore for KeyringCredentialStore {
    fn load_session(&self) -> Result<Option<String>, CredentialStoreError> {
        let entry = Self::entry()?;
        match entry.get_password() {
            Ok(secret) => Ok(Some(secret)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(CredentialStoreError::Backend(e.to_string())),
        }
    }

    fn save_session(&self, json: &str) -> Result<(), CredentialStoreError> {
        let entry = Self::entry()?;
        entry
            .set_password(json)
            .map_err(|e| CredentialStoreError::Backend(e.to_string()))
    }

    fn clear_session(&self) -> Result<(), CredentialStoreError> {
        let entry = Self::entry()?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(CredentialStoreError::Backend(e.to_string())),
        }
    }
}
