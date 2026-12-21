use renewpane_core::crypto::{
    derive_master_key, generate_qr_svg, generate_recovery_mnemonic, is_rpnv_vault, open_vault,
    parse_recovery_mnemonic, seal_vault, verification_challenge_indices, verify_recovery_words,
    CryptoError, VaultSalt, DEFAULT_M_COST_KIB, DEFAULT_P_COST, DEFAULT_T_COST, MAX_VAULT_BYTES,
    MIN_VAULT_BYTES, VAULT_HEADER_LEN,
};
use renewpane_core::domain::ids::{
    HexColor, IsoCurrencyCode, IsoDate, IsoTimestamp, MinorUnitAmount, SubscriptionId,
};
use renewpane_core::domain::settings::{LegacyThemeWire, UserSettings};
use renewpane_core::domain::subscription::{
    BillingCycle, ServiceCategory, Subscription, SubscriptionStatus,
};
use renewpane_core::export::backup_json::export_backup_json;
use renewpane_core::storage::sqlite_repo::SqliteRepo;
use renewpane_core::sync::merge::merge_vault_snapshots;
use renewpane_core::sync::payload::{
    build_vault_payload_from_repo, open_vault_payload, parse_auto_import, seal_vault_payload,
    VaultImportFormat,
};

const TEST_MNEMONIC_A: &str = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon art";
// Valid BIP-39 24-word phrase (all "zoo" except checksum word "wrong")
const TEST_MNEMONIC_B: &str = "zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo vote";

fn make_sample_sub(name: &str, amount: i64, now: IsoTimestamp) -> Subscription {
    Subscription {
        id: SubscriptionId::new_v4(),
        name: name.to_string(),
        service_slug: None,
        category: ServiceCategory::Streaming,
        amount_minor: MinorUnitAmount::new(amount).unwrap(),
        currency_code: IsoCurrencyCode::parse("USD").unwrap(),
        cycle: BillingCycle::Monthly {
            day_of_month: 15,
            anchor_date: IsoDate::parse("2026-12-15").unwrap(),
        },
        status: SubscriptionStatus::Active,
        cancel_url: None,
        cancel_steps_hint: None,
        notes: "note".to_string(),
        brand_color: HexColor::parse("#E50914").unwrap(),
        created_at: now,
        updated_at: now,
        deleted_at: None,
    }
}

#[test]
fn mnemonic_generation_normalization_challenge_and_redaction() {
    let m = generate_recovery_mnemonic().unwrap();
    let words = m.expose_words();
    assert_eq!(words.len(), 24);

    // Uppercase + extra whitespace normalizes identically
    let messy = format!("  {}  ", words.join("   ").to_ascii_uppercase());
    let parsed = parse_recovery_mnemonic(&messy).unwrap();
    assert_eq!(m, parsed);

    // Redacted Debug must NEVER contain any mnemonic word
    let dbg = format!("{m:?}");
    assert_eq!(dbg, "RecoveryMnemonic([REDACTED])");
    for w in &words {
        assert!(!dbg.contains(w));
    }

    // Derived MasterKey Debug must NEVER contain hex key bytes
    let salt = VaultSalt::generate();
    let mk = derive_master_key(
        &m,
        &salt,
        DEFAULT_M_COST_KIB,
        DEFAULT_T_COST,
        DEFAULT_P_COST,
    )
    .unwrap();
    let mk_dbg = format!("{mk:?}");
    assert_eq!(mk_dbg, "MasterKey([REDACTED])");
    let first_hex = format!("{:02x}{:02x}", mk.as_bytes()[0], mk.as_bytes()[1]);
    assert!(!mk_dbg.to_ascii_lowercase().contains(&first_hex));

    // Challenge indices are 3 distinct sorted 1-based positions
    let idx = verification_challenge_indices(&m);
    assert!(idx[0] >= 1 && idx[0] < idx[1] && idx[1] < idx[2] && idx[2] <= 24);

    // Matching words pass (case-insensitive with whitespace)
    let checks = [
        (idx[0], words[idx[0] - 1]),
        (idx[1], words[idx[1] - 1]),
        (idx[2], words[idx[2] - 1]),
    ];
    assert!(verify_recovery_words(&m, &checks).is_ok());

    // Wrong word fails with VerificationMismatch
    let mut bad_checks = checks;
    bad_checks[1].1 = "notright";
    assert_eq!(
        verify_recovery_words(&m, &bad_checks),
        Err(CryptoError::VerificationMismatch)
    );

    // Duplicate index fails
    let dup_checks = [checks[0], checks[0], checks[2]];
    assert_eq!(
        verify_recovery_words(&m, &dup_checks),
        Err(CryptoError::VerificationMismatch)
    );

    // Bad word count / invalid word fails
    assert_eq!(
        parse_recovery_mnemonic("abandon abandon"),
        Err(CryptoError::InvalidMnemonic)
    );
    assert_eq!(
        parse_recovery_mnemonic(&TEST_MNEMONIC_A.replace("art", "zebra")),
        Err(CryptoError::InvalidMnemonic)
    );
}

