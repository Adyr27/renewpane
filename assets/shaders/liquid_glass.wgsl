struct GlassUniforms {
    resolution: vec2<f32>,
    cursor_pos: vec2<f32>,
    tint_rgb: vec3<f32>,
    smoke_alpha: f32,
    rim_rgb: vec3<f32>,
    rim_intensity: f32,
    ior: f32,
    blur_px: f32,
    dispersion: f32,
    grain_amount: f32,
    corner_radius: f32,
    light_angle_rad: f32,
    radar_sweep_t: f32,
    time_sec: f32,
    accent_rgb: vec3<f32>,
    accent_strength: f32,
    is_light_preset: u32,
    ascii_mode: u32,
    quality_tier: u32,
    flags: u32,
};

@group(0) @binding(0)
var<uniform> u: GlassUniforms;

struct VertexOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vid: u32) -> VertexOut {
    // Full-screen triangle covering clip space [-1, 1]
    let x = f32((vid << 1u) & 2u) * 2.0 - 1.0;
    let y = 1.0 - f32(vid & 2u) * 2.0;
    var out: VertexOut;
    out.clip_pos = vec4<f32>(x, y, 0.0, 1.0);
    out.uv = vec2<f32>(x * 0.5 + 0.5, 0.5 - y * 0.5);
    return out;
}

