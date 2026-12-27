// Draws every solid thing into the picture buffers (colour, normal, depth), and into the shadow maps.
struct Pass { vp: mat4x4f };
@group(0) @binding(1) var<storage, read> parts: array<mat4x4f>;
@group(0) @binding(2) var<storage, read> beam_a: array<vec4f>; // three per member: end + up.x, middle + up.y, end + up.z
@group(0) @binding(3) var<storage, read> beam_b: array<vec4f>;
@group(0) @binding(4) var<storage, read> beam_s: array<vec4f>; // width, height, kind, seed
@group(0) @binding(5) var<storage, read> ice_a: array<vec4f>;  // two per piece: position + scale, rotation
@group(0) @binding(6) var<storage, read> ice_b: array<vec4f>;
@group(0) @binding(7) var<storage, read> ice_s: array<vec4f>;  // size, seed
@group(1) @binding(0) var<uniform> P: Pass;

struct V {
  @builtin(position) clip: vec4f,
  @location(0) world: vec3f,
  @location(1) n: vec3f,
  @location(2) col: vec4f,
  @location(3) local: vec4f, // position on the piece itself, so its frost travels with it
  @location(4) @interpolate(flat) mat: u32,
};
struct Out { @location(0) col: vec4f, @location(1) n: vec4f };

@vertex fn mesh_v(@location(0) p: vec3f, @location(1) n: vec3f, @location(2) c: u32, @location(3) b: u32) -> V {
  let w = f32(b >> 24u) / 255.0;
  let m0 = parts[b & 0xfffu]; let m1 = parts[(b >> 12u) & 0xfffu];
  var wp = (m0 * vec4f(p, 1.0)).xyz; var wn = (m0 * vec4f(n, 0.0)).xyz;
  if (w > 0.0) { wp = mix(wp, (m1 * vec4f(p, 1.0)).xyz, w); wn = mix(wn, (m1 * vec4f(n, 0.0)).xyz, w); }
  var o: V;
  o.world = wp; o.clip = P.vp * vec4f(wp, 1.0); o.n = wn;
  o.col = vec4f(unpack4x8unorm(c).rgb, 0.0); o.mat = c >> 24u; o.local = vec4f(p, 0.0);
  return o;
}
fn qrot(q: vec4f, v: vec3f) -> vec3f { return v + 2.0 * cross(q.xyz, cross(q.xyz, v) + q.w * v); }

