use iced::border::Radius;
use iced::widget::{
    button, column, container, row, scrollable, slider, stack, text, text_input, toggler, Space,
};
use iced::{Alignment, Border, Element, Length, Padding};
use subradar_core::domain::settings::{
    AppCloseBehavior, GlassAccentId, GlassPresetId, QualityTierOverride, TextScale, UserSettings,
};
use subradar_core::fx::currencies::CURRENCIES;
use subradar_core::fx::staleness::FxStalenessState;

use crate::glass::quality::EffectiveQualityTier;
use crate::glass::uniforms::GlassElevation;
use crate::message::{Message, SettingsTab};
use crate::theme::palette::{hex_to_color, with_alpha, AMBER, CRIMSON, GRAPHITE_950, PAPER, SLATE};
use crate::theme::presets::ResolvedTheme;
use crate::ui::gliding_capsule::{gliding_item_button_style, GlidingCapsuleGroup};
use crate::ui::{
    eclipse_fold_svg, font_medium, font_semibold, glass_card, glass_text_input_style,
    pill_button_style, segmented_well_style, slider_style, slim_scrollable_style,
    slim_vertical_direction, toggler_style,
};

#[allow(clippy::too_many_arguments)]
pub fn view_settings<'a>(
    theme: &ResolvedTheme,
    settings: &'a UserSettings,
    active_tab: SettingsTab,
    effective_tier: EffectiveQualityTier,
    currency_search: &'a str,
    hourly_rate_input: &'a str,
    quiet_start_input: &'a str,
    quiet_end_input: &'a str,
    recording_hotkey: bool,
    hotkey_conflict: Option<&'a str>,
    reduced_motion: bool,
    fx_staleness: &FxStalenessState,
) -> Element<'a, Message> {
    let tabs: [(SettingsTab, &'static str); 3] = [
        (SettingsTab::General, "General"),
        (SettingsTab::AppearanceAndGlass, "Appearance & Glass"),
        (SettingsTab::BackupAndData, "Backup & Data"),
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
            .height(Length::Fixed(42.0))
            .align_y(Alignment::Center)
            .padding([0, 14]),
        )
        .padding(0)
        .width(Length::Fill)
        .style(gliding_item_button_style(
            if is_active {
                theme.accent_text()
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
        "Local PC Storage"
    };

    let sidebar = container(
        column![
            text("Settings")
                .size(theme.scale_font(18.0))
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
        SettingsTab::BackupAndData => "Backup & Data",
    };

    let right_header = container(
        row![
            text(tab_title)
                .size(theme.scale_font(18.0))
                .font(font_semibold())
                .color(theme.primary_ink),
            Space::with_width(Length::Fill),
            button(
                text("Close")
                    .size(theme.scale_font(14.0))
                    .font(font_medium())
                    .color(theme.primary_ink)
            )
            .padding([7, 14])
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
            currency_search,
            hourly_rate_input,
            quiet_start_input,
            quiet_end_input,
            recording_hotkey,
            hotkey_conflict,
            reduced_motion,
        ),
        SettingsTab::AppearanceAndGlass => {
            view_appearance_tab(theme, settings, effective_tier, reduced_motion)
        }
        SettingsTab::BackupAndData => view_backup_tab(theme, settings, fx_staleness),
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
        .spacing(10)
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
    .width(Length::Fixed(880.0));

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
        .size(theme.scale_font(13.0))
        .font(font_semibold())
        .color(theme.muted_ink)
        .into()
}

#[allow(clippy::too_many_arguments)]
fn view_general_tab<'a>(
    theme: &ResolvedTheme,
    settings: &'a UserSettings,
    currency_search: &'a str,
    hourly_rate_input: &'a str,
    quiet_start_input: &'a str,
    quiet_end_input: &'a str,
    recording_hotkey: bool,
    hotkey_conflict: Option<&'a str>,
    reduced_motion: bool,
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
            r = r.push(btn.on_press(Message::SelectHomeCurrency(c.code.to_string())));
        }
        for _ in chunk.len()..4 {
            r = r.push(Space::with_width(Length::Fill));
        }
        curr_grid = curr_grid.push(r);
    }

    let currency_section = column![
        section_heading(theme, "CURRENCY & HOURS OF WORK"),
        row![
            text(format!(
                "Home Currency: {}",
                settings.synced.home_currency.as_str()
            ))
            .size(theme.scale_font(15.0))
            .font(font_medium())
            .color(theme.primary_ink),
            Space::with_width(12),
            text_input("Filter 160 currencies (USD, PHP, EUR...)", currency_search)
                .on_input(Message::CurrencySearchChanged)
                .size(theme.scale_font(14.0))
                .padding([6, 10])
                .style(glass_text_input_style(theme)),
        ]
        .align_y(Alignment::Center),
        curr_grid,
        row![
            text("Hourly Wage (e.g. 25.00)")
                .size(theme.scale_font(15.0))
                .color(theme.primary_ink),
            Space::with_width(Length::Fill),
            text_input("e.g. 25.00", hourly_rate_input)
                .on_input(Message::HourlyRateInputChanged)
                .size(theme.scale_font(14.0))
                .padding([6, 10])
                .width(Length::Fixed(116.0))
                .style(glass_text_input_style(theme)),
            button(
                text("Apply")
                    .size(theme.scale_font(14.0))
                    .font(font_medium())
                    .color(theme.accent_text())
            )
            .padding([7, 14])
            .style(theme.active_pill_style(ctrl_r))
            .on_press(Message::ApplyHourlyRate),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
        row![
            text("Show amounts in hours of work")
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
    .spacing(10);

    // Text Size selector wrapped in GlidingCapsuleGroup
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
            .padding([6, 14])
            .style(gliding_item_button_style(
                if active {
                    theme.accent_text()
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

    // Close (x) Behavior wrapped in GlidingCapsuleGroup
    let close_min = settings.close_behavior == AppCloseBehavior::MinimizeToTray;
    let close_group =
        container(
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
                            theme.accent_text()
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
                            theme.accent_text()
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

    let windows_section = column![
        section_heading(theme, "DISPLAY & WINDOWS INTEGRATION"),
        row![
            text("Text Size")
                .size(theme.scale_font(15.0))
                .color(theme.primary_ink),
            Space::with_width(Length::Fill),
            text_size_group,
        ]
        .align_y(Alignment::Center),
        row![
            text("Close (×) Behavior")
                .size(theme.scale_font(15.0))
                .color(theme.primary_ink),
            Space::with_width(Length::Fill),
            close_group,
        ]
        .align_y(Alignment::Center),
        row![
            text("Start with Windows")
                .size(theme.scale_font(15.0))
                .color(theme.primary_ink),
            Space::with_width(Length::Fill),
            toggler(settings.start_with_windows)
                .spacing(0.0)
                .style(toggler_style(theme))
                .on_toggle(Message::ToggleStartWithWindows),
        ]
        .align_y(Alignment::Center),
        row![
            text("Reduced Motion")
                .size(theme.scale_font(15.0))
                .color(theme.primary_ink),
            Space::with_width(Length::Fill),
            toggler(reduced_motion)
                .spacing(0.0)
                .style(toggler_style(theme))
                .on_toggle(Message::ToggleReducedMotion),
        ]
        .align_y(Alignment::Center),
        row![
            text("Global Hotkey")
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
                .padding([7, 14]);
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
            text("Quiet Hours (24h HH:MM)")
                .size(theme.scale_font(15.0))
                .color(theme.primary_ink),
            Space::with_width(Length::Fill),
            text_input("22:00", quiet_start_input)
                .on_input(Message::QuietStartChanged)
                .size(theme.scale_font(14.0))
                .padding([6, 8])
                .width(Length::Fixed(76.0))
                .style(glass_text_input_style(theme)),
            text("to")
                .size(theme.scale_font(14.0))
                .color(theme.muted_ink),
            text_input("08:00", quiet_end_input)
                .on_input(Message::QuietEndChanged)
                .size(theme.scale_font(14.0))
                .padding([6, 8])
                .width(Length::Fixed(76.0))
                .style(glass_text_input_style(theme)),
            button(
                text("Save")
                    .size(theme.scale_font(14.0))
                    .font(font_medium())
                    .color(theme.accent_text())
            )
            .padding([7, 14])
            .style(theme.active_pill_style(ctrl_r))
            .on_press(Message::ApplyQuietHours),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    ]
    .spacing(12);

    column![currency_section, windows_section]
        .spacing(20)
        .into()
}

fn view_appearance_tab<'a>(
    theme: &ResolvedTheme,
    settings: &'a UserSettings,
    effective_tier: EffectiveQualityTier,
    reduced_motion: bool,
) -> Element<'a, Message> {
    let cfg = &settings.glass_uniforms;
    let ctrl_r = theme.control_radius();
    let well_r = theme.well_radius();
    let card_r = theme.card_radius();
    let modal_r = theme.modal_radius();
    let small_r = (ctrl_r * 0.75).round();

    // 1. Live Mini Glass Preview at the VERY TOP
    let summary_chip_text = format!(
        "{} · {}",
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

    let trial_bomb_badge = container(
        text("2d trial")
            .size(theme.scale_font(13.0))
            .font(font_semibold())
            .color(PAPER),
    )
    .padding([3, 9])
    .style(move |_| container::Style {
        background: Some(CRIMSON.into()),
        border: Border {
            radius: small_r.into(),
            ..Default::default()
        },
        ..Default::default()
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
                text("· ₱549.00/mo")
                    .size(theme.scale_font(14.0))
                    .color(theme.muted_ink),
                Space::with_width(Length::Fill),
                active_badge,
                trial_bomb_badge,
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        ]
        .spacing(5),
        [9, 14],
        card_r,
        GlassElevation::Card,
        None,
    )
    .width(Length::Fill);

    // Subtle dual-tone architectural swatch behind the preview card so Opacity/Blur/Radius read live
    let preview_h = if theme.text_scale == TextScale::Large {
        94.0
    } else {
        82.0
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

    // 2. Theme Preset (4 pills in GlidingCapsuleGroup)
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
            .padding([7, 6])
            .style(gliding_item_button_style(
                if active {
                    theme.accent_text()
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

    // 3. Glass Accent (5 pills with colored 10px swatch dot in GlidingCapsuleGroup)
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
            .padding([7, 4])
            .style(gliding_item_button_style(
                if active {
                    theme.accent_text()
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

    // 4. Live Glass Sliders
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

    let light_deg = cfg.light_angle_rad.to_degrees().rem_euclid(360.0);

    // 5. Shader Quality Tier (4 pills in GlidingCapsuleGroup)
    let tiers = [
        (QualityTierOverride::Auto, "Auto"),
        (QualityTierOverride::Tier1, "Tier 1"),
        (QualityTierOverride::Tier2, "Tier 2"),
        (QualityTierOverride::Tier3, "Tier 3"),
    ];
    let tier_idx = tiers
        .iter()
        .position(|(m, _)| *m == settings.quality_tier_override)
        .unwrap_or(0);
    let mut tier_row = row![].spacing(4);
    for (mode, label) in tiers {
        let active = settings.quality_tier_override == mode;
        tier_row = tier_row.push(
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
            .padding([6, 8])
            .style(gliding_item_button_style(
                if active {
                    theme.accent_text()
                } else {
                    theme.muted_ink
                },
                theme.primary_ink,
            ))
            .on_press(Message::SetQualityTier(mode)),
        );
    }
    let tier_group = container(
        GlidingCapsuleGroup::new(tier_row, theme.capsule_style(ctrl_r))
            .active(Some(tier_idx))
            .capsule_radius(Some(ctrl_r))
            .reduced_motion(reduced_motion),
    )
    .width(Length::Fill)
    .padding(4)
    .style(segmented_well_style(theme, well_r));

    column![
        preview_showcase,
        column![section_heading(theme, "THEME PRESET"), preset_group].spacing(5),
        column![section_heading(theme, "GLASS ACCENT"), accent_group].spacing(5),
        column![
            section_heading(theme, "BACKDROP"),
            row![
                text("Radar Backdrop")
                    .size(theme.scale_font(15.0))
                    .color(theme.primary_ink),
                Space::with_width(Length::Fill),
                toggler(settings.radar_backdrop)
                    .spacing(0.0)
                    .style(toggler_style(theme))
                    .on_toggle(Message::ToggleRadarBackdrop),
            ]
            .align_y(Alignment::Center),
            row![
                text("ASCII Dividers")
                    .size(theme.scale_font(15.0))
                    .color(theme.primary_ink),
                Space::with_width(Length::Fill),
                toggler(settings.ascii_mode)
                    .spacing(0.0)
                    .style(toggler_style(theme))
                    .on_toggle(Message::ToggleAsciiMode),
            ]
            .align_y(Alignment::Center),
        ]
        .spacing(3),
        column![
            section_heading(theme, "LIVE GLASS MATERIAL"),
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
                "Corner Radius",
                format!("{:.0}px", cfg.corner_radius),
                0.0..=28.0,
                cfg.corner_radius,
                1.0,
                Message::SetCornerRadius,
            ),
            slider_row(
                "Specular Rim",
                format!("{:.0}%", cfg.rim_intensity * 100.0),
                0.00..=1.00,
                cfg.rim_intensity,
                0.02,
                Message::SetRimIntensity,
            ),
            slider_row(
                "Refraction (IOR)",
                format!("{:.2}", cfg.ior),
                1.00..=1.55,
                cfg.ior,
                0.01,
                Message::SetIor,
            ),
            slider_row(
                "Chromatic Dispersion",
                format!("{:.0}%", cfg.dispersion * 100.0),
                0.00..=1.00,
                cfg.dispersion,
                0.02,
                Message::SetDispersion,
            ),
            slider_row(
                "Micro-Grain",
                format!("{:.1}%", cfg.grain_amount * 100.0),
                0.000..=0.100,
                cfg.grain_amount,
                0.005,
                Message::SetGrainAmount,
            ),
            slider_row(
                "Light Angle",
                format!("{:.0}°", light_deg),
                0.0..=360.0,
                light_deg,
                5.0,
                Message::SetLightAngle,
            ),
            row![
                text("Cursor Specular Track")
                    .size(theme.scale_font(15.0))
                    .color(theme.primary_ink),
                Space::with_width(Length::Fill),
                toggler(cfg.cursor_track)
                    .spacing(0.0)
                    .style(toggler_style(theme))
                    .on_toggle(Message::ToggleCursorTrack),
            ]
            .align_y(Alignment::Center),
        ]
        .spacing(4),
        column![
            row![
                section_heading(theme, "SHADER QUALITY TIER"),
                Space::with_width(Length::Fill),
                text(effective_tier.label())
                    .size(theme.scale_font(13.0))
                    .color(theme.muted_ink),
            ]
            .align_y(Alignment::Center),
            tier_group,
            row![
                Space::with_width(Length::Fill),
                button(
                    text("Reset Preset")
                        .size(theme.scale_font(14.0))
                        .font(font_medium())
                        .color(theme.primary_ink)
                )
                .padding([7, 14])
                .style(pill_button_style(
                    theme.recessed_well,
                    theme.primary_ink,
                    ctrl_r
                ))
                .on_press(Message::ResetActivePreset),
            ],
        ]
        .spacing(6),
    ]
    .spacing(6)
    .into()
}

fn view_backup_tab<'a>(
    theme: &ResolvedTheme,
    settings: &'a UserSettings,
    fx_staleness: &FxStalenessState,
) -> Element<'a, Message> {
    let ctrl_r = theme.control_radius();
    let fx_label = match fx_staleness {
        FxStalenessState::Fresh { age_hours } => {
            format!("Currency rates: updated {age_hours}h ago")
        }
        FxStalenessState::Stale { age_hours } => {
            format!("Currency rates: {age_hours}h old (update available)")
        }
        FxStalenessState::BundledOffline => "Currency rates: built-in offline rates".to_string(),
        FxStalenessState::Refreshing => "Currency rates: updating...".to_string(),
        FxStalenessState::RefreshBlockedStrictOffline => {
            "Currency rates: offline mode active".to_string()
        }
        FxStalenessState::RefreshFailed { last_error } => {
            format!("Currency rates: update failed ({last_error})")
        }
    };

    column![
        column![
            section_heading(theme, "BACKUPS & CALENDAR"),
            text("Your bills stay safely on this PC. Export a backup file anytime to move or restore your data.")
                .size(theme.scale_font(15.0))
                .color(theme.muted_ink),
            row![
                button(
                    text("Import Backup (.json)")
                        .size(theme.scale_font(14.0))
                        .font(font_medium())
                        .color(theme.primary_ink)
                )
                .padding([8, 14])
                .style(pill_button_style(
                    theme.recessed_well,
                    theme.primary_ink,
                    ctrl_r
                ))
                .on_press(Message::ImportWebJson),
                button(
                    text("Export Backup (.json)")
                        .size(theme.scale_font(14.0))
                        .font(font_medium())
                        .color(theme.primary_ink)
                )
                .padding([8, 14])
                .style(pill_button_style(
                    theme.recessed_well,
                    theme.primary_ink,
                    ctrl_r
                ))
                .on_press(Message::ExportBackupJson),
                button(
                    text("Export Calendar (.ics)")
                        .size(theme.scale_font(14.0))
                        .font(font_medium())
                        .color(theme.primary_ink)
                )
                .padding([8, 14])
                .style(pill_button_style(
                    theme.recessed_well,
                    theme.primary_ink,
                    ctrl_r
                ))
                .on_press(Message::ExportIcsCalendar),
            ]
            .spacing(8),
        ]
        .spacing(10),
        column![
            section_heading(theme, "PRIVACY & CURRENCY RATES"),
            row![
                column![
                    text("Strict Offline Mode")
                        .size(theme.scale_font(15.0))
                        .font(font_medium())
                        .color(theme.primary_ink),
                    text("Blocks all internet requests (currency rates stay offline).")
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
            row![
                text(fx_label)
                    .size(theme.scale_font(14.0))
                    .color(theme.muted_ink),
                Space::with_width(Length::Fill),
                button(
                    text("Refresh Rates")
                        .size(theme.scale_font(14.0))
                        .font(font_medium())
                        .color(theme.primary_ink)
                )
                .padding([7, 14])
                .style(pill_button_style(
                    theme.recessed_well,
                    theme.primary_ink,
                    ctrl_r
                ))
                .on_press(Message::RefreshFx),
            ]
            .align_y(Alignment::Center),
        ]
        .spacing(12),
        column![
            section_heading(theme, "ONBOARDING"),
            row![
                text("Guided Walkthrough")
                    .size(theme.scale_font(15.0))
                    .color(theme.primary_ink),
                Space::with_width(Length::Fill),
                button(
                    text("Replay Tutorial")
                        .size(theme.scale_font(14.0))
                        .font(font_medium())
                        .color(theme.primary_ink)
                )
                .padding([7, 14])
                .style(pill_button_style(
                    theme.recessed_well,
                    theme.primary_ink,
                    ctrl_r
                ))
                .on_press(Message::ReplayTutorial),
            ]
            .align_y(Alignment::Center),
        ]
        .spacing(10),
    ]
    .spacing(20)
    .into()
}
