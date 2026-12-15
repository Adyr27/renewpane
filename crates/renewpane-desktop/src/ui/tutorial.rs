use iced::widget::{button, column, container, row, scrollable, text, text_input, Space};
use iced::{Alignment, Border, Element, Length, Padding};
use renewpane_core::catalog::services::CatalogRegistry;
use renewpane_core::domain::settings::{
    GlassAccentId, GlassPresetId, OnboardingStep, UserSettings,
};
use renewpane_core::fx::currencies::{CurrencyInfo, CURRENCIES};

use crate::glass::uniforms::{GlassCardUniforms, GlassElevation};
use crate::message::Message;
use crate::theme::palette::{hex_to_color, with_alpha, GRAPHITE, GRAPHITE_950, PAPER};
use crate::theme::presets::ResolvedTheme;
use crate::ui::{
    font_medium, font_semibold, glass_card, glass_text_input_style, pill_button_style,
    slim_scrollable_style, slim_vertical_direction,
};

pub fn popular_currencies() -> Vec<&'static CurrencyInfo> {
    let mut ranked: Vec<&'static CurrencyInfo> = CURRENCIES
        .iter()
        .filter(|c| c.popular_rank.is_some_and(|r| r <= 8))
        .collect();
    ranked.sort_by_key(|c| c.popular_rank.unwrap_or(u8::MAX));
    ranked.truncate(8);
    ranked
}

pub fn filter_currencies(query: &str) -> Vec<&'static CurrencyInfo> {
    let q = query.trim().to_ascii_lowercase();
    CURRENCIES
        .iter()
        .filter(|c| {
            q.is_empty()
                || c.code.to_ascii_lowercase().contains(&q)
                || c.name.to_ascii_lowercase().contains(&q)
                || c.symbol.to_ascii_lowercase().contains(&q)
        })
        .take(8)
        .collect()
}

pub fn view_onboarding_overlay<'a>(
    theme: &ResolvedTheme,
    settings: &'a UserSettings,
    currency_search: &'a str,
    _catalog: &'a CatalogRegistry,
) -> Element<'a, Message> {
    let Some(step_idx) = settings.onboarding_step.index() else {
        return Space::with_width(0).into();
    };

    let ctrl_r = theme.control_radius();
    let small_r = (ctrl_r * 0.75).round();
    let modal_r = theme.modal_radius();

    let skip_btn = button(
        text("Skip")
            .size(theme.scale_font(14.0))
            .font(font_medium())
            .color(theme.muted_ink),
    )
    .padding([6, 14])
    .style(pill_button_style(
        with_alpha(theme.recessed_well, 0.7),
        theme.muted_ink,
        small_r,
    ))
    .on_press(Message::OnboardingSkip);

    let mut dots = row![].spacing(6).align_y(Alignment::Center);
    for i in 0..3u8 {
        let dot_col = if i == step_idx {
            theme.accent_border()
        } else {
            with_alpha(theme.muted_ink, 0.35)
        };
        dots =
            dots.push(
                container(Space::with_width(8).height(8)).style(move |_| container::Style {
                    background: Some(dot_col.into()),
                    border: Border {
                        radius: 4.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }),
            );
    }

    let header = row![
        dots,
        Space::with_width(8),
        text(format!("Step {} of 3", step_idx + 1))
            .size(theme.scale_font(13.0))
            .font(font_semibold())
            .color(theme.muted_ink),
        Space::with_width(Length::Fill),
        skip_btn,
    ]
    .align_y(Alignment::Center);

    let step_body: Element<'a, Message> = match settings.onboarding_step {
        OnboardingStep::PickCurrency => {
            view_step_currency(theme, settings, currency_search, ctrl_r, small_r)
        }
        OnboardingStep::PickTheme => view_step_theme(theme, settings, ctrl_r),
        OnboardingStep::FirstBill => view_step_first_bill(theme, ctrl_r),
        OnboardingStep::Completed | OnboardingStep::Skipped => {
            return Space::with_width(0).into();
        }
    };

    let card = glass_card(
        theme,
        column![header, step_body].spacing(16),
        24,
        modal_r,
        GlassElevation::FloatingModal,
        GlassCardUniforms::active_accent(theme.accent),
    )
    .width(Length::Fixed(560.0));

    container(card)
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .padding(20)
        .style(|_| container::Style {
            background: Some(with_alpha(GRAPHITE_950, 0.92).into()),
            ..Default::default()
        })
        .into()
}