// an iron member: outline (x, y in half widths) pushed along a curve through its three points
@vertex fn beam_v(@location(0) p: vec3f, @location(1) n: vec3f, @builtin(instance_index) i: u32) -> V {
  let k = F.misc.y;
  let A = mix(beam_a[i * 3u], beam_b[i * 3u], k); let M = mix(beam_a[i * 3u + 1u], beam_b[i * 3u + 1u], k); let B = mix(beam_a[i * 3u + 2u], beam_b[i * 3u + 2u], k);
  let s = beam_s[i];
  let c = 2.0 * M.xyz - 0.5 * (A.xyz + B.xyz); let t = p.z;
  var mid = mix(mix(A.xyz, c, t), mix(c, B.xyz, t), t);
  var d = normalize(mix(c - A.xyz, B.xyz - c, t) + 1e-6);
  if (s.z > 11.5) { mid = mix(A.xyz, B.xyz, t); d = normalize(B.xyz - A.xyz); }
  var up = vec3f(A.w, M.w, B.w); up = normalize(up - d * dot(up, d) + 1e-6); let sd = cross(d, up);
  let len = distance(A.xyz, B.xyz);
  let lp = vec3f(p.xy * s.xy * 0.5, t * len);
  // thick frost makes it lumpy
  let frost = select(0.0, 0.03, s.x > 0.12) * (noise(vec3f(p.xy * 1.3 + s.w, t * len * 2.2)) - 0.25);
  let nl = n.x * sd + n.y * up;
  var o: V;
  o.world = mid + sd * lp.x + up * lp.y + nl * frost + d * (n.z * 0.02);
  o.clip = P.vp * vec4f(o.world, 1.0);
  o.n = nl + d * n.z;
  let kind = u32(s.z);
  o.mat = 32u + kind; o.col = vec4f(0.0, 0.0, 0.0, n.y); o.local = vec4f(lp, s.w);
  return o;
}
@vertex fn ice_v(@location(0) p: vec3f, @location(1) n: vec3f, @builtin(instance_index) i: u32) -> V {
  let k = F.misc.y;
  let a = ice_a[i * 2u]; let b = ice_b[i * 2u]; var q0 = ice_a[i * 2u + 1u]; var q1 = ice_b[i * 2u + 1u];
  if (dot(q0, q1) < 0.0) { q1 = -q1; }
  let q = normalize(mix(q0, q1, k)); let s = ice_s[i];
  let h = s.w;
  var lp = p * s.xyz * mix(a.w, b.w, k);
  let wob = vec3f(noise(p * 2.7 + h), noise(p * 2.7 + h + 40.0), noise(p * 2.7 + h + 80.0)) - 0.5;
  lp += wob * s.xyz * vec3f(0.7, 0.06, 0.7);
  var o: V;
  o.world = mix(a.xyz, b.xyz, k) + qrot(q, lp);
  o.clip = P.vp * vec4f(o.world, 1.0);
  o.n = qrot(q, normalize(n / s.xyz)); o.mat = 64u; o.col = vec4f(0.0); o.local = vec4f(lp, h);
  return o;
}

// 1 = lies flat enough for snow, broken up by noise
fn snow(ny: f32, p: vec3f, lo: f32, hi: f32) -> f32 { return smoothstep(lo, hi, ny + (fbm(p, 3) - 0.5) * 0.7); }

