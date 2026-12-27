// Shared by every shader: the frame's numbers, noise, and the lights of the film.
struct Frame {
  vp: mat4x4f, ivp: mat4x4f, vp2: mat4x4f,          // camera now, its inverse, camera at the end of this sub-picture
  moon_a: mat4x4f, moon_b: mat4x4f, head: mat4x4f, fire_m: mat4x4f, // shadow cameras
  cam: vec4f,        // position, time
  moon: vec4f,       // direction to the moon, power
  moon_col: vec4f,   // colour, sky light
  lamp: vec4f, lamp_dir: vec4f /* and how bright the last carriage's lamps burn */, lamp_col: vec4f,
  fire: vec4f, fire_col: vec4f,
  win: vec4f,        // colour, power
  train: vec4f,      // engine front x, last carriage front height, rear height, exposure
  grind: vec4f,      // where the last carriage scrapes the rock, strength
  tail: vec4f,       // red lamp, power
  misc: vec4f,       // seed, blend between simulated frames, weight of this sub-picture, haze
  dust_lo: vec4f, dust_sz: vec4f, steam_lo: vec4f, steam_sz: vec4f,
  res: vec4f,        // width, height, length of this sub-picture in seconds, dust thickness
  wind: vec4f,
  kick: vec4f,       // firelight thrown back onto the driver, power
  blaze: vec4f,      // the fire out of the chimney, power
};
@group(0) @binding(0) var<uniform> F: Frame;

fn hash1(n: u32) -> f32 {
  var x = n; x ^= x >> 16u; x *= 0x7feb352du; x ^= x >> 15u; x *= 0x846ca68bu; x ^= x >> 16u;
  return f32(x >> 8u) / 16777216.0;
}
fn hashv(p: vec3i) -> f32 {
  return hash1(bitcast<u32>(p.x) * 73856093u ^ bitcast<u32>(p.y) * 19349663u ^ bitcast<u32>(p.z) * 83492791u);
}
fn noise(p: vec3f) -> f32 {
  let i = vec3i(floor(p)); let f = fract(p); let u = f * f * (3.0 - 2.0 * f);
  return mix(mix(mix(hashv(i), hashv(i + vec3i(1,0,0)), u.x), mix(hashv(i + vec3i(0,1,0)), hashv(i + vec3i(1,1,0)), u.x), u.y),
             mix(mix(hashv(i + vec3i(0,0,1)), hashv(i + vec3i(1,0,1)), u.x), mix(hashv(i + vec3i(0,1,1)), hashv(i + vec3i(1,1,1)), u.x), u.y), u.z);
}
fn fbm(p0: vec3f, oct: i32) -> f32 {
  var p = p0; var a = 0.5; var s = 0.0; var n = 0.0;
  for (var i = 0; i < oct; i++) { s += a * noise(p); n += a; a *= 0.5; p = p * 2.03 + vec3f(17.1, 9.2, 5.7); }
  return s / n;
}
fn sat(x: f32) -> f32 { return clamp(x, 0.0, 1.0); }
fn dither(px: vec2f, k: f32) -> f32 { // interleaved gradient noise, a new pattern for every sub-picture
  return fract(52.9829189 * fract(dot(px + 5.588238 * (F.misc.x + k * 17.0), vec2f(0.06711056, 0.00583715))));
}
// headlamp: a tight beam with a soft skirt
fn lamp_at(P: vec3f) -> vec3f {
  let d = P - F.lamp.xyz; let r2 = dot(d, d); let c = dot(d, F.lamp_dir.xyz) / sqrt(r2 + 1e-6);
  let beam = smoothstep(0.925, 0.992, c) + 0.10 * smoothstep(0.55, 0.95, c);
  return F.lamp_col.rgb * (F.lamp.w * beam / (r2 + 6.0));
}
// height of the train's floor above the rail (only the last carriage ever leaves it)
fn floor_y(x: f32) -> f32 {
  let k = (F.train.x - 90.0 - x) / 16.0;
  if (k < 0.0 || k > 1.05) { return 0.0; }
  return mix(F.train.y, F.train.z, k);
}
// carriage windows: a soft glow along the side, plus the lit panes thrown on whatever is near
fn windows_at(P0: vec3f, N: vec3f, wrap: f32) -> vec3f {
  let P = vec3f(P0.x, P0.y - floor_y(P0.x), P0.z);
  let back = F.train.x - 22.0 - P.x; // metres behind the first carriage's front
  if (back < -9.0 || back > 93.0) { return vec3f(0.0); }
  let side = select(-1.0, 1.0, P.z >= 0.0);
  let out = abs(P.z) - 1.5;
  if (out < 0.0) { return vec3f(0.0); }
  let ends = smoothstep(-9.0, 2.0, back) * (1.0 - smoothstep(82.0, 93.0, back));
  // soft: a long bright strip at window height
  let to = vec3f(0.0, 2.45 - P.y, -side * (out + 0.02)); let l = length(to); let L = to / l;
  let face = sat(dot(vec3f(0.0, 0.0, side), -L));
  let under = select(1.0, 0.30, P.y < -0.4 && abs(P.z) < 3.0);
  var e = 0.11 * (sat(dot(N, L)) * (1.0 - wrap) + wrap) * face / (0.35 + l * (0.6 + 0.55 * l)) * ends * under;
  // what the windows throw on the sleepers falls through the gaps onto the ironwork below
  if (P.y < -0.4) { e += 0.085 * exp(P.y / 5.0) * smoothstep(4.5, 2.2, abs(P.z)) * ends * (0.45 + 0.55 * sat(N.y * 0.6 + 0.4)) * (0.55 + 0.45 * sin(back * 0.739)); }
  // sharp: the lamp inside each compartment shines through its window
  let car = clamp(floor(back / 17.0), 0.0, 4.0);
  let burn = select(1.0, F.lamp_dir.w, back > 67.5);
  let lx = back - car * 17.0;
  let w = round((lx - 2.16) / 1.72);
  let tw = 1.45 / abs(P.z);
  let hy = 3.30 + (P.y - 3.30) * tw;
  for (var k = -1; k <= 1; k++) {
    let i = w + f32(k);
    if (i < 0.0 || i > 7.0) { continue; }
    let cx = 2.16 + 1.72 * i;
    let hx = (lx - cx) * tw;
    let soft = 0.03 + 0.03 * out;
    let inx = smoothstep(0.61 + soft, 0.61 - soft, abs(hx)); let iny = smoothstep(0.47 + soft, 0.47 - soft, abs(hy - 2.45));
    let d = vec3f(-(cx - lx), 3.30 - P.y, -P.z); let r2 = dot(d, d);
    e += 1.5 * inx * iny * (sat(dot(N, d) / sqrt(r2)) * (1.0 - wrap) + wrap) / (1.0 + r2 * (1.0 + 0.05 * r2)) * under;
  }
  return F.win.rgb * (F.win.w * e * burn);
}
fn point_at(P: vec3f, N: vec3f, q: vec3f, wrap: f32, reach: f32) -> f32 {
  let d = q - P; let r2 = dot(d, d);
  return (sat(dot(N, d) / sqrt(r2 + 1e-5)) * (1.0 - wrap) + wrap) / (r2 + 0.05) * pow(sat(1.0 - r2 / (reach * reach)), 2.0);
}