#[test]
fn adversarial_bitflips_wrong_key_bounds_and_dos_mcost_rejected() {
    let m_a = parse_recovery_mnemonic(TEST_MNEMONIC_A).unwrap();
    let m_b = parse_recovery_mnemonic(TEST_MNEMONIC_B).unwrap();
    let plaintext = br#"{"schemaVersion":3,"app":"renewpane","secret":"rent"}"#;

    let sealed = seal_vault(plaintext, &m_a).unwrap();
    assert!(is_rpnv_vault(&sealed));
    assert_eq!(&sealed[..4], b"RPNV");
    assert_eq!(sealed[4], 1);
    assert_eq!(sealed[5], 1);
    assert_eq!(sealed.len(), VAULT_HEADER_LEN + plaintext.len() + 16);

    // Valid round-trip
    let opened = open_vault(&sealed, &m_a).unwrap();
    assert_eq!(opened.as_slice(), plaintext);

    // Bitflips on magic, version, kdf_id, m_cost (AAD), salt, nonce, ciphertext, and tag
    let tamper_positions = [0usize, 4, 5, 9, 20, 40, 60, sealed.len() - 1];
    for pos in tamper_positions {
        let mut tampered = sealed.clone();
        tampered[pos] ^= 0x01;
        assert!(
            open_vault(&tampered, &m_a).is_err(),
            "bitflip at byte {pos} MUST fail closed"
        );
    }

    // Wrong valid BIP-39 mnemonic -> DecryptionFailed
    assert_eq!(
        open_vault(&sealed, &m_b),
        Err(CryptoError::DecryptionFailed)
    );

    // Truncated payload (73 bytes < 74 minimum) -> InvalidSize
    let truncated = vec![0u8; MIN_VAULT_BYTES - 1];
    assert_eq!(open_vault(&truncated, &m_a), Err(CryptoError::InvalidSize));

    // Oversized payload (> 10 MiB) -> InvalidSize before allocating/deriving
    let oversized = vec![0u8; MAX_VAULT_BYTES + 1];
    assert_eq!(open_vault(&oversized, &m_a), Err(CryptoError::InvalidSize));

    // Malicious m_cost = 1_048_576 KiB (1 GiB OOM DoS) -> UnsupportedKdfParams immediately
    let mut dos = sealed.clone();
    dos[6..10].copy_from_slice(&1_048_576_u32.to_be_bytes());
    let start = std::time::Instant::now();
    assert_eq!(
        open_vault(&dos, &m_a),
        Err(CryptoError::UnsupportedKdfParams)
    );
    assert!(
        start.elapsed().as_millis() < 50,
        "DoS m_cost must be rejected before Argon2id runs"
    );

    // Unsupported version -> UnsupportedVersion
    let mut bad_ver = sealed.clone();
    bad_ver[4] = 99;
    assert_eq!(
        open_vault(&bad_ver, &m_a),
        Err(CryptoError::UnsupportedVersion(99))
    );
}

