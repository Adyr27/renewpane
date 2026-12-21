use std::path::PathBuf;

use renewpane_core::catalog::services::CatalogRegistry;
use renewpane_core::domain::ids::{IsoDate, IsoTimestamp};
use renewpane_core::domain::settings::{OnboardingStep, UserSettings};
use renewpane_core::fx::convert::FxRateSnapshot;
use renewpane_core::storage::migrations::LATEST_SCHEMA_VERSION;
use renewpane_core::storage::sqlite_repo::SqliteRepo;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::engine::{close_engine, lock_engine_slot, Engine, EngineMode};
use crate::error::FfiError;
use crate::fixtures::{seed_rich_fixture, seed_stress_fixture};
use crate::handlers;
use crate::ABI_VERSION;

#[derive(Debug, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
enum InitReq {
    #[serde(rename_all = "camelCase")]
    File {
        db_path: String,
        catalog_cache_path: Option<String>,
    },
    #[serde(rename_all = "camelCase")]
    Screenshot {
        #[serde(default = "default_fixture")]
        fixture: String,
        today: String,
    },
}

fn default_fixture() -> String {
    "rich".to_string()
}

fn init_engine(req_json: &str) -> Result<Value, FfiError> {
    let req: InitReq = serde_json::from_str(req_json)?;
    close_engine();

    let now = IsoTimestamp::now();

    let (engine, is_fresh) = match req {
        InitReq::File {
            db_path,
            catalog_cache_path,
        } => {
            if db_path.trim().is_empty() {
                return Err(FfiError::invalid("Database path is required."));
            }
            let repo = SqliteRepo::open(std::path::Path::new(db_path.trim()))?;
            let cache_path = catalog_cache_path
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .map(PathBuf::from);
            let catalog = match &cache_path {
                Some(p) => CatalogRegistry::load_or_embedded(p),
                None => CatalogRegistry::embedded(),
            };
            let fx = repo
                .load_fx_cache()?
                .unwrap_or_else(FxRateSnapshot::bundled);
            let (settings, is_fresh) = match repo.load_user_settings()? {
                Some(s) => (s, false),
                None => {
                    let s = UserSettings::default_new(now);
                    repo.save_user_settings(&s)?;
                    (s, true)
                }
            };
            (
                Engine {
                    repo,
                    catalog,
                    catalog_cache_path: cache_path,
                    fx,
                    settings,
                    mode: EngineMode::File,
                },
                is_fresh,
            )
        }
        InitReq::Screenshot { fixture, today } => {
            let today_date = IsoDate::parse(&today)?;
            let repo = SqliteRepo::open_in_memory()?;
            let catalog = CatalogRegistry::embedded();
            let fx = FxRateSnapshot::bundled();
            let mut settings = UserSettings::default_new(now);
            settings.onboarding_step = OnboardingStep::Completed;
            repo.save_user_settings(&settings)?;

            let subs = match fixture.as_str() {
                "stress" => seed_stress_fixture(today_date, now),
                "rich" => seed_rich_fixture(today_date, now),
                _ => return Err(FfiError::invalid("Unknown screenshot fixture.")),
            };
            for sub in &subs {
                repo.upsert_subscription(sub)?;
            }

            (
                Engine {
                    repo,
                    catalog,
                    catalog_cache_path: None,
                    fx,
                    settings,
                    mode: EngineMode::Screenshot,
                },
                false,
            )
        }
    };

    let mut guard = lock_engine_slot();
    *guard = Some(engine);

    Ok(json!({
        "schemaVersion": LATEST_SCHEMA_VERSION,
        "isFreshInstall": is_fresh,
        "coreVersion": env!("CARGO_PKG_VERSION"),
        "abi": ABI_VERSION,
    }))
}

pub fn dispatch(method: &str, req: &str) -> Result<Value, FfiError> {
    match method {
        "engine.init" => init_engine(req),
        "engine.close" => {
            close_engine();
            Ok(json!({}))
        }
        "settings.get" => handlers::settings::get(req),
        "settings.update" => handlers::settings::update(req),
        "onboarding.set" => handlers::onboarding::set(req),
        "onboarding.loadSamples" => handlers::onboarding::load_samples(req),
        "onboarding.clearSamples" => handlers::onboarding::clear_samples(req),
        "subs.list" => handlers::subs::list(req),
        "subs.upsert" => handlers::subs::upsert(req),
        "subs.delete" => handlers::subs::delete(req),
        "subs.queueCancel" => handlers::subs::queue_cancel(req),
        "subs.markCancelled" => handlers::subs::mark_cancelled(req),
        "subs.convertTrial" => handlers::subs::convert_trial(req),
        "subs.reactivate" => handlers::subs::reactivate(req),
        "dashboard.home" => handlers::dashboard::home(req),
        "calendar.month" => handlers::calendar::month(req),
        "bills.list" => handlers::bills::list(req),
        "payday.split" => handlers::payday::split(req),
        "catalog.search" => handlers::catalog::search(req),
        "catalog.service" => handlers::catalog::service(req),
        "catalog.icons" => handlers::catalog::icons(req),
        "catalog.applyRemote" => handlers::catalog::apply_remote(req),
        "fx.get" => handlers::fx::get(req),
        "fx.applyRemote" => handlers::fx::apply_remote(req),
        "currencies.list" => handlers::fx::list_currencies(req),
        "backup.export" => handlers::backup::export_backup(req),
        "backup.import" => handlers::backup::import_backup(req),
        "crypto.generateKey" => handlers::crypto::generate_key(req),
        "crypto.validateKey" => handlers::crypto::validate_key(req),
        "crypto.verifyWords" => handlers::crypto::verify_words(req),
        "vault.exportEncrypted" => handlers::crypto::export_encrypted(req),
        "vault.importAuto" => handlers::crypto::import_auto(req),
        "sync.wifi.startHost" => handlers::sync::wifi_start_host(req),
        "sync.wifi.pollHost" => handlers::sync::wifi_poll_host(req),
        "sync.wifi.stopHost" => handlers::sync::wifi_stop_host(req),
        "sync.wifi.join" => handlers::sync::wifi_join(req),
        "sync.folder.mergeBytes" => handlers::sync::folder_merge_bytes(req),
        "sync.webdav.validateUrl" => handlers::sync::webdav_validate_url(req),
        "sync.webdav.syncNow" => handlers::sync::webdav_sync_now(req),
        "alerts.plan" => handlers::alerts::plan(req),
        "alerts.ack" => handlers::alerts::ack(req),
        "update.parseLocation" => handlers::update::parse_location(req),
        "net.check" => handlers::net::check(req),
        "url.validateCancel" => handlers::net::validate_cancel(req),
        _ => Err(FfiError::unknown_method()),
    }
}
