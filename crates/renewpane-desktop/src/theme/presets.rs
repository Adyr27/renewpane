use iced::{Border, Color};
use renewpane_core::domain::settings::{
    GlassAccentId, GlassPresetId, GlassPresetSpec, GlassUniformConfig, SurfaceStyle, TextScale,
    ThemeMode,
};

use super::palette::{hex_to_color, with_alpha, GRAPHITE, GRAPHITE_950, PAPER};
use crate::glass::quality::EffectiveQualityTier;
use crate::glass::uniforms::{GlassCardUniforms, GlassUniforms};

#[derive(Debug, Clone)]
pub struct ResolvedTheme {
    pub spec: GlassPresetSpec,
    #[allow(dead_code)]
    pub mode: ThemeMode,
    pub surface: SurfaceStyle,
    pub accent: GlassAccentId,
    pub text_scale: TextScale,
    #[allow(dead_code)]
    pub radar_backdrop: bool,
    pub base_canvas: Color,
    pub recessed_well: Color,
    pub elevated_glass: Color,
    pub primary_ink: Color,
    pub muted_ink: Color,
    pub hairline: Color,
    pub base_uniforms: GlassUniforms,
    pub quality_tier: EffectiveQualityTier,
}

impl ResolvedTheme {
    #[allow(dead_code)]
    pub fn from_preset(id: GlassPresetId, smoke_alpha: f32) -> Self {
        let cfg = GlassUniformConfig {
            smoke_alpha,
            ..GlassUniformConfig::default()
        };
        let uniforms = GlassUniforms::from_config(
            id,
            &cfg,
            GlassAccentId::ClearGlass,
            [1180.0, 740.0],
            [590.0, 370.0],
            cfg.corner_radius,
            0.0,
            0.0,
            false,
            false,
            true,
            1,
            false,
        );
        Self::from_preset_with_glass(
            id,
            GlassAccentId::ClearGlass,
            TextScale::Normal,
            false,
            uniforms,
            EffectiveQualityTier::Tier1Full,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn from_appearance(
        mode: ThemeMode,
        resolved_is_light: bool,
        surface: SurfaceStyle,
        accent: GlassAccentId,
        text_scale: TextScale,
        radar_backdrop: bool,
        base_uniforms: GlassUniforms,
        quality_tier: EffectiveQualityTier,
    ) -> Self {
        let spec = GlassPresetSpec::resolve(resolved_is_light, surface);
        let base_canvas = hex_to_color(&spec.base_canvas.to_hex());
        let recessed_well = hex_to_color(&spec.recessed_well.to_hex());
        let glass_tint = hex_to_color(&spec.glass_tint.to_hex());
        let primary_ink = hex_to_color(&spec.primary_ink.to_hex());
        let muted_ink = hex_to_color(&spec.muted_ink.to_hex());
        let rim = hex_to_color(&spec.rim_color.to_hex());

        let hairline = match (spec.is_light, surface) {
            (true, SurfaceStyle::LiquidGlass) => with_alpha(GRAPHITE, 0.14),
            (true, SurfaceStyle::CleanMatte) => with_alpha(GRAPHITE, 0.16),
            (false, SurfaceStyle::LiquidGlass) => with_alpha(rim, 0.14),
            (false, SurfaceStyle::CleanMatte) => with_alpha(rim, 0.09),
        };

        let elevated_alpha = if surface == SurfaceStyle::CleanMatte {
            1.0
        } else {
            base_uniforms.smoke_alpha.clamp(0.28, 0.96)
        };

        Self {
            spec,
            mode,
            surface,
            accent,
            text_scale,
            radar_backdrop,
            base_canvas,
            recessed_well,
            elevated_glass: with_alpha(glass_tint, elevated_alpha),
            primary_ink,
            muted_ink,
            hairline,
            base_uniforms,
            quality_tier,
        }
    }

    pub fn from_preset_with_glass(
        id: GlassPresetId,
        accent: GlassAccentId,
        text_scale: TextScale,
        radar_backdrop: bool,
        base_uniforms: GlassUniforms,
        quality_tier: EffectiveQualityTier,
    ) -> Self {
        let (mode, surface) = id.to_appearance();
        let resolved_is_light = id.spec().is_light;
        Self::from_appearance(
            mode,
            resolved_is_light,
            surface,
            accent,
            text_scale,
            radar_backdrop,
            base_uniforms,
            quality_tier,
        )
    }

    /// Blueprint §5.2B active pill/chip translucent glass fill (NEVER flat white on Dark!).
    pub fn accent_color(&self) -> Color {
        match (self.spec.is_light, self.accent) {
            // Dark Mode — translucent tinted crystal
            (false, GlassAccentId::ClearGlass) => with_alpha(Color::WHITE, 0.12),
            (false, GlassAccentId::Coral) => with_alpha(hex_to_color("#E2664B"), 0.22),
            (false, GlassAccentId::Sage) => with_alpha(hex_to_color("#6E8A6A"), 0.24),
            (false, GlassAccentId::Sky) => with_alpha(hex_to_color("#4C93C9"), 0.22),
            (false, GlassAccentId::Amber) => with_alpha(hex_to_color("#E0A23A"), 0.18),
            // Light Mode — luminous frosted crystal
            (true, GlassAccentId::ClearGlass) => with_alpha(Color::WHITE, 0.78),
            (true, GlassAccentId::Coral) => with_alpha(hex_to_color("#E2664B"), 0.16),
            (true, GlassAccentId::Sage) => with_alpha(hex_to_color("#6E8A6A"), 0.18),
            (true, GlassAccentId::Sky) => with_alpha(hex_to_color("#4C93C9"), 0.18),
            (true, GlassAccentId::Amber) => with_alpha(hex_to_color("#E0A23A"), 0.20),
        }
    }

    /// Blueprint §5.2B specular glass border.
    pub fn accent_border(&self) -> Color {
        match (self.spec.is_light, self.accent) {
            (false, GlassAccentId::ClearGlass) => with_alpha(Color::WHITE, 0.34),
            (false, _) => with_alpha(hex_to_color(self.accent.hex().unwrap_or("#FFFFFF")), 0.72),
            (true, GlassAccentId::ClearGlass) => with_alpha(GRAPHITE, 0.26),
            (true, _) => with_alpha(hex_to_color(self.accent.hex().unwrap_or("#1F1E1C")), 0.74),
        }
    }

    /// Blueprint §5.2B active pill ink (>= 12.0:1 verified contrast across all 5 accents).
    pub fn accent_text(&self) -> Color {
        if self.spec.is_light {
            GRAPHITE_950
        } else {
            Color::WHITE
        }
    }

    pub fn capsule_text(&self) -> Color {
        if self.spec.is_light {
            GRAPHITE_950
        } else {
            Color::WHITE
        }
    }

    /// Blueprint §5.2B Primary CTA smoked/frosted crystal background.
    pub fn primary_cta_bg(&self) -> Color {
        if self.spec.is_light {
            match self.accent {
                GlassAccentId::ClearGlass => with_alpha(GRAPHITE_950, 0.88),
                GlassAccentId::Coral => {
                    mix_color(Color::WHITE, hex_to_color("#E2664B"), 0.22, 0.82)
                }
                GlassAccentId::Sage => mix_color(Color::WHITE, hex_to_color("#6E8A6A"), 0.24, 0.82),
                GlassAccentId::Sky => mix_color(Color::WHITE, hex_to_color("#4C93C9"), 0.22, 0.82),
                GlassAccentId::Amber => {
                    mix_color(Color::WHITE, hex_to_color("#E0A23A"), 0.24, 0.82)
                }
            }
        } else {
            let base = hex_to_color("#171614");
            match self.accent {
                GlassAccentId::ClearGlass => mix_color(base, PAPER, 0.13, 0.86),
                GlassAccentId::Coral => mix_color(base, hex_to_color("#E2664B"), 0.26, 0.86),
                GlassAccentId::Sage => mix_color(base, hex_to_color("#6E8A6A"), 0.28, 0.86),
                GlassAccentId::Sky => mix_color(base, hex_to_color("#4C93C9"), 0.26, 0.86),
                GlassAccentId::Amber => mix_color(base, hex_to_color("#E0A23A"), 0.20, 0.86),
            }
        }
    }

    pub fn primary_cta_border(&self) -> Color {
        match (self.spec.is_light, self.accent) {
            (false, GlassAccentId::ClearGlass) => with_alpha(Color::WHITE, 0.42),
            (false, _) => with_alpha(hex_to_color(self.accent.hex().unwrap_or("#FFFFFF")), 0.82),
            (true, GlassAccentId::ClearGlass) => with_alpha(Color::WHITE, 0.30),
            (true, _) => with_alpha(hex_to_color(self.accent.hex().unwrap_or("#141312")), 0.82),
        }
    }

    pub fn primary_cta_text(&self) -> Color {
        match (self.spec.is_light, self.accent) {
            (true, GlassAccentId::ClearGlass) => Color::WHITE,
            (true, _) => GRAPHITE_950,
            (false, _) => Color::WHITE,
        }
    }

    pub fn primary_cta_style(
        &self,
        radius: f32,
    ) -> impl Fn(&iced::Theme, iced::widget::button::Status) -> iced::widget::button::Style {
        let bg = self.primary_cta_bg();
        let border_col = self.primary_cta_border();
        let text_col = self.primary_cta_text();
        move |_, status| {
            let factor = match status {
                iced::widget::button::Status::Hovered => 1.08,
                iced::widget::button::Status::Pressed => 0.90,
                _ => 1.0,
            };
            let adj = Color {
                a: (bg.a * factor).clamp(0.0, 0.96),
                ..bg
            };
            iced::widget::button::Style {
                background: Some(adj.into()),
                text_color: text_col,
                border: Border {
                    color: border_col,
                    width: 1.0,
                    radius: radius.into(),
                },
                ..Default::default()
            }
        }
    }

    pub fn active_pill_style(
        &self,
        radius: f32,
    ) -> impl Fn(&iced::Theme, iced::widget::button::Status) -> iced::widget::button::Style {
        let bg = self.accent_color();
        let border_col = self.accent_border();
        let text_col = self.accent_text();
        move |_, status| {
            let factor = match status {
                iced::widget::button::Status::Hovered => 1.18,
                iced::widget::button::Status::Pressed => 0.90,
                _ => 1.0,
            };
            let adj = Color {
                a: (bg.a * factor).clamp(0.0, 0.92),
                ..bg
            };
            iced::widget::button::Style {
                background: Some(adj.into()),
                text_color: text_col,
                border: Border {
                    color: border_col,
                    width: 1.0,
                    radius: radius.into(),
                },
                ..Default::default()
            }
        }
    }

    pub fn scale_font(&self, base_px: f32) -> f32 {
        (base_px * self.text_scale.factor()).round()
    }

    pub fn shell_radius(&self) -> f32 {
        self.base_uniforms.corner_radius.clamp(0.0, 28.0)
    }

    pub fn card_radius(&self) -> f32 {
        self.shell_radius()
    }

    pub fn modal_radius(&self) -> f32 {
        let r = self.shell_radius();
        if r <= 0.5 {
            0.0
        } else {
            (r + 2.0).min(30.0)
        }
    }

    pub fn control_radius(&self) -> f32 {
        let r = self.shell_radius();
        if r <= 0.5 {
            0.0
        } else {
            (r * 0.58).round().clamp(1.0, 16.0)
        }
    }

    pub fn well_radius(&self) -> f32 {
        let c = self.control_radius();
        if c <= 0.5 {
            0.0
        } else {
            (c + 2.0).min(18.0)
        }
    }

    pub fn capsule_style(&self, corner_radius: f32) -> GlassCardUniforms {
        GlassCardUniforms::for_capsule(
            &self.base_uniforms,
            corner_radius,
            self.accent,
            0.0,
            0.0,
            1.0,
        )
    }

    pub fn neutral_capsule_style(&self, corner_radius: f32) -> GlassCardUniforms {
        GlassCardUniforms::for_capsule(
            &self.base_uniforms,
            corner_radius,
            GlassAccentId::ClearGlass,
            0.0,
            0.0,
            1.0,
        )
    }
}

fn mix_color(base: Color, tint: Color, t: f32, alpha: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    Color {
        r: base.r * (1.0 - t) + tint.r * t,
        g: base.g * (1.0 - t) + tint.g * t,
        b: base.b * (1.0 - t) + tint.b * t,
        a: alpha.clamp(0.0, 1.0),
    }
}
