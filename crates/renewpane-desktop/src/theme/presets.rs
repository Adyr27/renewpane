use iced::{Border, Color};
use renewpane_core::domain::settings::{
    GlassAccentId, GlassPresetId, GlassPresetSpec, GlassUniformConfig, TextScale,
};

use super::palette::{hex_to_color, with_alpha, GRAPHITE, PAPER};
use crate::glass::quality::EffectiveQualityTier;
use crate::glass::uniforms::{GlassCardUniforms, GlassUniforms};

#[derive(Debug, Clone)]
pub struct ResolvedTheme {
    pub spec: GlassPresetSpec,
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
            GlassAccentId::LiquidGlass,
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
            GlassAccentId::LiquidGlass,
            TextScale::Normal,
            false,
            uniforms,
            EffectiveQualityTier::Tier1Full,
        )
    }

    pub fn from_preset_with_glass(
        id: GlassPresetId,
        accent: GlassAccentId,
        text_scale: TextScale,
        radar_backdrop: bool,
        base_uniforms: GlassUniforms,
        quality_tier: EffectiveQualityTier,
    ) -> Self {
        let spec = id.spec();
        let base_canvas = hex_to_color(&spec.base_canvas.to_hex());
        let recessed_well = hex_to_color(&spec.recessed_well.to_hex());
        let glass_tint = hex_to_color(&spec.glass_tint.to_hex());
        let primary_ink = hex_to_color(&spec.primary_ink.to_hex());
        let muted_ink = hex_to_color(&spec.muted_ink.to_hex());
        let rim = hex_to_color(&spec.rim_color.to_hex());

        let hairline = if spec.is_light {
            with_alpha(GRAPHITE, 0.18)
        } else {
            with_alpha(rim, 0.085)
        };

        Self {
            spec,
            accent,
            text_scale,
            radar_backdrop,
            base_canvas,
            recessed_well,
            elevated_glass: with_alpha(glass_tint, base_uniforms.smoke_alpha.clamp(0.20, 0.96)),
            primary_ink,
            muted_ink,
            hairline,
            base_uniforms,
            quality_tier,
        }
    }

    pub fn accent_color(&self) -> Color {
        match self.accent.hex() {
            Some(hex) => {
                let alpha = if self.spec.is_light { 0.34 } else { 0.26 };
                with_alpha(hex_to_color(hex), alpha)
            }
            None => {
                if self.spec.is_light {
                    with_alpha(GRAPHITE, 0.16)
                } else {
                    with_alpha(PAPER, 0.94)
                }
            }
        }
    }

    pub fn accent_border(&self) -> Color {
        match self.accent.hex() {
            Some(hex) => with_alpha(hex_to_color(hex), 0.72),
            None => {
                if self.spec.is_light {
                    with_alpha(GRAPHITE, 0.58)
                } else {
                    PAPER
                }
            }
        }
    }

    pub fn accent_text(&self) -> Color {
        if self.spec.is_light || self.accent.hex().is_none() {
            GRAPHITE
        } else {
            PAPER
        }
    }

    pub fn capsule_text(&self) -> Color {
        if self.spec.is_light {
            GRAPHITE
        } else {
            PAPER
        }
    }

    pub fn primary_cta_bg(&self) -> Color {
        match self.accent.hex() {
            Some(_) => self.accent_color(),
            None => {
                if self.spec.is_light {
                    with_alpha(GRAPHITE, 0.92)
                } else {
                    with_alpha(PAPER, 0.94)
                }
            }
        }
    }

    pub fn primary_cta_border(&self) -> Color {
        match self.accent.hex() {
            Some(_) => self.accent_border(),
            None => {
                if self.spec.is_light {
                    GRAPHITE
                } else {
                    PAPER
                }
            }
        }
    }

    pub fn primary_cta_text(&self) -> Color {
        match self.accent.hex() {
            Some(_) => self.accent_text(),
            None => {
                if self.spec.is_light {
                    PAPER
                } else {
                    GRAPHITE
                }
            }
        }
    }

    pub fn primary_cta_style(
        &self,
        radius: f32,
    ) -> impl Fn(&iced::Theme, iced::widget::button::Status) -> iced::widget::button::Style {
        let is_neutral = self.accent.hex().is_none();
        let bg = self.primary_cta_bg();
        let border_col = self.primary_cta_border();
        let text_col = self.primary_cta_text();
        move |_, status| {
            let factor = if is_neutral {
                match status {
                    iced::widget::button::Status::Hovered => 1.08,
                    iced::widget::button::Status::Pressed => 0.88,
                    _ => 1.0,
                }
            } else {
                match status {
                    iced::widget::button::Status::Hovered => 1.12,
                    iced::widget::button::Status::Pressed => 0.90,
                    _ => 1.0,
                }
            };
            let max_a = if is_neutral { 1.0 } else { 0.92 };
            let adj = Color {
                a: (bg.a * factor).clamp(0.0, max_a),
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
        let is_neutral_dark = self.accent.hex().is_none() && !self.spec.is_light;
        let bg = self.accent_color();
        let border_col = self.accent_border();
        let text_col = self.accent_text();
        move |_, status| {
            let factor = match status {
                iced::widget::button::Status::Hovered => {
                    if is_neutral_dark {
                        1.08
                    } else {
                        1.12
                    }
                }
                iced::widget::button::Status::Pressed => 0.90,
                _ => 1.0,
            };
            let max_a = if is_neutral_dark { 1.0 } else { 0.92 };
            let adj = Color {
                a: (bg.a * factor).clamp(0.0, max_a),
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
            GlassAccentId::LiquidGlass,
            0.0,
            0.0,
            1.0,
        )
    }
}
