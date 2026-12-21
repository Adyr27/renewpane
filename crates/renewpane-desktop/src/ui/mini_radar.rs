use chrono::Local;
use iced::widget::{button, column, container, row, text, text_input, Space};
use iced::{Alignment, Border, Element, Length};
use renewpane_core::domain::billing_math::{
    compute_committed_monthly_total_minor, format_hours_of_work, get_next_7_days_radar,
    to_hours_of_work, HoursUnit,
};
use renewpane_core::domain::ids::IsoDate;
use renewpane_core::domain::settings::UserSettings;
use renewpane_core::domain::subscription::{BillingCycle, Subscription};
use renewpane_core::fx::convert::{convert_minor_amount, format_minor_amount, FxRateSnapshot};

use crate::glass::uniforms::GlassElevation;
use crate::message::Message;
use crate::theme::palette::{AMBER, CRIMSON, GRAPHITE, GRAPHITE_950, PAPER, SAGE};
use crate::theme::presets::ResolvedTheme;
use crate::ui::{
    brand_icon_widget, eclipse_fold_svg, font_medium, font_semibold, glass_card,
    glass_text_input_style, pill_button_style,
};

pub fn view_mini_radar<'a>(
    theme: &ResolvedTheme,
    settings: &UserSettings,
    subs: &'a [Subscription],
    fx: &FxRateSnapshot,
    quick_input: &'a str,
) -> Element<'a, Message> {
    let today = IsoDate::from_naive(Local::now().date_naive());
    let home = settings.synced.home_currency;
    let monthly = compute_committed_monthly_total_minor(subs, home, fx);

    let frost = settings.privacy_frost;
    let total_str = if frost {
        "••••".to_string()
    } else if settings.synced.hours_of_work.enabled {
        if let Some(rate) = settings.synced.hours_of_work.hourly_rate_minor {
            format_hours_of_work(to_hours_of_work(monthly, rate), HoursUnit::Month)
        } else {
            format_minor_amount(monthly, home)
        }
    } else {
        format_minor_amount(monthly, home)
    };

    let ctrl_r = theme.control_radius();
    let well_r = theme.well_radius();
    let small_r = (ctrl_r * 0.75).round();

    let header = row![
        eclipse_fold_svg(theme.spec.is_light, 22.0),
        text("Renewpane")
            .size(theme.scale_font(16.0))
            .font(font_semibold())
            .color(theme.primary_ink),
        Space::with_width(Length::Fill),
        text(total_str)
            .size(theme.scale_font(16.0))
            .font(font_semibold())
            .color(theme.primary_ink),
        button(
            text("Full View")
                .size(theme.scale_font(14.0))
                .font(font_medium())
                .color(theme.accent_text())
        )
        .padding([6, 12])
        .style(theme.active_pill_style(ctrl_r))
        .on_press(Message::ToggleMiniRadarMode),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let quick = text_input("Quick add: Netflix 15.99 monthly...", quick_input)
        .on_input(Message::QuickInputChanged)
        .on_submit(Message::QuickInputSubmit)
        .size(theme.scale_font(15.0))
        .padding([7, 12])
        .style(glass_text_input_style(theme));

    let urgent = get_next_7_days_radar(subs, today);
    let mut rows = column![].spacing(8);
    if urgent.is_empty() {
        rows = rows.push(
            text("All clear for the next 7 days.")
                .size(theme.scale_font(14.0))
                .color(theme.muted_ink),
        );
    } else {
        for occ in urgent.iter().take(5) {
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
            let is_trial = matches!(occ.subscription.cycle, BillingCycle::Trial { .. });
            let price_text = if matches!(
                occ.subscription.cycle,
                BillingCycle::Trial {
                    auto_renews: false,
                    ..
                }
            ) {
                text("Free (stops)")
                    .size(theme.scale_font(13.0))
                    .font(font_medium())
                    .color(theme.muted_ink)
            } else {
                text(if frost {
                    "••••".to_string()
                } else {
                    format_minor_amount(converted, home)
                })
                .size(theme.scale_font(13.0))
                .font(font_medium())
                .color(theme.primary_ink)
            };
            let mut meta_row = row![].spacing(8).align_y(Alignment::Center);
            if let BillingCycle::Trial { auto_renews, .. } = occ.subscription.cycle {
                let (bg, fg, label) = if auto_renews {
                    let badge_txt = if occ.days_away == 0 {
                        "Free Trial (Today)".to_string()
                    } else if occ.days_away == 1 {
                        "Free Trial (Tomorrow)".to_string()
                    } else {
                        format!("Free Trial ({}d)", occ.days_away)
                    };
                    (CRIMSON, PAPER, badge_txt)
                } else {
                    (SAGE, GRAPHITE_950, format!("Free Trial ({when})"))
                };
                meta_row = meta_row
                    .push(
                        container(
                            text(label)
                                .size(theme.scale_font(13.0))
                                .font(font_semibold())
                                .color(fg),
                        )
                        .padding([2, 7])
                        .style(move |_| container::Style {
                            background: Some(bg.into()),
                            border: Border {
                                radius: 5.0.into(),
                                ..Default::default()
                            },
                            ..Default::default()
                        }),
                    )
                    .push(price_text);
            } else {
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
                meta_row = meta_row.push(when_badge).push(price_text);
            }
            let _ = is_trial;
            let mut r = row![
                brand_icon_widget(
                    occ.subscription.service_slug.as_ref().map(|s| s.as_str()),
                    occ.subscription.category,
                    occ.subscription.brand_color.to_hex().as_str(),
                    22.0,
                    theme.spec.is_light,
                ),
                column![
                    text(&occ.subscription.name)
                        .size(theme.scale_font(15.0))
                        .font(font_medium())
                        .color(theme.primary_ink),
                    meta_row,
                ]
                .spacing(4)
                .width(Length::Fill),
            ]
            .spacing(10)
            .align_y(Alignment::Center);

            if let Some(url) = &occ.subscription.cancel_url {
                r = r.push(
                    button(
                        text("Cancel Page")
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
                    .on_press(Message::OpenCancelUrl(url.as_str().to_string())),
                );
            }
            rows = rows.push(glass_card(
                theme,
                r,
                [9, 12],
                well_r,
                GlassElevation::Surface,
                None,
            ));
        }
    }

    let footer = row![
        text(format!("Shortcut: {}", settings.global_hotkey))
            .size(theme.scale_font(13.0))
            .color(theme.muted_ink),
        Space::with_width(Length::Fill),
        text(if urgent.is_empty() {
            "All Clear".to_string()
        } else {
            format!("{} due soon", urgent.len())
        })
        .size(theme.scale_font(13.0))
        .color(theme.muted_ink),
    ];

    container(
        column![
            header,
            quick,
            rows,
            Space::with_height(Length::Fill),
            footer
        ]
        .spacing(12),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .padding(16)
    .into()
}
