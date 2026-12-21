struct GlassCardUniforms {
    card_origin: vec2<f32>,
    card_size: vec2<f32>,
    window_size: vec2<f32>,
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
    // Bit 0 = ascii_mode, bit 1 = radar_backdrop, bit 2 = clean_matte
    ascii_mode: u32,
    quality_tier: u32,
    elevation: u32,
    hover: f32,
    press: f32,
    opacity: f32,
    accent_mode: u32,
};

@group(0) @binding(0)
var<uniform> u: GlassCardUniforms;

struct VertexOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vid: u32) -> VertexOut {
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

// Continuous world-space backdrop (matches liquid_glass.wgsl so card bevels refract real geometry)
fn sample_world_backdrop(global_px: vec2<f32>, win_res: vec2<f32>) -> vec3<f32> {
    let is_light = u.is_light_preset != 0u;
    let is_clean_matte = (u.ascii_mode & 4u) != 0u;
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

    var col = base_col;
    if (!is_clean_matte) {
        // Two soft warm-neutral ambient studio orbs in world space (zero neon)
        let norm_pos = global_px / win_res;
        let orb1 = 1.0 - smoothstep(0.0, 0.85, length(norm_pos - vec2<f32>(0.22, 0.16)));
        let orb2 = 1.0 - smoothstep(0.0, 0.90, length(norm_pos - vec2<f32>(0.78, 0.82)));
        let orb1_col = select(vec3<f32>(0.020, 0.018, 0.015), vec3<f32>(0.915, 0.890, 0.830), is_light);
        let orb2_col = select(vec3<f32>(0.013, 0.012, 0.011), vec3<f32>(0.716, 0.672, 0.590), is_light);
        col = mix(base_col, orb1_col, orb1 * select(0.55, 0.55, is_light));
        col = mix(col, orb2_col, orb2 * select(0.45, 0.45, is_light));
    }

    if ((u.ascii_mode & 2u) == 0u) {
        return col;
    }

    let center = vec2<f32>(win_res.x * 0.68, win_res.y * 0.62);
    let max_r = min(win_res.x, win_res.y) * 0.42;
    let delta = global_px - center;
    let dist = length(delta);

    var pattern = 0.0;
    let angle = atan2(delta.y, delta.x);
    let dot_tick = step(0.45, fract(angle * 24.0 / 6.2831853));
    for (var i = 1; i <= 3; i = i + 1) {
        let ring_r = max_r * (f32(i) / 3.0);
        let ring_band = 1.0 - smoothstep(0.0, 2.0, abs(dist - ring_r));
        pattern = max(pattern, ring_band * dot_tick * 0.18);
    }

    let on_axis_x = (1.0 - smoothstep(0.0, 1.0, abs(delta.y))) * step(dist, max_r);
    let on_axis_y = (1.0 - smoothstep(0.0, 1.0, abs(delta.x))) * step(dist, max_r);
    let tick_dash = step(0.5, fract(dist / 10.0));
    pattern = max(pattern, max(on_axis_x, on_axis_y) * tick_dash * 0.10);

    let cell = fract(global_px / 18.0) - vec2<f32>(0.5);
    let grid_dot = 1.0 - smoothstep(0.06, 0.15, length(cell));
    pattern = max(pattern, grid_dot * 0.045);

    if (u.radar_sweep_t > 0.001 && u.radar_sweep_t < 0.999 && dist <= max_r) {
        let sweep_angle = u.radar_sweep_t * 6.2831853 - 1.5707963;
        var diff = angle - sweep_angle;
        diff = diff - floor(diff / 6.2831853 + 0.5) * 6.2831853;
        if (diff <= 0.0 && diff > -0.65) {
            let trail = (1.0 + diff / 0.65) * (1.0 - u.radar_sweep_t * 0.35);
            pattern = max(pattern, trail * 0.20);
        }
    }

    return mix(col, ink_col, clamp(pattern, 0.0, 0.24));
}

// 9-tap Dual-Kawase-style separable blur over the world-space backdrop
fn sample_blurred_world(global_px: vec2<f32>, win_res: vec2<f32>, blur_px: f32) -> vec3<f32> {
    if (blur_px <= 0.5) {
        return sample_world_backdrop(global_px, win_res);
    }
    let r = clamp(blur_px, 0.0, 36.0) * 0.50;
    var acc = sample_world_backdrop(global_px, win_res) * 0.25;
    acc = acc + sample_world_backdrop(global_px + vec2<f32>( r,  0.0), win_res) * 0.125;
    acc = acc + sample_world_backdrop(global_px + vec2<f32>(-r,  0.0), win_res) * 0.125;
    acc = acc + sample_world_backdrop(global_px + vec2<f32>( 0.0,  r), win_res) * 0.125;
    acc = acc + sample_world_backdrop(global_px + vec2<f32>( 0.0, -r), win_res) * 0.125;
    let d = r * 0.7071;
    acc = acc + sample_world_backdrop(global_px + vec2<f32>( d,  d), win_res) * 0.0625;
    acc = acc + sample_world_backdrop(global_px + vec2<f32>(-d,  d), win_res) * 0.0625;
    acc = acc + sample_world_backdrop(global_px + vec2<f32>( d, -d), win_res) * 0.0625;
    acc = acc + sample_world_backdrop(global_px + vec2<f32>(-d, -d), win_res) * 0.0625;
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

fn desat(col: vec3<f32>, amount: f32) -> vec3<f32> {
    let l = relative_luminance(col);
    return mix(col, vec3<f32>(l), clamp(amount, 0.0, 1.0));
}

fn safe_accent_mix(base: vec3<f32>, accent: vec3<f32>, strength: f32, is_light: bool) -> vec3<f32> {
    let mixed = mix(base, accent, clamp(strength, 0.0, 1.0));
    let y_mix = relative_luminance(mixed);
    let y_base = relative_luminance(base);
    if (!is_light) {
        let y_bound = 0.13;
        if (y_mix > y_bound && y_mix > y_base) {
            let need = clamp((y_mix - y_bound) / max(y_mix - y_base, 0.0001), 0.0, 1.0);
            return mix(mixed, base, smoothstep(0.0, 1.0, need));
        }
    } else {
        let y_bound = 0.26;
        if (y_mix < y_bound && y_base > y_mix) {
            let need = clamp((y_bound - y_mix) / max(y_base - y_mix, 0.0001), 0.0, 1.0);
            return mix(mixed, base, smoothstep(0.0, 1.0, need));
        }
    }
    return mixed;
}

fn liquid_capsule(
    uv: vec2<f32>,
    global_px: vec2<f32>,
    dist_px: f32,
    mask: f32,
    edge_weight: f32,
    grad: vec2<f32>,
    normal_xy: vec2<f32>,
    normal: vec3<f32>,
    is_light: bool,
) -> vec4<f32> {
    let v_top = clamp(1.0 - uv.y, 0.0, 1.0);
    let v_bot = clamp(uv.y, 0.0, 1.0);
    let h_center = 1.0 - smoothstep(0.0, 0.55, abs(uv.x - 0.5));

    // Base frosted crystal body (smoked translucent crystal on Dark Clear Glass — never flat white!)
    let is_clean_matte = (u.ascii_mode & 4u) != 0u;
    let is_tinted = u.accent_mode != 0u && u.accent_strength > 0.01;
    let hover_lift = u.hover * select(0.022, 0.030, is_light);
    let press_drop = u.press * select(0.012, 0.020, is_light);
    var body = select(
        u.tint_rgb + vec3<f32>(select(0.042, 0.020, is_tinted) + hover_lift - press_drop),
        select(
            vec3<f32>(0.995, 0.992, 0.986) - vec3<f32>(press_drop * 0.6),
            min(u.tint_rgb + vec3<f32>(0.015 + hover_lift - press_drop), vec3<f32>(0.97)),
            is_tinted
        ),
        is_light
    );

    // Optional Tinted Liquid Glass (desaturated, WCAG AA luminance clamped)
    var clean_accent = vec3<f32>(0.0);
    if (is_tinted) {
        clean_accent = desat(u.accent_rgb, 0.15);
        let tint_mix = select(0.55, 0.36, is_light) * clamp(u.accent_strength, 0.0, 1.0);
        body = safe_accent_mix(body, clean_accent, tint_mix, is_light);
    }

    // Backlit top-inner glow + lower caustic bounce
    let rim_col = select(u.rim_rgb, vec3<f32>(1.0, 1.0, 1.0), is_light);
    let top_backlight = pow(v_top, 2.6) * h_center * select(0.040, 0.055, is_light);
    let lower_caustic_env = pow(v_bot, 3.2) * h_center * select(0.032, 0.038, is_light);
    let caustic_col = select(rim_col, mix(rim_col, clean_accent, 0.65), is_tinted);
    body = body + rim_col * top_backlight + caustic_col * lower_caustic_env;

    // Directional Schlick Fresnel + inside-only hairline rim + subtle optical dispersion
    let hairline_band = 1.0 - smoothstep(0.0, 0.90, abs(dist_px + 0.55));
    if (is_light && !is_tinted) {
        body = mix(body, vec3<f32>(0.42, 0.41, 0.39), hairline_band * 0.45);
    }
    let r0 = pow((1.0 - u.ior) / (1.0 + u.ior), 2.0);
    let cos_theta = clamp(normal.z, 0.0, 1.0);
    let fresnel = r0 + (1.0 - r0) * pow(1.0 - cos_theta, 3.4);

    let light_dir = vec2<f32>(cos(u.light_angle_rad), sin(u.light_angle_rad));
    let primary_dot = clamp(dot(normal_xy, light_dir), 0.0, 1.0);
    let counter_dot = clamp(dot(normal_xy, -light_dir), 0.0, 1.0);
    let dir_boost = 0.08 + 0.92 * pow(primary_dot, 1.8) + 0.10 * counter_dot;

    let cursor_dist = length(global_px - u.cursor_pos);
    let cursor_sheen = 1.0 + 0.35 * (1.0 - smoothstep(0.0, 180.0, cursor_dist));

    let rim_boost = 1.0 + u.hover * 0.25;
    let max_rim = select(0.20, 0.55, is_light);
    let rim_strength = clamp(
        (fresnel * 0.55 + hairline_band * 0.36) * u.rim_intensity * dir_boost * cursor_sheen * rim_boost,
        0.0,
        max_rim
    );
    let rim_tint = select(rim_col, mix(rim_col, clean_accent, 0.42), is_tinted);

    let disp_shoulder = edge_weight * (1.0 - edge_weight) * 4.0 * clamp(fresnel * 2.5, 0.0, 1.0) * (0.15 + 0.85 * primary_dot);
    let disp_band = disp_shoulder * clamp(u.dispersion, 0.0, 1.0) * 0.08;
    let prism_col = mix(vec3<f32>(0.78, 0.88, 1.0), vec3<f32>(1.0, 0.86, 0.78), 0.5 + 0.5 * grad.x);
    let prism = prism_col * disp_band;

    let capsule_alpha = clamp(
        select(
            select(select(0.44, 0.50, is_tinted), select(0.78, 0.72, is_tinted), is_light),
            select(0.92, 0.94, is_light),
            is_clean_matte
        )
            + u.hover * 0.08
            + u.press * 0.06
            + select(0.0, 0.08, is_tinted),
        0.35,
        0.96
    );
    let a = clamp(capsule_alpha * mask * u.opacity, 0.0, 1.0);
    let emissive = min((rim_tint * rim_strength + prism) * mask * u.opacity, vec3<f32>(0.18));
    return vec4<f32>(body * a + emissive, a);
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    let res = max(u.card_size, vec2<f32>(1.0, 1.0));
    let win_res = max(u.window_size, vec2<f32>(1.0, 1.0));
    let global_px = in.clip_pos.xy;
    let local_px = global_px - u.card_origin;
    let uv = local_px / res;
    let half_size = res * 0.5;
    let p = local_px - half_size;

    // Elevation parameters:
    // 0: Surface, 1: Card, 2: FloatingModal, 3: Pill, 4: TitleBar, 5: DangerBomb
    var shadow_pad = 6.0;
    var shadow_strength = 0.36;
    var bevel_px = 14.0;
    var rim_mult = 1.0;
    var lift_amount = 0.012;
    if (u.elevation == 0u) {
        shadow_pad = 1.5;
        shadow_strength = 0.16;
        bevel_px = 9.0;
        rim_mult = 0.55;
        lift_amount = 0.004;
    } else if (u.elevation == 2u) {
        shadow_pad = 14.0;
        shadow_strength = 0.68;
        bevel_px = 18.0;
        rim_mult = 1.25;
        lift_amount = 0.018;
    } else if (u.elevation == 3u) {
        shadow_pad = 3.0;
        shadow_strength = 0.24;
        bevel_px = 10.0;
        rim_mult = 0.85;
        lift_amount = 0.010;
    } else if (u.elevation == 4u) {
        shadow_pad = 0.0;
        shadow_strength = 0.0;
        bevel_px = 8.0;
        rim_mult = 0.72;
        lift_amount = 0.006;
    } else if (u.elevation == 5u) {
        shadow_pad = 6.0;
        shadow_strength = 0.42;
        bevel_px = 16.0;
        rim_mult = 1.12;
        lift_amount = 0.012;
    }

    let is_light = u.is_light_preset != 0u;
    let is_clean_matte = (u.ascii_mode & 4u) != 0u;
    let shape_half = max(half_size - vec2<f32>(shadow_pad), vec2<f32>(1.0));
    let dist_px = sd_squircle(p, shape_half, u.corner_radius);

    // Outer contact shadow halo (smooth Gaussian-like falloff)
    if (dist_px > 0.75) {
        if (shadow_pad > 0.1) {
            let t = clamp(dist_px / max(shadow_pad, 0.001), 0.0, 1.0);
            let light_shadow = select(1.0, 0.36, is_light);
            let shadow_alpha = exp(-t * t * 3.8) * shadow_strength * light_shadow * (1.0 - smoothstep(0.65, 1.0, t));
            if (shadow_alpha > 0.002) {
                return vec4<f32>(0.0, 0.0, 0.0, shadow_alpha * u.opacity);
            }
        }
        return vec4<f32>(0.0, 0.0, 0.0, 0.0);
    }

    let mask = 1.0 - smoothstep(-0.75, 0.75, dist_px);
    if (mask <= 0.001) {
        return vec4<f32>(0.0, 0.0, 0.0, 0.0);
    }

    // Curved optical bevel normal confined to outer bevel_px
    let bevel_t = clamp(1.0 - (-dist_px / bevel_px), 0.0, 1.0);
    let edge_weight = smoothstep(0.0, 1.0, bevel_t);

    let eps = 1.0;
    let gx = sd_squircle(p + vec2<f32>(eps, 0.0), shape_half, u.corner_radius)
           - sd_squircle(p - vec2<f32>(eps, 0.0), shape_half, u.corner_radius);
    let gy = sd_squircle(p + vec2<f32>(0.0, eps), shape_half, u.corner_radius)
           - sd_squircle(p - vec2<f32>(0.0, eps), shape_half, u.corner_radius);
    let grad = normalize(vec2<f32>(gx, gy) + vec2<f32>(0.0001));
    let normal_xy = grad * edge_weight;
    let normal = normalize(vec3<f32>(normal_xy, max(0.22, 1.0 - edge_weight * 0.70)));

    if (u.elevation == 3u) {
        return liquid_capsule(uv, global_px, dist_px, mask, edge_weight, grad, normal_xy, normal, is_light);
    }

    var refracted = vec3<f32>(0.0);
    if (is_clean_matte || u.quality_tier == 2u || u.elevation == 0u) {
        // Fast single-tap world backdrop for Clean Matte, Tier 2, or small Surface cells
        refracted = sample_world_backdrop(global_px, win_res);
    } else if (edge_weight < 0.001) {
        // Interior fast-path: 1 blur call when radar_backdrop is active, else 1-tap studio gradient
        if ((u.ascii_mode & 2u) == 0u) {
            refracted = sample_world_backdrop(global_px, win_res);
        } else {
            refracted = sample_blurred_world(global_px, win_res, u.blur_px);
        }
    } else {
        // Tier 1 bevel: Snell refraction + subtle edge-only dispersion + 9-tap Kawase frost blur
        let eta = 1.0 / clamp(u.ior, 1.0, 1.55);
        let refract_scale = 20.0;
        let disp = u.dispersion * 0.008 * edge_weight * refract_scale;

        let offset_g = normal_xy * (1.0 - eta) * edge_weight * refract_scale;
        let offset_r = offset_g + grad * disp;
        let offset_b = offset_g - grad * disp;

        let col_r = sample_blurred_world(global_px + offset_r, win_res, u.blur_px).r;
        let col_g = sample_blurred_world(global_px + offset_g, win_res, u.blur_px).g;
        let col_b = sample_blurred_world(global_px + offset_b, win_res, u.blur_px).b;
        refracted = vec3<f32>(col_r, col_g, col_b);
    }

    // Subtle elevation lift on tint so cards separate cleanly from the base canvas
    let elevated_tint = select(
        u.tint_rgb + vec3<f32>(lift_amount),
        min(u.tint_rgb + vec3<f32>(lift_amount * 1.4), vec3<f32>(0.96)),
        is_light
    );

    let y_bound = select(0.052, 0.620, is_light);
    var glass = select(
        clamp_glass_contrast(refracted, elevated_tint, u.smoke_alpha, u.is_light_preset, y_bound),
        u.tint_rgb,
        is_clean_matte
    );

    // Frosted inner depth gradient (top catches soft overhead light, bottom settles deeper)
    let rim_col = select(u.rim_rgb, vec3<f32>(1.0, 1.0, 1.0), is_light);
    if (!is_clean_matte) {
        let v_grad = 1.0 - uv.y;
        let depth_lift = (v_grad - 0.35) * select(0.018, 0.025, is_light);
        glass = max(glass + rim_col * max(depth_lift, 0.0), vec3<f32>(0.0));
    }

    // Dual Specular Rim Lighting (Schlick Fresnel + 1.1px inside-only catch-light + faint counter-rim)
    let r0 = pow((1.0 - u.ior) / (1.0 + u.ior), 2.0);
    let cos_theta = clamp(normal.z, 0.0, 1.0);
    let fresnel = r0 + (1.0 - r0) * pow(1.0 - cos_theta, 3.6);

    let light_dir = vec2<f32>(cos(u.light_angle_rad), sin(u.light_angle_rad));
    let primary_dot = clamp(dot(normal_xy, light_dir), 0.0, 1.0);
    let counter_dot = clamp(dot(normal_xy, -light_dir), 0.0, 1.0);
    let dir_boost = 0.08 + 0.92 * pow(primary_dot, 1.8) + 0.10 * counter_dot;

    let cursor_dist = length(global_px - u.cursor_pos);
    let cursor_sheen = 1.0 + 0.32 * (1.0 - smoothstep(0.0, 220.0, cursor_dist));

    let hairline_band = 1.0 - smoothstep(0.0, 0.90, abs(dist_px + 0.55));
    let inner_glow = (1.0 - smoothstep(0.0, 1.6, abs(dist_px + 0.7))) * 0.06;
    let top_sheen = select(
        pow(clamp(1.0 - uv.y, 0.0, 1.0), 2.4) * select(0.018, 0.028, is_light),
        0.0,
        is_clean_matte
    );
    var rim_strength = select(
        (fresnel * 0.34 + hairline_band * 0.24 + inner_glow) * u.rim_intensity * rim_mult * dir_boost * cursor_sheen,
        hairline_band * u.rim_intensity * 0.90,
        is_clean_matte
    );

    // For TitleBar, emphasize the bottom hairline edge cleanly
    if (u.elevation == 4u) {
        let bottom_dist = res.y - local_px.y;
        let bottom_line = 1.0 - smoothstep(0.0, 1.10, bottom_dist);
        rim_strength = bottom_line * u.rim_intensity * 0.26 * cursor_sheen;
    }

    let max_rim = select(0.14, 0.45, is_light);
    let disp_shoulder = edge_weight * (1.0 - edge_weight) * 4.0 * clamp(fresnel * 2.5, 0.0, 1.0) * (0.15 + 0.85 * primary_dot);
    let disp_band = disp_shoulder * clamp(u.dispersion, 0.0, 1.0) * 0.08;
    let prism_col = mix(vec3<f32>(0.78, 0.88, 1.0), vec3<f32>(1.0, 0.86, 0.78), 0.5 + 0.5 * grad.x);
    var rim_light = rim_col * (clamp(rim_strength, 0.0, max_rim) + top_sheen) + prism_col * disp_band;

    // Optional matte semantic accent rim (strictly gated on u.accent_mode != 0u)
    if (u.accent_mode != 0u && u.accent_strength > 0.001) {
        let accent_band = hairline_band * u.accent_strength;
        glass = mix(glass, u.accent_rgb, clamp(accent_band * 0.55, 0.0, 0.65));
        rim_light = mix(rim_light, u.accent_rgb * 0.22, clamp(accent_band, 0.0, 0.70));
    }

    // Perceptual monochromatic blue-noise micro-grain (disabled in Clean Matte)
    if (!is_clean_matte) {
        let grain_scale = u.grain_amount * select(0.045, 0.16, is_light);
        let grain = (hash12(global_px + vec2<f32>(0.0, 17.0)) - 0.5) * grain_scale;
        glass = max(glass + vec3<f32>(grain), vec3<f32>(0.0));
    }

    // Composite card alpha cleanly (FloatingModal interior is 1.0 so underlying text never bleeds through)
    var card_alpha = select(
        select(
            clamp(u.smoke_alpha + 0.04, 0.50, 0.84),
            clamp(u.smoke_alpha - 0.04, 0.64, 0.88),
            is_light
        ),
        1.0,
        is_clean_matte
    );
    if (u.elevation == 2u) {
        card_alpha = 1.0;
    }

    let a = clamp(card_alpha * mask * u.opacity, 0.0, 1.0);
    let emissive = min(rim_light * mask * u.opacity, vec3<f32>(0.18));
    return vec4<f32>(glass * a + emissive, a);
}
