//! GLSL (ES 1.00 compatible, so it runs on desktop GL, GLES2/3 and WebGL1/2).

pub const FULLSCREEN_VS: &str = r#"#version 100
attribute vec2 a_pos;
uniform vec2 u_res;
varying vec2 v_px;
void main(){
  v_px = a_pos;
  gl_Position = vec4(a_pos.x/u_res.x*2.0-1.0, 1.0-a_pos.y/u_res.y*2.0, 0.0, 1.0);
}"#;

pub const BLIT_FS: &str = r#"#version 100
precision highp float;
uniform vec2 u_res;
uniform sampler2D u_scene;
varying vec2 v_px;
void main(){
  gl_FragColor = vec4(texture2D(u_scene, vec2(v_px.x/u_res.x, 1.0 - v_px.y/u_res.y)).rgb, 1.0);
}"#;

/// Separable 9-tap gaussian (5 bilinear taps). `u_step` is the per-tap offset in uv units.
pub const BLUR_FS: &str = r#"#version 100
precision highp float;
uniform vec2 u_res;
uniform vec2 u_step;
uniform sampler2D u_scene;
varying vec2 v_px;
void main(){
  vec2 uv = vec2(v_px.x/u_res.x, 1.0 - v_px.y/u_res.y);
  vec3 c = texture2D(u_scene, uv).rgb * 0.2270270270;
  c += texture2D(u_scene, uv + u_step*1.3846153846).rgb * 0.3162162162;
  c += texture2D(u_scene, uv - u_step*1.3846153846).rgb * 0.3162162162;
  c += texture2D(u_scene, uv + u_step*3.2307692308).rgb * 0.0702702703;
  c += texture2D(u_scene, uv - u_step*3.2307692308).rgb * 0.0702702703;
  gl_FragColor = vec4(c, 1.0);
}"#;

pub const GLASS_FS: &str = r#"#version 100
precision highp float;
varying vec2 v_px;
uniform vec2 u_res;
uniform sampler2D u_scene;
uniform sampler2D u_blur1;
uniform sampler2D u_blur2;
uniform sampler2D u_blur3;
uniform vec4 u_rect[4];   // rect: cx,cy,hw,hh | tube: ax,ay,bx,by
uniform vec4 u_shp[4];    // radius, exponent, type(0 rect,1 tube), 0
uniform vec4 u_ctl[4];    // tube control point
uniform vec4 u_a;         // count, merge k, bezel(px), dpi
uniform vec4 u_b;         // ior, magnify, blur, dispersion
uniform vec4 u_c;         // refraction, specular, light angle, press
uniform vec4 u_d;         // saturation, brightness, noise, fresnel
uniform vec4 u_tint;
uniform vec4 u_shadow;    // strength, y offset, softness, 0
uniform vec4 u_bw;        // border width, border dir, 0, 0
uniform vec4 u_bcol;
uniform vec4 u_touch;     // x,y,radius,strength

float dot2(vec2 v){ return dot(v,v); }

float sdRect(vec2 p, vec4 r, vec4 s){
  vec2 q = abs(p - r.xy) - (r.zw - vec2(s.x));
  vec2 qp = max(q, 0.0);
  float len = s.y < 2.01 ? length(qp) : pow(pow(qp.x, s.y) + pow(qp.y, s.y), 1.0/s.y);
  return len + min(max(q.x, q.y), 0.0) - s.x;
}

float sdBezier(vec2 pos, vec2 A, vec2 B, vec2 C){
  vec2 a = B - A;
  vec2 b = A - 2.0*B + C;
  if (dot(b,b) < 1e-3) { B += vec2(0.05, 0.03); a = B - A; b = A - 2.0*B + C; }
  vec2 c = a * 2.0;
  vec2 d = A - pos;
  float kk = 1.0/dot(b,b);
  float kx = kk * dot(a,b);
  float ky = kk * (2.0*dot(a,a) + dot(d,b)) / 3.0;
  float kz = kk * dot(d,a);
  float res = 0.0;
  float p = ky - kx*kx;
  float p3 = p*p*p;
  float q = kx*(2.0*kx*kx - 3.0*ky) + kz;
  float h = q*q + 4.0*p3;
  if (h >= 0.0) {
    h = sqrt(h);
    vec2 x = (vec2(h, -h) - q) / 2.0;
    vec2 uv = sign(x) * pow(abs(x), vec2(1.0/3.0));
    float t = clamp(uv.x + uv.y - kx, 0.0, 1.0);
    res = dot2(d + (c + b*t)*t);
  } else {
    float z = sqrt(-p);
    float v = acos(clamp(q/(p*z*2.0), -1.0, 1.0)) / 3.0;
    float m = cos(v);
    float n = sin(v)*1.732050808;
    vec3 t = clamp(vec3(m+m, -n-m, n-m)*z - kx, 0.0, 1.0);
    res = min(dot2(d + (c + b*t.x)*t.x), dot2(d + (c + b*t.y)*t.y));
  }
  return sqrt(res);
}

