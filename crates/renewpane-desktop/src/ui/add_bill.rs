use chrono::{Datelike, Duration, Local};
use iced::widget::{
    button, column, container, pick_list, row, scrollable, text, text_input, toggler, tooltip,
    Space,
};
use iced::{Alignment, Border, Color, Element, Length, Padding};
use renewpane_core::catalog::brand_icons::{
    default_icon_slug_for_category, get_brand_icon, get_custom_icon, CUSTOM_ICONS,
};
use renewpane_core::catalog::services::{
    CatalogPlan, CatalogRegistry, CatalogService, PriceResolutionSource, ServiceRegion,
};
use renewpane_core::domain::billing_math::{add_days, days_between, days_in_month};
use renewpane_core::domain::ids::{
    HexColor, IsoCurrencyCode, IsoDate, IsoTimestamp, MinorUnitAmount, SafeHttpUrl, ServiceSlug,
    SubscriptionId,
};
use renewpane_core::domain::subscription::{
    BillingCycle, CustomIntervalUnit, RecurringCycleKind, ServiceCategory, Subscription,
    SubscriptionStatus,
};
use renewpane_core::fx::convert::{
    format_minor_amount, from_minor_units, to_minor_units, FxRateSnapshot,
};
use renewpane_core::fx::currencies::{get_currency_info, CURRENCIES};

