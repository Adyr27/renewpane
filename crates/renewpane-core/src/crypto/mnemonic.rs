use bip39::{Language, Mnemonic};
use rand::rngs::OsRng;
use rand::RngCore;
use subtle::ConstantTimeEq;
use zeroize::Zeroizing;

use super::types::{CryptoError, RecoveryMnemonic};
use crate::net::sha256::Sha256;

pub const MNEMONIC_WORD_COUNT: usize = 24;

/// Generates a fresh 256-bit (24-word English BIP-39) recovery key using `OsRng`.
pub fn generate_recovery_mnemonic() -> Result<RecoveryMnemonic, CryptoError> {
    let mut entropy = Zeroizing::new([0u8; 32]);
    OsRng.fill_bytes(&mut *entropy);
    let mnemonic = Mnemonic::from_entropy_in(Language::English, &*entropy)
        .map_err(|_| CryptoError::CipherFailure)?;
    let words: Vec<&str> = mnemonic.words().collect();
    if words.len() != MNEMONIC_WORD_COUNT {
        return Err(CryptoError::CipherFailure);
    }
    Ok(RecoveryMnemonic::from_canonical(words.join(" ")))
}

/// Validates and normalizes a user-supplied 24-word BIP-39 English recovery key.
pub fn parse_recovery_mnemonic(raw: &str) -> Result<RecoveryMnemonic, CryptoError> {
    let words: Vec<String> = raw
        .split_whitespace()
        .map(|w| w.to_ascii_lowercase())
        .collect();
    if words.len() != MNEMONIC_WORD_COUNT {
        return Err(CryptoError::InvalidMnemonic);
    }
    let normalized = Zeroizing::new(words.join(" "));
    let mnemonic = Mnemonic::parse_in_normalized(Language::English, normalized.as_str())
        .map_err(|_| CryptoError::InvalidMnemonic)?;
    let canonical = mnemonic.words().collect::<Vec<&str>>().join(" ");
    Ok(RecoveryMnemonic::from_canonical(canonical))
}

/// Selects 3 distinct 1-based word indices (`1..=24`), sorted ascending,
/// deterministically derived from the mnemonic's SHA-256 digest so re-renders
/// show the same confirmation prompt for a given key.
pub fn verification_challenge_indices(mnemonic: &RecoveryMnemonic) -> [usize; 3] {
    let mut digest = Sha256::digest(mnemonic.expose_str().as_bytes());
    let mut chosen: Vec<usize> = Vec::with_capacity(3);
    let mut cursor = 0usize;
    while chosen.len() < 3 {
        if cursor >= digest.len() {
            digest = Sha256::digest(&digest);
            cursor = 0;
        }
        let candidate = (usize::from(digest[cursor]) % MNEMONIC_WORD_COUNT) + 1;
        cursor += 1;
        if !chosen.contains(&candidate) {
            chosen.push(candidate);
        }
    }
    chosen.sort_unstable();
    [chosen[0], chosen[1], chosen[2]]
}

/// Verifies 3 user-entered recovery words (1-based indices) in constant time.
pub fn verify_recovery_words(
    mnemonic: &RecoveryMnemonic,
    checks: &[(usize, &str); 3],
) -> Result<(), CryptoError> {
    let words = mnemonic.expose_words();
    if words.len() != MNEMONIC_WORD_COUNT {
        return Err(CryptoError::InvalidMnemonic);
    }

    // Ensure 3 distinct in-range indices
    let mut seen = [0usize; 3];
    let mut all_ok = 1u8;
    for (slot, (idx_1based, supplied)) in checks.iter().enumerate() {
        if *idx_1based == 0 || *idx_1based > MNEMONIC_WORD_COUNT {
            return Err(CryptoError::VerificationMismatch);
        }
        if seen[..slot].contains(idx_1based) {
            return Err(CryptoError::VerificationMismatch);
        }
        seen[slot] = *idx_1based;

        let expected = words[*idx_1based - 1].as_bytes();
        let got = Zeroizing::new(supplied.trim().to_ascii_lowercase());
        let matches: bool = if expected.len() == got.len() {
            expected.ct_eq(got.as_bytes()).into()
        } else {
            false
        };
        all_ok &= u8::from(matches);
    }

    if all_ok == 1 {
        Ok(())
    } else {
        Err(CryptoError::VerificationMismatch)
    }
}
