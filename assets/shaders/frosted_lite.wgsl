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
    let x = f32((vid << 1u) & 2u) * 2.0 - 1.0;
    let y = 1.0 - f32(vid & 2u) * 2.0;
    var out: VertexOut;
    out.clip_pos = vec4<f32>(x, y, 0.0, 1.0);
    out.uv = vec2<f32>(x * 0.5 + 0.5, 0.5 - y * 0.5);
    return out;
}

fn sd_squircle(p: vec2<f32>, half_size: vec2<f32>, radius: f32) -> f32 {
    if (radius <= 0.5) {
        let d = abs(p) - half_size;
        return length(max(d, vec2<f32>(0.0))) + min(max(d.x, d.y), 0.0);
    }
    let r = min(radius, min(half_size.x, half_size.y));
    let q = abs(p) - (half_size - vec2<f32>(r));
    let outside = max(q, vec2<f32>(0.0));
    let p_norm = pow(pow(outside.x, 4.0) + pow(outside.y, 4.0), 0.25);
    let inside = min(max(q.x, q.y), 0.0);
    return p_norm + inside - r;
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

    // Tier 2: fast single-pass frosted tint + inside-only 1px hairline rim
    let is_light = u.is_light_preset != 0u;
    let is_desktop = (u.flags & 3u) == 1u;
    let base_col = select(
        vec3<f32>(0.00700, 0.00651, 0.00605),
        vec3<f32>(0.89627, 0.87962, 0.83880),
        is_light
    );
    var glass = mix(base_col, u.tint_rgb, clamp(u.smoke_alpha + 0.14, 0.0, 0.96));

    let hairline_band = 1.0 - smoothstep(0.0, 0.90, abs(dist_px + 0.55));
    if (u.accent_strength > 0.001) {
        glass = mix(glass, u.accent_rgb, clamp(hairline_band * 0.35 * u.accent_strength, 0.0, 0.45));
    }

    let eps = 1.0;
    let gx = sd_squircle(p + vec2<f32>(eps, 0.0), half_size - vec2<f32>(1.0), u.corner_radius)
           - sd_squircle(p - vec2<f32>(eps, 0.0), half_size - vec2<f32>(1.0), u.corner_radius);
    let gy = sd_squircle(p + vec2<f32>(0.0, eps), half_size - vec2<f32>(1.0), u.corner_radius)
           - sd_squircle(p - vec2<f32>(0.0, eps), half_size - vec2<f32>(1.0), u.corner_radius);
    let normal_xy = normalize(vec2<f32>(gx, gy) + vec2<f32>(0.0001));
    let light_dir = vec2<f32>(cos(u.light_angle_rad), sin(u.light_angle_rad));
    let primary_dot = clamp(dot(normal_xy, light_dir), 0.0, 1.0);
    let counter_dot = clamp(dot(normal_xy, -light_dir), 0.0, 1.0);
    let dir_boost = 0.08 + 0.92 * pow(primary_dot, 1.8) + 0.10 * counter_dot;

    let is_clean_matte = (u.flags & 8u) != 0u;
    let body_a = select(
        1.0,
        select(
            select(clamp(u.smoke_alpha, 0.28, 0.96), clamp(u.smoke_alpha, 0.62, 0.96), is_light),
            0.98,
            is_clean_matte
        ),
        is_desktop
    );
    let a = clamp(body_a * mask, 0.0, 1.0);
    let max_rim = select(0.14, 0.45, is_light);
    let rim_val = clamp(hairline_band * u.rim_intensity * 0.30 * dir_boost, 0.0, max_rim);
    let emissive = min(u.rim_rgb * rim_val * mask, vec3<f32>(0.18));

    return vec4<f32>(glass * a + emissive, a);
}
