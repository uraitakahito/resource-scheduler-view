#version 300 es
// 光る四角の頂点の shader（GLSL ES 3.00。WebGL2）。頂点の並びは src/paint.rs の FLOATS（位置・四角の中の位置・色・形と明滅・弧）。
// 位置は CSS の px（左上が原点、下へ y が増える）。u_size（canvas の CSS の大きさ）で、clip の座標にする。
layout(location = 0) in vec2 a_pos;
layout(location = 1) in vec2 a_uv;
layout(location = 2) in vec4 a_color;
layout(location = 3) in vec2 a_shape;
layout(location = 4) in vec4 a_arc;

uniform vec2 u_size;

out vec2 v_uv;
out vec4 v_color;
out vec2 v_shape;
out vec4 v_arc;

void main() {
  vec2 clip = a_pos / u_size * 2.0 - 1.0;
  gl_Position = vec4(clip.x, -clip.y, 0.0, 1.0);
  v_uv = a_uv;
  v_color = a_color;
  v_shape = a_shape;
  v_arc = a_arc;
}
