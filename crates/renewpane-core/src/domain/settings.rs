use serde::{Deserialize, Serialize};

use super::ids::{
    HexColor, IsoCurrencyCode, IsoTimestamp, PositiveHourlyRateMinor, ValidationError,
};

/// Locked 10-color clean neutral palette (zero neon).
pub mod palette {
    pub const PAPER_50: &str = "#F3F1EC";
    pub const STONE_200: &str = "#DAD6CD";
    pub const SLATE_600: &str = "#6B6F76";
    pub const GRAPHITE_900: &str = "#1F1E1C";
    pub const INDIGO_600: &str = "#3A4FD1";
    pub const SKY_500: &str = "#4C93C9";
    pub const CORAL_500: &str = "#E2664B";
    pub const AMBER_400: &str = "#E0A23A";
    pub const SAGE_500: &str = "#6E8A6A";
    pub const CRIMSON_600: &str = "#C23B3B";

    // Elevation neutrals
    pub const GRAPHITE_950: &str = "#141312";
    pub const GRAPHITE_800: &str = "#3B3A38";
    pub const STONE_500: &str = "#A3A19F";
    pub const STONE_400: &str = "#BFBCB6";
    pub const STONE_300: &str = "#DDDAD4";
    pub const PAPER_100: &str = "#EFEBE2";

