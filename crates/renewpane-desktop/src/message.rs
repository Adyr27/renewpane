use std::path::PathBuf;

use iced::keyboard;
use iced::Point;
use renewpane_core::domain::ids::{HexColor, SubscriptionId};
use renewpane_core::domain::settings::{
    AppCloseBehavior, GlassAccentId, GlassPresetId, SurfaceStyle, SyncedUserSettings, TextScale,
    ThemeMode,
};
use renewpane_core::domain::subscription::{
    CustomIntervalUnit, RecurringCycleKind, ServiceCategory, Subscription,
};
use renewpane_core::fx::convert::FxRateSnapshot;
use renewpane_core::net::updater::{SemVer, UpdateCheckOutcome};

use crate::ui::add_bill::{AddBillCategoryFilter, SchedulePreset, TrialEndMode};

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct SyncOutcome {
    pub merged_subscriptions: Vec<Subscription>,
    pub merged_settings: SyncedUserSettings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsTab {
    General,
    AppearanceAndGlass,
    BackupAndData,
}

#[derive(Debug, Clone)]
pub enum Message {
    // Window & frame pacing
    DragWindow,
    MinimizeWindow,
    ToggleMaximizeWindow,
    CloseRequested,
    WindowMovedOrCursor(Point),
    WindowResized(iced::Size),
    FrameTick(std::time::Instant),
    PlatformPollTick,
    ToastCheckTick,

    // Quick-Add top bar (Ctrl+K)
    QuickInputChanged(String),
    QuickInputSubmit,
    FocusQuickInput,

    // Main Cockpit & Bills
    ToggleHoursMode,
    TogglePrivacyFrost,
    PrevMonth,
    NextMonth,
    SelectCalendarDay(u32),
    DefuseTrial(SubscriptionId),
    UndoLastDefuse,
    OpenCancelUrl(String),
    QueueCancel(SubscriptionId),
    MarkCancelled(SubscriptionId),
    TogglePause(SubscriptionId),
    DeleteSubscription(SubscriptionId),
    ToggleSubMoreMenu(SubscriptionId),
    ToggleShowAllRadar,

    // Unified "+ Add Bill" Modal
    OpenAddBillModal,
    OpenEditBillModal(SubscriptionId),
    CloseAddBillModal,
    AddBillSearchChanged(String),
    AddBillCategorySelected(AddBillCategoryFilter),
    AddBillStartCustom,
    AddBillStartCustomWithName(String),
    AddBillApplyTemplate(&'static str),
    AddBillSelectProvider(String),
    AddBillSelectPlan {
        slug: String,
        plan_id: String,
    },
    AddBillCustomForProvider(String),
    AddBillBack,
    AddBillNameChanged(String),
    AddBillPriceChanged(String),
    AddBillToggleCurrencyPicker,
    AddBillCurrencySearchChanged(String),
    AddBillSelectCurrency(String),
    AddBillSelectCategory(ServiceCategory),
    AddBillToggleIconPicker,
    AddBillSelectIcon(&'static str),
    AddBillSelectSchedule(SchedulePreset),
    AddBillCustomEveryChanged(String),
    AddBillCustomUnitSelected(CustomIntervalUnit),
    AddBillDueDateYear(i32),
    AddBillDueDateMonth(u32),
    AddBillDueDateDay(u32),
    AddBillToggleTrial(bool),
    AddBillSelectTrialEndMode(TrialEndMode),
    AddBillTrialDaysChanged(String),
    AddBillTrialEndYear(i32),
    AddBillTrialEndMonth(u32),
    AddBillTrialEndDay(u32),
    AddBillToggleTrialAutoRenews(bool),
    AddBillSelectPostTrialCycle(RecurringCycleKind),
    AddBillSelectColor(HexColor),
    AddBillCancelUrlChanged(String),
    AddBillNotesChanged(String),
    AddBillSubmit,

    // Glass & Appearance (Settings)
    SelectSettingsTab(SettingsTab),
    SelectThemeMode(ThemeMode),
    SelectSurfaceStyle(SurfaceStyle),
    #[allow(dead_code)]
    SelectPreset(GlassPresetId),
    SelectAccent(GlassAccentId),
    ToggleRadarBackdrop(bool),
    SetTextScale(TextScale),
    SetSmokeAlpha(f32),
    SetBlurPx(f32),
    SetCornerRadius(f32),
    SetRimIntensity(f32),
    SetIor(f32),
    ToggleCursorTrack(bool),
    ResetActivePreset,

    // Onboarding Setup Guide
    OnboardingNext,
    OnboardingBack,
    OnboardingSkip,
    OnboardingPickCurrency(String),
    OnboardingCurrencySearch(String),
    OnboardingPickThemeMode(ThemeMode),
    OnboardingPickSurface(SurfaceStyle),
    #[allow(dead_code)]
    OnboardingPickPreset(GlassPresetId),
    OnboardingPickAccent(GlassAccentId),
    OnboardingAddFirstBill,
    OnboardingLoadSamples,
    ClearSampleBills,
    ReplayOnboarding,

    // Simplified Settings & Windows Integration
    ToggleSettings,
    ToggleSettingsAdvanced,
    ToggleAutoCheckUpdates(bool),
    CurrencySearchChanged(String),
    SelectHomeCurrency(String),
    HourlyRateInputChanged(String),
    ApplyHourlyRate,
    SetCloseBehavior(AppCloseBehavior),
    ToggleStartWithWindows(bool),
    ToggleStrictOffline(bool),
    ToggleReducedMotion(bool),
    QuietStartPicked(Option<String>),
    QuietEndPicked(Option<String>),
    StartHotkeyRecord,
    CancelHotkeyRecord,
    KeyEvent(keyboard::Event),

    // Import / Export / Catalog & FX Refresh
    ImportWebJson,
    ExportBackupJson,
    ExportIcsCalendar,
    FxRefreshed(Result<FxRateSnapshot, String>),
    CatalogRefreshed(Result<String, String>),
    RefreshCatalogAndRates,

    // Free E2E Sync (Backup & Privacy tab)
    SyncGenerateKey,
    SyncVerifyWordChanged(usize, String),
    SyncConfirmVerifyWords,
    SyncCancelKeySetup,
    SyncRestoreKeyInputChanged(String),
    SyncRestoreKeySubmit,
    SyncRevealKeyToggle,
    SyncDeleteLocalKey,
    SyncExportEncryptedVault,
    SyncImportAutoVault,
    SyncWifiStartHost,
    SyncWifiStopHost,
    SyncWifiPollTick,
    SyncWifiJoinUriChanged(String),
    SyncWifiJoinSubmit,
    SyncCopyWifiCode,
    ToggleSyncAdvanced,
    SyncPickVaultFolder,
    SyncFolderNow,
    SyncFolderClear,
    SyncWebDavUrlChanged(String),
    SyncWebDavUserChanged(String),
    SyncWebDavPasswordChanged(String),
    SyncWebDavSyncNow,
    SyncWebDavFinished(Result<String, String>),
    OpenSupportUrl,

    // In-App Auto-Updater
    CheckForUpdatesBackground,
    CheckForUpdatesManual,
    UpdateCheckFinished {
        manual: bool,
        result: Result<UpdateCheckOutcome, String>,
    },
    StartUpdateDownload,
    UpdateDownloadFinished {
        version: SemVer,
        staged_path: PathBuf,
        result: Result<(), String>,
    },
    DismissUpdateBanner,

    // Quick View & Global Dismiss
    ToggleMiniRadarMode,
    DismissOverlays,

    // Automated Visual Verification Harness (--screenshot-suite)
    ScreenshotWaitDone,
    ScreenshotCaptured(iced::window::Screenshot),
}
