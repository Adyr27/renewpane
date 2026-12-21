#![allow(dead_code)]

use keyring::Entry;
use renewpane_core::ports::{CredentialStore, CredentialStoreError};
use zeroize::Zeroizing;

const SERVICE_NAME: &str = "com.renewpane.desktop";
const ACCOUNT_LEGACY_SESSION: &str = "supabase_session";
pub const ACCOUNT_E2E_RECOVERY_MNEMONIC: &str = "e2e_recovery_mnemonic";
pub const ACCOUNT_WEBDAV_PASSWORD: &str = "webdav_password";

#[derive(Debug, Default, Clone, Copy)]
pub struct KeyringCredentialStore;

impl KeyringCredentialStore {
    fn entry(account: &str) -> Result<Entry, CredentialStoreError> {
        Entry::new(SERVICE_NAME, account).map_err(|e| CredentialStoreError::Backend(e.to_string()))
    }

    pub fn load_secret(account: &str) -> Result<Option<Zeroizing<String>>, CredentialStoreError> {
        let entry = Self::entry(account)?;
        match entry.get_password() {
            Ok(secret) => Ok(Some(Zeroizing::new(secret))),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(CredentialStoreError::Backend(e.to_string())),
        }
    }

    pub fn save_secret(account: &str, value: &str) -> Result<(), CredentialStoreError> {
        let entry = Self::entry(account)?;
        entry
            .set_password(value)
            .map_err(|e| CredentialStoreError::Backend(e.to_string()))
    }

    pub fn delete_secret(account: &str) -> Result<(), CredentialStoreError> {
        let entry = Self::entry(account)?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(CredentialStoreError::Backend(e.to_string())),
        }
    }

    pub fn load_recovery_mnemonic() -> Result<Option<Zeroizing<String>>, CredentialStoreError> {
        Self::load_secret(ACCOUNT_E2E_RECOVERY_MNEMONIC)
    }

    pub fn save_recovery_mnemonic(mnemonic: &str) -> Result<(), CredentialStoreError> {
        Self::save_secret(ACCOUNT_E2E_RECOVERY_MNEMONIC, mnemonic)
    }

    pub fn delete_recovery_mnemonic() -> Result<(), CredentialStoreError> {
        Self::delete_secret(ACCOUNT_E2E_RECOVERY_MNEMONIC)
    }

    pub fn load_webdav_password() -> Result<Option<Zeroizing<String>>, CredentialStoreError> {
        Self::load_secret(ACCOUNT_WEBDAV_PASSWORD)
    }

    pub fn save_webdav_password(password: &str) -> Result<(), CredentialStoreError> {
        Self::save_secret(ACCOUNT_WEBDAV_PASSWORD, password)
    }

    pub fn delete_webdav_password() -> Result<(), CredentialStoreError> {
        Self::delete_secret(ACCOUNT_WEBDAV_PASSWORD)
    }
}

impl CredentialStore for KeyringCredentialStore {
    fn load_session(&self) -> Result<Option<String>, CredentialStoreError> {
        Ok(Self::load_secret(ACCOUNT_LEGACY_SESSION)?.map(|z| z.to_string()))
    }

    fn save_session(&self, json: &str) -> Result<(), CredentialStoreError> {
        Self::save_secret(ACCOUNT_LEGACY_SESSION, json)
    }

    fn clear_session(&self) -> Result<(), CredentialStoreError> {
        Self::delete_secret(ACCOUNT_LEGACY_SESSION)
    }
}
