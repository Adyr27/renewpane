pub mod folder;
pub mod merge;
pub mod payload;
pub mod webdav;
pub mod wifi;

use thiserror::Error;

use crate::crypto::CryptoError;
use crate::storage::sqlite_repo::StorageError;

#[derive(Debug, Error)]
pub enum SyncError {
    #[error("Turn off Offline Mode in Settings to use Wi-Fi or WebDAV Sync.")]
    OfflineBlocked,
    #[error("Encryption error: {0}")]
    Crypto(#[from] CryptoError),
    #[error("Storage error: {0}")]
    Storage(#[from] StorageError),
    #[error("Serialization error: {0}")]
    Serde(#[from] serde_json::Error),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Invalid sync payload: {0}")]
    InvalidPayload(String),
    #[error("Invalid Wi-Fi sync code.")]
    InvalidSyncUri,
    #[error("Wi-Fi sync only works on a private home network.")]
    InvalidLanAddress,
    #[error("Sync frame exceeded the 5 MB safety limit.")]
    FrameTooLarge,
    #[error("Sync verification failed. Scan a fresh QR code and try again.")]
    AuthenticationFailed,
    #[error("Invalid WebDAV URL: {0}")]
    InvalidWebDavUrl(String),
    #[error("{0}")]
    ProtocolError(String),
}
