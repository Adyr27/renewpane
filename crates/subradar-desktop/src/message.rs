use iced::keyboard;
use iced::Point;
use subradar_core::domain::ids::SubscriptionId;
use subradar_core::domain::settings::{
    AppCloseBehavior, GlassAccentId, GlassPresetId, QualityTierOverride, SyncedUserSettings,
    TextScale,
};
use subradar_core::domain::subscription::{ServiceCategory, Subscription};
use subradar_core::fx::convert::FxRateSnapshot;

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

    // Quick-Type bar
    QuickInputChanged(String),
    QuickInputSubmit,
    FocusQuickInput,

    // Split Cockpit & Subscriptions
    ToggleHoursMode,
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
    ToggleShowAllRadar,

    // Services Drawer (67 services)
    ToggleLogoShelf,
    LogoShelfSearchChanged(String),
    LogoShelfCategorySelected(Option<ServiceCategory>),
    AddFromCatalog(String),

    // Glass & Appearance (wired in Settings)
    SelectSettingsTab(SettingsTab),
    SelectPreset(GlassPresetId),
    SelectAccent(GlassAccentId),
    ToggleRadarBackdrop(bool),
    SetTextScale(TextScale),
    SetQualityTier(QualityTierOverride),
    ToggleAsciiMode(bool),
    SetSmokeAlpha(f32),
    SetBlurPx(f32),
    SetCornerRadius(f32),
    SetRimIntensity(f32),
    SetIor(f32),
    SetDispersion(f32),
    SetGrainAmount(f32),
    SetLightAngle(f32),
    ToggleCursorTrack(bool),
    ResetActivePreset,

    // Tutorial (4-step interactive)
    TutorialNext,
    TutorialBack,
    TutorialSkip,
    ReplayTutorial,

    // Settings & Windows Integration
    ToggleSettings,
    CurrencySearchChanged(String),
    SelectHomeCurrency(String),
    HourlyRateInputChanged(String),
    ApplyHourlyRate,
    SetCloseBehavior(AppCloseBehavior),
    ToggleStartWithWindows(bool),
    ToggleStrictOffline(bool),
    ToggleReducedMotion(bool),
    QuietStartChanged(String),
    QuietEndChanged(String),
    ApplyQuietHours,
    StartHotkeyRecord,
    CancelHotkeyRecord,
    KeyEvent(keyboard::Event),

    // Import / Export / FX
    ImportWebJson,
    ExportBackupJson,
    ExportIcsCalendar,
    RefreshFx,
    FxRefreshed(Result<FxRateSnapshot, String>),

    // Mini-Radar & Global Dismiss
    ToggleMiniRadarMode,
    DismissOverlays,

    // Automated Visual Verification Harness (--screenshot-suite)
    ScreenshotWaitDone,
    ScreenshotCaptured(iced::window::Screenshot),
}
