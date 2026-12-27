// Lights the picture: moon with real shadows, headlamp, firebox, windows, sparks, sky.
@group(1) @binding(0) var t_col: texture_2d<f32>;
@group(1) @binding(1) var t_n: texture_2d<f32>;
@group(1) @binding(2) var t_z: texture_depth_2d;
@group(1) @binding(3) var s_moon_a: texture_depth_2d;
@group(1) @binding(4) var s_moon_b: texture_depth_2d;
@group(1) @binding(5) var s_head: texture_depth_2d;
@group(1) @binding(6) var s_fire: texture_depth_2d;
@group(1) @binding(7) var cmp: sampler_comparison;
@group(1) @binding(8) var lin: sampler;
@group(1) @binding(9) var v_dust: texture_3d<f32>;  // thickness, moonlight that gets there, sky light that gets there
@group(1) @binding(10) var v_steam: texture_3d<f32>;
@group(1) @binding(11) var v_noise: texture_3d<f32>;

@vertex fn full(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
  return vec4f(f32(i & 1u) * 4.0 - 1.0, f32(i >> 1u) * 4.0 - 1.0, 0.0, 1.0);
}
fn world(px: vec2f, size: vec2f, z: f32) -> vec3f {
  let h = F.ivp * vec4f(px.x / size.x * 2.0 - 1.0, 1.0 - px.y / size.y * 2.0, z, 1.0); return h.xyz / h.w;
}
fn project(m: mat4x4f, P: vec3f) -> vec3f { let h = m * vec4f(P, 1.0); return vec3f(h.x / h.w * 0.5 + 0.5, 0.5 - h.y / h.w * 0.5, select(h.z / h.w, 2.0, h.w <= 0.0)); }
fn inside(q: vec3f) -> bool { return all(q.xy > vec2f(0.002)) && all(q.xy < vec2f(0.998)) && q.z < 1.0; }
fn moon_shadow(P: vec3f, N: vec3f, j: vec2f) -> f32 {
  let r = sqrt(j.x) * vec2f(cos(j.y * 6.2832), sin(j.y * 6.2832));
  let b = project(F.moon_b, P + N * 0.012);
  if (inside(b)) { return textureSampleCompareLevel(s_moon_b, cmp, b.xy + r * 0.0016, b.z - 0.00004); }
  let a = project(F.moon_a, P + N * 0.09);
  if (inside(a)) { return textureSampleCompareLevel(s_moon_a, cmp, a.xy + r * 0.0007, a.z - 0.00025); }
  return 1.0;
}
fn head_shadow(P: vec3f, j: vec2f) -> f32 {
  let q = project(F.head, P); if (!inside(q)) { return 1.0; }
  return textureSampleCompareLevel(s_head, cmp, q.xy + (j - 0.5) * 0.003, q.z - 0.0004);
}
fn fire_shadow(P: vec3f, j: vec2f) -> f32 {
  let q = project(F.fire_m, P); if (!inside(q)) { return 0.0; }
  let r = sqrt(j.x) * vec2f(cos(j.y * 6.2832), sin(j.y * 6.2832));
  return textureSampleCompareLevel(s_fire, cmp, q.xy + r * 0.010, q.z - 0.0022);
}
fn dust_moon(P: vec3f) -> f32 {
  let q = (P - F.dust_lo.xyz) / F.dust_sz.xyz;
  if (any(q < vec3f(0.0)) || any(q > vec3f(1.0))) { return 1.0; }
  return textureSampleLevel(v_dust, lin, q, 0.0).g;
}
fn cloud(d: vec3f) -> f32 { // thin cloud over the sky
  var q = d.xz / (d.y + 0.16); q = vec2f(q.x * 0.8 - q.y * 0.6, q.x * 0.6 + q.y * 0.8); q += 0.9 * vec2f(fbm(vec3f(q * 1.3, 7.0), 3), fbm(vec3f(q * 1.3, 17.0), 3));
  return smoothstep(0.34, 0.80, fbm(vec3f(q * 0.85 + F.cam.w * 0.006, 1.0), 5));
}
fn ridge(a: f32, s: f32, h: f32) -> f32 { return h * (0.35 + fbm(vec3f(cos(a) * s + 20.0, s, sin(a) * s + 20.0), 5)); }
fn sky(d: vec3f) -> vec3f {
  let M = F.moon.xyz; let mc = F.moon_col.rgb; let c = dot(d, M);
  let y = max(d.y, 0.0);
  var s = mix(vec3f(0.042, 0.066, 0.115), vec3f(0.009, 0.017, 0.040), smoothstep(0.0, 0.50, y));
  s += mc * (0.055 * pow(sat(c), 12.0) + 0.40 * pow(sat(c), 200.0));
  let cl = cloud(vec3f(d.x, y, d.z));
  // stars between the clouds
  let sp = d * 260.0; let sc = vec3i(floor(sp)); let sh = hashv(sc);
  if (sh > 0.9965) { let f = length(fract(sp) - 0.5); s += vec3f(0.9, 0.95, 1.0) * smoothstep(0.30, 0.0, f) * (sh - 0.9965) * 220.0 * (1.0 - cl) * smoothstep(0.05, 0.3, y); }
  // the moon behind thin cloud
  let ang = acos(clamp(c, -1.0, 1.0));
  let disc = smoothstep(0.0195, 0.0180, ang) * (0.80 + 0.35 * noise(d * 90.0));
  s += mc * (0.030 + 0.85 * pow(sat(c), 40.0)) * cl * 0.6;
  s += vec3f(0.93, 0.97, 1.0) * disc * 9.0 * (1.0 - 0.55 * cl);
  s += mc * 0.9 * exp(-ang * 22.0) * (0.6 + 0.8 * cl);
  // far mountains
  let a = atan2(d.z, d.x); let e = asin(clamp(d.y, -1.0, 1.0));
  let r1 = ridge(a + 4.0, 3.1, 0.150); let r2 = ridge(a + 9.0, 5.3, 0.092);
  let lit = 0.6 + 0.4 * noise(vec3f(a * 60.0, e * 90.0, 3.0));
  if (e < r1) { s = mix(vec3f(0.036, 0.056, 0.092) * lit * 1.25, vec3f(0.052, 0.080, 0.128), smoothstep(r1, 0.0, e)); }
  if (e < r2) { s = mix(vec3f(0.017, 0.028, 0.050), vec3f(0.042, 0.064, 0.104), smoothstep(r2, -0.02, e)); }
  return s;
}
fn occlusion(px: vec2f, P: vec3f, N: vec3f, dist: f32) -> f32 { // how closed-in a spot is, from the depth around it
  let radius = clamp(dist * 0.05, 0.05, 1.6); var o = 0.0;
  let j = dither(px, 3.0) * 6.2832; let j2 = dither(px, 4.0);
  for (var i = 0; i < 7; i++) {
    let a = j + f32(i) * 2.39996; let r = sqrt((f32(i) + j2) / 7.0); let h = 1.0 - r * r * 0.7;
    var d = normalize(vec3f(cos(a) * r, h, sin(a) * r) );
    let T = normalize(cross(N, vec3f(0.31, 0.72, 0.62))); let B = cross(N, T);
    let Q = P + (T * d.x + B * d.z + N * d.y) * radius * (0.25 + 0.75 * fract(j2 + f32(i) * 0.618));
    let h4 = F.vp * vec4f(Q, 1.0); let s = vec2f(h4.x / h4.w * 0.5 + 0.5, 0.5 - h4.y / h4.w * 0.5);
    if (any(s < vec2f(0.0)) || any(s > vec2f(1.0))) { continue; }
    let z = textureLoad(t_z, vec2i(s * F.res.xy), 0); if (z >= 1.0) { continue; }
    let S = world(s * F.res.xy, F.res.xy, z); let ds = distance(S, F.cam.xyz); let dq = distance(Q, F.cam.xyz);
    o += step(ds, dq - 0.03 * radius) * smoothstep(3.0 * radius, 0.3 * radius, dq - ds);
  }
  return 1.0 - 0.85 * o / 7.0;
}
fn spec(N: vec3f, V: vec3f, L: vec3f, g: f32) -> f32 {
  let H = normalize(V + L); let e = mix(12.0, 110.0, g); return pow(sat(dot(N, H)), e) * (e + 8.0) * 0.0398 * sat(dot(N, L)) * mix(0.04, 0.12, g) * smoothstep(0.0, 0.3, g) * 3.0;
}
@fragment fn light_f(@builtin(position) px: vec4f) -> @location(0) vec4f {
  let ip = vec2i(px.xy); let z = textureLoad(t_z, ip, 0);
  let far = world(px.xy, F.res.xy, 1.0); let dir = normalize(far - F.cam.xyz);
  if (z >= 1.0) { return vec4f(sky(dir), 1.0); }
  let a = textureLoad(t_col, ip, 0); let nn = textureLoad(t_n, ip, 0);
  let P = world(px.xy, F.res.xy, z); let dist = distance(P, F.cam.xyz);
  if (a.a > 0.7) { // things that give light
    if (a.a > 0.85) { // a window: lamp at the top, darker toward the sill
      let y = P.y - floor_y(P.x); let g = sat((y - 1.95) / 1.0); return vec4f(a.rgb * select(1.0, F.lamp_dir.w, F.train.x - P.x > 89.5) * mix(1.5, 4.2, g * g) * (0.85 + 0.3 * noise(vec3f(floor(P.x - F.train.x + 200.0), 1.0, 1.0))), 1.0);
    }
    let lampish = a.r > 0.95 && a.b > 0.4; return vec4f(a.rgb * a.rgb * select(select(5.0, 1.0, a.r < 0.8), 34.0, lampish), 1.0);
  }
  let N = normalize(nn.xyz); let V = -dir; let g = nn.w; let skin = select(0.0, 0.28, abs(a.a - 0.25) < 0.02);
  let j = vec2f(dither(px.xy, 0.0), dither(px.xy, 1.0)); let ao = occlusion(px.xy, P, N, dist);
  let alb = a.rgb;
  // moon
  let L = F.moon.xyz; let nl = dot(N, L); var sum = vec3f(0.0);
  if (nl > -0.3) {
    let sh = moon_shadow(P, N, j) * dust_moon(P) * (0.80 + 0.30 * noise(vec3f(P.xz * 0.012, F.cam.w * 0.05)));
    let d = sat((nl + skin) / (1.0 + skin));
    sum += F.moon_col.rgb * F.moon.w * sh * (alb * d + spec(N, V, L, g));
  }
  // sky and snow bounce
  let up = N.y * 0.5 + 0.5; let skyc = mix(vec3f(0.17, 0.20, 0.26), vec3f(0.26, 0.37, 0.56), up);
  let R = reflect(dir, N); let fres = 0.03 + 0.5 * pow(1.0 - sat(dot(N, V)), 5.0);
  sum += F.moon_col.w * ao * (alb * skyc + skyc * fres * g * smoothstep(-0.2, 0.6, R.y));
  // light bounced back from the bright side of the gorge keeps shapes readable
  sum += alb * F.moon_col.w * ao * vec3f(0.10, 0.13, 0.18) * sat(dot(N, normalize(vec3f(0.4, 0.1, 0.9))) * 0.6 + 0.4);
  // headlamp
  let ld = F.lamp.xyz - P; let ll = normalize(ld);
  let hl = lamp_at(P); if (hl.r > 0.002) { sum += hl * head_shadow(P + N * 0.03, j) * (alb * sat(dot(N, ll)) + spec(N, V, ll, g)); }
  // firebox: the open door in the cab, and the ashpan under it
  let fd = F.fire.xyz - P; let fr = length(fd);
  if (fr < 9.0) { let fl = fd / fr; let s = fire_shadow(P + N * 0.006, vec2f(dither(px.xy, 6.0), dither(px.xy, 7.0)));
    let e = F.fire.w / (fr * fr + 0.12) * pow(sat(1.0 - fr / 9.0), 1.5);
    sum += F.fire_col.rgb * e * s * (alb * sat((dot(N, fl) + skin) / (1.0 + skin)) + spec(N, V, fl, g));
    // glow off the cab walls
    if (P.y > 1.4 && P.y < 4.2) { sum += F.fire_col.rgb * vec3f(1.0, 0.9, 0.8) * alb * ao * F.fire.w * 0.055 * pow(sat(1.0 - fr / 4.0), 1.0) * (0.6 + 0.4 * dot(N, normalize(vec3f(0.6, -0.3, -0.5)))); } }
  if (F.kick.w > 0.0 && P.y > 1.4 && abs(P.z) < 1.44) { let kd = F.kick.xyz - P; let kr = length(kd); if (kr < 2.2) { sum += F.fire_col.rgb * vec3f(1.0, 1.1, 1.2) * F.kick.w / (kr * kr + 0.15) * pow(1.0 - kr / 2.2, 1.0) * (alb * sat((dot(N, kd / kr) + skin) / (1.0 + skin)) + spec(N, V, kd / kr, g)); } }
  sum += alb * F.fire_col.rgb * point_at(P, N, vec3f(F.train.x - 10.1, 0.55, 0.0), 0.1, 7.0) * 2.2 * select(1.0, 0.0, P.y > 1.4);
  // windows, tail lamp, sparks
  sum += (alb + 0.04 * g) * windows_at(P, N, 0.12) * mix(1.0, ao, 0.5);
  sum += alb * vec3f(1.0, 0.06, 0.03) * F.tail.w * point_at(P, N, F.tail.xyz, 0.15, 9.0);
  if (F.blaze.w > 0.0) { sum += alb * vec3f(1.0, 0.46, 0.15) * F.blaze.w * point_at(P, N, F.blaze.xyz, 0.10, 45.0); }
  if (F.grind.w > 0.0) { sum += alb * vec3f(1.0, 0.60, 0.25) * F.grind.w * 3.0 * point_at(P, N, F.grind.xyz + vec3f(-0.6, 0.35, 1.2), 0.15, 16.0); }
  return vec4f(sum, 1.0);
}

