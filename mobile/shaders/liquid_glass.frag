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
uniform highp vec4 u_bounds;
uniform highp float u_radius;
uniform mediump float u_is_light;
uniform mediump vec4 u_tint;
uniform mediump float u_blur_px;
uniform highp float u_refract_px;

out mediump vec4 frag_color;

const mediump vec2 kLightTL = vec2(-0.70710678, -0.70710678);
const mediump vec2 kLightBR = vec2( 0.70710678,  0.70710678);

// Impeller binds u_texture_input with clamp-to-edge sampling, so no redundant clamp().
vec2 toTexUv(vec2 px, vec2 invSize) {
  return px * invSize;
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
  highp vec2 fragPx = FlutterFragCoord().xy;
  highp vec2 invSize = 1.0 / max(u_size, vec2(1.0));

  // Handle both full-surface backdrop textures (screen-space physical pixels)
  // and clip-cropped local backdrop textures (0..u_size local physical pixels).
  bool isLocalCropped = any(lessThan(u_size, u_bounds.xy + u_bounds.zw - vec2(2.0)));
  highp vec2 halfSize = isLocalCropped ? (u_size * 0.5) : (u_bounds.zw * 0.5);
  highp vec2 rectCenter = isLocalCropped ? halfSize : (u_bounds.xy + halfSize);

  highp float r = min(u_radius, min(halfSize.x, halfSize.y));
  highp vec2 p = fragPx - rectCenter;
  highp vec3 sdf = sdRoundedBoxAndNormal(p, halfSize, r);
  highp float d = sdf.x;
  mediump vec2 n = sdf.yz;

  // Smooth convex lens bezel profile: strongest optical bend at the rounded lip,
  // crystal clear across the flat central lens body.
  mediump float pxScale = max(u_refract_px / 14.0, 1.0);
  mediump float bezel = min(min(halfSize.x, halfSize.y) * 0.45, 22.0 * pxScale);
  mediump float rim = 1.0 - clamp(-d / max(bezel, 1.0), 0.0, 1.0);
  mediump float lens = rim * rim;

  // True Snell optical displacement pulling backdrop pixels inward along curved rim.
  highp vec2 refPx = fragPx - n * (lens * u_refract_px);

  // Smooth 5-tap center-weighted tent micro-frost (0.36 center + 4 tight diagonals
  // at 0.45 * u_blur_px weighted 0.16 each) to frost scrolling text cleanly with
  // ZERO 4-copy ghosting on PowerVR Rogue / Mali GPUs (2x FP16 color math rate).
  mediump float kOff = max(u_blur_px, 0.0) * 0.45;
  mediump vec2 dA = vec2( kOff,  kOff);
  mediump vec2 dB = vec2(-kOff,  kOff);
  mediump vec3 col =
    texture(u_texture_input, toTexUv(refPx, invSize)).rgb * 0.36 +
    (
      texture(u_texture_input, toTexUv(refPx + dA, invSize)).rgb +
      texture(u_texture_input, toTexUv(refPx - dA, invSize)).rgb +
      texture(u_texture_input, toTexUv(refPx + dB, invSize)).rgb +
      texture(u_texture_input, toTexUv(refPx - dB, invSize)).rgb
    ) * 0.16;

  // Refined subtle optical dispersion glint ONLY along the curved lip
  // (skips ~85% of pixels across the flat center; zero neon rainbow stripes).
  if (lens > 0.04) {
    mediump vec2 dispVec = n * (0.65 * lens * pxScale);
    mediump float cR = texture(u_texture_input, toTexUv(refPx + dispVec, invSize)).r;
    mediump float cB = texture(u_texture_input, toTexUv(refPx - dispVec, invSize)).b;
    mediump float chromMix = min(lens * 0.24, 0.24);
    col.r = mix(col.r, cR, chromMix);
    col.b = mix(col.b, cB, chromMix);
  }

  // Gentle optical saturation lift so colorful brand icons glow cleanly behind glass.
  mediump float luma = dot(col, vec3(0.2126, 0.7152, 0.0722));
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
  mediump float edgeRim = smoothstep(2.2 * pxScale, 0.0, -d);
  mediump float innerCaustic = smoothstep(7.5 * pxScale, 0.6 * pxScale, -d) * (1.0 - edgeRim);

  mediump float tTL = max(dot(n, kLightTL), 0.0);
  mediump float tBR = max(dot(n, kLightBR), 0.0);
  mediump float specTL = tTL * tTL;
  mediump float specBR = tBR * tBR;

  if (u_is_light > 0.5) {
    mediump float hi = edgeRim * (0.30 + 0.65 * specTL + 0.24 * specBR) +
                       innerCaustic * (0.06 + 0.16 * specTL + 0.04 * specBR);
    col = mix(col, vec3(1.0), min(hi, 0.90));
    mediump float groundEdge = smoothstep(1.5 * pxScale, 0.0, -d) * (0.08 + 0.14 * specBR);
    col *= (1.0 - groundEdge);
  } else {
    mediump float hi = edgeRim * (0.14 + 0.58 * specTL + 0.22 * specBR) +
                       innerCaustic * (0.03 + 0.12 * specTL + 0.05 * specBR);
    col += vec3(0.98, 0.97, 0.95) * hi;
  }

  frag_color = vec4(clamp(col, 0.0, 1.0), 1.0);
}
