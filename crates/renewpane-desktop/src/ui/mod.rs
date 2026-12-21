pub mod add_bill;
pub mod cockpit;
pub mod glass_frame;
pub mod gliding_capsule;
pub mod mini_radar;
pub mod settings;
pub mod titlebar;
pub mod tutorial;
pub mod update_banner;

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use iced::widget::{
    container, overlay, pick_list, scrollable, shader, slider, svg, text_input, toggler,
};
use iced::{Border, Color, Element, Font, Length, Padding};
use renewpane_core::catalog::brand_icons::{
    default_icon_slug_for_category, get_custom_icon, BRAND_ICONS, CUSTOM_ICONS,
};
use renewpane_core::catalog::eclipse_fold::{ECLIPSE_FOLD_SVG_DARK, ECLIPSE_FOLD_SVG_LIGHT};
use renewpane_core::domain::subscription::ServiceCategory;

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
type CustomTintedCache = OnceLock<Mutex<HashMap<(&'static str, u8, u8, u8), svg::Handle>>>;
static CUSTOM_TINTED_CACHE: CustomTintedCache = OnceLock::new();
type ChevronCache = OnceLock<Mutex<HashMap<(u8, u8, u8, u8), svg::Handle>>>;
static CHEVRON_CACHE: ChevronCache = OnceLock::new();
type UiIconCache = OnceLock<Mutex<HashMap<(u8, u8, u8, u8), svg::Handle>>>;
static UI_ICON_CACHE: UiIconCache = OnceLock::new();

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum UiIconKind {
    Eye = 0,
    EyeOff = 1,
    Heart = 2,
    Key = 3,
    Wifi = 4,
    Folder = 5,
    Cloud = 6,
    Lock = 7,
    Sun = 8,
    Moon = 9,
}

pub fn ui_icon_svg<'a>(kind: UiIconKind, color: Color, size: f32) -> svg::Svg<'a> {
    let r = (color.r * 255.0).round().clamp(0.0, 255.0) as u8;
    let g = (color.g * 255.0).round().clamp(0.0, 255.0) as u8;
    let b = (color.b * 255.0).round().clamp(0.0, 255.0) as u8;
    let key = (kind as u8, r, g, b);
    let cache = UI_ICON_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let handle = {
        let mut guard = cache.lock().expect("ui icon cache");
        guard
            .entry(key)
            .or_insert_with(|| {
                let hex = format!("#{r:02X}{g:02X}{b:02X}");
                let body = match kind {
                    UiIconKind::Eye => format!(
                        r##"<path d="M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7-10-7-10-7z" stroke="{hex}" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/><circle cx="12" cy="12" r="3" stroke="{hex}" stroke-width="1.8"/>"##
                    ),
                    UiIconKind::EyeOff => format!(
                        r##"<path d="M17.94 17.94A10.07 10.07 0 0 1 12 20c-6.5 0-10-8-10-8a18.45 18.45 0 0 1 5.06-5.94M9.9 4.24A9.12 9.12 0 0 1 12 4c6.5 0 10 8 10 8a18.5 18.5 0 0 1-2.16 3.19M1 1l22 22" stroke="{hex}" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>"##
                    ),
                    UiIconKind::Heart => format!(
                        r##"<path d="M20.84 4.61a5.5 5.5 0 0 0-7.78 0L12 5.67l-1.06-1.06a5.5 5.5 0 0 0-7.78 7.78L12 21.23l8.84-8.84a5.5 5.5 0 0 0 0-7.78z" stroke="{hex}" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>"##
                    ),
                    UiIconKind::Key => format!(
                        r##"<circle cx="8" cy="15" r="4" stroke="{hex}" stroke-width="1.8"/><path d="M10.85 12.15 19 4m-3 3 2.5 2.5M14 9l2 2" stroke="{hex}" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>"##
                    ),
                    UiIconKind::Wifi => format!(
                        r##"<path d="M5 12.55a11 11 0 0 1 14.08 0M1.42 9a16 16 0 0 1 21.16 0M8.53 16.11a6 6 0 0 1 6.95 0" stroke="{hex}" stroke-width="1.8" stroke-linecap="round"/><circle cx="12" cy="19.5" r="1.2" fill="{hex}"/>"##
                    ),
                    UiIconKind::Folder => format!(
                        r##"<path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z" stroke="{hex}" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>"##
                    ),
                    UiIconKind::Cloud => format!(
                        r##"<path d="M18 10h-1.26A8 8 0 1 0 9 20h9a5 5 0 0 0 0-10z" stroke="{hex}" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>"##
                    ),
                    UiIconKind::Lock => format!(
                        r##"<rect x="4" y="11" width="16" height="10" rx="2" stroke="{hex}" stroke-width="1.8"/><path d="M8 11V7a4 4 0 0 1 8 0v4" stroke="{hex}" stroke-width="1.8" stroke-linecap="round"/>"##
                    ),
                    UiIconKind::Sun => format!(
                        r##"<circle cx="12" cy="12" r="4" stroke="{hex}" stroke-width="1.8"/><path d="M12 2v2m0 16v2M4.93 4.93l1.41 1.41m11.32 11.32l1.41 1.41M2 12h2m16 0h2M4.93 19.07l1.41-1.41m11.32-11.32l1.41-1.41" stroke="{hex}" stroke-width="1.8" stroke-linecap="round"/>"##
                    ),
                    UiIconKind::Moon => format!(
                        r##"<path d="M21 12.79A9 9 0 1 1 11.21 3 7 7 0 0 0 21 12.79z" stroke="{hex}" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>"##
                    ),
                };
                let raw = format!(
                    r##"<svg viewBox="0 0 24 24" fill="none" xmlns="http://www.w3.org/2000/svg">{body}</svg>"##
                );
                svg::Handle::from_memory(raw.into_bytes())
            })
            .clone()
    };
    svg::Svg::new(handle)
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ChevronDir {
    Down = 0,
    Up = 1,
    Right = 2,
}

pub fn chevron_svg<'a>(dir: ChevronDir, color: Color, size: f32) -> svg::Svg<'a> {
    let r = (color.r * 255.0).round().clamp(0.0, 255.0) as u8;
    let g = (color.g * 255.0).round().clamp(0.0, 255.0) as u8;
    let b = (color.b * 255.0).round().clamp(0.0, 255.0) as u8;
    let key = (dir as u8, r, g, b);
    let cache = CHEVRON_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let handle = {
        let mut guard = cache.lock().expect("chevron cache");
        guard
            .entry(key)
            .or_insert_with(|| {
                let hex = format!("#{r:02X}{g:02X}{b:02X}");
                let points = match dir {
                    ChevronDir::Down => "2.5,4 6,7.5 9.5,4",
                    ChevronDir::Up => "2.5,8 6,4.5 9.5,8",
                    ChevronDir::Right => "4,2.5 7.5,6 4,9.5",
                };
                let raw = format!(
                    r##"<svg viewBox="0 0 12 12" fill="none" xmlns="http://www.w3.org/2000/svg"><polyline points="{points}" stroke="{hex}" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/></svg>"##
                );
                svg::Handle::from_memory(raw.into_bytes())
            })
            .clone()
    };
    svg::Svg::new(handle)
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
}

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
            let effective_vb = match entry.slug {
                "disney-plus" => "0 4.8 24 14.4",
                "amazon-prime" | "prime-video" => "0 4.2 24 16.0",
                _ => entry.view_box,
            };
            for is_light in [false, true] {
                let color = entry.fill_hex_for_mode(is_light);
                let raw = format!(
                    r#"<svg viewBox="{}" xmlns="http://www.w3.org/2000/svg"><path d="{}" fill="{}"/></svg>"#,
                    effective_vb, entry.path, color
                );
                map.insert(
                    (entry.slug, is_light),
                    svg::Handle::from_memory(raw.into_bytes()),
                );
            }
        }
        map
    })
}