fn view_step_currency<'a>(
    theme: &ResolvedTheme,
    settings: &'a UserSettings,
    currency_search: &'a str,
    ctrl_r: f32,
    small_r: f32,
) -> Element<'a, Message> {
    let selected_code = settings.synced.home_currency.as_str();

    let mut popular_grid = column![].spacing(6);
    for chunk in popular_currencies().chunks(4) {
        let mut r = row![].spacing(6);
        for c in chunk {
            let active = selected_code == c.code;
            let fg = if active {
                theme.accent_text()
            } else {
                theme.primary_ink
            };
            let btn = button(
                text(format!("{} {}", c.code, c.symbol))
                    .size(theme.scale_font(14.0))
                    .font(if active {
                        font_semibold()
                    } else {
                        font_medium()
                    })
                    .color(fg)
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
            r = r.push(btn.on_press(Message::OnboardingPickCurrency(c.code.to_string())));
        }
        popular_grid = popular_grid.push(r);
    }

    let search_input = text_input("Search 160 currencies (USD, PHP, EUR...)", currency_search)
        .on_input(Message::OnboardingCurrencySearch)
        .size(theme.scale_font(14.0))
        .padding([8, 12])
        .style(glass_text_input_style(theme));

    let filtered = filter_currencies(currency_search);
    let mut list_col = column![].spacing(4).width(Length::Fill);
    if filtered.is_empty() {
        list_col = list_col.push(
            container(
                text("No matching currency found.")
                    .size(theme.scale_font(14.0))
                    .color(theme.muted_ink),
            )
            .padding([12, 8]),
        );
    } else {
        for c in filtered {
            let active = selected_code == c.code;
            let fg = if active {
                theme.accent_text()
            } else {
                theme.primary_ink
            };
            let sym_fg = if active {
                theme.accent_text()
            } else {
                theme.muted_ink
            };
            let row_content = row![
                text(c.code)
                    .size(theme.scale_font(14.0))
                    .font(font_semibold())
                    .color(fg),
                text(c.name)
                    .size(theme.scale_font(14.0))
                    .font(font_medium())
                    .color(fg)
                    .width(Length::Fill),
                text(c.symbol)
                    .size(theme.scale_font(14.0))
                    .font(font_semibold())
                    .color(sym_fg),
            ]
            .spacing(10)
            .align_y(Alignment::Center);

            let btn = button(row_content)
                .width(Length::Fill)
                .height(Length::Fixed(36.0))
                .padding([6, 12]);
            let btn = if active {
                btn.style(theme.active_pill_style(small_r))
            } else {
                btn.style(pill_button_style(
                    with_alpha(theme.recessed_well, 0.72),
                    theme.primary_ink,
                    small_r,
                ))
            };
            list_col =
                list_col.push(btn.on_press(Message::OnboardingPickCurrency(c.code.to_string())));
        }
    }

    let list_scroll = scrollable(
        container(list_col)
            .padding(Padding {
                top: 0.0,
                right: 6.0,
                bottom: 0.0,
                left: 0.0,
            })
            .width(Length::Fill),
    )
    .direction(slim_vertical_direction())
    .style(slim_scrollable_style(theme))
    .height(Length::Fixed(164.0));

    let actions = row![
        text(format!("Selected: {selected_code}"))
            .size(theme.scale_font(14.0))
            .font(font_medium())
            .color(theme.muted_ink),
        Space::with_width(Length::Fill),
        button(
            text("Next")
                .size(theme.scale_font(15.0))
                .font(font_semibold())
                .color(theme.primary_cta_text()),
        )
        .height(Length::Fixed(40.0))
        .padding([8, 22])
        .style(theme.primary_cta_style(ctrl_r))
        .on_press(Message::OnboardingNext),
    ]
    .align_y(Alignment::Center);

    column![
        text("Which money do you use?")
            .size(theme.scale_font(22.0))
            .font(font_semibold())
            .color(theme.primary_ink),
        text("We show all your totals in this currency. You can change it later.")
            .size(theme.scale_font(15.0))
            .color(theme.muted_ink),
        popular_grid,
        search_input,
        list_scroll,
        actions,
    ]
    .spacing(12)
    .into()
}