float sdOne(vec2 p, vec4 r, vec4 s, vec4 c){
  if (s.z > 0.5) { return sdBezier(p, r.xy, c.xy, r.zw) - s.x; }
  return sdRect(p, r, s);
}

float comb(float d, float di, bool first){
  if (first) return di;
  float k = u_a.y;
  if (k > 0.0) {
    float h = clamp(0.5 + 0.5*(di - d)/k, 0.0, 1.0);
    return mix(di, d, h) - k*h*(1.0-h);
  }
  return min(d, di);
}

float sdAll(vec2 p){
  float d = sdOne(p, u_rect[0], u_shp[0], u_ctl[0]);
  if (u_a.x > 1.5) d = comb(d, sdOne(p, u_rect[1], u_shp[1], u_ctl[1]), false);
  if (u_a.x > 2.5) d = comb(d, sdOne(p, u_rect[2], u_shp[2], u_ctl[2]), false);
  if (u_a.x > 3.5) d = comb(d, sdOne(p, u_rect[3], u_shp[3], u_ctl[3]), false);
  return d;
}

float hash(vec2 p){
  p = fract(p * vec2(123.34, 456.21));
  p += dot(p, p + 45.32);
  return fract(p.x * p.y);
}

vec3 mips(vec2 uv, float bl){
  vec3 a = texture2D(u_scene, uv).rgb;
  vec3 b = texture2D(u_blur1, uv).rgb;
  if (bl <= 0.0) return a;
  float f = bl * 3.0;
  if (f < 1.0) return mix(a, b, f);
  vec3 c = texture2D(u_blur2, uv).rgb;
  if (f < 2.0) return mix(b, c, f - 1.0);
  vec3 d = texture2D(u_blur3, uv).rgb;
  return mix(c, d, clamp(f - 2.0, 0.0, 1.0));
}

vec2 toUV(vec2 q){ return vec2(q.x/u_res.x, 1.0 - q.y/u_res.y); }

