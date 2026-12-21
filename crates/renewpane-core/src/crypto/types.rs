use std::fmt;

use rand::rngs::OsRng;
use rand::RngCore;
use subtle::ConstantTimeEq;
use thiserror::Error;
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

#[derive(Debug, Error, PartialEq, Eq)]
pub enum CryptoError {
    #[error("Recovery key must be 24 valid words.")]
    InvalidMnemonic,
    #[error("One or more recovery words did not match.")]
    VerificationMismatch,
    #[error("This file is not a Renewpane encrypted vault.")]
    InvalidMagic,
    #[error("Unsupported vault format version: {0}.")]
    UnsupportedVersion(u8),
    #[error("Unsupported encryption parameters.")]
    UnsupportedKdfParams,
    #[error("Vault file is too small or too large.")]
    InvalidSize,
    #[error(
        "Could not unlock vault. Check your 24-word recovery key or verify the file is not damaged."
    )]
    DecryptionFailed,
    #[error("Encryption engine failed.")]
    CipherFailure,
}

/// Canonical 24-word BIP-39 English recovery phrase (ASCII lowercase, single-space separated).
///
/// Intentionally does NOT implement `Display` or `Serialize` to prevent accidental logging
/// or persistence in SQLite/JSON.
pub struct RecoveryMnemonic(Zeroizing<String>);

impl RecoveryMnemonic {
    pub(crate) fn from_canonical(normalized: String) -> Self {
        Self(Zeroizing::new(normalized))
    }

    /// Exposes the 24 normalized words strictly for explicit user reveal or export.
    pub fn expose_words(&self) -> Vec<&str> {
        self.0.split(' ').collect()
    }

    /// Exposes the canonical space-separated phrase for KDF derivation or explicit reveal.
    pub fn expose_str(&self) -> &str {
        self.0.as_str()
    }
}

impl fmt::Debug for RecoveryMnemonic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("RecoveryMnemonic([REDACTED])")
    }
}

impl PartialEq for RecoveryMnemonic {
    fn eq(&self, other: &Self) -> bool {
        self.0.as_bytes().ct_eq(other.0.as_bytes()).into()
    }
}

impl Eq for RecoveryMnemonic {}

/// 256-bit Argon2id-derived vault master key. Automatically zeroized on drop.
pub struct MasterKey(Zeroizing<[u8; 32]>);

impl MasterKey {
    pub(crate) fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(Zeroizing::new(bytes))
    }

    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }
}

impl fmt::Debug for MasterKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("MasterKey([REDACTED])")
    }
}

/// 256-bit ephemeral Wi-Fi QR sync session key. Automatically zeroized on drop.
pub struct SessionKey(Zeroizing<[u8; 32]>);

impl SessionKey {
    pub fn generate() -> Self {
        let mut raw = [0u8; 32];
        OsRng.fill_bytes(&mut raw);
        Self(Zeroizing::new(raw))
    }

    pub fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(Zeroizing::new(bytes))
    }

    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }
}

impl fmt::Debug for SessionKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SessionKey([REDACTED])")
    }
}

/// 128-bit one-time Wi-Fi QR sync auth token with constant-time equality.
#[derive(Clone, Zeroize, ZeroizeOnDrop)]
pub struct SessionToken([u8; 16]);

impl SessionToken {
    pub fn generate() -> Self {
        let mut raw = [0u8; 16];
        OsRng.fill_bytes(&mut raw);
        Self(raw)
    }

    pub fn from_bytes(bytes: [u8; 16]) -> Self {
        Self(bytes)
    }

    pub fn as_bytes(&self) -> &[u8; 16] {
        &self.0
    }

    pub fn ct_eq(&self, other: &Self) -> bool {
        self.0.ct_eq(&other.0).into()
    }
}

impl fmt::Debug for SessionToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SessionToken([REDACTED])")
    }
}

/// 16-byte CSPRNG salt for Argon2id vault derivation.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct VaultSalt([u8; 16]);

impl VaultSalt {
    pub fn generate() -> Self {
        let mut raw = [0u8; 16];
        OsRng.fill_bytes(&mut raw);
        Self(raw)
    }

    pub(crate) fn from_header_bytes(bytes: [u8; 16]) -> Self {
        Self(bytes)
    }

    #[cfg(test)]
    pub fn from_bytes_for_test(bytes: [u8; 16]) -> Self {
        Self(bytes)
    }

    pub fn as_bytes(&self) -> &[u8; 16] {
        &self.0
    }
}

impl fmt::Debug for VaultSalt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "VaultSalt(<{} bytes>)", self.0.len())
    }
}

/// 24-byte CSPRNG XChaCha20-Poly1305 nonce.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct VaultNonce([u8; 24]);

impl VaultNonce {
    pub fn generate() -> Self {
        let mut raw = [0u8; 24];
        OsRng.fill_bytes(&mut raw);
        Self(raw)
    }

    pub(crate) fn from_header_bytes(bytes: [u8; 24]) -> Self {
        Self(bytes)
    }

    #[cfg(test)]
    pub fn from_bytes_for_test(bytes: [u8; 24]) -> Self {
        Self(bytes)
    }

    pub fn as_bytes(&self) -> &[u8; 24] {
        &self.0
    }
}

impl fmt::Debug for VaultNonce {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "VaultNonce(<{} bytes>)", self.0.len())
    }
}
