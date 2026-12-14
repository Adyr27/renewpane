pub mod cockpit;
pub mod glass_frame;
pub mod gliding_capsule;
pub mod logo_shelf;
pub mod mini_radar;
pub mod settings;
pub mod titlebar;
pub mod tutorial;

use std::collections::HashMap;
use std::sync::OnceLock;

use iced::widget::{container, scrollable, shader, slider, svg, text, text_input, toggler};
use iced::{Border, Color, Element, Font, Length, Padding};
use subradar_core::catalog::brand_icons::BRAND_ICONS;
use subradar_core::catalog::eclipse_fold::{ECLIPSE_FOLD_SVG_DARK, ECLIPSE_FOLD_SVG_LIGHT};

use crate::glass::pipeline::GlassCardProgram;
use crate::glass::quality::EffectiveQualityTier;
use crate::glass::uniforms::{GlassCardUniforms, GlassElevation};
use crate::message::Message;
use crate::theme::palette::{hex_to_color, with_alpha, GRAPHITE, PAPER, SLATE};
use crate::theme::presets::ResolvedTheme;
use crate::ui::glass_frame::GlassFrame;

static ECLIPSE_LIGHT_HANDLE: OnceLock<svg::Handle> = OnceLock::new();
static ECLIPSE_DARK_HANDLE: OnceLock<svg::Handle> = OnceLock::new();
static BRAND_ICON_CACHE: OnceLock<HashMap<(&'static str, bool), svg::Handle>> = OnceLock::new();

pub fn font_semibold() -> Font {
    Font {
        weight: iced::font::Weight::Semibold,
        ..Font::DEFAULT
    }
}

pub fn font_medium() -> Font {
    // Segoe UI on Windows lacks several currency/arrow glyphs under Weight::Medium in cosmic-text.
    Font::DEFAULT
}

pub fn derive_monogram(name: &str) -> String {
    let mut chars = name
        .split_whitespace()
        .filter_map(|w| w.chars().next())
        .take(2)
        .collect::<String>();
    if chars.is_empty() {
        chars = name.chars().take(2).collect();
    }
    if chars.is_empty() {
        "S".to_string()
    } else {
        chars.to_uppercase()
    }
}

pub fn eclipse_fold_svg<'a>(is_light: bool, size: f32) -> svg::Svg<'a> {
    let cache = if is_light {
        &ECLIPSE_LIGHT_HANDLE
    } else {
        &ECLIPSE_DARK_HANDLE
    };
    let handle = cache.get_or_init(|| {
        let raw = if is_light {
            ECLIPSE_FOLD_SVG_LIGHT
        } else {
            ECLIPSE_FOLD_SVG_DARK
        };
        svg::Handle::from_memory(raw.as_bytes().to_vec())
    });
    svg::Svg::new(handle.clone())
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
}

fn brand_icon_cache() -> &'static HashMap<(&'static str, bool), svg::Handle> {
    BRAND_ICON_CACHE.get_or_init(|| {
        let mut map = HashMap::with_capacity(BRAND_ICONS.len() * 2);
        for entry in BRAND_ICONS {
            let c = hex_to_color(entry.official_hex);
            let lum = 0.2126 * c.r.powf(2.2) + 0.7152 * c.g.powf(2.2) + 0.0722 * c.b.powf(2.2);
            for is_light in [false, true] {
                let color = if !is_light && lum < 0.08 {
                    "#F3F1EC"
                } else if is_light && lum > 0.85 {
                    "#1F1E1C"
                } else {
                    entry.official_hex
                };
                let raw = format!(
                    r#"<svg viewBox="{}" xmlns="http://www.w3.org/2000/svg"><path d="{}" fill="{}"/></svg>"#,
                    entry.view_box, entry.path, color
                );
                map.insert((entry.slug, is_light), svg::Handle::from_memory(raw.into_bytes()));
            }
        }
        map
    })
}

pub fn brand_icon_widget<'a>(
    slug: Option<&str>,
    fallback_hex: &str,
    fallback_monogram: &str,
    size: f32,
    is_light: bool,
) -> Element<'a, Message> {
    if let Some(target_slug) = slug {
        if let Some(handle) = brand_icon_cache().get(&(target_slug, is_light)) {
            return svg::Svg::new(handle.clone())
                .width(Length::Fixed(size))
                .height(Length::Fixed(size))
                .into();
        }
    }

    let bg = hex_to_color(fallback_hex);
    let label = fallback_monogram
        .chars()
        .take(2)
        .collect::<String>()
        .to_uppercase();
    container(
        text(label)
            .size((size * 0.45).max(9.0))
            .font(font_semibold())
            .color(PAPER),
    )
    .width(Length::Fixed(size))
    .height(Length::Fixed(size))
    .center_x(Length::Fixed(size))
    .center_y(Length::Fixed(size))
    .style(move |_| container::Style {
        background: Some(bg.into()),
        border: Border {
            radius: (size * 0.25).into(),
            ..Default::default()
        },
        ..Default::default()
    })
    .into()
}