void main(){
  vec2 p = v_px;
  float dpi = u_a.w;
  float d = sdAll(p);

  float cover = 1.0 - smoothstep(-0.7, 0.7, d);
  float sh = 0.0;
  if (u_shadow.x > 0.0) {
    float ds = sdAll(p - vec2(0.0, u_shadow.y*dpi));
    float soft = u_shadow.z*dpi;
    sh = (1.0 - smoothstep(-soft*0.45, soft, ds)) * u_shadow.x;
  }
  if (cover <= 0.001 && sh <= 0.002) discard;

  float e = 1.0;
  vec2 g = vec2(sdAll(p + vec2(e,0.0)) - sdAll(p - vec2(e,0.0)),
                sdAll(p + vec2(0.0,e)) - sdAll(p - vec2(0.0,e)));
  g = g / max(length(g), 1e-4);

  float s = max(-d, 0.0);
  float bezel = max(u_a.z * dpi, 1.0);
  float press = u_c.w;
  bezel *= (1.0 + 0.18*press);
  float t = clamp(s / bezel, 0.0, 1.0);

  // Convex-squircle height profile h = (1-(1-t)^4)^(1/4): vertical wall at the rim, flat in the middle.
  float omt = 1.0 - t;
  float o4 = omt*omt*omt*omt;
  float h = pow(max(1.0 - o4, 1e-4), 0.25);
  float slope = omt*omt*omt * pow(max(1.0 - o4, 1e-3), -0.75);
  slope = min(slope, 14.0);
  float H = bezel * 1.1;
  float zs = H * slope / bezel;
  vec3 N = normalize(vec3(g * zs, 1.0));
  vec3 R = refract(vec3(0.0, 0.0, -1.0), N, 1.0 / u_b.x);
  // light travels through the slab before reaching the backdrop: thicker lens -> more displacement
  float depth = bezel * (0.85 + 1.6*h) * u_c.x * (1.0 + 0.35*press);
  // Apple's bezel pulls the surroundings *into* the rim: sample from just outside the edge.
  vec2 disp = -(R.xy / max(-R.z, 0.25)) * depth;
  float dl = length(disp);
  float dmax = bezel * 1.25 * max(u_c.x, 0.0001);
  disp *= min(1.0, dmax / max(dl, 1e-4));
  disp *= step(d, 0.5);

  vec2 cen = u_rect[0].xy;
  if (u_shp[0].z > 0.5) cen = (u_rect[0].xy + u_rect[0].zw) * 0.5;
  float mag = u_b.y;
  vec2 q = p + disp;
  q = cen + (q - cen) / mag;

  float bl = u_b.z;
  vec3 col;
  if (u_b.w > 0.0005) {
    float k = u_b.w;
    vec2 qr = p + disp*(1.0 + k*5.0);
    vec2 qb = p + disp*(1.0 - k*5.0);
    qr = cen + (qr - cen)/mag;
    qb = cen + (qb - cen)/mag;
    col = vec3(mips(toUV(qr), bl).r, mips(toUV(q), bl).g, mips(toUV(qb), bl).b);
  } else {
    col = mips(toUV(q), bl);
  }

  float lum = dot(col, vec3(0.299, 0.587, 0.114));
  col = mix(vec3(lum), col, u_d.x) * u_d.y;
  col = mix(col, u_tint.rgb, u_tint.a);

  vec2 L = vec2(cos(u_c.z), sin(u_c.z));
  float facing = dot(g, L);
  // lens body: faint light pooling toward the lit side, slight darkening on the far inner edge
  float edgeBand = exp(-s / (bezel * 0.55));
  col += vec3(0.10) * clamp(facing, 0.0, 1.0) * edgeBand * u_c.y;
  col *= 1.0 - 0.10 * clamp(-facing, 0.0, 1.0) * edgeBand * u_c.y;
  // crisp rim: hairline + short falloff, strongest facing the light, weaker on the opposite side
  float w1 = max(0.9 * dpi, 0.8);
  float rim = exp(-s / w1) * 0.85 + exp(-s / (w1 * 4.5)) * 0.22;
  float spec = rim * (pow(clamp(facing, 0.0, 1.0), 1.4) * 1.0 + pow(clamp(-facing, 0.0, 1.0), 1.4) * 0.55 + 0.10);
  spec *= u_c.y * (1.0 + 0.7*press);
  col += vec3(spec) * (0.85 + 0.15*lum);
  col = mix(col, vec3(1.0), pow(1.0 - t, 4.0) * u_d.w * 0.5);
  col += vec3(0.05 * press);

  if (u_touch.w > 0.0) {
    vec2 tp = (p - u_touch.xy) / max(u_touch.z, 1.0);
    col += vec3(exp(-dot(tp,tp)*1.6) * u_touch.w * 0.22);
  }

  if (u_bw.x > 0.0) {
    float bw = u_bw.x * dpi;
    float line = 1.0 - smoothstep(0.0, 0.75, abs(s - bw*0.5) - bw*0.5 + 0.35);
    float dirk = mix(1.0, 0.25 + 0.75*clamp(facing*0.5+0.5, 0.0, 1.0), u_bw.y);
    col = mix(col, u_bcol.rgb, line * u_bcol.a * dirk);
  }

  col += (hash(p + fract(u_d.z*1000.0)) - 0.5) * (u_d.z + 0.003);

  float op = u_shadow.w;
  cover *= op; sh *= op;
  float a = cover + (1.0 - cover) * sh;
  gl_FragColor = vec4(col * cover, a);
}"#;

/// 2D canvas: rounded-rect SDF fills, strokes, soft shadows, glyphs.
pub const CANVAS_VS: &str = r#"#version 100
attribute vec2 a_pos;
attribute vec2 a_loc;
attribute vec4 a_col;
attribute vec4 a_p0;
attribute vec4 a_p1;
uniform vec2 u_res;
varying vec2 v_loc;
varying vec4 v_col;
varying vec4 v_p0;
varying vec4 v_p1;
void main(){
  v_loc = a_loc; v_col = a_col; v_p0 = a_p0; v_p1 = a_p1;
  gl_Position = vec4(a_pos.x/u_res.x*2.0-1.0, 1.0-a_pos.y/u_res.y*2.0, 0.0, 1.0);
}"#;

