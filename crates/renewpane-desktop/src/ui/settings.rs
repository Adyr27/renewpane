use iced::border::Radius;
use iced::widget::{
    button, column, container, pick_list, row, scrollable, slider, stack, text, text_input,
    toggler, Space,
};
use iced::{Alignment, Border, Element, Length, Padding};
use renewpane_core::catalog::services::{CatalogRegistry, CatalogSource};
use renewpane_core::domain::ids::IsoDate;
use renewpane_core::domain::settings::{
    AppCloseBehavior, GlassAccentId, GlassPresetId, TextScale, UserSettings,
};
use renewpane_core::fx::currencies::CURRENCIES;
use renewpane_core::fx::staleness::FxStalenessState;

use crate::glass::uniforms::GlassElevation;
use crate::message::{Message, SettingsTab};
use crate::theme::palette::{hex_to_color, with_alpha, AMBER, GRAPHITE_950, PAPER, SLATE};
use crate::theme::presets::ResolvedTheme;
use crate::ui::gliding_capsule::{gliding_item_button_style, GlidingCapsuleGroup};
use crate::ui::update_banner::UpdateUiState;
use crate::ui::{
    chevron_svg, eclipse_fold_svg, font_medium, font_semibold, glass_card,
    glass_pick_list_menu_style, glass_pick_list_style, glass_text_input_style, pill_button_style,
    segmented_well_style, slider_style, slim_scrollable_style, slim_vertical_direction,
    toggler_style, ChevronDir,
};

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
            fx_staleness,
            catalog,
            catalog_refresh_state,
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
                        bottom: 8.0,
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

    container(modal)
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .style(|_| container::Style {
            background: Some(with_alpha(GRAPHITE_950, 0.92).into()),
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
            .height(Length::Fixed(40.0))
            .padding([8, 8]);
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
    .spacing(14);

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

    column![currency_section, everyday_section, adv_col]
        .spacing(20)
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
    let summary_chip_text = format!(
        "{} ({})",
        settings.glass_preset.spec().label,
        settings.glass_accent.label()
    );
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
    let (sw_a, sw_b, sw_c, sw_d) = if theme.spec.is_light {
        (
            hex_to_color("#EAE6DD"),
            hex_to_color("#C9C5BC"),
            hex_to_color("#B5B1A8"),
            hex_to_color("#DFDBD2"),
        )
    } else {
        (
            hex_to_color("#1F1E1C"),
            hex_to_color("#4A4D54"),
            SLATE,
            hex_to_color("#32312F"),
        )
    };
    let swatch_strip = |col: iced::Color, portion: u16, rad: Radius| {
        container(Space::with_width(Length::Fill).height(Length::Fill))
            .width(Length::FillPortion(portion))
            .height(Length::Fill)
            .style(move |_| container::Style {
                background: Some(col.into()),
                border: Border {
                    radius: rad,
                    ..Default::default()
                },
                ..Default::default()
            })
    };
    let swatch_bg = container(
        row![
            swatch_strip(
                sw_a,
                2,
                Radius {
                    top_left: modal_r,
                    bottom_left: modal_r,
                    top_right: 0.0,
                    bottom_right: 0.0,
                }
            ),
            swatch_strip(sw_b, 2, Radius::default()),
            swatch_strip(sw_c, 2, Radius::default()),
            swatch_strip(theme.accent_color(), 1, Radius::default()),
            swatch_strip(
                sw_d,
                2,
                Radius {
                    top_left: 0.0,
                    bottom_left: 0.0,
                    top_right: modal_r,
                    bottom_right: modal_r,
                }
            ),
        ]
        .width(Length::Fill)
        .height(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fixed(preview_h))
    .style({
        let border_col = theme.hairline;
        move |_| container::Style {
            border: Border {
                color: border_col,
                width: 1.0,
                radius: modal_r.into(),
            },
            ..Default::default()
        }
    });

    let preview_showcase = container(stack![
        swatch_bg,
        container(preview_card)
            .padding(8)
            .width(Length::Fill)
            .height(Length::Fixed(preview_h))
            .center_y(Length::Fixed(preview_h)),
    ])
    .width(Length::Fill)
    .height(Length::Fixed(preview_h));

    // 2. 4 Surface Themes
    let presets = GlassPresetId::all();
    let preset_idx = presets
        .iter()
        .position(|p| *p == settings.glass_preset)
        .unwrap_or(0);
    let mut preset_row = row![].spacing(4);
    for preset in presets {
        let active = settings.glass_preset == preset;
        let label = preset.spec().label;
        preset_row = preset_row.push(
            button(
                text(label)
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
            .padding([6, 6])
            .style(gliding_item_button_style(
                if active {
                    theme.capsule_text()
                } else {
                    theme.muted_ink
                },
                theme.primary_ink,
            ))
            .on_press(Message::SelectPreset(preset)),
        );
    }
    let preset_group = container(
        GlidingCapsuleGroup::new(preset_row, theme.capsule_style(ctrl_r))
            .active(Some(preset_idx))
            .capsule_radius(Some(ctrl_r))
            .reduced_motion(reduced_motion),
    )
    .width(Length::Fill)
    .padding(4)
    .style(segmented_well_style(theme, well_r));

    // 3. 5 Glass Accents
    let accents = GlassAccentId::all();
    let accent_idx = accents
        .iter()
        .position(|a| *a == settings.glass_accent)
        .unwrap_or(0);
    let mut accent_row = row![].spacing(4);
    for accent in accents {
        let active = settings.glass_accent == accent;
        let dot_col = match accent.hex() {
            Some(hex) => hex_to_color(hex),
            None => with_alpha(theme.primary_ink, 0.55),
        };
        let dot = container(Space::with_width(10).height(10)).style(move |_| container::Style {
            background: Some(dot_col.into()),
            border: Border {
                color: with_alpha(PAPER, 0.35),
                width: 1.0,
                radius: 5.0.into(),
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

    column![
        preview_showcase,
        column![section_heading(theme, "Surface Theme"), preset_group].spacing(4),
        column![section_heading(theme, "Glass Accent"), accent_group].spacing(4),
        column![
            section_heading(theme, "Backdrop & Highlight"),
            row![
                text("Radar Backdrop")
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
        Space::with_height(6),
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
        .spacing(3),
        row![
            Space::with_width(Length::Fill),
            button(
                text("Reset Preset")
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
    .spacing(6)
    .into()
}

fn view_backup_tab<'a>(
    theme: &ResolvedTheme,
    settings: &'a UserSettings,
    fx_staleness: &FxStalenessState,
    catalog: &'a CatalogRegistry,
    catalog_refresh_state: &'a CatalogRefreshUiState,
) -> Element<'a, Message> {
    let ctrl_r = theme.control_radius();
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
    .height(Length::Fixed(42.0))
    .padding([9, 16])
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

    column![
        column![
            section_heading(theme, "Backups & Calendar"),
            text("Your bills stay privately on this computer. Save a backup file anytime to move or restore your list.")
                .size(theme.scale_font(15.0))
                .color(theme.muted_ink),
            row![
                button(
                    text("Save Backup (.json)")
                        .size(theme.scale_font(14.0))
                        .font(font_medium())
                        .color(theme.primary_ink)
                )
                .height(Length::Fixed(42.0))
                .padding([9, 14])
                .style(pill_button_style(
                    theme.recessed_well,
                    theme.primary_ink,
                    ctrl_r
                ))
                .on_press(Message::ExportBackupJson),
                button(
                    text("Restore Backup (.json)")
                        .size(theme.scale_font(14.0))
                        .font(font_medium())
                        .color(theme.primary_ink)
                )
                .height(Length::Fixed(42.0))
                .padding([9, 14])
                .style(pill_button_style(
                    theme.recessed_well,
                    theme.primary_ink,
                    ctrl_r
                ))
                .on_press(Message::ImportWebJson),
                button(
                    text("Export Calendar (.ics)")
                        .size(theme.scale_font(14.0))
                        .font(font_medium())
                        .color(theme.primary_ink)
                )
                .height(Length::Fixed(42.0))
                .padding([9, 14])
                .style(pill_button_style(
                    theme.recessed_well,
                    theme.primary_ink,
                    ctrl_r
                ))
                .on_press(Message::ExportIcsCalendar),
            ]
            .spacing(8),
        ]
        .spacing(12),
        column![
            section_heading(theme, "Privacy & Catalog"),
            row![
                column![
                    text("Offline Mode")
                        .size(theme.scale_font(16.0))
                        .font(font_medium())
                        .color(theme.primary_ink),
                    text("Block all internet connections for updates, plan prices, and exchange rates.")
                        .size(theme.scale_font(14.0))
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
                    .size(theme.scale_font(14.0))
                    .color(theme.muted_ink),
                text(fx_label)
                    .size(theme.scale_font(14.0))
                    .color(theme.muted_ink),
                Space::with_height(4),
                refresh_btn,
            ]
            .spacing(4),
        ]
        .spacing(12),
    ]
    .spacing(22)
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
        let theme = ResolvedTheme::from_preset(GlassPresetId::LiquidGlass, 0.48);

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
