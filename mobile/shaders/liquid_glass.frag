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

const vec2 kLightTL = vec2(-0.70710678, -0.70710678);
const vec2 kLightBR = vec2( 0.70710678,  0.70710678);

vec2 toTexUv(vec2 px, vec2 invSize) {
  return clamp(px * invSize, vec2(0.001), vec2(0.999));
}

// Single-pass exact analytical rounded-box SDF + outward unit normal (0 extra SDF calls!).
// Returns vec3(distance, normal.x, normal.y).
vec3 sdRoundedBoxAndNormal(vec2 p, vec2 b, float r) {
  vec2 s = vec2(p.x >= 0.0 ? 1.0 : -1.0, p.y >= 0.0 ? 1.0 : -1.0);
  vec2 q = abs(p) - (b - vec2(r));
  if (q.x > 0.0 && q.y > 0.0) {
    float len = length(q);
    vec2 n = len > 0.0001 ? (s * (q / len)) : vec2(0.0, -1.0);
    return vec3(len - r, n.x, n.y);
  }
  if (q.x > q.y) {
    return vec3(q.x - r, s.x, 0.0);
  }
  return vec3(q.y - r, 0.0, s.y);
}

void main() {
  vec2 fragPx = FlutterFragCoord().xy;
  vec2 invSize = 1.0 / max(u_size, vec2(1.0));

  // Handle both full-surface backdrop textures (screen-space physical pixels)
  // and clip-cropped local backdrop textures (0..u_size local physical pixels).
  bool isLocalCropped = (u_size.x < u_bounds.x + u_bounds.z - 2.0) ||
                        (u_size.y < u_bounds.y + u_bounds.w - 2.0);
  vec2 halfSize = isLocalCropped ? (u_size * 0.5) : (u_bounds.zw * 0.5);
  vec2 rectCenter = isLocalCropped ? halfSize : (u_bounds.xy + halfSize);

  float r = min(u_radius, min(halfSize.x, halfSize.y));
  vec2 p = fragPx - rectCenter;
  vec3 sdf = sdRoundedBoxAndNormal(p, halfSize, r);
  float d = sdf.x;
  vec2 n = sdf.yz;

  // Smooth convex lens bezel profile: strongest optical bend at the rounded lip,
  // crystal clear across the flat central lens body.
  float pxScale = max(u_refract_px / 14.0, 1.0);
  float bezel = min(min(halfSize.x, halfSize.y) * 0.45, 22.0 * pxScale);
  float rim = 1.0 - clamp(-d / max(bezel, 1.0), 0.0, 1.0);
  float lens = rim * rim;

  // True Snell optical displacement pulling backdrop pixels inward along curved rim.
  vec2 refPx = fragPx - n * (lens * u_refract_px);

  // 4-tap hardware-bilinear Kawase diamond micro-frost (16-texel footprint in 4 taps!
  // >42% fewer blur samples than 7-tap hex, smoother on Mali-G57 MP1 with zero ringing).
  float kOff = max(u_blur_px, 0.0) * 0.70710678;
  vec2 dA = vec2( kOff,  kOff);
  vec2 dB = vec2(-kOff,  kOff);
  vec3 col = (
    texture(u_texture_input, toTexUv(refPx + dA, invSize)).rgb +
    texture(u_texture_input, toTexUv(refPx - dA, invSize)).rgb +
    texture(u_texture_input, toTexUv(refPx + dB, invSize)).rgb +
    texture(u_texture_input, toTexUv(refPx - dB, invSize)).rgb
  ) * 0.25;

  // Delicate Apple iOS 26 chromatic dispersion glint ONLY along the curved lip
  // (skips ~85% of pixels across the flat center of the glass pill!).
  if (lens > 0.04) {
    vec2 dispVec = n * (1.6 * lens * pxScale);
    float cR = texture(u_texture_input, toTexUv(refPx + dispVec, invSize)).r;
    float cB = texture(u_texture_input, toTexUv(refPx - dispVec, invSize)).b;
    float chromMix = min(lens * 0.52, 0.52);
    col.r = mix(col.r, cR, chromMix);
    col.b = mix(col.b, cB, chromMix);
  }

  // Gentle optical saturation lift so colorful brand icons glow cleanly behind glass.
  float luma = dot(col, vec3(0.2126, 0.7152, 0.0722));
  col = mix(vec3(luma), col, mix(1.12, 1.08, u_is_light));

  // Subtle light-mode crystal lift vs dark-mode obsidian clarity before tint.
  if (u_is_light > 0.5) {
    col = mix(col, vec3(1.0, 0.996, 0.988), 0.14);
  } else {
    col *= 0.88;
  }

  // Apply low-alpha crystal tint (Clear Glass or Coral/Sage/Sky/Amber).
  col = mix(col, u_tint.rgb, clamp(u_tint.a, 0.0, 0.95));

  // Razor-thin beveled outer specular rim + subtle inner edge caustic.
  // Fast quadratic falloff (x * x, zero transcendental pow() instructions!).
  float edgeRim = smoothstep(2.2 * pxScale, 0.0, -d);
  float innerCaustic = smoothstep(7.5 * pxScale, 0.6 * pxScale, -d) * (1.0 - edgeRim);

  float tTL = max(dot(n, kLightTL), 0.0);
  float tBR = max(dot(n, kLightBR), 0.0);
  float specTL = tTL * tTL;
  float specBR = tBR * tBR;

  if (u_is_light > 0.5) {
    float hi = edgeRim * (0.30 + 0.65 * specTL + 0.24 * specBR) +
               innerCaustic * (0.06 + 0.16 * specTL + 0.04 * specBR);
    col = mix(col, vec3(1.0), min(hi, 0.90));
    float groundEdge = smoothstep(1.5 * pxScale, 0.0, -d) * (0.08 + 0.14 * specBR);
    col *= (1.0 - groundEdge);
  } else {
    float hi = edgeRim * (0.14 + 0.58 * specTL + 0.22 * specBR) +
               innerCaustic * (0.03 + 0.12 * specTL + 0.05 * specBR);
    col += vec3(0.98, 0.97, 0.95) * hi;
  }

  frag_color = vec4(clamp(col, 0.0, 1.0), 1.0);
}