pub fn custom_icon_svg<'a>(slug: &str, color: Color, size: f32) -> svg::Svg<'a> {
    let entry = get_custom_icon(slug).unwrap_or(&CUSTOM_ICONS[0]);
    let r = (color.r * 255.0).round().clamp(0.0, 255.0) as u8;
    let g = (color.g * 255.0).round().clamp(0.0, 255.0) as u8;
    let b = (color.b * 255.0).round().clamp(0.0, 255.0) as u8;
    let key = (entry.slug, r, g, b);
    let cache = CUSTOM_TINTED_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let handle = {
        let mut guard = cache.lock().expect("custom icon cache");
        guard
            .entry(key)
            .or_insert_with(|| {
                let hex = format!("#{r:02X}{g:02X}{b:02X}");
                let raw = format!(
                    r#"<svg viewBox="{}" xmlns="http://www.w3.org/2000/svg"><path d="{}" fill="{}"/></svg>"#,
                    entry.view_box, entry.path, hex
                );
                svg::Handle::from_memory(raw.into_bytes())
            })
            .clone()
    };
    svg::Svg::new(handle)
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
}

pub fn brand_icon_widget<'a>(
    slug: Option<&str>,
    category: ServiceCategory,
    fallback_hex: &str,
    size: f32,
    is_light: bool,
) -> Element<'a, Message> {
    if let Some(target_slug) = slug {
        if let Some(handle) = brand_icon_cache().get(&(target_slug, is_light)) {
            let (w, h) = match target_slug {
                "disney-plus" => ((size * 1.38).round(), size),
                "amazon-prime" | "prime-video" => ((size * 1.24).round(), size),
                _ => (size, size),
            };
            return svg::Svg::new(handle.clone())
                .width(Length::Fixed(w))
                .height(Length::Fixed(h))
                .into();
        }
    }

    let custom = slug
        .and_then(get_custom_icon)
        .or_else(|| get_custom_icon(default_icon_slug_for_category(category)))
        .unwrap_or(&CUSTOM_ICONS[0]);

    let bg = hex_to_color(fallback_hex);
    let bg_lum = 0.2126 * bg.r.powf(2.2) + 0.7152 * bg.g.powf(2.2) + 0.0722 * bg.b.powf(2.2);
    let fg = if bg_lum > 0.36 { GRAPHITE } else { PAPER };
    let icon_px = (size * 0.62).round().max(11.0);

    container(custom_icon_svg(custom.slug, fg, icon_px))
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
    let is_matte = theme.surface == renewpane_core::domain::settings::SurfaceStyle::CleanMatte;
    let (bg, border_col) = if theme.spec.is_light {
        if is_matte {
            (
                with_alpha(hex_to_color("#E2DDD2"), 0.96),
                with_alpha(GRAPHITE, 0.16),
            )
        } else {
            (with_alpha(Color::WHITE, 0.34), with_alpha(GRAPHITE, 0.14))
        }
    } else if is_matte {
        (
            with_alpha(theme.recessed_well, 0.96),
            with_alpha(PAPER, 0.10),
        )
    } else {
        (
            with_alpha(Color::BLACK, 0.24),
            with_alpha(Color::WHITE, 0.12),
        )
    };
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

