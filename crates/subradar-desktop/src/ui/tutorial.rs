use iced::widget::{button, column, container, row, text, Space};
use iced::{Alignment, Border, Element, Length, Padding};
use subradar_core::domain::settings::GuidedTutorialStep;

use crate::glass::uniforms::{GlassCardUniforms, GlassElevation};
use crate::message::Message;
use crate::theme::palette::{with_alpha, GRAPHITE_950};
use crate::theme::presets::ResolvedTheme;
use crate::ui::{font_medium, font_semibold, glass_card, pill_button_style};

pub fn next_tutorial_step(step: GuidedTutorialStep) -> GuidedTutorialStep {
    match step {
        GuidedTutorialStep::Step1AddFirstBill => GuidedTutorialStep::Step2HomeCurrencyAndHours,
        GuidedTutorialStep::Step2HomeCurrencyAndHours => {
            GuidedTutorialStep::Step3TrialBombAndCancelUrl
        }
        GuidedTutorialStep::Step3TrialBombAndCancelUrl => {
            GuidedTutorialStep::Step4GlassTunerAndHotkey
        }
        GuidedTutorialStep::Step4GlassTunerAndHotkey
        | GuidedTutorialStep::Completed
        | GuidedTutorialStep::Skipped => GuidedTutorialStep::Completed,
    }
}

pub fn prev_tutorial_step(step: GuidedTutorialStep) -> GuidedTutorialStep {
    match step {
        GuidedTutorialStep::Step2HomeCurrencyAndHours => GuidedTutorialStep::Step1AddFirstBill,
        GuidedTutorialStep::Step3TrialBombAndCancelUrl => {
            GuidedTutorialStep::Step2HomeCurrencyAndHours
        }
        GuidedTutorialStep::Step4GlassTunerAndHotkey => {
            GuidedTutorialStep::Step3TrialBombAndCancelUrl
        }
        other => other,
    }
}

