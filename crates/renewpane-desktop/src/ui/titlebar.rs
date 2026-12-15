use std::sync::OnceLock;

use iced::widget::{button, container, mouse_area, row, svg, text, text_input, Space};
use iced::{Alignment, Border, Element, Length};
use renewpane_core::fx::staleness::FxStalenessState;

use crate::glass::uniforms::GlassElevation;
use crate::message::Message;
use crate::theme::palette::{
    hex_to_color, with_alpha, AMBER, CRIMSON, GRAPHITE, PAPER, SAGE, SLATE,
};
use crate::theme::presets::ResolvedTheme;
use crate::ui::gliding_capsule::{gliding_item_button_style, GlidingCapsuleGroup};
use crate::ui::{eclipse_fold_svg, font_medium, font_semibold, glass_card, segmented_well_style};

#[derive(Clone, Copy)]
enum WinIconKind {
    Minimize,
    Maximize,
    Close,
}

static WIN_MIN_LIGHT: OnceLock<svg::Handle> = OnceLock::new();
static WIN_MIN_DARK: OnceLock<svg::Handle> = OnceLock::new();
static WIN_MAX_LIGHT: OnceLock<svg::Handle> = OnceLock::new();
static WIN_MAX_DARK: OnceLock<svg::Handle> = OnceLock::new();
static WIN_CLOSE_LIGHT: OnceLock<svg::Handle> = OnceLock::new();
static WIN_CLOSE_DARK: OnceLock<svg::Handle> = OnceLock::new();

fn win_icon_svg<'a>(kind: WinIconKind, is_light: bool) -> svg::Svg<'a> {
    let cache = match (kind, is_light) {
        (WinIconKind::Minimize, true) => &WIN_MIN_LIGHT,
        (WinIconKind::Minimize, false) => &WIN_MIN_DARK,
        (WinIconKind::Maximize, true) => &WIN_MAX_LIGHT,
        (WinIconKind::Maximize, false) => &WIN_MAX_DARK,
        (WinIconKind::Close, true) => &WIN_CLOSE_LIGHT,
        (WinIconKind::Close, false) => &WIN_CLOSE_DARK,
    };
    let handle = cache.get_or_init(|| {
        let stroke = if is_light { "#1F1E1C" } else { "#F3F1EC" };
        let raw = match kind {
            WinIconKind::Minimize => format!(
                r##"<svg viewBox="0 0 10 10" fill="none" xmlns="http://www.w3.org/2000/svg"><line x1="1" y1="5" x2="9" y2="5" stroke="{stroke}" stroke-width="1.4" stroke-linecap="round"/></svg>"##
            ),
            WinIconKind::Maximize => format!(
                r##"<svg viewBox="0 0 10 10" fill="none" xmlns="http://www.w3.org/2000/svg"><rect x="1.3" y="1.3" width="7.4" height="7.4" rx="1" stroke="{stroke}" stroke-width="1.4"/></svg>"##
            ),
            WinIconKind::Close => format!(
                r##"<svg viewBox="0 0 10 10" fill="none" xmlns="http://www.w3.org/2000/svg"><line x1="1.5" y1="1.5" x2="8.5" y2="8.5" stroke="{stroke}" stroke-width="1.4" stroke-linecap="round"/><line x1="8.5" y1="1.5" x2="1.5" y2="8.5" stroke="{stroke}" stroke-width="1.4" stroke-linecap="round"/></svg>"##
            ),
        };
        svg::Handle::from_memory(raw.into_bytes())
    });
    svg::Svg::new(handle.clone())
        .width(Length::Fixed(10.0))
        .height(Length::Fixed(10.0))
}

pub fn quick_input_id() -> text_input::Id {
    text_input::Id::new("renewpane_quick_type_input")
}