pub const CANVAS_FS: &str = r#"#version 100
precision highp float;
uniform sampler2D u_atlas;
varying vec2 v_loc;
varying vec4 v_col;
varying vec4 v_p0;   // hw, hh, r, mode
varying vec4 v_p1;   // thickness / softness, 0,0,0
float sdRR(vec2 p, vec2 hb, float r){
  vec2 q = abs(p) - (hb - vec2(r));
  return length(max(q,0.0)) + min(max(q.x,q.y),0.0) - r;
}
void main(){
  float mode = v_p0.w;
  vec4 c = v_col;
  if (mode < 0.5) {
    float d = sdRR(v_loc, v_p0.xy, v_p0.z);
    c.a *= clamp(0.5 - d, 0.0, 1.0);
  } else if (mode < 1.5) {
    c.a *= texture2D(u_atlas, v_loc).a;
  } else if (mode < 2.5) {
    float d = abs(sdRR(v_loc, v_p0.xy, v_p0.z)) - v_p1.x*0.5;
    c.a *= clamp(0.5 - d, 0.0, 1.0);
  } else {
    float d = sdRR(v_loc, v_p0.xy, v_p0.z);
    c.a *= (1.0 - smoothstep(-v_p1.x*0.4, v_p1.x, d));
  }
  if (c.a <= 0.002) discard;
  gl_FragColor = vec4(c.rgb, c.a);
}"#;

/// Animated mesh-gradient wallpaper (drawn into the scene behind all glass).
pub const BACKDROP_FS: &str = r#"#version 100
precision highp float;
varying vec2 v_px;
uniform vec2 u_res;
uniform float u_time;
uniform vec4 u_c0; uniform vec4 u_c1; uniform vec4 u_c2; uniform vec4 u_c3; uniform vec4 u_base;
uniform vec4 u_cfg;   // blob size, motion amount, grid amount, style
uniform vec2 u_par;   // parallax offset (px)
float blob(vec2 p, vec2 c, float r){ vec2 d = (p-c)/r; return exp(-dot(d,d)); }
float hash(vec2 p){ p = fract(p*vec2(123.34,456.21)); p += dot(p,p+45.32); return fract(p.x*p.y); }
void main(){
  vec2 uv = v_px / u_res;
  float asp = u_res.x/u_res.y;
  vec2 p = vec2(uv.x*asp, uv.y);
  float t = u_time * 0.18 * u_cfg.y;
  vec2 par = u_par / u_res.y;
  vec3 col = u_base.rgb;
  float r = u_cfg.x;
  col = mix(col, u_c0.rgb, clamp(blob(p, vec2(0.25*asp+0.18*sin(t*1.3), 0.25+0.14*cos(t*0.9)) + par*0.6, r*0.9)*u_c0.a, 0.0, 1.0));
  col = mix(col, u_c1.rgb, clamp(blob(p, vec2(0.80*asp+0.16*cos(t*1.1), 0.30+0.18*sin(t*1.2)) + par*1.0, r)*u_c1.a, 0.0, 1.0));
  col = mix(col, u_c2.rgb, clamp(blob(p, vec2(0.55*asp+0.2*sin(t*0.8), 0.82+0.12*cos(t*1.4)) + par*1.4, r*1.1)*u_c2.a, 0.0, 1.0));
  col = mix(col, u_c3.rgb, clamp(blob(p, vec2(0.12*asp+0.1*cos(t*1.7), 0.88+0.1*sin(t*0.7)) + par*0.8, r*0.7)*u_c3.a, 0.0, 1.0));
  // ring / grid detail so glass has something sharp to bend
  if (u_cfg.z > 0.0) {
    vec2 g = (p + par*2.0) * 14.0;
    vec2 f = abs(fract(g) - 0.5);
    float line = 1.0 - smoothstep(0.0, 0.035, min(f.x, f.y) - 0.465 + 0.035);
    col = mix(col, vec3(1.0), line * u_cfg.z);
  }
  col += (hash(v_px) - 0.5) * 0.012;
  gl_FragColor = vec4(col, 1.0);
}"#;
