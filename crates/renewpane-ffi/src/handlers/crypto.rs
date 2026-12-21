use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use renewpane_core::crypto::{
    generate_recovery_mnemonic, parse_recovery_mnemonic, verification_challenge_indices,
    verify_recovery_words, MAX_VAULT_BYTES,
};
use renewpane_core::domain::ids::{IsoDate, IsoTimestamp};
use renewpane_core::sync::merge::merge_vault_snapshots;
use renewpane_core::sync::payload::{
    build_vault_payload_from_repo, parse_auto_import, seal_vault_payload,
};
use serde::{Deserialize, Deserializer};
use serde_json::{json, Value};
use zeroize::Zeroizing;

use crate::engine::with_engine;
use crate::error::FfiError;

pub(crate) fn deserialize_zeroizing_string<'de, D>(
    deserializer: D,
) -> Result<Zeroizing<String>, D::Error>
where
    D: Deserializer<'de>,
{
    String::deserialize(deserializer).map(Zeroizing::new)
}

pub(crate) fn deserialize_zeroizing_string_default<'de, D>(
    deserializer: D,
) -> Result<Zeroizing<String>, D::Error>
where
    D: Deserializer<'de>,
{
    String::deserialize(deserializer).map(Zeroizing::new)
}

fn deserialize_opt_zeroizing_string<'de, D>(
    deserializer: D,
) -> Result<Option<Zeroizing<String>>, D::Error>
where
    D: Deserializer<'de>,
{
    Option::<String>::deserialize(deserializer).map(|opt| opt.map(Zeroizing::new))
}

#[derive(Deserialize)]
struct ValidateKeyReq {
    #[serde(deserialize_with = "deserialize_zeroizing_string")]
    mnemonic: Zeroizing<String>,
}

#[derive(Deserialize)]
struct VerifyWordCheck {
    index: usize,
    #[serde(deserialize_with = "deserialize_zeroizing_string")]
    word: Zeroizing<String>,
}

#[derive(Deserialize)]
struct VerifyWordsReq {
    #[serde(deserialize_with = "deserialize_zeroizing_string")]
    mnemonic: Zeroizing<String>,
    checks: Vec<VerifyWordCheck>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ExportEncryptedReq {
    #[serde(deserialize_with = "deserialize_zeroizing_string")]
    mnemonic: Zeroizing<String>,
    exported_at: String,
    today: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ImportAutoReq {
    bytes_base64: String,
    #[serde(default, deserialize_with = "deserialize_opt_zeroizing_string")]
    mnemonic: Option<Zeroizing<String>>,
}

pub fn generate_key(_req_json: &str) -> Result<Value, FfiError> {
    let mnemonic = generate_recovery_mnemonic()?;
    let verify_indices = verification_challenge_indices(&mnemonic);
    let words: Vec<String> = mnemonic
        .expose_words()
        .into_iter()
        .map(ToString::to_string)
        .collect();
    Ok(json!({
        "words": words,
        "verifyIndices": verify_indices,
    }))
}

pub fn validate_key(req_json: &str) -> Result<Value, FfiError> {
    let req: ValidateKeyReq = serde_json::from_str(req_json)?;
    match parse_recovery_mnemonic(&req.mnemonic) {
        Ok(m) => Ok(json!({
            "valid": true,
            "normalized": m.expose_str(),
        })),
        Err(_) => Ok(json!({
            "valid": false,
            "normalized": null,
        })),
    }
}

pub fn verify_words(req_json: &str) -> Result<Value, FfiError> {
    let req: VerifyWordsReq = serde_json::from_str(req_json)?;
    if req.checks.len() != 3 {
        return Err(FfiError::invalid("Please confirm all 3 requested words."));
    }
    let mnemonic = parse_recovery_mnemonic(&req.mnemonic)?;
    let checks = [
        (req.checks[0].index, req.checks[0].word.as_str()),
        (req.checks[1].index, req.checks[1].word.as_str()),
        (req.checks[2].index, req.checks[2].word.as_str()),
    ];
    verify_recovery_words(&mnemonic, &checks)?;

    with_engine(|engine| {
        let mut next = engine.settings.clone();
        next.e2e_key_verified = true;
        engine.repo.save_user_settings(&next)?;
        engine.settings = next;
        Ok(json!({ "verified": true }))
    })
}

pub fn export_encrypted(req_json: &str) -> Result<Value, FfiError> {
    let req: ExportEncryptedReq = serde_json::from_str(req_json)?;
    let mnemonic = parse_recovery_mnemonic(&req.mnemonic)?;
    let exported_at = IsoTimestamp::parse(&req.exported_at)?;
    let today = IsoDate::parse(&req.today)?;

    with_engine(|engine| {
        let payload = build_vault_payload_from_repo(&engine.repo, &engine.settings, exported_at)?;
        let active_count = payload
            .subscriptions
            .iter()
            .filter(|r| !r.is_deleted())
            .count();
        let sealed = seal_vault_payload(&payload, &mnemonic)?;
        let file_name = format!("renewpane-vault-{}.renewpane", today.format_iso());
        Ok(json!({
            "bytesBase64": STANDARD.encode(&sealed),
            "fileName": file_name,
            "count": active_count,
        }))
    })
}

pub fn import_auto(req_json: &str) -> Result<Value, FfiError> {
    let req: ImportAutoReq = serde_json::from_str(req_json)?;
    // Reject oversized base64 payload before decoding (~4/3 expansion)
    if req.bytes_base64.len() > (MAX_VAULT_BYTES * 4) / 3 + 16 {
        return Err(FfiError::too_large());
    }
    let raw_bytes = Zeroizing::new(
        STANDARD
            .decode(req.bytes_base64.trim())
            .map_err(|_| FfiError::invalid("Could not decode vault file bytes."))?,
    );
    if raw_bytes.len() > MAX_VAULT_BYTES {
        return Err(FfiError::too_large());
    }

    let mnemonic = match req
        .mnemonic
        .as_deref()
        .map(String::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(m) => Some(parse_recovery_mnemonic(m)?),
        None => None,
    };

    with_engine(|engine| {
        let now = IsoTimestamp::now();
        let (format, incoming) =
            parse_auto_import(&raw_bytes, mnemonic.as_ref(), &engine.settings)?;
        let local = build_vault_payload_from_repo(&engine.repo, &engine.settings, now)?;
        let outcome = merge_vault_snapshots(&local, &incoming);

        let mut next_settings = outcome.merged_settings.apply_onto_local(&engine.settings);
        next_settings.last_sync_at_ms = Some(now.as_utc().timestamp_millis());
        let records: Vec<_> = outcome
            .merged_subscriptions
            .iter()
            .map(|r| {
                (
                    r.subscription.clone(),
                    r.updated_at_ms,
                    r.deleted_at_ms,
                    r.sync_device_id.clone(),
                )
            })
            .collect();
        engine.repo.apply_vault_merge_tx(&records, &next_settings)?;
        engine.settings = next_settings;

        let active_total = outcome
            .merged_subscriptions
            .iter()
            .filter(|r| !r.is_deleted())
            .count();

        Ok(json!({
            "format": format.as_str(),
            "total": active_total,
            "added": outcome.added,
            "updated": outcome.updated,
            "deleted": outcome.deleted,
        }))
    })
}
