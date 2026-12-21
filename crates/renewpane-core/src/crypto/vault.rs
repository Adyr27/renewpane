use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use qrcode::render::svg;
use qrcode::QrCode;
use zeroize::Zeroizing;

use super::types::{CryptoError, MasterKey, RecoveryMnemonic, VaultNonce, VaultSalt};

pub const VAULT_MAGIC: &[u8; 4] = b"RPNV";
pub const VAULT_VERSION: u8 = 1;
pub const KDF_ID_ARGON2ID_V19: u8 = 1;

pub const VAULT_HEADER_LEN: usize = 58;
pub const VAULT_TAG_LEN: usize = 16;
pub const MIN_VAULT_BYTES: usize = VAULT_HEADER_LEN + VAULT_TAG_LEN; // 74
pub const MAX_VAULT_BYTES: usize = 10 * 1024 * 1024; // 10 MiB

pub const DEFAULT_M_COST_KIB: u32 = 32_768; // 32 MiB
pub const MIN_M_COST_KIB: u32 = 16_384; // 16 MiB
pub const MAX_M_COST_KIB: u32 = 131_072; // 128 MiB DoS cap

pub const DEFAULT_T_COST: u32 = 3;
pub const MIN_T_COST: u32 = 1;
pub const MAX_T_COST: u32 = 10;

pub const DEFAULT_P_COST: u32 = 1;
pub const MIN_P_COST: u32 = 1;
pub const MAX_P_COST: u32 = 4;