pub fn glass_pick_list_style(
    theme: &ResolvedTheme,
) -> impl Fn(&iced::Theme, pick_list::Status) -> pick_list::Style {
    let bg_idle = if theme.spec.is_light {
        with_alpha(hex_to_color("#EAE5DB"), 0.90)
    } else {
        with_alpha(theme.recessed_well, 0.85)
    };
    let bg_hover = if theme.spec.is_light {
        hex_to_color("#E4DFD4")
    } else {
        theme.recessed_well
    };
    let border_idle = if theme.spec.is_light {
        with_alpha(GRAPHITE, 0.20)
    } else {
        with_alpha(PAPER, 0.14)
    };
    let border_open = theme.accent_border();
    let text_color = theme.primary_ink;
    let placeholder_color = theme.muted_ink;
    let rad = theme.control_radius();
    move |_, status| {
        let (bg, border_color) = match status {
            pick_list::Status::Opened => (bg_hover, border_open),
            pick_list::Status::Hovered => (bg_hover, border_idle),
            pick_list::Status::Active => (bg_idle, border_idle),
        };
        pick_list::Style {
            text_color,
            placeholder_color,
            handle_color: text_color,
            background: bg.into(),
            border: Border {
                color: border_color,
                width: 1.0,
                radius: rad.into(),
            },
        }
    }
}

pub fn glass_pick_list_menu_style(
    theme: &ResolvedTheme,
) -> impl Fn(&iced::Theme) -> overlay::menu::Style {
    let bg = if theme.spec.is_light {
        PAPER
    } else {
        hex_to_color("#262523")
    };
    let border_col = if theme.spec.is_light {
        with_alpha(GRAPHITE, 0.24)
    } else {
        with_alpha(PAPER, 0.20)
    };
    let text_color = theme.primary_ink;
    let selected_background = theme.accent_color();
    let selected_text_color = theme.accent_text();
    let rad = theme.control_radius();
    move |_| overlay::menu::Style {
        background: bg.into(),
        border: Border {
            color: border_col,
            width: 1.0,
            radius: rad.into(),
        },
        text_color,
        selected_text_color,
        selected_background: selected_background.into(),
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
                color: with_alpha(SLATE, 0.28),
                width: 1.0,
                radius: radius.into(),
            },
            ..Default::default()
        }
    }
}