pub fn view_titlebar<'a>(
    theme: &ResolvedTheme,
    quick_input: &'a str,
    strict_offline: bool,
    fx_staleness: &FxStalenessState,
    settings_open: bool,
    reduced_motion: bool,
) -> Element<'a, Message> {
    let status_dot_color = if strict_offline {
        SLATE
    } else {
        match fx_staleness {
            FxStalenessState::Fresh { .. } => SAGE,
            FxStalenessState::Stale { .. } | FxStalenessState::RefreshFailed { .. } => AMBER,
            _ => SLATE,
        }
    };

    let status_dot = container(Space::with_width(8).height(8)).style(move |_| container::Style {
        background: Some(status_dot_color.into()),
        border: Border {
            radius: 4.0.into(),
            ..Default::default()
        },
        ..Default::default()
    });

    let ctrl_r = theme.control_radius();
    let well_r = theme.well_radius();
    let badge_r = (ctrl_r * 0.65).round();

    let left_brand = mouse_area(
        row![
            eclipse_fold_svg(theme.spec.is_light, 26.0),
            text("Renewpane")
                .size(theme.scale_font(16.0))
                .font(font_semibold())
                .color(theme.primary_ink),
            status_dot,
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .on_press(Message::DragWindow);

    let input = text_input(
        "Quick add: Netflix 549 PHP 14th, Rent 1200 monthly...",
        quick_input,
    )
    .id(quick_input_id())
    .on_input(Message::QuickInputChanged)
    .on_submit(Message::QuickInputSubmit)
    .size(theme.scale_font(15.0))
    .padding([5, 10])
    .width(Length::Fill)
    .style({
        let primary = theme.primary_ink;
        let muted = theme.muted_ink;
        let selection = with_alpha(theme.accent_border(), 0.35);
        move |_, _| text_input::Style {
            background: iced::Color::TRANSPARENT.into(),
            border: Border::default(),
            icon: muted,
            placeholder: muted,
            value: primary,
            selection,
        }
    });

    let keycap_ink = if theme.spec.is_light {
        GRAPHITE
    } else {
        with_alpha(theme.primary_ink, 0.90)
    };
    let keycap = container(
        text("Ctrl+K")
            .size(theme.scale_font(13.0))
            .font(font_medium())
            .color(keycap_ink),
    )
    .padding([2, 7])
    .style({
        let bg = with_alpha(theme.recessed_well, 0.85);
        let border = theme.hairline;
        move |_| container::Style {
            background: Some(bg.into()),
            border: Border {
                color: border,
                width: 1.0,
                radius: badge_r.into(),
            },
            ..Default::default()
        }
    });

    let quick_bg = if theme.spec.is_light {
        with_alpha(hex_to_color("#E6E1D7"), 0.90)
    } else {
        with_alpha(theme.recessed_well, 0.78)
    };
    let quick_border = if theme.spec.is_light {
        with_alpha(GRAPHITE, 0.22)
    } else {
        with_alpha(PAPER, 0.14)
    };
    let quick_bar = container(row![input, keycap].spacing(8).align_y(Alignment::Center))
        .padding([2, 10])
        .width(Length::FillPortion(3))
        .style(move |_| container::Style {
            background: Some(quick_bg.into()),
            border: Border {
                color: quick_border,
                width: 1.0,
                radius: well_r.into(),
            },
            ..Default::default()
        });

    let settings_btn = button(
        text("Settings")
            .size(theme.scale_font(15.0))
            .font(font_medium()),
    )
    .padding([5, 12])
    .style(gliding_item_button_style(
        if settings_open {
            theme.capsule_text()
        } else {
            theme.primary_ink
        },
        theme.capsule_text(),
    ))
    .on_press(Message::ToggleSettings);

    let capsule_style = if settings_open {
        theme.capsule_style(ctrl_r)
    } else {
        theme.neutral_capsule_style(ctrl_r)
    };
    let settings_group = container(
        GlidingCapsuleGroup::new(row![settings_btn], capsule_style)
            .active(if settings_open { Some(0) } else { None })
            .capsule_radius(Some(ctrl_r))
            .reduced_motion(reduced_motion),
    )
    .padding(2)
    .style(segmented_well_style(theme, well_r));

    let offline_badge: Element<'a, Message> = if strict_offline {
        container(
            text("OFFLINE")
                .size(theme.scale_font(13.0))
                .font(font_medium())
                .color(theme.primary_ink),
        )
        .padding([3, 8])
        .style({
            let bg = with_alpha(SLATE, 0.35);
            move |_| container::Style {
                background: Some(bg.into()),
                border: Border {
                    radius: badge_r.into(),
                    ..Default::default()
                },
                ..Default::default()
            }
        })
        .into()
    } else {
        Space::with_width(0).into()
    };

    let is_light = theme.spec.is_light;
    let win_btn = |kind: WinIconKind, msg: Message, is_close: bool| {
        let ink = theme.primary_ink;
        let hover_bg = if is_close {
            CRIMSON
        } else {
            with_alpha(ink, 0.12)
        };
        button(
            container(win_icon_svg(kind, is_light))
                .width(Length::Fixed(46.0))
                .height(Length::Fixed(46.0))
                .center_x(Length::Fixed(46.0))
                .center_y(Length::Fixed(46.0)),
        )
        .padding(0)
        .style(move |_, status| {
            let (bg, fg) = match status {
                iced::widget::button::Status::Hovered | iced::widget::button::Status::Pressed => {
                    (Some(hover_bg.into()), if is_close { PAPER } else { ink })
                }
                _ => (None, ink),
            };
            iced::widget::button::Style {
                background: bg,
                text_color: fg,
                border: Border::default(),
                ..Default::default()
            }
        })
        .on_press(msg)
    };

    let drag_spacer = mouse_area(Space::with_width(Length::Fill).height(Length::Fixed(46.0)))
        .on_press(Message::DragWindow);

    let bar_row = row![
        container(left_brand).padding([0, 14]),
        drag_spacer,
        quick_bar,
        mouse_area(Space::with_width(Length::Fill).height(Length::Fixed(46.0)))
            .on_press(Message::DragWindow),
        row![offline_badge, settings_group]
            .spacing(8)
            .align_y(Alignment::Center),
        Space::with_width(8),
        row![
            win_btn(WinIconKind::Minimize, Message::MinimizeWindow, false),
            win_btn(WinIconKind::Maximize, Message::ToggleMaximizeWindow, false),
            win_btn(WinIconKind::Close, Message::CloseRequested, true),
        ]
        .spacing(0),
    ]
    .align_y(Alignment::Center)
    .height(Length::Fixed(46.0));

    glass_card(theme, bar_row, 0, 0.0, GlassElevation::TitleBar, None)
        .width(Length::Fill)
        .height(Length::Fixed(46.0))
        .into()
}
