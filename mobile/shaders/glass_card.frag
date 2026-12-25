#version 320 es
precision highp float;

#include <flutter/runtime_effect.glsl>

// Single-pass Liquid Glass card shader for scrolling lists & Calendar cells.
// Replaces 4-6 overdraw drawRRect passes (backdrop ImageShader + diagonal fill +
// tint + 4-stop Fresnel rim + 4-stop inner bevel caustic) with ONE fragment pass.
//
// Precision split for PowerVR Rogue GE8322 (2x FP16 throughput):
//   highp   -> geometry, SDF distance, UVs
//   mediump -> colors, gradients, Fresnel rim, inner bevel, alpha blending
//
// Coordinate space: Paint.shader receives Canvas local logical coordinates
// (0..size.width, 0..size.height) via FlutterFragCoord().xy.
// Output contract: premultiplied RGBA.

uniform highp vec2 u_rect_origin;         // float 0..1
uniform highp vec2 u_rect_size;           // float 2..3
uniform highp float u_radius;             // float 4
uniform highp vec2 u_backdrop_uv_origin;  // float 5..6
uniform highp vec2 u_backdrop_uv_scale;   // float 7..8
uniform mediump float u_has_backdrop;     // float 9
uniform mediump vec4 u_fill_top;          // float 10..13 (premultiplied RGBA)
uniform mediump vec4 u_fill_bottom;       // float 14..17 (premultiplied RGBA)
uniform mediump vec4 u_tint;              // float 18..21 (premultiplied RGBA)
uniform mediump vec4 u_rim_tl;            // float 22..25 (premultiplied RGBA)
uniform mediump vec4 u_rim_br;            // float 26..29 (premultiplied RGBA)
uniform mediump vec2 u_rim_mid_ratio;     // float 30..31 (midAlphaTL/tlA, midAlphaBR/brA)
uniform mediump vec4 u_bevel;             // float 32..35 (premultiplied RGBA)
uniform mediump float u_stroke_w;         // float 36
uniform mediump float u_use_solid_border; // float 37

uniform sampler2D u_backdrop;             // sampler 0 (always bound)

out mediump vec4 frag_color;

void main() {
  highp vec2 localPos = FlutterFragCoord().xy - u_rect_origin;
  highp vec2 halfSize = u_rect_size * 0.5;
  highp vec2 p = localPos - halfSize;
  highp float r = min(u_radius, min(halfSize.x, halfSize.y));

  // Exact analytical rounded-box SDF (distance in logical px; negative inside).
  highp vec2 q = abs(p) - (halfSize - vec2(r));
  highp float d = length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0) - r;

  mediump float coverage = smoothstep(0.5, -0.5, d);
  if (coverage <= 0.0) {
    frag_color = vec4(0.0);
    return;
  }

  highp vec2 localUv = localPos / max(u_rect_size, vec2(1.0));
  mediump float t = clamp((localUv.x + localUv.y) * 0.5, 0.0, 1.0);

  // 1. Optional pre-blurred ambient backdrop (premultiplied RGBA).
  mediump vec4 acc = vec4(0.0);
  if (u_has_backdrop > 0.5) {
    highp vec2 uv = clamp(
      u_backdrop_uv_origin + localUv * u_backdrop_uv_scale,
      vec2(0.002),
      vec2(0.998)
    );
    acc = texture(u_backdrop, uv);
  }

  // 2. Diagonal linear gradient crystal fill (premultiplied srcOver).
  mediump vec4 fillPre = mix(u_fill_top, u_fill_bottom, t);
  acc = fillPre + acc * (1.0 - fillPre.a);

  // 3. Optional tint overlay (premultiplied srcOver).
  if (u_tint.a > 0.001) {
    acc = u_tint + acc * (1.0 - u_tint.a);
  }

  // 4. Outer Fresnel specular rim along u_stroke_w (matches _GlassCardPainter).
  mediump float innerEdge = -d;
  mediump float rimMask = 1.0 - smoothstep(u_stroke_w - 0.5, u_stroke_w + 0.5, innerEdge);
  if (rimMask > 0.001) {
    mediump vec4 rimCol;
    if (u_use_solid_border > 0.5) {
      rimCol = u_rim_tl;
    } else {
      mediump vec4 rimMidTL = u_rim_tl * u_rim_mid_ratio.x;
      mediump vec4 rimMidBR = u_rim_br * u_rim_mid_ratio.y;
      if (t < 0.26) {
        rimCol = mix(u_rim_tl, rimMidTL, t / 0.26);
      } else if (t < 0.76) {
        rimCol = mix(rimMidTL, rimMidBR, (t - 0.26) / 0.50);
      } else {
        rimCol = mix(rimMidBR, u_rim_br, (t - 0.76) / 0.24);
      }
    }
    mediump vec4 rimSrc = rimCol * rimMask;
    acc = rimSrc + acc * (1.0 - rimSrc.a);
  }

  // 5. Razor-thin 1px inner bevel caustic (4-stop diagonal [0.0, 0.28, 0.80, 1.0]).
  if (u_bevel.a > 0.001) {
    mediump float bevelMask =
        (1.0 - rimMask) * (1.0 - smoothstep(u_stroke_w + 0.5, u_stroke_w + 1.5, innerEdge));
    if (bevelMask > 0.001) {
      mediump float bevelW = 0.0;
      if (t < 0.28) {
        bevelW = 1.0 - (t / 0.28);
      } else if (t > 0.80) {
        bevelW = ((t - 0.80) / 0.20) * 0.4;
      }
      mediump vec4 bevelSrc = u_bevel * (bevelW * bevelMask);
      acc = bevelSrc + acc * (1.0 - bevelSrc.a);
    }
  }

  // 6. Premultiplied RGBA output with smooth geometric edge AA.
  frag_color = acc * coverage;
}
