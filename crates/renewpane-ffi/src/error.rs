use renewpane_core::catalog::services::CatalogError;
use renewpane_core::crypto::CryptoError;
use renewpane_core::domain::ids::ValidationError;
use renewpane_core::export::backup_json::BackupError;
use renewpane_core::net::guard::NetworkError;
use renewpane_core::net::updater::UpdateError;
use renewpane_core::storage::sqlite_repo::StorageError;
use renewpane_core::sync::SyncError;

#[derive(Debug, Clone)]
pub struct FfiError {
    pub code: &'static str,
    pub message: String,
}

impl FfiError {
    pub fn invalid(msg: impl Into<String>) -> Self {
        Self {
            code: "invalid_input",
            message: msg.into(),
        }
    }

    pub fn too_large() -> Self {
        Self {
            code: "too_large",
            message: "This backup file is too big. The limit is 10 MB.".to_string(),
        }
    }

    pub fn not_found(msg: impl Into<String>) -> Self {
        Self {
            code: "not_found",
            message: msg.into(),
        }
    }

    pub fn not_initialized() -> Self {
        Self {
            code: "not_initialized",
            message: "Renewpane is still starting.".to_string(),
        }
    }

    pub fn offline_blocked() -> Self {
        Self {
            code: "offline_blocked",
            message: "Strict Offline Mode is on, so Renewpane did not go online.".to_string(),
        }
    }

    pub fn unknown_method() -> Self {
        Self {
            code: "unknown_method",
            message: "Unknown request.".to_string(),
        }
    }

    pub fn internal() -> Self {
        Self {
            code: "internal",
            message: "Something went wrong inside Renewpane.".to_string(),
        }
    }
}

impl From<ValidationError> for FfiError {
    fn from(err: ValidationError) -> Self {
        let msg = match err {
            ValidationError::NegativeAmount(_) => "The price must be 0 or more.".to_string(),
            ValidationError::UnknownCurrency(_) => "Please pick a valid currency.".to_string(),
            ValidationError::UnsafeUrl(_) => {
                "That link must start with http:// or https://.".to_string()
            }
            ValidationError::InvalidDate(_) => "Please pick a valid date.".to_string(),
            ValidationError::InvalidPaydayRange { .. } => {
                "Your first payday must come before your second payday.".to_string()
            }
            other => other.to_string(),
        };
        Self::invalid(msg)
    }
}

impl From<StorageError> for FfiError {
    fn from(_err: StorageError) -> Self {
        Self {
            code: "storage",
            message: "Renewpane could not save. Please try again.".to_string(),
        }
    }
}

impl From<BackupError> for FfiError {
    fn from(err: BackupError) -> Self {
        let (code, message) = match err {
            BackupError::FileTooLarge { .. } => (
                "too_large",
                "This backup file is too big. The limit is 10 MB.".to_string(),
            ),
            BackupError::TooManySubscriptions(_) => (
                "backup_invalid",
                "This backup has more than 1000 bills.".to_string(),
            ),
            BackupError::UnsupportedSchemaVersion(_) | BackupError::InvalidApp(_) => (
                "backup_invalid",
                "This file is not a Renewpane backup.".to_string(),
            ),
            _ => (
                "backup_invalid",
                "This backup file could not be read. Check that it is a valid Renewpane JSON file."
                    .to_string(),
            ),
        };
        Self { code, message }
    }
}

impl From<CatalogError> for FfiError {
    fn from(err: CatalogError) -> Self {
        match err {
            CatalogError::TooLarge { .. } => Self::too_large(),
            CatalogError::StaleRevision { .. } => {
                Self::invalid("The catalog copy is older than the one you already have.")
            }
            _ => Self::invalid("Renewpane could not read the updated service catalog."),
        }
    }
}

impl From<NetworkError> for FfiError {
    fn from(err: NetworkError) -> Self {
        match err {
            NetworkError::OfflineModeBlocked => Self::offline_blocked(),
            NetworkError::DisallowedUrl(_) => Self::invalid("That web address is not allowed."),
            NetworkError::InvalidResponse(_) => {
                Self::invalid("Renewpane could not read the response from the server.")
            }
            NetworkError::Http(_) => {
                Self::invalid("Could not reach the server. Please try again later.")
            }
        }
    }
}

impl From<UpdateError> for FfiError {
    fn from(err: UpdateError) -> Self {
        match err {
            UpdateError::OfflineBlocked => Self::offline_blocked(),
            UpdateError::Network(n) => Self::from(n),
            _ => Self::invalid("Renewpane could not check the latest version link."),
        }
    }
}

impl From<serde_json::Error> for FfiError {
    fn from(_err: serde_json::Error) -> Self {
        Self::invalid("Renewpane could not read that request.")
    }
}

impl From<CryptoError> for FfiError {
    fn from(err: CryptoError) -> Self {
        let code = match err {
            CryptoError::InvalidSize => "too_large",
            CryptoError::InvalidMnemonic | CryptoError::VerificationMismatch => "invalid_input",
            _ => "crypto_error",
        };
        Self {
            code,
            message: err.to_string(),
        }
    }
}

impl From<SyncError> for FfiError {
    fn from(err: SyncError) -> Self {
        match err {
            SyncError::OfflineBlocked => Self::offline_blocked(),
            SyncError::Crypto(c) => Self::from(c),
            SyncError::Storage(s) => Self::from(s),
            SyncError::FrameTooLarge => Self {
                code: "too_large",
                message: err.to_string(),
            },
            SyncError::AuthenticationFailed => Self {
                code: "auth_failed",
                message: err.to_string(),
            },
            SyncError::InvalidLanAddress
            | SyncError::InvalidSyncUri
            | SyncError::InvalidWebDavUrl(_)
            | SyncError::InvalidPayload(_) => Self::invalid(err.to_string()),
            other => Self {
                code: "sync_error",
                message: other.to_string(),
            },
        }
    }
}
