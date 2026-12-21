use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use rand::rngs::OsRng;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use url::Url;
use zeroize::Zeroizing;

use crate::crypto::{generate_qr_svg, SessionKey, SessionToken};

use super::merge::{merge_vault_snapshots, VaultMergeOutcome};
use super::payload::{validate_vault_payload, VaultPayload, VAULT_PAYLOAD_SCHEMA_VERSION};
use super::SyncError;

pub const WIFI_SYNC_SCHEME: &str = "renewpane-sync";
pub const WIFI_FRAME_AAD_PREFIX: &[u8] = b"RPN-WIFI-V1";
pub const MAX_LAN_FRAME_BYTES: usize = 5 * 1024 * 1024; // 5 MiB hard cap
pub const WIFI_NONCE_LEN: usize = 24;
pub const WIFI_TAG_LEN: usize = 16;
pub const WIFI_IO_TIMEOUT: Duration = Duration::from_secs(10);
pub const DEFAULT_HOST_TIMEOUT_SECS: u64 = 120;

const DIR_JOINER_TO_HOST: u8 = 0x01;
const DIR_HOST_TO_JOINER: u8 = 0x02;

/// Validates that `ip` is strictly RFC1918 private IPv4 (`10/8`, `172.16/12`, `192.168/16`).
pub fn is_rfc1918_ipv4(ip: Ipv4Addr) -> bool {
    let oct = ip.octets();
    oct[0] == 10
        || (oct[0] == 172 && (16..=31).contains(&oct[1]))
        || (oct[0] == 192 && oct[1] == 168)
}

pub fn validate_lan_ipv4(ip: Ipv4Addr) -> Result<Ipv4Addr, SyncError> {
    if is_rfc1918_ipv4(ip) {
        Ok(ip)
    } else {
        Err(SyncError::InvalidLanAddress)
    }
}

/// Discovers active local RFC1918 IPv4 via a non-sending UDP route probe (RFC 5737 TEST-NET).
pub fn discover_lan_ipv4() -> Result<Ipv4Addr, SyncError> {
    let sock = UdpSocket::bind("0.0.0.0:0")?;
    sock.connect("192.0.2.1:80")?;
    match sock.local_addr()?.ip() {
        IpAddr::V4(v4) => validate_lan_ipv4(v4),
        IpAddr::V6(_) => Err(SyncError::InvalidLanAddress),
    }
}

pub struct ParsedSyncUri {
    pub host: Ipv4Addr,
    pub port: u16,
    pub session_key: SessionKey,
    pub session_token: SessionToken,
}

pub fn build_sync_uri(
    host: Ipv4Addr,
    port: u16,
    session_key: &SessionKey,
    session_token: &SessionToken,
) -> String {
    let k = URL_SAFE_NO_PAD.encode(session_key.as_bytes());
    let t = URL_SAFE_NO_PAD.encode(session_token.as_bytes());
    format!("{WIFI_SYNC_SCHEME}://v1?h={host}&p={port}&k={k}&t={t}")
}