fn relative_luminance(lin_rgb: vec3<f32>) -> f32 {
    return dot(lin_rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
}

fn hash12(p: vec2<f32>) -> f32 {
    var p3 = fract(vec3<f32>(p.xyx) * 0.1031);
    p3 = p3 + dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

// Continuous-curvature Squircle SDF (n = 4.0)
fn sd_squircle(p: vec2<f32>, half_size: vec2<f32>, radius: f32) -> f32 {
    if (radius <= 0.5) {
        let d = abs(p) - half_size;
        return length(max(d, vec2<f32>(0.0))) + min(max(d.x, d.y), 0.0);
    }
    let r = min(radius, min(half_size.x, half_size.y));
    let q = abs(p) - (half_size - vec2<f32>(r));
    let outside = max(q, vec2<f32>(0.0));
    let n = 4.0;
    let p_norm = pow(pow(outside.x, n) + pow(outside.y, n), 1.0 / n);
    let inside = min(max(q.x, q.y), 0.0);
    return p_norm + inside - r;
}

// Procedural monochrome Braille radar pattern (active only when RADAR_BACKDROP flag bit 2 is set)
fn sample_radar_pattern(px: vec2<f32>, res: vec2<f32>) -> f32 {
    if ((u.flags & 4u) == 0u) {
        return 0.0;
    }

    // Center radar in lower-right quadrant of the panel
    let center = vec2<f32>(res.x * 0.68, res.y * 0.62);
    let max_r = min(res.x, res.y) * 0.42;
    let delta = px - center;
    let dist = length(delta);

    var pattern = 0.0;

    // 3 concentric dotted Braille rings at 0.33R, 0.66R, 1.00R
    let angle = atan2(delta.y, delta.x);
    let dot_tick = step(0.45, fract(angle * 24.0 / 6.2831853));
    for (var i = 1; i <= 3; i = i + 1) {
        let ring_r = max_r * (f32(i) / 3.0);
        let ring_band = 1.0 - smoothstep(0.0, 2.0, abs(dist - ring_r));
        pattern = max(pattern, ring_band * dot_tick * 0.18);
    }

    // Orthogonal crosshair ticks
    let on_axis_x = (1.0 - smoothstep(0.0, 1.0, abs(delta.y))) * step(dist, max_r);
    let on_axis_y = (1.0 - smoothstep(0.0, 1.0, abs(delta.x))) * step(dist, max_r);
    let tick_dash = step(0.5, fract(dist / 10.0));
    pattern = max(pattern, max(on_axis_x, on_axis_y) * tick_dash * 0.10);

    // Subtle dot-matrix grid
    let cell = fract(px / 18.0) - vec2<f32>(0.5);
    let grid_dot = 1.0 - smoothstep(0.06, 0.14, length(cell));
    pattern = max(pattern, grid_dot * 0.045);

    // One-shot 650ms launch/update radar sweep (0 at rest)
    if (u.radar_sweep_t > 0.001 && u.radar_sweep_t < 0.999 && dist <= max_r) {
        let sweep_angle = u.radar_sweep_t * 6.2831853 - 1.5707963;
        var diff = angle - sweep_angle;
        diff = diff - floor(diff / 6.2831853 + 0.5) * 6.2831853;
        if (diff <= 0.0 && diff > -0.65) {
            let trail = (1.0 + diff / 0.65) * (1.0 - u.radar_sweep_t * 0.35);
            pattern = max(pattern, trail * 0.20);
        }
    }

    return clamp(pattern, 0.0, 0.24);
}

// Procedural monochrome ASCII/Braille radar backdrop behind the glass (used in SHELL_OPAQUE mode)
fn sample_radar_backdrop(px: vec2<f32>, res: vec2<f32>) -> vec3<f32> {
    let is_light = u.is_light_preset != 0u;
    let is_clean_matte = (u.flags & 8u) != 0u;
    // Base canvas: Graphite-950 (#141312) or Warm Parchment (#EAE5DC)
    let base_col = select(
        vec3<f32>(0.00700, 0.00651, 0.00605),
        select(vec3<f32>(0.82200, 0.78500, 0.71500), vec3<f32>(0.86300, 0.83100, 0.76100), is_clean_matte),
        is_light
    );
    let ink_col = select(
        vec3<f32>(0.89627, 0.87962, 0.83880),
        vec3<f32>(0.01370, 0.01298, 0.01161),
        is_light
    );

    var lit_base = base_col;
    if (!is_clean_matte) {
        let norm_pos = px / res;
        // Two soft warm-neutral ambient studio orbs (zero neon) so glass bevels refract real depth
        let orb1_dist = length(norm_pos - vec2<f32>(0.22, 0.16));
        let orb2_dist = length(norm_pos - vec2<f32>(0.78, 0.82));
        let orb1 = (1.0 - smoothstep(0.0, 0.85, orb1_dist));
        let orb2 = (1.0 - smoothstep(0.0, 0.90, orb2_dist));
        let orb1_col = select(vec3<f32>(0.018, 0.016, 0.014), vec3<f32>(0.915, 0.890, 0.830), is_light);
        let orb2_col = select(vec3<f32>(0.012, 0.011, 0.010), vec3<f32>(0.716, 0.672, 0.590), is_light);
        lit_base = mix(base_col, orb1_col, orb1 * select(0.55, 0.52, is_light));
        lit_base = mix(lit_base, orb2_col, orb2 * select(0.45, 0.42, is_light));
    }

    let pattern = sample_radar_pattern(px, res);
    if (pattern <= 0.0001) {
        return lit_base;
    }
    return mix(lit_base, ink_col, clamp(pattern, 0.0, 0.24));
}

// 9-tap Dual-Kawase-style separable blur over the procedural backdrop
fn sample_blurred_backdrop(px: vec2<f32>, res: vec2<f32>, blur_px: f32) -> vec3<f32> {
    if (blur_px <= 0.5) {
        return sample_radar_backdrop(px, res);
    }
    let r = clamp(blur_px, 0.0, 36.0) * 0.45;
    var acc = sample_radar_backdrop(px, res) * 0.25;
    acc = acc + sample_radar_backdrop(px + vec2<f32>( r,  0.0), res) * 0.125;
    acc = acc + sample_radar_backdrop(px + vec2<f32>(-r,  0.0), res) * 0.125;
    acc = acc + sample_radar_backdrop(px + vec2<f32>( 0.0,  r), res) * 0.125;
    acc = acc + sample_radar_backdrop(px + vec2<f32>( 0.0, -r), res) * 0.125;
    let d = r * 0.7071;
    acc = acc + sample_radar_backdrop(px + vec2<f32>( d,  d), res) * 0.0625;
    acc = acc + sample_radar_backdrop(px + vec2<f32>(-d,  d), res) * 0.0625;
    acc = acc + sample_radar_backdrop(px + vec2<f32>( d, -d), res) * 0.0625;
    acc = acc + sample_radar_backdrop(px + vec2<f32>(-d, -d), res) * 0.0625;
    return acc;
}

// WCAG 2.1 AA Luminance Clamp
fn clamp_glass_contrast(
    refracted_lin: vec3<f32>,
    tint_lin: vec3<f32>,
    base_alpha: f32,
    is_light: u32,
    y_bound: f32,
) -> vec3<f32> {
    let mixed = mix(refracted_lin, tint_lin, base_alpha);
    let y_mix = relative_luminance(mixed);
    let y_tint = relative_luminance(tint_lin);

    if (is_light == 0u) {
        if (y_mix > y_bound && y_mix > y_tint) {
            let need = clamp((y_mix - y_bound) / max(y_mix - y_tint, 0.0001), 0.0, 1.0);
            let boost = smoothstep(0.0, 1.0, need);
            return mix(mixed, tint_lin, boost);
        }
    } else {
        if (y_mix < y_bound && y_tint > y_mix) {
            let need = clamp((y_bound - y_mix) / max(y_tint - y_mix, 0.0001), 0.0, 1.0);
            let boost = smoothstep(0.0, 1.0, need);
            return mix(mixed, tint_lin, boost);
        }
    }
    return mixed;
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    let res = max(u.resolution, vec2<f32>(1.0, 1.0));
    let px = in.uv * res;
    let half_size = res * 0.5;
    let p = px - half_size;

    let dist_px = sd_squircle(p, half_size - vec2<f32>(1.0), u.corner_radius);
    let mask = 1.0 - smoothstep(-0.75, 0.75, dist_px);
    if (mask <= 0.001) {
        return vec4<f32>(0.0, 0.0, 0.0, 0.0);
    }

    // Bevel normal confined to outer 14px rim so interior text stays crisp
    let bevel_px = 14.0;
    let bevel_t = clamp(1.0 - (-dist_px / bevel_px), 0.0, 1.0);
    let edge_weight = smoothstep(0.0, 1.0, bevel_t);

    let eps = 1.0;
    let gx = sd_squircle(p + vec2<f32>(eps, 0.0), half_size - vec2<f32>(1.0), u.corner_radius)
           - sd_squircle(p - vec2<f32>(eps, 0.0), half_size - vec2<f32>(1.0), u.corner_radius);
    let gy = sd_squircle(p + vec2<f32>(0.0, eps), half_size - vec2<f32>(1.0), u.corner_radius)
           - sd_squircle(p - vec2<f32>(0.0, eps), half_size - vec2<f32>(1.0), u.corner_radius);
    let grad = normalize(vec2<f32>(gx, gy) + vec2<f32>(0.0001));
    let normal_xy = grad * edge_weight;
    let normal = normalize(vec3<f32>(normal_xy, max(0.25, 1.0 - edge_weight * 0.65)));

    let is_light = u.is_light_preset != 0u;
    let hairline_band = 1.0 - smoothstep(0.0, 0.90, abs(dist_px + 0.55));

    // Schlick Fresnel specular rim modulated by directional light & smoothed cursor
    let r0 = pow((1.0 - u.ior) / (1.0 + u.ior), 2.0);
    let cos_theta = clamp(normal.z, 0.0, 1.0);
    let fresnel = r0 + (1.0 - r0) * pow(1.0 - cos_theta, 4.0);

    let light_dir = vec2<f32>(cos(u.light_angle_rad), sin(u.light_angle_rad));
    let primary_dot = clamp(dot(normal_xy, light_dir), 0.0, 1.0);
    let counter_dot = clamp(dot(normal_xy, -light_dir), 0.0, 1.0);
    let dir_boost = 0.08 + 0.92 * pow(primary_dot, 1.8) + 0.10 * counter_dot;
    let cursor_dist = length(px - u.cursor_pos);
    let cursor_sheen = 1.0 + 0.30 * (1.0 - smoothstep(0.0, 240.0, cursor_dist));

    // Pure GPU per-pixel transparent glass shell (SHELL_DESKTOP)
    if ((u.flags & 3u) == 1u) {
        let is_clean_matte = (u.flags & 8u) != 0u;
        let norm_pos = px / res;
        var body = u.tint_rgb;
        if (is_clean_matte) {
            body = select(
                vec3<f32>(0.00700, 0.00651, 0.00605),
                vec3<f32>(0.86300, 0.83100, 0.76100),
                is_light
            );
        } else {
            let frost_veil = clamp(u.blur_px / 36.0, 0.0, 1.0) * select(0.024, 0.042, is_light);
            let bevel_contour = edge_weight * (1.0 - edge_weight) * 4.0 * select(0.016, 0.028, is_light);
            let base_scaffold = select(
                vec3<f32>(0.00700, 0.00651, 0.00605),
                vec3<f32>(0.82200, 0.78500, 0.71500),
                is_light
            );
            // Two soft warm-neutral ambient studio orbs (zero neon)
            let orb1 = 1.0 - smoothstep(0.0, 0.82, length(norm_pos - vec2<f32>(0.20, 0.16)));
            let orb2 = 1.0 - smoothstep(0.0, 0.88, length(norm_pos - vec2<f32>(0.80, 0.84)));
            let orb1_col = select(vec3<f32>(0.020, 0.018, 0.015), vec3<f32>(0.915, 0.890, 0.830), is_light);
            let orb2_col = select(vec3<f32>(0.013, 0.012, 0.011), vec3<f32>(0.716, 0.672, 0.590), is_light);
            var ambient = mix(base_scaffold, orb1_col, orb1 * select(0.55, 0.55, is_light));
            ambient = mix(ambient, orb2_col, orb2 * select(0.45, 0.45, is_light));
            body = mix(ambient, u.tint_rgb, select(0.28, 0.24, is_light)) + vec3<f32>(frost_veil + bevel_contour);

            let v_grad = clamp(1.0 - in.uv.y, 0.0, 1.0);
            body = body + u.rim_rgb * pow(v_grad, 2.4) * select(0.012, 0.022, is_light);
        }

        // Optional monochrome Braille radar rings/sweep when RADAR_BACKDROP is active
        let radar_pat = sample_radar_pattern(px, res);
        if (radar_pat > 0.0001) {
            let ink_col = select(
                vec3<f32>(0.89627, 0.87962, 0.83880),
                vec3<f32>(0.01370, 0.01298, 0.01161),
                is_light
            );
            body = mix(body, ink_col, clamp(radar_pat, 0.0, 0.24));
        }

        // Subtle tinted edge reflection if an accent is selected
        if (u.accent_strength > 0.001) {
            body = mix(body, u.accent_rgb, clamp(hairline_band * 0.28 * u.accent_strength, 0.0, 0.35));
        }

        // Perceptual monochromatic micro-grain (disabled in Clean Matte)
        if (!is_clean_matte) {
            let grain_scale = u.grain_amount * select(0.045, 0.16, is_light);
            let grain = (hash12(px + vec2<f32>(0.0, 17.0)) - 0.5) * grain_scale;
            body = max(body + vec3<f32>(grain), vec3<f32>(0.0));
        }

        let body_a = select(
            select(clamp(u.smoke_alpha, 0.28, 0.96), clamp(u.smoke_alpha, 0.62, 0.96), is_light),
            0.98,
            is_clean_matte
        );

        var emissive = vec3<f32>(0.0);
        if (is_clean_matte) {
            let matte_rim = hairline_band * u.rim_intensity * 0.35;
            emissive = min(u.rim_rgb * matte_rim * mask, vec3<f32>(0.10));
        } else {
            let v_grad = clamp(1.0 - in.uv.y, 0.0, 1.0);
            let top_sheen = pow(v_grad, 2.8) * select(0.018, 0.032, is_light);
            let max_rim = select(0.16, 0.45, is_light);
            let rim_strength = clamp((fresnel * 0.65 + hairline_band * 0.34) * u.rim_intensity * dir_boost * cursor_sheen, 0.0, max_rim);
            let disp_shoulder = edge_weight * (1.0 - edge_weight) * 4.0 * clamp(fresnel * 2.5, 0.0, 1.0) * (0.15 + 0.85 * primary_dot);
            let disp_band = disp_shoulder * clamp(u.dispersion, 0.0, 1.0) * 0.08;
            let prism_col = mix(vec3<f32>(0.78, 0.88, 1.0), vec3<f32>(1.0, 0.86, 0.78), 0.5 + 0.5 * grad.x);
            let prism = prism_col * disp_band;
            let light = u.rim_rgb * (rim_strength + top_sheen) + prism;
            emissive = min(light * mask, vec3<f32>(0.18));
        }

        let a = clamp(body_a * mask, 0.0, 1.0);
        return vec4<f32>(body * a + emissive, a);
    }

    // Legacy opaque shell fallback (SHELL_OPAQUE)
    var refracted = vec3<f32>(0.0);
    if (edge_weight < 0.001) {
        if ((u.flags & 4u) == 0u) {
            refracted = sample_radar_backdrop(px, res);
        } else {
            refracted = sample_blurred_backdrop(px, res, u.blur_px);
        }
    } else {
        // Snell refraction & edge-only subtle optical dispersion
        let eta = 1.0 / clamp(u.ior, 1.0, 1.55);
        let refract_scale = 18.0;
        let disp = u.dispersion * 0.007 * edge_weight * refract_scale;

        let offset_g = normal_xy * (1.0 - eta) * edge_weight * refract_scale;
        let offset_r = offset_g + grad * disp;
        let offset_b = offset_g - grad * disp;

        let col_r = sample_blurred_backdrop(px + offset_r, res, u.blur_px).r;
        let col_g = sample_blurred_backdrop(px + offset_g, res, u.blur_px).g;
        let col_b = sample_blurred_backdrop(px + offset_b, res, u.blur_px).b;
        refracted = vec3<f32>(col_r, col_g, col_b);
    }

    let y_bound = select(0.040, 0.600, is_light);
    var glass = clamp_glass_contrast(refracted, u.tint_rgb, u.smoke_alpha, u.is_light_preset, y_bound);

    let max_rim = select(0.14, 0.45, is_light);
    let rim_strength = (fresnel * 0.90 + hairline_band * 0.34) * u.rim_intensity * dir_boost * cursor_sheen;
    let light = u.rim_rgb * clamp(rim_strength, 0.0, max_rim);

    if (u.accent_strength > 0.001) {
        let edge_accent = hairline_band * u.accent_strength;
        glass = mix(glass, u.accent_rgb, clamp(edge_accent, 0.0, 0.85));
    }

    let grain_scale = u.grain_amount * select(0.045, 0.20, is_light);
    let grain = (hash12(px + vec2<f32>(0.0, 17.0)) - 0.5) * grain_scale;
    glass = max(glass + vec3<f32>(grain), vec3<f32>(0.0));

    let emissive = min(light * mask, vec3<f32>(0.18));
    return vec4<f32>(glass * mask + emissive, mask);
}
