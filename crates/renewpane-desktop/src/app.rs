use std::time::{Duration, Instant};

use chrono::{Datelike, Local, Utc};
use iced::keyboard;
use iced::widget::{container, shader, stack, text, text_input, Space};
use iced::{window, Element, Length, Size, Subscription as IcedSub, Task};
use renewpane_core::catalog::brand_icons::default_icon_slug_for_category;
use renewpane_core::catalog::services::{
    resolve_default_catalog_cache_path, CatalogRegistry, REMOTE_CATALOG_URL,
};
use renewpane_core::crypto::{
    generate_qr_svg, generate_recovery_mnemonic, parse_recovery_mnemonic,
    verification_challenge_indices, verify_recovery_words,
};
use renewpane_core::domain::ids::{
    HexColor, IsoCurrencyCode, IsoDate, IsoTimestamp, PositiveHourlyRateMinor, ServiceSlug,
    SubscriptionId,
};
use renewpane_core::domain::samples::{is_sample_bill, sample_bill_uuid_ids, sample_bills};
use renewpane_core::domain::settings::{
    AppCloseBehavior, GlassAccentId, GlassPresetSpec, LegacyThemeWire, OnboardingStep,
    SurfaceStyle, TextScale, ThemeMode, UserSettings, DEFAULT_SUPPORT_URL,
};
use renewpane_core::domain::subscription::{Subscription, SubscriptionStatus};
use renewpane_core::domain::trial_fuse::{mark_subscription_cancelled, queue_subscription_cancel};
use renewpane_core::export::backup_json::{
    export_backup_json, import_and_merge_backup, MAX_BACKUP_FILE_BYTES,
};
use renewpane_core::export::ics::generate_ics_calendar;
use renewpane_core::fx::convert::{format_minor_amount, FxRateSnapshot};
use renewpane_core::fx::staleness::{derive_fx_staleness, FxStalenessState};
use renewpane_core::net::catalog_client::{fetch_remote_catalog_conditional, CatalogFetchOutcome};
use renewpane_core::net::fx_client::fetch_daily_fx;
use renewpane_core::net::guard::NetworkGuard;
use renewpane_core::net::updater::{
    check_for_update, download_and_verify_update, SemVer, UpdateCheckOutcome,
    GITHUB_LATEST_RELEASE_URL,
};
use renewpane_core::parser::quick_parse::{
    parse_quick_input_with_registry, ParsedSubscriptionDraft,
};
use renewpane_core::ports::AutoStartManager;
use renewpane_core::storage::legacy_migration::{
    migrate_legacy_db_if_needed, resolve_legacy_db_path,
};
use renewpane_core::storage::sqlite_repo::{resolve_default_db_path, SqliteRepo};
use renewpane_core::sync::folder::{sync_vault_file, VAULT_FILE_NAME};
use renewpane_core::sync::merge::merge_vault_snapshots;
use renewpane_core::sync::payload::{
    build_vault_payload_from_repo, parse_auto_import, seal_vault_payload,
};
use renewpane_core::sync::webdav::{sync_webdav, validate_webdav_url};
use renewpane_core::sync::wifi::{join_wifi_sync, start_wifi_host, WifiHostHandle, WifiHostState};

use crate::keyring_store::KeyringCredentialStore;

use crate::glass::pacer::FramePacer;
use crate::glass::pipeline::LiquidGlassProgram;
use crate::glass::quality::{EffectiveQualityTier, QualityLadder};
use crate::glass::spring::Spring1D;
use crate::glass::uniforms::{GlassCardUniforms, GlassElevation, GlassUniforms};
use crate::message::{Message, SettingsTab};
use crate::platform::autostart::WindowsAutoStart;
use crate::platform::hotkey::{format_recorded_hotkey, HotkeyBridge};
use crate::platform::toast::{drain_toast_snooze_requests, run_due_toast_checks};
use crate::platform::tray::{TrayAction, TrayBridge};
use crate::platform::updater::{
    apply_verified_update_and_restart, check_exe_dir_writable, friendly_update_error,
    staging_path_for_current_exe,
};
use crate::platform::window_win32::{
    open_safe_url, query_hardware_signals, query_reduced_motion, query_system_is_light,
};
use crate::screenshot_suite::{
    composite_premul_over_studio_backdrop, seed_preview_subscriptions, write_rgba_png,
    ScreenshotRunner,
};
use crate::theme::presets::ResolvedTheme;
use crate::ui::add_bill::{
    default_due_date_for_selection, update_iso_date_part, view_add_bill_modal, AddBillModalState,
    AddBillStep, SchedulePreset,
};
use crate::ui::cockpit::view_cockpit;
use crate::ui::mini_radar::view_mini_radar;
use crate::ui::settings::{view_settings, CatalogRefreshUiState, SyncUiState};
use crate::ui::titlebar::{quick_input_id, view_titlebar};
use crate::ui::tutorial::view_onboarding_overlay;
use crate::ui::update_banner::{view_update_banner, UpdateUiState};

pub struct AppState {
    repo: SqliteRepo,
    settings: UserSettings,
    subs: Vec<Subscription>,
    catalog: CatalogRegistry,
    catalog_refresh_state: CatalogRefreshUiState,
    fx: FxRateSnapshot,
    fx_staleness: FxStalenessState,
    network_guard: NetworkGuard,
    autostart: WindowsAutoStart,
    tray: TrayBridge,
    hotkey: HotkeyBridge,
    quality_ladder: QualityLadder,
    pacer: FramePacer,
    radar_sweep_spring: Spring1D,
    cursor_x: Spring1D,
    cursor_y: Spring1D,
    reduced_motion: bool,
    system_is_light: bool,
    start_instant: Instant,
    viewport_size: [f32; 2],

    cal_year: i32,
    cal_month: u32,
    selected_day: Option<u32>,
    quick_input: String,
    quick_preview: Option<ParsedSubscriptionDraft>,
    add_bill_modal: Option<AddBillModalState>,
    settings_open: bool,
    settings_tab: SettingsTab,
    settings_advanced_open: bool,
    sync_advanced_open: bool,
    mini_radar_mode: bool,
    show_all_radar: bool,
    expanded_sub_menu: Option<SubscriptionId>,

    currency_search: String,
    hourly_rate_input: String,
    recording_hotkey: bool,

    update_state: UpdateUiState,
    last_defused_backup: Option<Subscription>,
    status_banner: Option<String>,
    sync_ui: SyncUiState,
    wifi_host_handle: Option<WifiHostHandle>,
    screenshot_runner: Option<ScreenshotRunner>,
}

impl AppState {
    #[allow(dead_code)]
    pub fn boot() -> (Self, Task<Message>) {
        Self::boot_with_screenshot_dir(None)
    }

    pub fn boot_with_screenshot_dir(
        screenshot_dir: Option<std::path::PathBuf>,
    ) -> (Self, Task<Message>) {
        let now_utc = Utc::now();
        let today_local = Local::now().date_naive();
        let now_ts = IsoTimestamp::from_utc(now_utc);
        let is_screenshot_mode = screenshot_dir.is_some();
        let repo = if is_screenshot_mode {
            SqliteRepo::open_in_memory().expect("in-memory sqlite")
        } else {
            let db_path = resolve_default_db_path();
            let legacy_db_path = resolve_legacy_db_path();
            let _ = migrate_legacy_db_if_needed(&legacy_db_path, &db_path);
            SqliteRepo::open(&db_path)
                .unwrap_or_else(|_| SqliteRepo::open_in_memory().expect("in-memory sqlite"))
        };

        let mut settings = repo.load_user_settings().ok().flatten().unwrap_or_else(|| {
            let s = UserSettings::default_new(now_ts);
            let _ = repo.save_user_settings(&s);
            s
        });

        let catalog = if is_screenshot_mode {
            CatalogRegistry::embedded()
        } else {
            CatalogRegistry::load_or_embedded(&resolve_default_catalog_cache_path())
        };

        let subs = if is_screenshot_mode {
            settings.onboarding_step = OnboardingStep::Completed;
            settings.theme_mode = ThemeMode::Dark;
            settings.surface_style = SurfaceStyle::LiquidGlass;
            let spec = GlassPresetSpec::resolve(false, SurfaceStyle::LiquidGlass);
            settings.glass_preset = spec.id;
            settings.glass_uniforms = (&spec).into();
            settings.glass_accent = GlassAccentId::ClearGlass;
            settings.radar_backdrop = false;
            settings.privacy_frost = false;
            settings.text_scale = TextScale::Normal;
            let seeded = seed_preview_subscriptions(now_utc);
            for s in &seeded {
                let _ = repo.upsert_subscription(s);
            }
            seeded
        } else {
            repo.list_active_subscriptions().unwrap_or_default()
        };

        let system_is_light = query_system_is_light();

        let mut sync_ui = SyncUiState {
            webdav_url: settings.webdav_url.clone().unwrap_or_default(),
            webdav_username: settings.webdav_username.clone().unwrap_or_default(),
            ..SyncUiState::default()
        };
        if !is_screenshot_mode {
            sync_ui.has_saved_key = KeyringCredentialStore::load_recovery_mnemonic()
                .ok()
                .flatten()
                .is_some();
            if let Ok(Some(pw)) = KeyringCredentialStore::load_webdav_password() {
                sync_ui.webdav_password = pw.to_string();
            }
        }

        let fx = repo
            .load_fx_cache()
            .ok()
            .flatten()
            .unwrap_or_else(FxRateSnapshot::bundled);
        let fx_staleness = derive_fx_staleness(&fx, now_utc, settings.strict_offline);

        let hw_signals = query_hardware_signals();
        let reduced_motion = query_reduced_motion();
        let quality_ladder = QualityLadder::new(settings.quality_tier_override, hw_signals);

        let tray = if is_screenshot_mode {
            TrayBridge::disabled()
        } else {
            TrayBridge::new(settings.strict_offline)
        };
        let hotkey = if is_screenshot_mode {
            HotkeyBridge::disabled()
        } else {
            HotkeyBridge::new(&settings.global_hotkey)
        };
        let now_inst = Instant::now();

        let mut radar_sweep = Spring1D::from_damping_response(1.0, 0.65, 0.0, reduced_motion);
        radar_sweep.set_target(1.0);

        let hourly_rate_input = settings
            .synced
            .hours_of_work
            .hourly_rate_minor
            .map(|r| format!("{:.2}", r.get() as f64 / 100.0))
            .unwrap_or_default();

        if !is_screenshot_mode {
            let _ = run_due_toast_checks(
                &repo,
                &subs,
                now_utc,
                settings.quiet_hours_start.as_deref(),
                settings.quiet_hours_end.as_deref(),
            );
        }

        let should_auto_check_updates =
            !is_screenshot_mode && settings.auto_check_updates && !settings.strict_offline;

        let autostart = WindowsAutoStart;
        if !is_screenshot_mode {
            autostart.migrate_legacy_if_present();
        }

        let state = Self {
            repo,
            settings,
            subs,
            catalog,
            catalog_refresh_state: CatalogRefreshUiState::Idle,
            fx,
            fx_staleness,
            network_guard: NetworkGuard::new().expect("network guard"),
            autostart,
            tray,
            hotkey,
            quality_ladder,
            pacer: FramePacer::new(now_inst),
            radar_sweep_spring: radar_sweep,
            cursor_x: Spring1D::cursor_smooth(640.0, reduced_motion),
            cursor_y: Spring1D::cursor_smooth(400.0, reduced_motion),
            reduced_motion,
            system_is_light,
            start_instant: now_inst,
            viewport_size: [1280.0, 800.0],
            cal_year: today_local.year(),
            cal_month: today_local.month(),
            selected_day: Some(today_local.day()),
            quick_input: String::new(),
            quick_preview: None,
            add_bill_modal: None,
            settings_open: false,
            settings_tab: SettingsTab::General,
            settings_advanced_open: false,
            sync_advanced_open: false,
            mini_radar_mode: false,
            show_all_radar: false,
            expanded_sub_menu: None,
            currency_search: String::new(),
            hourly_rate_input,
            recording_hotkey: false,
            update_state: UpdateUiState::Idle,
            last_defused_backup: None,
            status_banner: None,
            sync_ui,
            wifi_host_handle: None,
            screenshot_runner: screenshot_dir.map(ScreenshotRunner::new),
        };

        let boot_task = if state.screenshot_runner.is_some() {
            Task::perform(
                async {
                    tokio::time::sleep(Duration::from_millis(380)).await;
                },
                |_| Message::ScreenshotWaitDone,
            )
        } else if should_auto_check_updates {
            Task::done(Message::CheckForUpdatesBackground)
        } else {
            Task::none()
        };

        (state, boot_task)
    }

    fn resolved_is_light(&self) -> bool {
        match self.settings.theme_mode {
            ThemeMode::Light => true,
            ThemeMode::Dark => false,
            ThemeMode::System => self.system_is_light,
        }
    }

    fn apply_appearance_defaults(&mut self) {
        let is_light = self.resolved_is_light();
        let spec = GlassPresetSpec::resolve(is_light, self.settings.surface_style);
        self.settings.glass_preset = spec.id;
        self.settings.glass_uniforms = (&spec).into();
        self.settings.synced.theme = self
            .settings
            .theme_mode
            .to_legacy_wire(self.system_is_light);
    }