fn parse_sync_uri_inner(raw: &str, allow_loopback: bool) -> Result<ParsedSyncUri, SyncError> {
    let trimmed = raw.trim();
    let parsed = Url::parse(trimmed).map_err(|_| SyncError::InvalidSyncUri)?;
    if parsed.scheme() != WIFI_SYNC_SCHEME || parsed.host_str() != Some("v1") {
        return Err(SyncError::InvalidSyncUri);
    }

    let mut host_s = None;
    let mut port_s = None;
    let mut key_s = None;
    let mut tok_s = None;
    for (k, v) in parsed.query_pairs() {
        match k.as_ref() {
            "h" => host_s = Some(v.into_owned()),
            "p" => port_s = Some(v.into_owned()),
            "k" => key_s = Some(v.into_owned()),
            "t" => tok_s = Some(v.into_owned()),
            _ => {}
        }
    }

    let ip: Ipv4Addr = host_s
        .ok_or(SyncError::InvalidSyncUri)?
        .parse()
        .map_err(|_| SyncError::InvalidSyncUri)?;
    if !(is_rfc1918_ipv4(ip) || (allow_loopback && ip.is_loopback())) {
        return Err(SyncError::InvalidLanAddress);
    }

    let port: u16 = port_s
        .ok_or(SyncError::InvalidSyncUri)?
        .parse()
        .map_err(|_| SyncError::InvalidSyncUri)?;
    if port == 0 {
        return Err(SyncError::InvalidSyncUri);
    }

    let key_bytes = Zeroizing::new(
        URL_SAFE_NO_PAD
            .decode(key_s.ok_or(SyncError::InvalidSyncUri)?)
            .map_err(|_| SyncError::InvalidSyncUri)?,
    );
    if key_bytes.len() != 32 {
        return Err(SyncError::InvalidSyncUri);
    }
    let mut key_arr = Zeroizing::new([0u8; 32]);
    key_arr.copy_from_slice(&key_bytes);

    let tok_bytes = Zeroizing::new(
        URL_SAFE_NO_PAD
            .decode(tok_s.ok_or(SyncError::InvalidSyncUri)?)
            .map_err(|_| SyncError::InvalidSyncUri)?,
    );
    if tok_bytes.len() != 16 {
        return Err(SyncError::InvalidSyncUri);
    }
    let mut tok_arr = [0u8; 16];
    tok_arr.copy_from_slice(&tok_bytes);

    Ok(ParsedSyncUri {
        host: ip,
        port,
        session_key: SessionKey::from_bytes(*key_arr),
        session_token: SessionToken::from_bytes(tok_arr),
    })
}

pub fn parse_sync_uri(raw: &str) -> Result<ParsedSyncUri, SyncError> {
    parse_sync_uri_inner(raw, false)
}

#[derive(Debug, Serialize, Deserialize)]
struct JoinerHello {
    token: String,
    payload: VaultPayload,
}

#[derive(Debug, Serialize, Deserialize)]
struct HostResponse {
    payload: VaultPayload,
}

#[derive(Debug, Serialize, Deserialize)]
struct JoinerAck {
    ack: bool,
}

fn frame_aad(dir: u8, seq: u64, token: &SessionToken) -> [u8; 11 + 1 + 8 + 16] {
    let mut aad = [0u8; 36];
    aad[0..11].copy_from_slice(WIFI_FRAME_AAD_PREFIX);
    aad[11] = dir;
    aad[12..20].copy_from_slice(&seq.to_be_bytes());
    aad[20..36].copy_from_slice(token.as_bytes());
    aad
}

fn write_encrypted_frame(
    stream: &mut TcpStream,
    key: &SessionKey,
    token: &SessionToken,
    dir: u8,
    seq: u64,
    plaintext: &[u8],
) -> Result<(), SyncError> {
    if plaintext.len() + WIFI_NONCE_LEN + WIFI_TAG_LEN > MAX_LAN_FRAME_BYTES {
        return Err(SyncError::FrameTooLarge);
    }
    let mut nonce_bytes = [0u8; WIFI_NONCE_LEN];
    nonce_bytes[0] = dir;
    nonce_bytes[1..9].copy_from_slice(&seq.to_be_bytes());
    OsRng.fill_bytes(&mut nonce_bytes[9..24]);

    let aad = frame_aad(dir, seq, token);
    let cipher = XChaCha20Poly1305::new(key.as_bytes().into());
    let ct = cipher
        .encrypt(
            XNonce::from_slice(&nonce_bytes),
            Payload {
                msg: plaintext,
                aad: &aad,
            },
        )
        .map_err(|_| SyncError::ProtocolError("Failed to encrypt sync frame.".to_string()))?;

    let frame_len = WIFI_NONCE_LEN + ct.len();
    if frame_len > MAX_LAN_FRAME_BYTES {
        return Err(SyncError::FrameTooLarge);
    }
    let len_be = (frame_len as u32).to_be_bytes();
    stream.write_all(&len_be)?;
    stream.write_all(&nonce_bytes)?;
    stream.write_all(&ct)?;
    stream.flush()?;
    Ok(())
}

