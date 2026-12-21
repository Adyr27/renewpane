use chrono::{Datelike, Local, NaiveDate};
use iced::widget::{button, column, container, row, scrollable, text, Space};
use iced::{Alignment, Border, Color, Element, Length, Padding};
use renewpane_core::domain::billing_math::{
    compute_committed_monthly_total_minor, compute_committed_yearly_total_minor, days_in_month,
    format_hours_of_work, get_next_7_days_radar, occurrences_in_month, to_hours_of_work, HoursUnit,
};
use renewpane_core::domain::ids::{IsoDate, MinorUnitAmount, SubscriptionId};
use renewpane_core::domain::settings::{GlassAccentId, UserSettings};
use renewpane_core::domain::subscription::{BillingCycle, Subscription, SubscriptionStatus};
use renewpane_core::domain::trial_fuse::{derive_trial_fuse, is_trial_bomb, TrialState};
use renewpane_core::fx::convert::{convert_minor_amount, format_minor_amount, FxRateSnapshot};

use crate::message::Message;
use crate::theme::palette::{
    hex_to_color, scale_alpha, with_alpha, AMBER, CRIMSON, GRAPHITE, GRAPHITE_950, PAPER, SAGE,
};
use crate::theme::presets::ResolvedTheme;
use crate::ui::gliding_capsule::{gliding_item_button_style, GlidingCapsuleGroup};
use crate::ui::{
    brand_icon_widget, chevron_svg, font_medium, font_semibold, panel_container, pill_button_style,
    segmented_well_style, slim_scrollable_style, slim_vertical_direction, ui_icon_svg, ChevronDir,
    UiIconKind,
};

fn truncate_label(s: &str, max_chars: usize) -> String {
    let count = s.chars().count();
    if count <= max_chars {
        return s.to_string();
    }
    let mut out: String = s.chars().take(max_chars.saturating_sub(3)).collect();
    out.push_str("...");
    out
}

fn schedule_summary(cycle: &BillingCycle) -> String {
    match cycle {
        BillingCycle::Trial {
            auto_renews: true, ..
        } => "Free trial (auto-renews)".to_string(),
        BillingCycle::Trial {
            auto_renews: false, ..
        } => "Free trial (auto-stops)".to_string(),
        BillingCycle::Weekly { .. } => "Weekly".to_string(),
        BillingCycle::Monthly { .. } => "Monthly".to_string(),
        BillingCycle::Quarterly { .. } => "Every 3 months".to_string(),
        BillingCycle::Yearly { .. } => "Yearly".to_string(),
        BillingCycle::CustomInterval { every, unit, .. } => {
            if *every == 1 {
                format!("Every {}", unit.label_singular())
            } else {
                format!("Every {every} {}", unit.label_plural())
            }
        }
    }
}

fn section_label<'a>(theme: &ResolvedTheme, label: &'static str) -> Element<'a, Message> {
    text(label)
        .size(theme.scale_font(14.0))
        .font(font_semibold())
        .color(theme.muted_ink)
        .into()
}

