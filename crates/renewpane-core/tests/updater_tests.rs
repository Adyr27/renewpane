use std::fs;
use std::path::PathBuf;

use renewpane_core::net::guard::{
    validate_allowlisted_https_url, NetworkError, NetworkGuard, GITHUB_ALLOWLIST_HOSTS,
};
use renewpane_core::net::sha256::Sha256;
use renewpane_core::net::updater::{
    check_for_update, download_and_verify_update, parse_latest_redirect_location, parse_sha256sums,
    verify_and_write_chunks, SemVer, Sha256Digest, UpdateCheckOutcome, UpdateError, UpdateManifest,
    EXPECTED_BINARY_ASSET_NAME,
};

fn to_hex(bytes: &[u8; 32]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn temp_test_path(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "renewpane_updater_test_{}_{}",
        uuid::Uuid::new_v4(),
        name
    ))
}

#[test]
fn sha256_matches_all_nist_fips_180_4_test_vectors() {
    // 1. Empty string
    assert_eq!(
        to_hex(&Sha256::digest(b"")),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );

    // 2. "abc"
    assert_eq!(
        to_hex(&Sha256::digest(b"abc")),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );

    // 3. Multi-block 56-byte NIST vector
    let v3 = b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq";
    assert_eq!(
        to_hex(&Sha256::digest(v3)),
        "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
    );

    // 4. 1,000,000 repetitions of 'a'
    let million_a = vec![b'a'; 1_000_000];
    assert_eq!(
        to_hex(&Sha256::digest(&million_a)),
        "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
    );
}

#[test]
fn sha256_streaming_chunks_match_one_shot_digest() {
    let payload =
        b"Renewpane streaming PE verification payload across arbitrary chunk sizes 1234567890!";
    let expected = Sha256::digest(payload);

    for chunk_size in [1usize, 3, 7, 16, 63, 64, 65] {
        let mut hasher = Sha256::new();
        for chunk in payload.chunks(chunk_size) {
            hasher.update(chunk);
        }
        assert_eq!(
            hasher.finalize(),
            expected,
            "mismatch for chunk_size={chunk_size}"
        );
    }
}

#[test]
fn semver_parse_and_ordering_rejects_prerelease_and_malformed() {
    let v100 = SemVer::parse_stable("1.0.0").unwrap();
    let v110 = SemVer::parse_stable("v1.1.0").unwrap();
    let v1100 = SemVer::parse_stable("v1.10.0").unwrap();

    assert!(v100 < v110);
    assert!(v110 < v1100);
    assert_eq!(SemVer::parse_stable("V1.1.0").unwrap(), v110);

    for bad in [
        "",
        "1.0",
        "1.0.0.1",
        "v1.2.0-beta.1",
        "1.2.0-rc1",
        "1.2.0+build123",
        "v1.x.0",
        "01.2.3",
    ] {
        assert!(
            SemVer::parse_stable(bad).is_err(),
            "expected error for {bad:?}"
        );
    }
}

#[test]
fn url_allowlist_blocks_http_userinfo_and_lookalike_domains() {
    for good in [
        "https://github.com/Adyr27/renewpane/releases/latest",
        "https://api.github.com/repos/Adyr27/renewpane/releases/latest",
        "https://raw.githubusercontent.com/Adyr27/renewpane/main/crates/renewpane-core/src/catalog/catalog.json",
        "https://objects.githubusercontent.com/github-production-release-asset-123/Renewpane.exe",
        "https://release-assets.githubusercontent.com/github-production-release-asset-123/Renewpane.exe",
    ] {
        assert!(
            validate_allowlisted_https_url(good, GITHUB_ALLOWLIST_HOSTS).is_ok(),
            "expected allowlisted URL: {good}"
        );
    }

    let userinfo_url = format!("https://{}@github.com/Adyr27/renewpane", "alice");
    let userpass_url = format!(
        "https://{}:{}@github.com/Adyr27/renewpane",
        "alice", "secret"
    );
    for bad in [
        "",
        "http://github.com/Adyr27/renewpane",
        "https://github.com.evil.com/Adyr27/renewpane",
        "https://evilgithub.com/Adyr27/renewpane",
        userinfo_url.as_str(),
        userpass_url.as_str(),
        "https://127.0.0.1/Renewpane.exe",
        "https://localhost/Renewpane.exe",
        "file:///C:/Renewpane.exe",
        "javascript:alert(1)",
        "https://github.com/Adyr27\n/renewpane",
    ] {
        assert!(
            matches!(
                validate_allowlisted_https_url(bad, GITHUB_ALLOWLIST_HOSTS),
                Err(NetworkError::DisallowedUrl(_))
            ),
            "expected DisallowedUrl for {bad:?}"
        );
    }
}