    pub const TEN_COLOR_ANCHORS: [&str; 10] = [
        PAPER_50,
        STONE_200,
        SLATE_600,
        GRAPHITE_900,
        INDIGO_600,
        SKY_500,
        CORAL_500,
        AMBER_400,
        SAGE_500,
        CRIMSON_600,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    Paper,
    Cockpit,
}

impl ThemeMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Paper => "paper",
            Self::Cockpit => "cockpit",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "paper" => Some(Self::Paper),
            "cockpit" => Some(Self::Cockpit),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HoursOfWorkConfig {
    pub enabled: bool,
    pub hourly_rate_minor: Option<PositiveHourlyRateMinor>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum AlertSchedule {
    Enabled {
        enabled: bool,
        lead_days: [u8; 2],
        email: String,
        timezone: String,
    },
    Disabled {
        enabled: bool,
        email: Option<String>,
        timezone: String,
    },
}

impl AlertSchedule {
    pub fn disabled(timezone: impl Into<String>) -> Self {
        Self::Disabled {
            enabled: false,
            email: None,
            timezone: timezone.into(),
        }
    }

    pub fn is_enabled(&self) -> bool {
        match self {
            Self::Enabled { enabled, .. } | Self::Disabled { enabled, .. } => *enabled,
        }
    }

    pub fn email(&self) -> Option<&str> {
        match self {
            Self::Enabled { email, .. } => Some(email.as_str()),
            Self::Disabled { email, .. } => email.as_deref(),
        }
    }

    pub fn timezone(&self) -> &str {
        match self {
            Self::Enabled { timezone, .. } | Self::Disabled { timezone, .. } => timezone.as_str(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GlassPresetId {
    LiquidGlass,
    SmokedObsidian,
    WarmPaper,
    StoneStudio,
}

impl GlassPresetId {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::LiquidGlass => "liquid_glass",
            Self::SmokedObsidian => "smoked_obsidian",
            Self::WarmPaper => "warm_paper",
            Self::StoneStudio => "stone_studio",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "liquid_glass" | "graphite_frost" => Some(Self::LiquidGlass),
            "smoked_obsidian" => Some(Self::SmokedObsidian),
            "warm_paper" => Some(Self::WarmPaper),
            "stone_studio" => Some(Self::StoneStudio),
            _ => None,
        }
    }

    pub fn all() -> [Self; 4] {
        [
            Self::LiquidGlass,
            Self::SmokedObsidian,
            Self::WarmPaper,
            Self::StoneStudio,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GlassAccentId {
    LiquidGlass,
    Coral,
    Sage,
    Sky,
    Amber,
}

impl GlassAccentId {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::LiquidGlass => "liquid_glass",
            Self::Coral => "coral",
            Self::Sage => "sage",
            Self::Sky => "sky",
            Self::Amber => "amber",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "liquid_glass" => Some(Self::LiquidGlass),
            "coral" => Some(Self::Coral),
            "sage" => Some(Self::Sage),
            "sky" => Some(Self::Sky),
            "amber" => Some(Self::Amber),
            _ => None,
        }
    }

    pub fn all() -> [Self; 5] {
        [
            Self::LiquidGlass,
            Self::Coral,
            Self::Sage,
            Self::Sky,
            Self::Amber,
        ]
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::LiquidGlass => "Liquid Glass",
            Self::Coral => "Coral",
            Self::Sage => "Sage",
            Self::Sky => "Sky",
            Self::Amber => "Amber",
        }
    }

    pub fn hex(self) -> Option<&'static str> {
        match self {
            Self::LiquidGlass => None,
            Self::Coral => Some(palette::CORAL_500),
            Self::Sage => Some(palette::SAGE_500),
            Self::Sky => Some(palette::SKY_500),
            Self::Amber => Some(palette::AMBER_400),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextScale {
    Normal,
    Large,
}

impl TextScale {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Large => "large",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "normal" => Some(Self::Normal),
            "large" => Some(Self::Large),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Normal => "Normal",
            Self::Large => "Large",
        }
    }

    pub fn factor(self) -> f32 {
        match self {
            Self::Normal => 1.0,
            Self::Large => 1.125,
        }
    }
}

pub fn default_corner_radius() -> f32 {
    14.0
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GlassPresetSpec {
    pub id: GlassPresetId,
    pub label: &'static str,
    pub is_light: bool,
    pub base_canvas: HexColor,
    pub recessed_well: HexColor,
    pub glass_tint: HexColor,
    pub primary_ink: HexColor,
    pub muted_ink: HexColor,
    pub rim_color: HexColor,
    pub ior: f32,
    pub dispersion: f32,
    pub blur_px: f32,
    pub smoke_alpha: f32,
    pub rim_intensity: f32,
    pub grain_amount: f32,
    pub corner_radius: f32,
    pub light_angle_rad: f32,
}

impl GlassPresetId {
    pub fn spec(self) -> GlassPresetSpec {
        let hex = |s: &str| HexColor::parse(s).expect("valid palette hex");
        match self {
            Self::LiquidGlass => GlassPresetSpec {
                id: self,
                label: "Liquid Glass",
                is_light: false,
                base_canvas: hex(palette::GRAPHITE_950),
                recessed_well: hex(palette::GRAPHITE_900),
                glass_tint: hex(palette::GRAPHITE_900),
                primary_ink: hex(palette::PAPER_50),
                muted_ink: hex(palette::STONE_300),
                rim_color: hex(palette::PAPER_50),
                ior: 1.42,
                dispersion: 0.05,
                blur_px: 18.0,
                smoke_alpha: 0.48,
                rim_intensity: 0.34,
                grain_amount: 0.025,
                corner_radius: 14.0,
                light_angle_rad: 5.4978,
            },
            Self::SmokedObsidian => GlassPresetSpec {
                id: self,
                label: "Smoked Obsidian",
                is_light: false,
                base_canvas: hex(palette::GRAPHITE_950),
                recessed_well: hex(palette::GRAPHITE_900),
                glass_tint: hex(palette::GRAPHITE_900),
                primary_ink: hex(palette::PAPER_50),
                muted_ink: hex(palette::STONE_400),
                rim_color: hex(palette::PAPER_50),
                ior: 1.42,
                dispersion: 0.04,
                blur_px: 20.0,
                smoke_alpha: 0.72,
                rim_intensity: 0.30,
                grain_amount: 0.030,
                corner_radius: 14.0,
                light_angle_rad: 5.4978,
            },
            Self::WarmPaper => GlassPresetSpec {
                id: self,
                label: "Warm Paper",
                is_light: true,
                base_canvas: hex(palette::PAPER_50),
                recessed_well: hex(palette::PAPER_100),
                glass_tint: hex(palette::PAPER_50),
                primary_ink: hex(palette::GRAPHITE_900),
                muted_ink: hex(palette::GRAPHITE_800),
                rim_color: hex(palette::PAPER_50),
                ior: 1.30,
                dispersion: 0.02,
                blur_px: 16.0,
                smoke_alpha: 0.88,
                rim_intensity: 0.26,
                grain_amount: 0.020,
                corner_radius: 14.0,
                light_angle_rad: 5.4978,
            },
            Self::StoneStudio => GlassPresetSpec {
                id: self,
                label: "Stone Studio",
                is_light: true,
                base_canvas: hex(palette::STONE_200),
                recessed_well: hex("#E6E2DA"),
                glass_tint: hex(palette::PAPER_50),
                primary_ink: hex(palette::GRAPHITE_900),
                muted_ink: hex(palette::GRAPHITE_800),
                rim_color: hex(palette::PAPER_50),
                ior: 1.34,
                dispersion: 0.02,
                blur_px: 14.0,
                smoke_alpha: 0.86,
                rim_intensity: 0.28,
                grain_amount: 0.025,
                corner_radius: 14.0,
                light_angle_rad: 5.4978,
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GlassUniformConfig {
    pub ior: f32,
    pub dispersion: f32,
    pub blur_px: f32,
    pub smoke_alpha: f32,
    pub rim_intensity: f32,
    pub grain_amount: f32,
    #[serde(default = "default_corner_radius")]
    pub corner_radius: f32,
    pub light_angle_rad: f32,
    pub cursor_track: bool,
}

impl From<&GlassPresetSpec> for GlassUniformConfig {
    fn from(spec: &GlassPresetSpec) -> Self {
        Self {
            ior: spec.ior,
            dispersion: spec.dispersion,
            blur_px: spec.blur_px,
            smoke_alpha: spec.smoke_alpha,
            rim_intensity: spec.rim_intensity,
            grain_amount: spec.grain_amount,
            corner_radius: spec.corner_radius,
            light_angle_rad: spec.light_angle_rad,
            cursor_track: true,
        }
    }
}

impl Default for GlassUniformConfig {
    fn default() -> Self {
        Self::from(&GlassPresetId::LiquidGlass.spec())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QualityTierOverride {
    Auto,
    Tier1,
    Tier2,
    Tier3,
}

impl QualityTierOverride {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Tier1 => "tier1",
            Self::Tier2 => "tier2",
            Self::Tier3 => "tier3",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "auto" => Some(Self::Auto),
            "tier1" => Some(Self::Tier1),
            "tier2" => Some(Self::Tier2),
            "tier3" => Some(Self::Tier3),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppCloseBehavior {
    MinimizeToTray,
    Quit,
}

impl AppCloseBehavior {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::MinimizeToTray => "minimize_to_tray",
            Self::Quit => "quit",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "minimize_to_tray" => Some(Self::MinimizeToTray),
            "quit" => Some(Self::Quit),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GuidedTutorialStep {
    Step1AddFirstBill,
    Step2HomeCurrencyAndHours,
    Step3TrialBombAndCancelUrl,
    Step4GlassTunerAndHotkey,
    Completed,
    Skipped,
}

impl GuidedTutorialStep {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Step1AddFirstBill => "step1_add_first_bill",
            Self::Step2HomeCurrencyAndHours => "step2_home_currency_and_hours",
            Self::Step3TrialBombAndCancelUrl => "step3_trial_bomb_and_cancel_url",
            Self::Step4GlassTunerAndHotkey => "step4_glass_tuner_and_hotkey",
            Self::Completed => "completed",
            Self::Skipped => "skipped",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "step1_add_first_bill" => Some(Self::Step1AddFirstBill),
            "step2_home_currency_and_hours" => Some(Self::Step2HomeCurrencyAndHours),
            "step3_trial_bomb_and_cancel_url" => Some(Self::Step3TrialBombAndCancelUrl),
            "step4_glass_tuner_and_hotkey" => Some(Self::Step4GlassTunerAndHotkey),
            "completed" => Some(Self::Completed),
            "skipped" => Some(Self::Skipped),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OnboardingStep {
    PickCurrency,
    PickTheme,
    FirstBill,
    Completed,
    Skipped,
}

impl OnboardingStep {
    pub fn completed() -> Self {
        Self::Completed
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::PickCurrency => "pick_currency",
            Self::PickTheme => "pick_theme",
            Self::FirstBill => "first_bill",
            Self::Completed => "completed",
            Self::Skipped => "skipped",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "pick_currency" => Some(Self::PickCurrency),
            "pick_theme" => Some(Self::PickTheme),
            "first_bill" => Some(Self::FirstBill),
            "completed" => Some(Self::Completed),
            "skipped" => Some(Self::Skipped),
            _ => None,
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::PickCurrency => Self::PickTheme,
            Self::PickTheme => Self::FirstBill,
            Self::FirstBill => Self::Completed,
            Self::Completed | Self::Skipped => self,
        }
    }

    pub fn prev(self) -> Self {
        match self {
            Self::PickTheme => Self::PickCurrency,
            Self::FirstBill => Self::PickTheme,
            _ => self,
        }
    }

    pub fn is_active(self) -> bool {
        matches!(self, Self::PickCurrency | Self::PickTheme | Self::FirstBill)
    }

    pub fn index(self) -> Option<u8> {
        match self {
            Self::PickCurrency => Some(0),
            Self::PickTheme => Some(1),
            Self::FirstBill => Some(2),
            Self::Completed | Self::Skipped => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PaydaySplitConfig {
    pub enabled: bool,
    pub day_a: u8,
    pub day_b: u8,
}

impl PaydaySplitConfig {
    pub fn validate(&self) -> Result<(), ValidationError> {
        if self.day_a < 1 || self.day_b > 31 || self.day_a >= self.day_b {
            return Err(ValidationError::InvalidPaydayRange {
                day_a: self.day_a,
                day_b: self.day_b,
            });
        }
        Ok(())
    }
}

impl Default for PaydaySplitConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            day_a: 15,
            day_b: 30,
        }
    }
}

/// Synced Web v1 settings shape.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncedUserSettings {
    pub home_currency: IsoCurrencyCode,
    pub theme: ThemeMode,
    pub hours_of_work: HoursOfWorkConfig,
    pub alerts: AlertSchedule,
    pub updated_at: IsoTimestamp,
}

fn default_true() -> bool {
    true
}

/// Full Windows v1/v1.1 settings (Web v1 synced fields + Windows-local preferences).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserSettings {
    pub synced: SyncedUserSettings,
    pub glass_preset: GlassPresetId,
    pub glass_uniforms: GlassUniformConfig,
    pub glass_accent: GlassAccentId,
    pub radar_backdrop: bool,
    pub text_scale: TextScale,
    pub quality_tier_override: QualityTierOverride,
    pub ascii_mode: bool,
    pub strict_offline: bool,
    #[serde(default = "default_true")]
    pub auto_check_updates: bool,
    pub close_behavior: AppCloseBehavior,
    pub start_with_windows: bool,
    pub global_hotkey: String,
    pub quiet_hours_start: Option<String>,
    pub quiet_hours_end: Option<String>,
    /// Legacy; does not drive UI.
    pub tutorial_step: GuidedTutorialStep,
    #[serde(default = "OnboardingStep::completed")]
    pub onboarding_step: OnboardingStep,
    #[serde(default)]
    pub payday_split: PaydaySplitConfig,
    #[serde(default = "default_true")]
    pub still_using_prompts: bool,
    #[serde(default)]
    pub privacy_frost: bool,
}

impl UserSettings {
    pub fn default_new(now: IsoTimestamp) -> Self {
        Self {
            synced: SyncedUserSettings {
                home_currency: IsoCurrencyCode::parse("USD").expect("USD valid"),
                theme: ThemeMode::Cockpit,
                hours_of_work: HoursOfWorkConfig {
                    enabled: false,
                    hourly_rate_minor: None,
                },
                alerts: AlertSchedule::disabled("UTC"),
                updated_at: now,
            },
            glass_preset: GlassPresetId::LiquidGlass,
            glass_uniforms: GlassUniformConfig::default(),
            glass_accent: GlassAccentId::LiquidGlass,
            radar_backdrop: false,
            text_scale: TextScale::Normal,
            quality_tier_override: QualityTierOverride::Auto,
            ascii_mode: false,
            strict_offline: false,
            auto_check_updates: true,
            close_behavior: AppCloseBehavior::MinimizeToTray,
            start_with_windows: false,
            global_hotkey: "Ctrl+Shift+R".to_string(),
            quiet_hours_start: None,
            quiet_hours_end: None,
            tutorial_step: GuidedTutorialStep::Step1AddFirstBill,
            onboarding_step: OnboardingStep::PickCurrency,
            payday_split: PaydaySplitConfig::default(),
            still_using_prompts: true,
            privacy_frost: false,
        }
    }
}
