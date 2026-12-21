#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod glass;
mod keyring_store;
mod message;
mod platform;
mod screenshot_suite;
mod theme;
mod ui;

use std::time::{Duration, Instant};

use iced::{window, Size};
use renewpane_core::catalog::brand_icons::{BRAND_ICONS, CUSTOM_ICONS};
use renewpane_core::catalog::services::CatalogRegistry;
use renewpane_core::domain::settings::{
    GlassAccentId, GlassPresetId, GlassUniformConfig, QualityTierOverride,
};
use renewpane_core::fx::currencies::CURRENCIES;
use renewpane_core::storage::sqlite_repo::SqliteRepo;

use crate::app::AppState;
use crate::glass::pacer::{FramePacer, PacerState};
use crate::glass::pipeline::{FROSTED_LITE_WGSL, LIQUID_GLASS_WGSL};
use crate::glass::quality::{EffectiveQualityTier, HardwareSignals, QualityLadder};
use crate::glass::spring::Spring1D;
use crate::glass::uniforms::{GlassCardUniforms, GlassUniforms};

fn run_smoke_test() -> Result<(), String> {
    let repo = SqliteRepo::open_in_memory().map_err(|e| format!("sqlite open failed: {e}"))?;
    let ver = repo
        .schema_version()
        .map_err(|e| format!("schema_version failed: {e}"))?;
    if ver < 5 {
        return Err(format!("unexpected schema version (expected >= 5): {ver}"));
    }
    let catalog = CatalogRegistry::embedded();
    if catalog.services().len() < 80
        || BRAND_ICONS.len() != 87
        || CUSTOM_ICONS.len() != 40
        || CURRENCIES.len() != 160
    {
        return Err(format!(
            "catalog/currency parity mismatch: services={}, brand_icons={}, custom_icons={}, currencies={}",
            catalog.services().len(),
            BRAND_ICONS.len(),
            CUSTOM_ICONS.len(),
            CURRENCIES.len()
        ));
    }
    if std::mem::size_of::<GlassUniforms>() != 112 {
        return Err("GlassUniforms size mismatch".to_string());
    }
    if std::mem::size_of::<GlassCardUniforms>() != 144 {
        return Err("GlassCardUniforms size mismatch".to_string());
    }
    if !LIQUID_GLASS_WGSL.contains("fn fs_main") || !FROSTED_LITE_WGSL.contains("fn fs_main") {
        return Err("WGSL shaders missing entry point".to_string());
    }
    let _u = GlassUniforms::from_config(
        GlassPresetId::LiquidGlass,
        &GlassUniformConfig::default(),
        GlassAccentId::ClearGlass,
        [1180.0, 740.0],
        [590.0, 370.0],
        12.0,
        0.0,
        0.0,
        true,
        false,
        true,
        1,
        false,
    );
    let ladder = QualityLadder::new(QualityTierOverride::Auto, HardwareSignals::default());
    if ladder.effective_tier() != EffectiveQualityTier::Tier1Full {
        return Err("unexpected initial quality tier".to_string());
    }
    let t0 = Instant::now();
    let mut pacer = FramePacer::new(t0);
    pacer.tick(t0 + Duration::from_millis(10), false, false);
    pacer.tick(t0 + Duration::from_millis(300), false, false);
    if pacer.state() != PacerState::IdleSleep {
        return Err("FramePacer failed to enter IdleSleep".to_string());
    }
    let mut s = Spring1D::pill_morph(0.0, false);
    s.set_target(1.0);
    s.snap_immediate(1.0);
    if !s.is_settled() {
        return Err("Spring1D snap_immediate failed".to_string());
    }
    println!(
        "Renewpane --smoke-test PASS | schema v{ver} | {} services | {} icons ({} brand + {} custom) | {} currencies | GlassUniforms 112B | GlassCardUniforms 144B",
        catalog.services().len(),
        BRAND_ICONS.len() + CUSTOM_ICONS.len(),
        BRAND_ICONS.len(),
        CUSTOM_ICONS.len(),
        CURRENCIES.len()
    );
    Ok(())
}

fn parse_screenshot_suite_arg() -> Option<std::path::PathBuf> {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--screenshot-suite" {
            let dir = args.next().unwrap_or_else(|| "screenshots".to_string());
            return Some(std::path::PathBuf::from(dir));
        }
        if let Some(rest) = arg.strip_prefix("--screenshot-suite=") {
            let dir = if rest.is_empty() { "screenshots" } else { rest };
            return Some(std::path::PathBuf::from(dir));
        }
    }
    None
}

fn main() -> iced::Result {
    if std::env::args().any(|arg| arg == "--smoke-test") {
        if let Err(err) = run_smoke_test() {
            eprintln!("Renewpane --smoke-test FAIL: {err}");
            std::process::exit(1);
        }
        return Ok(());
    }

    let screenshot_dir = parse_screenshot_suite_arg();
    if screenshot_dir.is_none() {
        crate::platform::updater::spawn_old_exe_cleanup_on_boot();
    }

    iced::application("Renewpane", AppState::update, AppState::view)
        .style(AppState::appearance)
        .subscription(AppState::subscription)
        .window(window::Settings {
            size: Size::new(1280.0, 800.0),
            min_size: Some(Size::new(1020.0, 680.0)),
            decorations: false,
            transparent: true,
            ..Default::default()
        })
        .run_with(move || AppState::boot_with_screenshot_dir(screenshot_dir))
}
