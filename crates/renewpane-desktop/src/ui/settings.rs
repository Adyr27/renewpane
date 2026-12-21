use iced::border::Radius;
use iced::widget::{
    button, column, container, pick_list, row, scrollable, slider, stack, text, text_input,
    toggler, Space,
};
use iced::{Alignment, Border, Element, Length, Padding};
use renewpane_core::catalog::services::{CatalogRegistry, CatalogSource};
use renewpane_core::domain::ids::IsoDate;
use renewpane_core::domain::settings::{
    AppCloseBehavior, GlassAccentId, SurfaceStyle, TextScale, ThemeMode, UserSettings,
    DEFAULT_SUPPORT_URL,
};
use renewpane_core::fx::currencies::CURRENCIES;
use renewpane_core::fx::staleness::FxStalenessState;

use crate::glass::uniforms::GlassElevation;
use crate::message::{Message, SettingsTab};
use crate::theme::palette::{
    hex_to_color, with_alpha, AMBER, CRIMSON, GRAPHITE, GRAPHITE_950, SAGE, SLATE,
};
use crate::theme::presets::ResolvedTheme;
use crate::ui::gliding_capsule::{gliding_item_button_style, GlidingCapsuleGroup};
use crate::ui::update_banner::UpdateUiState;
use crate::ui::{
    chevron_svg, eclipse_fold_svg, font_medium, font_semibold, glass_card,
    glass_pick_list_menu_style, glass_pick_list_style, glass_text_input_style, pill_button_style,
    segmented_well_style, slider_style, slim_scrollable_style, slim_vertical_direction,
    toggler_style, ui_icon_svg, ChevronDir, UiIconKind,
};

#[derive(Debug, Clone)]
pub struct SyncUiState {
    pub has_saved_key: bool,
    pub revealed_words: Option<Vec<String>>,
    pub pending_words: Option<Vec<String>>,
    pub verify_indices: [usize; 3],
    pub verify_inputs: [String; 3],
    pub restore_input: String,
    pub wifi_host_qr_handle: Option<iced::widget::svg::Handle>,
    pub wifi_host_uri: Option<String>,
    pub wifi_host_status: String,
    pub wifi_host_addr: Option<String>,
    pub wifi_join_uri: String,
    pub webdav_url: String,
    pub webdav_username: String,
    pub webdav_password: String,
    pub webdav_syncing: bool,
    pub status_msg: Option<String>,
    pub error_msg: Option<String>,
}

impl Default for SyncUiState {
    fn default() -> Self {
        Self {
            has_saved_key: false,
            revealed_words: None,
            pending_words: None,
            verify_indices: [1, 8, 16],
            verify_inputs: [String::new(), String::new(), String::new()],
            restore_input: String::new(),
            wifi_host_qr_handle: None,
            wifi_host_uri: None,
            wifi_host_status: String::new(),
            wifi_host_addr: None,
            wifi_join_uri: String::new(),
            webdav_url: String::new(),
            webdav_username: String::new(),
            webdav_password: String::new(),
            webdav_syncing: false,
            status_msg: None,
            error_msg: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuietTimeOption {
    pub hhmm: Option<String>,
    pub label: String,
}

impl std::fmt::Display for QuietTimeOption {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.label)
    }
}

pub fn format_hhmm_to_12h(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let (h_str, m_str) = trimmed.split_once(':')?;
    let h: u32 = h_str.parse().ok()?;
    let m: u32 = m_str.parse().ok()?;
    if h > 23 || m > 59 {
        return None;
    }
    let period = if h < 12 { "AM" } else { "PM" };
    let h12 = match h % 12 {
        0 => 12,
        v => v,
    };
    Some(format!("{h12}:{m:02} {period}"))
}

fn build_quiet_time_options(current: Option<&str>) -> (Vec<QuietTimeOption>, QuietTimeOption) {
    let mut opts = Vec::with_capacity(26);
    opts.push(QuietTimeOption {
        hhmm: None,
        label: "Off".to_string(),
    });
    for hour in 0..24u32 {
        let hhmm = format!("{hour:02}:00");
        let label = format_hhmm_to_12h(&hhmm).unwrap_or_else(|| hhmm.clone());
        opts.push(QuietTimeOption {
            hhmm: Some(hhmm),
            label,
        });
    }
    let selected = match current.and_then(|c| {
        let trimmed = c.trim();
        format_hhmm_to_12h(trimmed).map(|label| QuietTimeOption {
            hhmm: Some(trimmed.to_string()),
            label,
        })
    }) {
        Some(sel) => {
            if !opts.iter().any(|o| o.hhmm == sel.hhmm) {
                opts.push(sel.clone());
            }
            sel
        }
        None => opts[0].clone(),
    };
    (opts, selected)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CatalogRefreshUiState {
    Idle,
    Refreshing,
    Refreshed { count: usize },
    BlockedOffline,
    Failed(String),
}

#[allow(clippy::too_many_arguments)]
pub fn view_settings<'a>(
    theme: &ResolvedTheme,
    settings: &'a UserSettings,
    active_tab: SettingsTab,
    settings_advanced_open: bool,
    sync_advanced_open: bool,
    currency_search: &'a str,
    hourly_rate_input: &'a str,
    recording_hotkey: bool,
    hotkey_conflict: Option<&'a str>,
    reduced_motion: bool,
    fx_staleness: &FxStalenessState,
    catalog: &'a CatalogRegistry,
    catalog_refresh_state: &'a CatalogRefreshUiState,
    update_state: &'a UpdateUiState,
    has_active_samples: bool,
    sync_ui: &'a SyncUiState,
) -> Element<'a, Message> {
    let tabs: [(SettingsTab, &'static str); 3] = [
        (SettingsTab::General, "General"),
        (SettingsTab::AppearanceAndGlass, "Appearance & Glass"),
        (SettingsTab::BackupAndData, "Backup & Privacy"),
    ];
    let active_tab_idx = tabs.iter().position(|(t, _)| *t == active_tab).unwrap_or(0);

    let mut tab_col = column![].spacing(6).width(Length::Fill);
    for (tab, label) in tabs {
        let is_active = tab == active_tab;
        let btn = button(
            container(text(label).size(theme.scale_font(15.0)).font(if is_active {
                font_semibold()
            } else {
                font_medium()
            }))
            .width(Length::Fill)
            .height(Length::Fixed(44.0))
            .align_y(Alignment::Center)
            .padding([0, 14]),
        )
        .padding(0)
        .width(Length::Fill)
        .style(gliding_item_button_style(
            if is_active {
                theme.capsule_text()
            } else {
                theme.muted_ink
            },
            theme.primary_ink,
        ))
        .on_press(Message::SelectSettingsTab(tab));
        tab_col = tab_col.push(btn);
    }

    let ctrl_r = theme.control_radius();
    let modal_r = theme.modal_radius();

    let sidebar_tabs = GlidingCapsuleGroup::new(tab_col, theme.capsule_style(ctrl_r))
        .active(Some(active_tab_idx))
        .capsule_radius(Some(ctrl_r))
        .reduced_motion(reduced_motion);

    let sidebar_bg = if theme.spec.is_light {
        with_alpha(hex_to_color("#DAD6CD"), 0.42)
    } else {
        with_alpha(GRAPHITE_950, 0.34)
    };
    let sidebar_footer = if settings.strict_offline {
        "Offline Mode Active"
    } else {
        "Saved on this computer"
    };

    let sidebar = container(
        column![
            text("Settings")
                .size(theme.scale_font(20.0))
                .font(font_semibold())
                .color(theme.primary_ink),
            sidebar_tabs,
            Space::with_height(Length::Fill),
            text(sidebar_footer)
                .size(theme.scale_font(13.0))
                .color(theme.muted_ink),
        ]
        .spacing(14)
        .height(Length::Fill),
    )
    .width(Length::Fixed(230.0))
    .height(Length::Fill)
    .padding(18)
    .style(move |_| container::Style {
        background: Some(sidebar_bg.into()),
        border: Border {
            radius: Radius {
                top_left: modal_r,
                bottom_left: modal_r,
                top_right: 0.0,
                bottom_right: 0.0,
            },
            ..Default::default()
        },
        ..Default::default()
    });

    let hairline_col = theme.hairline;
    let vertical_hairline =
        container(Space::with_width(1).height(Length::Fill)).style(move |_| container::Style {
            background: Some(hairline_col.into()),
            ..Default::default()
        });

    let tab_title = match active_tab {
        SettingsTab::General => "General",
        SettingsTab::AppearanceAndGlass => "Appearance & Glass",
        SettingsTab::BackupAndData => "Backup & Privacy",
    };

    let right_header = container(
        row![
            text(tab_title)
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
            .height(Length::Fixed(40.0))
            .padding([8, 16])
            .style(pill_button_style(
                theme.recessed_well,
                theme.primary_ink,
                ctrl_r
            ))
            .on_press(Message::ToggleSettings),
        ]
        .align_y(Alignment::Center),
    )
    .padding(Padding {
        top: 0.0,
        right: 18.0,
        bottom: 0.0,
        left: 0.0,
    })
    .width(Length::Fill);

    let pane_body: Element<'a, Message> = match active_tab {
        SettingsTab::General => view_general_tab(
            theme,
            settings,
            settings_advanced_open,
            currency_search,
            hourly_rate_input,
            recording_hotkey,
            hotkey_conflict,
            reduced_motion,
            update_state,
            has_active_samples,
        ),
        SettingsTab::AppearanceAndGlass => view_appearance_tab(theme, settings, reduced_motion),
        SettingsTab::BackupAndData => view_backup_tab(
            theme,
            settings,
            sync_advanced_open,
            fx_staleness,
            catalog,
            catalog_refresh_state,
            sync_ui,
        ),
    };