fn read_encrypted_frame(
    stream: &mut TcpStream,
    key: &SessionKey,
    token: &SessionToken,
    expected_dir: u8,
    expected_seq: u64,
) -> Result<Zeroizing<Vec<u8>>, SyncError> {
    let mut len_buf = [0u8; 4];
    stream.read_exact(&mut len_buf)?;
    let frame_len = u32::from_be_bytes(len_buf) as usize;
    if !(WIFI_NONCE_LEN + WIFI_TAG_LEN..=MAX_LAN_FRAME_BYTES).contains(&frame_len) {
        return Err(SyncError::FrameTooLarge);
    }

    let mut buf = Zeroizing::new(vec![0u8; frame_len]);
    stream.read_exact(&mut buf)?;

    let nonce_bytes = &buf[..WIFI_NONCE_LEN];
    if nonce_bytes[0] != expected_dir {
        return Err(SyncError::ProtocolError(
            "Unexpected frame direction.".to_string(),
        ));
    }
    let got_seq = u64::from_be_bytes([
        nonce_bytes[1],
        nonce_bytes[2],
        nonce_bytes[3],
        nonce_bytes[4],
        nonce_bytes[5],
        nonce_bytes[6],
        nonce_bytes[7],
        nonce_bytes[8],
    ]);
    if got_seq != expected_seq {
        return Err(SyncError::ProtocolError(
            "Unexpected frame sequence.".to_string(),
        ));
    }

    let aad = frame_aad(expected_dir, expected_seq, token);
    let cipher = XChaCha20Poly1305::new(key.as_bytes().into());
    let pt = cipher
        .decrypt(
            XNonce::from_slice(nonce_bytes),
            Payload {
                msg: &buf[WIFI_NONCE_LEN..],
                aad: &aad,
            },
        )
        .map_err(|_| SyncError::AuthenticationFailed)?;
    Ok(Zeroizing::new(pt))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WifiHostState {
    Waiting,
    Syncing,
    Completed {
        added: usize,
        updated: usize,
        deleted: usize,
    },
    Expired,
    Failed(String),
}

impl WifiHostState {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Waiting => "waiting",
            Self::Syncing => "syncing",
            Self::Completed { .. } => "completed",
            Self::Expired => "expired",
            Self::Failed(_) => "failed",
        }
    }
}

#[derive(Debug, Clone)]
pub struct WifiHostInfo {
    pub session_id: String,
    pub uri: String,
    pub qr_svg: String,
    pub host_ip: Ipv4Addr,
    pub port: u16,
    pub expires_at_ms: i64,
}

#[derive(Clone)]
pub struct WifiHostStatus {
    pub state: WifiHostState,
    pub merged_payload: Option<VaultPayload>,
}

pub struct WifiHostHandle {
    cancel: Arc<AtomicBool>,
    status: Arc<Mutex<WifiHostStatus>>,
    join: Option<thread::JoinHandle<()>>,
}

impl WifiHostHandle {
    pub fn poll(&self) -> WifiHostStatus {
        self.status
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone()
    }

    pub fn take_merged_payload(&self) -> Option<VaultPayload> {
        self.status
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .merged_payload
            .take()
    }