fn view_step_theme<'a>(
    theme: &ResolvedTheme,
    settings: &'a UserSettings,
    ctrl_r: f32,
) -> Element<'a, Message> {
    let presets = GlassPresetId::all();
    let mut preset_grid = column![].spacing(8);
    for chunk in presets.chunks(2) {
        let mut r = row![].spacing(8);
        for &preset in chunk {
            let spec = preset.spec();
            let active = settings.glass_preset == preset;
            let base_col = hex_to_color(&spec.base_canvas.to_hex());
            let tint_col = hex_to_color(&spec.glass_tint.to_hex());
            let ink_col = hex_to_color(&spec.primary_ink.to_hex());
            let swatch_border = with_alpha(ink_col, 0.35);

            let swatch = container(
                row![
                    container(Space::with_width(10).height(16)).style(move |_| container::Style {
                        background: Some(tint_col.into()),
                        border: Border {
                            radius: 3.0.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    }),
                    Space::with_width(4),
                    container(Space::with_width(8).height(8)).style(move |_| container::Style {
                        background: Some(ink_col.into()),
                        border: Border {
                            radius: 4.0.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    }),
                ]
                .align_y(Alignment::Center),
            )
            .padding([4, 6])
            .style(move |_| container::Style {
                background: Some(base_col.into()),
                border: Border {
                    color: swatch_border,
                    width: 1.0,
                    radius: 6.0.into(),
                },
                ..Default::default()
            });

            let fg = if active {
                theme.accent_text()
            } else {
                theme.primary_ink
            };

            let btn = button(
                row![
                    swatch,
                    text(spec.label)
                        .size(theme.scale_font(14.0))
                        .font(if active {
                            font_semibold()
                        } else {
                            font_medium()
                        })
                        .color(fg),
                ]
                .spacing(10)
                .align_y(Alignment::Center)
                .width(Length::Fill),
            )
            .width(Length::Fill)
            .height(Length::Fixed(48.0))
            .padding([8, 12]);
            let btn = if active {
                btn.style(theme.active_pill_style(ctrl_r))
            } else {
                btn.style(pill_button_style(
                    theme.recessed_well,
                    theme.primary_ink,
                    ctrl_r,
                ))
            };
            r = r.push(btn.on_press(Message::OnboardingPickPreset(preset)));
        }
        preset_grid = preset_grid.push(r);
    }

    let mut accent_row = row![].spacing(6);
    for accent in GlassAccentId::all() {
        let active = settings.glass_accent == accent;
        let fg = if active {
            theme.accent_text()
        } else {
            theme.primary_ink
        };
        let circle_bg = match accent.hex() {
            Some(hex) => hex_to_color(hex),
            None => with_alpha(fg, 0.22),
        };
        let circle_border = if accent.hex().is_none() {
            fg
        } else if active && !theme.spec.is_light {
            with_alpha(GRAPHITE, 0.25)
        } else {
            with_alpha(PAPER, 0.45)
        };
        let circle = container(Space::with_width(14).height(14)).style(move |_| container::Style {
            background: Some(circle_bg.into()),
            border: Border {
                color: circle_border,
                width: 1.5,
                radius: 7.0.into(),
            },
            ..Default::default()
        });

        let label = accent.label();
        let portion = if accent == GlassAccentId::LiquidGlass {
            3
        } else {
            2
        };

        let btn = button(
            row![
                circle,
                text(label)
                    .size(theme.scale_font(13.0))
                    .font(if active {
                        font_semibold()
                    } else {
                        font_medium()
                    })
                    .color(fg),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .width(Length::FillPortion(portion))
        .height(Length::Fixed(40.0))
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
        accent_row = accent_row.push(btn.on_press(Message::OnboardingPickAccent(accent)));
    }

    let actions = row![
        button(
            text("Back")
                .size(theme.scale_font(15.0))
                .font(font_medium())
                .color(theme.primary_ink),
        )
        .height(Length::Fixed(40.0))
        .padding([8, 18])
        .style(pill_button_style(
            theme.recessed_well,
            theme.primary_ink,
            ctrl_r,
        ))
        .on_press(Message::OnboardingBack),
        Space::with_width(Length::Fill),
        button(
            text("Next")
                .size(theme.scale_font(15.0))
                .font(font_semibold())
                .color(theme.primary_cta_text()),
        )
        .height(Length::Fixed(40.0))
        .padding([8, 22])
        .style(theme.primary_cta_style(ctrl_r))
        .on_press(Message::OnboardingNext),
    ]
    .align_y(Alignment::Center);

    column![
        text("Pick a look")
            .size(theme.scale_font(22.0))
            .font(font_semibold())
            .color(theme.primary_ink),
        text("Choose a surface style and accent color. The live app updates right away.")
            .size(theme.scale_font(15.0))
            .color(theme.muted_ink),
        column![
            text("Surface style")
                .size(theme.scale_font(13.0))
                .font(font_semibold())
                .color(theme.muted_ink),
            preset_grid,
        ]
        .spacing(6),
        column![
            text("Accent color")
                .size(theme.scale_font(13.0))
                .font(font_semibold())
                .color(theme.muted_ink),
            accent_row,
        ]
        .spacing(6),
        actions,
    ]
    .spacing(12)
    .into()
}

fn view_step_first_bill<'a>(theme: &ResolvedTheme, ctrl_r: f32) -> Element<'a, Message> {
    let primary_btn = button(
        text("Add my first bill")
            .size(theme.scale_font(15.0))
            .font(font_semibold())
            .color(theme.primary_cta_text())
            .width(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center),
    )
    .width(Length::Fill)
    .height(Length::Fixed(44.0))
    .padding([10, 20])
    .style(theme.primary_cta_style(ctrl_r))
    .on_press(Message::OnboardingAddFirstBill);

    let sample_btn = button(
        text("Load 3 sample bills")
            .size(theme.scale_font(15.0))
            .font(font_medium())
            .color(theme.primary_ink)
            .width(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center),
    )
    .width(Length::Fill)
    .height(Length::Fixed(44.0))
    .padding([10, 20])
    .style(pill_button_style(
        theme.recessed_well,
        theme.primary_ink,
        ctrl_r,
    ))
    .on_press(Message::OnboardingLoadSamples);

    let muted_ink = theme.muted_ink;
    let primary_ink = theme.primary_ink;
    let restore_btn = button(
        text("Restore a backup (.json)")
            .size(theme.scale_font(14.0))
            .font(font_medium()),
    )
    .padding([8, 10])
    .style(move |_, status| {
        let col = match status {
            iced::widget::button::Status::Hovered | iced::widget::button::Status::Pressed => {
                primary_ink
            }
            _ => muted_ink,
        };
        iced::widget::button::Style {
            background: None,
            text_color: col,
            border: Border::default(),
            ..Default::default()
        }
    })
    .on_press(Message::ImportWebJson);

    let bottom_row = row![
        button(
            text("Back")
                .size(theme.scale_font(15.0))
                .font(font_medium())
                .color(theme.primary_ink),
        )
        .height(Length::Fixed(40.0))
        .padding([8, 18])
        .style(pill_button_style(
            theme.recessed_well,
            theme.primary_ink,
            ctrl_r,
        ))
        .on_press(Message::OnboardingBack),
        Space::with_width(Length::Fill),
        restore_btn,
    ]
    .align_y(Alignment::Center);

    column![
        text("Add your first bill")
            .size(theme.scale_font(22.0))
            .font(font_semibold())
            .color(theme.primary_ink),
        text("Add a real bill now, or try 3 sample bills first. You can clear the samples with one tap.")
            .size(theme.scale_font(15.0))
            .color(theme.muted_ink),
        column![primary_btn, sample_btn].spacing(10),
        bottom_row,
    ]
    .spacing(16)
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use renewpane_core::domain::ids::IsoTimestamp;
    use renewpane_core::domain::settings::GlassPresetId;

    #[test]
    fn onboarding_step_next_and_prev_round_trip() {
        let s1 = OnboardingStep::PickCurrency;
        let s2 = s1.next();
        let s3 = s2.next();
        let done = s3.next();

        assert_eq!(s2, OnboardingStep::PickTheme);
        assert_eq!(s3, OnboardingStep::FirstBill);
        assert_eq!(done, OnboardingStep::Completed);
        assert_eq!(done.next(), OnboardingStep::Completed);
        assert_eq!(OnboardingStep::Skipped.next(), OnboardingStep::Skipped);

        assert_eq!(s3.prev(), s2);
        assert_eq!(s2.prev(), s1);
        assert_eq!(s1.prev(), s1);
    }

    #[test]
    fn popular_currencies_and_filter_respect_eight_item_limit() {
        let pop = popular_currencies();
        assert_eq!(pop.len(), 8);
        assert_eq!(pop[0].code, "USD");
        assert_eq!(pop[1].code, "PHP");

        let all_capped = filter_currencies("");
        assert_eq!(all_capped.len(), 8);

        let php = filter_currencies("peso");
        assert!(php.iter().any(|c| c.code == "PHP"));
        assert!(php.len() <= 8);

        let empty = filter_currencies("zzzznotacurrency");
        assert!(empty.is_empty());
    }

    #[test]
    fn onboarding_overlay_renders_for_active_steps_only() {
        let now = IsoTimestamp::parse("2026-12-15T12:00:00Z").unwrap();
        let mut settings = UserSettings::default_new(now);
        let theme = ResolvedTheme::from_preset(GlassPresetId::LiquidGlass, 0.48);
        let catalog = CatalogRegistry::embedded();

        for step in [
            OnboardingStep::PickCurrency,
            OnboardingStep::PickTheme,
            OnboardingStep::FirstBill,
        ] {
            settings.onboarding_step = step;
            let _ = view_onboarding_overlay(&theme, &settings, "", &catalog);
        }

        settings.onboarding_step = OnboardingStep::Completed;
        let _ = view_onboarding_overlay(&theme, &settings, "", &catalog);
    }
}