#[test]
fn latest_redirect_location_parser_discovers_tag_and_blocks_downgrades_or_spoofs() {
    let current = SemVer::parse_stable("1.0.0").unwrap();

    // Newer version absolute URL
    let out = parse_latest_redirect_location(
        "https://github.com/Adyr27/renewpane/releases/tag/v1.1.0",
        current,
    )
    .unwrap();
    match out {
        UpdateCheckOutcome::UpdateAvailable(m) => {
            assert_eq!(m.version, SemVer::parse_stable("1.1.0").unwrap());
            assert_eq!(m.tag_name, "v1.1.0");
            assert_eq!(
                m.binary_download_url,
                "https://github.com/Adyr27/renewpane/releases/download/v1.1.0/Renewpane.exe"
            );
            assert_eq!(
                m.checksums_download_url,
                "https://github.com/Adyr27/renewpane/releases/download/v1.1.0/SHA256SUMS.txt"
            );
        }
        other => panic!("expected UpdateAvailable, got {other:?}"),
    }

    // Relative location works too
    let out_rel =
        parse_latest_redirect_location("/Adyr27/renewpane/releases/tag/v1.10.0", current).unwrap();
    assert!(
        matches!(out_rel, UpdateCheckOutcome::UpdateAvailable(m) if m.version == SemVer::parse_stable("1.10.0").unwrap())
    );

    // Same or older version -> UpToDate (downgrade protection)
    let v110 = SemVer::parse_stable("1.1.0").unwrap();
    assert_eq!(
        parse_latest_redirect_location(
            "https://github.com/Adyr27/renewpane/releases/tag/v1.1.0",
            v110
        )
        .unwrap(),
        UpdateCheckOutcome::UpToDate {
            current: v110,
            latest: v110,
        }
    );
    assert_eq!(
        parse_latest_redirect_location(
            "https://github.com/Adyr27/renewpane/releases/tag/v1.0.0",
            v110
        )
        .unwrap(),
        UpdateCheckOutcome::UpToDate {
            current: v110,
            latest: current,
        }
    );

    // Reject evil host, wrong repo, prerelease, traversal
    for bad_loc in [
        "https://evil.example.com/Adyr27/renewpane/releases/tag/v1.2.0",
        "http://github.com/Adyr27/renewpane/releases/tag/v1.2.0",
        "https://github.com/OtherUser/renewpane/releases/tag/v1.2.0",
        "https://github.com/Adyr27/renewpane/releases/tag/v1.2.0-rc1",
        "https://github.com/Adyr27/renewpane/releases/tag/v1.2.0/../evil",
        "https://github.com/Adyr27/renewpane/releases",
    ] {
        assert!(
            parse_latest_redirect_location(bad_loc, current).is_err(),
            "expected error for redirect location {bad_loc:?}"
        );
    }
}

#[test]
fn sha256sums_parser_handles_bom_crlf_star_and_rejects_traversal_or_conflicts() {
    let hash_hex = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    let upper_hex = hash_hex.to_ascii_uppercase();

    // Standard GNU two-space + CRLF + BOM + comments
    let text1 = format!("\u{FEFF}# Release checksums\r\n{upper_hex}  renewpane.exe\r\n");
    let d1 = parse_sha256sums(&text1, EXPECTED_BINARY_ASSET_NAME).unwrap();
    assert_eq!(d1.to_lower_hex(), hash_hex);

    // Binary '*' prefix + './' prefix
    let text2 = format!("{hash_hex} *./Renewpane.exe\n");
    let d2 = parse_sha256sums(&text2, EXPECTED_BINARY_ASSET_NAME).unwrap();
    assert!(d1.ct_eq(&d2));

    // Rejects missing target, truncated hash, traversal, conflicting duplicates
    assert!(matches!(
        parse_sha256sums(
            &format!("{hash_hex}  OtherFile.exe\n"),
            EXPECTED_BINARY_ASSET_NAME
        ),
        Err(UpdateError::InvalidChecksums { .. })
    ));
    assert!(matches!(
        parse_sha256sums("deadbeef  Renewpane.exe\n", EXPECTED_BINARY_ASSET_NAME),
        Err(UpdateError::InvalidChecksums { .. })
    ));
    assert!(matches!(
        parse_sha256sums(
            &format!("{hash_hex}  ../Renewpane.exe\n"),
            EXPECTED_BINARY_ASSET_NAME
        ),
        Err(UpdateError::InvalidChecksums { .. })
    ));
    let other_hex = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
    assert!(matches!(
        parse_sha256sums(
            &format!("{hash_hex}  Renewpane.exe\n{other_hex}  Renewpane.exe\n"),
            EXPECTED_BINARY_ASSET_NAME
        ),
        Err(UpdateError::InvalidChecksums { .. })
    ));
}