    fn stop_wifi_host(&mut self) {
        if let Some(mut handle) = self.wifi_host_handle.take() {
            handle.stop();
        }
        self.sync_ui.wifi_host_qr_handle = None;
        self.sync_ui.wifi_host_uri = None;
        self.sync_ui.wifi_host_addr = None;
        self.sync_ui.wifi_host_status.clear();
    }

    fn persist_settings(&mut self) {
        let now = IsoTimestamp::from_utc(Utc::now());
        self.settings.synced.updated_at = now;
        self.settings.settings_updated_at_ms = now.as_utc().timestamp_millis();
        let _ = self.repo.save_user_settings(&self.settings);
    }

    fn set_strict_offline(&mut self, on: bool) {
        self.settings.strict_offline = on;
        self.tray.set_strict_offline(on);
        self.fx_staleness = derive_fx_staleness(&self.fx, Utc::now(), on);
        if on {
            self.catalog_refresh_state = CatalogRefreshUiState::BlockedOffline;
            self.update_state = UpdateUiState::Idle;
            self.stop_wifi_host();
        } else {
            self.catalog_refresh_state = CatalogRefreshUiState::Idle;
        }
        self.persist_settings();
    }

    fn trigger_radar_sweep(&mut self) {
        if !self.reduced_motion {
            self.radar_sweep_spring.snap_immediate(0.0);
            self.radar_sweep_spring.set_target(1.0);
            self.pacer.wake(Instant::now());
        }
    }

    fn reload_subs(&mut self) {
        self.subs = self.repo.list_active_subscriptions().unwrap_or_default();
    }

    fn current_semver() -> SemVer {
        SemVer::parse_stable(env!("CARGO_PKG_VERSION")).unwrap_or(SemVer {
            major: 1,
            minor: 3,
            patch: 0,
        })
    }

    fn spawn_update_check(&mut self, manual: bool) -> Task<Message> {
        if self.settings.strict_offline {
            if manual {
                self.update_state = UpdateUiState::Failed {
                    message: "Offline Mode is on. Turn it off in Settings to check for updates."
                        .to_string(),
                    release_url: None,
                    manual: true,
                };
            }
            return Task::none();
        }
        self.update_state = UpdateUiState::Checking { manual };
        let guard = self.network_guard.clone();
        let strict = self.settings.strict_offline;
        let current = Self::current_semver();
        Task::perform(
            async move {
                check_for_update(&guard, strict, current)
                    .await
                    .map_err(|e| friendly_update_error(&e))
            },
            move |result| Message::UpdateCheckFinished { manual, result },
        )
    }

    fn spawn_catalog_refresh(&mut self) -> Task<Message> {
        if self.settings.strict_offline {
            self.catalog_refresh_state = CatalogRefreshUiState::BlockedOffline;
            return Task::none();
        }
        self.catalog_refresh_state = CatalogRefreshUiState::Refreshing;
        let guard = self.network_guard.clone();
        let strict = self.settings.strict_offline;
        Task::perform(
            async move {
                match fetch_remote_catalog_conditional(&guard, strict, REMOTE_CATALOG_URL, None)
                    .await
                {
                    Ok(CatalogFetchOutcome::Updated { json, .. }) => Ok(json),
                    Ok(CatalogFetchOutcome::NotModified) => Ok(String::new()),
                    Err(e) => Err(e.to_string()),
                }
            },
            Message::CatalogRefreshed,
        )
    }

