use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};

use rusqlite::Connection;
use thiserror::Error;

pub const LEGACY_APP_FOLDER: &str = "SubRadar";
pub const LEGACY_DB_FILENAME: &str = "subradar.db";
pub const LEGACY_BACKUP_APP_ID: &str = "subradar";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegacyMigrationOutcome {
    Migrated,
    TargetAlreadyExists,
    NoLegacyDb,
}

#[derive(Debug, Error)]
pub enum LegacyMigrationError {
    #[error("filesystem error during legacy database migration: {0}")]
    Io(#[from] std::io::Error),
    #[error("sqlite error while finalizing migrated database: {0}")]
    Sqlite(#[from] rusqlite::Error),
}

/// Resolves the legacy `%APPDATA%\SubRadar\subradar.db` path on Windows
/// (or a local fallback if `APPDATA` is unset).
pub fn resolve_legacy_db_path() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join(LEGACY_APP_FOLDER).join(LEGACY_DB_FILENAME)
}

fn append_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut os: OsString = path.as_os_str().to_os_string();
    os.push(suffix);
    PathBuf::from(os)
}

/// Safely copies a legacy database into `new_db` via an atomic same-folder temp file
/// + rename, leaving `legacy_db` completely untouched as a backup.
///
/// Never overwrites `new_db` if it already exists.
pub fn migrate_legacy_db_if_needed(
    legacy_db: &Path,
    new_db: &Path,
) -> Result<LegacyMigrationOutcome, LegacyMigrationError> {
    if new_db.exists() {
        return Ok(LegacyMigrationOutcome::TargetAlreadyExists);
    }
    if !legacy_db.is_file() {
        return Ok(LegacyMigrationOutcome::NoLegacyDb);
    }

    if let Some(parent) = new_db.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }

    let tmp_db = append_suffix(new_db, &format!(".migrate.{}.tmp", std::process::id()));
    let tmp_wal = append_suffix(&tmp_db, "-wal");
    let tmp_shm = append_suffix(&tmp_db, "-shm");

    let cleanup_tmp = || {
        let _ = fs::remove_file(&tmp_db);
        let _ = fs::remove_file(&tmp_wal);
        let _ = fs::remove_file(&tmp_shm);
    };
    cleanup_tmp();

    if let Err(err) = fs::copy(legacy_db, &tmp_db) {
        cleanup_tmp();
        return Err(err.into());
    }

    let legacy_wal = append_suffix(legacy_db, "-wal");
    let legacy_shm = append_suffix(legacy_db, "-shm");
    if legacy_wal.is_file() {
        if let Err(err) = fs::copy(&legacy_wal, &tmp_wal) {
            cleanup_tmp();
            return Err(err.into());
        }
        if legacy_shm.is_file() {
            let _ = fs::copy(&legacy_shm, &tmp_shm);
        }
        let checkpoint_res = (|| -> Result<(), rusqlite::Error> {
            let conn = Connection::open(&tmp_db)?;
            conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")?;
            Ok(())
        })();
        if let Err(err) = checkpoint_res {
            cleanup_tmp();
            return Err(err.into());
        }
        let _ = fs::remove_file(&tmp_wal);
        let _ = fs::remove_file(&tmp_shm);
    }

    if let Err(err) = OpenOptions::new()
        .read(true)
        .write(true)
        .open(&tmp_db)
        .and_then(|f| f.sync_all())
    {
        cleanup_tmp();
        return Err(err.into());
    }

    if new_db.exists() {
        cleanup_tmp();
        return Ok(LegacyMigrationOutcome::TargetAlreadyExists);
    }

    if let Err(err) = fs::rename(&tmp_db, new_db) {
        cleanup_tmp();
        return Err(err.into());
    }

    Ok(LegacyMigrationOutcome::Migrated)
}