pub fn glass_card<'a>(
    theme: &ResolvedTheme,
    content: impl Into<Element<'a, Message>>,
    padding: impl Into<Padding>,
    radius: f32,
    elevation: GlassElevation,
    accent_override: Option<([f32; 3], f32)>,
) -> GlassFrame<'a, Message> {
    let padding = padding.into();
    let fill_width = elevation != GlassElevation::Pill;
    if theme.quality_tier == EffectiveQualityTier::Tier3MatteObsidian {
        let bg = if elevation == GlassElevation::FloatingModal {
            Color {
                a: 1.0,
                ..theme.elevated_glass
            }
        } else {
            theme.elevated_glass
        };
        let border_color = if elevation == GlassElevation::DangerBomb {
            with_alpha(crate::theme::palette::CRIMSON, 0.45)
        } else {
            theme.hairline
        };
        let mut fallback = container(content)
            .padding(padding)
            .style(move |_| container::Style {
                background: Some(bg.into()),
                border: Border {
                    color: border_color,
                    width: 1.0,
                    radius: radius.into(),
                },
                ..Default::default()
            });
        if fill_width {
            fallback = fallback.width(Length::Fill);
        }
        return GlassFrame::new(Option::<Element<'a, Message>>::None, fallback);
    }

    let card_uniforms = GlassCardUniforms::from_glass_uniforms(
        &theme.base_uniforms,
        radius,
        elevation,
        accent_override,
    );
    let sh = shader(GlassCardProgram {
        uniforms: card_uniforms,
    })
    .width(Length::Fill)
    .height(Length::Fill);

    let shadow_inset = if elevation == GlassElevation::FloatingModal {
        14.0
    } else {
        0.0
    };
    let inner_padding = iced::Padding {
        top: padding.top + shadow_inset,
        right: padding.right + shadow_inset,
        bottom: padding.bottom + shadow_inset,
        left: padding.left + shadow_inset,
    };
    let mut inner = container(content).padding(inner_padding);
    if fill_width {
        inner = inner.width(Length::Fill);
    }
    GlassFrame::new(Some(sh), inner)
}

pub fn panel_container<'a>(
    theme: &ResolvedTheme,
    content: impl Into<Element<'a, Message>>,
    padding: u16,
    radius: f32,
    border_override: Option<Color>,
) -> GlassFrame<'a, Message> {
    let (elevation, accent) = if border_override.is_some() {
        (GlassElevation::DangerBomb, None)
    } else {
        (GlassElevation::Card, None)
    };
    glass_card(theme, content, padding, radius, elevation, accent)
}

pub fn ascii_divider<'a>(
    theme: &ResolvedTheme,
    label: &str,
    ascii_mode: bool,
) -> Element<'a, Message> {
    let sz = theme.scale_font(13.0);
    if ascii_mode {
        text(format!("// {label}"))
            .size(sz)
            .font(font_medium())
            .color(theme.muted_ink)
            .into()
    } else {
        text(label.to_string())
            .size(sz)
            .font(font_semibold())
            .color(theme.muted_ink)
            .into()
    }
}

pub fn slim_vertical_direction() -> scrollable::Direction {
    scrollable::Direction::Vertical(
        scrollable::Scrollbar::new()
            .width(4)
            .margin(2)
            .scroller_width(4),
    )
}

pub fn glass_text_input_style(
    theme: &ResolvedTheme,
) -> impl Fn(&iced::Theme, text_input::Status) -> text_input::Style {
    let bg_idle = with_alpha(theme.recessed_well, 0.85);
    let bg_hover = theme.recessed_well;
    let border_idle = theme.hairline;
    let border_focused = theme.accent_border();
    let selection = with_alpha(theme.accent_border(), 0.35);
    let placeholder = theme.muted_ink;
    let value = theme.primary_ink;
    let rad = theme.control_radius();
    move |_, status| {
        let (bg, border_color) = match status {
            text_input::Status::Focused => (bg_hover, border_focused),
            text_input::Status::Hovered => (bg_hover, border_idle),
            text_input::Status::Disabled => (with_alpha(bg_idle, 0.5), border_idle),
            text_input::Status::Active => (bg_idle, border_idle),
        };
        text_input::Style {
            background: bg.into(),
            border: Border {
                color: border_color,
                width: 1.0,
                radius: rad.into(),
            },
            icon: placeholder,
            placeholder,
            value,
            selection,
        }
    }
}