    pub fn stop(&mut self) {
        self.cancel.store(true, Ordering::SeqCst);
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}

impl Drop for WifiHostHandle {
    fn drop(&mut self) {
        self.stop();
    }
}

fn spawn_wifi_host_on_ip(
    bind_ip: Ipv4Addr,
    local_payload: VaultPayload,
    timeout_secs: u64,
) -> Result<(WifiHostInfo, WifiHostHandle), SyncError> {
    let listener = TcpListener::bind((bind_ip, 0))?;
    let port = listener.local_addr()?.port();
    listener.set_nonblocking(true)?;

    let session_id = uuid::Uuid::new_v4().to_string();
    let session_key = SessionKey::generate();
    let session_token = SessionToken::generate();
    let uri = build_sync_uri(bind_ip, port, &session_key, &session_token);
    let qr_svg = generate_qr_svg(&uri)?;

    let clamped_secs = timeout_secs.clamp(5, 300);
    let now_ms = chrono::Utc::now().timestamp_millis();
    let expires_at_ms = now_ms + (clamped_secs as i64) * 1000;

    let cancel = Arc::new(AtomicBool::new(false));
    let status = Arc::new(Mutex::new(WifiHostStatus {
        state: WifiHostState::Waiting,
        merged_payload: None,
    }));

    let cancel_t = Arc::clone(&cancel);
    let status_t = Arc::clone(&status);

    let join = thread::spawn(move || {
        let deadline = Instant::now() + Duration::from_secs(clamped_secs);
        let accepted = loop {
            if cancel_t.load(Ordering::SeqCst) || Instant::now() >= deadline {
                drop(listener);
                let mut g = status_t.lock().unwrap_or_else(|p| p.into_inner());
                g.state = WifiHostState::Expired;
                return;
            }
            match listener.accept() {
                Ok((stream, _addr)) => break stream,
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(200));
                }
                Err(e) => {
                    drop(listener);
                    let mut g = status_t.lock().unwrap_or_else(|p| p.into_inner());
                    g.state = WifiHostState::Failed(format!("Connection failed: {e}"));
                    return;
                }
            }
        };

        // Close listener immediately after accepting the single peer
        drop(listener);

        {
            let mut g = status_t.lock().unwrap_or_else(|p| p.into_inner());
            g.state = WifiHostState::Syncing;
        }

        let res = run_host_exchange(accepted, &session_key, &session_token, &local_payload);
        let mut g = status_t.lock().unwrap_or_else(|p| p.into_inner());
        match res {
            Ok((merged_payload, outcome)) => {
                g.state = WifiHostState::Completed {
                    added: outcome.added,
                    updated: outcome.updated,
                    deleted: outcome.deleted,
                };
                g.merged_payload = Some(merged_payload);
            }
            Err(e) => {
                g.state = WifiHostState::Failed(e.to_string());
            }
        }
    });

    Ok((
        WifiHostInfo {
            session_id,
            uri,
            qr_svg,
            host_ip: bind_ip,
            port,
            expires_at_ms,
        },
        WifiHostHandle {
            cancel,
            status,
            join: Some(join),
        },
    ))
}

fn run_host_exchange(
    mut stream: TcpStream,
    session_key: &SessionKey,
    session_token: &SessionToken,
    local_payload: &VaultPayload,
) -> Result<(VaultPayload, VaultMergeOutcome), SyncError> {
    stream.set_nonblocking(false)?;
    stream.set_read_timeout(Some(WIFI_IO_TIMEOUT))?;
    stream.set_write_timeout(Some(WIFI_IO_TIMEOUT))?;

    // Step 2: Receive Joiner hello (dir=1, seq=0)
    let hello_pt = read_encrypted_frame(
        &mut stream,
        session_key,
        session_token,
        DIR_JOINER_TO_HOST,
        0,
    )?;
    let hello: JoinerHello = serde_json::from_slice(hello_pt.as_slice())?;

    let got_token_bytes = Zeroizing::new(
        URL_SAFE_NO_PAD
            .decode(hello.token.as_bytes())
            .map_err(|_| SyncError::AuthenticationFailed)?,
    );
    if got_token_bytes.len() != 16 {
        return Err(SyncError::AuthenticationFailed);
    }
    let mut tok_arr = [0u8; 16];
    tok_arr.copy_from_slice(&got_token_bytes);
    let got_token = SessionToken::from_bytes(tok_arr);
    if !session_token.ct_eq(&got_token) {
        return Err(SyncError::AuthenticationFailed);
    }

    validate_vault_payload(&hello.payload)?;

    // Step 3: Merge deterministically
    let outcome = merge_vault_snapshots(local_payload, &hello.payload);
    let now = crate::domain::ids::IsoTimestamp::now();
    let merged_payload = VaultPayload {
        schema_version: VAULT_PAYLOAD_SCHEMA_VERSION,
        app: "renewpane".to_string(),
        exported_at: now,
        exported_at_ms: now.as_utc().timestamp_millis(),
        device_id: local_payload.device_id.clone(),
        settings: outcome.merged_settings.clone(),
        subscriptions: outcome.merged_subscriptions.clone(),
    };

    // Step 4: Send merged payload (dir=2, seq=0)
    let resp_json = Zeroizing::new(serde_json::to_vec(&HostResponse {
        payload: merged_payload.clone(),
    })?);
    write_encrypted_frame(
        &mut stream,
        session_key,
        session_token,
        DIR_HOST_TO_JOINER,
        0,
        &resp_json,
    )?;

    // Step 5: Receive final ack (dir=1, seq=1)
    let ack_pt = read_encrypted_frame(
        &mut stream,
        session_key,
        session_token,
        DIR_JOINER_TO_HOST,
        1,
    )?;
    let ack: JoinerAck = serde_json::from_slice(ack_pt.as_slice())?;
    if !ack.ack {
        return Err(SyncError::ProtocolError(
            "Peer did not acknowledge sync.".to_string(),
        ));
    }

    Ok((merged_payload, outcome))
}

