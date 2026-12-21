use bytemuck::{Pod, Zeroable};
use renewpane_core::domain::settings::{
    GlassAccentId, GlassPresetId, GlassPresetSpec, GlassUniformConfig, SurfaceStyle,
};

use crate::theme::palette::hex_to_linear_rgb;

pub mod glass_flags {
    #[allow(dead_code)]
    pub const SHELL_ALPHA_MASK: u32 = 0b11;
    pub const SHELL_OPAQUE: u32 = 0;
    pub const SHELL_DESKTOP: u32 = 1;
    pub const RADAR_BACKDROP: u32 = 1 << 2;
    pub const SURFACE_CLEAN_MATTE: u32 = 1 << 3;

    /// Bitmask flags packed into `GlassCardUniforms.ascii_mode` (preserves 144B struct layout).
    pub const CARD_ASCII_MODE: u32 = 1 << 0;
    pub const CARD_RADAR_BACKDROP: u32 = 1 << 1;
    pub const CARD_CLEAN_MATTE: u32 = 1 << 2;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum GlassElevation {
    #[allow(dead_code)]
    Surface = 0,
    Card = 1,
    FloatingModal = 2,
    Pill = 3,
    TitleBar = 4,
    DangerBomb = 5,
}

impl GlassElevation {
    pub const fn as_u32(self) -> u32 {
        self as u32
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct GlassCardUniforms {
    // Offset 0..16
    pub card_origin: [f32; 2],
    pub card_size: [f32; 2],
    // Offset 16..32
    pub window_size: [f32; 2],
    pub cursor_pos: [f32; 2],
    // Offset 32..48
    pub tint_rgb: [f32; 3],
    pub smoke_alpha: f32,
    // Offset 48..64
    pub rim_rgb: [f32; 3],
    pub rim_intensity: f32,
    // Offset 64..80
    pub ior: f32,
    pub blur_px: f32,
    pub dispersion: f32,
    pub grain_amount: f32,
    // Offset 80..96
    pub corner_radius: f32,
    pub light_angle_rad: f32,
    pub radar_sweep_t: f32,
    pub time_sec: f32,
    // Offset 96..112
    pub accent_rgb: [f32; 3],
    pub accent_strength: f32,
    // Offset 112..128
    pub is_light_preset: u32,
    /// Bit 0 = ascii_mode (`CARD_ASCII_MODE`), bit 1 = radar_backdrop (`CARD_RADAR_BACKDROP`).
    pub ascii_mode: u32,
    pub quality_tier: u32,
    pub elevation: u32,
    // Offset 128..144
    pub hover: f32,
    pub press: f32,
    pub opacity: f32,
    pub accent_mode: u32,
}

impl GlassCardUniforms {
    pub fn from_glass_uniforms(
        base: &GlassUniforms,
        corner_radius: f32,
        elevation: GlassElevation,
        accent_override: Option<([f32; 3], f32)>,
    ) -> Self {
        let (accent_rgb, accent_strength) = match accent_override {
            Some((rgb, strength)) => (rgb, strength.clamp(0.0, 1.0)),
            None if elevation == GlassElevation::DangerBomb => (hex_to_linear_rgb("#C23B3B"), 0.65),
            _ => (base.accent_rgb, base.accent_strength),
        };

        let accent_mode = u32::from(
            accent_override.is_some()
                || elevation == GlassElevation::DangerBomb
                || (elevation == GlassElevation::Pill && base.accent_strength > 0.01),
        );

        let card_backdrop_bits = (base.ascii_mode & glass_flags::CARD_ASCII_MODE)
            | if (base.flags & glass_flags::RADAR_BACKDROP) != 0 {
                glass_flags::CARD_RADAR_BACKDROP
            } else {
                0
            }
            | if (base.flags & glass_flags::SURFACE_CLEAN_MATTE) != 0 {
                glass_flags::CARD_CLEAN_MATTE
            } else {
                0
            };

        Self {
            card_origin: [0.0, 0.0],
            card_size: base.resolution,
            window_size: base.resolution,
            cursor_pos: base.cursor_pos,
            tint_rgb: base.tint_rgb,
            smoke_alpha: base.smoke_alpha,
            rim_rgb: base.rim_rgb,
            rim_intensity: base.rim_intensity,
            ior: base.ior,
            blur_px: base.blur_px,
            dispersion: base.dispersion,
            grain_amount: base.grain_amount,
            corner_radius,
            light_angle_rad: base.light_angle_rad,
            radar_sweep_t: base.radar_sweep_t,
            time_sec: base.time_sec,
            accent_rgb,
            accent_strength,
            is_light_preset: base.is_light_preset,
            ascii_mode: card_backdrop_bits,
            quality_tier: base.quality_tier,
            elevation: elevation.as_u32(),
            hover: 0.0,
            press: 0.0,
            opacity: 1.0,
            accent_mode,
        }
    }

    pub fn active_accent(accent: GlassAccentId) -> Option<([f32; 3], f32)> {
        accent.hex().map(|hex| (hex_to_linear_rgb(hex), 0.85))
    }

    #[allow(dead_code)]
    pub fn crimson_accent() -> ([f32; 3], f32) {
        (hex_to_linear_rgb("#C23B3B"), 0.65)
    }

    pub fn for_capsule(
        base: &GlassUniforms,
        corner_radius: f32,
        accent: GlassAccentId,
        hover: f32,
        press: f32,
        opacity: f32,
    ) -> Self {
        let (accent_rgb, accent_strength, accent_mode) = match Self::active_accent(accent) {
            Some((rgb, strength)) => (rgb, strength, 1u32),
            None => ([0.0, 0.0, 0.0], 0.0, 0u32),
        };
        let card_backdrop_bits = (base.ascii_mode & glass_flags::CARD_ASCII_MODE)
            | if (base.flags & glass_flags::RADAR_BACKDROP) != 0 {
                glass_flags::CARD_RADAR_BACKDROP
            } else {
                0
            }
            | if (base.flags & glass_flags::SURFACE_CLEAN_MATTE) != 0 {
                glass_flags::CARD_CLEAN_MATTE
            } else {
                0
            };
        Self {
            card_origin: [0.0, 0.0],
            card_size: base.resolution,
            window_size: base.resolution,
            cursor_pos: base.cursor_pos,
            tint_rgb: base.tint_rgb,
            smoke_alpha: base.smoke_alpha,
            rim_rgb: base.rim_rgb,
            rim_intensity: base.rim_intensity,
            ior: base.ior,
            blur_px: base.blur_px,
            dispersion: base.dispersion,
            grain_amount: base.grain_amount,
            corner_radius,
            light_angle_rad: base.light_angle_rad,
            radar_sweep_t: base.radar_sweep_t,
            time_sec: base.time_sec,
            accent_rgb,
            accent_strength,
            is_light_preset: base.is_light_preset,
            ascii_mode: card_backdrop_bits,
            quality_tier: base.quality_tier,
            elevation: GlassElevation::Pill.as_u32(),
            hover: hover.clamp(0.0, 1.0),
            press: press.clamp(0.0, 1.0),
            opacity: opacity.clamp(0.0, 1.0),
            accent_mode,
        }
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct GlassUniforms {
    // Offset 0..16
    pub resolution: [f32; 2],
    pub cursor_pos: [f32; 2],
    // Offset 16..32
    pub tint_rgb: [f32; 3],
    pub smoke_alpha: f32,
    // Offset 32..48
    pub rim_rgb: [f32; 3],
    pub rim_intensity: f32,
    // Offset 48..64
    pub ior: f32,
    pub blur_px: f32,
    pub dispersion: f32,
    pub grain_amount: f32,
    // Offset 64..80
    pub corner_radius: f32,
    pub light_angle_rad: f32,
    pub radar_sweep_t: f32,
    pub time_sec: f32,
    // Offset 80..96
    pub accent_rgb: [f32; 3],
    pub accent_strength: f32,
    // Offset 96..112
    pub is_light_preset: u32,
    pub ascii_mode: u32,
    pub quality_tier: u32,
    pub flags: u32,
}

impl GlassUniforms {
    /// Builds GPU uniforms from the decoupled v2.0.0 `(resolved_is_light, surface)` model.
    #[allow(clippy::too_many_arguments)]
    pub fn from_appearance(
        resolved_is_light: bool,
        surface: SurfaceStyle,
        cfg: &GlassUniformConfig,
        accent: GlassAccentId,
        resolution: [f32; 2],
        cursor_pos: [f32; 2],
        corner_radius: f32,
        radar_sweep_t: f32,
        time_sec: f32,
        ascii_mode: bool,
        radar_backdrop: bool,
        shell_desktop: bool,
        quality_tier: u32,
        reduced_transparency: bool,
    ) -> Self {
        let spec = GlassPresetSpec::resolve(resolved_is_light, surface);
        let is_clean_matte = surface == SurfaceStyle::CleanMatte || reduced_transparency;
        let tint_rgb = hex_to_linear_rgb(&spec.glass_tint.to_hex());
        let rim_rgb = hex_to_linear_rgb(&spec.rim_color.to_hex());

        let (ior, blur_px, smoke_alpha, dispersion, grain_amount, rim_intensity) = if is_clean_matte
        {
            (1.0, 0.0, 0.96, 0.0, 0.0, spec.rim_intensity)
        } else {
            (
                cfg.ior.clamp(1.0, 1.55),
                cfg.blur_px.clamp(0.0, 36.0),
                cfg.smoke_alpha.clamp(0.20, 0.96),
                spec.dispersion,
                spec.grain_amount,
                cfg.rim_intensity.clamp(0.0, 1.0),
            )
        };

        let (accent_rgb, accent_strength) = match accent.hex() {
            Some(hex) => (hex_to_linear_rgb(hex), 0.85),
            None => ([0.0, 0.0, 0.0], 0.0),
        };

        let flags = (if shell_desktop {
            glass_flags::SHELL_DESKTOP
        } else {
            glass_flags::SHELL_OPAQUE
        }) | (if radar_backdrop {
            glass_flags::RADAR_BACKDROP
        } else {
            0
        }) | (if is_clean_matte {
            glass_flags::SURFACE_CLEAN_MATTE
        } else {
            0
        });

        Self {
            resolution,
            cursor_pos,
            tint_rgb,
            smoke_alpha,
            rim_rgb,
            rim_intensity,
            ior,
            blur_px,
            dispersion,
            grain_amount,
            corner_radius: corner_radius.clamp(0.0, 28.0),
            light_angle_rad: spec.light_angle_rad,
            radar_sweep_t: radar_sweep_t.clamp(0.0, 1.0),
            time_sec,
            accent_rgb,
            accent_strength,
            is_light_preset: u32::from(spec.is_light),
            ascii_mode: u32::from(ascii_mode),
            quality_tier,
            flags,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn from_config(
        preset: GlassPresetId,
        cfg: &GlassUniformConfig,
        accent: GlassAccentId,
        resolution: [f32; 2],
        cursor_pos: [f32; 2],
        corner_radius: f32,
        radar_sweep_t: f32,
        time_sec: f32,
        ascii_mode: bool,
        radar_backdrop: bool,
        shell_desktop: bool,
        quality_tier: u32,
        reduced_transparency: bool,
    ) -> Self {
        let spec = preset.spec();
        let tint_rgb = hex_to_linear_rgb(&spec.glass_tint.to_hex());
        let rim_rgb = hex_to_linear_rgb(&spec.rim_color.to_hex());

        let (ior, blur_px, smoke_alpha, dispersion, grain_amount) = if reduced_transparency {
            (1.0, 0.0, 0.96, 0.0, 0.0)
        } else {
            (
                cfg.ior.clamp(1.0, 1.55),
                cfg.blur_px.clamp(0.0, 36.0),
                cfg.smoke_alpha.clamp(0.20, 0.96),
                spec.dispersion,
                spec.grain_amount,
            )
        };

        let (accent_rgb, accent_strength) = match accent.hex() {
            Some(hex) => (hex_to_linear_rgb(hex), 0.85),
            None => ([0.0, 0.0, 0.0], 0.0),
        };

        let flags = (if shell_desktop {
            glass_flags::SHELL_DESKTOP
        } else {
            glass_flags::SHELL_OPAQUE
        }) | (if radar_backdrop {
            glass_flags::RADAR_BACKDROP
        } else {
            0
        });

        Self {
            resolution,
            cursor_pos,
            tint_rgb,
            smoke_alpha,
            rim_rgb,
            rim_intensity: cfg.rim_intensity.clamp(0.0, 1.0),
            ior,
            blur_px,
            dispersion,
            grain_amount,
            corner_radius: corner_radius.clamp(0.0, 28.0),
            light_angle_rad: spec.light_angle_rad,
            radar_sweep_t: radar_sweep_t.clamp(0.0, 1.0),
            time_sec,
            accent_rgb,
            accent_strength,
            is_light_preset: u32::from(spec.is_light),
            ascii_mode: u32::from(ascii_mode),
            quality_tier,
            flags,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::mem::{align_of, offset_of, size_of};

    use super::*;

    #[test]
    fn glass_uniforms_layout_is_112_bytes_and_16_byte_aligned() {
        assert_eq!(size_of::<GlassUniforms>(), 112);
        assert!(align_of::<GlassUniforms>() <= 16);
        assert_eq!(offset_of!(GlassUniforms, resolution), 0);
        assert_eq!(offset_of!(GlassUniforms, tint_rgb), 16);
        assert_eq!(offset_of!(GlassUniforms, rim_rgb), 32);
        assert_eq!(offset_of!(GlassUniforms, ior), 48);
        assert_eq!(offset_of!(GlassUniforms, corner_radius), 64);
        assert_eq!(offset_of!(GlassUniforms, accent_rgb), 80);
        assert_eq!(offset_of!(GlassUniforms, is_light_preset), 96);
        assert_eq!(offset_of!(GlassUniforms, flags), 108);
    }

    #[test]
    fn reduced_transparency_forces_opaque_non_refractive_values() {
        let cfg = GlassUniformConfig::default();
        let u = GlassUniforms::from_config(
            GlassPresetId::SmokedObsidian,
            &cfg,
            GlassAccentId::ClearGlass,
            [1180.0, 740.0],
            [590.0, 370.0],
            12.0,
            0.0,
            0.0,
            true,
            false,
            true,
            1,
            true,
        );
        assert_eq!(u.ior, 1.0);
        assert_eq!(u.blur_px, 0.0);
        assert_eq!(u.smoke_alpha, 0.96);
        assert_eq!(u.dispersion, 0.0);
    }

    #[test]
    fn glass_card_uniforms_layout_is_144_bytes_and_16_byte_aligned() {
        assert_eq!(size_of::<GlassCardUniforms>(), 144);
        assert!(align_of::<GlassCardUniforms>() <= 16);
        assert_eq!(offset_of!(GlassCardUniforms, card_origin), 0);
        assert_eq!(offset_of!(GlassCardUniforms, window_size), 16);
        assert_eq!(offset_of!(GlassCardUniforms, tint_rgb), 32);
        assert_eq!(offset_of!(GlassCardUniforms, rim_rgb), 48);
        assert_eq!(offset_of!(GlassCardUniforms, ior), 64);
        assert_eq!(offset_of!(GlassCardUniforms, corner_radius), 80);
        assert_eq!(offset_of!(GlassCardUniforms, accent_rgb), 96);
        assert_eq!(offset_of!(GlassCardUniforms, is_light_preset), 112);
        assert_eq!(offset_of!(GlassCardUniforms, elevation), 124);
        assert_eq!(offset_of!(GlassCardUniforms, hover), 128);
        assert_eq!(offset_of!(GlassCardUniforms, press), 132);
        assert_eq!(offset_of!(GlassCardUniforms, opacity), 136);
        assert_eq!(offset_of!(GlassCardUniforms, accent_mode), 140);
    }

    #[test]
    fn glass_card_elevations_and_danger_bomb_accent_resolve_cleanly() {
        let cfg = GlassUniformConfig::default();
        let base = GlassUniforms::from_config(
            GlassPresetId::SmokedObsidian,
            &cfg,
            GlassAccentId::ClearGlass,
            [1180.0, 740.0],
            [590.0, 370.0],
            12.0,
            0.0,
            0.0,
            true,
            false,
            true,
            1,
            false,
        );

        let card = GlassCardUniforms::from_glass_uniforms(&base, 14.0, GlassElevation::Card, None);
        assert_eq!(card.elevation, GlassElevation::Card.as_u32());
        assert_eq!(card.accent_strength, 0.0);
        assert_eq!(card.accent_mode, 0);
        assert_eq!(card.ascii_mode, glass_flags::CARD_ASCII_MODE);
        assert_eq!(card.opacity, 1.0);

        // Even with a tinted global accent, neutral elevations must keep accent_mode == 0.
        let coral_base = GlassUniforms::from_config(
            GlassPresetId::SmokedObsidian,
            &cfg,
            GlassAccentId::Coral,
            [1180.0, 740.0],
            [590.0, 370.0],
            12.0,
            0.0,
            0.0,
            false,
            true,
            true,
            1,
            false,
        );
        for elev in [
            GlassElevation::Surface,
            GlassElevation::Card,
            GlassElevation::FloatingModal,
            GlassElevation::TitleBar,
        ] {
            let neutral = GlassCardUniforms::from_glass_uniforms(&coral_base, 12.0, elev, None);
            assert_eq!(neutral.accent_mode, 0);
            assert_eq!(neutral.ascii_mode, glass_flags::CARD_RADAR_BACKDROP);
        }

        let bomb =
            GlassCardUniforms::from_glass_uniforms(&base, 14.0, GlassElevation::DangerBomb, None);
        assert_eq!(bomb.elevation, GlassElevation::DangerBomb.as_u32());
        assert!(bomb.accent_strength > 0.5);
        assert!(bomb.accent_rgb[0] > bomb.accent_rgb[2]);
        assert_eq!(bomb.accent_mode, 1);
    }

    #[test]
    fn active_accent_uses_iec_linear_rgb_and_flags_encode_radar_backdrop() {
        assert!(GlassCardUniforms::active_accent(GlassAccentId::ClearGlass).is_none());

        let (coral_rgb, strength) =
            GlassCardUniforms::active_accent(GlassAccentId::Coral).expect("coral accent");
        assert!((strength - 0.85).abs() < 1e-6);
        let expected = hex_to_linear_rgb("#E2664B");
        assert_eq!(coral_rgb, expected);

        let cfg = GlassUniformConfig::default();
        let u_radar = GlassUniforms::from_config(
            GlassPresetId::LiquidGlass,
            &cfg,
            GlassAccentId::Coral,
            [1180.0, 740.0],
            [590.0, 370.0],
            12.0,
            0.0,
            0.0,
            false,
            true,
            true,
            1,
            false,
        );
        assert_ne!(u_radar.flags & glass_flags::RADAR_BACKDROP, 0);
        assert_eq!(
            u_radar.flags & glass_flags::SHELL_ALPHA_MASK,
            glass_flags::SHELL_DESKTOP
        );
        assert_eq!(u_radar.accent_rgb, expected);
        assert!((u_radar.accent_strength - 0.85).abs() < 1e-6);

        let capsule =
            GlassCardUniforms::for_capsule(&u_radar, 10.0, GlassAccentId::Sage, 0.4, 0.2, 0.9);
        assert_eq!(capsule.elevation, GlassElevation::Pill.as_u32());
        assert_eq!(capsule.accent_mode, 1);
        assert_eq!(capsule.ascii_mode, glass_flags::CARD_RADAR_BACKDROP);
        assert_eq!(capsule.accent_rgb, hex_to_linear_rgb("#6E8A6A"));
        assert!((capsule.hover - 0.4).abs() < 1e-6);
        assert!((capsule.press - 0.2).abs() < 1e-6);
        assert!((capsule.opacity - 0.9).abs() < 1e-6);
    }

    #[test]
    fn corner_radius_clamps_to_zero_through_twenty_eight() {
        let cfg = GlassUniformConfig::default();
        assert!((cfg.corner_radius - 14.0).abs() < 1e-6);

        let make = |r: f32| {
            GlassUniforms::from_config(
                GlassPresetId::LiquidGlass,
                &cfg,
                GlassAccentId::ClearGlass,
                [1180.0, 740.0],
                [590.0, 370.0],
                r,
                0.0,
                0.0,
                false,
                false,
                true,
                1,
                false,
            )
        };

        assert!((make(-5.0).corner_radius - 0.0).abs() < 1e-6);
        assert!((make(14.0).corner_radius - 14.0).abs() < 1e-6);
        assert!((make(42.0).corner_radius - 28.0).abs() < 1e-6);
    }

    #[test]
    fn glass_uniforms_keeps_preset_dispersion_grain_and_light_angle_defaults() {
        // Extreme saved values that must be overridden by clean preset.spec() defaults
        let cfg = GlassUniformConfig {
            smoke_alpha: 0.62,
            blur_px: 24.0,
            corner_radius: 18.0,
            rim_intensity: 0.55,
            ior: 1.48,
            dispersion: 0.95,
            grain_amount: 0.09,
            light_angle_rad: 1.23,
            ..Default::default()
        };

        let preset = GlassPresetId::SmokedObsidian;
        let spec = preset.spec();
        let u = GlassUniforms::from_config(
            preset,
            &cfg,
            GlassAccentId::Sage,
            [1280.0, 800.0],
            [640.0, 400.0],
            cfg.corner_radius,
            0.0,
            0.0,
            false,
            false,
            true,
            1,
            false,
        );

        assert!((u.smoke_alpha - 0.62).abs() < 1e-6);
        assert!((u.blur_px - 24.0).abs() < 1e-6);
        assert!((u.corner_radius - 18.0).abs() < 1e-6);
        assert!((u.rim_intensity - 0.55).abs() < 1e-6);
        assert!((u.ior - 1.48).abs() < 1e-6);
        assert!((u.dispersion - spec.dispersion).abs() < 1e-6);
        assert!((u.grain_amount - spec.grain_amount).abs() < 1e-6);
        assert!((u.light_angle_rad - spec.light_angle_rad).abs() < 1e-6);
    }
}