    fn spawn_fx_refresh(&mut self) -> Task<Message> {
        if self.settings.strict_offline {
            self.fx_staleness = FxStalenessState::RefreshBlockedStrictOffline;
            return Task::none();
        }
        self.fx_staleness = FxStalenessState::Refreshing;
        let guard = self.network_guard.clone();
        let strict = self.settings.strict_offline;
        Task::perform(
            async move {
                fetch_daily_fx(&guard, strict, IsoTimestamp::from_utc(Utc::now()))
                    .await
                    .map_err(|e| e.to_string())
            },
            Message::FxRefreshed,
        )
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        let now_inst = Instant::now();
        match message {
            Message::DragWindow => {
                return window::get_latest().and_then(window::drag);
            }
            Message::MinimizeWindow => {
                return window::get_latest().and_then(|id| window::minimize(id, true));
            }
            Message::ToggleMaximizeWindow => {
                return window::get_latest().and_then(window::toggle_maximize);
            }
            Message::CloseRequested => {
                if self.settings.close_behavior == AppCloseBehavior::Quit {
                    return iced::exit();
                } else {
                    return window::get_latest()
                        .and_then(|id| window::change_mode(id, window::Mode::Hidden));
                }
            }
            Message::WindowMovedOrCursor(pt) => {
                if !self.reduced_motion
                    && self.settings.glass_uniforms.cursor_track
                    && ((pt.x - self.cursor_x.target).abs() >= 1.0
                        || (pt.y - self.cursor_y.target).abs() >= 1.0)
                {
                    self.cursor_x.set_target(pt.x);
                    self.cursor_y.set_target(pt.y);
                    self.pacer.wake(now_inst);
                }
            }
            Message::WindowResized(size) => {
                self.viewport_size = [size.width.max(1.0), size.height.max(1.0)];
            }
            Message::FrameTick(t) => {
                let was_active =
                    matches!(self.pacer.state(), crate::glass::pacer::PacerState::Active);
                let any_active = !self.radar_sweep_spring.is_settled()
                    || !self.cursor_x.is_settled()
                    || !self.cursor_y.is_settled();
                let dt = self.pacer.tick(t, any_active, false);
                if was_active && dt < 0.045 && self.screenshot_runner.is_none() {
                    self.quality_ladder.record_frame_ms(dt * 1000.0);
                }
                self.radar_sweep_spring.step(dt);
                self.cursor_x.step(dt);
                self.cursor_y.step(dt);
            }
            Message::PlatformPollTick => {
                if drain_toast_snooze_requests(&self.repo, Utc::now()) > 0 {
                    self.status_banner = Some("Alert snoozed for 24h.".to_string());
                }
                if self.hotkey.poll_pressed() {
                    self.mini_radar_mode = !self.mini_radar_mode;
                    self.pacer.wake(now_inst);
                    let target_size = if self.mini_radar_mode {
                        Size::new(400.0, 480.0)
                    } else {
                        Size::new(1280.0, 800.0)
                    };
                    return window::get_latest().and_then(move |id| {
                        Task::batch([
                            window::change_mode(id, window::Mode::Windowed),
                            window::resize(id, target_size),
                        ])
                    });
                }
                for action in self.tray.poll_actions() {
                    match action {
                        TrayAction::ToggleMiniRadar => {
                            self.mini_radar_mode = !self.mini_radar_mode;
                            let target_size = if self.mini_radar_mode {
                                Size::new(400.0, 480.0)
                            } else {
                                Size::new(1280.0, 800.0)
                            };
                            return window::get_latest().and_then(move |id| {
                                Task::batch([
                                    window::change_mode(id, window::Mode::Windowed),
                                    window::resize(id, target_size),
                                ])
                            });
                        }
                        TrayAction::OpenCockpit => {
                            self.mini_radar_mode = false;
                            return window::get_latest().and_then(|id| {
                                Task::batch([
                                    window::change_mode(id, window::Mode::Windowed),
                                    window::resize(id, Size::new(1280.0, 800.0)),
                                ])
                            });
                        }
                        TrayAction::QuickAdd => {
                            self.mini_radar_mode = false;
                            return Task::batch([
                                window::get_latest()
                                    .and_then(|id| window::change_mode(id, window::Mode::Windowed)),
                                text_input::focus(quick_input_id()),
                            ]);
                        }
                        TrayAction::ToggleStrictOffline => {
                            let next = !self.settings.strict_offline;
                            self.set_strict_offline(next);
                        }
                        TrayAction::Quit => return iced::exit(),
                    }
                }
            }
            Message::ToastCheckTick => {
                let _ = run_due_toast_checks(
                    &self.repo,
                    &self.subs,
                    Utc::now(),
                    self.settings.quiet_hours_start.as_deref(),
                    self.settings.quiet_hours_end.as_deref(),
                );
            }
            Message::FocusQuickInput => {
                return text_input::focus(quick_input_id());
            }
            Message::QuickInputChanged(val) => {
                let today = IsoDate::from_naive(Local::now().date_naive());
                self.quick_preview = parse_quick_input_with_registry(
                    &val,
                    &self.catalog,
                    &self.fx,
                    self.settings.synced.home_currency,
                    today,
                )
                .ok();
                self.quick_input = val;
            }
            Message::QuickInputSubmit => {
                let today = IsoDate::from_naive(Local::now().date_naive());
                match parse_quick_input_with_registry(
                    &self.quick_input,
                    &self.catalog,
                    &self.fx,
                    self.settings.synced.home_currency,
                    today,
                ) {
                    Ok(draft) => {
                        let now_ts = IsoTimestamp::from_utc(Utc::now());
                        let sub = Subscription {
                            id: SubscriptionId::new_v4(),
                            name: draft.name,
                            service_slug: draft.service_slug,
                            category: draft.category,
                            amount_minor: draft.amount_minor,
                            currency_code: draft.currency_code,
                            cycle: draft.cycle,
                            status: SubscriptionStatus::Active,
                            cancel_url: draft.cancel_url,
                            cancel_steps_hint: draft.cancel_steps_hint,
                            notes: String::new(),
                            brand_color: draft.brand_color,
                            created_at: now_ts,
                            updated_at: now_ts,
                            deleted_at: None,
                        };
                        match self.repo.upsert_subscription(&sub) {
                            Ok(()) => {
                                self.reload_subs();
                                self.quick_input.clear();
                                self.quick_preview = None;
                                self.status_banner = None;
                                self.trigger_radar_sweep();
                            }
                            Err(err) => {
                                self.status_banner = Some(format!("Could not save bill: {err}"));
                            }
                        }
                    }
                    Err(renewpane_core::parser::quick_parse::QuickParseError::Empty) => {}
                    Err(renewpane_core::parser::quick_parse::QuickParseError::InvalidAmount) => {
                        self.status_banner = Some(
                            "Price cannot be negative. Try e.g. Netflix 15.99 monthly.".to_string(),
                        );
                    }
                    Err(renewpane_core::parser::quick_parse::QuickParseError::MissingName) => {
                        self.status_banner = Some(
                            "Please enter a bill name (for example: Rent 1200 monthly)."
                                .to_string(),
                        );
                    }
                }
            }
            Message::ToggleHoursMode => {
                self.settings.synced.hours_of_work.enabled =
                    !self.settings.synced.hours_of_work.enabled;
                if self.settings.synced.hours_of_work.enabled
                    && self
                        .settings
                        .synced
                        .hours_of_work
                        .hourly_rate_minor
                        .is_none()
                {
                    self.settings.synced.hours_of_work.hourly_rate_minor =
                        PositiveHourlyRateMinor::new(2500).ok();
                    self.hourly_rate_input = "25.00".to_string();
                }
                self.persist_settings();
            }
            Message::TogglePrivacyFrost => {
                self.settings.privacy_frost = !self.settings.privacy_frost;
                self.persist_settings();
            }
            Message::PrevMonth => {
                if self.cal_month == 1 {
                    self.cal_month = 12;
                    self.cal_year -= 1;
                } else {
                    self.cal_month -= 1;
                }
                self.trigger_radar_sweep();
            }
            Message::NextMonth => {
                if self.cal_month == 12 {
                    self.cal_month = 1;
                    self.cal_year += 1;
                } else {
                    self.cal_month += 1;
                }
                self.trigger_radar_sweep();
            }
            Message::SelectCalendarDay(day) => {
                self.selected_day = Some(day);
            }
            Message::DefuseTrial(id) => {
                if let Some(sub) = self.subs.iter().find(|s| s.id == id).cloned() {
                    self.last_defused_backup = Some(sub.clone());
                    let updated =
                        mark_subscription_cancelled(&sub, IsoTimestamp::from_utc(Utc::now()));
                    let _ = self.repo.upsert_subscription(&updated);
                    self.reload_subs();
                    self.pacer.wake(now_inst);
                }
            }
            Message::UndoLastDefuse => {
                if let Some(prev) = self.last_defused_backup.take() {
                    let mut restored = prev;
                    restored.updated_at = IsoTimestamp::from_utc(Utc::now());
                    let _ = self.repo.upsert_subscription(&restored);
                    self.reload_subs();
                }
            }
            Message::OpenCancelUrl(raw) => {
                if let Err(err) = open_safe_url(&raw) {
                    self.status_banner = Some(format!("Blocked unsafe link: {err}"));
                }
            }
            Message::QueueCancel(id) => {
                if let Some(sub) = self.subs.iter().find(|s| s.id == id).cloned() {
                    let updated =
                        queue_subscription_cancel(&sub, IsoTimestamp::from_utc(Utc::now()));
                    let _ = self.repo.upsert_subscription(&updated);
                    self.reload_subs();
                }
                self.expanded_sub_menu = None;
            }
            Message::MarkCancelled(id) => {
                if let Some(sub) = self.subs.iter().find(|s| s.id == id).cloned() {
                    let updated =
                        mark_subscription_cancelled(&sub, IsoTimestamp::from_utc(Utc::now()));
                    let _ = self.repo.upsert_subscription(&updated);
                    self.reload_subs();
                }
                self.expanded_sub_menu = None;
            }
            Message::TogglePause(id) => {
                if let Some(mut sub) = self.subs.iter().find(|s| s.id == id).cloned() {
                    let now_ts = IsoTimestamp::from_utc(Utc::now());
                    sub.status = match sub.status {
                        SubscriptionStatus::Paused { .. } => SubscriptionStatus::Active,
                        _ => SubscriptionStatus::Paused { paused_at: now_ts },
                    };
                    sub.updated_at = now_ts;
                    let _ = self.repo.upsert_subscription(&sub);
                    self.reload_subs();
                }
                self.expanded_sub_menu = None;
            }
            Message::DeleteSubscription(id) => {
                let _ = self
                    .repo
                    .soft_delete_subscription(id, IsoTimestamp::from_utc(Utc::now()));
                self.reload_subs();
                self.expanded_sub_menu = None;
            }
            Message::ToggleSubMoreMenu(id) => {
                if self.expanded_sub_menu == Some(id) {
                    self.expanded_sub_menu = None;
                } else {
                    self.expanded_sub_menu = Some(id);
                }
            }
            Message::ToggleShowAllRadar => {
                self.show_all_radar = !self.show_all_radar;
            }

            // Unified "+ Add Bill" Modal
            Message::OpenAddBillModal => {
                let default_due = default_due_date_for_selection(
                    self.cal_year,
                    self.cal_month,
                    self.selected_day,
                );
                self.add_bill_modal = Some(AddBillModalState::new(
                    self.settings.synced.home_currency,
                    default_due,
                ));
                self.settings_open = false;
            }
            Message::OpenEditBillModal(id) => {
                if let Some(sub) = self.subs.iter().find(|s| s.id == id) {
                    self.add_bill_modal = Some(AddBillModalState::for_edit(sub));
                    self.settings_open = false;
                }
            }
            Message::CloseAddBillModal => {
                self.add_bill_modal = None;
            }
            Message::AddBillSearchChanged(q) => {
                if let Some(modal) = &mut self.add_bill_modal {
                    modal.search_query = q;
                }
            }
            Message::AddBillCategorySelected(cat) => {
                if let Some(modal) = &mut self.add_bill_modal {
                    modal.category_filter = cat;
                }
            }
            Message::AddBillStartCustom => {
                let default_due = default_due_date_for_selection(
                    self.cal_year,
                    self.cal_month,
                    self.selected_day,
                );
                if let Some(modal) = &mut self.add_bill_modal {
                    modal.start_custom(self.settings.synced.home_currency, default_due);
                }
            }
            Message::AddBillStartCustomWithName(name) => {
                let default_due = default_due_date_for_selection(
                    self.cal_year,
                    self.cal_month,
                    self.selected_day,
                );
                if let Some(modal) = &mut self.add_bill_modal {
                    modal.start_custom_with_name(
                        name,
                        self.settings.synced.home_currency,
                        default_due,
                    );
                }
            }
            Message::AddBillApplyTemplate(tpl_id) => {
                if let Some(modal) = &mut self.add_bill_modal {
                    modal.draft.apply_real_life_template(tpl_id);
                }
            }
            Message::AddBillSelectProvider(slug) => {
                let default_due = default_due_date_for_selection(
                    self.cal_year,
                    self.cal_month,
                    self.selected_day,
                );
                if let Some(modal) = &mut self.add_bill_modal {
                    modal.select_provider(
                        &slug,
                        &self.catalog,
                        self.settings.synced.home_currency,
                        &self.fx,
                        default_due,
                    );
                }
            }
            Message::AddBillSelectPlan { slug, plan_id } => {
                let default_due = default_due_date_for_selection(
                    self.cal_year,
                    self.cal_month,
                    self.selected_day,
                );
                if let Some(modal) = &mut self.add_bill_modal {
                    modal.select_plan(
                        &slug,
                        &plan_id,
                        &self.catalog,
                        self.settings.synced.home_currency,
                        &self.fx,
                        default_due,
                    );
                }
            }
            Message::AddBillCustomForProvider(slug) => {
                let default_due = default_due_date_for_selection(
                    self.cal_year,
                    self.cal_month,
                    self.selected_day,
                );
                if let Some(modal) = &mut self.add_bill_modal {
                    modal.start_custom_for_provider(
                        &slug,
                        &self.catalog,
                        self.settings.synced.home_currency,
                        default_due,
                    );
                }
            }
            Message::AddBillBack => {
                if let Some(modal) = &mut self.add_bill_modal {
                    if modal.go_back(&self.catalog) {
                        self.add_bill_modal = None;
                    }
                }
            }
            Message::AddBillNameChanged(v) => {
                if let Some(modal) = &mut self.add_bill_modal {
                    modal.draft.name = v;
                    modal.draft.validation_error = None;
                }
            }
            Message::AddBillPriceChanged(v) => {
                if let Some(modal) = &mut self.add_bill_modal {
                    modal.draft.price_input = v;
                    modal.draft.validation_error = None;
                }
            }
            Message::AddBillToggleCurrencyPicker => {
                if let Some(modal) = &mut self.add_bill_modal {
                    modal.draft.currency_picker_open = !modal.draft.currency_picker_open;
                    if modal.draft.currency_picker_open {
                        modal.draft.icon_picker_open = false;
                    }
                }
            }
            Message::AddBillCurrencySearchChanged(v) => {
                if let Some(modal) = &mut self.add_bill_modal {
                    modal.draft.currency_search = v;
                }
            }
            Message::AddBillSelectCurrency(code) => {
                if let Some(modal) = &mut self.add_bill_modal {
                    if let Ok(c) = IsoCurrencyCode::parse(&code) {
                        modal.draft.currency_code = c;
                        modal.draft.currency_picker_open = false;
                        modal.draft.currency_search.clear();
                    }
                }
            }
            Message::AddBillSelectCategory(cat) => {
                if let Some(modal) = &mut self.add_bill_modal {
                    let prev_default = default_icon_slug_for_category(modal.draft.category);
                    let was_default = modal
                        .draft
                        .service_slug
                        .as_ref()
                        .is_some_and(|s| s.as_str() == prev_default);
                    modal.draft.category = cat;
                    if was_default {
                        modal.draft.service_slug =
                            ServiceSlug::parse(default_icon_slug_for_category(cat)).ok();
                    }
                }
            }
            Message::AddBillToggleIconPicker => {
                if let Some(modal) = &mut self.add_bill_modal {
                    modal.draft.icon_picker_open = !modal.draft.icon_picker_open;
                    if modal.draft.icon_picker_open {
                        modal.draft.currency_picker_open = false;
                    }
                }
            }
            Message::AddBillSelectIcon(slug) => {
                if let Some(modal) = &mut self.add_bill_modal {
                    if let Ok(parsed) = ServiceSlug::parse(slug) {
                        modal.draft.service_slug = Some(parsed);
                        modal.draft.icon_picker_open = false;
                    }
                }
            }
            Message::AddBillSelectSchedule(preset) => {
                if let Some(modal) = &mut self.add_bill_modal {
                    modal.draft.schedule_preset = preset;
                    modal.draft.validation_error = None;
                }
            }
            Message::AddBillCustomEveryChanged(v) => {
                if let Some(modal) = &mut self.add_bill_modal {
                    modal.draft.custom_every_input = v;
                    modal.draft.validation_error = None;
                }
            }
            Message::AddBillCustomUnitSelected(u) => {
                if let Some(modal) = &mut self.add_bill_modal {
                    modal.draft.custom_unit = u;
                    modal.draft.validation_error = None;
                }
            }
            Message::AddBillDueDateYear(y) => {
                if let Some(modal) = &mut self.add_bill_modal {
                    modal.draft.due_date_input =
                        update_iso_date_part(&modal.draft.due_date_input, Some(y), None, None);
                    modal.draft.validation_error = None;
                }
            }
            Message::AddBillDueDateMonth(m) => {
                if let Some(modal) = &mut self.add_bill_modal {
                    modal.draft.due_date_input =
                        update_iso_date_part(&modal.draft.due_date_input, None, Some(m), None);
                    modal.draft.validation_error = None;
                }
            }
            Message::AddBillDueDateDay(d) => {
                if let Some(modal) = &mut self.add_bill_modal {
                    modal.draft.due_date_input =
                        update_iso_date_part(&modal.draft.due_date_input, None, None, Some(d));
                    modal.draft.validation_error = None;
                }
            }
            Message::AddBillToggleTrial(on) => {
                if let Some(modal) = &mut self.add_bill_modal {
                    modal.draft.is_trial = on;
                    modal.draft.validation_error = None;
                }
            }
            Message::AddBillSelectTrialEndMode(mode) => {
                if let Some(modal) = &mut self.add_bill_modal {
                    modal.draft.trial_end_mode = mode;
                    modal.draft.validation_error = None;
                }
            }
            Message::AddBillTrialDaysChanged(v) => {
                if let Some(modal) = &mut self.add_bill_modal {
                    modal.draft.trial_days_input = v;
                    modal.draft.validation_error = None;
                }
            }
            Message::AddBillTrialEndYear(y) => {
                if let Some(modal) = &mut self.add_bill_modal {
                    modal.draft.trial_end_date_input = update_iso_date_part(
                        &modal.draft.trial_end_date_input,
                        Some(y),
                        None,
                        None,
                    );
                    modal.draft.validation_error = None;
                }
            }
            Message::AddBillTrialEndMonth(m) => {
                if let Some(modal) = &mut self.add_bill_modal {
                    modal.draft.trial_end_date_input = update_iso_date_part(
                        &modal.draft.trial_end_date_input,
                        None,
                        Some(m),
                        None,
                    );
                    modal.draft.validation_error = None;
                }
            }
            Message::AddBillTrialEndDay(d) => {
                if let Some(modal) = &mut self.add_bill_modal {
                    modal.draft.trial_end_date_input = update_iso_date_part(
                        &modal.draft.trial_end_date_input,
                        None,
                        None,
                        Some(d),
                    );
                    modal.draft.validation_error = None;
                }
            }
            Message::AddBillToggleTrialAutoRenews(auto) => {
                if let Some(modal) = &mut self.add_bill_modal {
                    modal.draft.trial_auto_renews = auto;
                }
            }
            Message::AddBillSelectPostTrialCycle(kind) => {
                if let Some(modal) = &mut self.add_bill_modal {
                    modal.draft.post_trial_cycle = kind;
                }
            }
            Message::AddBillSelectColor(hex) => {
                if let Some(modal) = &mut self.add_bill_modal {
                    modal.draft.brand_color = hex;
                }
            }
            Message::AddBillCancelUrlChanged(v) => {
                if let Some(modal) = &mut self.add_bill_modal {
                    modal.draft.cancel_url_input = v;
                    modal.draft.validation_error = None;
                }
            }
            Message::AddBillNotesChanged(v) => {
                if let Some(modal) = &mut self.add_bill_modal {
                    modal.draft.notes_input = v;
                    modal.draft.validation_error = None;
                }
            }
            Message::AddBillSubmit => {
                let today = IsoDate::from_naive(Local::now().date_naive());
                let now_ts = IsoTimestamp::from_utc(Utc::now());
                if submit_add_bill_modal(&mut self.add_bill_modal, &self.repo, today, now_ts) {
                    self.reload_subs();
                    if self.settings.onboarding_step == OnboardingStep::FirstBill {
                        self.settings.onboarding_step = OnboardingStep::Completed;
                        self.persist_settings();
                    }
                    self.trigger_radar_sweep();
                }
            }

            // Glass & Appearance
            Message::SelectSettingsTab(tab) => {
                self.settings_tab = tab;
            }
            Message::SelectThemeMode(mode) => {
                self.settings.theme_mode = mode;
                self.apply_appearance_defaults();
                self.persist_settings();
                self.pacer.wake(now_inst);
            }
            Message::SelectSurfaceStyle(surface) => {
                self.settings.surface_style = surface;
                self.apply_appearance_defaults();
                self.persist_settings();
                self.pacer.wake(now_inst);
            }
            Message::SelectPreset(id) => {
                let (mode, surface) = id.to_appearance();
                self.settings.theme_mode = mode;
                self.settings.surface_style = surface;
                self.settings.glass_preset = id;
                self.settings.glass_uniforms = (&id.spec()).into();
                self.settings.synced.theme = if id.spec().is_light {
                    LegacyThemeWire::Paper
                } else {
                    LegacyThemeWire::Cockpit
                };
                self.persist_settings();
                self.pacer.wake(now_inst);
            }
            Message::SelectAccent(accent) => {
                self.settings.glass_accent = accent;
                self.persist_settings();
                self.pacer.wake(now_inst);
            }
            Message::ToggleRadarBackdrop(on) => {
                self.settings.radar_backdrop = on;
                self.persist_settings();
                self.pacer.wake(now_inst);
            }
            Message::SetTextScale(scale) => {
                self.settings.text_scale = scale;
                self.persist_settings();
                self.pacer.wake(now_inst);
            }
            Message::SetSmokeAlpha(val) => {
                self.settings.glass_uniforms.smoke_alpha = val.clamp(0.25, 0.92);
                self.persist_settings();
                self.pacer.wake(now_inst);
            }
            Message::SetBlurPx(val) => {
                self.settings.glass_uniforms.blur_px = val.clamp(0.0, 36.0);
                self.persist_settings();
                self.pacer.wake(now_inst);
            }
            Message::SetCornerRadius(val) => {
                self.settings.glass_uniforms.corner_radius = val.clamp(0.0, 28.0);
                self.persist_settings();
                self.pacer.wake(now_inst);
            }
            Message::SetRimIntensity(val) => {
                self.settings.glass_uniforms.rim_intensity = val.clamp(0.0, 1.0);
                self.persist_settings();
                self.pacer.wake(now_inst);
            }
            Message::SetIor(val) => {
                self.settings.glass_uniforms.ior = val.clamp(1.0, 1.55);
                self.persist_settings();
                self.pacer.wake(now_inst);
            }
            Message::ToggleCursorTrack(on) => {
                self.settings.glass_uniforms.cursor_track = on;
                self.persist_settings();
                self.pacer.wake(now_inst);
            }
            Message::ResetActivePreset => {
                self.apply_appearance_defaults();
                self.persist_settings();
                self.pacer.wake(now_inst);
            }

            // Onboarding Setup Guide
            Message::OnboardingNext => {
                self.settings.onboarding_step = self.settings.onboarding_step.next();
                self.persist_settings();
            }
            Message::OnboardingBack => {
                self.settings.onboarding_step = self.settings.onboarding_step.prev();
                self.persist_settings();
            }
            Message::OnboardingSkip => {
                self.settings.onboarding_step = OnboardingStep::Skipped;
                self.persist_settings();
            }
            Message::OnboardingPickCurrency(code) => {
                if let Ok(c) = IsoCurrencyCode::parse(&code) {
                    self.settings.synced.home_currency = c;
                    self.persist_settings();
                }
            }
            Message::OnboardingCurrencySearch(q) => {
                self.currency_search = q;
            }
            Message::OnboardingPickThemeMode(mode) => {
                self.settings.theme_mode = mode;
                self.apply_appearance_defaults();
                self.persist_settings();
                self.pacer.wake(now_inst);
            }
            Message::OnboardingPickSurface(surface) => {
                self.settings.surface_style = surface;
                self.apply_appearance_defaults();
                self.persist_settings();
                self.pacer.wake(now_inst);
            }
            Message::OnboardingPickPreset(id) => {
                let (mode, surface) = id.to_appearance();
                self.settings.theme_mode = mode;
                self.settings.surface_style = surface;
                self.settings.glass_preset = id;
                self.settings.glass_uniforms = (&id.spec()).into();
                self.settings.synced.theme = if id.spec().is_light {
                    LegacyThemeWire::Paper
                } else {
                    LegacyThemeWire::Cockpit
                };
                self.persist_settings();
                self.pacer.wake(now_inst);
            }
            Message::OnboardingPickAccent(accent) => {
                self.settings.glass_accent = accent;
                self.persist_settings();
                self.pacer.wake(now_inst);
            }
            Message::OnboardingAddFirstBill => {
                let default_due = default_due_date_for_selection(
                    self.cal_year,
                    self.cal_month,
                    self.selected_day,
                );
                self.add_bill_modal = Some(AddBillModalState::new(
                    self.settings.synced.home_currency,
                    default_due,
                ));
                self.settings_open = false;
            }
            Message::OnboardingLoadSamples => {
                let today = IsoDate::from_naive(Local::now().date_naive());
                let now_ts = IsoTimestamp::from_utc(Utc::now());
                let samples = sample_bills(
                    today,
                    self.settings.synced.home_currency,
                    &self.catalog,
                    now_ts,
                );
                for sub in &samples {
                    let _ = self.repo.upsert_subscription(sub);
                }
                self.reload_subs();
                self.settings.onboarding_step = OnboardingStep::Completed;
                self.persist_settings();
                self.status_banner = Some("Sample bills added. Clear them anytime.".to_string());
                self.trigger_radar_sweep();
            }
            Message::ClearSampleBills => {
                let ids = sample_bill_uuid_ids();
                let now_ts = IsoTimestamp::from_utc(Utc::now());
                let _ = self.repo.soft_delete_many(&ids, now_ts);
                self.reload_subs();
                self.status_banner = Some("Sample bills cleared.".to_string());
                self.trigger_radar_sweep();
            }
            Message::ReplayOnboarding => {
                self.settings.onboarding_step = OnboardingStep::PickCurrency;
                self.settings_open = false;
                self.currency_search.clear();
                self.persist_settings();
            }

            // Simplified Settings
            Message::ToggleSettings => {
                self.settings_open = !self.settings_open;
                self.add_bill_modal = None;
                self.recording_hotkey = false;
            }
            Message::ToggleSettingsAdvanced => {
                self.settings_advanced_open = !self.settings_advanced_open;
            }
            Message::ToggleSyncAdvanced => {
                self.sync_advanced_open = !self.sync_advanced_open;
            }
            Message::SyncCopyWifiCode => {
                if let Some(uri) = self.sync_ui.wifi_host_uri.clone() {
                    self.sync_ui.status_msg = Some("Sync code copied.".to_string());
                    return iced::clipboard::write(uri);
                }
            }
            Message::ToggleAutoCheckUpdates(on) => {
                self.settings.auto_check_updates = on;
                self.persist_settings();
            }
            Message::CurrencySearchChanged(s) => {
                self.currency_search = s;
            }
            Message::SelectHomeCurrency(code) => {
                if let Ok(c) = IsoCurrencyCode::parse(&code) {
                    self.settings.synced.home_currency = c;
                    self.persist_settings();
                }
            }
            Message::HourlyRateInputChanged(s) => {
                self.hourly_rate_input = s;
            }
            Message::ApplyHourlyRate => {
                if let Ok(major) = self.hourly_rate_input.trim().parse::<f64>() {
                    let minor = (major * 100.0).round() as i64;
                    if let Ok(rate) = PositiveHourlyRateMinor::new(minor) {
                        self.settings.synced.hours_of_work.hourly_rate_minor = Some(rate);
                        self.settings.synced.hours_of_work.enabled = true;
                        self.persist_settings();
                    }
                }
            }
            Message::SetCloseBehavior(b) => {
                self.settings.close_behavior = b;
                self.persist_settings();
            }
            Message::ToggleStartWithWindows(enabled) => {
                if self.autostart.set_enabled(enabled).is_ok() {
                    self.settings.start_with_windows = enabled;
                    self.persist_settings();
                }
            }
            Message::ToggleStrictOffline(on) => {
                self.set_strict_offline(on);
            }
            Message::ToggleReducedMotion(on) => {
                self.reduced_motion = on;
                self.radar_sweep_spring.reduced_motion = on;
                self.cursor_x.reduced_motion = on;
                self.cursor_y.reduced_motion = on;
            }
            Message::QuietStartPicked(hhmm) => {
                match hhmm {
                    None => {
                        self.settings.quiet_hours_start = None;
                        self.settings.quiet_hours_end = None;
                    }
                    Some(v) => {
                        self.settings.quiet_hours_start = Some(v);
                        if self.settings.quiet_hours_end.is_none() {
                            self.settings.quiet_hours_end = Some("08:00".to_string());
                        }
                    }
                }
                self.persist_settings();
            }
            Message::QuietEndPicked(hhmm) => {
                match hhmm {
                    None => {
                        self.settings.quiet_hours_start = None;
                        self.settings.quiet_hours_end = None;
                    }
                    Some(v) => {
                        self.settings.quiet_hours_end = Some(v);
                        if self.settings.quiet_hours_start.is_none() {
                            self.settings.quiet_hours_start = Some("22:00".to_string());
                        }
                    }
                }
                self.persist_settings();
            }
            Message::StartHotkeyRecord => {
                self.recording_hotkey = true;
            }
            Message::CancelHotkeyRecord => {
                self.recording_hotkey = false;
            }
            Message::KeyEvent(ev) => {
                if self.recording_hotkey {
                    if let keyboard::Event::KeyPressed { key, modifiers, .. } = ev {
                        if key == keyboard::Key::Named(keyboard::key::Named::Escape) {
                            self.recording_hotkey = false;
                        } else if let Some(formatted) = format_recorded_hotkey(modifiers, &key) {
                            if self.hotkey.register_spec(&formatted).is_ok() {
                                self.settings.global_hotkey = formatted;
                                self.recording_hotkey = false;
                                self.persist_settings();
                            }
                        }
                    }
                }
            }

            // Backup & Catalog / FX Refresh
            Message::ImportWebJson => {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("Renewpane JSON Backup", &["json"])
                    .pick_file()
                {
                    match read_bounded_utf8_file(&path, MAX_BACKUP_FILE_BYTES) {
                        Ok(raw) => {
                            let all_existing =
                                self.repo.list_all_subscriptions().unwrap_or_default();
                            match import_and_merge_backup(
                                &raw,
                                &all_existing,
                                &self.settings.synced,
                            ) {
                                Ok(outcome) => {
                                    let mut save_err = None;
                                    for sub in &outcome.merged_subscriptions {
                                        if let Err(err) = self.repo.upsert_subscription(sub) {
                                            save_err = Some(err.to_string());
                                            break;
                                        }
                                    }
                                    if let Some(err) = save_err {
                                        self.status_banner =
                                            Some(format!("Backup save failed: {err}"));
                                    } else {
                                        self.settings.synced = outcome.merged_settings;
                                        if self.settings.onboarding_step
                                            == OnboardingStep::FirstBill
                                        {
                                            self.settings.onboarding_step =
                                                OnboardingStep::Completed;
                                        }
                                        self.persist_settings();
                                        self.reload_subs();
                                        self.status_banner = Some(format!(
                                            "Restored {} bill(s) from backup.",
                                            outcome.merged_subscriptions.len()
                                        ));
                                    }
                                }
                                Err(err) => {
                                    self.status_banner = Some(format!("Restore failed: {err}"));
                                }
                            }
                        }
                        Err(err) => {
                            self.status_banner = Some(format!("Restore failed: {err}"));
                        }
                    }
                }
            }
            Message::ExportBackupJson => {
                if let Some(path) = rfd::FileDialog::new()
                    .set_file_name("renewpane-backup.json")
                    .add_filter("JSON", &["json"])
                    .save_file()
                {
                    let all = self.repo.list_all_subscriptions().unwrap_or_default();
                    if let Ok(json) = export_backup_json(
                        &self.settings.synced,
                        &all,
                        IsoTimestamp::from_utc(Utc::now()),
                    ) {
                        match std::fs::write(path, json) {
                            Ok(()) => {
                                self.status_banner = Some("Backup saved.".to_string());
                            }
                            Err(err) => {
                                self.status_banner = Some(format!("Could not save backup: {err}"));
                            }
                        }
                    }
                }
            }
            Message::ExportIcsCalendar => {
                if let Some(path) = rfd::FileDialog::new()
                    .set_file_name("renewpane-renewals.ics")
                    .add_filter("iCalendar", &["ics"])
                    .save_file()
                {
                    let now = Utc::now();
                    let today = IsoDate::from_naive(Local::now().date_naive());
                    let ics = generate_ics_calendar(&self.subs, today, IsoTimestamp::from_utc(now));
                    match std::fs::write(path, ics) {
                        Ok(()) => {
                            self.status_banner = Some("Exported calendar (.ics).".to_string());
                        }
                        Err(err) => {
                            self.status_banner = Some(format!("Failed to export calendar: {err}"));
                        }
                    }
                }
            }
            Message::FxRefreshed(res) => {
                if self.settings.strict_offline {
                    self.fx_staleness = FxStalenessState::RefreshBlockedStrictOffline;
                    return Task::none();
                }
                match res {
                    Ok(snapshot) => {
                        let _ = self.repo.save_fx_cache(&snapshot);
                        self.fx = snapshot;
                        self.fx_staleness =
                            derive_fx_staleness(&self.fx, Utc::now(), self.settings.strict_offline);
                    }
                    Err(err) => {
                        self.fx_staleness = FxStalenessState::RefreshFailed { last_error: err };
                    }
                }
            }
            Message::CatalogRefreshed(res) => {
                if self.settings.strict_offline {
                    self.catalog_refresh_state = CatalogRefreshUiState::BlockedOffline;
                    return Task::none();
                }
                match res {
                    Ok(raw) if raw.is_empty() => {
                        self.catalog_refresh_state = CatalogRefreshUiState::Refreshed {
                            count: self.catalog.services().len(),
                        };
                    }
                    Ok(raw) => {
                        let cache_path = resolve_default_catalog_cache_path();
                        match self.catalog.apply_remote_json(&raw, Some(&cache_path)) {
                            Ok(count) => {
                                self.catalog_refresh_state =
                                    CatalogRefreshUiState::Refreshed { count };
                            }
                            Err(
                                renewpane_core::catalog::services::CatalogError::StaleRevision {
                                    ..
                                },
                            ) => {
                                self.catalog_refresh_state = CatalogRefreshUiState::Refreshed {
                                    count: self.catalog.services().len(),
                                };
                            }
                            Err(err) => {
                                self.catalog_refresh_state =
                                    CatalogRefreshUiState::Failed(err.to_string());
                            }
                        }
                    }
                    Err(err) => {
                        self.catalog_refresh_state = CatalogRefreshUiState::Failed(err);
                    }
                }
            }
            Message::RefreshCatalogAndRates => {
                let t1 = self.spawn_catalog_refresh();
                let t2 = self.spawn_fx_refresh();
                return Task::batch([t1, t2]);
            }

            // Free E2E Sync (Backup & Privacy tab)
            Message::SyncGenerateKey => {
                self.sync_ui.error_msg = None;
                self.sync_ui.status_msg = None;
                match generate_recovery_mnemonic() {
                    Ok(mnemonic) => {
                        let indices = verification_challenge_indices(&mnemonic);
                        let words: Vec<String> = mnemonic
                            .expose_words()
                            .into_iter()
                            .map(ToString::to_string)
                            .collect();
                        self.sync_ui.pending_words = Some(words);
                        self.sync_ui.verify_indices = indices;
                        self.sync_ui.verify_inputs = [String::new(), String::new(), String::new()];
                    }
                    Err(e) => {
                        self.sync_ui.error_msg = Some(e.to_string());
                    }
                }
            }
            Message::SyncVerifyWordChanged(slot, val) => {
                if slot < 3 {
                    self.sync_ui.verify_inputs[slot] = val;
                }
            }
            Message::SyncConfirmVerifyWords => {
                self.sync_ui.error_msg = None;
                let Some(words) = &self.sync_ui.pending_words else {
                    return Task::none();
                };
                let joined = zeroize::Zeroizing::new(words.join(" "));
                let mnemonic = match parse_recovery_mnemonic(&joined) {
                    Ok(m) => m,
                    Err(e) => {
                        self.sync_ui.error_msg = Some(e.to_string());
                        return Task::none();
                    }
                };
                let checks = [
                    (
                        self.sync_ui.verify_indices[0],
                        self.sync_ui.verify_inputs[0].as_str(),
                    ),
                    (
                        self.sync_ui.verify_indices[1],
                        self.sync_ui.verify_inputs[1].as_str(),
                    ),
                    (
                        self.sync_ui.verify_indices[2],
                        self.sync_ui.verify_inputs[2].as_str(),
                    ),
                ];
                if let Err(e) = verify_recovery_words(&mnemonic, &checks) {
                    self.sync_ui.error_msg = Some(e.to_string());
                    return Task::none();
                }
                match KeyringCredentialStore::save_recovery_mnemonic(&joined) {
                    Ok(()) => {
                        self.sync_ui.has_saved_key = true;
                        self.sync_ui.pending_words = None;
                        self.sync_ui.revealed_words = None;
                        self.sync_ui.verify_inputs = [String::new(), String::new(), String::new()];
                        self.settings.e2e_key_verified = true;
                        self.persist_settings();
                        self.sync_ui.status_msg = Some(
                            "24-word recovery key verified and saved to Windows Credential Manager."
                                .to_string(),
                        );
                    }
                    Err(e) => {
                        self.sync_ui.error_msg = Some(format!(
                            "Could not save key to Windows Credential Manager: {e}"
                        ));
                    }
                }
            }
            Message::SyncCancelKeySetup => {
                self.sync_ui.pending_words = None;
                self.sync_ui.verify_inputs = [String::new(), String::new(), String::new()];
                self.sync_ui.error_msg = None;
            }
            Message::SyncRestoreKeyInputChanged(val) => {
                self.sync_ui.restore_input = val;
            }
            Message::SyncRestoreKeySubmit => {
                self.sync_ui.error_msg = None;
                self.sync_ui.status_msg = None;
                let parsed = match parse_recovery_mnemonic(&self.sync_ui.restore_input) {
                    Ok(m) => m,
                    Err(e) => {
                        self.sync_ui.error_msg = Some(e.to_string());
                        return Task::none();
                    }
                };
                let normalized = zeroize::Zeroizing::new(parsed.expose_words().join(" "));
                match KeyringCredentialStore::save_recovery_mnemonic(&normalized) {
                    Ok(()) => {
                        self.sync_ui.has_saved_key = true;
                        self.sync_ui.restore_input.clear();
                        self.sync_ui.revealed_words = None;
                        self.settings.e2e_key_verified = true;
                        self.persist_settings();
                        self.sync_ui.status_msg = Some(
                            "Recovery key saved securely in Windows Credential Manager."
                                .to_string(),
                        );
                    }
                    Err(e) => {
                        self.sync_ui.error_msg = Some(format!(
                            "Could not save key to Windows Credential Manager: {e}"
                        ));
                    }
                }
            }
            Message::SyncRevealKeyToggle => {
                self.sync_ui.error_msg = None;
                if self.sync_ui.revealed_words.is_some() {
                    self.sync_ui.revealed_words = None;
                } else {
                    match KeyringCredentialStore::load_recovery_mnemonic() {
                        Ok(Some(raw)) => {
                            if let Ok(m) = parse_recovery_mnemonic(&raw) {
                                self.sync_ui.revealed_words = Some(
                                    m.expose_words()
                                        .into_iter()
                                        .map(ToString::to_string)
                                        .collect(),
                                );
                            }
                        }
                        Ok(None) => {
                            self.sync_ui.has_saved_key = false;
                        }
                        Err(e) => {
                            self.sync_ui.error_msg = Some(format!("Could not read key: {e}"));
                        }
                    }
                }
            }
            Message::SyncDeleteLocalKey => {
                self.sync_ui.error_msg = None;
                let _ = KeyringCredentialStore::delete_recovery_mnemonic();
                self.sync_ui.has_saved_key = false;
                self.sync_ui.revealed_words = None;
                self.settings.e2e_key_verified = false;
                self.persist_settings();
                self.sync_ui.status_msg =
                    Some("Recovery key removed from this computer.".to_string());
            }
            Message::SyncExportEncryptedVault => {
                self.sync_ui.error_msg = None;
                self.sync_ui.status_msg = None;
                let raw_key = match KeyringCredentialStore::load_recovery_mnemonic() {
                    Ok(Some(k)) => k,
                    Ok(None) => {
                        self.sync_ui.error_msg =
                            Some("Create or restore a 24-word recovery key first.".to_string());
                        return Task::none();
                    }
                    Err(e) => {
                        self.sync_ui.error_msg = Some(format!("Could not read key: {e}"));
                        return Task::none();
                    }
                };
                let mnemonic = match parse_recovery_mnemonic(&raw_key) {
                    Ok(m) => m,
                    Err(e) => {
                        self.sync_ui.error_msg = Some(e.to_string());
                        return Task::none();
                    }
                };
                let default_name = format!(
                    "renewpane-vault-{}.renewpane",
                    Local::now().format("%Y-%m-%d")
                );
                if let Some(path) = rfd::FileDialog::new()
                    .set_file_name(&default_name)
                    .add_filter("Renewpane Encrypted Vault", &["renewpane"])
                    .save_file()
                {
                    let now = IsoTimestamp::from_utc(Utc::now());
                    match build_vault_payload_from_repo(&self.repo, &self.settings, now)
                        .and_then(|payload| seal_vault_payload(&payload, &mnemonic))
                    {
                        Ok(bytes) => match std::fs::write(&path, bytes) {
                            Ok(()) => {
                                self.sync_ui.status_msg =
                                    Some("Encrypted vault (.renewpane) saved.".to_string());
                            }
                            Err(e) => {
                                self.sync_ui.error_msg =
                                    Some(format!("Could not write vault file: {e}"));
                            }
                        },
                        Err(e) => {
                            self.sync_ui.error_msg = Some(e.to_string());
                        }
                    }
                }
            }
            Message::SyncImportAutoVault => {
                self.sync_ui.error_msg = None;
                self.sync_ui.status_msg = None;
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("Renewpane Vault or Backup", &["renewpane", "json"])
                    .pick_file()
                {
                    let bytes = match std::fs::read(&path) {
                        Ok(b) => b,
                        Err(e) => {
                            self.sync_ui.error_msg = Some(format!("Could not read file: {e}"));
                            return Task::none();
                        }
                    };
                    let mnemonic = KeyringCredentialStore::load_recovery_mnemonic()
                        .ok()
                        .flatten()
                        .and_then(|raw| parse_recovery_mnemonic(&raw).ok());
                    match parse_auto_import(&bytes, mnemonic.as_ref(), &self.settings) {
                        Ok((fmt, remote_payload)) => {
                            let now = IsoTimestamp::from_utc(Utc::now());
                            if let Ok(local_payload) =
                                build_vault_payload_from_repo(&self.repo, &self.settings, now)
                            {
                                let outcome =
                                    merge_vault_snapshots(&local_payload, &remote_payload);
                                let next_settings =
                                    outcome.merged_settings.apply_onto_local(&self.settings);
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
                                match self.repo.apply_vault_merge_tx(&records, &next_settings) {
                                    Ok(()) => {
                                        self.settings = next_settings;
                                        self.reload_subs();
                                        self.sync_ui.status_msg = Some(format!(
                                            "Imported {} vault: +{} added, {} updated, {} deleted.",
                                            fmt.as_str(),
                                            outcome.added,
                                            outcome.updated,
                                            outcome.deleted
                                        ));
                                    }
                                    Err(e) => {
                                        self.sync_ui.error_msg = Some(format!("Merge failed: {e}"));
                                    }
                                }
                            }
                        }
                        Err(e) => {
                            self.sync_ui.error_msg = Some(e.to_string());
                        }
                    }
                }
            }
            Message::SyncWifiStartHost => {
                self.sync_ui.error_msg = None;
                self.sync_ui.status_msg = None;
                if self.settings.strict_offline {
                    self.sync_ui.error_msg =
                        Some("Turn off Offline Mode in Settings to use Wi-Fi Sync.".to_string());
                    return Task::none();
                }
                self.stop_wifi_host();
                let now = IsoTimestamp::from_utc(Utc::now());
                let payload = match build_vault_payload_from_repo(&self.repo, &self.settings, now) {
                    Ok(p) => p,
                    Err(e) => {
                        self.sync_ui.error_msg = Some(e.to_string());
                        return Task::none();
                    }
                };
                match start_wifi_host(self.settings.strict_offline, payload, 120) {
                    Ok((info, handle)) => {
                        self.sync_ui.wifi_host_qr_handle = Some(
                            iced::widget::svg::Handle::from_memory(info.qr_svg.into_bytes()),
                        );
                        self.sync_ui.wifi_host_addr =
                            Some(format!("{}:{}", info.host_ip, info.port));
                        self.sync_ui.wifi_host_uri = Some(info.uri);
                        self.sync_ui.wifi_host_status = "Waiting for your phone...".to_string();
                        self.wifi_host_handle = Some(handle);
                    }
                    Err(e) => {
                        self.sync_ui.error_msg = Some(e.to_string());
                    }
                }
            }
            Message::SyncWifiStopHost => {
                self.stop_wifi_host();
                self.sync_ui.status_msg = Some("Wi-Fi sync closed.".to_string());
            }
            Message::SyncWifiPollTick => {
                let Some(handle) = &self.wifi_host_handle else {
                    return Task::none();
                };
                let status = handle.poll();
                match status.state {
                    WifiHostState::Waiting => {
                        self.sync_ui.wifi_host_status = "Waiting for your phone...".to_string();
                    }
                    WifiHostState::Syncing => {
                        self.sync_ui.wifi_host_status = "Syncing securely...".to_string();
                    }
                    WifiHostState::Completed {
                        added,
                        updated,
                        deleted,
                    } => {
                        if let Some(merged_payload) = handle.take_merged_payload() {
                            let mut next_settings =
                                merged_payload.settings.apply_onto_local(&self.settings);
                            next_settings.last_sync_at_ms = Some(Utc::now().timestamp_millis());
                            let records: Vec<_> = merged_payload
                                .subscriptions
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
                            if self
                                .repo
                                .apply_vault_merge_tx(&records, &next_settings)
                                .is_ok()
                            {
                                self.settings = next_settings;
                                self.reload_subs();
                            }
                        }
                        self.stop_wifi_host();
                        self.sync_ui.status_msg = Some(format!(
                            "Wi-Fi sync done: +{added} added, {updated} updated, {deleted} deleted."
                        ));
                    }
                    WifiHostState::Expired => {
                        self.stop_wifi_host();
                        self.sync_ui.error_msg =
                            Some("Wi-Fi QR code expired. Tap Show QR Code again.".to_string());
                    }
                    WifiHostState::Failed(err) => {
                        self.stop_wifi_host();
                        self.sync_ui.error_msg = Some(format!("Wi-Fi sync failed: {err}"));
                    }
                }
            }
            Message::SyncWifiJoinUriChanged(val) => {
                self.sync_ui.wifi_join_uri = val;
            }
            Message::SyncWifiJoinSubmit => {
                self.sync_ui.error_msg = None;
                self.sync_ui.status_msg = None;
                let now = IsoTimestamp::from_utc(Utc::now());
                let payload = match build_vault_payload_from_repo(&self.repo, &self.settings, now) {
                    Ok(p) => p,
                    Err(e) => {
                        self.sync_ui.error_msg = Some(e.to_string());
                        return Task::none();
                    }
                };
                match join_wifi_sync(
                    self.settings.strict_offline,
                    &self.sync_ui.wifi_join_uri,
                    &payload,
                ) {
                    Ok((merged_payload, outcome)) => {
                        let mut next_settings =
                            merged_payload.settings.apply_onto_local(&self.settings);
                        next_settings.last_sync_at_ms = Some(now.as_utc().timestamp_millis());
                        let records: Vec<_> = merged_payload
                            .subscriptions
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
                        match self.repo.apply_vault_merge_tx(&records, &next_settings) {
                            Ok(()) => {
                                self.settings = next_settings;
                                self.reload_subs();
                                self.sync_ui.wifi_join_uri.clear();
                                self.sync_ui.status_msg = Some(format!(
                                    "Wi-Fi sync done: +{} added, {} updated, {} deleted.",
                                    outcome.added, outcome.updated, outcome.deleted
                                ));
                            }
                            Err(e) => {
                                self.sync_ui.error_msg = Some(format!("Merge save failed: {e}"));
                            }
                        }
                    }
                    Err(e) => {
                        self.sync_ui.error_msg = Some(e.to_string());
                    }
                }
            }
            Message::SyncPickVaultFolder => {
                if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                    self.settings.vault_folder_path = Some(dir.to_string_lossy().to_string());
                    self.persist_settings();
                    self.sync_ui.status_msg =
                        Some(format!("Selected folder for {VAULT_FILE_NAME}."));
                }
            }
            Message::SyncFolderNow => {
                self.sync_ui.error_msg = None;
                self.sync_ui.status_msg = None;
                let Some(folder) = self.settings.vault_folder_path.clone() else {
                    self.sync_ui.error_msg = Some("Pick a sync folder first.".to_string());
                    return Task::none();
                };
                let raw_key = match KeyringCredentialStore::load_recovery_mnemonic() {
                    Ok(Some(k)) => k,
                    _ => {
                        self.sync_ui.error_msg =
                            Some("Create or restore a 24-word recovery key first.".to_string());
                        return Task::none();
                    }
                };
                let mnemonic = match parse_recovery_mnemonic(&raw_key) {
                    Ok(m) => m,
                    Err(e) => {
                        self.sync_ui.error_msg = Some(e.to_string());
                        return Task::none();
                    }
                };
                let now = IsoTimestamp::from_utc(Utc::now());
                match sync_vault_file(
                    std::path::Path::new(&folder),
                    &mnemonic,
                    &mut self.repo,
                    &mut self.settings,
                    now,
                ) {
                    Ok(outcome) => {
                        self.reload_subs();
                        self.sync_ui.status_msg = Some(format!(
                            "Folder vault synced: +{} added, {} updated, {} deleted.",
                            outcome.added, outcome.updated, outcome.deleted
                        ));
                    }
                    Err(e) => {
                        self.sync_ui.error_msg = Some(e.to_string());
                    }
                }
            }
            Message::SyncFolderClear => {
                self.settings.vault_folder_path = None;
                self.persist_settings();
            }
            Message::SyncWebDavUrlChanged(val) => {
                self.sync_ui.webdav_url = val;
            }
            Message::SyncWebDavUserChanged(val) => {
                self.sync_ui.webdav_username = val;
            }
            Message::SyncWebDavPasswordChanged(val) => {
                self.sync_ui.webdav_password = val;
            }
            Message::SyncWebDavSyncNow => {
                self.sync_ui.error_msg = None;
                self.sync_ui.status_msg = None;
                let url = match validate_webdav_url(
                    &self.sync_ui.webdav_url,
                    self.settings.strict_offline,
                ) {
                    Ok(u) => u,
                    Err(e) => {
                        self.sync_ui.error_msg = Some(e.to_string());
                        return Task::none();
                    }
                };
                let raw_key = match KeyringCredentialStore::load_recovery_mnemonic() {
                    Ok(Some(k)) => k,
                    _ => {
                        self.sync_ui.error_msg =
                            Some("Create or restore a 24-word recovery key first.".to_string());
                        return Task::none();
                    }
                };
                let mnemonic = match parse_recovery_mnemonic(&raw_key) {
                    Ok(m) => m,
                    Err(e) => {
                        self.sync_ui.error_msg = Some(e.to_string());
                        return Task::none();
                    }
                };
                self.settings.webdav_url = Some(url.clone());
                self.settings.webdav_username = Some(self.sync_ui.webdav_username.clone());
                self.persist_settings();
                if !self.sync_ui.webdav_password.is_empty() {
                    let _ =
                        KeyringCredentialStore::save_webdav_password(&self.sync_ui.webdav_password);
                }
                let now = IsoTimestamp::from_utc(Utc::now());
                let local_payload =
                    match build_vault_payload_from_repo(&self.repo, &self.settings, now) {
                        Ok(p) => p,
                        Err(e) => {
                            self.sync_ui.error_msg = Some(e.to_string());
                            return Task::none();
                        }
                    };
                self.sync_ui.webdav_syncing = true;
                let username = self.sync_ui.webdav_username.clone();
                let password = zeroize::Zeroizing::new(self.sync_ui.webdav_password.clone());
                let strict = self.settings.strict_offline;
                return Task::perform(
                    async move {
                        let (_merged, outcome) = sync_webdav(
                            &url,
                            &username,
                            &password,
                            &mnemonic,
                            strict,
                            &local_payload,
                        )
                        .await
                        .map_err(|e| e.to_string())?;
                        Ok(format!(
                            "WebDAV synced: +{} added, {} updated, {} deleted.",
                            outcome.added, outcome.updated, outcome.deleted
                        ))
                    },
                    Message::SyncWebDavFinished,
                );
            }
            Message::SyncWebDavFinished(res) => {
                self.sync_ui.webdav_syncing = false;
                match res {
                    Ok(msg) => {
                        self.settings.last_sync_at_ms = Some(Utc::now().timestamp_millis());
                        self.persist_settings();
                        self.sync_ui.status_msg = Some(msg);
                    }
                    Err(err) => {
                        self.sync_ui.error_msg = Some(err);
                    }
                }
            }
            Message::OpenSupportUrl => {
                if self.settings.strict_offline {
                    self.status_banner = Some(
                        "Offline Mode is on. Turn it off in Settings to open the support link."
                            .to_string(),
                    );
                    return Task::none();
                }
                if let Some(url) = self.settings.support_url.as_deref().or(DEFAULT_SUPPORT_URL) {
                    if let Err(err) = open_safe_url(url) {
                        self.status_banner = Some(format!("Blocked unsafe link: {err}"));
                    }
                }
            }

            // In-App Auto-Updater
            Message::CheckForUpdatesBackground => {
                return self.spawn_update_check(false);
            }
            Message::CheckForUpdatesManual => {
                return self.spawn_update_check(true);
            }
            Message::UpdateCheckFinished { manual, result } => {
                if self.settings.strict_offline {
                    self.update_state = UpdateUiState::Idle;
                    return Task::none();
                }
                match result {
                    Ok(UpdateCheckOutcome::UpdateAvailable(manifest)) => {
                        self.update_state = UpdateUiState::Available {
                            manifest,
                            dismissed: false,
                        };
                    }
                    Ok(UpdateCheckOutcome::UpToDate { latest, .. }) => {
                        self.update_state = UpdateUiState::UpToDate { latest };
                    }
                    Err(msg) => {
                        if manual {
                            self.update_state = UpdateUiState::Failed {
                                message: msg,
                                release_url: Some(GITHUB_LATEST_RELEASE_URL.to_string()),
                                manual: true,
                            };
                        } else {
                            self.update_state = UpdateUiState::Idle;
                        }
                    }
                }
            }
            Message::StartUpdateDownload => {
                if self.settings.strict_offline {
                    self.update_state = UpdateUiState::Idle;
                    return Task::none();
                }
                let manifest = match &self.update_state {
                    UpdateUiState::Available { manifest, .. } => manifest.clone(),
                    _ => return Task::none(),
                };
                if let Err(msg) = check_exe_dir_writable() {
                    self.update_state = UpdateUiState::Failed {
                        message: msg,
                        release_url: Some(manifest.release_page_url),
                        manual: true,
                    };
                    return Task::none();
                }
                let staged_path = match staging_path_for_current_exe(manifest.version) {
                    Ok(p) => p,
                    Err(msg) => {
                        self.update_state = UpdateUiState::Failed {
                            message: msg,
                            release_url: Some(manifest.release_page_url),
                            manual: true,
                        };
                        return Task::none();
                    }
                };
                let _ = std::fs::remove_file(&staged_path);

                let version = manifest.version;
                self.update_state = UpdateUiState::Downloading { version };
                let guard = self.network_guard.clone();
                let strict = self.settings.strict_offline;
                let staged_clone = staged_path.clone();

                return Task::perform(
                    async move {
                        download_and_verify_update(&guard, strict, &manifest, &staged_clone)
                            .await
                            .map(|_| ())
                            .map_err(|e| friendly_update_error(&e))
                    },
                    move |result| Message::UpdateDownloadFinished {
                        version,
                        staged_path: staged_path.clone(),
                        result,
                    },
                );
            }
            Message::UpdateDownloadFinished {
                version,
                staged_path,
                result,
            } => {
                if self.settings.strict_offline {
                    let _ = std::fs::remove_file(&staged_path);
                    self.update_state = UpdateUiState::Idle;
                    return Task::none();
                }
                match result {
                    Ok(()) => {
                        self.update_state = UpdateUiState::Applying { version };
                        match apply_verified_update_and_restart(&staged_path) {
                            Ok(()) => return iced::exit(),
                            Err(msg) => {
                                let _ = std::fs::remove_file(&staged_path);
                                self.update_state = UpdateUiState::Failed {
                                    message: msg,
                                    release_url: Some(GITHUB_LATEST_RELEASE_URL.to_string()),
                                    manual: true,
                                };
                            }
                        }
                    }
                    Err(msg) => {
                        let _ = std::fs::remove_file(&staged_path);
                        self.update_state = UpdateUiState::Failed {
                            message: msg,
                            release_url: Some(GITHUB_LATEST_RELEASE_URL.to_string()),
                            manual: true,
                        };
                    }
                }
            }
            Message::DismissUpdateBanner => {
                if let UpdateUiState::Available { dismissed, .. } = &mut self.update_state {
                    *dismissed = true;
                } else if matches!(self.update_state, UpdateUiState::Failed { .. }) {
                    self.update_state = UpdateUiState::Idle;
                }
            }

            Message::ToggleMiniRadarMode => {
                self.mini_radar_mode = !self.mini_radar_mode;
                let size = if self.mini_radar_mode {
                    Size::new(400.0, 480.0)
                } else {
                    Size::new(1280.0, 800.0)
                };
                return window::get_latest().and_then(move |id| window::resize(id, size));
            }
            Message::DismissOverlays => {
                if self.recording_hotkey {
                    self.recording_hotkey = false;
                } else if self.add_bill_modal.is_some() {
                    self.add_bill_modal = None;
                } else if self.settings_open {
                    self.settings_open = false;
                } else if self.settings.onboarding_step.is_active() {
                    self.settings.onboarding_step = OnboardingStep::Skipped;
                    self.persist_settings();
                }
            }
            Message::ScreenshotWaitDone => {
                return window::get_latest()
                    .and_then(|id| window::screenshot(id).map(Message::ScreenshotCaptured));
            }
            Message::ScreenshotCaptured(shot) => {
                let is_light = self.resolved_is_light();
                if let Some(runner) = &mut self.screenshot_runner {
                    if let Some(filename) = runner.current_filename() {
                        let out_path = runner.output_dir.join(filename);
                        let composited = composite_premul_over_studio_backdrop(
                            shot.size.width,
                            shot.size.height,
                            &shot.bytes,
                            is_light,
                        );
                        if let Err(err) = write_rgba_png(
                            &out_path,
                            shot.size.width,
                            shot.size.height,
                            &composited,
                        ) {
                            eprintln!("Screenshot write failed ({}): {err}", out_path.display());
                        }
                    }
                    runner.step += 1;
                    let wait_ms = 240u64;
                    let default_due = default_due_date_for_selection(
                        self.cal_year,
                        self.cal_month,
                        self.selected_day,
                    );
                    match runner.step {
                        1 => {
                            self.settings.theme_mode = ThemeMode::Light;
                            self.settings.surface_style = SurfaceStyle::LiquidGlass;
                            self.settings.glass_accent = GlassAccentId::ClearGlass;
                            self.settings.radar_backdrop = false;
                            self.settings.privacy_frost = false;
                            self.apply_appearance_defaults();
                        }
                        2 => {
                            self.settings.theme_mode = ThemeMode::Dark;
                            self.settings.surface_style = SurfaceStyle::CleanMatte;
                            self.settings.glass_accent = GlassAccentId::ClearGlass;
                            self.settings.radar_backdrop = false;
                            self.apply_appearance_defaults();
                        }
                        3 => {
                            self.settings.theme_mode = ThemeMode::Light;
                            self.settings.surface_style = SurfaceStyle::CleanMatte;
                            self.settings.glass_accent = GlassAccentId::ClearGlass;
                            self.settings.radar_backdrop = false;
                            self.apply_appearance_defaults();
                        }
                        4 => {
                            self.settings.theme_mode = ThemeMode::Dark;
                            self.settings.surface_style = SurfaceStyle::LiquidGlass;
                            self.settings.glass_accent = GlassAccentId::Coral;
                            self.settings.radar_backdrop = false;
                            self.apply_appearance_defaults();
                            self.settings_open = true;
                            self.settings_tab = SettingsTab::AppearanceAndGlass;
                            self.add_bill_modal = None;
                        }
                        5 => {
                            self.settings.theme_mode = ThemeMode::Dark;
                            self.settings.surface_style = SurfaceStyle::LiquidGlass;
                            self.settings.glass_accent = GlassAccentId::ClearGlass;
                            self.apply_appearance_defaults();
                            let sample_uri =
                                "renewpane-sync://v1?h=192.0.2.42&p=54321&k=demo&t=demo";
                            if let Ok(svg) = generate_qr_svg(sample_uri) {
                                self.sync_ui.wifi_host_qr_handle =
                                    Some(iced::widget::svg::Handle::from_memory(svg.into_bytes()));
                                self.sync_ui.wifi_host_addr = Some("192.0.2.42:54321".to_string());
                                self.sync_ui.wifi_host_uri = Some(sample_uri.to_string());
                                self.sync_ui.wifi_host_status =
                                    "Waiting for your phone...".to_string();
                            }
                            self.settings_open = true;
                            self.settings_tab = SettingsTab::BackupAndData;
                            self.add_bill_modal = None;
                        }
                        6 => {
                            self.sync_ui.wifi_host_qr_handle = None;
                            self.sync_ui.wifi_host_uri = None;
                            self.sync_ui.wifi_host_addr = None;
                            self.settings_open = false;
                            self.add_bill_modal = None;
                            self.settings.theme_mode = ThemeMode::Dark;
                            self.settings.surface_style = SurfaceStyle::LiquidGlass;
                            self.settings.glass_accent = GlassAccentId::Coral;
                            self.apply_appearance_defaults();
                        }
                        7 => {
                            self.settings_open = false;
                            self.add_bill_modal = None;
                            self.settings.theme_mode = ThemeMode::Light;
                            self.settings.surface_style = SurfaceStyle::LiquidGlass;
                            self.settings.glass_accent = GlassAccentId::Sage;
                            self.apply_appearance_defaults();
                        }
                        8 => {
                            self.settings.theme_mode = ThemeMode::Dark;
                            self.settings.surface_style = SurfaceStyle::LiquidGlass;
                            self.settings.glass_accent = GlassAccentId::ClearGlass;
                            self.apply_appearance_defaults();
                            self.settings_open = false;
                            self.add_bill_modal = Some(AddBillModalState::new(
                                self.settings.synced.home_currency,
                                default_due,
                            ));
                        }
                        9 => {
                            let mut modal = AddBillModalState::new(
                                self.settings.synced.home_currency,
                                default_due,
                            );
                            modal.select_provider(
                                "netflix",
                                &self.catalog,
                                self.settings.synced.home_currency,
                                &self.fx,
                                default_due,
                            );
                            self.add_bill_modal = Some(modal);
                        }
                        10 => {
                            let mut modal = AddBillModalState::new(
                                self.settings.synced.home_currency,
                                default_due,
                            );
                            modal.start_custom(self.settings.synced.home_currency, default_due);
                            modal.draft.name = "City Electric Bill".to_string();
                            modal.draft.price_input = "84.50".to_string();
                            modal.draft.category =
                                renewpane_core::domain::subscription::ServiceCategory::Utilities;
                            modal.draft.service_slug = ServiceSlug::parse("icon-bolt").ok();
                            modal.draft.brand_color = HexColor::parse("#E0A23A").unwrap();
                            modal.draft.icon_picker_open = false;
                            modal.draft.schedule_preset = SchedulePreset::Custom;
                            modal.draft.custom_every_input = "14".to_string();
                            modal.draft.custom_unit =
                                renewpane_core::domain::subscription::CustomIntervalUnit::Days;
                            modal.step = AddBillStep::Form { from_slug: None };
                            self.add_bill_modal = Some(modal);
                        }
                        11 => {
                            self.add_bill_modal = None;
                            self.settings.quiet_hours_start = Some("22:00".to_string());
                            self.settings.quiet_hours_end = Some("08:00".to_string());
                            self.settings_open = true;
                            self.settings_tab = SettingsTab::General;
                            self.settings_advanced_open = false;
                        }
                        12 => {
                            self.settings_open = false;
                            self.add_bill_modal = None;
                            self.settings.theme_mode = ThemeMode::Dark;
                            self.settings.surface_style = SurfaceStyle::LiquidGlass;
                            self.settings.glass_accent = GlassAccentId::ClearGlass;
                            self.settings.privacy_frost = true;
                            self.apply_appearance_defaults();
                        }
                        13 => {
                            self.settings.privacy_frost = false;
                            self.settings.theme_mode = ThemeMode::Light;
                            self.settings.surface_style = SurfaceStyle::LiquidGlass;
                            self.settings.glass_accent = GlassAccentId::Coral;
                            self.settings.radar_backdrop = false;
                            self.apply_appearance_defaults();
                            self.settings_open = true;
                            self.settings_tab = SettingsTab::AppearanceAndGlass;
                            self.add_bill_modal = None;
                        }
                        14 => {
                            self.settings.theme_mode = ThemeMode::Light;
                            self.settings.surface_style = SurfaceStyle::LiquidGlass;
                            self.settings.glass_accent = GlassAccentId::ClearGlass;
                            self.sync_advanced_open = false;
                            self.apply_appearance_defaults();
                            let sample_uri =
                                "renewpane-sync://v1?h=192.0.2.42&p=54321&k=demo&t=demo";
                            if let Ok(svg) = generate_qr_svg(sample_uri) {
                                self.sync_ui.wifi_host_qr_handle =
                                    Some(iced::widget::svg::Handle::from_memory(svg.into_bytes()));
                                self.sync_ui.wifi_host_addr = Some("192.0.2.42:54321".to_string());
                                self.sync_ui.wifi_host_uri = Some(sample_uri.to_string());
                                self.sync_ui.wifi_host_status =
                                    "Waiting for your phone...".to_string();
                            }
                            self.settings_open = true;
                            self.settings_tab = SettingsTab::BackupAndData;
                            self.add_bill_modal = None;
                        }
                        15 => {
                            self.sync_ui.wifi_host_qr_handle = None;
                            self.sync_ui.wifi_host_uri = None;
                            self.sync_ui.wifi_host_addr = None;
                            self.settings.theme_mode = ThemeMode::Light;
                            self.settings.surface_style = SurfaceStyle::LiquidGlass;
                            self.settings.glass_accent = GlassAccentId::ClearGlass;
                            self.apply_appearance_defaults();
                            self.settings_open = false;
                            self.add_bill_modal = Some(AddBillModalState::new(
                                self.settings.synced.home_currency,
                                default_due,
                            ));
                        }
                        16 => {
                            let mut modal = AddBillModalState::new(
                                self.settings.synced.home_currency,
                                default_due,
                            );
                            modal.select_provider(
                                "netflix",
                                &self.catalog,
                                self.settings.synced.home_currency,
                                &self.fx,
                                default_due,
                            );
                            self.add_bill_modal = Some(modal);
                        }
                        17 => {
                            let mut modal = AddBillModalState::new(
                                self.settings.synced.home_currency,
                                default_due,
                            );
                            modal.start_custom(self.settings.synced.home_currency, default_due);
                            modal.draft.name = "City Electric Bill".to_string();
                            modal.draft.price_input = "84.50".to_string();
                            modal.draft.category =
                                renewpane_core::domain::subscription::ServiceCategory::Utilities;
                            modal.draft.service_slug = ServiceSlug::parse("icon-bolt").ok();
                            modal.draft.brand_color = HexColor::parse("#E0A23A").unwrap();
                            modal.draft.icon_picker_open = false;
                            modal.draft.schedule_preset = SchedulePreset::Custom;
                            modal.draft.custom_every_input = "14".to_string();
                            modal.draft.custom_unit =
                                renewpane_core::domain::subscription::CustomIntervalUnit::Days;
                            modal.step = AddBillStep::Form { from_slug: None };
                            self.add_bill_modal = Some(modal);
                        }
                        _ => {
                            self.settings.privacy_frost = false;
                            self.settings.onboarding_step = OnboardingStep::Completed;
                            return window::get_latest().and_then(window::close);
                        }
                    }
                    return Task::perform(
                        async move {
                            tokio::time::sleep(Duration::from_millis(wait_ms)).await;
                        },
                        |_| Message::ScreenshotWaitDone,
                    );
                }
            }
        }
        Task::none()
    }

    pub fn appearance(&self, _theme: &iced::Theme) -> iced::application::Appearance {
        iced::application::Appearance {
            background_color: iced::Color::TRANSPARENT,
            text_color: if self.resolved_is_light() {
                crate::theme::palette::GRAPHITE
            } else {
                crate::theme::palette::PAPER
            },
        }
    }

    pub fn view(&self) -> Element<'_, Message> {
        let tier = self.quality_ladder.effective_tier();

        let time_sec = if self.pacer.needs_frame_subscription() {
            self.start_instant.elapsed().as_secs_f32()
        } else {
            0.0
        };

        let resolved_is_light = self.resolved_is_light();
        let uniforms = GlassUniforms::from_appearance(
            resolved_is_light,
            self.settings.surface_style,
            &self.settings.glass_uniforms,
            self.settings.glass_accent,
            self.viewport_size,
            [self.cursor_x.value, self.cursor_y.value],
            self.settings.glass_uniforms.corner_radius.clamp(0.0, 28.0),
            self.radar_sweep_spring.value,
            time_sec,
            false,
            self.settings.radar_backdrop,
            true,
            tier.as_u32(),
            false,
        );

        let theme = ResolvedTheme::from_appearance(
            self.settings.theme_mode,
            resolved_is_light,
            self.settings.surface_style,
            self.settings.glass_accent,
            self.settings.text_scale,
            self.settings.radar_backdrop,
            uniforms,
            tier,
        );

        let backdrop: Element<'_, Message> = if tier == EffectiveQualityTier::Tier3MatteObsidian {
            container(Space::with_width(Length::Fill).height(Length::Fill))
                .width(Length::Fill)
                .height(Length::Fill)
                .style({
                    let bg = theme.base_canvas;
                    move |_| container::Style {
                        background: Some(bg.into()),
                        ..Default::default()
                    }
                })
                .into()
        } else {
            shader(LiquidGlassProgram { uniforms })
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
        };

        if self.mini_radar_mode {
            return stack![
                backdrop,
                view_mini_radar(
                    &theme,
                    &self.settings,
                    &self.subs,
                    &self.fx,
                    &self.quick_input
                ),
            ]
            .into();
        }

        let titlebar = view_titlebar(
            &theme,
            &self.quick_input,
            self.settings.strict_offline,
            &self.fx_staleness,
            self.settings_open,
            self.reduced_motion,
        );

        let cockpit = view_cockpit(
            &theme,
            &self.settings,
            &self.subs,
            &self.fx,
            self.cal_year,
            self.cal_month,
            self.selected_day,
            self.show_all_radar,
            self.last_defused_backup.is_some(),
            self.expanded_sub_menu,
            self.reduced_motion,
        );

        let mut main_col = iced::widget::column![titlebar];
        if let Some(banner) = view_update_banner(&theme, &self.update_state) {
            main_col = main_col.push(banner);
        }
        main_col = main_col.push(cockpit);
        let main_ui = main_col.width(Length::Fill).height(Length::Fill);

        let mut layers: Vec<Element<'_, Message>> = vec![backdrop, main_ui.into()];

        if let Some(preview) = &self.quick_preview {
            let price = format_minor_amount(preview.amount_minor, preview.currency_code);
            let pill = container(crate::ui::glass_card(
                &theme,
                text(format!(
                    "Quick Add: {} - {} (Press Enter to save)",
                    preview.name, price
                ))
                .size(theme.scale_font(14.0))
                .color(theme.primary_ink),
                [7, 16],
                10.0,
                GlassElevation::Pill,
                GlassCardUniforms::active_accent(theme.accent),
            ))
            .width(Length::Fill)
            .center_x(Length::Fill)
            .padding([52, 0]);
            layers.push(pill.into());
        }

        if let Some(banner) = &self.status_banner {
            layers.push(
                container(crate::ui::glass_card(
                    &theme,
                    text(banner)
                        .size(theme.scale_font(13.0))
                        .color(theme.primary_ink),
                    [7, 14],
                    10.0,
                    GlassElevation::Pill,
                    None,
                ))
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(iced::alignment::Horizontal::Center)
                .align_y(iced::alignment::Vertical::Bottom)
                .padding(16)
                .into(),
            );
        }

        if let Some(modal) = &self.add_bill_modal {
            layers.push(view_add_bill_modal(
                &theme,
                modal,
                &self.catalog,
                self.settings.synced.home_currency,
                &self.fx,
                self.reduced_motion,
            ));
        }

        let has_active_samples = self
            .subs
            .iter()
            .any(|s| s.deleted_at.is_none() && is_sample_bill(&s.id));

        if self.settings_open {
            layers.push(view_settings(
                &theme,
                &self.settings,
                self.settings_tab,
                self.settings_advanced_open,
                self.sync_advanced_open,
                &self.currency_search,
                &self.hourly_rate_input,
                self.recording_hotkey,
                self.hotkey.conflict_banner.as_deref(),
                self.reduced_motion,
                &self.fx_staleness,
                &self.catalog,
                &self.catalog_refresh_state,
                &self.update_state,
                has_active_samples,
                &self.sync_ui,
            ));
        }

        if self.settings.onboarding_step.is_active()
            && !self.settings_open
            && self.add_bill_modal.is_none()
        {
            layers.push(view_onboarding_overlay(
                &theme,
                &self.settings,
                &self.currency_search,
                &self.catalog,
            ));
        }

        stack(layers).into()
    }

    pub fn subscription(&self) -> IcedSub<Message> {
        let mut subs = vec![
            iced::event::listen_with(|event, _status, _id| match event {
                iced::Event::Keyboard(kev) => {
                    if let keyboard::Event::KeyPressed { key, modifiers, .. } = &kev {
                        if modifiers.control()
                            && matches!(key, keyboard::Key::Character(c) if c.eq_ignore_ascii_case("k"))
                        {
                            return Some(Message::FocusQuickInput);
                        }
                        if modifiers.control()
                            && matches!(key, keyboard::Key::Character(c) if c.eq_ignore_ascii_case("z"))
                        {
                            return Some(Message::UndoLastDefuse);
                        }
                        if *key == keyboard::Key::Named(keyboard::key::Named::Escape) {
                            return Some(Message::DismissOverlays);
                        }
                    }
                    Some(Message::KeyEvent(kev))
                }
                iced::Event::Mouse(iced::mouse::Event::CursorMoved { position }) => {
                    Some(Message::WindowMovedOrCursor(position))
                }
                iced::Event::Window(window::Event::Resized(size)) => {
                    Some(Message::WindowResized(size))
                }
                _ => None,
            }),
            iced::time::every(Duration::from_millis(120)).map(|_| Message::PlatformPollTick),
            iced::time::every(Duration::from_secs(900)).map(|_| Message::ToastCheckTick),
        ];

        if self.pacer.needs_frame_subscription() {
            subs.push(window::frames().map(Message::FrameTick));
        }
        if self.wifi_host_handle.is_some() {
            subs.push(
                iced::time::every(Duration::from_millis(500)).map(|_| Message::SyncWifiPollTick),
            );
        }

        IcedSub::batch(subs)
    }
}