pub fn view_tutorial_overlay<'a>(
    theme: &ResolvedTheme,
    step: GuidedTutorialStep,
    hotkey_label: &'a str,
) -> Element<'a, Message> {
    let ctrl_r = theme.control_radius();
    let small_r = (ctrl_r * 0.75).round();
    let modal_r = theme.modal_radius();

    let (badge, headline, body, primary_label, show_import, show_back) = match step {
        GuidedTutorialStep::Step1AddFirstBill => (
            "STEP 1 OF 4 · QUICK-TYPE & SERVICES",
            "Add your first bill",
            "Type naturally like \"Adobe 7d trial\" or \"Netflix 549 PHP 14th\" in the top bar, or open Add Services.",
            "Next",
            true,
            false,
        ),
        GuidedTutorialStep::Step2HomeCurrencyAndHours => (
            "STEP 2 OF 4 · 160 CURRENCIES & HOURS",
            "See cost in hours of work",
            "Pick your home currency (160 supported, offline FX included) and flip to Hours-of-Work anytime.",
            "Next",
            false,
            true,
        ),
        GuidedTutorialStep::Step3TrialBombAndCancelUrl => (
            "STEP 3 OF 4 · TRIAL BOMBS & CANCEL QUEUE",
            "Defuse Trial Bombs fast",
            "Free trials show a Crimson countdown fuse. One click opens the official cancel page and defuses the bomb.",
            "Next",
            false,
            true,
        ),
        GuidedTutorialStep::Step4GlassTunerAndHotkey => (
            "STEP 4 OF 4 · APPEARANCE & MINI-RADAR",
            "Customize glass & shortcut",
            "Open Settings -> Appearance & Glass to tune transparency, accents, and themes live. Press your global shortcut anywhere in Windows to open Mini-Radar.",
            "Start Using SubRadar",
            false,
            true,
        ),
        GuidedTutorialStep::Completed | GuidedTutorialStep::Skipped => {
            return Space::with_width(0).into();
        }
    };

    let skip_btn = button(
        text("Skip")
            .size(theme.scale_font(14.0))
            .font(font_medium())
            .color(theme.muted_ink),
    )
    .padding([5, 12])
    .style(pill_button_style(
        with_alpha(theme.recessed_well, 0.7),
        theme.muted_ink,
        small_r,
    ))
    .on_press(Message::TutorialSkip);

    let step_idx = match step {
        GuidedTutorialStep::Step1AddFirstBill => 0,
        GuidedTutorialStep::Step2HomeCurrencyAndHours => 1,
        GuidedTutorialStep::Step3TrialBombAndCancelUrl => 2,
        _ => 3,
    };

    let mut dots = row![].spacing(6).align_y(Alignment::Center);
    for i in 0..4 {
        let dot_col = if i == step_idx {
            theme.accent_border()
        } else {
            with_alpha(theme.muted_ink, 0.35)
        };
        dots =
            dots.push(
                container(Space::with_width(7).height(7)).style(move |_| container::Style {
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
        Space::with_width(6),
        text(badge)
            .size(theme.scale_font(13.0))
            .font(font_semibold())
            .color(theme.muted_ink),
        Space::with_width(Length::Fill),
        skip_btn,
    ]
    .align_y(Alignment::Center);

    let mut actions = row![].spacing(10).align_y(Alignment::Center);

    if show_import {
        actions = actions.push(
            button(
                text("Import from Web (.json)")
                    .size(theme.scale_font(14.0))
                    .font(font_medium())
                    .color(theme.primary_ink),
            )
            .padding([8, 14])
            .style(pill_button_style(
                theme.recessed_well,
                theme.primary_ink,
                ctrl_r,
            ))
            .on_press(Message::ImportWebJson),
        );
    }

    actions = actions.push(Space::with_width(Length::Fill));

    if show_back {
        actions = actions.push(
            button(
                text("Back")
                    .size(theme.scale_font(15.0))
                    .font(font_medium())
                    .color(theme.primary_ink),
            )
            .padding([8, 16])
            .style(pill_button_style(
                theme.recessed_well,
                theme.primary_ink,
                ctrl_r,
            ))
            .on_press(Message::TutorialBack),
        );
    }

    actions = actions.push(
        button(
            text(primary_label)
                .size(theme.scale_font(15.0))
                .font(font_semibold())
                .color(theme.accent_text()),
        )
        .padding([8, 18])
        .style(theme.active_pill_style(ctrl_r))
        .on_press(Message::TutorialNext),
    );

    let extra_hint: Element<'a, Message> = if step == GuidedTutorialStep::Step4GlassTunerAndHotkey {
        container(
            text(format!("Active Tray Shortcut: {hotkey_label}"))
                .size(theme.scale_font(14.0))
                .color(theme.primary_ink),
        )
        .padding([7, 12])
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
        })
        .into()
    } else {
        Space::with_height(0).into()
    };

    let card = glass_card(
        theme,
        column![
            header,
            text(headline)
                .size(theme.scale_font(22.0))
                .font(font_semibold())
                .color(theme.primary_ink),
            text(body)
                .size(theme.scale_font(15.0))
                .color(theme.muted_ink),
            extra_hint,
            actions,
        ]
        .spacing(14),
        22,
        modal_r,
        GlassElevation::FloatingModal,
        GlassCardUniforms::active_accent(theme.accent),
    )
    .width(Length::Fixed(520.0));

    let (align_x, align_y, pad) = match step {
        GuidedTutorialStep::Step1AddFirstBill => (
            iced::alignment::Horizontal::Center,
            iced::alignment::Vertical::Top,
            Padding {
                top: 54.0,
                right: 20.0,
                bottom: 20.0,
                left: 20.0,
            },
        ),
        GuidedTutorialStep::Step2HomeCurrencyAndHours => (
            iced::alignment::Horizontal::Left,
            iced::alignment::Vertical::Top,
            Padding {
                top: 140.0,
                right: 20.0,
                bottom: 20.0,
                left: 36.0,
            },
        ),
        GuidedTutorialStep::Step3TrialBombAndCancelUrl => (
            iced::alignment::Horizontal::Left,
            iced::alignment::Vertical::Center,
            Padding {
                top: 20.0,
                right: 20.0,
                bottom: 20.0,
                left: 32.0,
            },
        ),
        _ => (
            iced::alignment::Horizontal::Right,
            iced::alignment::Vertical::Top,
            Padding {
                top: 54.0,
                right: 24.0,
                bottom: 20.0,
                left: 20.0,
            },
        ),
    };

    container(card)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(align_x)
        .align_y(align_y)
        .padding(pad)
        .style(|_| container::Style {
            background: Some(with_alpha(GRAPHITE_950, 0.92).into()),
            ..Default::default()
        })
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tutorial_transitions_forward_and_backward_cleanly() {
        let s1 = GuidedTutorialStep::Step1AddFirstBill;
        let s2 = next_tutorial_step(s1);
        let s3 = next_tutorial_step(s2);
        let s4 = next_tutorial_step(s3);
        let done = next_tutorial_step(s4);

        assert_eq!(s2, GuidedTutorialStep::Step2HomeCurrencyAndHours);
        assert_eq!(s3, GuidedTutorialStep::Step3TrialBombAndCancelUrl);
        assert_eq!(s4, GuidedTutorialStep::Step4GlassTunerAndHotkey);
        assert_eq!(done, GuidedTutorialStep::Completed);

        assert_eq!(prev_tutorial_step(s4), s3);
        assert_eq!(prev_tutorial_step(s3), s2);
        assert_eq!(prev_tutorial_step(s2), s1);
        assert_eq!(prev_tutorial_step(s1), s1);
    }
}
