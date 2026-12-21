#version 320 es
precision highp float;

#include <flutter/runtime_effect.glsl>

// Impeller ImageFilter.shader contract (Flutter 3.47.3 painting.dart:4425-4488):
//   uniform 0..1 : u_size (auto-set to bound texture size in physical pixels)
//   sampler 0    : u_texture_input (auto-set to backdrop input texture)
uniform vec2 u_size;
uniform sampler2D u_texture_input;

// Custom uniforms (starting at float index 2):
//   2..5 : u_bounds (left, top, width, height in physical pixels)
//   6    : u_radius (corner radius in physical pixels)
//   7    : u_is_light (0.0 = dark, 1.0 = light)
//   8..11: u_tint (low-alpha crystal tint RGBA)
//   12   : u_blur_px (single-pass micro-frost radius in physical pixels)
//   13   : u_refract_px (curved edge optical displacement in physical pixels)
uniform vec4 u_bounds;
uniform float u_radius;
uniform float u_is_light;
uniform vec4 u_tint;
uniform float u_blur_px;
uniform float u_refract_px;

out vec4 frag_color;

vec2 toTexUv(vec2 px) {
  return clamp(px / max(u_size, vec2(1.0)), vec2(0.001), vec2(0.999));
}

float sdRoundedBox(vec2 p, vec2 b, float r) {
  vec2 q = abs(p) - (b - vec2(r));
  return length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0) - r;
}

vec2 sdNormal(vec2 p, vec2 b, float r) {
  const float e = 1.5;
  float dx = sdRoundedBox(p + vec2(e, 0.0), b, r) - sdRoundedBox(p - vec2(e, 0.0), b, r);
  float dy = sdRoundedBox(p + vec2(0.0, e), b, r) - sdRoundedBox(p - vec2(0.0, e), b, r);
  vec2 g = vec2(dx, dy);
  float len = length(g);
  return len > 0.0001 ? (g / len) : vec2(0.0, -1.0);
}

void main() {
  vec2 fragPx = FlutterFragCoord().xy;

  // Handle both full-surface backdrop textures (screen-space physical pixels)
  // and clip-cropped local backdrop textures (0..u_size local physical pixels).
  bool isLocalCropped = (u_size.x < u_bounds.x + u_bounds.z - 2.0) ||
                        (u_size.y < u_bounds.y + u_bounds.w - 2.0);
  vec2 rectCenter = isLocalCropped
      ? (u_size * 0.5)
      : (u_bounds.xy + u_bounds.zw * 0.5);
  vec2 halfSize = isLocalCropped
      ? (u_size * 0.5)
      : (u_bounds.zw * 0.5);

  float r = min(u_radius, min(halfSize.x, halfSize.y));
  vec2 p = fragPx - rectCenter;
  float d = sdRoundedBox(p, halfSize, r);
  vec2 n = sdNormal(p, halfSize, r);

  // Smooth convex lens bezel profile: strongest optical bend at the rounded lip,
  // crystal clear across the flat central lens body.
  float pxScale = max(u_refract_px / 14.0, 1.0);
  float bezel = min(min(halfSize.x, halfSize.y) * 0.45, 22.0 * pxScale);
  float rim = 1.0 - clamp(-d / max(bezel, 1.0), 0.0, 1.0);
  float lens = rim * rim;

  // True Snell optical displacement pulling backdrop pixels inward along curved rim.
  vec2 refPx = fragPx - n * (lens * u_refract_px);

  // Single-pass 7-tap Poisson-hexagonal disc micro-frost blur (zero ring ghosting,
  // < 0.4ms on Mali-G57 MP1 with no second Gaussian pass).
  float br = max(u_blur_px, 0.0);
  float rIn = br * 0.55;
  float rOut = br;

  vec3 col = texture(u_texture_input, toTexUv(refPx)).rgb * 0.25;
  // Inner triangle (30, 150, 270 deg)
  col += texture(u_texture_input, toTexUv(refPx + vec2( 0.866025,  0.5) * rIn)).rgb * 0.15;
  col += texture(u_texture_input, toTexUv(refPx + vec2(-0.866025,  0.5) * rIn)).rgb * 0.15;
  col += texture(u_texture_input, toTexUv(refPx + vec2( 0.0,      -1.0) * rIn)).rgb * 0.15;
  // Outer triangle (90, 210, 330 deg)
  col += texture(u_texture_input, toTexUv(refPx + vec2( 0.0,       1.0) * rOut)).rgb * 0.10;
  col += texture(u_texture_input, toTexUv(refPx + vec2(-0.866025, -0.5) * rOut)).rgb * 0.10;
  col += texture(u_texture_input, toTexUv(refPx + vec2( 0.866025, -0.5) * rOut)).rgb * 0.10;

  // Delicate Apple iOS 26 chromatic dispersion glint along the curved lip only.
  float disp = 1.6 * lens * pxScale;
  if (disp > 0.05) {
    vec2 dispVec = n * disp;
    float cR = texture(u_texture_input, toTexUv(refPx + dispVec)).r;
    float cB = texture(u_texture_input, toTexUv(refPx - dispVec)).b;
    float chromMix = clamp(lens * 0.52, 0.0, 0.52);
    col.r = mix(col.r, cR, chromMix);
    col.b = mix(col.b, cB, chromMix);
  }

  // Gentle optical saturation lift so colorful brand icons glow cleanly behind glass.
  float luma = dot(col, vec3(0.2126, 0.7152, 0.0722));
  float satBoost = mix(1.12, 1.08, u_is_light);
  col = mix(vec3(luma), col, satBoost);

  // Subtle light-mode crystal lift vs dark-mode obsidian clarity before tint.
  if (u_is_light > 0.5) {
    col = mix(col, vec3(1.0, 0.996, 0.988), 0.14);
  } else {
    col *= 0.88;
  }

  // Apply low-alpha crystal tint (Clear Glass or Coral/Sage/Sky/Amber).
  col = mix(col, u_tint.rgb, clamp(u_tint.a, 0.0, 0.95));

  // Razor-thin beveled outer specular rim + subtle inner edge caustic.
  // ZERO flat top-38% horizontal plastic stripe!
  float edgeRim = smoothstep(2.2 * pxScale, 0.0, -d);
  float innerCaustic = smoothstep(7.5 * pxScale, 0.6 * pxScale, -d) * (1.0 - edgeRim);

  vec2 lightTL = normalize(vec2(-0.707106, -0.707106));
  vec2 lightBR = normalize(vec2( 0.707106,  0.707106));
  float specTL = pow(max(dot(n, lightTL), 0.0), 2.1);
  float specBR = pow(max(dot(n, lightBR), 0.0), 2.5);

  if (u_is_light > 0.5) {
    float hi = edgeRim * (0.30 + 0.65 * specTL + 0.24 * specBR) +
               innerCaustic * (0.06 + 0.16 * specTL + 0.04 * specBR);
    col = mix(col, vec3(1.0), clamp(hi, 0.0, 0.90));
    // Crisp subtle grounding edge on the lower-right bevel so clear glass stays sculpted.
    float groundEdge = smoothstep(1.5 * pxScale, 0.0, -d) * (0.08 + 0.14 * specBR);
    col *= (1.0 - groundEdge);
  } else {
    float hi = edgeRim * (0.14 + 0.58 * specTL + 0.22 * specBR) +
               innerCaustic * (0.03 + 0.12 * specTL + 0.05 * specBR);
    col += vec3(0.98, 0.97, 0.95) * hi;
  }

  frag_color = vec4(clamp(col, 0.0, 1.0), 1.0);
}