pub fn slim_scrollable_style(
    theme: &ResolvedTheme,
) -> impl Fn(&iced::Theme, scrollable::Status) -> scrollable::Style {
    let thumb = with_alpha(theme.muted_ink, 0.35);
    let thumb_hover = with_alpha(theme.muted_ink, 0.55);
    move |_, status| {
        let scroller_color = match status {
            scrollable::Status::Hovered { .. } | scrollable::Status::Dragged { .. } => thumb_hover,
            _ => thumb,
        };
        let rail = scrollable::Rail {
            background: None,
            border: Border::default(),
            scroller: scrollable::Scroller {
                color: scroller_color,
                border: Border {
                    radius: 2.0.into(),
                    ..Default::default()
                },
            },
        };
        scrollable::Style {
            container: container::Style::default(),
            vertical_rail: rail,
            horizontal_rail: rail,
            gap: None,
        }
    }
}

pub fn slider_style(
    theme: &ResolvedTheme,
) -> impl Fn(&iced::Theme, slider::Status) -> slider::Style {
    let active_rail = theme.accent_border();
    move |_, status| {
        let handle_bg = match status {
            slider::Status::Hovered | slider::Status::Dragged => PAPER,
            _ => with_alpha(PAPER, 0.95),
        };
        slider::Style {
            rail: slider::Rail {
                backgrounds: (active_rail.into(), with_alpha(SLATE, 0.35).into()),
                width: 4.0,
                border: Border {
                    radius: 2.0.into(),
                    ..Default::default()
                },
            },
            handle: slider::Handle {
                shape: slider::HandleShape::Circle { radius: 7.0 },
                background: handle_bg.into(),
                border_width: 1.0,
                border_color: with_alpha(GRAPHITE, 0.30),
            },
        }
    }
}

pub fn toggler_style(
    theme: &ResolvedTheme,
) -> impl Fn(&iced::Theme, toggler::Status) -> toggler::Style {
    let active_bg = theme.accent_color();
    let active_border = theme.accent_border();
    let active_fg = theme.accent_text();
    let inactive_border = theme.hairline;
    move |_, status| {
        let (bg, fg, border_col) = match status {
            toggler::Status::Active { is_toggled } | toggler::Status::Hovered { is_toggled } => {
                if is_toggled {
                    (active_bg, active_fg, active_border)
                } else {
                    (with_alpha(SLATE, 0.45), PAPER, inactive_border)
                }
            }
            toggler::Status::Disabled => (
                with_alpha(SLATE, 0.25),
                with_alpha(PAPER, 0.5),
                inactive_border,
            ),
        };
        toggler::Style {
            background: bg,
            background_border_width: 1.0,
            background_border_color: border_col,
            foreground: fg,
            foreground_border_width: 0.0,
            foreground_border_color: Color::TRANSPARENT,
        }
    }
}

pub fn segmented_well_style(
    theme: &ResolvedTheme,
    radius: f32,
) -> impl Fn(&iced::Theme) -> container::Style {
    let bg = with_alpha(
        theme.recessed_well,
        if theme.spec.is_light { 0.72 } else { 0.65 },
    );
    let border_col = theme.hairline;
    move |_| container::Style {
        background: Some(bg.into()),
        border: Border {
            color: border_col,
            width: 1.0,
            radius: radius.into(),
        },
        ..Default::default()
    }
}

pub fn pill_button_style(
    bg: Color,
    text_col: Color,
    radius: f32,
) -> impl Fn(&iced::Theme, iced::widget::button::Status) -> iced::widget::button::Style {
    move |_, status| {
        let factor = match status {
            iced::widget::button::Status::Hovered => 0.92,
            iced::widget::button::Status::Pressed => 0.85,
            _ => 1.0,
        };
        let adj = Color {
            a: (bg.a * factor).clamp(0.0, 1.0),
            ..bg
        };
        iced::widget::button::Style {
            background: Some(adj.into()),
            text_color: text_col,
            border: Border {
                color: with_alpha(GRAPHITE, 0.12),
                width: 1.0,
                radius: radius.into(),
            },
            ..Default::default()
        }
    }
}