/// Starts an on-demand ephemeral Wi-Fi QR sync host bound to the active RFC1918 LAN IPv4.
pub fn start_wifi_host(
    strict_offline: bool,
    local_payload: VaultPayload,
    timeout_secs: u64,
) -> Result<(WifiHostInfo, WifiHostHandle), SyncError> {
    if strict_offline {
        return Err(SyncError::OfflineBlocked);
    }
    let ip = discover_lan_ipv4()?;
    spawn_wifi_host_on_ip(ip, local_payload, timeout_secs)
}

fn join_wifi_sync_inner(
    strict_offline: bool,
    uri: &str,
    local_payload: &VaultPayload,
    allow_loopback: bool,
) -> Result<(VaultPayload, VaultMergeOutcome), SyncError> {
    if strict_offline {
        return Err(SyncError::OfflineBlocked);
    }
    let parsed = parse_sync_uri_inner(uri, allow_loopback)?;
    let addr = SocketAddr::new(IpAddr::V4(parsed.host), parsed.port);
    let mut stream = TcpStream::connect_timeout(&addr, WIFI_IO_TIMEOUT)?;
    stream.set_read_timeout(Some(WIFI_IO_TIMEOUT))?;
    stream.set_write_timeout(Some(WIFI_IO_TIMEOUT))?;

    // Step 2: Send Joiner hello (dir=1, seq=0)
    let hello = JoinerHello {
        token: URL_SAFE_NO_PAD.encode(parsed.session_token.as_bytes()),
        payload: local_payload.clone(),
    };
    let hello_json = Zeroizing::new(serde_json::to_vec(&hello)?);
    write_encrypted_frame(
        &mut stream,
        &parsed.session_key,
        &parsed.session_token,
        DIR_JOINER_TO_HOST,
        0,
        &hello_json,
    )?;

    // Step 4: Receive Host merged response (dir=2, seq=0)
    let resp_pt = read_encrypted_frame(
        &mut stream,
        &parsed.session_key,
        &parsed.session_token,
        DIR_HOST_TO_JOINER,
        0,
    )?;
    let resp: HostResponse = serde_json::from_slice(resp_pt.as_slice())?;
    validate_vault_payload(&resp.payload)?;

    // Merge host's merged payload into local view to compute accurate added/updated/deleted stats
    let outcome = merge_vault_snapshots(local_payload, &resp.payload);
    let now = crate::domain::ids::IsoTimestamp::now();
    let merged_payload = VaultPayload {
        schema_version: VAULT_PAYLOAD_SCHEMA_VERSION,
        app: "renewpane".to_string(),
        exported_at: now,
        exported_at_ms: now.as_utc().timestamp_millis(),
        device_id: local_payload.device_id.clone(),
        settings: outcome.merged_settings.clone(),
        subscriptions: outcome.merged_subscriptions.clone(),
    };

    // Step 5: Send ack (dir=1, seq=1)
    let ack_json = serde_json::to_vec(&JoinerAck { ack: true })?;
    write_encrypted_frame(
        &mut stream,
        &parsed.session_key,
        &parsed.session_token,
        DIR_JOINER_TO_HOST,
        1,
        &ack_json,
    )?;

    Ok((merged_payload, outcome))
}

/// Connects to a Wi-Fi QR sync host on the local RFC1918 LAN and runs mutual E2E encrypted sync.
pub fn join_wifi_sync(
    strict_offline: bool,
    uri: &str,
    local_payload: &VaultPayload,
) -> Result<(VaultPayload, VaultMergeOutcome), SyncError> {
    join_wifi_sync_inner(strict_offline, uri, local_payload, false)
}

#[cfg(test)]
pub fn start_wifi_host_loopback_for_test(
    local_payload: VaultPayload,
    timeout_secs: u64,
) -> Result<(WifiHostInfo, WifiHostHandle), SyncError> {
    spawn_wifi_host_on_ip(Ipv4Addr::LOCALHOST, local_payload, timeout_secs)
}