pub(crate) fn read_bounded_utf8_file(
    path: &std::path::Path,
    max_bytes: u64,
) -> Result<String, String> {
    use std::io::Read;

    let meta = std::fs::metadata(path).map_err(|e| format!("cannot stat file: {e}"))?;
    if meta.len() > max_bytes {
        return Err(format!(
            "file exceeds {} MiB limit ({} bytes)",
            max_bytes / (1024 * 1024),
            meta.len()
        ));
    }
    let file = std::fs::File::open(path).map_err(|e| format!("cannot open file: {e}"))?;
    let mut buf = String::new();
    file.take(max_bytes + 1)
        .read_to_string(&mut buf)
        .map_err(|e| format!("cannot read UTF-8 JSON: {e}"))?;
    if buf.len() as u64 > max_bytes {
        return Err(format!(
            "file exceeds {} MiB limit",
            max_bytes / (1024 * 1024)
        ));
    }
    Ok(buf)
}

#[allow(dead_code)]
pub(crate) fn submit_add_bill_modal(
    modal_slot: &mut Option<AddBillModalState>,
    repo: &SqliteRepo,
    today: IsoDate,
    now_ts: IsoTimestamp,
) -> bool {
    let Some(modal) = modal_slot.as_mut() else {
        return false;
    };
    if modal.draft.submitting {
        return false;
    }
    modal.draft.submitting = true;
    match modal.draft.build_subscription(today, now_ts) {
        Ok(sub) => match repo.upsert_subscription(&sub) {
            Ok(()) => {
                *modal_slot = None;
                true
            }
            Err(err) => {
                modal.draft.submitting = false;
                modal.draft.validation_error = Some(format!("Could not save bill: {err}"));
                false
            }
        },
        Err(err) => {
            modal.draft.submitting = false;
            modal.draft.validation_error = Some(err);
            false
        }
    }
}

