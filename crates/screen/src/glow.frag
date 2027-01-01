#version 300 es
// 光る四角の色の shader（GLSL ES 3.00。WebGL2）。帯（形 0）は、太さの向き（v）の真ん中ほど明るく、縁へ淡く滲む。
// 丸い光（形 1）は、芯と、そのまわりの淡い光。明滅 1 の物は、u_time（秒）でゆっくり明滅する。
// 足し算で重ねる（blend は ONE, ONE）ので、色に濃さを掛けて出す。
precision mediump float;

in vec2 v_uv;
in vec4 v_color;
in vec2 v_shape;

uniform float u_time;

out vec4 o_color;

void main() {
  float glow;
  if (v_shape.x < 0.5) {
    float d = abs(v_uv.y);
    float ends = 1.0 - smoothstep(0.92, 1.0, abs(v_uv.x));
    glow = (exp(-d * d * 9.0) * 0.8 + (1.0 - d) * 0.2) * ends;
  } else {
    float d = length(v_uv);
    if (d > 1.0) {
      discard;
    }
    float core = 1.0 - smoothstep(0.18, 0.34, d);
    glow = core * 0.75 + exp(-d * d * 4.0) * 0.55 * (1.0 - d);
  }
  float pulse = v_shape.y > 0.5 ? 0.6 + 0.4 * sin(u_time * 2.2) : 1.0;
  float alpha = clamp(glow * v_color.a * pulse, 0.0, 1.0);
  o_color = vec4(v_color.rgb * alpha, alpha);
}
