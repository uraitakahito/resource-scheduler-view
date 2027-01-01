#version 300 es
// 光る四角の色の shader（GLSL ES 3.00。WebGL2）。形（v_shape.x）で光り方が替わる:
// - 0 帯: 太さの向き（v）の真ん中ほど明るく、縁へ淡く滲む。
// - 1 丸い光: 芯と、そのまわりの淡い光。
// - 4 面: 四角の全体が明るく、縁だけ淡い。
// - 2 弧・3 点線の弧: 四角の真ん中を中心にした輪の一部（v_arc = 始まりの角・進む角・内の半径・外の半径。角は上が 0 で
//   時計回り、半径は四角の半分の幅が 1）。弧の内は芯が明るく、外へは距離で淡く滲む。進む角が 0 なら、中心から外へ向く線。
// 明滅（v_shape.y。ラジアン毎秒）が 0 より大きい物は、u_time（秒）で明滅する。
// 足し算で重ねる（blend は ONE, ONE）ので、色に濃さを掛けて出す。
precision highp float;

in vec2 v_uv;
in vec4 v_color;
in vec2 v_shape;
in vec4 v_arc;

uniform float u_time;

out vec4 o_color;

const float TAU = 6.28318530718;
// 弧の外へ滲む幅（四角の半分の幅が 1）。
const float SOFT = 0.014;
// 点線の 1 つの角（点と間を合わせて）。
const float DASH = TAU / 72.0;

void main() {
  float glow;
  if (v_shape.x < 0.5) {
    float d = abs(v_uv.y);
    float ends = 1.0 - smoothstep(0.92, 1.0, abs(v_uv.x));
    glow = (exp(-d * d * 9.0) * 0.8 + (1.0 - d) * 0.2) * ends;
  } else if (v_shape.x > 3.5) {
    float across = abs(v_uv.y);
    float edge = (1.0 - smoothstep(0.88, 1.0, across)) * (1.0 - smoothstep(0.97, 1.0, abs(v_uv.x)));
    glow = (0.55 + 0.45 * exp(-across * across * 2.5)) * edge;
  } else if (v_shape.x < 1.5) {
    float d = length(v_uv);
    if (d > 1.0) {
      discard;
    }
    float core = 1.0 - smoothstep(0.18, 0.34, d);
    glow = core * 0.75 + exp(-d * d * 4.0) * 0.55 * (1.0 - d);
  } else {
    float r = length(v_uv);
    float angle = mod(atan(v_uv.x, -v_uv.y), TAU);
    float rel = mod(angle - v_arc.x, TAU);
    // 弧の外に居る時の、近い方の端までの角。
    float gap = rel <= v_arc.y ? 0.0 : min(rel - v_arc.y, TAU - rel);
    float dr = max(max(v_arc.z - r, r - v_arc.w), 0.0);
    float d = length(vec2(dr, r * gap));
    if (d > SOFT * 4.0) {
      discard;
    }
    float half_width = max((v_arc.w - v_arc.z) * 0.5, 0.0001);
    float across = (r - (v_arc.z + v_arc.w) * 0.5) / half_width;
    float core = 0.55 + 0.45 * exp(-across * across * 2.5);
    glow = d <= 0.0 ? core : 0.6 * exp(-(d * d) / (SOFT * SOFT));
    if (v_shape.x > 2.5) {
      glow *= step(fract(rel / DASH), 0.5);
    }
  }
  float pulse = v_shape.y > 0.0 ? 0.8 + 0.2 * sin(u_time * v_shape.y) : 1.0;
  float alpha = clamp(glow * v_color.a * pulse, 0.0, 1.0);
  o_color = vec4(v_color.rgb * alpha, alpha);
}