#[cfg(test)]
pub(crate) fn apply_sync_outcome_to_repo(
    repo: &SqliteRepo,
    settings: &mut UserSettings,
    outcome: &crate::message::SyncOutcome,
) -> Result<usize, String> {
    for sub in &outcome.merged_subscriptions {
        repo.upsert_subscription(sub).map_err(|e| e.to_string())?;
    }
    settings.synced = outcome.merged_settings.clone();
    repo.save_user_settings(settings)
        .map_err(|e| e.to_string())?;
    Ok(outcome.merged_subscriptions.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::message::SyncOutcome;
    use renewpane_core::domain::ids::{HexColor, MinorUnitAmount};
    use renewpane_core::domain::settings::{
        AlertSchedule, GlassPresetId, HoursOfWorkConfig, LegacyThemeWire,
    };
    use renewpane_core::domain::subscription::{BillingCycle, ServiceCategory};

    #[test]
    fn apply_sync_outcome_persists_subscriptions_and_settings() {
        let repo = SqliteRepo::open_in_memory().expect("in-memory sqlite");
        let now = IsoTimestamp::parse("2026-12-13T12:00:00Z").unwrap();
        let mut settings = UserSettings::default_new(now);

        let sub = Subscription {
            id: SubscriptionId::new_v4(),
            name: "Synced Spotify".to_string(),
            service_slug: None,
            category: ServiceCategory::Music,
            amount_minor: MinorUnitAmount::new(14900).unwrap(),
            currency_code: IsoCurrencyCode::parse("PHP").unwrap(),
            cycle: BillingCycle::Monthly {
                day_of_month: 15,
                anchor_date: IsoDate::parse("2026-12-15").unwrap(),
            },
            status: SubscriptionStatus::Active,
            cancel_url: None,
            cancel_steps_hint: None,
            notes: String::new(),
            brand_color: HexColor::parse("#6E8A6A").unwrap(),
            created_at: now,
            updated_at: now,
            deleted_at: None,
        };

        let merged_settings = renewpane_core::domain::settings::SyncedUserSettings {
            home_currency: IsoCurrencyCode::parse("PHP").unwrap(),
            theme: LegacyThemeWire::Paper,
            hours_of_work: HoursOfWorkConfig {
                enabled: true,
                hourly_rate_minor: Some(PositiveHourlyRateMinor::new(25000).unwrap()),
            },
            alerts: AlertSchedule::disabled("Asia/Manila"),
            updated_at: now,
        };

        let outcome = SyncOutcome {
            merged_subscriptions: vec![sub.clone()],
            merged_settings: merged_settings.clone(),
        };

        let count = apply_sync_outcome_to_repo(&repo, &mut settings, &outcome).unwrap();
        assert_eq!(count, 1);
        assert_eq!(settings.synced, merged_settings);

        let stored_subs = repo.list_active_subscriptions().unwrap();
        assert_eq!(stored_subs.len(), 1);
        assert_eq!(stored_subs[0].name, "Synced Spotify");

        let stored_settings = repo.load_user_settings().unwrap().unwrap();
        assert_eq!(stored_settings.synced, merged_settings);
    }

    #[test]
    fn set_strict_offline_clears_update_and_catalog_ui_state() {
        let (mut state, _) = AppState::boot_with_screenshot_dir(Some(
            std::env::temp_dir().join("renewpane_strict_offline_test"),
        ));
        state.update_state = UpdateUiState::Failed {
            message: "Network error".to_string(),
            release_url: None,
            manual: true,
        };
        state.catalog_refresh_state = CatalogRefreshUiState::Refreshed { count: 87 };

        state.set_strict_offline(true);
        assert!(state.settings.strict_offline);
        assert_eq!(state.update_state, UpdateUiState::Idle);
        assert_eq!(
            state.catalog_refresh_state,
            CatalogRefreshUiState::BlockedOffline
        );

        state.set_strict_offline(false);
        assert!(!state.settings.strict_offline);
        assert_eq!(state.catalog_refresh_state, CatalogRefreshUiState::Idle);
    }

    #[test]
    fn submit_add_bill_modal_prevents_double_submit_and_saves_apostrophes_with_utc() {
        let repo = SqliteRepo::open_in_memory().expect("in-memory sqlite");
        let today = IsoDate::parse("2026-12-15").unwrap();
        let now_ts = IsoTimestamp::parse("2026-12-15T18:30:00Z").unwrap();

        let mut modal_slot = Some(AddBillModalState::new(
            IsoCurrencyCode::parse("USD").unwrap(),
            today,
        ));
        modal_slot
            .as_mut()
            .unwrap()
            .start_custom(IsoCurrencyCode::parse("USD").unwrap(), today);
        // Initially empty name -> fails validation and resets submitting to false so user can fix
        assert!(!submit_add_bill_modal(
            &mut modal_slot,
            &repo,
            today,
            now_ts
        ));
        assert!(modal_slot.is_some());
        assert!(!modal_slot.as_ref().unwrap().draft.submitting);
        assert!(modal_slot
            .as_ref()
            .unwrap()
            .draft
            .validation_error
            .is_some());

        // While submitting == true, duplicate submit is blocked
        {
            let m = modal_slot.as_mut().unwrap();
            m.draft.name = "  McDonald's Coffee Pass  ".to_string();
            m.draft.price_input = "12.50".to_string();
            m.draft.submitting = true;
        }
        assert!(!submit_add_bill_modal(
            &mut modal_slot,
            &repo,
            today,
            now_ts
        ));
        assert!(repo.list_active_subscriptions().unwrap().is_empty());

        // Clear submitting lock -> saves once and closes modal
        modal_slot.as_mut().unwrap().draft.submitting = false;

        assert!(submit_add_bill_modal(&mut modal_slot, &repo, today, now_ts));
        assert!(modal_slot.is_none());

        // Second submit on closed modal is a safe no-op
        assert!(!submit_add_bill_modal(
            &mut modal_slot,
            &repo,
            today,
            now_ts
        ));

        let saved = repo.list_active_subscriptions().unwrap();
        assert_eq!(saved.len(), 1);
        assert_eq!(saved[0].name, "McDonald's Coffee Pass");
        assert_eq!(
            saved[0].created_at.to_rfc3339_utc(),
            "2026-12-15T18:30:00.000Z"
        );
        assert_eq!(
            saved[0].updated_at.to_rfc3339_utc(),
            "2026-12-15T18:30:00.000Z"
        );
    }

    #[test]
    fn onboarding_flow_supports_live_updates_add_bill_and_samples() {
        let (mut state, _) = AppState::boot_with_screenshot_dir(Some(
            std::env::temp_dir().join("renewpane_onboarding_flow_test"),
        ));
        assert_eq!(state.settings.onboarding_step, OnboardingStep::Completed);

        // Replay setup guide starts at PickCurrency and closes Settings
        state.settings_open = true;
        let _ = state.update(Message::ReplayOnboarding);
        assert!(!state.settings_open);
        assert_eq!(state.settings.onboarding_step, OnboardingStep::PickCurrency);

        // Step 1: pick currency live-persists
        let _ = state.update(Message::OnboardingPickCurrency("PHP".to_string()));
        assert_eq!(state.settings.synced.home_currency.as_str(), "PHP");
        assert_eq!(
            state
                .repo
                .load_user_settings()
                .unwrap()
                .unwrap()
                .synced
                .home_currency
                .as_str(),
            "PHP"
        );

        // Step 2: pick preset & accent live-persists and updates synced.theme
        let _ = state.update(Message::OnboardingNext);
        assert_eq!(state.settings.onboarding_step, OnboardingStep::PickTheme);
        let _ = state.update(Message::OnboardingPickPreset(GlassPresetId::WarmPaper));
        assert_eq!(state.settings.glass_preset, GlassPresetId::WarmPaper);
        assert_eq!(state.settings.synced.theme, LegacyThemeWire::Paper);
        let _ = state.update(Message::OnboardingPickAccent(GlassAccentId::Coral));
        assert_eq!(state.settings.glass_accent, GlassAccentId::Coral);

        // Step 3: opening Add Bill hides overlay; closing without saving brings it back
        let _ = state.update(Message::OnboardingNext);
        assert_eq!(state.settings.onboarding_step, OnboardingStep::FirstBill);
        let _ = state.update(Message::OnboardingAddFirstBill);
        assert!(state.add_bill_modal.is_some());
        let _ = state.update(Message::DismissOverlays);
        assert!(state.add_bill_modal.is_none());
        assert_eq!(state.settings.onboarding_step, OnboardingStep::FirstBill);

        // Loading 3 sample bills completes onboarding and sets banner; clearing removes samples
        let _ = state.update(Message::OnboardingLoadSamples);
        assert_eq!(state.settings.onboarding_step, OnboardingStep::Completed);
        assert_eq!(
            state.status_banner.as_deref(),
            Some("Sample bills added. Clear them anytime.")
        );
        let sample_count = state.subs.iter().filter(|s| is_sample_bill(&s.id)).count();
        assert_eq!(sample_count, 3);

        let _ = state.update(Message::ClearSampleBills);
        assert_eq!(
            state.subs.iter().filter(|s| is_sample_bill(&s.id)).count(),
            0
        );

        // Submitting Add Bill while on FirstBill marks onboarding Completed
        let _ = state.update(Message::ReplayOnboarding);
        let _ = state.update(Message::OnboardingNext);
        let _ = state.update(Message::OnboardingNext);
        assert_eq!(state.settings.onboarding_step, OnboardingStep::FirstBill);
        let _ = state.update(Message::OnboardingAddFirstBill);
        let _ = state.update(Message::AddBillStartCustom);
        let _ = state.update(Message::AddBillNameChanged("Internet".to_string()));
        let _ = state.update(Message::AddBillPriceChanged("49.99".to_string()));
        let _ = state.update(Message::AddBillSubmit);
        assert!(state.add_bill_modal.is_none());
        assert_eq!(state.settings.onboarding_step, OnboardingStep::Completed);
    }

    #[test]
    fn onboarding_escape_skips_active_step_only_when_no_modal_open() {
        let (mut state, _) = AppState::boot_with_screenshot_dir(Some(
            std::env::temp_dir().join("renewpane_onboarding_esc_test"),
        ));
        let _ = state.update(Message::ReplayOnboarding);
        assert_eq!(state.settings.onboarding_step, OnboardingStep::PickCurrency);
        let _ = state.update(Message::DismissOverlays);
        assert_eq!(state.settings.onboarding_step, OnboardingStep::Skipped);
    }
}