use crate::glass::uniforms::GlassElevation;
use crate::message::Message;
use crate::theme::palette::{hex_to_color, with_alpha, CRIMSON, GRAPHITE_950, PAPER, SAGE};
use crate::theme::presets::ResolvedTheme;
use crate::ui::{
    brand_icon_widget, chevron_svg, custom_icon_svg, font_medium, font_semibold, glass_card,
    glass_pick_list_menu_style, glass_pick_list_style, glass_text_input_style, pill_button_style,
    segmented_well_style, slim_scrollable_style, slim_vertical_direction, toggler_style,
    ChevronDir,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct CategoryOption(ServiceCategory);

impl std::fmt::Display for CategoryOption {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0.display_label())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct MonthOption(u32);

impl std::fmt::Display for MonthOption {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let name = match self.0 {
            1 => "Jan",
            2 => "Feb",
            3 => "Mar",
            4 => "Apr",
            5 => "May",
            6 => "Jun",
            7 => "Jul",
            8 => "Aug",
            9 => "Sep",
            10 => "Oct",
            11 => "Nov",
            12 => "Dec",
            _ => "Jan",
        };
        f.write_str(name)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct DayOption(u32);

impl std::fmt::Display for DayOption {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct YearOption(i32);

impl std::fmt::Display for YearOption {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

pub fn update_iso_date_part(
    raw: &str,
    new_year: Option<i32>,
    new_month: Option<u32>,
    new_day: Option<u32>,
) -> String {
    let fallback = Local::now().date_naive();
    let parsed = IsoDate::parse(raw.trim())
        .map(|d| d.as_naive())
        .unwrap_or(fallback);
    let y = new_year.unwrap_or_else(|| parsed.year());
    let m = new_month.unwrap_or_else(|| parsed.month()).clamp(1, 12);
    let max_d = days_in_month(y, m);
    let d = new_day.unwrap_or_else(|| parsed.day()).clamp(1, max_d);
    format!("{y:04}-{m:02}-{d:02}")
}

fn build_date_picker_row<'a>(
    theme: &ResolvedTheme,
    iso_str: &str,
    on_month: fn(u32) -> Message,
    on_day: fn(u32) -> Message,
    on_year: fn(i32) -> Message,
) -> Element<'a, Message> {
    let fallback = Local::now().date_naive();
    let naive = IsoDate::parse(iso_str.trim())
        .map(|d| d.as_naive())
        .unwrap_or(fallback);
    let cur_y = naive.year();
    let cur_m = naive.month();
    let max_d = days_in_month(cur_y, cur_m);
    let cur_d = naive.day().clamp(1, max_d);

    let months: Vec<MonthOption> = (1..=12).map(MonthOption).collect();
    let days: Vec<DayOption> = (1..=max_d).map(DayOption).collect();
    let base_y = fallback.year();
    let min_y = (base_y - 1).min(cur_y);
    let max_y = (base_y + 5).max(cur_y);
    let years: Vec<YearOption> = (min_y..=max_y).map(YearOption).collect();

    row![
        pick_list(months, Some(MonthOption(cur_m)), move |opt| on_month(opt.0))
            .text_size(theme.scale_font(14.0))
            .padding([7, 10])
            .width(Length::Fixed(84.0))
            .style(glass_pick_list_style(theme))
            .menu_style(glass_pick_list_menu_style(theme)),
        pick_list(days, Some(DayOption(cur_d)), move |opt| on_day(opt.0))
            .text_size(theme.scale_font(14.0))
            .padding([7, 10])
            .width(Length::Fixed(72.0))
            .style(glass_pick_list_style(theme))
            .menu_style(glass_pick_list_menu_style(theme)),
        pick_list(years, Some(YearOption(cur_y)), move |opt| on_year(opt.0))
            .text_size(theme.scale_font(14.0))
            .padding([7, 10])
            .width(Length::Fixed(92.0))
            .style(glass_pick_list_style(theme))
            .menu_style(glass_pick_list_menu_style(theme)),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .into()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddBillCategoryFilter {
    All,
    Streaming,
    Music,
    AiAndWork,
    Cloud,
    Gaming,
    PhoneAndInternet,
    HealthAndFitness,
    HomeAndBills,
    NewsAndShopping,
    Other,
}

impl AddBillCategoryFilter {
    pub const ROW_ONE: [Self; 6] = [
        Self::All,
        Self::Streaming,
        Self::Music,
        Self::AiAndWork,
        Self::Cloud,
        Self::Gaming,
    ];

    pub const ROW_TWO: [Self; 5] = [
        Self::PhoneAndInternet,
        Self::HealthAndFitness,
        Self::HomeAndBills,
        Self::NewsAndShopping,
        Self::Other,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Streaming => "Streaming",
            Self::Music => "Music",
            Self::AiAndWork => "AI & Work",
            Self::Cloud => "Cloud",
            Self::Gaming => "Gaming",
            Self::PhoneAndInternet => "Phone & Internet",
            Self::HealthAndFitness => "Health & Fitness",
            Self::HomeAndBills => "Home & Bills",
            Self::NewsAndShopping => "News & Shopping",
            Self::Other => "Other",
        }
    }

    pub fn matches(self, category: ServiceCategory) -> bool {
        match self {
            Self::All => true,
            Self::Streaming => category == ServiceCategory::Streaming,
            Self::Music => category == ServiceCategory::Music,
            Self::AiAndWork => {
                matches!(
                    category,
                    ServiceCategory::Ai | ServiceCategory::Productivity
                )
            }
            Self::Cloud => category == ServiceCategory::Cloud,
            Self::Gaming => category == ServiceCategory::Gaming,
            Self::PhoneAndInternet => category == ServiceCategory::Telecom,
            Self::HealthAndFitness => category == ServiceCategory::Fitness,
            Self::HomeAndBills => matches!(
                category,
                ServiceCategory::Housing
                    | ServiceCategory::Utilities
                    | ServiceCategory::Family
                    | ServiceCategory::Insurance
                    | ServiceCategory::Transport
            ),
            Self::NewsAndShopping => {
                matches!(category, ServiceCategory::News | ServiceCategory::Shopping)
            }
            Self::Other => category == ServiceCategory::Other,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AddBillStep {
    Browse,
    PickPlan { slug: String },
    Form { from_slug: Option<String> },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SchedulePreset {
    Weekly,
    Every2Weeks,
    Monthly,
    Every3Months,
    Yearly,
    Custom,
}

impl SchedulePreset {
    pub const ALL: [Self; 6] = [
        Self::Weekly,
        Self::Every2Weeks,
        Self::Monthly,
        Self::Every3Months,
        Self::Yearly,
        Self::Custom,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Weekly => "Weekly",
            Self::Every2Weeks => "Every 2 weeks",
            Self::Monthly => "Monthly",
            Self::Every3Months => "Every 3 months",
            Self::Yearly => "Yearly",
            Self::Custom => "Custom",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrialEndMode {
    DurationDays,
    EndDate,
}

#[derive(Debug, Clone)]
pub struct AddBillDraft {
    pub editing_id: Option<SubscriptionId>,
    pub editing_status: Option<SubscriptionStatus>,
    pub editing_created_at: Option<IsoTimestamp>,
    pub service_slug: Option<ServiceSlug>,
    pub name: String,
    pub price_input: String,
    pub currency_code: IsoCurrencyCode,
    pub currency_picker_open: bool,
    pub currency_search: String,
    pub category: ServiceCategory,
    pub icon_picker_open: bool,
    pub schedule_preset: SchedulePreset,
    pub custom_every_input: String,
    pub custom_unit: CustomIntervalUnit,
    pub due_date_input: String,
    pub is_trial: bool,
    pub trial_end_mode: TrialEndMode,
    pub trial_days_input: String,
    pub trial_end_date_input: String,
    pub trial_auto_renews: bool,
    pub post_trial_cycle: RecurringCycleKind,
    pub brand_color: HexColor,
    pub cancel_url_input: String,
    pub cancel_steps_hint: Option<String>,
    pub notes_input: String,
    pub validation_error: Option<String>,
    pub submitting: bool,
}

impl AddBillDraft {
    pub fn blank(home_currency: IsoCurrencyCode, default_due_date: IsoDate) -> Self {
        let trial_end = add_days(default_due_date, 7);
        Self {
            editing_id: None,
            editing_status: None,
            editing_created_at: None,
            service_slug: None,
            name: String::new(),
            price_input: String::new(),
            currency_code: home_currency,
            currency_picker_open: false,
            currency_search: String::new(),
            category: ServiceCategory::Other,
            icon_picker_open: false,
            schedule_preset: SchedulePreset::Monthly,
            custom_every_input: "2".to_string(),
            custom_unit: CustomIntervalUnit::Weeks,
            due_date_input: default_due_date.format_iso(),
            is_trial: false,
            trial_end_mode: TrialEndMode::DurationDays,
            trial_days_input: "7".to_string(),
            trial_end_date_input: trial_end.format_iso(),
            trial_auto_renews: true,
            post_trial_cycle: RecurringCycleKind::Monthly,
            brand_color: HexColor::parse("#1F1E1C").expect("valid hex"),
            cancel_url_input: String::new(),
            cancel_steps_hint: None,
            notes_input: String::new(),
            validation_error: None,
            submitting: false,
        }
    }

    pub fn from_plan(
        svc: &CatalogService,
        plan: &CatalogPlan,
        home_currency: IsoCurrencyCode,
        fx: &FxRateSnapshot,
        default_due_date: IsoDate,
    ) -> Self {
        let mut draft = Self::blank(home_currency, default_due_date);
        draft.service_slug = ServiceSlug::parse(&svc.slug).ok();
        draft.name = svc.name.clone();
        draft.category = svc.category;
        draft.brand_color = HexColor::parse(&svc.brand_color)
            .unwrap_or_else(|_| HexColor::parse("#1F1E1C").expect("valid hex"));
        draft.cancel_url_input = svc.cancel_url.clone();
        draft.cancel_steps_hint = if svc.cancel_steps_hint.trim().is_empty() {
            None
        } else {
            Some(svc.cancel_steps_hint.clone())
        };

        let resolved = plan.resolve_price(home_currency, fx);
        draft.currency_code = resolved.currency;
        draft.price_input = format_major_input(resolved.amount_minor, resolved.currency);

        let preset = match plan.cycle {
            RecurringCycleKind::Weekly => SchedulePreset::Weekly,
            RecurringCycleKind::Monthly => SchedulePreset::Monthly,
            RecurringCycleKind::Quarterly => SchedulePreset::Every3Months,
            RecurringCycleKind::Yearly => SchedulePreset::Yearly,
        };
        draft.schedule_preset = preset;
        draft.post_trial_cycle = plan.cycle;

        if let Some(days) = plan.trial_days {
            draft.is_trial = true;
            draft.trial_days_input = days.to_string();
            draft.trial_end_date_input = add_days(default_due_date, i64::from(days)).format_iso();
            draft.trial_auto_renews = plan.trial_auto_renews;
        }
        draft
    }

    pub fn from_provider_custom(
        svc: &CatalogService,
        home_currency: IsoCurrencyCode,
        default_due_date: IsoDate,
    ) -> Self {
        let mut draft = Self::blank(home_currency, default_due_date);
        draft.service_slug = ServiceSlug::parse(&svc.slug).ok();
        draft.name = svc.name.clone();
        draft.category = svc.category;
        draft.brand_color = HexColor::parse(&svc.brand_color)
            .unwrap_or_else(|_| HexColor::parse("#1F1E1C").expect("valid hex"));
        draft.cancel_url_input = svc.cancel_url.clone();
        draft.cancel_steps_hint = if svc.cancel_steps_hint.trim().is_empty() {
            None
        } else {
            Some(svc.cancel_steps_hint.clone())
        };
        draft
    }

    pub fn from_subscription(sub: &Subscription) -> Self {
        let mut draft = Self {
            editing_id: Some(sub.id),
            editing_status: Some(sub.status.clone()),
            editing_created_at: Some(sub.created_at),
            service_slug: sub.service_slug.clone(),
            name: sub.name.clone(),
            price_input: format_major_input(sub.amount_minor, sub.currency_code),
            currency_code: sub.currency_code,
            currency_picker_open: false,
            currency_search: String::new(),
            category: sub.category,
            icon_picker_open: false,
            schedule_preset: SchedulePreset::Monthly,
            custom_every_input: "2".to_string(),
            custom_unit: CustomIntervalUnit::Weeks,
            due_date_input: IsoDate::from_naive(Local::now().date_naive()).format_iso(),
            is_trial: false,
            trial_end_mode: TrialEndMode::DurationDays,
            trial_days_input: "7".to_string(),
            trial_end_date_input: IsoDate::from_naive(Local::now().date_naive()).format_iso(),
            trial_auto_renews: true,
            post_trial_cycle: RecurringCycleKind::Monthly,
            brand_color: sub.brand_color,
            cancel_url_input: sub
                .cancel_url
                .as_ref()
                .map(|u| u.as_str().to_string())
                .unwrap_or_default(),
            cancel_steps_hint: sub.cancel_steps_hint.clone(),
            notes_input: sub.notes.clone(),
            validation_error: None,
            submitting: false,
        };

        match &sub.cycle {
            BillingCycle::Trial {
                duration_days,
                trial_ends_on,
                post_trial_cycle,
                post_trial_amount_minor,
                auto_renews,
            } => {
                draft.is_trial = true;
                draft.trial_end_mode = TrialEndMode::EndDate;
                draft.trial_days_input = duration_days.to_string();
                draft.trial_end_date_input = trial_ends_on.format_iso();
                draft.due_date_input = trial_ends_on.format_iso();
                draft.trial_auto_renews = *auto_renews;
                draft.post_trial_cycle = *post_trial_cycle;
                draft.price_input = format_major_input(*post_trial_amount_minor, sub.currency_code);
            }
            BillingCycle::Weekly { anchor_date } => {
                draft.schedule_preset = SchedulePreset::Weekly;
                draft.due_date_input = anchor_date.format_iso();
            }
            BillingCycle::Monthly { anchor_date, .. } => {
                draft.schedule_preset = SchedulePreset::Monthly;
                draft.due_date_input = anchor_date.format_iso();
            }
            BillingCycle::Quarterly { anchor_date, .. } => {
                draft.schedule_preset = SchedulePreset::Every3Months;
                draft.due_date_input = anchor_date.format_iso();
            }
            BillingCycle::Yearly { anchor_date, .. } => {
                draft.schedule_preset = SchedulePreset::Yearly;
                draft.due_date_input = anchor_date.format_iso();
            }
            BillingCycle::CustomInterval {
                every,
                unit,
                anchor_date,
            } => {
                draft.due_date_input = anchor_date.format_iso();
                if *every == 2 && *unit == CustomIntervalUnit::Weeks {
                    draft.schedule_preset = SchedulePreset::Every2Weeks;
                } else {
                    draft.schedule_preset = SchedulePreset::Custom;
                    draft.custom_every_input = every.to_string();
                    draft.custom_unit = *unit;
                }
            }
        }
        draft
    }

    pub fn apply_real_life_template(&mut self, template_id: &str) {
        self.icon_picker_open = false;
        self.validation_error = None;
        match template_id {
            "rent" => {
                self.name = "Monthly Rent".to_string();
                self.category = ServiceCategory::Housing;
                self.service_slug = ServiceSlug::parse("icon-home").ok();
                self.schedule_preset = SchedulePreset::Monthly;
                self.brand_color = HexColor::parse("#64748B").expect("valid hex");
            }
            "electric" => {
                self.name = "Electricity Bill".to_string();
                self.category = ServiceCategory::Utilities;
                self.service_slug = ServiceSlug::parse("icon-bolt").ok();
                self.schedule_preset = SchedulePreset::Monthly;
                self.brand_color = HexColor::parse("#E0A23A").expect("valid hex");
            }
            "water" => {
                self.name = "Water Bill".to_string();
                self.category = ServiceCategory::Utilities;
                self.service_slug = ServiceSlug::parse("icon-droplet").ok();
                self.schedule_preset = SchedulePreset::Monthly;
                self.brand_color = HexColor::parse("#4C93C9").expect("valid hex");
            }
            "gym" => {
                self.name = "Gym Membership".to_string();
                self.category = ServiceCategory::Fitness;
                self.service_slug = ServiceSlug::parse("icon-dumbbell").ok();
                self.schedule_preset = SchedulePreset::Every2Weeks;
                self.brand_color = HexColor::parse("#6E8A6A").expect("valid hex");
            }
            "insurance" => {
                self.name = "Car Insurance".to_string();
                self.category = ServiceCategory::Insurance;
                self.service_slug = ServiceSlug::parse("icon-shield").ok();
                self.schedule_preset = SchedulePreset::Every3Months;
                self.brand_color = HexColor::parse("#334155").expect("valid hex");
            }
            _ => {
                self.service_slug = None;
            }
        }
    }

    pub fn build_subscription(
        &self,
        today: IsoDate,
        now_ts: IsoTimestamp,
    ) -> Result<Subscription, String> {
        let name = self.name.trim();
        let name_len = name.chars().count();
        if name_len == 0 || name_len > 80 {
            return Err("Please enter a bill name (1 to 80 characters).".to_string());
        }

        let notes = self.notes_input.trim();
        if notes.chars().count() > 500 {
            return Err("Notes must be 500 characters or fewer.".to_string());
        }

        let cancel_url = {
            let trimmed = self.cancel_url_input.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(SafeHttpUrl::parse(trimmed).map_err(|_| {
                    "Cancel page link must start with https:// or http://.".to_string()
                })?)
            }
        };

        let parse_price = || -> Result<MinorUnitAmount, String> {
            let raw = self.price_input.trim().replace(',', "");
            if raw.is_empty() {
                return Err("Please enter a price amount.".to_string());
            }
            let major: f64 = raw
                .parse()
                .map_err(|_| "Please enter a valid number for the price.".to_string())?;
            if !major.is_finite() || major < 0.0 {
                return Err("Price cannot be negative.".to_string());
            }
            to_minor_units(major, self.currency_code)
                .map_err(|_| "Price is too large or invalid for this currency.".to_string())
        };

        let (cycle, amount_minor) =
            if self.is_trial {
                let (duration_days, trial_ends_on) = match self.trial_end_mode {
                    TrialEndMode::DurationDays => {
                        let days: u16 = self.trial_days_input.trim().parse().map_err(|_| {
                            "Enter trial length as a whole number of days.".to_string()
                        })?;
                        if days == 0 || days > 3650 {
                            return Err("Trial length must be between 1 and 3650 days.".to_string());
                        }
                        (days, add_days(today, i64::from(days)))
                    }
                    TrialEndMode::EndDate => {
                        let end_date = IsoDate::parse(self.trial_end_date_input.trim())
                            .map_err(|_| "Please pick a valid trial end date.".to_string())?;
                        let diff = days_between(today, end_date).clamp(1, 3650) as u16;
                        (diff, end_date)
                    }
                };

                let post_trial_amount_minor = if self.trial_auto_renews {
                    parse_price()?
                } else if self.price_input.trim().is_empty() {
                    MinorUnitAmount::ZERO
                } else {
                    parse_price()?
                };

                (
                    BillingCycle::Trial {
                        duration_days,
                        trial_ends_on,
                        post_trial_cycle: self.post_trial_cycle,
                        post_trial_amount_minor,
                        auto_renews: self.trial_auto_renews,
                    },
                    MinorUnitAmount::ZERO,
                )
            } else {
                let price = parse_price()?;
                let anchor_date = IsoDate::parse(self.due_date_input.trim())
                    .map_err(|_| "Please pick a valid next bill date.".to_string())?;
                let naive = anchor_date.as_naive();
                let day_of_month = naive.day() as u8;
                let month = naive.month() as u8;

                let cycle = match self.schedule_preset {
                    SchedulePreset::Weekly => BillingCycle::Weekly { anchor_date },
                    SchedulePreset::Every2Weeks => BillingCycle::CustomInterval {
                        every: 2,
                        unit: CustomIntervalUnit::Weeks,
                        anchor_date,
                    },
                    SchedulePreset::Monthly => BillingCycle::Monthly {
                        day_of_month,
                        anchor_date,
                    },
                    SchedulePreset::Every3Months => BillingCycle::Quarterly {
                        day_of_month,
                        anchor_date,
                    },
                    SchedulePreset::Yearly => BillingCycle::Yearly {
                        month,
                        day_of_month,
                        anchor_date,
                    },
                    SchedulePreset::Custom => {
                        let every: u16 = self.custom_every_input.trim().parse().map_err(|_| {
                            "Custom repeat number must be a whole number.".to_string()
                        })?;
                        let max_allowed = self.custom_unit.max_every();
                        if every == 0 || every > max_allowed {
                            return Err(format!(
                                "Custom repeat must be between 1 and {max_allowed} {}.",
                                self.custom_unit.label_plural()
                            ));
                        }
                        BillingCycle::CustomInterval {
                            every,
                            unit: self.custom_unit,
                            anchor_date,
                        }
                    }
                };
                (cycle, price)
            };

        cycle
            .validate()
            .map_err(|e| format!("Invalid schedule: {e}"))?;

        Ok(Subscription {
            id: self.editing_id.unwrap_or_else(SubscriptionId::new_v4),
            name: name.to_string(),
            service_slug: self.service_slug.clone(),
            category: self.category,
            amount_minor,
            currency_code: self.currency_code,
            cycle,
            status: self
                .editing_status
                .clone()
                .unwrap_or(SubscriptionStatus::Active),
            cancel_url,
            cancel_steps_hint: self
                .cancel_steps_hint
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToString::to_string),
            notes: notes.to_string(),
            brand_color: self.brand_color,
            created_at: self.editing_created_at.unwrap_or(now_ts),
            updated_at: now_ts,
            deleted_at: None,
        })
    }
}

#[derive(Debug, Clone)]
pub struct AddBillModalState {
    pub step: AddBillStep,
    pub search_query: String,
    pub category_filter: AddBillCategoryFilter,
    pub draft: AddBillDraft,
}

impl AddBillModalState {
    pub fn new(home_currency: IsoCurrencyCode, default_due_date: IsoDate) -> Self {
        Self {
            step: AddBillStep::Browse,
            search_query: String::new(),
            category_filter: AddBillCategoryFilter::All,
            draft: AddBillDraft::blank(home_currency, default_due_date),
        }
    }

    pub fn for_edit(sub: &Subscription) -> Self {
        Self {
            step: AddBillStep::Form {
                from_slug: sub.service_slug.as_ref().map(|s| s.as_str().to_string()),
            },
            search_query: String::new(),
            category_filter: AddBillCategoryFilter::All,
            draft: AddBillDraft::from_subscription(sub),
        }
    }

    pub fn start_custom(&mut self, home_currency: IsoCurrencyCode, default_due_date: IsoDate) {
        self.draft = AddBillDraft::blank(home_currency, default_due_date);
        self.step = AddBillStep::Form { from_slug: None };
    }

    pub fn start_custom_with_name(
        &mut self,
        name: String,
        home_currency: IsoCurrencyCode,
        default_due_date: IsoDate,
    ) {
        self.draft = AddBillDraft::blank(home_currency, default_due_date);
        self.draft.name = name;
        self.step = AddBillStep::Form { from_slug: None };
    }

    pub fn select_provider(
        &mut self,
        slug: &str,
        catalog: &CatalogRegistry,
        home_currency: IsoCurrencyCode,
        fx: &FxRateSnapshot,
        default_due_date: IsoDate,
    ) {
        let Some(svc) = catalog.find_by_slug(slug) else {
            return;
        };
        if svc.plans.len() > 1 {
            self.step = AddBillStep::PickPlan {
                slug: slug.to_string(),
            };
        } else {
            let plan = CatalogRegistry::primary_plan(svc);
            self.draft = AddBillDraft::from_plan(svc, plan, home_currency, fx, default_due_date);
            self.step = AddBillStep::Form {
                from_slug: Some(slug.to_string()),
            };
        }
    }

    pub fn select_plan(
        &mut self,
        slug: &str,
        plan_id: &str,
        catalog: &CatalogRegistry,
        home_currency: IsoCurrencyCode,
        fx: &FxRateSnapshot,
        default_due_date: IsoDate,
    ) {
        let Some(svc) = catalog.find_by_slug(slug) else {
            return;
        };
        let plan = svc
            .plans
            .iter()
            .find(|p| p.id == plan_id)
            .unwrap_or_else(|| CatalogRegistry::primary_plan(svc));
        self.draft = AddBillDraft::from_plan(svc, plan, home_currency, fx, default_due_date);
        self.step = AddBillStep::Form {
            from_slug: Some(slug.to_string()),
        };
    }

    pub fn start_custom_for_provider(
        &mut self,
        slug: &str,
        catalog: &CatalogRegistry,
        home_currency: IsoCurrencyCode,
        default_due_date: IsoDate,
    ) {
        let Some(svc) = catalog.find_by_slug(slug) else {
            self.start_custom(home_currency, default_due_date);
            return;
        };
        self.draft = AddBillDraft::from_provider_custom(svc, home_currency, default_due_date);
        self.step = AddBillStep::Form {
            from_slug: Some(slug.to_string()),
        };
    }

    /// Returns `true` if the modal should close (e.g. Back while editing an existing bill).
    pub fn go_back(&mut self, catalog: &CatalogRegistry) -> bool {
        if self.draft.editing_id.is_some() {
            return true;
        }
        match &self.step {
            AddBillStep::Browse => true,
            AddBillStep::PickPlan { .. } => {
                self.step = AddBillStep::Browse;
                false
            }
            AddBillStep::Form { from_slug } => {
                if let Some(slug) = from_slug {
                    if catalog
                        .find_by_slug(slug)
                        .is_some_and(|svc| svc.plans.len() > 1)
                    {
                        self.step = AddBillStep::PickPlan { slug: slug.clone() };
                        return false;
                    }
                }
                self.step = AddBillStep::Browse;
                false
            }
        }
    }
}

fn format_major_input(minor: MinorUnitAmount, code: IsoCurrencyCode) -> String {
    let decimals = get_currency_info(code.as_str())
        .map(|i| i.decimals)
        .unwrap_or(2);
    let major = from_minor_units(minor, code);
    if decimals == 0 {
        format!("{:.0}", major)
    } else {
        format!("{:.*}", usize::from(decimals), major)
    }
}

fn cycle_suffix(cycle: RecurringCycleKind) -> &'static str {
    match cycle {
        RecurringCycleKind::Weekly => "per week",
        RecurringCycleKind::Monthly => "per month",
        RecurringCycleKind::Quarterly => "every 3 months",
        RecurringCycleKind::Yearly => "per year",
    }
}

fn truncate_text(s: &str, max_chars: usize) -> String {
    let count = s.chars().count();
    if count <= max_chars {
        return s.to_string();
    }
    let mut out: String = s.chars().take(max_chars.saturating_sub(3)).collect();
    out.push_str("...");
    out
}

pub fn view_add_bill_modal<'a>(
    theme: &ResolvedTheme,
    state: &'a AddBillModalState,
    catalog: &'a CatalogRegistry,
    home_currency: IsoCurrencyCode,
    fx: &FxRateSnapshot,
    reduced_motion: bool,
) -> Element<'a, Message> {
    let modal_r = theme.modal_radius();

    let body = match &state.step {
        AddBillStep::Browse => {
            view_browse_step(theme, state, catalog, home_currency, fx, reduced_motion)
        }
        AddBillStep::PickPlan { slug } => {
            view_pick_plan_step(theme, slug, catalog, home_currency, fx)
        }
        AddBillStep::Form { from_slug } => {
            view_form_step(theme, &state.draft, from_slug.as_deref(), catalog)
        }
    };

    let modal = glass_card(
        theme,
        body,
        22,
        modal_r,
        GlassElevation::FloatingModal,
        None,
    )
    .width(Length::Fixed(900.0));

    let scrim = if theme.spec.is_light {
        with_alpha(hex_to_color("#D5CEC2"), 0.62)
    } else {
        with_alpha(GRAPHITE_950, 0.74)
    };
    container(modal)
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .style(move |_| container::Style {
            background: Some(scrim.into()),
            ..Default::default()
        })
        .into()
}

fn view_browse_step<'a>(
    theme: &ResolvedTheme,
    state: &'a AddBillModalState,
    catalog: &'a CatalogRegistry,
    home_currency: IsoCurrencyCode,
    fx: &FxRateSnapshot,
    _reduced_motion: bool,
) -> Element<'a, Message> {
    let ctrl_r = theme.control_radius();
    let well_r = theme.well_radius();

    let header = row![
        column![
            text("Add a Bill or Free Trial")
                .size(theme.scale_font(20.0))
                .font(font_semibold())
                .color(theme.primary_ink),
            text(format!(
                "Pick from {} services or add any custom bill of your own",
                catalog.services().len()
            ))
            .size(theme.scale_font(15.0))
            .color(theme.muted_ink),
        ]
        .spacing(3),
        Space::with_width(Length::Fill),
        button(
            text("Close")
                .size(theme.scale_font(15.0))
                .font(font_medium())
                .color(theme.primary_ink)
        )
        .height(Length::Fixed(42.0))
        .padding([8, 18])
        .style(pill_button_style(
            theme.recessed_well,
            theme.primary_ink,
            ctrl_r
        ))
        .on_press(Message::CloseAddBillModal),
    ]
    .align_y(Alignment::Center);

    let custom_cta = button(
        row![
            column![
                text("+ Add your own bill or trial")
                    .size(theme.scale_font(16.0))
                    .font(font_semibold())
                    .color(theme.primary_cta_text()),
                text("Rent, electricity, water, insurance, gym, or anything else")
                    .size(theme.scale_font(14.0))
                    .color(with_alpha(theme.primary_cta_text(), 0.86)),
            ]
            .spacing(2),
            Space::with_width(Length::Fill),
            text("Create custom →")
                .size(theme.scale_font(15.0))
                .font(font_semibold())
                .color(theme.primary_cta_text()),
        ]
        .align_y(Alignment::Center)
        .width(Length::Fill),
    )
    .width(Length::Fill)
    .padding([12, 18])
    .style(theme.primary_cta_style(well_r))
    .on_press(Message::AddBillStartCustom);

    let search_input = text_input(
        "Search services (Netflix, Spotify, ChatGPT, Globe, Rent...)",
        &state.search_query,
    )
    .on_input(Message::AddBillSearchChanged)
    .size(theme.scale_font(15.0))
    .padding([10, 14])
    .style(glass_text_input_style(theme));

    let make_chip_row = |items: &[AddBillCategoryFilter]| -> Element<'a, Message> {
        let mut r = row![].spacing(6);
        for &cat in items {
            let active = state.category_filter == cat;
            let btn = button(
                text(cat.label())
                    .size(theme.scale_font(13.0))
                    .font(if active {
                        font_semibold()
                    } else {
                        font_medium()
                    })
                    .width(Length::Fill)
                    .align_x(iced::alignment::Horizontal::Center),
            )
            .width(Length::Fill)
            .padding([7, 8]);
            let btn = if active {
                btn.style(theme.active_pill_style(ctrl_r))
            } else {
                btn.style(pill_button_style(
                    theme.recessed_well,
                    theme.primary_ink,
                    ctrl_r,
                ))
            };
            r = r.push(btn.on_press(Message::AddBillCategorySelected(cat)));
        }
        r.into()
    };

    let cat_filters = column![
        make_chip_row(&AddBillCategoryFilter::ROW_ONE),
        make_chip_row(&AddBillCategoryFilter::ROW_TWO),
    ]
    .spacing(6);

    let q = state.search_query.trim().to_ascii_lowercase();
    let mut filtered: Vec<&CatalogService> = catalog
        .services()
        .iter()
        .filter(|svc| {
            if !state.category_filter.matches(svc.category) {
                return false;
            }
            if q.is_empty() {
                return true;
            }
            svc.name.to_ascii_lowercase().contains(&q)
                || svc.slug.to_ascii_lowercase().contains(&q)
                || svc
                    .aliases
                    .iter()
                    .any(|a| a.to_ascii_lowercase().contains(&q))
        })
        .collect();

    if q.is_empty() {
        let is_ph = home_currency.as_str() == "PHP";
        filtered.sort_by_key(|svc| {
            let has_local = CatalogRegistry::has_local_price(svc, home_currency);
            let is_global = svc.region == ServiceRegion::Global;
            match (has_local, is_global || is_ph) {
                (true, true) => 0u8,
                (true, false) => 1,
                (false, true) => 2,
                (false, false) => 3,
            }
        });
    }

    let card_h = (64.0 * theme.text_scale.factor()).ceil();
    let mut grid = column![].spacing(8);

    if filtered.is_empty() {
        let query_clean = state.search_query.trim().to_string();
        let empty_btn_label = if query_clean.is_empty() {
            "+ Add your own bill".to_string()
        } else {
            format!(
                "+ Add \"{}\" as your own bill",
                truncate_text(&query_clean, 28)
            )
        };
        grid = grid.push(
            container(
                column![
                    text("No matching service in the catalog.")
                        .size(theme.scale_font(16.0))
                        .font(font_medium())
                        .color(theme.primary_ink),
                    text("You can still track any bill, utility, or trial using a custom name.")
                        .size(theme.scale_font(14.0))
                        .color(theme.muted_ink),
                    button(
                        text(empty_btn_label)
                            .size(theme.scale_font(15.0))
                            .font(font_semibold())
                            .color(theme.accent_text())
                    )
                    .height(Length::Fixed(44.0))
                    .padding([10, 18])
                    .style(theme.active_pill_style(ctrl_r))
                    .on_press(Message::AddBillStartCustomWithName(query_clean)),
                ]
                .spacing(10)
                .align_x(Alignment::Center),
            )
            .width(Length::Fill)
            .padding(32)
            .center_x(Length::Fill),
        );
    } else {
        for chunk in filtered.chunks(3) {
            let mut r = row![].spacing(8);
            for svc in chunk {
                let primary = CatalogRegistry::primary_plan_for_currency(svc, home_currency);
                let resolved = primary.resolve_price(home_currency, fx);
                let price_label = format!(
                    "{} {}",
                    format_minor_amount(resolved.amount_minor, resolved.currency),
                    cycle_suffix(primary.cycle)
                );
                let (plans_badge, badge_color) = if svc.plans.len() > 1 {
                    (format!("{} plans ›", svc.plans.len()), theme.muted_ink)
                } else {
                    ("+ Add".to_string(), theme.primary_ink)
                };

                let card_btn = button(
                    row![
                        brand_icon_widget(
                            Some(svc.slug.as_str()),
                            svc.category,
                            svc.brand_color.as_str(),
                            28.0,
                            theme.spec.is_light,
                        ),
                        column![
                            text(truncate_text(&svc.name, 20))
                                .size(theme.scale_font(15.0))
                                .font(font_medium())
                                .color(theme.primary_ink),
                            text(price_label)
                                .size(theme.scale_font(13.0))
                                .color(theme.muted_ink),
                        ]
                        .spacing(2)
                        .width(Length::Fill),
                        text(plans_badge)
                            .size(theme.scale_font(13.0))
                            .font(font_medium())
                            .color(badge_color),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .height(Length::Fixed(card_h))
                .padding([8, 12])
                .style(pill_button_style(
                    theme.recessed_well,
                    theme.primary_ink,
                    well_r,
                ))
                .on_press(Message::AddBillSelectProvider(svc.slug.clone()));

                r = r.push(card_btn);
            }
            for _ in chunk.len()..3 {
                r = r.push(Space::with_width(Length::Fill));
            }
            grid = grid.push(r);
        }
    }

    let scroll_h = 4.0 * card_h + 3.0 * 8.0 + 8.0;
    column![
        header,
        custom_cta,
        search_input,
        cat_filters,
        scrollable(
            container(grid)
                .padding(Padding {
                    top: 4.0,
                    right: 16.0,
                    bottom: 4.0,
                    left: 0.0,
                })
                .width(Length::Fill),
        )
        .direction(slim_vertical_direction())
        .style(slim_scrollable_style(theme))
        .height(Length::Fixed(scroll_h)),
    ]
    .spacing(12)
    .into()
}

fn view_pick_plan_step<'a>(
    theme: &ResolvedTheme,
    slug: &'a str,
    catalog: &'a CatalogRegistry,
    home_currency: IsoCurrencyCode,
    fx: &FxRateSnapshot,
) -> Element<'a, Message> {
    let ctrl_r = theme.control_radius();
    let well_r = theme.well_radius();
    let small_r = (ctrl_r * 0.75).round();

    let Some(svc) = catalog.find_by_slug(slug) else {
        return column![
            text("Service not found.")
                .size(theme.scale_font(16.0))
                .color(theme.primary_ink),
            button(text("Back").size(theme.scale_font(15.0))).on_press(Message::AddBillBack),
        ]
        .spacing(12)
        .into();
    };

    let header = row![
        button(
            text("← Back")
                .size(theme.scale_font(15.0))
                .font(font_medium())
                .color(theme.primary_ink)
        )
        .height(Length::Fixed(42.0))
        .padding([8, 14])
        .style(pill_button_style(
            theme.recessed_well,
            theme.primary_ink,
            ctrl_r
        ))
        .on_press(Message::AddBillBack),
        Space::with_width(10),
        brand_icon_widget(
            Some(svc.slug.as_str()),
            svc.category,
            svc.brand_color.as_str(),
            32.0,
            theme.spec.is_light,
        ),
        column![
            text(format!("Pick your {} plan", svc.name))
                .size(theme.scale_font(20.0))
                .font(font_semibold())
                .color(theme.primary_ink),
            text(format!(
                "Prices shown in {} (you can edit the exact price on the next step)",
                home_currency.as_str()
            ))
            .size(theme.scale_font(14.0))
            .color(theme.muted_ink),
        ]
        .spacing(2),
        Space::with_width(Length::Fill),
        button(
            text("Close")
                .size(theme.scale_font(15.0))
                .font(font_medium())
                .color(theme.primary_ink)
        )
        .height(Length::Fixed(42.0))
        .padding([8, 16])
        .style(pill_button_style(
            theme.recessed_well,
            theme.primary_ink,
            ctrl_r
        ))
        .on_press(Message::CloseAddBillModal),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let home_code = home_currency.as_str();
    let has_local_plan = svc
        .plans
        .iter()
        .any(|p| p.regional_prices.contains_key(home_code) || p.default_currency == home_code);

    let mut display_plans: Vec<(
        &CatalogPlan,
        renewpane_core::catalog::services::ResolvedPlanPrice,
    )> = svc
        .plans
        .iter()
        .filter(|p| {
            !has_local_plan
                || p.regional_prices.contains_key(home_code)
                || p.default_currency == home_code
        })
        .map(|p| (p, p.resolve_price(home_currency, fx)))
        .collect();

    display_plans.sort_by_key(|(p, resolved)| {
        let cycle_rank = match p.cycle {
            RecurringCycleKind::Weekly => 0u8,
            RecurringCycleKind::Monthly => 1,
            RecurringCycleKind::Quarterly => 2,
            RecurringCycleKind::Yearly => 3,
        };
        (cycle_rank, resolved.amount_minor.get())
    });

    let plan_count = display_plans.len();
    let mut plan_list = column![].spacing(10);
    for (plan, resolved) in display_plans {
        let formatted_price = format_minor_amount(resolved.amount_minor, resolved.currency);
        let subtitle = match resolved.source {
            PriceResolutionSource::LocalRegional => {
                format!("Official local price, {}", cycle_suffix(plan.cycle))
            }
            PriceResolutionSource::ConvertedFromFx {
                base_currency,
                base_minor,
            } => format!(
                "Estimated from {} ({}), {}",
                format_minor_amount(base_minor, base_currency),
                base_currency.as_str(),
                cycle_suffix(plan.cycle)
            ),
            PriceResolutionSource::DefaultFallback => cycle_suffix(plan.cycle).to_string(),
        };

        let mut badges = row![].spacing(8).align_y(Alignment::Center);
        if plan.popular {
            let pop_bg = theme.accent_color();
            let pop_border = theme.accent_border();
            let pop_fg = theme.accent_text();
            badges = badges.push(
                container(
                    text("Most common")
                        .size(theme.scale_font(13.0))
                        .font(font_semibold())
                        .color(pop_fg),
                )
                .padding([3, 10])
                .style(move |_| container::Style {
                    background: Some(pop_bg.into()),
                    border: Border {
                        color: pop_border,
                        width: 1.0,
                        radius: small_r.into(),
                    },
                    ..Default::default()
                }),
            );
        }
        if let Some(days) = plan.trial_days {
            badges = badges.push(
                container(
                    text(format!("{days}-day free trial"))
                        .size(theme.scale_font(13.0))
                        .font(font_semibold())
                        .color(PAPER),
                )
                .padding([3, 10])
                .style(move |_| container::Style {
                    background: Some(SAGE.into()),
                    border: Border {
                        radius: small_r.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }),
            );
        }

        let plan_btn = button(
            row![
                column![
                    row![
                        text(&plan.label)
                            .size(theme.scale_font(16.0))
                            .font(font_semibold())
                            .color(theme.primary_ink),
                        badges,
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                    text(subtitle)
                        .size(theme.scale_font(13.0))
                        .color(theme.muted_ink),
                ]
                .spacing(3)
                .width(Length::Fill),
                text(formatted_price)
                    .size(theme.scale_font(18.0))
                    .font(font_semibold())
                    .color(theme.primary_ink),
                Space::with_width(8),
                text("Select →")
                    .size(theme.scale_font(15.0))
                    .font(font_medium())
                    .color(theme.primary_ink),
            ]
            .spacing(10)
            .align_y(Alignment::Center)
            .width(Length::Fill),
        )
        .width(Length::Fill)
        .padding([10, 16])
        .style(pill_button_style(
            theme.recessed_well,
            theme.primary_ink,
            well_r,
        ))
        .on_press(Message::AddBillSelectPlan {
            slug: svc.slug.clone(),
            plan_id: plan.id.clone(),
        });

        plan_list = plan_list.push(plan_btn);
    }

    let custom_for_provider_btn = button(
        row![
            text(format!("Use a different price or plan for {}", svc.name))
                .size(theme.scale_font(15.0))
                .font(font_medium())
                .color(theme.primary_ink),
            Space::with_width(Length::Fill),
            text("Customize →")
                .size(theme.scale_font(15.0))
                .font(font_medium())
                .color(theme.muted_ink),
        ]
        .align_y(Alignment::Center)
        .width(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fixed(46.0))
    .padding([10, 18])
    .style(pill_button_style(
        with_alpha(theme.recessed_well, 0.7),
        theme.primary_ink,
        ctrl_r,
    ))
    .on_press(Message::AddBillCustomForProvider(svc.slug.clone()));

    let scroll_h = (plan_count as f32 * 76.0 + 4.0).clamp(150.0, 410.0);

    column![
        header,
        scrollable(
            container(plan_list)
                .padding(Padding {
                    top: 4.0,
                    right: 16.0,
                    bottom: 4.0,
                    left: 0.0,
                })
                .width(Length::Fill),
        )
        .direction(slim_vertical_direction())
        .style(slim_scrollable_style(theme))
        .height(Length::Fixed(scroll_h)),
        custom_for_provider_btn,
    ]
    .spacing(14)
    .into()
}

fn styled_choice_btn<'a>(
    btn: iced::widget::Button<'a, Message>,
    theme: &ResolvedTheme,
    active: bool,
    radius: f32,
) -> iced::widget::Button<'a, Message> {
    if active {
        btn.style(theme.active_pill_style(radius))
    } else {
        btn.style(pill_button_style(
            theme.recessed_well,
            theme.primary_ink,
            radius,
        ))
    }
}

fn view_form_step<'a>(
    theme: &ResolvedTheme,
    draft: &'a AddBillDraft,
    from_slug: Option<&'a str>,
    catalog: &'a CatalogRegistry,
) -> Element<'a, Message> {
    let ctrl_r = theme.control_radius();
    let well_r = theme.well_radius();
    let is_editing = draft.editing_id.is_some();

    let title = if is_editing {
        format!(
            "Edit {}",
            if draft.name.is_empty() {
                "Bill"
            } else {
                &draft.name
            }
        )
    } else if let Some(slug) = from_slug {
        let label = catalog
            .find_by_slug(slug)
            .map(|s| s.name.as_str())
            .unwrap_or("Bill");
        format!("Review & Save {label}")
    } else {
        "Add Your Own Bill or Free Trial".to_string()
    };

    let back_label = if is_editing { "Cancel" } else { "← Back" };
    let header = row![
        button(
            text(back_label)
                .size(theme.scale_font(15.0))
                .font(font_medium())
                .color(theme.primary_ink)
        )
        .height(Length::Fixed(42.0))
        .padding([8, 14])
        .style(pill_button_style(
            theme.recessed_well,
            theme.primary_ink,
            ctrl_r
        ))
        .on_press(Message::AddBillBack),
        Space::with_width(10),
        text(title)
            .size(theme.scale_font(20.0))
            .font(font_semibold())
            .color(theme.primary_ink),
        Space::with_width(Length::Fill),
        button(
            text("Close")
                .size(theme.scale_font(15.0))
                .font(font_medium())
                .color(theme.primary_ink)
        )
        .height(Length::Fixed(42.0))
        .padding([8, 16])
        .style(pill_button_style(
            theme.recessed_well,
            theme.primary_ink,
            ctrl_r
        ))
        .on_press(Message::CloseAddBillModal),
    ]
    .align_y(Alignment::Center);

    let mut form = column![].spacing(11);

    // Quick real-life starter templates when creating a blank custom bill
    if from_slug.is_none() && !is_editing {
        let templates: [(&'static str, &'static str); 5] = [
            ("rent", "Monthly Rent"),
            ("electric", "Electricity"),
            ("water", "Water"),
            ("gym", "Gym (2 weeks)"),
            ("insurance", "Car Insurance"),
        ];
        let mut tpl_row = row![text("Quick starters:")
            .size(theme.scale_font(14.0))
            .color(theme.muted_ink),]
        .spacing(8)
        .align_y(Alignment::Center);
        for (id, label) in templates {
            tpl_row = tpl_row.push(
                button(
                    text(label)
                        .size(theme.scale_font(13.0))
                        .font(font_medium())
                        .color(theme.primary_ink),
                )
                .height(Length::Fixed(36.0))
                .padding([6, 12])
                .style(pill_button_style(
                    theme.recessed_well,
                    theme.primary_ink,
                    ctrl_r,
                ))
                .on_press(Message::AddBillApplyTemplate(id)),
            );
        }
        form = form.push(tpl_row);
    }

    // 1. Name & Price + Currency row
    let curr_info = get_currency_info(draft.currency_code.as_str());
    let curr_btn_label = format!(
        "{} {}",
        draft.currency_code.as_str(),
        curr_info.map(|c| c.symbol).unwrap_or("$")
    );

    let name_price_row = row![
        column![
            text("Bill or Service Name")
                .size(theme.scale_font(14.0))
                .font(font_semibold())
                .color(theme.muted_ink),
            text_input("e.g. Monthly Rent, Netflix, Dentist", &draft.name)
                .on_input(Message::AddBillNameChanged)
                .size(theme.scale_font(16.0))
                .padding([10, 12])
                .style(glass_text_input_style(theme)),
        ]
        .spacing(5)
        .width(Length::FillPortion(5)),
        column![
            text(if draft.is_trial {
                "Price After Trial"
            } else {
                "Price"
            })
            .size(theme.scale_font(14.0))
            .font(font_semibold())
            .color(theme.muted_ink),
            row![
                text_input("0.00", &draft.price_input)
                    .on_input(Message::AddBillPriceChanged)
                    .size(theme.scale_font(16.0))
                    .padding([10, 12])
                    .width(Length::Fill)
                    .style(glass_text_input_style(theme)),
                button(
                    row![
                        text(curr_btn_label)
                            .size(theme.scale_font(15.0))
                            .font(font_semibold())
                            .color(theme.primary_ink),
                        chevron_svg(
                            if draft.currency_picker_open {
                                ChevronDir::Up
                            } else {
                                ChevronDir::Down
                            },
                            theme.primary_ink,
                            12.0,
                        ),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center)
                )
                .height(Length::Fixed(44.0))
                .padding([10, 14])
                .style(pill_button_style(
                    theme.recessed_well,
                    theme.primary_ink,
                    ctrl_r
                ))
                .on_press(Message::AddBillToggleCurrencyPicker),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        ]
        .spacing(5)
        .width(Length::FillPortion(4)),
    ]
    .spacing(14);
    form = form.push(name_price_row);

    // Optional inline currency picker
    if draft.currency_picker_open {
        let cq = draft.currency_search.trim().to_ascii_lowercase();
        let matches: Vec<_> = CURRENCIES
            .iter()
            .filter(|c| {
                cq.is_empty()
                    || c.code.to_ascii_lowercase().contains(&cq)
                    || c.name.to_ascii_lowercase().contains(&cq)
            })
            .take(12)
            .collect();
        let mut curr_grid = column![text_input(
            "Search currency (USD, PHP, EUR, GBP, JPY...)",
            &draft.currency_search
        )
        .on_input(Message::AddBillCurrencySearchChanged)
        .size(theme.scale_font(14.0))
        .padding([8, 12])
        .style(glass_text_input_style(theme)),]
        .spacing(8);

        for chunk in matches.chunks(4) {
            let mut r = row![].spacing(6);
            for c in chunk {
                let active = draft.currency_code.as_str() == c.code;
                let btn = button(
                    text(format!("{} {}", c.code, c.symbol))
                        .size(theme.scale_font(14.0))
                        .font(font_medium())
                        .width(Length::Fill)
                        .align_x(iced::alignment::Horizontal::Center),
                )
                .width(Length::Fill)
                .height(Length::Fixed(38.0))
                .padding([6, 8]);
                let btn = if active {
                    btn.style(theme.active_pill_style(ctrl_r))
                } else {
                    btn.style(pill_button_style(
                        theme.recessed_well,
                        theme.primary_ink,
                        ctrl_r,
                    ))
                };
                r = r.push(btn.on_press(Message::AddBillSelectCurrency(c.code.to_string())));
            }
            for _ in chunk.len()..4 {
                r = r.push(Space::with_width(Length::Fill));
            }
            curr_grid = curr_grid.push(r);
        }

        form = form.push(
            container(curr_grid)
                .padding(12)
                .width(Length::Fill)
                .style(segmented_well_style(theme, well_r)),
        );
    }

    // 2. Category dropdown + Icon Picker trigger + Calendar Color Swatches side-by-side (keeps Free Trial above the fold)
    let category_options: Vec<CategoryOption> = ServiceCategory::ALL
        .iter()
        .copied()
        .map(CategoryOption)
        .collect();
    let cat_picker = column![
        text("Category")
            .size(theme.scale_font(14.0))
            .font(font_semibold())
            .color(theme.muted_ink),
        pick_list(
            category_options,
            Some(CategoryOption(draft.category)),
            |opt| Message::AddBillSelectCategory(opt.0),
        )
        .text_size(theme.scale_font(14.0))
        .padding([8, 12])
        .width(Length::Fill)
        .style(glass_pick_list_style(theme))
        .menu_style(glass_pick_list_menu_style(theme)),
    ]
    .spacing(5)
    .width(Length::FillPortion(3));

    let active_custom_entry = draft
        .service_slug
        .as_ref()
        .and_then(|s| get_custom_icon(s.as_str()));
    let is_brand_logo = draft
        .service_slug
        .as_ref()
        .and_then(|s| get_brand_icon(s.as_str()))
        .is_some();
    let fallback_custom_entry = get_custom_icon(default_icon_slug_for_category(draft.category));
    let selected_icon_label = if let Some(c) = active_custom_entry {
        c.label
    } else if is_brand_logo {
        "Brand Logo"
    } else {
        fallback_custom_entry.map(|c| c.label).unwrap_or("Bills")
    };
    let effective_custom_slug = active_custom_entry
        .map(|c| c.slug)
        .or_else(|| (!is_brand_logo).then(|| default_icon_slug_for_category(draft.category)));

    let icon_trigger_bg = theme.recessed_well;
    let icon_trigger_fg = theme.primary_ink;
    let icon_trigger_border = if draft.icon_picker_open {
        theme.accent_border()
    } else {
        theme.hairline
    };
    let icon_trigger_border_w = if draft.icon_picker_open { 1.5 } else { 1.0 };
    let icon_picker_trigger = column![
        text("Icon")
            .size(theme.scale_font(14.0))
            .font(font_semibold())
            .color(theme.muted_ink),
        button(
            row![
                brand_icon_widget(
                    draft.service_slug.as_ref().map(|s| s.as_str()),
                    draft.category,
                    draft.brand_color.to_hex().as_str(),
                    22.0,
                    theme.spec.is_light,
                ),
                text(truncate_text(selected_icon_label, 12))
                    .size(theme.scale_font(14.0))
                    .font(font_medium())
                    .color(theme.primary_ink)
                    .width(Length::Fill),
                chevron_svg(
                    if draft.icon_picker_open {
                        ChevronDir::Up
                    } else {
                        ChevronDir::Down
                    },
                    theme.primary_ink,
                    11.0,
                ),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .height(Length::Fixed(38.0))
        .padding([6, 10])
        .style(move |_, status| {
            let factor = match status {
                iced::widget::button::Status::Hovered => 0.92,
                iced::widget::button::Status::Pressed => 0.85,
                _ => 1.0,
            };
            let bg = Color {
                a: (icon_trigger_bg.a * factor).clamp(0.0, 1.0),
                ..icon_trigger_bg
            };
            iced::widget::button::Style {
                background: Some(bg.into()),
                text_color: icon_trigger_fg,
                border: Border {
                    color: icon_trigger_border,
                    width: icon_trigger_border_w,
                    radius: ctrl_r.into(),
                },
                ..Default::default()
            }
        })
        .on_press(Message::AddBillToggleIconPicker),
    ]
    .spacing(5)
    .width(Length::FillPortion(2));

    // Color Swatches
    let swatches: [(&'static str, &'static str); 8] = [
        ("#1F1E1C", "Charcoal"),
        ("#E2664B", "Coral"),
        ("#6E8A6A", "Sage"),
        ("#4C93C9", "Sky"),
        ("#E0A23A", "Amber"),
        ("#0F766E", "Teal"),
        ("#64748B", "Slate"),
        ("#C23B3B", "Crimson"),
    ];
    let mut swatch_row = row![].spacing(6).align_y(Alignment::Center);

    for (hex_s, _label) in swatches {
        let hx = HexColor::parse(hex_s).expect("valid swatch hex");
        let active = draft.brand_color == hx;
        let col = hex_to_color(hex_s);
        let border_col = if active {
            theme.primary_ink
        } else {
            theme.hairline
        };
        let border_w = if active { 2.5 } else { 1.0 };
        swatch_row = swatch_row.push(
            button(Space::with_width(22).height(22))
                .width(Length::Fixed(30.0))
                .height(Length::Fixed(30.0))
                .padding(3)
                .style(move |_, _| iced::widget::button::Style {
                    background: Some(col.into()),
                    border: Border {
                        color: border_col,
                        width: border_w,
                        radius: 15.0.into(),
                    },
                    ..Default::default()
                })
                .on_press(Message::AddBillSelectColor(hx)),
        );
    }
    let color_col = column![
        text("Calendar Color")
            .size(theme.scale_font(14.0))
            .font(font_semibold())
            .color(theme.muted_ink),
        container(swatch_row)
            .height(Length::Fixed(38.0))
            .align_y(Alignment::Center),
    ]
    .spacing(5)
    .width(Length::FillPortion(4));

    form = form.push(
        row![cat_picker, icon_picker_trigger, color_col]
            .spacing(12)
            .align_y(Alignment::Start),
    );

    if draft.icon_picker_open {
        let mut icon_grid = column![row![
            text("Choose Icon")
                .size(theme.scale_font(14.0))
                .font(font_semibold())
                .color(theme.primary_ink),
            Space::with_width(10),
            container(
                text(format!("Selected: {selected_icon_label}"))
                    .size(theme.scale_font(13.0))
                    .font(font_medium())
                    .color(theme.primary_ink),
            )
            .padding([3, 10])
            .style({
                let bg = theme.recessed_well;
                let border = theme.hairline;
                move |_| container::Style {
                    background: Some(bg.into()),
                    border: Border {
                        color: border,
                        width: 1.0,
                        radius: ctrl_r.into(),
                    },
                    ..Default::default()
                }
            }),
            Space::with_width(Length::Fill),
            button(
                text("Done")
                    .size(theme.scale_font(13.0))
                    .font(font_medium())
                    .color(theme.primary_ink),
            )
            .height(Length::Fixed(30.0))
            .padding([4, 12])
            .style(pill_button_style(
                theme.recessed_well,
                theme.primary_ink,
                ctrl_r
            ))
            .on_press(Message::AddBillToggleIconPicker),
        ]
        .align_y(Alignment::Center)]
        .spacing(8);

        let tip_bg = if theme.spec.is_light {
            PAPER
        } else {
            GRAPHITE_950
        };
        let tip_fg = theme.primary_ink;
        let tip_border = theme.hairline;

        for chunk in CUSTOM_ICONS.chunks(8) {
            let mut r = row![].spacing(6);
            for entry in chunk {
                let active = effective_custom_slug == Some(entry.slug);
                let icon_fg = if active {
                    theme.accent_text()
                } else {
                    theme.primary_ink
                };
                let tile_btn = button(
                    container(custom_icon_svg(entry.slug, icon_fg, 20.0))
                        .width(Length::Fill)
                        .height(Length::Fixed(36.0))
                        .center_x(Length::Fill)
                        .center_y(Length::Fill),
                )
                .width(Length::Fill)
                .height(Length::Fixed(38.0))
                .padding(0);

                let styled_btn = if active {
                    tile_btn.style(theme.active_pill_style(ctrl_r))
                } else {
                    tile_btn.style(pill_button_style(
                        theme.recessed_well,
                        theme.primary_ink,
                        ctrl_r,
                    ))
                }
                .on_press(Message::AddBillSelectIcon(entry.slug));

                let tip = tooltip(
                    styled_btn,
                    container(
                        text(entry.label)
                            .size(theme.scale_font(12.0))
                            .font(font_medium())
                            .color(tip_fg),
                    )
                    .padding([4, 8])
                    .style(move |_| container::Style {
                        background: Some(tip_bg.into()),
                        border: Border {
                            color: tip_border,
                            width: 1.0,
                            radius: 6.0.into(),
                        },
                        ..Default::default()
                    }),
                    tooltip::Position::Top,
                );
                r = r.push(tip);
            }
            for _ in chunk.len()..8 {
                r = r.push(Space::with_width(Length::Fill));
            }
            icon_grid = icon_grid.push(r);
        }

        form = form.push(
            container(icon_grid)
                .padding(12)
                .width(Length::Fill)
                .style(segmented_well_style(theme, well_r)),
        );
    }

    // 3. Repeat Schedule & Exact Next Bill Date (shown right below color when not a trial)
    if !draft.is_trial {
        let mut sched_row = row![].spacing(6);
        for preset in SchedulePreset::ALL {
            let active = draft.schedule_preset == preset;
            let btn = styled_choice_btn(
                button(
                    text(preset.label())
                        .size(theme.scale_font(13.0))
                        .font(if active {
                            font_semibold()
                        } else {
                            font_medium()
                        })
                        .width(Length::Fill)
                        .align_x(iced::alignment::Horizontal::Center),
                )
                .width(Length::Fill)
                .height(Length::Fixed(38.0))
                .padding([6, 4]),
                theme,
                active,
                ctrl_r,
            )
            .on_press(Message::AddBillSelectSchedule(preset));
            sched_row = sched_row.push(btn);
        }

        let mut sched_col = column![
            text("How often does it repeat?")
                .size(theme.scale_font(14.0))
                .font(font_semibold())
                .color(theme.muted_ink),
            sched_row,
        ]
        .spacing(7);

        if draft.schedule_preset == SchedulePreset::Custom {
            let units = [
                (CustomIntervalUnit::Days, "Days"),
                (CustomIntervalUnit::Weeks, "Weeks"),
                (CustomIntervalUnit::Months, "Months"),
            ];
            let mut unit_row = row![
                text("Every")
                    .size(theme.scale_font(15.0))
                    .color(theme.primary_ink),
                text_input("2", &draft.custom_every_input)
                    .on_input(Message::AddBillCustomEveryChanged)
                    .size(theme.scale_font(15.0))
                    .padding([7, 12])
                    .width(Length::Fixed(84.0))
                    .style(glass_text_input_style(theme)),
            ]
            .spacing(8)
            .align_y(Alignment::Center);

            for (u, label) in units {
                let active = draft.custom_unit == u;
                let btn = styled_choice_btn(
                    button(text(label).size(theme.scale_font(14.0)).font(font_medium()))
                        .height(Length::Fixed(38.0))
                        .padding([6, 14]),
                    theme,
                    active,
                    ctrl_r,
                )
                .on_press(Message::AddBillCustomUnitSelected(u));
                unit_row = unit_row.push(btn);
            }
            sched_col = sched_col.push(unit_row);
        }

        sched_col = sched_col.push(
            row![
                text("Next Due Date")
                    .size(theme.scale_font(14.0))
                    .font(font_medium())
                    .color(theme.primary_ink),
                build_date_picker_row(
                    theme,
                    &draft.due_date_input,
                    Message::AddBillDueDateMonth,
                    Message::AddBillDueDateDay,
                    Message::AddBillDueDateYear,
                ),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
        );

        form = form.push(sched_col);
    }

    // 4. Free Trial Toggle
    form = form.push(
        container(
            row![
                column![
                    text("Is this a Free Trial?")
                        .size(theme.scale_font(15.0))
                        .font(font_semibold())
                        .color(theme.primary_ink),
                    text("Get a countdown reminder before the trial ends.")
                        .size(theme.scale_font(13.0))
                        .color(theme.muted_ink),
                ]
                .spacing(2)
                .width(Length::Fill),
                toggler(draft.is_trial)
                    .spacing(0.0)
                    .style(toggler_style(theme))
                    .on_toggle(Message::AddBillToggleTrial),
            ]
            .align_y(Alignment::Center),
        )
        .padding([9, 14])
        .width(Length::Fill)
        .style(segmented_well_style(theme, well_r)),
    );

    if draft.is_trial {
        let mode_btn_days = styled_choice_btn(
            button(
                text("Length in days")
                    .size(theme.scale_font(14.0))
                    .font(font_medium())
                    .width(Length::Fill)
                    .align_x(iced::alignment::Horizontal::Center),
            )
            .width(Length::Fill)
            .height(Length::Fixed(40.0)),
            theme,
            draft.trial_end_mode == TrialEndMode::DurationDays,
            ctrl_r,
        )
        .on_press(Message::AddBillSelectTrialEndMode(
            TrialEndMode::DurationDays,
        ));
        let mode_btn_date = styled_choice_btn(
            button(
                text("Specific end date")
                    .size(theme.scale_font(14.0))
                    .font(font_medium())
                    .width(Length::Fill)
                    .align_x(iced::alignment::Horizontal::Center),
            )
            .width(Length::Fill)
            .height(Length::Fixed(40.0)),
            theme,
            draft.trial_end_mode == TrialEndMode::EndDate,
            ctrl_r,
        )
        .on_press(Message::AddBillSelectTrialEndMode(TrialEndMode::EndDate));
        let mode_row = row![mode_btn_days, mode_btn_date].spacing(8);

        let date_or_days_input: Element<'a, Message> = match draft.trial_end_mode {
            TrialEndMode::DurationDays => row![
                text("Trial length (days):")
                    .size(theme.scale_font(14.0))
                    .color(theme.primary_ink),
                text_input("7", &draft.trial_days_input)
                    .on_input(Message::AddBillTrialDaysChanged)
                    .size(theme.scale_font(15.0))
                    .padding([8, 12])
                    .width(Length::Fixed(100.0))
                    .style(glass_text_input_style(theme)),
            ]
            .spacing(10)
            .align_y(Alignment::Center)
            .into(),
            TrialEndMode::EndDate => row![
                text("Trial Ends On")
                    .size(theme.scale_font(14.0))
                    .color(theme.primary_ink),
                build_date_picker_row(
                    theme,
                    &draft.trial_end_date_input,
                    Message::AddBillTrialEndMonth,
                    Message::AddBillTrialEndDay,
                    Message::AddBillTrialEndYear,
                ),
            ]
            .spacing(10)
            .align_y(Alignment::Center)
            .into(),
        };

        let auto_renew_yes = styled_choice_btn(
            button(
                text("Auto-renews after trial")
                    .size(theme.scale_font(14.0))
                    .font(font_medium())
                    .width(Length::Fill)
                    .align_x(iced::alignment::Horizontal::Center),
            )
            .width(Length::Fill)
            .height(Length::Fixed(40.0)),
            theme,
            draft.trial_auto_renews,
            ctrl_r,
        )
        .on_press(Message::AddBillToggleTrialAutoRenews(true));

        let auto_renew_no = styled_choice_btn(
            button(
                text("Stops automatically (no charge)")
                    .size(theme.scale_font(14.0))
                    .font(font_medium())
                    .width(Length::Fill)
                    .align_x(iced::alignment::Horizontal::Center),
            )
            .width(Length::Fill)
            .height(Length::Fixed(40.0)),
            theme,
            !draft.trial_auto_renews,
            ctrl_r,
        )
        .on_press(Message::AddBillToggleTrialAutoRenews(false));

        let auto_renew_row = row![auto_renew_yes, auto_renew_no].spacing(8);

        let mut trial_box = column![mode_row, date_or_days_input, auto_renew_row].spacing(10);

        if draft.trial_auto_renews {
            let post_cycles = [
                (RecurringCycleKind::Weekly, "Weekly"),
                (RecurringCycleKind::Monthly, "Monthly"),
                (RecurringCycleKind::Quarterly, "Every 3 months"),
                (RecurringCycleKind::Yearly, "Yearly"),
            ];
            let mut post_row = row![text("After trial, renews:")
                .size(theme.scale_font(14.0))
                .color(theme.muted_ink),]
            .spacing(6)
            .align_y(Alignment::Center);
            for (kind, label) in post_cycles {
                let active = draft.post_trial_cycle == kind;
                let btn = styled_choice_btn(
                    button(text(label).size(theme.scale_font(13.0)).font(font_medium()))
                        .height(Length::Fixed(36.0))
                        .padding([6, 12]),
                    theme,
                    active,
                    ctrl_r,
                )
                .on_press(Message::AddBillSelectPostTrialCycle(kind));
                post_row = post_row.push(btn);
            }
            trial_box = trial_box.push(post_row);
        }

        form = form.push(
            container(trial_box)
                .padding(12)
                .width(Length::Fill)
                .style(segmented_well_style(theme, well_r)),
        );
    }

    // 5. Optional Cancel URL & Notes
    let optional_row = row![
        column![
            text("Cancel Page Link (optional)")
                .size(theme.scale_font(14.0))
                .font(font_semibold())
                .color(theme.muted_ink),
            text_input("https://...", &draft.cancel_url_input)
                .on_input(Message::AddBillCancelUrlChanged)
                .size(theme.scale_font(14.0))
                .padding([9, 12])
                .style(glass_text_input_style(theme)),
        ]
        .spacing(5)
        .width(Length::Fill),
        column![
            text("Notes (optional)")
                .size(theme.scale_font(14.0))
                .font(font_semibold())
                .color(theme.muted_ink),
            text_input(
                "e.g. Shared with family, account email...",
                &draft.notes_input
            )
            .on_input(Message::AddBillNotesChanged)
            .size(theme.scale_font(14.0))
            .padding([9, 12])
            .style(glass_text_input_style(theme)),
        ]
        .spacing(5)
        .width(Length::Fill),
    ]
    .spacing(14);
    form = form.push(optional_row);

    let err_banner: Element<'a, Message> = if let Some(err) = &draft.validation_error {
        container(
            text(err)
                .size(theme.scale_font(14.0))
                .font(font_semibold())
                .color(PAPER),
        )
        .padding([10, 14])
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: Some(CRIMSON.into()),
            border: Border {
                radius: ctrl_r.into(),
                ..Default::default()
            },
            ..Default::default()
        })
        .into()
    } else {
        Space::with_height(0).into()
    };

    let submit_label = if draft.submitting {
        "Saving..."
    } else if is_editing {
        "Save Changes"
    } else {
        "Save Bill"
    };
    let submit_btn = button(
        text(submit_label)
            .size(theme.scale_font(16.0))
            .font(font_semibold())
            .color(theme.primary_cta_text()),
    )
    .height(Length::Fixed(46.0))
    .padding([10, 28])
    .style(theme.primary_cta_style(ctrl_r));
    let submit_btn = if draft.submitting {
        submit_btn
    } else {
        submit_btn.on_press(Message::AddBillSubmit)
    };

    let footer = row![Space::with_width(Length::Fill), submit_btn].align_y(Alignment::Center);

    column![
        header,
        scrollable(
            container(form)
                .padding(Padding {
                    top: 4.0,
                    right: 16.0,
                    bottom: 4.0,
                    left: 0.0,
                })
                .width(Length::Fill),
        )
        .direction(slim_vertical_direction())
        .style(slim_scrollable_style(theme))
        .height(Length::Fixed(520.0)),
        err_banner,
        footer,
    ]
    .spacing(12)
    .into()
}

/// Pure helper used by `AppState` to resolve default due date from selected calendar view.
pub fn default_due_date_for_selection(
    cal_year: i32,
    cal_month: u32,
    selected_day: Option<u32>,
) -> IsoDate {
    let now_naive = Local::now().date_naive();
    let day = selected_day.unwrap_or_else(|| now_naive.day()).clamp(1, 28);
    let naive = chrono::NaiveDate::from_ymd_opt(cal_year, cal_month, day).unwrap_or(now_naive);
    let _ = Duration::days(0);
    IsoDate::from_naive(naive)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn usd() -> IsoCurrencyCode {
        IsoCurrencyCode::parse("USD").unwrap()
    }

    fn php() -> IsoCurrencyCode {
        IsoCurrencyCode::parse("PHP").unwrap()
    }

    #[test]
    fn add_bill_step_and_multi_plan_transitions_resolve_local_prices() {
        let catalog = CatalogRegistry::embedded();
        let fx = FxRateSnapshot::bundled();
        let today = IsoDate::parse("2026-12-15").unwrap();
        let mut modal = AddBillModalState::new(php(), today);
        assert!(matches!(modal.step, AddBillStep::Browse));

        // Netflix has multiple plans -> PickPlan
        modal.select_provider("netflix", &catalog, php(), &fx, today);
        assert!(matches!(modal.step, AddBillStep::PickPlan { ref slug } if slug == "netflix"));

        // Selecting Premium (4K) resolves official PHP ₱619.00
        modal.select_plan("netflix", "premium-monthly", &catalog, php(), &fx, today);
        assert!(matches!(
            modal.step,
            AddBillStep::Form {
                from_slug: Some(ref slug)
            } if slug == "netflix"
        ));
        assert_eq!(modal.draft.name, "Netflix");
        assert_eq!(modal.draft.currency_code, php());
        assert_eq!(modal.draft.price_input, "619.00");

        // Back from Form goes back to PickPlan because Netflix has > 1 plans
        assert!(!modal.go_back(&catalog));
        assert!(matches!(modal.step, AddBillStep::PickPlan { ref slug } if slug == "netflix"));

        // Back from PickPlan goes to Browse
        assert!(!modal.go_back(&catalog));
        assert!(matches!(modal.step, AddBillStep::Browse));

        // Custom price for provider clears price while retaining provider identity
        modal.start_custom_for_provider("netflix", &catalog, php(), today);
        assert_eq!(modal.draft.price_input, "");
        assert_eq!(
            modal.draft.service_slug.as_ref().map(|s| s.as_str()),
            Some("netflix")
        );
    }

    #[test]
    fn add_bill_form_validation_and_submission_unit_tests() {
        let today = IsoDate::parse("2026-12-15").unwrap();
        let now_ts = IsoTimestamp::parse("2026-12-15T10:00:00Z").unwrap();

        // 1. Custom biweekly gym bill
        let mut draft = AddBillDraft::blank(usd(), today);
        draft.name = "Anytime Gym Custom".to_string();
        draft.price_input = "45.50".to_string();
        draft.category = ServiceCategory::Fitness;
        draft.schedule_preset = SchedulePreset::Every2Weeks;
        draft.due_date_input = "2026-12-15".to_string();

        let sub = draft
            .build_subscription(today, now_ts)
            .expect("valid biweekly bill");
        assert_eq!(sub.name, "Anytime Gym Custom");
        assert_eq!(sub.amount_minor.get(), 4550);
        assert_eq!(sub.category, ServiceCategory::Fitness);
        assert_eq!(
            sub.cycle,
            BillingCycle::CustomInterval {
                every: 2,
                unit: CustomIntervalUnit::Weeks,
                anchor_date: today,
            }
        );

        // 2. Auto-stop trial
        let mut trial_draft = AddBillDraft::blank(usd(), today);
        trial_draft.name = "Calming App Trial".to_string();
        trial_draft.is_trial = true;
        trial_draft.trial_auto_renews = false;
        trial_draft.trial_days_input = "14".to_string();
        let trial_sub = trial_draft
            .build_subscription(today, now_ts)
            .expect("valid auto-stop trial");
        assert_eq!(trial_sub.amount_minor, MinorUnitAmount::ZERO);
        assert!(matches!(
            trial_sub.cycle,
            BillingCycle::Trial {
                duration_days: 14,
                auto_renews: false,
                ..
            }
        ));

        // 3. Rejects javascript: cancel URL cleanly
        let mut bad_url = AddBillDraft::blank(usd(), today);
        bad_url.name = "Bad URL Bill".to_string();
        bad_url.price_input = "10.00".to_string();
        bad_url.cancel_url_input = "javascript:alert(1)".to_string();
        let err = bad_url.build_subscription(today, now_ts).unwrap_err();
        assert!(err.contains("https://"));

        // 4. Rejects 0 custom repeat interval
        let mut zero_custom = AddBillDraft::blank(usd(), today);
        zero_custom.name = "Bad Custom".to_string();
        zero_custom.price_input = "10.00".to_string();
        zero_custom.schedule_preset = SchedulePreset::Custom;
        zero_custom.custom_every_input = "0".to_string();
        let err2 = zero_custom.build_subscription(today, now_ts).unwrap_err();
        assert!(err2.contains("between 1 and"));
    }

    #[test]
    fn custom_templates_and_icon_picker_assign_and_persist_real_icon_slugs() {
        let today = IsoDate::parse("2026-12-15").unwrap();
        let now_ts = IsoTimestamp::parse("2026-12-15T10:00:00Z").unwrap();

        let mut modal = AddBillModalState::new(usd(), today);
        modal.start_custom(usd(), today);
        assert!(!modal.draft.icon_picker_open);

        // Templates pre-select matching custom SVG icon slugs
        modal.draft.apply_real_life_template("rent");
        assert_eq!(
            modal.draft.service_slug.as_ref().map(|s| s.as_str()),
            Some("icon-home")
        );

        modal.draft.apply_real_life_template("gym");
        assert_eq!(
            modal.draft.service_slug.as_ref().map(|s| s.as_str()),
            Some("icon-dumbbell")
        );

        // Selecting a custom icon updates service_slug and closes the picker
        modal.draft.icon_picker_open = true;
        modal.draft.service_slug = ServiceSlug::parse("icon-bolt").ok();
        modal.draft.icon_picker_open = false;
        modal.draft.price_input = "84.50".to_string();

        let saved = modal
            .draft
            .build_subscription(today, now_ts)
            .expect("custom icon bill saves cleanly");
        assert_eq!(
            saved.service_slug.as_ref().map(|s| s.as_str()),
            Some("icon-bolt")
        );
    }

    #[test]
    fn allows_apostrophes_trims_whitespace_and_rejects_unsafe_urls() {
        let today = IsoDate::parse("2026-12-15").unwrap();
        let now_ts = IsoTimestamp::parse("2026-12-15T10:00:00Z").unwrap();

        let mut draft = AddBillDraft::blank(usd(), today);
        draft.name = "  O'Reilly & McDonald's Club  ".to_string();
        draft.price_input = "  19.99  ".to_string();
        draft.cancel_url_input = "  https://oreilly.com/cancel  ".to_string();
        draft.notes_input = "  Shared account  ".to_string();
        draft.cancel_steps_hint = Some("  Account -> Cancel  ".to_string());

        let sub = draft.build_subscription(today, now_ts).unwrap();
        assert_eq!(sub.name, "O'Reilly & McDonald's Club");
        assert_eq!(sub.amount_minor.get(), 1999);
        assert_eq!(
            sub.cancel_url.as_ref().map(|u| u.as_str()),
            Some("https://oreilly.com/cancel")
        );
        assert_eq!(sub.notes, "Shared account");
        assert_eq!(sub.cancel_steps_hint.as_deref(), Some("Account -> Cancel"));
        assert_eq!(sub.created_at, now_ts);
        assert_eq!(sub.updated_at, now_ts);

        for unsafe_url in [
            "javascript:alert(1)",
            "file:///C:/Windows/System32/calc.exe",
            "data:text/html,<script>alert(1)</script>",
            "ftp://example.com/cancel",
        ] {
            let mut bad = AddBillDraft::blank(usd(), today);
            bad.name = "McDonald's".to_string();
            bad.price_input = "10.00".to_string();
            bad.cancel_url_input = unsafe_url.to_string();
            let err = bad.build_subscription(today, now_ts).unwrap_err();
            assert!(
                err.contains("https://"),
                "expected http/https error for {unsafe_url:?}, got {err:?}"
            );
        }
    }
}