#[cfg(test)]
pub fn join_wifi_sync_loopback_for_test(
    strict_offline: bool,
    uri: &str,
    local_payload: &VaultPayload,
) -> Result<(VaultPayload, VaultMergeOutcome), SyncError> {
    join_wifi_sync_inner(strict_offline, uri, local_payload, true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::ids::{
        HexColor, IsoCurrencyCode, IsoDate, IsoTimestamp, MinorUnitAmount, SubscriptionId,
    };
    use crate::domain::settings::UserSettings;
    use crate::domain::subscription::{
        BillingCycle, ServiceCategory, Subscription, SubscriptionStatus,
    };
    use crate::sync::payload::{SyncSubscription, VaultSettings};

    fn make_rec(
        id: SubscriptionId,
        name: &str,
        amount: i64,
        upd_ms: i64,
        del_ms: Option<i64>,
        dev: &str,
    ) -> SyncSubscription {
        let ts = IsoTimestamp::from_utc(chrono::DateTime::from_timestamp_millis(upd_ms).unwrap());
        let sub = Subscription {
            id,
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
            notes: String::new(),
            brand_color: HexColor::parse("#6E8A6A").unwrap(),
            created_at: ts,
            updated_at: ts,
            deleted_at: del_ms.map(|m| {
                IsoTimestamp::from_utc(chrono::DateTime::from_timestamp_millis(m).unwrap())
            }),
        };
        SyncSubscription::from_row(sub, upd_ms, del_ms, dev.to_string())
    }

    fn make_payload(dev: &str, recs: Vec<SyncSubscription>) -> VaultPayload {
        let now = IsoTimestamp::parse("2026-12-21T10:00:00Z").unwrap();
        let mut s = UserSettings::default_new(now);
        s.sync_device_id = dev.to_string();
        VaultPayload {
            schema_version: VAULT_PAYLOAD_SCHEMA_VERSION,
            app: "renewpane".to_string(),
            exported_at: now,
            exported_at_ms: now.as_utc().timestamp_millis(),
            device_id: dev.to_string(),
            settings: VaultSettings::from_user_settings(&s),
            subscriptions: recs,
        }
    }

    #[test]
    fn loopback_wifi_sync_merges_and_closes_port_immediately() {
        let id_host_only = SubscriptionId::new_v4();
        let id_join_only = SubscriptionId::new_v4();
        let id_conflict = SubscriptionId::new_v4();
        let id_tomb = SubscriptionId::new_v4();

        let host_payload = make_payload(
            "host-a",
            vec![
                make_rec(
                    id_host_only,
                    "Host Bill",
                    1000,
                    1_797_850_000_000,
                    None,
                    "host-a",
                ),
                make_rec(
                    id_conflict,
                    "Old Name",
                    500,
                    1_797_850_000_000,
                    None,
                    "host-a",
                ),
                make_rec(
                    id_tomb,
                    "Deleted On Host",
                    999,
                    1_797_860_000_000,
                    Some(1_797_860_000_000),
                    "host-a",
                ),
            ],
        );
        let joiner_payload = make_payload(
            "join-b",
            vec![
                make_rec(
                    id_join_only,
                    "Joiner Bill",
                    2000,
                    1_797_850_000_000,
                    None,
                    "join-b",
                ),
                make_rec(
                    id_conflict,
                    "New Name",
                    750,
                    1_797_860_000_000,
                    None,
                    "join-b",
                ),
                make_rec(
                    id_tomb,
                    "Deleted On Host",
                    999,
                    1_797_850_000_000,
                    None,
                    "join-b",
                ),
            ],
        );

        let (info, mut handle) = start_wifi_host_loopback_for_test(host_payload, 30).unwrap();
        assert!(info.qr_svg.contains("<svg"));

        let (j_merged, j_outcome) =
            join_wifi_sync_loopback_for_test(false, &info.uri, &joiner_payload).unwrap();
        assert_eq!(j_merged.subscriptions.len(), 4);
        assert_eq!(j_outcome.added, 1);
        assert_eq!(j_outcome.deleted, 1);
        let c = j_merged
            .subscriptions
            .iter()
            .find(|r| r.subscription.id == id_conflict)
            .unwrap();
        assert_eq!(c.subscription.name, "New Name");
        let t = j_merged
            .subscriptions
            .iter()
            .find(|r| r.subscription.id == id_tomb)
            .unwrap();
        assert!(t.is_deleted());

        // Wait briefly for host thread to mark Completed
        let mut completed = false;
        for _ in 0..20 {
            if matches!(handle.poll().state, WifiHostState::Completed { .. }) {
                completed = true;
                break;
            }
            thread::sleep(Duration::from_millis(50));
        }
        assert!(completed, "host must complete exchange");
        let h_merged = handle.take_merged_payload().unwrap();
        assert_eq!(h_merged.subscriptions, j_merged.subscriptions);
        handle.stop();

        // Port MUST be closed immediately after sync!
        let reconnect = TcpStream::connect_timeout(
            &SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), info.port),
            Duration::from_millis(500),
        );
        assert!(
            reconnect.is_err(),
            "listening port must be closed after sync"
        );
    }

    #[test]
    fn loopback_wifi_host_rejects_bad_token_tampered_and_oversized_frames() {
        // 1. Bad token (valid encryption key, wrong token)
        let (info, mut handle) =
            start_wifi_host_loopback_for_test(make_payload("h", vec![]), 30).unwrap();
        let parsed = parse_sync_uri_inner(&info.uri, true).unwrap();
        let wrong_token = SessionToken::generate();
        let mut s = TcpStream::connect((Ipv4Addr::LOCALHOST, info.port)).unwrap();
        let hello = serde_json::to_vec(&JoinerHello {
            token: URL_SAFE_NO_PAD.encode(wrong_token.as_bytes()),
            payload: make_payload("bad", vec![]),
        })
        .unwrap();
        let _ = write_encrypted_frame(
            &mut s,
            &parsed.session_key,
            &parsed.session_token,
            DIR_JOINER_TO_HOST,
            0,
            &hello,
        );
        drop(s);
        for _ in 0..20 {
            if matches!(handle.poll().state, WifiHostState::Failed(_)) {
                break;
            }
            thread::sleep(Duration::from_millis(50));
        }
        assert!(matches!(handle.poll().state, WifiHostState::Failed(_)));
        handle.stop();

        // 2. Oversized frame length header (> 5 MiB) rejected without allocating 5 MiB+
        let (info2, mut handle2) =
            start_wifi_host_loopback_for_test(make_payload("h", vec![]), 30).unwrap();
        let mut s2 = TcpStream::connect((Ipv4Addr::LOCALHOST, info2.port)).unwrap();
        let huge_len = ((MAX_LAN_FRAME_BYTES as u32) + 1).to_be_bytes();
        s2.write_all(&huge_len).unwrap();
        s2.flush().unwrap();
        drop(s2);
        for _ in 0..20 {
            if matches!(handle2.poll().state, WifiHostState::Failed(_)) {
                break;
            }
            thread::sleep(Duration::from_millis(50));
        }
        assert!(matches!(handle2.poll().state, WifiHostState::Failed(_)));
        handle2.stop();

        // 3. Tampered ciphertext byte fails AEAD auth
        let (info3, mut handle3) =
            start_wifi_host_loopback_for_test(make_payload("h", vec![]), 30).unwrap();
        let mut s3 = TcpStream::connect((Ipv4Addr::LOCALHOST, info3.port)).unwrap();
        let mut garbage = vec![0u8; 64];
        garbage[0] = DIR_JOINER_TO_HOST;
        s3.write_all(&(garbage.len() as u32).to_be_bytes()).unwrap();
        s3.write_all(&garbage).unwrap();
        s3.flush().unwrap();
        drop(s3);
        for _ in 0..20 {
            if matches!(handle3.poll().state, WifiHostState::Failed(_)) {
                break;
            }
            thread::sleep(Duration::from_millis(50));
        }
        assert!(matches!(handle3.poll().state, WifiHostState::Failed(_)));
        handle3.stop();

        // 4. Strict Offline Mode blocks join
        assert!(matches!(
            join_wifi_sync_loopback_for_test(true, &info.uri, &make_payload("j", vec![])),
            Err(SyncError::OfflineBlocked)
        ));
    }
}