@fragment fn paint_f(v: V, @builtin(front_facing) front: bool) -> Out {
  var n = normalize(v.n); if (dot(n, F.cam.xyz - v.world) < 0.0) { n = -n; }
  var c = v.col.rgb; var m = 0.0; var gloss = 0.0; // m: 0 matte, .25 skin, .5 river, .75.. gives light
  let W = v.world;
  if (v.mat == 64u) {              // ice
    c = mix(vec3f(0.50, 0.64, 0.74), vec3f(0.80, 0.87, 0.92), noise(v.local.xyz * 9.0 + v.local.w)); gloss = 0.8;
  } else if (v.mat >= 32u) {       // ironwork and timber
    let kind = v.mat - 32u; let q = v.local.xyz + v.local.w;
    c = vec3f(0.135, 0.145, 0.165) * (0.8 + 0.4 * noise(q * 3.0)); gloss = 0.35;
    if (kind == 6u) { c = vec3f(0.115, 0.10, 0.092); gloss = 0.0; }
    if (kind == 7u) { c = vec3f(0.25, 0.25, 0.28); gloss = 0.9; }
    if (kind == 12u) { c = vec3f(0.27, 0.27, 0.29) * (0.7 + 0.6 * noise(q * 1.3)); gloss = 0.0; }
    let rime = smoothstep(0.40, 0.72, fbm(q * vec3f(5.0, 5.0, 1.5), 3)) * 0.75;
    let top = smoothstep(0.35, 0.65, v.col.a + (fbm(q * vec3f(4.0, 4.0, 2.2), 2) - 0.5) * 0.6) * select(0.92, 0.55, kind == 6u) * select(1.0, 0.35, kind == 7u);
    c = mix(c, vec3f(0.50, 0.60, 0.70), rime * 0.62); c = mix(c, vec3f(0.80, 0.86, 0.93), top);
    gloss = mix(gloss, 0.25, max(rime, top));
  } else if (v.mat == 1u) {        // rock and snow
    let strat = (0.75 + 0.5 * fbm(vec3f(W.x * 0.12, W.y * 0.9, W.z * 0.12), 3)) * (0.35 + 1.3 * smoothstep(0.25, 0.75, fbm(vec3f(W.x * 0.03, W.y * 0.018, W.z * 0.045), 4)));
    let bump = vec3f(noise(W * 1.1), noise(W * 1.1 + 30.0), noise(W * 1.1 + 60.0)) - 0.5;
    let nn = normalize(n + bump * 0.55);
    let fresh = step(181.0, W.x) * step(W.x, 190.0) * step(W.y, -1.2) * step(-30.0, W.y); // rock that has only just been laid bare holds no snow
    let s = snow(n.y - 0.30 * smoothstep(-3.0, -9.0, W.y) * step(abs(W.x), 181.0) * step(-90.0, W.y), W * 0.45, 0.30, 0.62) * (1.0 - 0.85 * fresh);
    c = mix(c * strat * (0.75 + 0.5 * noise(W * 2.3)), vec3f(0.82, 0.87, 0.93), s); n = normalize(mix(nn, normalize(n + bump * 0.14), s));
  } else if (v.mat == 8u) {        // the frozen river
    let s = smoothstep(0.42, 0.60, fbm(vec3f(W.x * 0.055, 0.0, W.z * 0.022), 4));
    let crack = smoothstep(0.035, 0.0, abs(fbm(vec3f(W.x * 0.10, 5.0, W.z * 0.10), 4) - 0.5));
    c = mix(vec3f(0.11, 0.17, 0.23), vec3f(0.74, 0.80, 0.88), max(s, crack * 0.6)); gloss = mix(0.9, 0.0, s);
  } else if (v.mat == 9u) {        // pines, snow on the branches
    c = mix(c * (0.6 + 0.8 * noise(W * 3.0)), vec3f(0.70, 0.76, 0.84), snow(n.y, W * 1.6, 0.62, 0.95) * 0.85);
  } else if (v.mat == 3u) { m = 0.80; }
  else if (v.mat == 4u) { m = 0.90; }
  else if (v.mat == 2u) {          // painted train, snow and frost on its upper faces
    gloss = 0.55; let q = v.local.xyz;
    let up = snow(n.y, q * vec3f(0.9, 2.0, 2.4), 0.72, 1.02) * step(2.0, q.y) * step(abs(n.y - 0.5), 0.51);
    c = c * (0.85 + 0.3 * noise(q * 6.0)); c = mix(c, vec3f(0.74, 0.80, 0.87), up * 0.92 * step(q.x, -0.4)); gloss = mix(gloss, 0.0, up);
  } else if (v.mat == 11u) { gloss = 0.9; }
  else if (v.mat == 5u) { m = 0.25; gloss = 0.30; let b = vec3f(noise(v.local.xyz * 700.0), noise(v.local.xyz * 700.0 + 9.0), noise(v.local.xyz * 700.0 + 19.0)) - 0.5; n = normalize(n + b * 0.10); }
  else if (v.mat == 6u) { gloss = 0.35; let q = v.local.xyz; let b = noise(vec3f(q.x * 120.0 + q.y * 90.0, q.y * 120.0 - q.x * 90.0, q.z * 900.0)) - 0.5; n = normalize(n + vec3f(0.1, 0.1, 0.9) * b * 0.7); c *= 0.7 + 0.9 * (b + 0.5); }
  else if (v.mat == 7u) { gloss = 1.0; m = 0.30; }
  else if (v.mat == 10u) { let q = v.local.xyz; let b = vec3f(noise(q * 420.0), noise(q * 420.0 + 9.0), noise(q * 420.0 + 19.0)) - 0.5; n = normalize(n + b * 0.35); c *= 0.8 + 0.4 * noise(q * 25.0); }
  var o: Out; o.col = vec4f(c, m); o.n = vec4f(n, gloss); return o;
}