/// Returns `true` if `bytes` begins with the `RPNV` encrypted vault magic.
pub fn is_rpnv_vault(bytes: &[u8]) -> bool {
    bytes.len() >= VAULT_MAGIC.len() && &bytes[0..4] == VAULT_MAGIC
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct VaultHeader {
    version: u8,
    kdf_id: u8,
    m_cost_kib: u32,
    t_cost: u32,
    p_cost: u32,
    salt: VaultSalt,
    nonce: VaultNonce,
}

impl VaultHeader {
    fn encode(self) -> [u8; VAULT_HEADER_LEN] {
        let mut h = [0u8; VAULT_HEADER_LEN];
        h[0..4].copy_from_slice(VAULT_MAGIC);
        h[4] = self.version;
        h[5] = self.kdf_id;
        h[6..10].copy_from_slice(&self.m_cost_kib.to_be_bytes());
        h[10..14].copy_from_slice(&self.t_cost.to_be_bytes());
        h[14..18].copy_from_slice(&self.p_cost.to_be_bytes());
        h[18..34].copy_from_slice(self.salt.as_bytes());
        h[34..58].copy_from_slice(self.nonce.as_bytes());
        h
    }

    fn decode(raw: &[u8]) -> Result<Self, CryptoError> {
        if raw.len() < VAULT_HEADER_LEN {
            return Err(CryptoError::InvalidSize);
        }
        if &raw[0..4] != VAULT_MAGIC {
            return Err(CryptoError::InvalidMagic);
        }
        let version = raw[4];
        if version != VAULT_VERSION {
            return Err(CryptoError::UnsupportedVersion(version));
        }
        let kdf_id = raw[5];
        if kdf_id != KDF_ID_ARGON2ID_V19 {
            return Err(CryptoError::UnsupportedKdfParams);
        }
        let m_cost_kib = u32::from_be_bytes([raw[6], raw[7], raw[8], raw[9]]);
        let t_cost = u32::from_be_bytes([raw[10], raw[11], raw[12], raw[13]]);
        let p_cost = u32::from_be_bytes([raw[14], raw[15], raw[16], raw[17]]);

        validate_kdf_params(m_cost_kib, t_cost, p_cost)?;

        let mut salt = [0u8; 16];
        salt.copy_from_slice(&raw[18..34]);
        let mut nonce = [0u8; 24];
        nonce.copy_from_slice(&raw[34..58]);

        Ok(Self {
            version,
            kdf_id,
            m_cost_kib,
            t_cost,
            p_cost,
            salt: VaultSalt::from_header_bytes(salt),
            nonce: VaultNonce::from_header_bytes(nonce),
        })
    }
}

fn validate_kdf_params(m_cost_kib: u32, t_cost: u32, p_cost: u32) -> Result<(), CryptoError> {
    if !(MIN_M_COST_KIB..=MAX_M_COST_KIB).contains(&m_cost_kib)
        || !(MIN_T_COST..=MAX_T_COST).contains(&t_cost)
        || !(MIN_P_COST..=MAX_P_COST).contains(&p_cost)
    {
        return Err(CryptoError::UnsupportedKdfParams);
    }
    Ok(())
}

/// Derives a 256-bit `MasterKey` using Argon2id v0x13 with explicit validated bounds.
pub fn derive_master_key(
    mnemonic: &RecoveryMnemonic,
    salt: &VaultSalt,
    m_cost_kib: u32,
    t_cost: u32,
    p_cost: u32,
) -> Result<MasterKey, CryptoError> {
    validate_kdf_params(m_cost_kib, t_cost, p_cost)?;
    let params = Params::new(m_cost_kib, t_cost, p_cost, Some(32))
        .map_err(|_| CryptoError::UnsupportedKdfParams)?;
    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut out = Zeroizing::new([0u8; 32]);
    let phrase_bytes = Zeroizing::new(mnemonic.expose_str().as_bytes().to_vec());
    argon2
        .hash_password_into(&phrase_bytes, salt.as_bytes(), &mut *out)
        .map_err(|_| CryptoError::CipherFailure)?;
    Ok(MasterKey::from_bytes(*out))
}

fn seal_with_header(
    plaintext: &[u8],
    mnemonic: &RecoveryMnemonic,
    header: VaultHeader,
) -> Result<Vec<u8>, CryptoError> {
    if plaintext.len() > MAX_VAULT_BYTES - MIN_VAULT_BYTES {
        return Err(CryptoError::InvalidSize);
    }
    let master_key = derive_master_key(
        mnemonic,
        &header.salt,
        header.m_cost_kib,
        header.t_cost,
        header.p_cost,
    )?;
    let header_bytes = header.encode();
    let cipher = XChaCha20Poly1305::new(master_key.as_bytes().into());
    let nonce = XNonce::from_slice(header.nonce.as_bytes());
    let ciphertext = cipher
        .encrypt(
            nonce,
            Payload {
                msg: plaintext,
                aad: &header_bytes,
            },
        )
        .map_err(|_| CryptoError::CipherFailure)?;

    let mut out = Vec::with_capacity(VAULT_HEADER_LEN + ciphertext.len());
    out.extend_from_slice(&header_bytes);
    out.extend_from_slice(&ciphertext);
    Ok(out)
}

/// Seals `plaintext` into a `.renewpane` (`RPNV` v1) binary vault using `OsRng` salt & nonce.
pub fn seal_vault(plaintext: &[u8], mnemonic: &RecoveryMnemonic) -> Result<Vec<u8>, CryptoError> {
    let header = VaultHeader {
        version: VAULT_VERSION,
        kdf_id: KDF_ID_ARGON2ID_V19,
        m_cost_kib: DEFAULT_M_COST_KIB,
        t_cost: DEFAULT_T_COST,
        p_cost: DEFAULT_P_COST,
        salt: VaultSalt::generate(),
        nonce: VaultNonce::generate(),
    };
    seal_with_header(plaintext, mnemonic, header)
}

/// Opens and authenticates a `.renewpane` (`RPNV` v1) binary vault.
/// Rejects invalid size, magic, version, and out-of-bounds Argon2id parameters BEFORE deriving a key.
pub fn open_vault(
    bytes: &[u8],
    mnemonic: &RecoveryMnemonic,
) -> Result<Zeroizing<Vec<u8>>, CryptoError> {
    if bytes.len() < MIN_VAULT_BYTES || bytes.len() > MAX_VAULT_BYTES {
        return Err(CryptoError::InvalidSize);
    }
    let header_bytes = &bytes[..VAULT_HEADER_LEN];
    let header = VaultHeader::decode(header_bytes)?;
    let master_key = derive_master_key(
        mnemonic,
        &header.salt,
        header.m_cost_kib,
        header.t_cost,
        header.p_cost,
    )?;
    let cipher = XChaCha20Poly1305::new(master_key.as_bytes().into());
    let nonce = XNonce::from_slice(header.nonce.as_bytes());
    let plaintext = cipher
        .decrypt(
            nonce,
            Payload {
                msg: &bytes[VAULT_HEADER_LEN..],
                aad: header_bytes,
            },
        )
        .map_err(|_| CryptoError::DecryptionFailed)?;
    Ok(Zeroizing::new(plaintext))
}

/// Deterministic test-only vault sealer for golden vector verification.
#[cfg(test)]
pub fn seal_vault_deterministic(
    plaintext: &[u8],
    mnemonic: &RecoveryMnemonic,
    salt: VaultSalt,
    nonce: VaultNonce,
    m_cost_kib: u32,
    t_cost: u32,
    p_cost: u32,
) -> Result<Vec<u8>, CryptoError> {
    let header = VaultHeader {
        version: VAULT_VERSION,
        kdf_id: KDF_ID_ARGON2ID_V19,
        m_cost_kib,
        t_cost,
        p_cost,
        salt,
        nonce,
    };
    seal_with_header(plaintext, mnemonic, header)
}

/// Renders a crisp monochrome SVG QR code directly in Rust with zero image/PNG deps.
pub fn generate_qr_svg(uri: &str) -> Result<String, CryptoError> {
    let code = QrCode::new(uri.as_bytes()).map_err(|_| CryptoError::CipherFailure)?;
    Ok(code
        .render::<svg::Color>()
        .min_dimensions(240, 240)
        .dark_color(svg::Color("#141312"))
        .light_color(svg::Color("#F3F1EC"))
        .build())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crypto::mnemonic::parse_recovery_mnemonic;

    pub const GOLDEN_MNEMONIC: &str = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon art";
    pub const GOLDEN_PLAINTEXT: &[u8] = br#"{"schemaVersion":3,"app":"renewpane"}"#;
    pub const GOLDEN_EXPECTED_HEADER_HEX: &str =
        "52504e56010100008000000000030000000111111111111111111111111111111111222222222222222222222222222222222222222222222222";
    // Locked on first passing run — asserted bit-exact on Windows & Android!
    pub const GOLDEN_CIPHERTEXT_TAG_HEX: &str =
        "a2e076b65903ec8bd4d56c30c29f8453b408d30b0defe0100252baf870bdb34a60871afdeebdb7ffe31ec6902ba34a0823f11e4733";

    fn to_hex(bytes: &[u8]) -> String {
        let mut s = String::with_capacity(bytes.len() * 2);
        for b in bytes {
            use std::fmt::Write;
            let _ = write!(&mut s, "{b:02x}");
        }
        s
    }

    #[test]
    fn deterministic_golden_vector_matches_bit_exact() {
        let mnemonic = parse_recovery_mnemonic(GOLDEN_MNEMONIC).unwrap();
        let salt = VaultSalt::from_bytes_for_test([0x11u8; 16]);
        let nonce = VaultNonce::from_bytes_for_test([0x22u8; 24]);
        let sealed = seal_vault_deterministic(
            GOLDEN_PLAINTEXT,
            &mnemonic,
            salt,
            nonce,
            DEFAULT_M_COST_KIB,
            DEFAULT_T_COST,
            DEFAULT_P_COST,
        )
        .unwrap();

        assert_eq!(
            sealed.len(),
            VAULT_HEADER_LEN + GOLDEN_PLAINTEXT.len() + VAULT_TAG_LEN
        );
        assert_eq!(
            to_hex(&sealed[..VAULT_HEADER_LEN]),
            GOLDEN_EXPECTED_HEADER_HEX
        );

        let ct_hex = to_hex(&sealed[VAULT_HEADER_LEN..]);
        if GOLDEN_CIPHERTEXT_TAG_HEX == "TBD" {
            panic!("CAPTURE_GOLDEN_CT_HEX={ct_hex}");
        }
        assert_eq!(ct_hex, GOLDEN_CIPHERTEXT_TAG_HEX);

        let opened = open_vault(&sealed, &mnemonic).unwrap();
        assert_eq!(opened.as_slice(), GOLDEN_PLAINTEXT);
    }
}