// ─────────── air: haze, dust, steam, and the beams in them (half size, then spread over the picture) ───────────
fn grain(P: vec3f, s: f32) -> f32 { return textureSampleLevel(v_noise, lin, P * s, 0.0).r; }
fn hg(c: f32, g: f32) -> f32 { return (1.0 - g * g) / pow(1.0 + g * g - 2.0 * g * c, 1.5) * 0.25; }
@fragment fn air_f(@builtin(position) px: vec4f) -> @location(0) vec4f {
  let full = px.xy * 2.0; let z = textureLoad(t_z, vec2i(full), 0);
  let dir = normalize(world(full, F.res.xy, 1.0) - F.cam.xyz);
  var end = 430.0; if (z < 1.0) { end = min(end, distance(world(full, F.res.xy, z), F.cam.xyz)); }
  let N = 40; var T = 1.0; var S = vec3f(0.0); let j = dither(px.xy, 9.0); var t0 = 0.0;
  let cm = dot(dir, F.moon.xyz); let pm = hg(cm, 0.45) * 1.5 + 0.30; let t = F.cam.w;
  let skyc = vec3f(0.17, 0.26, 0.43) * F.moon_col.w;
  for (var i = 0; i < N; i++) {
    let u = (f32(i) + 1.0) / f32(N); let t1 = end * u * u; let dt = t1 - t0; let s = t0 + dt * j; t0 = t1;
    let P = F.cam.xyz + dir * s;
    // frost haze, thicker near the river
    var d = F.misc.w * (0.55 + 1.5 * exp(-(P.y + 95.0) / 26.0)); var alb = 1.0; var moonT = 1.0; var skyT = 1.0; var glow = vec3f(0.0); var billow = 1.0;
    let q = (P - F.dust_lo.xyz) / F.dust_sz.xyz;
    if (all(q > vec3f(0.0)) && all(q < vec3f(1.0))) {
      let v = textureSampleLevel(v_dust, lin, q, 0.0);
      moonT = v.g; skyT = v.b;
      if (v.r > 0.0005) {
        let w = P + vec3f(0.0, -t * 1.6, 0.0) - F.wind.xyz * t * 0.6;
        let n = grain(w, 0.021) * 0.60 + grain(w + 7.0, 0.063) * 0.28 + grain(w + 13.0, 0.19) * 0.12;
        let body = v.r * smoothstep(0.30 - v.r * 1.6, 0.68, n + v.r * 0.5) * 1.55;
        d += min(body, 0.085) * F.res.w; // even the thickest powder lets you see a few metres in
        // thick powder shades itself in rolls
        billow = mix(1.0, 0.25 + 1.5 * smoothstep(0.30, 0.70, grain(w + 21.0, 0.02) * 0.5 + grain(w + 5.0, 0.06) * 0.3 + grain(w + 15.0, 0.15) * 0.2), smoothstep(0.02, 0.25, v.r));
      }
    }
    let r = (P - F.steam_lo.xyz) / F.steam_sz.xyz;
    if (all(r > vec3f(0.0)) && all(r < vec3f(1.0))) {
      let v = textureSampleLevel(v_steam, lin, r, 0.0);
      if (v.r > 0.002) {
        let w = P + vec3f(0.0, -t * 1.2, 0.0);
        let n = grain(w, 0.085) * 0.55 + grain(w + 3.0, 0.27) * 0.30 + grain(w + 9.0, 0.7) * 0.15;
        let e = v.r * smoothstep(0.37, 0.70, n + v.r * 0.16) * 1.8; d += e; moonT = min(moonT, mix(1.0, v.g, sat(e * 8.0)));
        // warm light from the train below
        let back = F.train.x - P.x; let h = max(P.y - 4.0, 0.0);
        let bd = P - F.blaze.xyz; let core = exp(-dot(bd.xz, bd.xz) / 2.2 - max(bd.y, 0.0) * 0.22);
        glow = vec3f(1.0, 0.42, 0.11) * F.blaze.w * (0.030 * core + 0.10 / (dot(bd, bd) + 3.0)) + F.fire_col.rgb * F.fire.w * 0.16 * exp(-pow((back - 12.3) / 3.2, 2.0)) / (1.0 + 0.25 * h * h) + F.win.rgb * F.win.w * 0.010 * smoothstep(20.0, 26.0, back) * (1.0 - smoothstep(100.0, 112.0, back)) / (1.0 + 0.10 * h * h);
      }
    }
    if (d < 1e-6) { continue; }
    let jj = vec2f(fract(j + f32(i) * 0.618), fract(j * 7.0 + f32(i) * 0.382));
    var li = F.moon_col.rgb * F.moon.w * (pm * moonT + 0.16 * sqrt(moonT)) * moon_shadow(P, vec3f(0.0), jj) + skyc * (0.35 + 0.65 * skyT);
    li *= billow;
    let hl = lamp_at(P); if (hl.r > 0.0004) { let hc = dot(dir, normalize(F.lamp.xyz - P)); li += hl * head_shadow(P, jj) * (hg(hc, 0.55) * 1.2 + 0.12) * 0.55; }
    li += windows_at(P, vec3f(0.0), 0.55) * 1.2 + glow;
    let fq = distance(P, F.fire.xyz); if (fq < 7.0) { li += F.fire_col.rgb * F.fire.w * 0.10 / (fq * fq + 0.6) * pow(1.0 - fq / 7.0, 2.0) * fire_shadow(P, jj); }
    li += vec3f(1.0, 0.05, 0.02) * F.tail.w * 0.5 * point_at(P, vec3f(0.0), F.tail.xyz, 1.0, 8.0);
    if (F.grind.w > 0.0) { li += vec3f(1.0, 0.55, 0.2) * F.grind.w * 1.8 * point_at(P, vec3f(0.0), F.grind.xyz, 1.0, 14.0); }
    let a = exp(-d * dt); S += T * (1.0 - a) * li; T *= a; if (T < 0.004) { break; }
  }
  // what lies beyond the march sinks into haze
  return vec4f(S, T);
}
@group(1) @binding(12) var t_hdr: texture_2d<f32>;
@group(1) @binding(13) var t_air: texture_2d<f32>;
@fragment fn mix_f(@builtin(position) px: vec4f) -> @location(0) vec4f {
  let c = textureLoad(t_hdr, vec2i(px.xy), 0).rgb;
  // pick the half-size neighbours that lie at the same depth
  let z0 = distance(world(px.xy, F.res.xy, textureLoad(t_z, vec2i(px.xy), 0)), F.cam.xyz);
  let h = px.xy * 0.5 - 0.5; let b = floor(h); let f = h - b; var s = vec4f(0.0); var w = 0.0; let lim = vec2i(F.res.xy * 0.5) - 1;
  for (var y = 0; y < 2; y++) { for (var x = 0; x < 2; x++) {
    let q = clamp(vec2i(b) + vec2i(x, y), vec2i(0), lim); let fp = vec2f(q) * 2.0 + 1.0;
    let z = distance(world(fp, F.res.xy, textureLoad(t_z, vec2i(fp), 0)), F.cam.xyz);
    let k = mix(1.0 - f.x, f.x, f32(x)) * mix(1.0 - f.y, f.y, f32(y)) / (0.02 + abs(1.0 / z - 1.0 / z0) * z0) + 1e-5;
    s += textureLoad(t_air, q, 0) * k; w += k; } }
  s /= w;
  return vec4f(min(c * s.a + s.rgb, vec3f(60.0)) * F.misc.z, F.misc.z);
}
