use std::collections::HashMap;

use renewpane_core::domain::ids::{IsoDate, IsoTimestamp};
use renewpane_core::domain::samples::is_sample_bill;
use renewpane_core::export::backup_json::{export_backup_json, import_and_merge_backup};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::engine::with_engine;
use crate::error::FfiError;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ExportReq {
    exported_at: String,
    today: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ImportReq {
    raw_json: String,
}

pub fn export_backup(req_json: &str) -> Result<Value, FfiError> {
    let req: ExportReq = serde_json::from_str(req_json)?;
    let exported_at = IsoTimestamp::parse(&req.exported_at)?;
    let today = IsoDate::parse(&req.today)?;

    with_engine(|engine| {
        let all = engine.repo.list_all_subscriptions()?;
        let non_sample_count = all
            .iter()
            .filter(|s| !is_sample_bill(&s.id) && s.deleted_at.is_none())
            .count();
        let json_str = export_backup_json(&engine.settings.synced, &all, exported_at)?;
        let file_name = format!("renewpane-backup-{}.json", today.format_iso());
        Ok(json!({
            "json": json_str,
            "fileName": file_name,
            "count": non_sample_count,
        }))
    })
}

pub fn import_backup(req_json: &str) -> Result<Value, FfiError> {
    let req: ImportReq = serde_json::from_str(req_json)?;

    with_engine(|engine| {
        let existing_all = engine.repo.list_all_subscriptions()?;
        let existing_by_id: HashMap<_, _> = existing_all
            .iter()
            .filter(|s| !is_sample_bill(&s.id))
            .map(|s| (s.id, s))
            .collect();

        let outcome =
            import_and_merge_backup(&req.raw_json, &existing_all, &engine.settings.synced)?;

        let mut added = 0usize;
        let mut updated = 0usize;

        for sub in &outcome.merged_subscriptions {
            match existing_by_id.get(&sub.id) {
                None => added += 1,
                Some(prev) if *prev != sub => updated += 1,
                Some(_) => {}
            }
            engine.repo.upsert_subscription(sub)?;
        }

        engine.settings.synced = outcome.merged_settings;
        engine.repo.save_user_settings(&engine.settings)?;

        Ok(json!({
            "total": outcome.merged_subscriptions.len(),
            "added": added,
            "updated": updated,
        }))
    })
}
