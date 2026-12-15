use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

use renewpane_core::catalog::services::CatalogRegistry;
use renewpane_core::domain::settings::UserSettings;
use renewpane_core::fx::convert::FxRateSnapshot;
use renewpane_core::storage::sqlite_repo::SqliteRepo;

use crate::error::FfiError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineMode {
    File,
    Screenshot,
}

pub struct Engine {
    pub repo: SqliteRepo,
    pub catalog: CatalogRegistry,
    pub catalog_cache_path: Option<PathBuf>,
    pub fx: FxRateSnapshot,
    pub settings: UserSettings,
    pub mode: EngineMode,
}

static ENGINE: Mutex<Option<Engine>> = Mutex::new(None);

pub fn lock_engine_slot() -> MutexGuard<'static, Option<Engine>> {
    ENGINE.lock().unwrap_or_else(|p| p.into_inner())
}

pub fn with_engine<T>(f: impl FnOnce(&mut Engine) -> Result<T, FfiError>) -> Result<T, FfiError> {
    let mut guard = lock_engine_slot();
    let engine = guard.as_mut().ok_or_else(FfiError::not_initialized)?;
    f(engine)
}

pub fn close_engine() {
    let mut guard = lock_engine_slot();
    *guard = None;
}