#[test]
fn sha256_streaming_verification_pass_and_mismatch_deletes_tmp() {
    let pe_bytes = b"MZ\x90\x00\x03\x00\x00\x00FakePortableExecutablePayload";
    let expected = Sha256Digest::from_bytes(Sha256::digest(pe_bytes));

    let ok_path = temp_test_path("ok.tmp");
    let chunks_ok = vec![&pe_bytes[..1], &pe_bytes[1..5], &pe_bytes[5..]];
    let res = verify_and_write_chunks(
        chunks_ok.into_iter().map(Ok::<_, UpdateError>),
        &expected,
        &ok_path,
        1024,
    );
    assert_eq!(res.unwrap(), expected);
    assert!(ok_path.exists());
    let _ = fs::remove_file(&ok_path);

    // Mismatch deletes tmp file!
    let bad_expected =
        Sha256Digest::parse_hex("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855")
            .unwrap();
    let bad_path = temp_test_path("bad.tmp");
    let err = verify_and_write_chunks(
        std::iter::once(Ok::<_, UpdateError>(pe_bytes.as_slice())),
        &bad_expected,
        &bad_path,
        1024,
    )
    .unwrap_err();
    assert!(matches!(err, UpdateError::ChecksumMismatch { .. }));
    assert!(!bad_path.exists(), "mismatched .tmp file must be deleted");

    // Non-PE header (missing "MZ") fails and deletes tmp file!
    let non_pe = b"#!/bin/sh\necho pwned\n";
    let non_pe_digest = Sha256Digest::from_bytes(Sha256::digest(non_pe));
    let non_pe_path = temp_test_path("nonpe.tmp");
    let err_pe = verify_and_write_chunks(
        std::iter::once(Ok::<_, UpdateError>(non_pe.as_slice())),
        &non_pe_digest,
        &non_pe_path,
        1024,
    )
    .unwrap_err();
    assert!(matches!(err_pe, UpdateError::InvalidExecutableHeader));
    assert!(!non_pe_path.exists());

    // Size cap exceeded fails and deletes tmp file!
    let cap_path = temp_test_path("cap.tmp");
    let err_cap = verify_and_write_chunks(
        std::iter::once(Ok::<_, UpdateError>(pe_bytes.as_slice())),
        &expected,
        &cap_path,
        10,
    )
    .unwrap_err();
    assert!(matches!(err_cap, UpdateError::BinaryTooLarge { .. }));
    assert!(!cap_path.exists());
}

#[test]
fn updater_strict_offline_blocks_check_and_download() {
    let guard = NetworkGuard::new().unwrap();
    let current = SemVer::parse_stable("1.0.0").unwrap();

    // Verify NetworkGuard::checked_github_client / checked_github_no_redirect_client blocks synchronously,
    // AND let's check how async functions can be polled without adding tokio to renewpane-core!
    assert!(matches!(
        guard.checked_github_client(true),
        Err(NetworkError::OfflineModeBlocked)
    ));
    assert!(matches!(
        guard.checked_github_no_redirect_client(true),
        Err(NetworkError::OfflineModeBlocked)
    ));

    // Poll check_for_update and download_and_verify_update once with a noop waker (both fail immediately at Strict Offline check before any socket/await!)
    let check_res = poll_immediate(check_for_update(&guard, true, current));
    assert!(matches!(check_res, Err(UpdateError::OfflineBlocked)));

    let manifest = UpdateManifest {
        version: SemVer::parse_stable("1.1.0").unwrap(),
        tag_name: "v1.1.0".to_string(),
        release_page_url: "https://github.com/Adyr27/renewpane/releases/tag/v1.1.0".to_string(),
        binary_download_url:
            "https://github.com/Adyr27/renewpane/releases/download/v1.1.0/Renewpane.exe".to_string(),
        binary_size_bytes: None,
        checksums_download_url:
            "https://github.com/Adyr27/renewpane/releases/download/v1.1.0/SHA256SUMS.txt"
                .to_string(),
        release_notes: String::new(),
    };
    let tmp = temp_test_path("offline.tmp");
    let dl_res = poll_immediate(download_and_verify_update(&guard, true, &manifest, &tmp));
    assert!(matches!(dl_res, Err(UpdateError::OfflineBlocked)));
    assert!(!tmp.exists());
}

fn poll_immediate<F: std::future::Future>(fut: F) -> F::Output {
    use std::pin::pin;
    use std::task::{Context, Poll, Waker};

    let waker = Waker::noop();
    let mut cx = Context::from_waker(waker);
    let mut pinned = pin!(fut);
    match pinned.as_mut().poll(&mut cx) {
        Poll::Ready(val) => val,
        Poll::Pending => panic!("expected immediate Ready result when offline"),
    }
}
