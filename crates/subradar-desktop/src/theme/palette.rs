use iced::Color;

/// Locked 10-color clean neutral palette + elevation neutrals (zero neon).
pub const PAPER: Color = Color::from_rgb(0.9529, 0.9451, 0.9255); // #F3F1EC
pub const SLATE: Color = Color::from_rgb(0.4196, 0.4353, 0.4627); // #6B6F76
pub const GRAPHITE: Color = Color::from_rgb(0.1216, 0.1176, 0.1098); // #1F1E1C
#[allow(dead_code)]
pub const SKY: Color = Color::from_rgb(0.2980, 0.5765, 0.7882); // #4C93C9
#[allow(dead_code)]
pub const CORAL: Color = Color::from_rgb(0.8863, 0.4000, 0.2941); // #E2664B
pub const AMBER: Color = Color::from_rgb(0.8784, 0.6353, 0.2275); // #E0A23A
pub const SAGE: Color = Color::from_rgb(0.4314, 0.5412, 0.4157); // #6E8A6A
pub const CRIMSON: Color = Color::from_rgb(0.7608, 0.2314, 0.2314); // #C23B3B

pub const GRAPHITE_950: Color = Color::from_rgb(0.0784, 0.0745, 0.0706); // #141312
#[allow(dead_code)]
pub const STONE_400: Color = Color::from_rgb(0.7490, 0.7373, 0.7137); // #BFBCB6

pub fn with_alpha(color: Color, a: f32) -> Color {
    Color { a, ..color }
}

pub fn scale_alpha(color: Color, factor: f32) -> Color {
    Color {
        a: (color.a * factor).clamp(0.0, 1.0),
        ..color
    }
}

pub fn hex_to_color(hex: &str) -> Color {
    let trimmed = hex.trim().trim_start_matches('#');
    if trimmed.len() != 6 {
        return GRAPHITE;
    }
    let r = u8::from_str_radix(&trimmed[0..2], 16).unwrap_or(31);
    let g = u8::from_str_radix(&trimmed[2..4], 16).unwrap_or(30);
    let b = u8::from_str_radix(&trimmed[4..6], 16).unwrap_or(28);
    Color::from_rgb8(r, g, b)
}

pub fn srgb_channel_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

pub fn hex_to_linear_rgb(hex: &str) -> [f32; 3] {
    let c = hex_to_color(hex);
    [
        srgb_channel_to_linear(c.r),
        srgb_channel_to_linear(c.g),
        srgb_channel_to_linear(c.b),
    ]
}
