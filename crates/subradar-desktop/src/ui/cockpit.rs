use chrono::{Datelike, NaiveDate, Utc};
use iced::widget::{button, column, container, row, scrollable, text, Space};
use iced::{Alignment, Border, Color, Element, Length, Padding};
use subradar_core::catalog::services::CatalogRegistry;
use subradar_core::domain::billing_math::{
    compute_committed_monthly_total_minor, compute_committed_yearly_total_minor, days_in_month,
    format_hours_of_work, get_next_7_days_radar, get_next_billing_date, is_committed_subscription,
    to_hours_of_work, HoursUnit,
};
use subradar_core::domain::ids::{IsoDate, MinorUnitAmount};
use subradar_core::domain::settings::UserSettings;
use subradar_core::domain::subscription::{BillingCycle, Subscription, SubscriptionStatus};
use subradar_core::domain::trial_fuse::{derive_trial_fuse, TrialState};
use subradar_core::fx::convert::{convert_minor_amount, format_minor_amount, FxRateSnapshot};

use crate::message::Message;
use crate::theme::palette::{
    scale_alpha, with_alpha, AMBER, CRIMSON, GRAPHITE, GRAPHITE_950, PAPER, SAGE,
};
use crate::theme::presets::ResolvedTheme;
use crate::ui::gliding_capsule::{gliding_item_button_style, GlidingCapsuleGroup};
use crate::ui::{
    ascii_divider, brand_icon_widget, derive_monogram, font_medium, font_semibold, panel_container,
    pill_button_style, segmented_well_style, slim_scrollable_style, slim_vertical_direction,
};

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
    reduced_motion: bool,
) -> Element<'a, Message> {
    let now_utc = Utc::now();
    let today = IsoDate::from_naive(now_utc.date_naive());
    let home = settings.synced.home_currency;
    let monthly_minor = compute_committed_monthly_total_minor(subs, home, fx);
    let yearly_minor = compute_committed_yearly_total_minor(subs, home, fx);

    let hours_mode = settings.synced.hours_of_work.enabled;
    let hourly_rate = settings.synced.hours_of_work.hourly_rate_minor;

    let format_value = |minor: MinorUnitAmount, unit: HoursUnit| -> String {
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
            .font(font_medium()),
    )
    .padding([5, 12])
    .style(gliding_item_button_style(
        if !hours_mode {
            theme.accent_text()
        } else {
            theme.muted_ink
        },
        theme.primary_ink,
    ))
    .on_press(Message::ToggleHoursMode);

    let hours_btn = button(
        text("Hours")
            .size(theme.scale_font(14.0))
            .font(font_medium()),
    )
    .padding([5, 12])
    .style(gliding_item_button_style(
        if hours_mode {
            theme.accent_text()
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
                    .padding([4, 11])
                    .style(gliding_item_button_style(
                        theme.primary_ink,
                        theme.accent_text()
                    ))
                    .on_press(Message::PrevMonth),
                button(text(">").size(theme.scale_font(15.0)).font(font_semibold()))
                    .padding([4, 11])
                    .style(gliding_item_button_style(
                        theme.primary_ink,
                        theme.accent_text()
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

    let summary_card = panel_container(
        theme,
        column![
            row![
                column![
                    text("MONTHLY BURN")
                        .size(theme.scale_font(13.0))
                        .font(font_semibold())
                        .color(theme.muted_ink),
                    text(format_value(monthly_minor, HoursUnit::Month))
                        .size(theme.scale_font(36.0))
                        .font(font_semibold())
                        .color(theme.primary_ink),
                ]
                .spacing(4),
                Space::with_width(28),
                column![
                    text("YEARLY PROJECTION")
                        .size(theme.scale_font(13.0))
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
                    .size(theme.scale_font(16.0))
                    .font(font_semibold())
                    .color(theme.primary_ink),
                Space::with_width(Length::Fill),
                button(
                    text("+ Add Services")
                        .size(theme.scale_font(14.0))
                        .font(font_semibold())
                        .color(theme.accent_text())
                )
                .padding([7, 14])
                .style(theme.active_pill_style(ctrl_r))
                .on_press(Message::ToggleLogoShelf),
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

    // Monthly Logo Calendar (Layer 1 Well)
    let first_of_month =
        NaiveDate::from_ymd_opt(cal_year, cal_month, 1).expect("valid first of month");
    let leading_blanks = first_of_month.weekday().num_days_from_monday() as usize;
    let total_days = days_in_month(cal_year, cal_month);

    let mut weekday_header = row![].spacing(4);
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

    let mut cal_rows = column![weekday_header].spacing(4);
    let mut cell_index = 0usize;
    let total_cells = (leading_blanks + total_days as usize).div_ceil(7) * 7;

    while cell_index < total_cells {
        let mut week_row = row![].spacing(4);
        for _ in 0..7 {
            if cell_index < leading_blanks || cell_index >= leading_blanks + total_days as usize {
                week_row = week_row.push(
                    container(Space::with_height(70))
                        .width(Length::Fill)
                        .height(Length::Fixed(76.0)),
                );
            } else {
                let day_num = (cell_index - leading_blanks + 1) as u32;
                let cell_date = NaiveDate::from_ymd_opt(cal_year, cal_month, day_num)
                    .map(IsoDate::from_naive)
                    .unwrap_or(today);

                let day_subs: Vec<&Subscription> = subs
                    .iter()
                    .filter(|s| {
                        is_committed_subscription(s)
                            && get_next_billing_date(&s.cycle, cell_date) == cell_date
                    })
                    .collect();

                let has_trial_bomb = day_subs.iter().any(|s| {
                    matches!(s.cycle, BillingCycle::Trial { .. })
                        && !matches!(derive_trial_fuse(s, now_utc), TrialState::Defused(_))
                });

                let mut icons_row = row![].spacing(4).align_y(Alignment::Center);
                for sub in day_subs.iter().take(3) {
                    let monogram = sub
                        .service_slug
                        .as_ref()
                        .and_then(|sl| CatalogRegistry::embedded_static().find_by_slug(sl.as_str()))
                        .map(|c| c.monogram.as_str())
                        .unwrap_or("S");
                    icons_row = icons_row.push(brand_icon_widget(
                        sub.service_slug.as_ref().map(|s| s.as_str()),
                        sub.brand_color.to_hex().as_str(),
                        monogram,
                        20.0,
                        theme.spec.is_light,
                    ));
                }
                if day_subs.len() > 3 {
                    icons_row = icons_row.push(
                        text(format!("+{}", day_subs.len() - 3))
                            .size(theme.scale_font(13.0))
                            .color(theme.muted_ink),
                    );
                }

                let is_today = cell_date == today;
                let is_selected = selected_day == Some(day_num);

                let bomb_dot: Element<'a, Message> = if has_trial_bomb {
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
                    let badge_bg = theme.accent_color();
                    let badge_border = theme.accent_border();
                    container(
                        text(day_num.to_string())
                            .size(theme.scale_font(13.0))
                            .font(font_semibold())
                            .color(theme.accent_text()),
                    )
                    .width(Length::Fixed(24.0))
                    .height(Length::Fixed(24.0))
                    .center_x(Length::Fixed(24.0))
                    .center_y(Length::Fixed(24.0))
                    .style(move |_| container::Style {
                        background: Some(badge_bg.into()),
                        border: Border {
                            color: badge_border,
                            width: 1.0,
                            radius: 12.0.into(),
                        },
                        ..Default::default()
                    })
                    .into()
                } else {
                    text(day_num.to_string())
                        .size(theme.scale_font(13.0))
                        .font(font_medium())
                        .color(theme.muted_ink)
                        .into()
                };

                let day_content = column![
                    row![day_badge, Space::with_width(Length::Fill), bomb_dot,]
                        .align_y(Alignment::Center),
                    Space::with_height(Length::Fill),
                    icons_row,
                ]
                .spacing(4);

                let tile_bg = with_alpha(theme.recessed_well, 0.55);
                let tile_hover = with_alpha(theme.recessed_well, 0.85);
                let (tile_border_col, tile_border_w) = if is_selected {
                    (theme.accent_border(), 1.5)
                } else if is_today {
                    (with_alpha(theme.accent_border(), 0.65), 1.0)
                } else if has_trial_bomb {
                    (with_alpha(CRIMSON, 0.55), 1.0)
                } else {
                    (theme.hairline, 1.0)
                };

                week_row = week_row.push(
                    button(
                        container(day_content)
                            .padding(6)
                            .width(Length::Fill)
                            .height(Length::Fixed(76.0)),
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
                                radius: ctrl_r.into(),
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

    let calendar_card = panel_container(
        theme,
        column![
            ascii_divider(theme, "MONTHLY LOGO CALENDAR", settings.ascii_mode),
            cal_rows,
        ]
        .spacing(10),
        16,
        card_r,
        None,
    )
    .width(Length::Fill);

    let left_pane = column![summary_card, calendar_card]
        .spacing(14)
        .width(Length::FillPortion(60));

    // RIGHT RAIL
    // 1. Trial Bombs Card
    let active_trials: Vec<(&Subscription, TrialState)> = subs
        .iter()
        .filter(|s| s.deleted_at.is_none())
        .filter_map(|s| match derive_trial_fuse(s, now_utc) {
            TrialState::NotTrial | TrialState::Defused(_) => None,
            st => Some((s, st)),
        })
        .collect();

    let mut trial_col =
        column![ascii_divider(theme, "TRIAL BOMBS", settings.ascii_mode),].spacing(8);

    if undo_available {
        trial_col = trial_col.push(
            container(
                row![
                    text("Trial defused.")
                        .size(theme.scale_font(14.0))
                        .color(theme.primary_ink),
                    Space::with_width(Length::Fill),
                    button(
                        text("Undo (Ctrl+Z)")
                            .size(theme.scale_font(13.0))
                            .font(font_semibold())
                            .color(GRAPHITE_950)
                    )
                    .padding([5, 10])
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
                column![
                    text("—")
                        .size(theme.scale_font(15.0))
                        .color(theme.muted_ink),
                    text("No active trial bombs. Add one with Ctrl+K (e.g. \"Adobe 7d trial\").")
                        .size(theme.scale_font(14.0))
                        .color(theme.muted_ink),
                ]
                .spacing(4)
                .align_x(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([8, 4])
            .center_x(Length::Fill),
        );
    } else {
        for (sub, state) in active_trials {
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
                TrialState::Expired { overdue_days } => (format!("+{overdue_days}d overdue"), 1.0),
                _ => ("".to_string(), 0.5),
            };

            let fuse_bar = container(
                container(Space::with_height(3))
                    .width(Length::FillPortion(((ratio * 100.0) as u16).max(6)))
                    .style(|_| container::Style {
                        background: Some(CRIMSON.into()),
                        ..Default::default()
                    }),
            )
            .width(Length::Fill)
            .style({
                let bg = with_alpha(CRIMSON, 0.20);
                move |_| container::Style {
                    background: Some(bg.into()),
                    ..Default::default()
                }
            });

            let mut btn_row = row![].spacing(6);
            if let Some(url) = &sub.cancel_url {
                btn_row = btn_row.push(
                    button(
                        text("Cancel URL")
                            .size(theme.scale_font(13.0))
                            .font(font_medium())
                            .color(theme.primary_ink),
                    )
                    .height(Length::Fixed(36.0))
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
                    text("Defuse")
                        .size(theme.scale_font(14.0))
                        .font(font_semibold())
                        .color(PAPER),
                )
                .height(Length::Fixed(36.0))
                .padding([8, 14])
                .style(pill_button_style(CRIMSON, PAPER, ctrl_r))
                .on_press(Message::DefuseTrial(sub.id)),
            );

            let countdown_pill = container(
                text(countdown_label)
                    .size(theme.scale_font(13.0))
                    .font(font_semibold())
                    .color(PAPER),
            )
            .padding([2, 8])
            .style(|_| container::Style {
                background: Some(CRIMSON.into()),
                border: Border {
                    radius: 5.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            });

            let mono = derive_monogram(&sub.name);
            let item_bg = with_alpha(theme.recessed_well, 0.35);
            trial_col = trial_col.push(
                container(
                    column![
                        fuse_bar,
                        row![
                            brand_icon_widget(
                                sub.service_slug.as_ref().map(|s| s.as_str()),
                                sub.brand_color.to_hex().as_str(),
                                &mono,
                                22.0,
                                theme.spec.is_light,
                            ),
                            column![
                                text(&sub.name)
                                    .size(theme.scale_font(15.0))
                                    .font(font_medium())
                                    .color(theme.primary_ink),
                                countdown_pill,
                            ]
                            .spacing(4),
                            Space::with_width(Length::Fill),
                            btn_row,
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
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

    let has_active_trials = subs.iter().any(|s| {
        s.deleted_at.is_none()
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
        if has_active_trials {
            Some(with_alpha(CRIMSON, 0.40))
        } else {
            None
        },
    )
    .width(Length::Fill);

    // 2. Next 7 Days Radar
    let radar_items = get_next_7_days_radar(subs, today);
    let radar_limit = if show_all_radar { radar_items.len() } else { 3 };

    let mut radar_col = column![row![
        ascii_divider(theme, "NEXT 7 DAYS RADAR", settings.ascii_mode),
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
                .padding([3, 8])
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
                column![
                    text("—")
                        .size(theme.scale_font(15.0))
                        .color(theme.muted_ink),
                    text("No renewals due in the next 7 days.")
                        .size(theme.scale_font(14.0))
                        .color(theme.muted_ink),
                ]
                .spacing(4)
                .align_x(Alignment::Center),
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
            } else {
                format!("in {}d", occ.days_away)
            };
            let when_badge: Element<'a, Message> = if occ.days_away <= 3 {
                container(
                    text(when)
                        .size(theme.scale_font(13.0))
                        .font(font_semibold())
                        .color(GRAPHITE),
                )
                .padding([2, 7])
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
            let mono = derive_monogram(&occ.subscription.name);
            radar_col = radar_col.push(
                row![
                    brand_icon_widget(
                        occ.subscription.service_slug.as_ref().map(|s| s.as_str()),
                        occ.subscription.brand_color.to_hex().as_str(),
                        &mono,
                        20.0,
                        theme.spec.is_light,
                    ),
                    text(&occ.subscription.name)
                        .size(theme.scale_font(15.0))
                        .font(font_medium())
                        .color(theme.primary_ink)
                        .width(Length::Fill),
                    when_badge,
                    text(format_value(converted, HoursUnit::Bill))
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

    // 3. Cancel Queue & Active Subscriptions
    let mut queue_col = column![ascii_divider(
        theme,
        "CANCEL QUEUE & ACTIVE",
        settings.ascii_mode
    ),]
    .spacing(8);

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
                    text("—")
                        .size(theme.scale_font(15.0))
                        .color(theme.muted_ink),
                    text("Use Ctrl+K or Add Services to track bills.")
                        .size(theme.scale_font(14.0))
                        .color(theme.muted_ink),
                ]
                .spacing(4)
                .align_x(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([12, 4])
            .center_x(Length::Fill),
        );
    } else {
        for (idx, sub) in visible_subs.iter().take(12).enumerate() {
            let is_queued = matches!(sub.status, SubscriptionStatus::CancelQueued { .. });
            let is_paused = matches!(sub.status, SubscriptionStatus::Paused { .. });

            let mut row_actions = row![].spacing(4).align_y(Alignment::Center);
            if let Some(url) = &sub.cancel_url {
                row_actions = row_actions.push(
                    button(
                        text("Cancel ↗")
                            .size(theme.scale_font(13.0))
                            .font(font_medium())
                            .color(theme.primary_ink)
                            .width(Length::Fill)
                            .align_x(iced::alignment::Horizontal::Center),
                    )
                    .padding([4, 0])
                    .width(Length::Fixed(72.0))
                    .style(pill_button_style(
                        theme.recessed_well,
                        theme.primary_ink,
                        small_r,
                    ))
                    .on_press(Message::OpenCancelUrl(url.as_str().to_string())),
                );
            } else {
                row_actions = row_actions.push(Space::with_width(Length::Fixed(72.0)));
            }
            if is_queued {
                let done_bg = Color::from_rgb8(0x8C, 0xA8, 0x88);
                row_actions = row_actions.push(
                    button(
                        text("Done")
                            .size(theme.scale_font(13.0))
                            .font(font_semibold())
                            .color(GRAPHITE_950)
                            .width(Length::Fill)
                            .align_x(iced::alignment::Horizontal::Center),
                    )
                    .padding([4, 0])
                    .width(Length::Fixed(58.0))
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
                row_actions = row_actions.push(
                    button(
                        text("Queue")
                            .size(theme.scale_font(13.0))
                            .font(font_medium())
                            .color(theme.primary_ink)
                            .width(Length::Fill)
                            .align_x(iced::alignment::Horizontal::Center),
                    )
                    .padding([4, 0])
                    .width(Length::Fixed(58.0))
                    .style(pill_button_style(
                        theme.recessed_well,
                        theme.primary_ink,
                        small_r,
                    ))
                    .on_press(Message::QueueCancel(sub.id)),
                );
            }
            row_actions = row_actions.push(
                button(
                    text(if is_paused { "Resume" } else { "Pause" })
                        .size(theme.scale_font(13.0))
                        .color(theme.muted_ink)
                        .width(Length::Fill)
                        .align_x(iced::alignment::Horizontal::Center),
                )
                .padding([4, 0])
                .width(Length::Fixed(62.0))
                .style(pill_button_style(
                    theme.recessed_well,
                    theme.muted_ink,
                    small_r,
                ))
                .on_press(Message::TogglePause(sub.id)),
            );
            let del_idle_bg = theme.recessed_well;
            let del_idle_fg = theme.muted_ink;
            row_actions = row_actions.push(
                button(
                    text("×")
                        .size(theme.scale_font(14.0))
                        .width(Length::Fill)
                        .align_x(iced::alignment::Horizontal::Center),
                )
                .padding([3, 0])
                .width(Length::Fixed(28.0))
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
                            color: with_alpha(GRAPHITE, 0.12),
                            width: 1.0,
                            radius: small_r.into(),
                        },
                        ..Default::default()
                    }
                })
                .on_press(Message::DeleteSubscription(sub.id)),
            );

            let price_str = format_minor_amount(sub.amount_minor, sub.currency_code);
            let subtitle_elem: Element<'a, Message> = if is_queued {
                row![
                    text(price_str)
                        .size(theme.scale_font(13.0))
                        .color(theme.muted_ink),
                    container(
                        text("Queued")
                            .size(theme.scale_font(13.0))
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
                text(format!("{price_str} · Paused"))
                    .size(theme.scale_font(13.0))
                    .color(theme.muted_ink)
                    .into()
            } else {
                text(price_str)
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

            let mono = derive_monogram(&sub.name);
            queue_col = queue_col.push(
                container(
                    row![
                        brand_icon_widget(
                            sub.service_slug.as_ref().map(|s| s.as_str()),
                            sub.brand_color.to_hex().as_str(),
                            &mono,
                            22.0,
                            theme.spec.is_light,
                        ),
                        column![
                            text(&sub.name)
                                .size(theme.scale_font(15.0))
                                .font(font_medium())
                                .color(theme.primary_ink),
                            subtitle_elem,
                        ]
                        .spacing(2)
                        .width(Length::Fill),
                        row_actions,
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .padding([6, 0]),
            );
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

    let right_rail = column![trial_card, radar_card, queue_card]
        .spacing(14)
        .width(Length::FillPortion(40))
        .height(Length::Fill);

    container(row![left_pane, right_rail].spacing(16).height(Length::Fill))
        .padding(16)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}
