use std::fmt;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::Path;

use reqwest::StatusCode;
use thiserror::Error;

use super::guard::{
    validate_allowlisted_https_url, NetworkError, NetworkGuard, GITHUB_ALLOWLIST_HOSTS,
};
use super::sha256::Sha256;

pub const GITHUB_REPO_BASE: &str = "https://github.com/Adyr27/renewpane";
pub const GITHUB_LATEST_RELEASE_URL: &str = "https://github.com/Adyr27/renewpane/releases/latest";
pub const EXPECTED_BINARY_ASSET_NAME: &str = "Renewpane.exe";
pub const EXPECTED_CHECKSUMS_ASSET_NAME: &str = "SHA256SUMS.txt";
pub const MAX_CHECKSUMS_BYTES: usize = 64 * 1024;
pub const MAX_UPDATE_EXE_BYTES: u64 = 100 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SemVer {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

impl SemVer {
    /// Parses `"1.1.0"` or `"v1.1.0"`. Rejects pre-release/build suffixes and leading-zero segments.
    pub fn parse_stable(raw: &str) -> Result<Self, UpdateError> {
        let trimmed = raw.trim();
        let stripped = trimmed
            .strip_prefix('v')
            .or_else(|| trimmed.strip_prefix('V'))
            .unwrap_or(trimmed);

        let mut parts = stripped.split('.');
        let (Some(maj_s), Some(min_s), Some(pat_s), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return Err(UpdateError::InvalidRelease(format!(
                "invalid version tag: {raw}"
            )));
        };

        let parse_seg = |seg: &str| -> Result<u32, UpdateError> {
            if seg.is_empty() || !seg.bytes().all(|b| b.is_ascii_digit()) {
                return Err(UpdateError::InvalidRelease(format!(
                    "invalid version segment: {raw}"
                )));
            }
            if seg.len() > 1 && seg.starts_with('0') {
                return Err(UpdateError::InvalidRelease(format!(
                    "leading zero in version segment: {raw}"
                )));
            }
            seg.parse::<u32>()
                .map_err(|_| UpdateError::InvalidRelease(format!("version overflow: {raw}")))
        };

        Ok(Self {
            major: parse_seg(maj_s)?,
            minor: parse_seg(min_s)?,
            patch: parse_seg(pat_s)?,
        })
    }
}

impl fmt::Display for SemVer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// Semantic newtype preventing raw byte/string confusion on SHA-256 digests.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sha256Digest([u8; 32]);

impl Sha256Digest {
    pub fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    pub fn parse_hex(raw: &str) -> Result<Self, UpdateError> {
        let trimmed = raw.trim();
        if trimmed.len() != 64 || !trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(UpdateError::InvalidChecksums {
                asset: EXPECTED_BINARY_ASSET_NAME,
            });
        }
        let mut out = [0u8; 32];
        for (i, slot) in out.iter_mut().enumerate() {
            let pair = &trimmed[i * 2..i * 2 + 2];
            *slot = u8::from_str_radix(pair, 16).map_err(|_| UpdateError::InvalidChecksums {
                asset: EXPECTED_BINARY_ASSET_NAME,
            })?;
        }
        Ok(Self(out))
    }

    pub fn to_lower_hex(&self) -> String {
        let mut s = String::with_capacity(64);
        for byte in self.0 {
            use std::fmt::Write as _;
            let _ = write!(s, "{byte:02x}");
        }
        s
    }

    /// Constant-time 32-byte digest comparison.
    pub fn ct_eq(&self, other: &Self) -> bool {
        let mut diff = 0u8;
        for (a, b) in self.0.iter().zip(other.0.iter()) {
            diff |= a ^ b;
        }
        diff == 0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateManifest {
    pub version: SemVer,
    pub tag_name: String,
    pub release_page_url: String,
    pub binary_download_url: String,
    pub binary_size_bytes: Option<u64>,
    pub checksums_download_url: String,
    pub release_notes: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateCheckOutcome {
    UpToDate { current: SemVer, latest: SemVer },
    UpdateAvailable(UpdateManifest),
}

#[derive(Debug, Error)]
pub enum UpdateError {
    #[error("update blocked because Strict Offline Mode is enabled")]
    OfflineBlocked,
    #[error("network error: {0}")]
    Network(#[from] NetworkError),
    #[error("invalid GitHub release metadata: {0}")]
    InvalidRelease(String),
    #[error("missing required release asset: {0}")]
    MissingAsset(&'static str),
    #[error("invalid or missing SHA-256 entry for {asset}")]
    InvalidChecksums { asset: &'static str },
    #[error("download size {actual} exceeds maximum allowed {max} bytes")]
    BinaryTooLarge { actual: u64, max: u64 },
    #[error("downloaded file is not a valid Windows PE executable")]
    InvalidExecutableHeader,
    #[error("SHA-256 verification failed (expected {expected}, got {actual})")]
    ChecksumMismatch { expected: String, actual: String },
    #[error("filesystem error: {0}")]
    Io(#[from] std::io::Error),
}

/// Parses the `Location` header returned by `https://github.com/Adyr27/renewpane/releases/latest`
/// (e.g. `https://github.com/Adyr27/renewpane/releases/tag/v1.2.0` or `/Adyr27/renewpane/releases/tag/v1.2.0`).
/// Enforces GitHub host allowlist, stable SemVer tag, and downgrade protection.
pub fn parse_latest_redirect_location(
    location: &str,
    current: SemVer,
) -> Result<UpdateCheckOutcome, UpdateError> {
    let trimmed = location.trim();
    if trimmed.is_empty() || trimmed.chars().any(|c| c.is_control()) {
        return Err(UpdateError::InvalidRelease(
            "empty or control-char Location header".to_string(),
        ));
    }

    let path = if trimmed.starts_with('/') && !trimmed.starts_with("//") {
        let full = format!("https://github.com{trimmed}");
        let url = validate_allowlisted_https_url(&full, &["github.com"])?;
        url.path().to_string()
    } else {
        let url = validate_allowlisted_https_url(trimmed, &["github.com"])?;
        url.path().to_string()
    };

    const EXPECTED_PREFIX: &str = "/Adyr27/renewpane/releases/tag/";
    let tag = path.strip_prefix(EXPECTED_PREFIX).ok_or_else(|| {
        UpdateError::InvalidRelease(format!("unexpected release redirect path: {path}"))
    })?;

    if tag.is_empty() || tag.contains('/') || tag.contains("..") {
        return Err(UpdateError::InvalidRelease(format!(
            "invalid release tag in redirect: {tag}"
        )));
    }

    let remote = SemVer::parse_stable(tag)?;
    if remote <= current {
        return Ok(UpdateCheckOutcome::UpToDate {
            current,
            latest: remote,
        });
    }

    let release_page_url = format!("{GITHUB_REPO_BASE}/releases/tag/{tag}");
    let binary_download_url =
        format!("{GITHUB_REPO_BASE}/releases/download/{tag}/{EXPECTED_BINARY_ASSET_NAME}");
    let checksums_download_url =
        format!("{GITHUB_REPO_BASE}/releases/download/{tag}/{EXPECTED_CHECKSUMS_ASSET_NAME}");

    validate_allowlisted_https_url(&release_page_url, GITHUB_ALLOWLIST_HOSTS)?;
    validate_allowlisted_https_url(&binary_download_url, GITHUB_ALLOWLIST_HOSTS)?;
    validate_allowlisted_https_url(&checksums_download_url, GITHUB_ALLOWLIST_HOSTS)?;

    Ok(UpdateCheckOutcome::UpdateAvailable(UpdateManifest {
        version: remote,
        tag_name: tag.to_string(),
        release_page_url,
        binary_download_url,
        binary_size_bytes: None,
        checksums_download_url,
        release_notes: String::new(),
    }))
}

pub fn parse_sha256sums(
    raw_text: &str,
    target_filename: &str,
) -> Result<Sha256Digest, UpdateError> {
    let cleaned = raw_text.strip_prefix('\u{FEFF}').unwrap_or(raw_text);
    let mut found: Option<Sha256Digest> = None;

    for raw_line in cleaned.lines() {
        let line = raw_line.trim_end_matches('\r').trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.split_whitespace();
        let Some(hash_tok) = parts.next() else {
            continue;
        };
        let Some(file_tok_raw) = parts.next() else {
            continue;
        };
        if parts.next().is_some() {
            continue;
        }

        let file_tok = file_tok_raw.strip_prefix('*').unwrap_or(file_tok_raw);
        let file_tok = file_tok.strip_prefix("./").unwrap_or(file_tok);

        if file_tok.contains('/') || file_tok.contains('\\') || file_tok.contains("..") {
            return Err(UpdateError::InvalidChecksums {
                asset: EXPECTED_BINARY_ASSET_NAME,
            });
        }

        if !file_tok.eq_ignore_ascii_case(target_filename) {
            continue;
        }

        let digest = Sha256Digest::parse_hex(hash_tok)?;
        if let Some(prev) = found {
            if !prev.ct_eq(&digest) {
                return Err(UpdateError::InvalidChecksums {
                    asset: EXPECTED_BINARY_ASSET_NAME,
                });
            }
        } else {
            found = Some(digest);
        }
    }

    found.ok_or(UpdateError::InvalidChecksums {
        asset: EXPECTED_BINARY_ASSET_NAME,
    })
}

/// Checks `https://github.com/Adyr27/renewpane/releases/latest` via 302 redirect Location header.
/// Immune to `api.github.com` 60 req/hr unauthenticated rate limits.
pub async fn check_for_update(
    guard: &NetworkGuard,
    strict_offline: bool,
    current: SemVer,
) -> Result<UpdateCheckOutcome, UpdateError> {
    let client = guard
        .checked_github_no_redirect_client(strict_offline)
        .map_err(|e| match e {
            NetworkError::OfflineModeBlocked => UpdateError::OfflineBlocked,
            other => UpdateError::Network(other),
        })?;

    validate_allowlisted_https_url(GITHUB_LATEST_RELEASE_URL, GITHUB_ALLOWLIST_HOSTS)?;

    let mut resp = client
        .head(GITHUB_LATEST_RELEASE_URL)
        .send()
        .await
        .map_err(NetworkError::from)?;

    if resp.status() == StatusCode::METHOD_NOT_ALLOWED {
        resp = client
            .get(GITHUB_LATEST_RELEASE_URL)
            .send()
            .await
            .map_err(NetworkError::from)?;
    }

    if !resp.status().is_redirection() {
        return Err(UpdateError::InvalidRelease(format!(
            "expected redirect from /releases/latest, got HTTP {}",
            resp.status()
        )));
    }

    let location = resp
        .headers()
        .get(reqwest::header::LOCATION)
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| UpdateError::InvalidRelease("missing Location header".to_string()))?;

    parse_latest_redirect_location(location, current)
}

struct StreamingExeWriter<'a> {
    dest_tmp_path: &'a Path,
    file: Option<std::fs::File>,
    hasher: Sha256,
    total_bytes: u64,
    max_bytes: u64,
    header_buf: [u8; 2],
    header_len: usize,
}

impl<'a> StreamingExeWriter<'a> {
    fn create(dest_tmp_path: &'a Path, max_bytes: u64) -> Result<Self, UpdateError> {
        let file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(dest_tmp_path)?;
        Ok(Self {
            dest_tmp_path,
            file: Some(file),
            hasher: Sha256::new(),
            total_bytes: 0,
            max_bytes,
            header_buf: [0u8; 2],
            header_len: 0,
        })
    }

    fn push_chunk(&mut self, chunk: &[u8]) -> Result<(), UpdateError> {
        if chunk.is_empty() {
            return Ok(());
        }
        self.total_bytes = self.total_bytes.saturating_add(chunk.len() as u64);
        if self.total_bytes > self.max_bytes {
            return Err(UpdateError::BinaryTooLarge {
                actual: self.total_bytes,
                max: self.max_bytes,
            });
        }
        if self.header_len < 2 {
            let take = (2 - self.header_len).min(chunk.len());
            self.header_buf[self.header_len..self.header_len + take]
                .copy_from_slice(&chunk[..take]);
            self.header_len += take;
            if self.header_len == 2 && &self.header_buf != b"MZ" {
                return Err(UpdateError::InvalidExecutableHeader);
            }
        }
        if let Some(f) = self.file.as_mut() {
            f.write_all(chunk)?;
        }
        self.hasher.update(chunk);
        Ok(())
    }

    fn finish(mut self, expected_digest: &Sha256Digest) -> Result<Sha256Digest, UpdateError> {
        if self.header_len < 2 || &self.header_buf != b"MZ" {
            self.abort();
            return Err(UpdateError::InvalidExecutableHeader);
        }
        if let Some(f) = self.file.take() {
            if let Err(err) = f.sync_all() {
                drop(f);
                let _ = std::fs::remove_file(self.dest_tmp_path);
                return Err(err.into());
            }
        }
        let actual_digest = Sha256Digest::from_bytes(self.hasher.finalize());
        if !actual_digest.ct_eq(expected_digest) {
            let _ = std::fs::remove_file(self.dest_tmp_path);
            return Err(UpdateError::ChecksumMismatch {
                expected: expected_digest.to_lower_hex(),
                actual: actual_digest.to_lower_hex(),
            });
        }
        Ok(actual_digest)
    }

    fn abort(mut self) {
        drop(self.file.take());
        let _ = std::fs::remove_file(self.dest_tmp_path);
    }
}

pub fn verify_and_write_chunks<'a, I>(
    chunks: I,
    expected_digest: &Sha256Digest,
    dest_tmp_path: &Path,
    max_bytes: u64,
) -> Result<Sha256Digest, UpdateError>
where
    I: IntoIterator<Item = Result<&'a [u8], UpdateError>>,
{
    let mut writer = StreamingExeWriter::create(dest_tmp_path, max_bytes)?;
    for chunk_res in chunks {
        let chunk = match chunk_res {
            Ok(c) => c,
            Err(err) => {
                writer.abort();
                return Err(err);
            }
        };
        if let Err(err) = writer.push_chunk(chunk) {
            writer.abort();
            return Err(err);
        }
    }
    writer.finish(expected_digest)
}

pub async fn download_and_verify_update(
    guard: &NetworkGuard,
    strict_offline: bool,
    manifest: &UpdateManifest,
    dest_tmp_path: &Path,
) -> Result<Sha256Digest, UpdateError> {
    let client = guard
        .checked_github_client(strict_offline)
        .map_err(|e| match e {
            NetworkError::OfflineModeBlocked => UpdateError::OfflineBlocked,
            other => UpdateError::Network(other),
        })?;

    validate_allowlisted_https_url(&manifest.checksums_download_url, GITHUB_ALLOWLIST_HOSTS)?;
    validate_allowlisted_https_url(&manifest.binary_download_url, GITHUB_ALLOWLIST_HOSTS)?;

    // 1. Download and bound-check SHA256SUMS.txt
    let mut sums_resp = client
        .get(&manifest.checksums_download_url)
        .send()
        .await
        .map_err(NetworkError::from)?
        .error_for_status()
        .map_err(NetworkError::from)?;

    let mut sums_buf = Vec::new();
    while let Some(chunk) = sums_resp.chunk().await.map_err(NetworkError::from)? {
        if sums_buf.len() + chunk.len() > MAX_CHECKSUMS_BYTES {
            return Err(UpdateError::InvalidChecksums {
                asset: EXPECTED_BINARY_ASSET_NAME,
            });
        }
        sums_buf.extend_from_slice(&chunk);
    }
    let sums_text = String::from_utf8(sums_buf).map_err(|_| UpdateError::InvalidChecksums {
        asset: EXPECTED_BINARY_ASSET_NAME,
    })?;
    let expected_digest = parse_sha256sums(&sums_text, EXPECTED_BINARY_ASSET_NAME)?;

    // 2. Stream Renewpane.exe directly to staging temp file while hashing
    let mut bin_resp = client
        .get(&manifest.binary_download_url)
        .send()
        .await
        .map_err(NetworkError::from)?
        .error_for_status()
        .map_err(NetworkError::from)?;

    let mut writer = StreamingExeWriter::create(dest_tmp_path, MAX_UPDATE_EXE_BYTES)?;
    loop {
        match bin_resp.chunk().await {
            Ok(Some(chunk)) => {
                if let Err(err) = writer.push_chunk(&chunk) {
                    writer.abort();
                    return Err(err);
                }
            }
            Ok(None) => break,
            Err(err) => {
                writer.abort();
                return Err(NetworkError::from(err).into());
            }
        }
    }

    writer.finish(&expected_digest)
}
