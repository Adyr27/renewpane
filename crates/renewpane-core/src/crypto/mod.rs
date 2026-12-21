pub mod mnemonic;
pub mod types;
pub mod vault;

pub use mnemonic::{
    generate_recovery_mnemonic, parse_recovery_mnemonic, verification_challenge_indices,
    verify_recovery_words, MNEMONIC_WORD_COUNT,
};
pub use types::{
    CryptoError, MasterKey, RecoveryMnemonic, SessionKey, SessionToken, VaultNonce, VaultSalt,
};
pub use vault::{
    derive_master_key, generate_qr_svg, is_rpnv_vault, open_vault, seal_vault, DEFAULT_M_COST_KIB,
    DEFAULT_P_COST, DEFAULT_T_COST, KDF_ID_ARGON2ID_V19, MAX_M_COST_KIB, MAX_P_COST, MAX_T_COST,
    MAX_VAULT_BYTES, MIN_M_COST_KIB, MIN_P_COST, MIN_T_COST, MIN_VAULT_BYTES, VAULT_HEADER_LEN,
    VAULT_MAGIC, VAULT_TAG_LEN, VAULT_VERSION,
};