#[test]
fn vault_auto_import_handles_rpnv_v1_and_legacy_v13_plain_json_with_bom() {
    let now = IsoTimestamp::parse("2026-12-21T10:00:00.000Z").unwrap();
    let repo = SqliteRepo::open_in_memory().unwrap();
    let settings = UserSettings::default_new(now);
    repo.save_user_settings(&settings).unwrap();

    let sub = make_sample_sub("Netflix", 1599, now);
    repo.upsert_subscription(&sub).unwrap();

    // 1. Encrypted RPNV v1 round-trip
    let mnemonic = parse_recovery_mnemonic(TEST_MNEMONIC_A).unwrap();
    let payload = build_vault_payload_from_repo(&repo, &settings, now).unwrap();
    let sealed = seal_vault_payload(&payload, &mnemonic).unwrap();
    let opened = open_vault_payload(&sealed, &mnemonic).unwrap();
    assert_eq!(opened.subscriptions.len(), 1);
    assert_eq!(opened.subscriptions[0].subscription.name, "Netflix");

    let (fmt, auto_rpnv) = parse_auto_import(&sealed, Some(&mnemonic), &settings).unwrap();
    assert_eq!(fmt, VaultImportFormat::RpnvV1);
    assert_eq!(auto_rpnv.subscriptions.len(), 1);

    // 2. Legacy v1.3 plain JSON with UTF-8 BOM imports cleanly without mnemonic
    let mut legacy_settings = settings.synced.clone();
    legacy_settings.theme = LegacyThemeWire::Paper;
    let plain_json = export_backup_json(&legacy_settings, &[sub], now).unwrap();
    let mut with_bom = vec![0xEF, 0xBB, 0xBF];
    with_bom.extend_from_slice(plain_json.as_bytes());

    let (fmt2, auto_json) = parse_auto_import(&with_bom, None, &settings).unwrap();
    assert_eq!(fmt2, VaultImportFormat::JsonV2);
    assert_eq!(auto_json.subscriptions.len(), 1);
    assert_eq!(
        auto_json.subscriptions[0].updated_at_ms,
        now.as_utc().timestamp_millis()
    );

    // Merge into empty local DB preserves imported bill
    let empty_repo = SqliteRepo::open_in_memory().unwrap();
    let empty_local = build_vault_payload_from_repo(&empty_repo, &settings, now).unwrap();
    let outcome = merge_vault_snapshots(&empty_local, &auto_json);
    assert_eq!(outcome.added, 1);
    assert_eq!(outcome.merged_subscriptions.len(), 1);

    // QR SVG renders valid inline SVG markup
    let svg = generate_qr_svg("renewpane-sync://v1?h=10.0.0.5&p=54321&k=abc&t=def").unwrap();
    assert!(svg.contains("<svg") && svg.contains("</svg>"));
}

#[test]
fn committed_golden_vault_hex_opens_bit_exact() {
    const GOLDEN_FULL_HEX: &str = concat!(
        "52504e560101000080000000000300000001",
        "11111111111111111111111111111111",
        "222222222222222222222222222222222222222222222222",
        "a2e076b65903ec8bd4d56c30c29f8453b408d30b0defe0100252baf870bdb34a60871afdeebdb7ffe31ec6902ba34a0823f11e4733"
    );
    let mut bytes = Vec::with_capacity(GOLDEN_FULL_HEX.len() / 2);
    let raw = GOLDEN_FULL_HEX.as_bytes();
    for i in (0..raw.len()).step_by(2) {
        let hi = (raw[i] as char).to_digit(16).unwrap() as u8;
        let lo = (raw[i + 1] as char).to_digit(16).unwrap() as u8;
        bytes.push((hi << 4) | lo);
    }
    let mnemonic = parse_recovery_mnemonic(TEST_MNEMONIC_A).unwrap();
    let opened = open_vault(&bytes, &mnemonic).unwrap();
    assert_eq!(
        opened.as_slice(),
        br#"{"schemaVersion":3,"app":"renewpane"}"#
    );
}