#[allow(clippy::too_many_arguments)]
pub fn view_cockpit<'a>(
    theme: &ResolvedTheme,
    settings: &'a UserSettings,
    subs: &'a [Subscription],
    fx: &FxRateSnapshot,
    cal_year: i32,
    cal_month: u32,
    selected_day: Option<u32>,
    show_all_radar: bool,
    undo_available: bool,
    expanded_sub_menu: Option<SubscriptionId>,
    reduced_motion: bool,
) -> Element<'a, Message> {
    let now_utc = chrono::Utc::now();
    let today = IsoDate::from_naive(Local::now().date_naive());
    let home = settings.synced.home_currency;
    let monthly_minor = compute_committed_monthly_total_minor(subs, home, fx);
    let yearly_minor = compute_committed_yearly_total_minor(subs, home, fx);

    let hours_mode = settings.synced.hours_of_work.enabled;
    let hourly_rate = settings.synced.hours_of_work.hourly_rate_minor;
    let frost = settings.privacy_frost;

    let format_value = |minor: MinorUnitAmount, unit: HoursUnit| -> String {
        if frost {
            return "••••".to_string();
        }
        if hours_mode {
            if let Some(rate) = hourly_rate {
                return format_hours_of_work(to_hours_of_work(minor, rate), unit);
            }
        }
        format_minor_amount(minor, home)
    };

    // Currency | Hours GlidingCapsuleGroup segmented switch
    let currency_btn = button(
        text(settings.synced.home_currency.as_str())
            .size(theme.scale_font(14.0))
            .font(if !hours_mode {
                font_semibold()
            } else {
                font_medium()
            }),
    )
    .padding([6, 12])
    .style(gliding_item_button_style(
        if !hours_mode {
            theme.capsule_text()
        } else {
            theme.muted_ink
        },
        theme.primary_ink,
    ))
    .on_press(Message::ToggleHoursMode);

    let hours_btn = button(
        text("Hours")
            .size(theme.scale_font(14.0))
            .font(if hours_mode {
                font_semibold()
            } else {
                font_medium()
            }),
    )
    .padding([6, 12])
    .style(gliding_item_button_style(
        if hours_mode {
            theme.capsule_text()
        } else {
            theme.muted_ink
        },
        theme.primary_ink,
    ))
    .on_press(Message::ToggleHoursMode);

    let ctrl_r = theme.control_radius();
    let well_r = theme.well_radius();
    let card_r = theme.card_radius();
    let small_r = (ctrl_r * 0.75).round();

    let mode_switch = container(
        GlidingCapsuleGroup::new(
            row![currency_btn, hours_btn].spacing(4),
            theme.capsule_style(ctrl_r),
        )
        .active(Some(usize::from(hours_mode)))
        .capsule_radius(Some(ctrl_r))
        .reduced_motion(reduced_motion),
    )
    .padding(4)
    .style(segmented_well_style(theme, well_r));

    let month_name = NaiveDate::from_ymd_opt(cal_year, cal_month, 1)
        .map(|d| d.format("%B %Y").to_string())
        .unwrap_or_else(|| format!("{cal_year}-{cal_month:02}"));

    let nav_arrows = container(
        GlidingCapsuleGroup::new(
            row![
                button(text("<").size(theme.scale_font(15.0)).font(font_semibold()))
                    .padding([6, 12])
                    .style(gliding_item_button_style(
                        theme.primary_ink,
                        theme.capsule_text()
                    ))
                    .on_press(Message::PrevMonth),
                button(text(">").size(theme.scale_font(15.0)).font(font_semibold()))
                    .padding([6, 12])
                    .style(gliding_item_button_style(
                        theme.primary_ink,
                        theme.capsule_text()
                    ))
                    .on_press(Message::NextMonth),
            ]
            .spacing(2),
            theme.neutral_capsule_style(ctrl_r),
        )
        .active(None)
        .capsule_radius(Some(ctrl_r))
        .reduced_motion(reduced_motion),
    )
    .padding(3)
    .style(segmented_well_style(theme, well_r));

    let frost_btn = {
        let fg = if frost {
            theme.primary_ink
        } else {
            theme.muted_ink
        };
        let bg = if frost {
            theme.accent_color()
        } else if theme.spec.is_light {
            with_alpha(hex_to_color("#FFFFFF"), 0.55)
        } else {
            with_alpha(theme.recessed_well, 0.72)
        };
        let border_col = if frost {
            theme.accent_border()
        } else {
            theme.hairline
        };
        button(
            container(ui_icon_svg(
                if frost {
                    UiIconKind::EyeOff
                } else {
                    UiIconKind::Eye
                },
                fg,
                16.0,
            ))
            .width(Length::Fixed(28.0))
            .height(Length::Fixed(28.0))
            .center_x(Length::Fixed(28.0))
            .center_y(Length::Fixed(28.0)),
        )
        .padding(0)
        .width(Length::Fixed(28.0))
        .height(Length::Fixed(28.0))
        .style(move |_, status| {
            let hover_boost = match status {
                iced::widget::button::Status::Hovered => 0.14,
                iced::widget::button::Status::Pressed => 0.06,
                _ => 0.0,
            };
            iced::widget::button::Style {
                background: Some(
                    Color {
                        a: (bg.a + hover_boost).clamp(0.0, 0.96),
                        ..bg
                    }
                    .into(),
                ),
                border: Border {
                    color: border_col,
                    width: 1.0,
                    radius: 8.0.into(),
                },
                ..Default::default()
            }
        })
        .on_press(Message::TogglePrivacyFrost)
    };

    let summary_card = panel_container(
        theme,
        column![
            row![
                column![
                    row![
                        text("This month")
                            .size(theme.scale_font(14.0))
                            .font(font_semibold())
                            .color(theme.muted_ink),
                        frost_btn,
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                    text(format_value(monthly_minor, HoursUnit::Month))
                        .size(theme.scale_font(36.0))
                        .font(font_semibold())
                        .color(theme.primary_ink),
                ]
                .spacing(4),
                Space::with_width(28),
                column![
                    text("This year")
                        .size(theme.scale_font(14.0))
                        .font(font_semibold())
                        .color(theme.muted_ink),
                    text(format_value(yearly_minor, HoursUnit::Year))
                        .size(theme.scale_font(22.0))
                        .font(font_medium())
                        .color(theme.muted_ink),
                ]
                .spacing(4),
                Space::with_width(Length::Fill),
                mode_switch,
            ]
            .align_y(Alignment::Start),
            row![
                nav_arrows,
                Space::with_width(6),
                text(month_name)
                    .size(theme.scale_font(17.0))
                    .font(font_semibold())
                    .color(theme.primary_ink),
                Space::with_width(Length::Fill),
                button(
                    text("+ Add Bill")
                        .size(theme.scale_font(15.0))
                        .font(font_semibold())
                        .color(theme.primary_cta_text())
                )
                .height(Length::Fixed(42.0))
                .padding([9, 18])
                .style(theme.primary_cta_style(ctrl_r))
                .on_press(Message::OpenAddBillModal),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        ]
        .spacing(14),
        16,
        card_r,
        None,
    )
    .width(Length::Fill);

    // Precompute all day buckets for the displayed month ONCE using `occurrences_in_month`
    let mut day_buckets: [Vec<&Subscription>; 32] = std::array::from_fn(|_| Vec::new());
    for sub in subs {
        for day in occurrences_in_month(sub, cal_year, cal_month) {
            if (1..=31).contains(&day) {
                day_buckets[day as usize].push(sub);
            }
        }
    }

    let first_of_month =
        NaiveDate::from_ymd_opt(cal_year, cal_month, 1).expect("valid first of month");
    let leading_blanks = first_of_month.weekday().num_days_from_monday() as usize;
    let total_days = days_in_month(cal_year, cal_month);

    let mut weekday_header = row![].spacing(5);
    for wd in ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"] {
        weekday_header = weekday_header.push(
            container(
                text(wd)
                    .size(theme.scale_font(13.0))
                    .font(font_medium())
                    .color(theme.muted_ink),
            )
            .width(Length::Fill)
            .center_x(Length::Fill),
        );
    }

    let mut cal_rows = column![weekday_header].spacing(5);
    let mut cell_index = 0usize;
    let total_cells = (leading_blanks + total_days as usize).div_ceil(7) * 7;

    while cell_index < total_cells {
        let mut week_row = row![].spacing(5);
        for _ in 0..7 {
            if cell_index < leading_blanks || cell_index >= leading_blanks + total_days as usize {
                week_row = week_row.push(
                    container(Space::with_height(70))
                        .width(Length::Fill)
                        .height(Length::Fixed(74.0)),
                );
            } else {
                let day_num = (cell_index - leading_blanks + 1) as u32;
                let cell_date = NaiveDate::from_ymd_opt(cal_year, cal_month, day_num)
                    .map(IsoDate::from_naive)
                    .unwrap_or(today);

                let day_subs = &day_buckets[day_num as usize];

                // Crimson indicator ONLY for auto-renewing Free Trial Ending
                let has_trial_bomb = day_subs.iter().any(|s| {
                    is_trial_bomb(s)
                        && !matches!(derive_trial_fuse(s, now_utc), TrialState::Defused(_))
                });

                let center_icons: Element<'a, Message> = match day_subs.len() {
                    0 => Space::with_height(26).into(),
                    1 => {
                        let sub = day_subs[0];
                        container(brand_icon_widget(
                            sub.service_slug.as_ref().map(|s| s.as_str()),
                            sub.category,
                            sub.brand_color.to_hex().as_str(),
                            28.0,
                            theme.spec.is_light,
                        ))
                        .width(Length::Fill)
                        .center_x(Length::Fill)
                        .center_y(Length::Shrink)
                        .into()
                    }
                    _ => {
                        let mut pair = row![].spacing(4).align_y(Alignment::Center);
                        for sub in day_subs.iter().take(2) {
                            pair = pair.push(brand_icon_widget(
                                sub.service_slug.as_ref().map(|s| s.as_str()),
                                sub.category,
                                sub.brand_color.to_hex().as_str(),
                                22.0,
                                theme.spec.is_light,
                            ));
                        }
                        container(pair)
                            .width(Length::Fill)
                            .center_x(Length::Fill)
                            .center_y(Length::Shrink)
                            .into()
                    }
                };

                let is_today = cell_date == today;
                let is_selected = selected_day == Some(day_num);

                let extra_count = day_subs.len().saturating_sub(2);
                let top_right: Element<'a, Message> = if extra_count > 0 {
                    let pill_bg = if has_trial_bomb {
                        with_alpha(CRIMSON, 0.24)
                    } else if theme.spec.is_light {
                        with_alpha(GRAPHITE, 0.10)
                    } else {
                        with_alpha(PAPER, 0.14)
                    };
                    let pill_fg = if has_trial_bomb {
                        CRIMSON
                    } else {
                        theme.primary_ink
                    };
                    row![
                        if has_trial_bomb {
                            Element::from(container(Space::with_width(7).height(7)).style(|_| {
                                container::Style {
                                    background: Some(CRIMSON.into()),
                                    border: Border {
                                        radius: 4.0.into(),
                                        ..Default::default()
                                    },
                                    ..Default::default()
                                }
                            }))
                        } else {
                            Space::with_width(0).into()
                        },
                        container(
                            text(format!("+{extra_count}"))
                                .size(theme.scale_font(10.0))
                                .font(font_semibold())
                                .color(pill_fg),
                        )
                        .padding([1, 5])
                        .style(move |_| container::Style {
                            background: Some(pill_bg.into()),
                            border: Border {
                                radius: 6.0.into(),
                                ..Default::default()
                            },
                            ..Default::default()
                        }),
                    ]
                    .spacing(3)
                    .align_y(Alignment::Center)
                    .into()
                } else if has_trial_bomb {
                    container(Space::with_width(7).height(7))
                        .style(|_| container::Style {
                            background: Some(CRIMSON.into()),
                            border: Border {
                                radius: 4.0.into(),
                                ..Default::default()
                            },
                            ..Default::default()
                        })
                        .into()
                } else {
                    Space::with_width(0).into()
                };

                let day_badge: Element<'a, Message> = if is_today {
                    let is_neutral = theme.accent == GlassAccentId::ClearGlass;
                    let (badge_bg, badge_border, badge_fg) = if is_neutral {
                        (
                            theme.primary_cta_bg(),
                            theme.primary_cta_border(),
                            theme.primary_cta_text(),
                        )
                    } else {
                        (
                            theme.accent_color(),
                            theme.accent_border(),
                            theme.accent_text(),
                        )
                    };
                    container(
                        text(day_num.to_string())
                            .size(theme.scale_font(12.0))
                            .font(font_semibold())
                            .color(badge_fg),
                    )
                    .width(Length::Fixed(22.0))
                    .height(Length::Fixed(22.0))
                    .center_x(Length::Fixed(22.0))
                    .center_y(Length::Fixed(22.0))
                    .style(move |_| container::Style {
                        background: Some(badge_bg.into()),
                        border: Border {
                            color: badge_border,
                            width: 1.0,
                            radius: 11.0.into(),
                        },
                        ..Default::default()
                    })
                    .into()
                } else {
                    text(day_num.to_string())
                        .size(theme.scale_font(12.0))
                        .font(if day_subs.is_empty() {
                            font_medium()
                        } else {
                            font_semibold()
                        })
                        .color(if day_subs.is_empty() {
                            theme.muted_ink
                        } else {
                            theme.primary_ink
                        })
                        .into()
                };

                let day_content = column![
                    row![day_badge, Space::with_width(Length::Fill), top_right,]
                        .align_y(Alignment::Center),
                    container(center_icons)
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .center_x(Length::Fill)
                        .center_y(Length::Fill),
                ]
                .spacing(4);

                let is_matte =
                    theme.surface == renewpane_core::domain::settings::SurfaceStyle::CleanMatte;
                let tile_bg = if theme.spec.is_light {
                    if is_matte {
                        hex_to_color("#EAE5DC")
                    } else if day_subs.is_empty() {
                        with_alpha(hex_to_color("#FFFFFF"), 0.42)
                    } else {
                        with_alpha(hex_to_color("#FFFFFF"), 0.78)
                    }
                } else if is_matte {
                    hex_to_color("#23221F")
                } else if day_subs.is_empty() {
                    with_alpha(Color::WHITE, 0.010)
                } else {
                    with_alpha(Color::WHITE, 0.024)
                };
                let tile_hover = if theme.spec.is_light {
                    with_alpha(hex_to_color("#FFFFFF"), 0.88)
                } else {
                    with_alpha(Color::WHITE, 0.048)
                };
                let (tile_border_col, tile_border_w) = if is_selected {
                    (theme.accent_border(), 1.5)
                } else if is_today {
                    (with_alpha(theme.accent_border(), 0.78), 1.0)
                } else if has_trial_bomb {
                    (with_alpha(CRIMSON, 0.70), 1.0)
                } else if theme.spec.is_light && !is_matte {
                    (with_alpha(Color::WHITE, 0.88), 1.0)
                } else if !is_matte {
                    (with_alpha(Color::WHITE, 0.08), 1.0)
                } else {
                    (theme.hairline, 1.0)
                };

                week_row = week_row.push(
                    button(
                        container(day_content)
                            .padding(6)
                            .width(Length::Fill)
                            .height(Length::Fixed(74.0)),
                    )
                    .padding(0)
                    .width(Length::Fill)
                    .style(move |_, status| {
                        let bg = match status {
                            iced::widget::button::Status::Hovered
                            | iced::widget::button::Status::Pressed => tile_hover,
                            _ => tile_bg,
                        };
                        iced::widget::button::Style {
                            background: Some(bg.into()),
                            border: Border {
                                color: tile_border_col,
                                width: tile_border_w,
                                radius: 13.0.into(),
                            },
                            ..Default::default()
                        }
                    })
                    .on_press(Message::SelectCalendarDay(day_num)),
                );
            }
            cell_index += 1;
        }
        cal_rows = cal_rows.push(week_row);
    }

    // Selected-day summary bar so multiple bills on one day are always legible
    let selected_summary: Element<'a, Message> = if let Some(sel) = selected_day {
        if (1..=total_days).contains(&sel) {
            let list = &day_buckets[sel as usize];
            let month_short = NaiveDate::from_ymd_opt(cal_year, cal_month, sel)
                .map(|d| d.format("%b %d").to_string())
                .unwrap_or_else(|| format!("Day {sel}"));
            let msg = if list.is_empty() {
                format!("{month_short}: No bills due on this day")
            } else {
                let names: Vec<String> = list
                    .iter()
                    .take(3)
                    .map(|s| truncate_label(&s.name, 18))
                    .collect();
                let extra = if list.len() > 3 {
                    format!(" +{} more", list.len() - 3)
                } else {
                    String::new()
                };
                format!("{month_short}: {}{extra}", names.join(", "))
            };
            container(
                text(msg)
                    .size(theme.scale_font(14.0))
                    .color(theme.muted_ink),
            )
            .padding([6, 10])
            .width(Length::Fill)
            .style(segmented_well_style(theme, ctrl_r))
            .into()
        } else {
            Space::with_height(0).into()
        }
    } else {
        Space::with_height(0).into()
    };

    let calendar_card = panel_container(
        theme,
        column![
            section_label(theme, "Bills This Month"),
            cal_rows,
            selected_summary,
        ]
        .spacing(8),
        14,
        card_r,
        None,
    )
    .width(Length::Fill);

    let left_pane = column![summary_card, calendar_card]
        .spacing(12)
        .width(Length::FillPortion(60));

    // RIGHT RAIL
    // 1. Free Trial Ending Card
    let active_trials: Vec<(&Subscription, TrialState)> = subs
        .iter()
        .filter(|s| s.deleted_at.is_none())
        .filter_map(|s| match derive_trial_fuse(s, now_utc) {
            TrialState::NotTrial | TrialState::Defused(_) => None,
            st => Some((s, st)),
        })
        .collect();

    let mut trial_col = column![section_label(theme, "Free Trial Ending")].spacing(8);

    if undo_available {
        trial_col = trial_col.push(
            container(
                row![
                    text("Marked as cancelled.")
                        .size(theme.scale_font(14.0))
                        .color(theme.primary_ink),
                    Space::with_width(Length::Fill),
                    button(
                        text("Undo")
                            .size(theme.scale_font(13.0))
                            .font(font_semibold())
                            .color(GRAPHITE_950)
                    )
                    .height(Length::Fixed(34.0))
                    .padding([5, 12])
                    .style(pill_button_style(SAGE, GRAPHITE_950, small_r))
                    .on_press(Message::UndoLastDefuse),
                ]
                .align_y(Alignment::Center),
            )
            .padding(8)
            .style({
                let bg = with_alpha(SAGE, 0.22);
                move |_| container::Style {
                    background: Some(bg.into()),
                    border: Border {
                        color: SAGE,
                        width: 1.0,
                        radius: small_r.into(),
                    },
                    ..Default::default()
                }
            }),
        );
    }

    if active_trials.is_empty() {
        trial_col = trial_col.push(
            container(
                text("No free trials ending soon. Click \"+ Add Bill\" to track one.")
                    .size(theme.scale_font(14.0))
                    .color(theme.muted_ink),
            )
            .width(Length::Fill)
            .padding([8, 4])
            .center_x(Length::Fill),
        );
    } else {
        for (sub, state) in active_trials {
            let auto_renews = matches!(
                sub.cycle,
                BillingCycle::Trial {
                    auto_renews: true,
                    ..
                }
            );
            let (countdown_label, ratio) = match state {
                TrialState::EndingSoon {
                    hours_remaining, ..
                } => (
                    format!("{hours_remaining}h left"),
                    (hours_remaining as f32 / 72.0).clamp(0.08, 1.0),
                ),
                TrialState::Active { days_remaining } => (
                    format!("{days_remaining}d left"),
                    (days_remaining as f32 / 14.0).clamp(0.15, 1.0),
                ),
                TrialState::Expired { overdue_days } => (format!("+{overdue_days}d past"), 1.0),
                _ => ("".to_string(), 0.5),
            };

            let bar_col = if auto_renews { CRIMSON } else { SAGE };
            let fuse_bar = container(
                container(Space::with_height(3))
                    .width(Length::FillPortion(((ratio * 100.0) as u16).max(6)))
                    .style(move |_| container::Style {
                        background: Some(bar_col.into()),
                        ..Default::default()
                    }),
            )
            .width(Length::Fill)
            .style(move |_| container::Style {
                background: Some(with_alpha(bar_col, 0.20).into()),
                ..Default::default()
            });

            let mut btn_row = row![].spacing(6);
            if let Some(url) = &sub.cancel_url {
                btn_row = btn_row.push(
                    button(
                        text("Open Cancel Page")
                            .size(theme.scale_font(13.0))
                            .font(font_medium())
                            .color(theme.primary_ink),
                    )
                    .height(Length::Fixed(40.0))
                    .padding([8, 10])
                    .style(pill_button_style(
                        theme.recessed_well,
                        theme.primary_ink,
                        ctrl_r,
                    ))
                    .on_press(Message::OpenCancelUrl(url.as_str().to_string())),
                );
            }
            btn_row = btn_row.push(
                button(
                    text("Mark Cancelled")
                        .size(theme.scale_font(13.0))
                        .font(font_semibold())
                        .color(if auto_renews { PAPER } else { GRAPHITE_950 }),
                )
                .height(Length::Fixed(40.0))
                .padding([8, 12])
                .style(pill_button_style(
                    if auto_renews { CRIMSON } else { SAGE },
                    if auto_renews { PAPER } else { GRAPHITE_950 },
                    ctrl_r,
                ))
                .on_press(Message::DefuseTrial(sub.id)),
            );

            let badge_subtext = match &sub.cycle {
                BillingCycle::Trial {
                    auto_renews: true,
                    post_trial_amount_minor,
                    ..
                } => {
                    let price = if frost {
                        "••••".to_string()
                    } else {
                        format_minor_amount(*post_trial_amount_minor, sub.currency_code)
                    };
                    format!("{countdown_label}, renews at {price}")
                }
                BillingCycle::Trial {
                    auto_renews: false, ..
                } => format!("{countdown_label}, stops automatically"),
                _ => countdown_label,
            };

            let countdown_pill = container(
                text(badge_subtext)
                    .size(theme.scale_font(13.0))
                    .font(font_semibold())
                    .color(if auto_renews { PAPER } else { GRAPHITE_950 }),
            )
            .padding([3, 8])
            .style(move |_| container::Style {
                background: Some(bar_col.into()),
                border: Border {
                    radius: 5.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            });

            let item_bg = with_alpha(theme.recessed_well, 0.35);
            trial_col = trial_col.push(
                container(
                    column![
                        fuse_bar,
                        row![
                            brand_icon_widget(
                                sub.service_slug.as_ref().map(|s| s.as_str()),
                                sub.category,
                                sub.brand_color.to_hex().as_str(),
                                24.0,
                                theme.spec.is_light,
                            ),
                            column![
                                text(truncate_label(&sub.name, 24))
                                    .size(theme.scale_font(15.0))
                                    .font(font_medium())
                                    .color(theme.primary_ink),
                                countdown_pill,
                            ]
                            .spacing(4)
                            .width(Length::Fill),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
                        row![Space::with_width(Length::Fill), btn_row],
                    ]
                    .spacing(8),
                )
                .padding(10)
                .width(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(item_bg.into()),
                    border: Border {
                        radius: ctrl_r.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }),
            );
        }
    }

    let has_urgent_auto_renew_trial = subs.iter().any(|s| {
        is_trial_bomb(s)
            && !matches!(
                derive_trial_fuse(s, now_utc),
                TrialState::NotTrial | TrialState::Defused(_)
            )
    });
    let trial_card = panel_container(
        theme,
        trial_col,
        16,
        card_r,
        if has_urgent_auto_renew_trial {
            Some(with_alpha(CRIMSON, 0.40))
        } else {
            None
        },
    )
    .width(Length::Fill);

    // 2. Coming Up (Next 7 Days)
    let radar_items = get_next_7_days_radar(subs, today);
    let radar_limit = if show_all_radar { radar_items.len() } else { 3 };

    let mut radar_col = column![row![
        section_label(theme, "Coming Up (Next 7 Days)"),
        Space::with_width(Length::Fill),
        if radar_items.len() > 3 {
            Element::from(
                button(
                    text(if show_all_radar {
                        "Show top 3".to_string()
                    } else {
                        format!("Show all ({})", radar_items.len())
                    })
                    .size(theme.scale_font(13.0))
                    .color(theme.muted_ink),
                )
                .padding([4, 10])
                .style(pill_button_style(
                    theme.recessed_well,
                    theme.muted_ink,
                    small_r,
                ))
                .on_press(Message::ToggleShowAllRadar),
            )
        } else {
            Space::with_width(0).into()
        }
    ]
    .align_y(Alignment::Center),]
    .spacing(8);

    if radar_items.is_empty() {
        radar_col = radar_col.push(
            container(
                text("No bills due in the next 7 days.")
                    .size(theme.scale_font(14.0))
                    .color(theme.muted_ink),
            )
            .width(Length::Fill)
            .padding([8, 4])
            .center_x(Length::Fill),
        );
    } else {
        for occ in radar_items.iter().take(radar_limit) {
            let converted = convert_minor_amount(
                occ.amount_due_minor,
                occ.subscription.currency_code,
                home,
                fx,
            )
            .unwrap_or(occ.amount_due_minor);
            let when = if occ.days_away == 0 {
                "Today".to_string()
            } else if occ.days_away == 1 {
                "Tomorrow".to_string()
            } else {
                format!("in {} days", occ.days_away)
            };
            let when_badge: Element<'a, Message> = if occ.days_away <= 3 {
                container(
                    text(when)
                        .size(theme.scale_font(13.0))
                        .font(font_semibold())
                        .color(GRAPHITE),
                )
                .padding([2, 8])
                .style(|_| container::Style {
                    background: Some(AMBER.into()),
                    border: Border {
                        radius: 5.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                })
                .into()
            } else {
                text(when)
                    .size(theme.scale_font(13.0))
                    .color(theme.muted_ink)
                    .into()
            };
            let amount_label = if matches!(
                occ.subscription.cycle,
                BillingCycle::Trial {
                    auto_renews: false,
                    ..
                }
            ) {
                "Free (stops)".to_string()
            } else {
                format_value(converted, HoursUnit::Bill)
            };
            radar_col = radar_col.push(
                row![
                    brand_icon_widget(
                        occ.subscription.service_slug.as_ref().map(|s| s.as_str()),
                        occ.subscription.category,
                        occ.subscription.brand_color.to_hex().as_str(),
                        22.0,
                        theme.spec.is_light,
                    ),
                    text(truncate_label(&occ.subscription.name, 22))
                        .size(theme.scale_font(15.0))
                        .font(font_medium())
                        .color(theme.primary_ink)
                        .width(Length::Fill),
                    when_badge,
                    text(amount_label)
                        .size(theme.scale_font(15.0))
                        .font(font_semibold())
                        .color(theme.primary_ink),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            );
        }
    }

    let radar_card = panel_container(theme, radar_col, 16, card_r, None).width(Length::Fill);

    // 3. Your Bills & Subscriptions
    let mut queue_col = column![section_label(theme, "Your Bills & Subscriptions")].spacing(8);

    let visible_subs: Vec<&Subscription> = subs
        .iter()
        .filter(|s| {
            s.deleted_at.is_none() && !matches!(s.status, SubscriptionStatus::Cancelled { .. })
        })
        .collect();

    if visible_subs.is_empty() {
        queue_col = queue_col.push(
            container(
                column![
                    text("No bills added yet")
                        .size(theme.scale_font(16.0))
                        .font(font_semibold())
                        .color(theme.primary_ink),
                    text("Add your streaming, rent, utilities, or free trials to see your monthly total here.")
                        .size(theme.scale_font(14.0))
                        .color(theme.muted_ink),
                    button(
                        text("+ Add your first bill")
                            .size(theme.scale_font(15.0))
                            .font(font_semibold())
                            .color(theme.primary_cta_text())
                    )
                    .height(Length::Fixed(44.0))
                    .padding([10, 20])
                    .style(theme.primary_cta_style(ctrl_r))
                    .on_press(Message::OpenAddBillModal),
                ]
                .spacing(10)
                .align_x(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([16, 8])
            .center_x(Length::Fill),
        );
    } else {
        for (idx, sub) in visible_subs.iter().enumerate() {
            let is_queued = matches!(sub.status, SubscriptionStatus::CancelQueued { .. });
            let is_paused = matches!(sub.status, SubscriptionStatus::Paused { .. });
            let is_menu_open = expanded_sub_menu == Some(sub.id);

            let mut row_actions = row![].spacing(6).align_y(Alignment::Center);
            row_actions = row_actions.push(
                button(
                    text("Edit")
                        .size(theme.scale_font(13.0))
                        .font(font_medium())
                        .color(theme.primary_ink),
                )
                .height(Length::Fixed(34.0))
                .padding([5, 12])
                .style(pill_button_style(
                    theme.recessed_well,
                    theme.primary_ink,
                    small_r,
                ))
                .on_press(Message::OpenEditBillModal(sub.id)),
            );

            if let Some(url) = &sub.cancel_url {
                row_actions = row_actions.push(
                    button(
                        text("Cancel Page")
                            .size(theme.scale_font(13.0))
                            .font(font_medium())
                            .color(theme.primary_ink),
                    )
                    .height(Length::Fixed(34.0))
                    .padding([5, 12])
                    .style(pill_button_style(
                        theme.recessed_well,
                        theme.primary_ink,
                        small_r,
                    ))
                    .on_press(Message::OpenCancelUrl(url.as_str().to_string())),
                );
            }

            let more_fg = if is_menu_open {
                theme.accent_text()
            } else {
                theme.muted_ink
            };
            let more_btn = button(
                row![
                    text("More")
                        .size(theme.scale_font(13.0))
                        .font(font_medium())
                        .color(more_fg),
                    chevron_svg(
                        if is_menu_open {
                            ChevronDir::Up
                        } else {
                            ChevronDir::Down
                        },
                        more_fg,
                        11.0,
                    ),
                ]
                .spacing(5)
                .align_y(Alignment::Center),
            )
            .height(Length::Fixed(34.0))
            .padding([5, 12]);
            let more_btn = if is_menu_open {
                more_btn.style(theme.active_pill_style(small_r))
            } else {
                more_btn.style(pill_button_style(
                    theme.recessed_well,
                    theme.muted_ink,
                    small_r,
                ))
            };
            row_actions = row_actions.push(more_btn.on_press(Message::ToggleSubMoreMenu(sub.id)));

            let mut overflow_row: Option<Element<'a, Message>> = None;
            if is_menu_open {
                let mut secondary_actions = row![].spacing(6).align_y(Alignment::Center);
                if is_queued {
                    let done_bg = Color::from_rgb8(0x8C, 0xA8, 0x88);
                    secondary_actions = secondary_actions.push(
                        button(
                            text("Mark Cancelled")
                                .size(theme.scale_font(13.0))
                                .font(font_semibold())
                                .color(GRAPHITE_950),
                        )
                        .height(Length::Fixed(32.0))
                        .padding([4, 10])
                        .style(move |_, status| {
                            let factor = match status {
                                iced::widget::button::Status::Hovered => 0.92,
                                iced::widget::button::Status::Pressed => 0.85,
                                _ => 1.0,
                            };
                            let bg = Color {
                                r: (done_bg.r * factor).clamp(0.0, 1.0),
                                g: (done_bg.g * factor).clamp(0.0, 1.0),
                                b: (done_bg.b * factor).clamp(0.0, 1.0),
                                a: 1.0,
                            };
                            iced::widget::button::Style {
                                background: Some(bg.into()),
                                text_color: GRAPHITE_950,
                                border: Border {
                                    color: SAGE,
                                    width: 1.0,
                                    radius: small_r.into(),
                                },
                                ..Default::default()
                            }
                        })
                        .on_press(Message::MarkCancelled(sub.id)),
                    );
                } else {
                    secondary_actions = secondary_actions.push(
                        button(
                            text("Plan to Cancel")
                                .size(theme.scale_font(13.0))
                                .font(font_medium())
                                .color(theme.primary_ink),
                        )
                        .height(Length::Fixed(32.0))
                        .padding([4, 10])
                        .style(pill_button_style(
                            theme.recessed_well,
                            theme.primary_ink,
                            small_r,
                        ))
                        .on_press(Message::QueueCancel(sub.id)),
                    );
                }

                secondary_actions = secondary_actions.push(
                    button(
                        text(if is_paused { "Resume" } else { "Pause" })
                            .size(theme.scale_font(13.0))
                            .color(theme.muted_ink),
                    )
                    .height(Length::Fixed(32.0))
                    .padding([4, 10])
                    .style(pill_button_style(
                        theme.recessed_well,
                        theme.muted_ink,
                        small_r,
                    ))
                    .on_press(Message::TogglePause(sub.id)),
                );

                let del_idle_bg = theme.recessed_well;
                let del_idle_fg = theme.muted_ink;
                secondary_actions = secondary_actions.push(
                    button(
                        text("Remove")
                            .size(theme.scale_font(13.0))
                            .font(font_medium()),
                    )
                    .height(Length::Fixed(32.0))
                    .padding([4, 10])
                    .style(move |_, status| {
                        let (bg, fg) = match status {
                            iced::widget::button::Status::Hovered
                            | iced::widget::button::Status::Pressed => (CRIMSON, PAPER),
                            _ => (del_idle_bg, del_idle_fg),
                        };
                        iced::widget::button::Style {
                            background: Some(bg.into()),
                            text_color: fg,
                            border: Border {
                                color: with_alpha(GRAPHITE, 0.14),
                                width: 1.0,
                                radius: small_r.into(),
                            },
                            ..Default::default()
                        }
                    })
                    .on_press(Message::DeleteSubscription(sub.id)),
                );

                overflow_row = Some(secondary_actions.into());
            }

            let price_str = if frost {
                match &sub.cycle {
                    BillingCycle::Trial {
                        auto_renews: true, ..
                    } => "Free now, then ••••".to_string(),
                    BillingCycle::Trial {
                        auto_renews: false, ..
                    } => "Free trial".to_string(),
                    _ => "••••".to_string(),
                }
            } else {
                match &sub.cycle {
                    BillingCycle::Trial {
                        auto_renews: true,
                        post_trial_amount_minor,
                        ..
                    } => format!(
                        "Free now, then {}",
                        format_minor_amount(*post_trial_amount_minor, sub.currency_code)
                    ),
                    BillingCycle::Trial {
                        auto_renews: false, ..
                    } => "Free trial".to_string(),
                    _ => format_minor_amount(sub.amount_minor, sub.currency_code),
                }
            };

            let sched_str = schedule_summary(&sub.cycle);
            let subtitle_elem: Element<'a, Message> = if is_queued {
                row![
                    text(format!("{price_str}, {sched_str}"))
                        .size(theme.scale_font(13.0))
                        .color(theme.muted_ink),
                    container(
                        text("Planned to cancel")
                            .size(theme.scale_font(12.0))
                            .font(font_semibold())
                            .color(GRAPHITE),
                    )
                    .padding([1, 6])
                    .style(|_| container::Style {
                        background: Some(AMBER.into()),
                        border: Border {
                            radius: 4.0.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    }),
                ]
                .spacing(6)
                .align_y(Alignment::Center)
                .into()
            } else if is_paused {
                text(format!("{price_str}, {sched_str} (Paused)"))
                    .size(theme.scale_font(13.0))
                    .color(theme.muted_ink)
                    .into()
            } else {
                text(format!("{price_str}, {sched_str}"))
                    .size(theme.scale_font(13.0))
                    .color(theme.muted_ink)
                    .into()
            };

            if idx > 0 {
                let sep_c = scale_alpha(theme.hairline, 0.65);
                queue_col =
                    queue_col.push(container(Space::with_height(1)).width(Length::Fill).style(
                        move |_| container::Style {
                            background: Some(sep_c.into()),
                            ..Default::default()
                        },
                    ));
            }

            let mut item_col = column![
                row![
                    brand_icon_widget(
                        sub.service_slug.as_ref().map(|s| s.as_str()),
                        sub.category,
                        sub.brand_color.to_hex().as_str(),
                        24.0,
                        theme.spec.is_light,
                    ),
                    column![
                        text(truncate_label(&sub.name, 28))
                            .size(theme.scale_font(15.0))
                            .font(font_medium())
                            .color(theme.primary_ink),
                        subtitle_elem,
                    ]
                    .spacing(2)
                    .width(Length::Fill),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
                row_actions,
            ]
            .spacing(6);
            if let Some(extra) = overflow_row {
                item_col = item_col.push(extra);
            }
            queue_col = queue_col.push(container(item_col).padding([6, 0]));
        }
    }

    let queue_card = panel_container(
        theme,
        scrollable(
            container(queue_col)
                .padding(Padding {
                    top: 0.0,
                    right: 12.0,
                    bottom: 4.0,
                    left: 0.0,
                })
                .width(Length::Fill),
        )
        .direction(slim_vertical_direction())
        .style(slim_scrollable_style(theme))
        .height(Length::Fill),
        16,
        card_r,
        None,
    )
    .width(Length::Fill)
    .height(Length::Fill);

    let active_sample_count = subs
        .iter()
        .filter(|s| {
            s.deleted_at.is_none() && renewpane_core::domain::samples::is_sample_bill(&s.id)
        })
        .count();

    let sample_banner: Option<Element<'a, Message>> = if active_sample_count > 0 {
        let label = if active_sample_count == 1 {
            "You are looking at 1 sample bill.".to_string()
        } else {
            format!("You are looking at {active_sample_count} sample bills.")
        };
        let bg = with_alpha(theme.recessed_well, 0.72);
        let border_col = theme.hairline;
        Some(
            container(
                row![
                    text(label)
                        .size(theme.scale_font(14.0))
                        .font(font_medium())
                        .color(theme.primary_ink),
                    Space::with_width(Length::Fill),
                    button(
                        text("Clear samples")
                            .size(theme.scale_font(13.0))
                            .font(font_semibold())
                            .color(theme.primary_ink)
                    )
                    .height(Length::Fixed(34.0))
                    .padding([5, 12])
                    .style(pill_button_style(
                        theme.recessed_well,
                        theme.primary_ink,
                        small_r,
                    ))
                    .on_press(Message::ClearSampleBills),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            )
            .padding([10, 14])
            .width(Length::Fill)
            .style(move |_| container::Style {
                background: Some(bg.into()),
                border: Border {
                    color: border_col,
                    width: 1.0,
                    radius: card_r.into(),
                },
                ..Default::default()
            })
            .into(),
        )
    } else {
        None
    };

    let mut right_rail_col = column![trial_card].spacing(14);
    if let Some(banner) = sample_banner {
        right_rail_col = right_rail_col.push(banner);
    }
    let right_rail = right_rail_col
        .push(radar_card)
        .push(queue_card)
        .width(Length::FillPortion(40))
        .height(Length::Fill);

    container(row![left_pane, right_rail].spacing(16).height(Length::Fill))
        .padding(16)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}