    let right_pane = container(
        column![
            right_header,
            scrollable(
                container(pane_body)
                    .padding(Padding {
                        top: 0.0,
                        right: 18.0,
                        bottom: 24.0,
                        left: 0.0,
                    })
                    .width(Length::Fill),
            )
            .direction(slim_vertical_direction())
            .style(slim_scrollable_style(theme))
            .height(Length::Fill),
        ]
        .spacing(12)
        .height(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .padding(18);

    let modal = glass_card(
        theme,
        row![sidebar, vertical_hairline, right_pane]
            .height(Length::Fixed(678.0))
            .width(Length::Fill),
        0,
        modal_r,
        GlassElevation::FloatingModal,
        None,
    )
    .width(Length::Fixed(890.0));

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

fn section_heading<'a>(theme: &ResolvedTheme, title: &'static str) -> Element<'a, Message> {
    text(title)
        .size(theme.scale_font(14.0))
        .font(font_semibold())
        .color(theme.muted_ink)
        .into()
}

#[allow(clippy::too_many_arguments)]
fn view_general_tab<'a>(
    theme: &ResolvedTheme,
    settings: &'a UserSettings,
    settings_advanced_open: bool,
    currency_search: &'a str,
    hourly_rate_input: &'a str,
    recording_hotkey: bool,
    hotkey_conflict: Option<&'a str>,
    reduced_motion: bool,
    update_state: &'a UpdateUiState,
    has_active_samples: bool,
) -> Element<'a, Message> {
    let ctrl_r = theme.control_radius();
    let well_r = theme.well_radius();

    let q = currency_search.trim().to_ascii_lowercase();
    let matching_currencies: Vec<_> = CURRENCIES
        .iter()
        .filter(|c| {
            q.is_empty()
                || c.code.to_ascii_lowercase().contains(&q)
                || c.name.to_ascii_lowercase().contains(&q)
        })
        .take(8)
        .collect();

    let mut curr_grid = column![].spacing(6);
    for chunk in matching_currencies.chunks(4) {
        let mut r = row![].spacing(6);
        for c in chunk {
            let active = settings.synced.home_currency.as_str() == c.code;
            let btn = button(
                text(format!("{} {}", c.code, c.symbol))
                    .size(theme.scale_font(14.0))
                    .font(font_medium())
                    .width(Length::Fill)
                    .align_x(iced::alignment::Horizontal::Center),
            )
            .width(Length::Fill)
            .height(Length::Fixed(34.0))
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
            r = r.push(btn.on_press(Message::SelectHomeCurrency(c.code.to_string())));
        }
        for _ in chunk.len()..4 {
            r = r.push(Space::with_width(Length::Fill));
        }
        curr_grid = curr_grid.push(r);
    }

    let currency_section = column![
        section_heading(theme, "Home Currency"),
        row![
            text(format!(
                "Selected: {}",
                settings.synced.home_currency.as_str()
            ))
            .size(theme.scale_font(16.0))
            .font(font_medium())
            .color(theme.primary_ink),
            Space::with_width(12),
            text_input("Search 160 currencies (USD, PHP, EUR...)", currency_search)
                .on_input(Message::CurrencySearchChanged)
                .size(theme.scale_font(14.0))
                .padding([8, 12])
                .style(glass_text_input_style(theme)),
        ]
        .align_y(Alignment::Center),
        curr_grid,
    ]
    .spacing(10);

    // Text Size selector
    let text_scales = [TextScale::Normal, TextScale::Large];
    let text_scale_idx = usize::from(settings.text_scale == TextScale::Large);
    let mut scale_row = row![].spacing(4);
    for ts in text_scales {
        let active = settings.text_scale == ts;
        scale_row = scale_row.push(
            button(
                text(ts.label())
                    .size(theme.scale_font(14.0))
                    .font(if active {
                        font_semibold()
                    } else {
                        font_medium()
                    }),
            )
            .padding([7, 16])
            .style(gliding_item_button_style(
                if active {
                    theme.capsule_text()
                } else {
                    theme.muted_ink
                },
                theme.primary_ink,
            ))
            .on_press(Message::SetTextScale(ts)),
        );
    }
    let text_size_group = container(
        GlidingCapsuleGroup::new(scale_row, theme.capsule_style(ctrl_r))
            .active(Some(text_scale_idx))
            .capsule_radius(Some(ctrl_r))
            .reduced_motion(reduced_motion),
    )
    .padding(4)
    .style(segmented_well_style(theme, well_r));

    let current_ver = env!("CARGO_PKG_VERSION");
    let update_status_text = match update_state {
        UpdateUiState::Idle => format!("Current version: v{current_ver}"),
        UpdateUiState::Checking { .. } => "Checking GitHub for updates...".to_string(),
        UpdateUiState::UpToDate { latest } => {
            format!("You are up to date (v{latest}).")
        }
        UpdateUiState::Available { manifest, .. } => {
            format!("New version ready: v{}", manifest.version)
        }
        UpdateUiState::Downloading { version } => {
            format!("Downloading Renewpane v{version}...")
        }
        UpdateUiState::Applying { version } => {
            format!("Restarting into Renewpane v{version}...")
        }
        UpdateUiState::Failed { message, .. } => message.clone(),
    };

    let check_now_btn = button(
        text("Check Now")
            .size(theme.scale_font(14.0))
            .font(font_medium())
            .color(if settings.strict_offline {
                theme.muted_ink
            } else {
                theme.primary_ink
            }),
    )
    .height(Length::Fixed(40.0))
    .padding([8, 16])
    .style(pill_button_style(
        if settings.strict_offline {
            with_alpha(theme.recessed_well, 0.45)
        } else {
            theme.recessed_well
        },
        if settings.strict_offline {
            theme.muted_ink
        } else {
            theme.primary_ink
        },
        ctrl_r,
    ));
    let check_now_btn = if settings.strict_offline
        || matches!(
            update_state,
            UpdateUiState::Checking { .. }
                | UpdateUiState::Downloading { .. }
                | UpdateUiState::Applying { .. }
        ) {
        check_now_btn
    } else {
        check_now_btn.on_press(Message::CheckForUpdatesManual)
    };

    let (quiet_start_opts, quiet_start_sel) =
        build_quiet_time_options(settings.quiet_hours_start.as_deref());
    let (quiet_end_opts, quiet_end_sel) =
        build_quiet_time_options(settings.quiet_hours_end.as_deref());

    let quiet_row = row![
        text("Quiet Hours (No Alerts Between)")
            .size(theme.scale_font(16.0))
            .color(theme.primary_ink),
        Space::with_width(Length::Fill),
        pick_list(quiet_start_opts, Some(quiet_start_sel), |opt| {
            Message::QuietStartPicked(opt.hhmm)
        })
        .text_size(theme.scale_font(14.0))
        .padding([7, 12])
        .width(Length::Fixed(118.0))
        .style(glass_pick_list_style(theme))
        .menu_style(glass_pick_list_menu_style(theme)),
        text("to")
            .size(theme.scale_font(14.0))
            .color(theme.muted_ink),
        pick_list(quiet_end_opts, Some(quiet_end_sel), |opt| {
            Message::QuietEndPicked(opt.hhmm)
        })
        .text_size(theme.scale_font(14.0))
        .padding([7, 12])
        .width(Length::Fixed(118.0))
        .style(glass_pick_list_style(theme))
        .menu_style(glass_pick_list_menu_style(theme)),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let mut everyday_section = column![
        section_heading(theme, "Display, Updates & Alerts"),
        row![
            text("Text Size")
                .size(theme.scale_font(16.0))
                .color(theme.primary_ink),
            Space::with_width(Length::Fill),
            text_size_group,
        ]
        .align_y(Alignment::Center),
        row![
            text("Start with Windows")
                .size(theme.scale_font(16.0))
                .color(theme.primary_ink),
            Space::with_width(Length::Fill),
            toggler(settings.start_with_windows)
                .spacing(0.0)
                .style(toggler_style(theme))
                .on_toggle(Message::ToggleStartWithWindows),
        ]
        .align_y(Alignment::Center),
        row![
            column![
                text("Automatic Updates")
                    .size(theme.scale_font(16.0))
                    .color(theme.primary_ink),
                text(update_status_text)
                    .size(theme.scale_font(13.0))
                    .color(theme.muted_ink),
            ]
            .spacing(2)
            .width(Length::Fill),
            check_now_btn,
            Space::with_width(10),
            toggler(settings.auto_check_updates)
                .spacing(0.0)
                .style(toggler_style(theme))
                .on_toggle(Message::ToggleAutoCheckUpdates),
        ]
        .align_y(Alignment::Center),
        quiet_row,
        row![
            text("Reduced Motion")
                .size(theme.scale_font(16.0))
                .color(theme.primary_ink),
            Space::with_width(Length::Fill),
            toggler(reduced_motion)
                .spacing(0.0)
                .style(toggler_style(theme))
                .on_toggle(Message::ToggleReducedMotion),
        ]
        .align_y(Alignment::Center),
        row![
            text("Setup guide")
                .size(theme.scale_font(16.0))
                .color(theme.primary_ink),
            Space::with_width(Length::Fill),
            button(
                text("Replay setup guide")
                    .size(theme.scale_font(14.0))
                    .font(font_medium())
                    .color(theme.primary_ink)
            )
            .height(Length::Fixed(40.0))
            .padding([8, 16])
            .style(pill_button_style(
                theme.recessed_well,
                theme.primary_ink,
                ctrl_r
            ))
            .on_press(Message::ReplayOnboarding),
        ]
        .align_y(Alignment::Center),
    ]
    .spacing(10);

    if has_active_samples {
        everyday_section = everyday_section.push(
            row![
                text("Sample bills")
                    .size(theme.scale_font(16.0))
                    .color(theme.primary_ink),
                Space::with_width(Length::Fill),
                button(
                    text("Clear sample bills")
                        .size(theme.scale_font(14.0))
                        .font(font_medium())
                        .color(theme.primary_ink)
                )
                .height(Length::Fixed(40.0))
                .padding([8, 16])
                .style(pill_button_style(
                    theme.recessed_well,
                    theme.primary_ink,
                    ctrl_r
                ))
                .on_press(Message::ClearSampleBills),
            ]
            .align_y(Alignment::Center),
        );
    }

    // Collapsed Advanced Section
    let adv_toggle_btn = button(
        row![
            chevron_svg(
                if settings_advanced_open {
                    ChevronDir::Down
                } else {
                    ChevronDir::Right
                },
                theme.primary_ink,
                12.0,
            ),
            Space::with_width(6),
            text("Advanced")
                .size(theme.scale_font(15.0))
                .font(font_semibold())
                .color(theme.primary_ink),
            Space::with_width(Length::Fill),
            text("Keyboard shortcut, close button, hours of work")
                .size(theme.scale_font(13.0))
                .color(theme.muted_ink),
        ]
        .align_y(Alignment::Center)
        .width(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fixed(44.0))
    .padding([10, 14])
    .style(pill_button_style(
        theme.recessed_well,
        theme.primary_ink,
        well_r,
    ))
    .on_press(Message::ToggleSettingsAdvanced);

    let mut adv_col = column![adv_toggle_btn].spacing(10);

    if settings_advanced_open {
        let close_min = settings.close_behavior == AppCloseBehavior::MinimizeToTray;
        let close_group = container(
            GlidingCapsuleGroup::new(
                row![
                    button(text("Minimize to Tray").size(theme.scale_font(14.0)).font(
                        if close_min {
                            font_semibold()
                        } else {
                            font_medium()
                        }
                    ),)
                    .padding([6, 12])
                    .style(gliding_item_button_style(
                        if close_min {
                            theme.capsule_text()
                        } else {
                            theme.muted_ink
                        },
                        theme.primary_ink,
                    ))
                    .on_press(Message::SetCloseBehavior(AppCloseBehavior::MinimizeToTray)),
                    button(
                        text("Quit App")
                            .size(theme.scale_font(14.0))
                            .font(if !close_min {
                                font_semibold()
                            } else {
                                font_medium()
                            }),
                    )
                    .padding([6, 12])
                    .style(gliding_item_button_style(
                        if !close_min {
                            theme.capsule_text()
                        } else {
                            theme.muted_ink
                        },
                        theme.primary_ink,
                    ))
                    .on_press(Message::SetCloseBehavior(AppCloseBehavior::Quit)),
                ]
                .spacing(4),
                theme.capsule_style(ctrl_r),
            )
            .active(Some(usize::from(!close_min)))
            .capsule_radius(Some(ctrl_r))
            .reduced_motion(reduced_motion),
        )
        .padding(4)
        .style(segmented_well_style(theme, well_r));

        let hotkey_label = if recording_hotkey {
            "Press Modifier + Key (Esc)...".to_string()
        } else {
            settings.global_hotkey.clone()
        };

        let conflict_banner: Element<'a, Message> = if let Some(err) = hotkey_conflict {
            let banner_fg = theme.primary_ink;
            container(text(err).size(theme.scale_font(13.0)).color(banner_fg))
                .padding([7, 12])
                .style(move |_| container::Style {
                    background: Some(with_alpha(AMBER, 0.22).into()),
                    border: Border {
                        color: AMBER,
                        width: 1.0,
                        radius: ctrl_r.into(),
                    },
                    ..Default::default()
                })
                .into()
        } else {
            Space::with_height(0).into()
        };

        let adv_body = container(
            column![
                row![
                    text("Keyboard Shortcut (Quick View)")
                        .size(theme.scale_font(15.0))
                        .color(theme.primary_ink),
                    Space::with_width(Length::Fill),
                    {
                        let btn = button(
                            text(hotkey_label)
                                .size(theme.scale_font(14.0))
                                .font(font_medium())
                                .color(if recording_hotkey {
                                    theme.accent_text()
                                } else {
                                    theme.primary_ink
                                }),
                        )
                        .height(Length::Fixed(40.0))
                        .padding([8, 14]);
                        let btn = if recording_hotkey {
                            btn.style(theme.active_pill_style(ctrl_r))
                        } else {
                            btn.style(pill_button_style(
                                theme.recessed_well,
                                theme.primary_ink,
                                ctrl_r,
                            ))
                        };
                        btn.on_press(if recording_hotkey {
                            Message::CancelHotkeyRecord
                        } else {
                            Message::StartHotkeyRecord
                        })
                    },
                ]
                .align_y(Alignment::Center),
                conflict_banner,
                row![
                    text("Close Button Behavior")
                        .size(theme.scale_font(15.0))
                        .color(theme.primary_ink),
                    Space::with_width(Length::Fill),
                    close_group,
                ]
                .align_y(Alignment::Center),
                row![
                    text("Hourly Wage (for Hours of Work)")
                        .size(theme.scale_font(15.0))
                        .color(theme.primary_ink),
                    Space::with_width(Length::Fill),
                    text_input("e.g. 25.00", hourly_rate_input)
                        .on_input(Message::HourlyRateInputChanged)
                        .size(theme.scale_font(14.0))
                        .padding([7, 10])
                        .width(Length::Fixed(116.0))
                        .style(glass_text_input_style(theme)),
                    button(
                        text("Apply")
                            .size(theme.scale_font(14.0))
                            .font(font_medium())
                            .color(theme.accent_text())
                    )
                    .height(Length::Fixed(40.0))
                    .padding([8, 14])
                    .style(theme.active_pill_style(ctrl_r))
                    .on_press(Message::ApplyHourlyRate),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
                row![
                    text("Show as Hours of Work")
                        .size(theme.scale_font(15.0))
                        .color(theme.primary_ink),
                    Space::with_width(Length::Fill),
                    toggler(settings.synced.hours_of_work.enabled)
                        .spacing(0.0)
                        .style(toggler_style(theme))
                        .on_toggle(|_| Message::ToggleHoursMode),
                ]
                .align_y(Alignment::Center),
            ]
            .spacing(12),
        )
        .padding(14)
        .width(Length::Fill)
        .style(segmented_well_style(theme, well_r));

        adv_col = adv_col.push(adv_body);
    }

    let support_url = settings.support_url.as_deref().or(DEFAULT_SUPPORT_URL);
    let support_action: Element<'a, Message> = if let Some(_url) = support_url {
        let btn = button(
            text(if settings.strict_offline {
                "Offline"
            } else {
                "Support"
            })
            .size(theme.scale_font(13.0))
            .font(font_medium())
            .color(if settings.strict_offline {
                theme.muted_ink
            } else {
                theme.primary_ink
            }),
        )
        .height(Length::Fixed(34.0))
        .padding([6, 14])
        .style(pill_button_style(
            theme.recessed_well,
            if settings.strict_offline {
                theme.muted_ink
            } else {
                theme.primary_ink
            },
            ctrl_r,
        ));
        if settings.strict_offline {
            btn.into()
        } else {
            btn.on_press(Message::OpenSupportUrl).into()
        }
    } else {
        text("Tip link coming soon")
            .size(theme.scale_font(13.0))
            .color(theme.muted_ink)
            .into()
    };

    let support_footer = container(
        row![
            ui_icon_svg(UiIconKind::Heart, theme.muted_ink, 18.0),
            column![
                text("Support Renewpane")
                    .size(theme.scale_font(15.0))
                    .font(font_medium())
                    .color(theme.primary_ink),
                text("Free, open-source software. Voluntary tips help keep it going.")
                    .size(theme.scale_font(13.0))
                    .color(theme.muted_ink),
            ]
            .spacing(2)
            .width(Length::Fill),
            support_action,
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    )
    .padding(12)
    .width(Length::Fill)
    .style(segmented_well_style(theme, well_r));

    column![currency_section, everyday_section, adv_col, support_footer]
        .spacing(12)
        .into()
}

fn view_appearance_tab<'a>(
    theme: &ResolvedTheme,
    settings: &'a UserSettings,
    reduced_motion: bool,
) -> Element<'a, Message> {
    let cfg = &settings.glass_uniforms;
    let ctrl_r = theme.control_radius();
    let well_r = theme.well_radius();
    let card_r = theme.card_radius();
    let modal_r = theme.modal_radius();

    // 1. Live Glass Preview (ZERO middots!)
    let summary_chip_text = format!("{} ({})", theme.spec.label, settings.glass_accent.label());
    let summary_chip = container(
        text(summary_chip_text)
            .size(theme.scale_font(13.0))
            .font(font_medium())
            .color(theme.accent_text()),
    )
    .padding([3, 10])
    .style({
        let bg = theme.accent_color();
        let border = theme.accent_border();
        move |_| container::Style {
            background: Some(bg.into()),
            border: Border {
                color: border,
                width: 1.0,
                radius: ctrl_r.into(),
            },
            ..Default::default()
        }
    });

    let active_badge = container(
        text("Active")
            .size(theme.scale_font(13.0))
            .font(font_semibold())
            .color(theme.accent_text()),
    )
    .padding([3, 10])
    .style({
        let bg = theme.accent_color();
        let border = theme.accent_border();
        move |_| container::Style {
            background: Some(bg.into()),
            border: Border {
                color: border,
                width: 1.0,
                radius: ctrl_r.into(),
            },
            ..Default::default()
        }
    });

    let preview_card = glass_card(
        theme,
        column![
            row![
                eclipse_fold_svg(theme.spec.is_light, 22.0),
                text("Live Glass Preview")
                    .size(theme.scale_font(15.0))
                    .font(font_semibold())
                    .color(theme.primary_ink),
                Space::with_width(Length::Fill),
                summary_chip,
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            row![
                text("Netflix")
                    .size(theme.scale_font(15.0))
                    .font(font_medium())
                    .color(theme.primary_ink),
                text("₱449.00 per month")
                    .size(theme.scale_font(14.0))
                    .color(theme.muted_ink),
                Space::with_width(Length::Fill),
                active_badge,
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        ]
        .spacing(6),
        [10, 14],
        card_r,
        GlassElevation::Card,
        None,
    )
    .width(Length::Fill);

    let preview_h = if theme.text_scale == TextScale::Large {
        98.0
    } else {
        86.0
    };
    let mut preview_uniforms = theme.base_uniforms;
    preview_uniforms.corner_radius = modal_r;
    preview_uniforms.resolution = [600.0, preview_h];
    // Force subtle warm ambient gradient/orb showcase inside Live Glass Preview (no flat stripes!)
    preview_uniforms.flags = (preview_uniforms.flags
        & !crate::glass::uniforms::glass_flags::SURFACE_CLEAN_MATTE)
        | if theme.surface == SurfaceStyle::CleanMatte {
            crate::glass::uniforms::glass_flags::SURFACE_CLEAN_MATTE
        } else {
            0
        };
    let preview_bg = container(
        iced::widget::shader(crate::glass::pipeline::LiquidGlassProgram {
            uniforms: preview_uniforms,
        })
        .width(Length::Fill)
        .height(Length::Fixed(preview_h)),
    )
    .width(Length::Fill)
    .height(Length::Fixed(preview_h));

    let preview_showcase = container(stack![
        preview_bg,
        container(preview_card)
            .padding(8)
            .width(Length::Fill)
            .height(Length::Fixed(preview_h))
            .center_y(Length::Fixed(preview_h)),
    ])
    .width(Length::Fill)
    .height(Length::Fixed(preview_h));

    // 2. Mode (Light | Dark | System) + Surface (Liquid Glass | Clean Matte)
    let modes = ThemeMode::all();
    let mode_idx = modes
        .iter()
        .position(|m| *m == settings.theme_mode)
        .unwrap_or(1);
    let mut mode_row = row![].spacing(4);
    for mode in modes {
        let active = settings.theme_mode == mode;
        let icon = match mode {
            ThemeMode::Light => Some(UiIconKind::Sun),
            ThemeMode::Dark => Some(UiIconKind::Moon),
            ThemeMode::System => None,
        };
        let label_content: Element<'a, Message> = if let Some(kind) = icon {
            row![
                ui_icon_svg(
                    kind,
                    if active {
                        theme.capsule_text()
                    } else {
                        theme.muted_ink
                    },
                    14.0,
                ),
                text(mode.label())
                    .size(theme.scale_font(13.0))
                    .font(if active {
                        font_semibold()
                    } else {
                        font_medium()
                    }),
            ]
            .spacing(6)
            .align_y(Alignment::Center)
            .into()
        } else {
            text(mode.label())
                .size(theme.scale_font(13.0))
                .font(if active {
                    font_semibold()
                } else {
                    font_medium()
                })
                .into()
        };
        mode_row = mode_row.push(
            button(
                container(label_content)
                    .width(Length::Fill)
                    .center_x(Length::Fill),
            )
            .width(Length::Fill)
            .padding([7, 8])
            .style(gliding_item_button_style(
                if active {
                    theme.capsule_text()
                } else {
                    theme.muted_ink
                },
                theme.primary_ink,
            ))
            .on_press(Message::SelectThemeMode(mode)),
        );
    }
    let mode_group = container(
        GlidingCapsuleGroup::new(mode_row, theme.capsule_style(ctrl_r))
            .active(Some(mode_idx))
            .capsule_radius(Some(ctrl_r))
            .reduced_motion(reduced_motion),
    )
    .width(Length::Fill)
    .padding(4)
    .style(segmented_well_style(theme, well_r));

    let surfaces = SurfaceStyle::all();
    let surface_idx = surfaces
        .iter()
        .position(|s| *s == settings.surface_style)
        .unwrap_or(0);
    let mut surface_row = row![].spacing(4);
    for surface in surfaces {
        let active = settings.surface_style == surface;
        surface_row = surface_row.push(
            button(
                text(surface.label())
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
            .padding([7, 8])
            .style(gliding_item_button_style(
                if active {
                    theme.capsule_text()
                } else {
                    theme.muted_ink
                },
                theme.primary_ink,
            ))
            .on_press(Message::SelectSurfaceStyle(surface)),
        );
    }
    let surface_group = container(
        GlidingCapsuleGroup::new(surface_row, theme.capsule_style(ctrl_r))
            .active(Some(surface_idx))
            .capsule_radius(Some(ctrl_r))
            .reduced_motion(reduced_motion),
    )
    .width(Length::Fill)
    .padding(4)
    .style(segmented_well_style(theme, well_r));

    // 3. 5 Translucent Glass Accents
    let accents = GlassAccentId::all();
    let accent_idx = accents
        .iter()
        .position(|a| *a == settings.glass_accent)
        .unwrap_or(0);
    let mut accent_row = row![].spacing(4);
    for accent in accents {
        let active = settings.glass_accent == accent;
        let (dot_bg, dot_border) = match accent.hex() {
            Some(hex) => {
                let c = hex_to_color(hex);
                (with_alpha(c, 0.52), with_alpha(c, 0.90))
            }
            None => {
                if theme.spec.is_light {
                    (
                        with_alpha(iced::Color::WHITE, 0.80),
                        with_alpha(GRAPHITE, 0.36),
                    )
                } else {
                    (
                        with_alpha(iced::Color::WHITE, 0.16),
                        with_alpha(iced::Color::WHITE, 0.45),
                    )
                }
            }
        };
        let dot = container(Space::with_width(12).height(12)).style(move |_| container::Style {
            background: Some(dot_bg.into()),
            border: Border {
                color: dot_border,
                width: 1.5,
                radius: 6.0.into(),
            },
            ..Default::default()
        });
        accent_row = accent_row.push(
            button(
                container(
                    row![
                        dot,
                        text(accent.label())
                            .size(theme.scale_font(13.0))
                            .font(if active {
                                font_semibold()
                            } else {
                                font_medium()
                            }),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .center_x(Length::Fill),
            )
            .width(Length::Fill)
            .padding([6, 4])
            .style(gliding_item_button_style(
                if active {
                    theme.capsule_text()
                } else {
                    theme.muted_ink
                },
                theme.primary_ink,
            ))
            .on_press(Message::SelectAccent(accent)),
        );
    }
    let accent_group = container(
        GlidingCapsuleGroup::new(accent_row, theme.capsule_style(ctrl_r))
            .active(Some(accent_idx))
            .capsule_radius(Some(ctrl_r))
            .reduced_motion(reduced_motion),
    )
    .width(Length::Fill)
    .padding(4)
    .style(segmented_well_style(theme, well_r));

    // 4. ONLY 5 trimmed glass sliders
    let slider_row = |label: &'static str,
                      value_label: String,
                      range: std::ops::RangeInclusive<f32>,
                      value: f32,
                      step: f32,
                      on_change: fn(f32) -> Message| {
        column![
            row![
                text(label)
                    .size(theme.scale_font(15.0))
                    .color(theme.primary_ink),
                Space::with_width(Length::Fill),
                text(value_label)
                    .size(theme.scale_font(14.0))
                    .font(font_medium())
                    .color(theme.muted_ink),
            ]
            .align_y(Alignment::Center),
            slider(range, value, on_change)
                .step(step)
                .style(slider_style(theme))
                .width(Length::Fill),
        ]
        .spacing(1)
    };

    let depth_pct = ((cfg.ior - 1.0) / 0.55 * 100.0).clamp(0.0, 100.0).round();
    let is_clean_matte = settings.surface_style == SurfaceStyle::CleanMatte;

    let glass_material_section: Element<'a, Message> = if is_clean_matte {
        container(
            text("Clean Matte uses crisp solid surfaces with zero blur. Switch to Liquid Glass to tune glass material.")
                .size(theme.scale_font(14.0))
                .color(theme.muted_ink),
        )
        .padding([12, 14])
        .width(Length::Fill)
        .style(segmented_well_style(theme, well_r))
        .into()
    } else {
        column![
            section_heading(theme, "Glass Material"),
            slider_row(
                "Glass Opacity",
                format!("{:.0}%", cfg.smoke_alpha * 100.0),
                0.25..=0.92,
                cfg.smoke_alpha,
                0.01,
                Message::SetSmokeAlpha,
            ),
            slider_row(
                "Frost Blur",
                format!("{:.0}px", cfg.blur_px),
                0.0..=36.0,
                cfg.blur_px,
                1.0,
                Message::SetBlurPx,
            ),
            slider_row(
                "Corner Roundness",
                format!("{:.0}px", cfg.corner_radius),
                0.0..=28.0,
                cfg.corner_radius,
                1.0,
                Message::SetCornerRadius,
            ),
            slider_row(
                "Edge Shine",
                format!("{:.0}%", cfg.rim_intensity * 100.0),
                0.00..=1.00,
                cfg.rim_intensity,
                0.02,
                Message::SetRimIntensity,
            ),
            slider_row(
                "Glass Depth",
                format!("{depth_pct:.0}%"),
                1.00..=1.55,
                cfg.ior,
                0.01,
                Message::SetIor,
            ),
        ]
        .spacing(3)
        .into()
    };

    column![
        preview_showcase,
        row![
            column![section_heading(theme, "Mode"), mode_group]
                .spacing(4)
                .width(Length::FillPortion(3)),
            column![section_heading(theme, "Surface"), surface_group]
                .spacing(4)
                .width(Length::FillPortion(2)),
        ]
        .spacing(10),
        column![section_heading(theme, "Glass Accent"), accent_group].spacing(4),
        column![
            section_heading(theme, "Backdrop & Highlight"),
            row![
                text("Soft background glow")
                    .size(theme.scale_font(16.0))
                    .color(theme.primary_ink),
                Space::with_width(Length::Fill),
                toggler(settings.radar_backdrop)
                    .spacing(0.0)
                    .style(toggler_style(theme))
                    .on_toggle(Message::ToggleRadarBackdrop),
            ]
            .align_y(Alignment::Center),
            row![
                text("Cursor Glow")
                    .size(theme.scale_font(16.0))
                    .color(theme.primary_ink),
                Space::with_width(Length::Fill),
                toggler(cfg.cursor_track)
                    .spacing(0.0)
                    .style(toggler_style(theme))
                    .on_toggle(Message::ToggleCursorTrack),
            ]
            .align_y(Alignment::Center),
        ]
        .spacing(5),
        Space::with_height(4),
        glass_material_section,
        row![
            Space::with_width(Length::Fill),
            button(
                text("Reset Defaults")
                    .size(theme.scale_font(14.0))
                    .font(font_medium())
                    .color(theme.primary_ink)
            )
            .height(Length::Fixed(36.0))
            .padding([6, 14])
            .style(pill_button_style(
                theme.recessed_well,
                theme.primary_ink,
                ctrl_r
            ))
            .on_press(Message::ResetActivePreset),
        ],
    ]
    .spacing(8)
    .into()
}

fn view_backup_tab<'a>(
    theme: &ResolvedTheme,
    settings: &'a UserSettings,
    sync_advanced_open: bool,
    fx_staleness: &FxStalenessState,
    catalog: &'a CatalogRegistry,
    catalog_refresh_state: &'a CatalogRefreshUiState,
    sync_ui: &'a SyncUiState,
) -> Element<'a, Message> {
    let ctrl_r = theme.control_radius();
    let well_r = theme.well_radius();
    let small_r = (ctrl_r * 0.75).round();

    let fx_label = match fx_staleness {
        FxStalenessState::Fresh { age_hours } => {
            format!("Exchange rates: updated {age_hours}h ago")
        }
        FxStalenessState::Stale { age_hours } => {
            format!("Exchange rates: {age_hours}h old (refresh available)")
        }
        FxStalenessState::BundledOffline => "Exchange rates: built-in rates".to_string(),
        FxStalenessState::Refreshing => "Exchange rates: updating...".to_string(),
        FxStalenessState::RefreshBlockedStrictOffline => {
            "Exchange rates: paused while Offline Mode is on".to_string()
        }
        FxStalenessState::RefreshFailed { last_error } => {
            format!("Exchange rates: update failed ({last_error})")
        }
    };

    let catalog_status_label = match catalog_refresh_state {
        CatalogRefreshUiState::Refreshing => "Plan catalog: updating...".to_string(),
        CatalogRefreshUiState::Refreshed { count } => {
            format!("Plan catalog: updated ({count} providers)")
        }
        CatalogRefreshUiState::BlockedOffline => {
            "Plan catalog: paused while Offline Mode is on".to_string()
        }
        CatalogRefreshUiState::Failed(err) => {
            format!("Plan catalog: update failed ({err})")
        }
        CatalogRefreshUiState::Idle => match catalog.source() {
            CatalogSource::Embedded => {
                let updated = IsoDate::parse(catalog.updated_at())
                    .map(IsoDate::format_human)
                    .unwrap_or_else(|_| catalog.updated_at().to_string());
                format!(
                    "Plan catalog: {} built-in providers (updated {})",
                    catalog.services().len(),
                    updated
                )
            }
            CatalogSource::CachedRemote { updated_at, .. }
            | CatalogSource::LiveRemote { updated_at, .. } => {
                let updated = IsoDate::parse(updated_at)
                    .map(IsoDate::format_human)
                    .unwrap_or_else(|_| updated_at.clone());
                format!(
                    "Plan catalog: {} providers (updated {})",
                    catalog.services().len(),
                    updated
                )
            }
        },
    };

    let refresh_disabled = settings.strict_offline
        || matches!(catalog_refresh_state, CatalogRefreshUiState::Refreshing)
        || matches!(fx_staleness, FxStalenessState::Refreshing);

    let refresh_btn = button(
        text(if settings.strict_offline {
            "Refresh Plan Catalog & Rates (Offline)"
        } else {
            "Refresh Plan Catalog & Rates"
        })
        .size(theme.scale_font(14.0))
        .font(font_medium())
        .color(if refresh_disabled {
            theme.muted_ink
        } else {
            theme.primary_ink
        }),
    )
    .height(Length::Fixed(40.0))
    .padding([8, 16])
    .style(pill_button_style(
        if refresh_disabled {
            with_alpha(theme.recessed_well, 0.45)
        } else {
            theme.recessed_well
        },
        if refresh_disabled {
            theme.muted_ink
        } else {
            theme.primary_ink
        },
        ctrl_r,
    ));

    let refresh_btn = if refresh_disabled {
        refresh_btn
    } else {
        refresh_btn.on_press(Message::RefreshCatalogAndRates)
    };

    // === Sync & Encryption Card (Free E2E, zero accounts, Windows Credential Manager) ===
    let mut sync_card_body = column![
        row![
            ui_icon_svg(UiIconKind::Lock, theme.primary_ink, 17.0),
            text("Sync & Encryption")
                .size(theme.scale_font(16.0))
                .font(font_semibold())
                .color(theme.primary_ink),
            Space::with_width(Length::Fill),
            container(
                text(if sync_ui.has_saved_key {
                    "Key saved"
                } else {
                    "No key yet"
                })
                .size(theme.scale_font(12.0))
                .font(font_semibold())
                .color(if sync_ui.has_saved_key {
                    GRAPHITE_950
                } else {
                    theme.muted_ink
                }),
            )
            .padding([2, 8])
            .style({
                let bg = if sync_ui.has_saved_key {
                    SAGE
                } else {
                    with_alpha(SLATE, 0.25)
                };
                move |_| container::Style {
                    background: Some(bg.into()),
                    border: Border {
                        radius: 6.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }
            }),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
        text("Free forever with zero accounts. Your 24-word recovery key stays locked safely on this Windows PC.")
            .size(theme.scale_font(13.0))
            .color(theme.muted_ink),
    ]
    .spacing(10);

    if let Some(msg) = &sync_ui.status_msg {
        sync_card_body = sync_card_body.push(
            container(
                text(msg)
                    .size(theme.scale_font(13.0))
                    .color(theme.primary_ink),
            )
            .padding([6, 10])
            .width(Length::Fill)
            .style(move |_| container::Style {
                background: Some(with_alpha(SAGE, 0.20).into()),
                border: Border {
                    color: SAGE,
                    width: 1.0,
                    radius: small_r.into(),
                },
                ..Default::default()
            }),
        );
    }

    if let Some(err) = &sync_ui.error_msg {
        sync_card_body = sync_card_body.push(
            container(
                text(err)
                    .size(theme.scale_font(13.0))
                    .color(theme.primary_ink),
            )
            .padding([6, 10])
            .width(Length::Fill)
            .style(move |_| container::Style {
                background: Some(with_alpha(CRIMSON, 0.18).into()),
                border: Border {
                    color: CRIMSON,
                    width: 1.0,
                    radius: small_r.into(),
                },
                ..Default::default()
            }),
        );
    }

    // 1. Recovery Key setup / verification / reveal
    let key_section: Element<'a, Message> = if let Some(words) = &sync_ui.pending_words {
        let mut word_grid = column![].spacing(4);
        for (chunk_i, chunk) in words.chunks(4).enumerate() {
            let mut r = row![].spacing(6);
            for (j, w) in chunk.iter().enumerate() {
                let num = chunk_i * 4 + j + 1;
                r = r.push(
                    container(
                        text(format!("{num}. {w}"))
                            .size(theme.scale_font(12.0))
                            .font(font_medium())
                            .color(theme.primary_ink),
                    )
                    .padding([4, 8])
                    .width(Length::Fill)
                    .style(move |_| container::Style {
                        background: Some(with_alpha(SLATE, 0.16).into()),
                        border: Border {
                            radius: small_r.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    }),
                );
            }
            word_grid = word_grid.push(r);
        }

        let mut verify_row = row![].spacing(8);
        for (slot, &word_idx) in sync_ui.verify_indices.iter().enumerate() {
            let ph = format!("Word #{word_idx}");
            verify_row = verify_row.push(
                text_input(&ph, &sync_ui.verify_inputs[slot])
                    .on_input(move |v| Message::SyncVerifyWordChanged(slot, v))
                    .size(theme.scale_font(13.0))
                    .padding([6, 10])
                    .width(Length::Fill)
                    .style(glass_text_input_style(theme)),
            );
        }

        column![
            text("Write down these 24 words. If you lose this key, nobody can recover your encrypted backup.")
                .size(theme.scale_font(13.0))
                .color(AMBER),
            word_grid,
            text(format!(
                "Type words #{}, #{}, and #{} to confirm you saved them:",
                sync_ui.verify_indices[0], sync_ui.verify_indices[1], sync_ui.verify_indices[2]
            ))
            .size(theme.scale_font(13.0))
            .color(theme.primary_ink),
            verify_row,
            row![
                button(
                    text("Cancel")
                        .size(theme.scale_font(13.0))
                        .color(theme.primary_ink),
                )
                .padding([6, 12])
                .style(pill_button_style(
                    theme.recessed_well,
                    theme.primary_ink,
                    ctrl_r
                ))
                .on_press(Message::SyncCancelKeySetup),
                Space::with_width(Length::Fill),
                button(
                    text("Verify & Save Key")
                        .size(theme.scale_font(13.0))
                        .font(font_semibold())
                        .color(theme.primary_cta_text()),
                )
                .padding([6, 14])
                .style(theme.primary_cta_style(ctrl_r))
                .on_press(Message::SyncConfirmVerifyWords),
            ],
        ]
        .spacing(8)
        .into()
    } else if sync_ui.has_saved_key {
        let mut col = column![row![
            ui_icon_svg(UiIconKind::Key, theme.muted_ink, 15.0),
            text("24-word recovery key stored securely")
                .size(theme.scale_font(14.0))
                .color(theme.primary_ink)
                .width(Length::Fill),
            button(
                text(if sync_ui.revealed_words.is_some() {
                    "Hide words"
                } else {
                    "Show words"
                })
                .size(theme.scale_font(13.0))
                .color(theme.primary_ink),
            )
            .padding([5, 10])
            .style(pill_button_style(
                theme.recessed_well,
                theme.primary_ink,
                small_r
            ))
            .on_press(Message::SyncRevealKeyToggle),
            button(
                text("Remove")
                    .size(theme.scale_font(13.0))
                    .font(font_semibold())
                    .color(iced::Color::WHITE),
            )
            .padding([5, 12])
            .style(move |_, status| {
                let factor = match status {
                    iced::widget::button::Status::Hovered => 0.96,
                    iced::widget::button::Status::Pressed => 0.84,
                    _ => 0.88,
                };
                iced::widget::button::Style {
                    background: Some(with_alpha(CRIMSON, factor).into()),
                    text_color: iced::Color::WHITE,
                    border: Border {
                        color: with_alpha(iced::Color::from_rgb8(230, 100, 100), 0.85),
                        width: 1.0,
                        radius: small_r.into(),
                    },
                    ..Default::default()
                }
            })
            .on_press(Message::SyncDeleteLocalKey),
        ]
        .spacing(8)
        .align_y(Alignment::Center)]
        .spacing(6);

        if let Some(words) = &sync_ui.revealed_words {
            let mut word_grid = column![].spacing(4);
            for (chunk_i, chunk) in words.chunks(4).enumerate() {
                let mut r = row![].spacing(6);
                for (j, w) in chunk.iter().enumerate() {
                    let num = chunk_i * 4 + j + 1;
                    r = r.push(
                        container(
                            text(format!("{num}. {w}"))
                                .size(theme.scale_font(12.0))
                                .color(theme.primary_ink),
                        )
                        .padding([4, 8])
                        .width(Length::Fill)
                        .style(move |_| container::Style {
                            background: Some(with_alpha(SLATE, 0.16).into()),
                            border: Border {
                                radius: small_r.into(),
                                ..Default::default()
                            },
                            ..Default::default()
                        }),
                    );
                }
                word_grid = word_grid.push(r);
            }
            col = col.push(word_grid);
        }
        col.into()
    } else {
        column![
            row![button(
                row![
                    ui_icon_svg(UiIconKind::Key, theme.primary_cta_text(), 15.0),
                    text("Create 24-Word Recovery Key")
                        .size(theme.scale_font(13.0))
                        .font(font_semibold())
                        .color(theme.primary_cta_text()),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .height(Length::Fixed(38.0))
            .padding([7, 14])
            .style(theme.primary_cta_style(ctrl_r))
            .on_press(Message::SyncGenerateKey),]
            .spacing(8),
            row![
                text_input(
                    "Or paste an existing 24-word key to restore...",
                    &sync_ui.restore_input
                )
                .on_input(Message::SyncRestoreKeyInputChanged)
                .size(theme.scale_font(13.0))
                .padding([6, 10])
                .width(Length::Fill)
                .style(glass_text_input_style(theme)),
                button(
                    text("Restore")
                        .size(theme.scale_font(13.0))
                        .font(font_medium())
                        .color(theme.primary_ink),
                )
                .height(Length::Fixed(36.0))
                .padding([6, 12])
                .style(pill_button_style(
                    theme.recessed_well,
                    theme.primary_ink,
                    ctrl_r
                ))
                .on_press(Message::SyncRestoreKeySubmit),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        ]
        .spacing(8)
        .into()
    };
    sync_card_body = sync_card_body.push(key_section);

    // 2. Encrypted Vault File (plain English labels)
    let vault_row = row![
        button(
            text("Export Locked Backup")
                .size(theme.scale_font(13.0))
                .font(font_medium())
                .color(if sync_ui.has_saved_key {
                    theme.primary_ink
                } else {
                    theme.muted_ink
                }),
        )
        .height(Length::Fixed(38.0))
        .padding([7, 14])
        .style(pill_button_style(
            theme.recessed_well,
            if sync_ui.has_saved_key {
                theme.primary_ink
            } else {
                theme.muted_ink
            },
            ctrl_r
        ))
        .on_press(Message::SyncExportEncryptedVault),
        button(
            text("Import Backup")
                .size(theme.scale_font(13.0))
                .font(font_medium())
                .color(theme.primary_ink),
        )
        .height(Length::Fixed(38.0))
        .padding([7, 14])
        .style(pill_button_style(
            theme.recessed_well,
            theme.primary_ink,
            ctrl_r
        ))
        .on_press(Message::SyncImportAutoVault),
    ]
    .spacing(8);
    sync_card_body = sync_card_body.push(vault_row);

    // 3. Home Wi-Fi Sync (QR) — on-demand only; blocked in Offline Mode
    let mut wifi_col = column![row![
        ui_icon_svg(UiIconKind::Wifi, theme.primary_ink, 15.0),
        text("Home Wi-Fi Sync (QR)")
            .size(theme.scale_font(14.0))
            .font(font_semibold())
            .color(theme.primary_ink)
            .width(Length::Fill),
        if sync_ui.wifi_host_qr_handle.is_some() {
            Element::from(
                button(
                    text("Stop Sharing")
                        .size(theme.scale_font(13.0))
                        .font(font_semibold())
                        .color(iced::Color::WHITE),
                )
                .padding([6, 12])
                .style(move |_, status| {
                    let alpha = match status {
                        iced::widget::button::Status::Hovered => 0.96,
                        iced::widget::button::Status::Pressed => 0.82,
                        _ => 0.88,
                    };
                    iced::widget::button::Style {
                        background: Some(with_alpha(CRIMSON, alpha).into()),
                        text_color: iced::Color::WHITE,
                        border: Border {
                            color: with_alpha(iced::Color::from_rgb8(230, 100, 100), 0.85),
                            width: 1.0,
                            radius: small_r.into(),
                        },
                        ..Default::default()
                    }
                })
                .on_press(Message::SyncWifiStopHost),
            )
        } else {
            let btn = button(
                text(if settings.strict_offline {
                    "Blocked (Offline)"
                } else {
                    "Show QR Code"
                })
                .size(theme.scale_font(13.0))
                .font(font_medium())
                .color(if settings.strict_offline {
                    theme.muted_ink
                } else {
                    theme.primary_ink
                }),
            )
            .padding([5, 12])
            .style(pill_button_style(
                theme.recessed_well,
                if settings.strict_offline {
                    theme.muted_ink
                } else {
                    theme.primary_ink
                },
                small_r,
            ));
            if settings.strict_offline {
                btn.into()
            } else {
                btn.on_press(Message::SyncWifiStartHost).into()
            }
        }
    ]
    .spacing(8)
    .align_y(Alignment::Center)]
    .spacing(6);

    if let Some(qr_handle) = &sync_ui.wifi_host_qr_handle {
        wifi_col = wifi_col.push(
            row![
                container(
                    iced::widget::svg::Svg::new(qr_handle.clone())
                        .width(Length::Fixed(136.0))
                        .height(Length::Fixed(136.0)),
                )
                .padding(8)
                .style(|_| container::Style {
                    background: Some(iced::Color::WHITE.into()),
                    border: Border {
                        radius: 10.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }),
                column![
                    text("Scan with your phone on the same Wi-Fi")
                        .size(theme.scale_font(14.0))
                        .font(font_semibold())
                        .color(theme.primary_ink),
                    text(&sync_ui.wifi_host_status)
                        .size(theme.scale_font(13.0))
                        .color(theme.muted_ink),
                    text("Closes automatically right after one sync.")
                        .size(theme.scale_font(12.0))
                        .color(theme.muted_ink),
                    Space::with_height(2),
                    button(
                        text("Copy sync code")
                            .size(theme.scale_font(13.0))
                            .font(font_medium())
                            .color(theme.primary_ink),
                    )
                    .padding([6, 12])
                    .style(pill_button_style(
                        theme.recessed_well,
                        theme.primary_ink,
                        small_r,
                    ))
                    .on_press(Message::SyncCopyWifiCode),
                ]
                .spacing(6)
                .width(Length::Fill),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
        );
    }
    sync_card_body = sync_card_body.push(wifi_col);

    // 4. Shared Cloud Folder Sync
    let folder_desc = settings
        .vault_folder_path
        .as_deref()
        .unwrap_or("No folder picked yet (OneDrive, Google Drive, or Dropbox).");
    let mut folder_btns = row![button(
        text("Pick Folder")
            .size(theme.scale_font(13.0))
            .color(theme.primary_ink),
    )
    .padding([5, 10])
    .style(pill_button_style(
        theme.recessed_well,
        theme.primary_ink,
        small_r
    ))
    .on_press(Message::SyncPickVaultFolder)]
    .spacing(6);
    if settings.vault_folder_path.is_some() {
        folder_btns = folder_btns
            .push(
                button(
                    text("Sync Folder")
                        .size(theme.scale_font(13.0))
                        .font(font_medium())
                        .color(theme.primary_ink),
                )
                .padding([5, 10])
                .style(pill_button_style(
                    theme.recessed_well,
                    theme.primary_ink,
                    small_r,
                ))
                .on_press(Message::SyncFolderNow),
            )
            .push(
                button(
                    text("Clear")
                        .size(theme.scale_font(13.0))
                        .color(theme.muted_ink),
                )
                .padding([5, 8])
                .style(pill_button_style(
                    theme.recessed_well,
                    theme.muted_ink,
                    small_r,
                ))
                .on_press(Message::SyncFolderClear),
            );
    }
    sync_card_body = sync_card_body.push(
        column![
            row![
                ui_icon_svg(UiIconKind::Folder, theme.primary_ink, 15.0),
                text("Cloud Folder Vault")
                    .size(theme.scale_font(14.0))
                    .font(font_semibold())
                    .color(theme.primary_ink)
                    .width(Length::Fill),
                folder_btns,
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            text(folder_desc)
                .size(theme.scale_font(12.0))
                .color(theme.muted_ink),
        ]
        .spacing(4),
    );

    // 5. Collapsed "For Tech Folks (Advanced sync)" drawer (WebDAV + raw sync code join)
    let tech_toggle_btn = button(
        row![
            chevron_svg(
                if sync_advanced_open {
                    ChevronDir::Down
                } else {
                    ChevronDir::Right
                },
                theme.primary_ink,
                12.0,
            ),
            Space::with_width(6),
            text("For Tech Folks (Advanced sync)")
                .size(theme.scale_font(14.0))
                .font(font_semibold())
                .color(theme.primary_ink),
            Space::with_width(Length::Fill),
            text("WebDAV & manual sync code")
                .size(theme.scale_font(12.0))
                .color(theme.muted_ink),
        ]
        .align_y(Alignment::Center)
        .width(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fixed(38.0))
    .padding([7, 12])
    .style(pill_button_style(
        theme.recessed_well,
        theme.primary_ink,
        small_r,
    ))
    .on_press(Message::ToggleSyncAdvanced);

    let mut tech_col = column![tech_toggle_btn].spacing(8);
    if sync_advanced_open {
        tech_col = tech_col.push(
            container(
                column![
                    row![
                        text_input(
                            "Paste renewpane-sync://v1?... code from phone",
                            &sync_ui.wifi_join_uri
                        )
                        .on_input(Message::SyncWifiJoinUriChanged)
                        .size(theme.scale_font(13.0))
                        .padding([6, 10])
                        .width(Length::Fill)
                        .style(glass_text_input_style(theme)),
                        button(
                            text("Join")
                                .size(theme.scale_font(13.0))
                                .font(font_medium())
                                .color(if settings.strict_offline {
                                    theme.muted_ink
                                } else {
                                    theme.primary_ink
                                }),
                        )
                        .height(Length::Fixed(36.0))
                        .padding([6, 12])
                        .style(pill_button_style(
                            theme.recessed_well,
                            theme.primary_ink,
                            small_r
                        ))
                        .on_press(Message::SyncWifiJoinSubmit),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                    Space::with_height(4),
                    row![
                        ui_icon_svg(UiIconKind::Cloud, theme.primary_ink, 15.0),
                        text("WebDAV Sync (Nextcloud / OwnCloud)")
                            .size(theme.scale_font(14.0))
                            .font(font_semibold())
                            .color(theme.primary_ink)
                            .width(Length::Fill),
                        button(
                            text(if sync_ui.webdav_syncing {
                                "Syncing..."
                            } else if settings.strict_offline {
                                "Offline"
                            } else {
                                "Sync WebDAV"
                            })
                            .size(theme.scale_font(13.0))
                            .font(font_medium())
                            .color(
                                if settings.strict_offline || sync_ui.webdav_syncing {
                                    theme.muted_ink
                                } else {
                                    theme.primary_ink
                                }
                            ),
                        )
                        .padding([5, 10])
                        .style(pill_button_style(
                            theme.recessed_well,
                            theme.primary_ink,
                            small_r
                        ))
                        .on_press(Message::SyncWebDavSyncNow),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                    text_input(
                        "https://cloud.example.com/remote.php/dav/files/you/Renewpane",
                        &sync_ui.webdav_url
                    )
                    .on_input(Message::SyncWebDavUrlChanged)
                    .size(theme.scale_font(13.0))
                    .padding([6, 10])
                    .style(glass_text_input_style(theme)),
                    row![
                        text_input("Username", &sync_ui.webdav_username)
                            .on_input(Message::SyncWebDavUserChanged)
                            .size(theme.scale_font(13.0))
                            .padding([6, 10])
                            .width(Length::Fill)
                            .style(glass_text_input_style(theme)),
                        text_input("App password (stored securely)", &sync_ui.webdav_password)
                            .secure(true)
                            .on_input(Message::SyncWebDavPasswordChanged)
                            .size(theme.scale_font(13.0))
                            .padding([6, 10])
                            .width(Length::Fill)
                            .style(glass_text_input_style(theme)),
                    ]
                    .spacing(8),
                ]
                .spacing(6),
            )
            .padding(10)
            .width(Length::Fill)
            .style(segmented_well_style(theme, small_r)),
        );
    }
    sync_card_body = sync_card_body.push(tech_col);

    let sync_card = container(sync_card_body)
        .padding(14)
        .width(Length::Fill)
        .style(segmented_well_style(theme, well_r));

    column![
        sync_card,
        column![
            section_heading(theme, "Backups & Calendar"),
            text("Your bills stay privately on this computer. Save a backup file anytime to move or restore your list.")
                .size(theme.scale_font(14.0))
                .color(theme.muted_ink),
            row![
                button(
                    text("Save Backup")
                        .size(theme.scale_font(13.0))
                        .font(font_medium())
                        .color(theme.primary_ink)
                )
                .height(Length::Fixed(38.0))
                .padding([7, 14])
                .style(pill_button_style(
                    theme.recessed_well,
                    theme.primary_ink,
                    ctrl_r
                ))
                .on_press(Message::ExportBackupJson),
                button(
                    text("Restore Backup")
                        .size(theme.scale_font(13.0))
                        .font(font_medium())
                        .color(theme.primary_ink)
                )
                .height(Length::Fixed(38.0))
                .padding([7, 14])
                .style(pill_button_style(
                    theme.recessed_well,
                    theme.primary_ink,
                    ctrl_r
                ))
                .on_press(Message::ImportWebJson),
                button(
                    text("Export Calendar")
                        .size(theme.scale_font(13.0))
                        .font(font_medium())
                        .color(theme.primary_ink)
                )
                .height(Length::Fixed(38.0))
                .padding([7, 14])
                .style(pill_button_style(
                    theme.recessed_well,
                    theme.primary_ink,
                    ctrl_r
                ))
                .on_press(Message::ExportIcsCalendar),
            ]
            .spacing(8),
        ]
        .spacing(8),
        column![
            section_heading(theme, "Privacy & Catalog"),
            row![
                column![
                    text("Offline Mode")
                        .size(theme.scale_font(16.0))
                        .font(font_medium())
                        .color(theme.primary_ink),
                    text("Block all internet connections for updates, sync, plan prices, and exchange rates.")
                        .size(theme.scale_font(13.0))
                        .color(theme.muted_ink),
                ]
                .spacing(2)
                .width(Length::Fill),
                toggler(settings.strict_offline)
                    .spacing(0.0)
                    .style(toggler_style(theme))
                    .on_toggle(Message::ToggleStrictOffline),
            ]
            .align_y(Alignment::Center),
            column![
                text(catalog_status_label)
                    .size(theme.scale_font(13.0))
                    .color(theme.muted_ink),
                text(fx_label)
                    .size(theme.scale_font(13.0))
                    .color(theme.muted_ink),
                Space::with_height(4),
                refresh_btn,
            ]
            .spacing(4),
        ]
        .spacing(10),
    ]
    .spacing(18)
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use renewpane_core::domain::ids::IsoTimestamp;

    #[test]
    fn settings_ui_state_helpers_for_advanced_and_update_banner() {
        let now = IsoTimestamp::parse("2026-12-15T12:00:00Z").unwrap();
        let settings = UserSettings::default_new(now);
        assert!(settings.auto_check_updates);

        // UpdateUiState::Available with dismissed=false shows banner; dismissed=true hides it
        let manifest = renewpane_core::net::updater::UpdateManifest {
            version: renewpane_core::net::updater::SemVer {
                major: 1,
                minor: 2,
                patch: 0,
            },
            tag_name: "v1.2.0".to_string(),
            release_page_url: "https://github.com/Adyr27/renewpane/releases/tag/v1.2.0".to_string(),
            binary_download_url:
                "https://github.com/Adyr27/renewpane/releases/download/v1.2.0/Renewpane.exe"
                    .to_string(),
            binary_size_bytes: None,
            checksums_download_url:
                "https://github.com/Adyr27/renewpane/releases/download/v1.2.0/SHA256SUMS.txt"
                    .to_string(),
            release_notes: String::new(),
        };
        let theme = ResolvedTheme::from_preset(
            renewpane_core::domain::settings::GlassPresetId::LiquidGlass,
            0.48,
        );

        let avail_visible = UpdateUiState::Available {
            manifest: manifest.clone(),
            dismissed: false,
        };
        let visible = crate::ui::update_banner::view_update_banner(&theme, &avail_visible);
        assert!(visible.is_some());

        let avail_hidden = UpdateUiState::Available {
            manifest,
            dismissed: true,
        };
        let hidden = crate::ui::update_banner::view_update_banner(&theme, &avail_hidden);
        assert!(hidden.is_none());
    }

    #[test]
    fn quiet_hours_12h_formatting_converts_24h_cleanly() {
        assert_eq!(format_hhmm_to_12h("22:00").as_deref(), Some("10:00 PM"));
        assert_eq!(format_hhmm_to_12h("08:00").as_deref(), Some("8:00 AM"));
        assert_eq!(format_hhmm_to_12h("00:00").as_deref(), Some("12:00 AM"));
        assert_eq!(format_hhmm_to_12h("12:00").as_deref(), Some("12:00 PM"));
        assert_eq!(format_hhmm_to_12h("13:30").as_deref(), Some("1:30 PM"));
        assert!(format_hhmm_to_12h("25:00").is_none());
    }
}
