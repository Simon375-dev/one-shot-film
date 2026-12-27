// Snowflakes and sparks: each one a short streak from where it is to where it will be when this sub-picture ends.
struct S { @builtin(position) clip: vec4f, @location(0) uv: vec2f, @location(1) col: vec3f };
@group(0) @binding(8) var<storage, read> sparks: array<vec4f>; // two per spark: start + heat, end + width
fn streak(i: u32, a: vec3f, b: vec3f, width: f32, col: vec3f, least: f32) -> S {
  var o: S; let A = F.vp * vec4f(a, 1.0); let B = F.vp2 * vec4f(b, 1.0);
  if (A.w < 0.12 || B.w < 0.12) { o.clip = vec4f(2.0, 2.0, 2.0, 1.0); return o; }
  let r = F.res.xy * 0.5; let pa = A.xy / A.w * r; let pb = B.xy / B.w * r; var d = pb - pa; let l = length(d);
  d = select(vec2f(1.0, 0.0), d / max(l, 1e-4), l > 0.01); let n = vec2f(-d.y, d.x);
  let focal = r.y * length(vec3f(F.vp[0].y, F.vp[1].y, F.vp[2].y));
  let real = width * focal / A.w; let w = clamp(real, least, 26.0); let dim = min(real / w, 1.0); let big = 1.0 / (1.0 + pow(real / 9.0, 2.0));
  let e = array<vec2f, 6>(vec2f(0,-1), vec2f(1,-1), vec2f(1,1), vec2f(0,-1), vec2f(1,1), vec2f(0,1))[i];
  let s = select(pa - d * w, pb + d * w, e.x > 0.5) + n * e.y * w; let c = select(A, B, e.x > 0.5);
  o.clip = vec4f(s / r * c.w, c.z, c.w); o.uv = vec2f(mix(-w, l + w, e.x), e.y * w) / w; o.col = col * dim * dim * big; if (l / w > 0.0) { o.uv.x = o.uv.x; }
  o.col *= 1.0; o.uv = vec2f(select(max(-e.x, -1.0), o.uv.x, true), e.y);
  return o;
}
@vertex fn flake_v(@builtin(vertex_index) vi: u32, @builtin(instance_index) i: u32) -> S {
  let h = vec3f(hash1(i * 3u + 1u), hash1(i * 3u + 2u), hash1(i * 3u + 3u)); let k = hash1(i + 900001u);
  let L = select(56.0, 15.0, i % 3u == 0u); let t = F.cam.w;
  let v = F.wind.xyz + vec3f(sin(t * 1.1 + k * 40.0) * 0.5, -F.wind.w * (0.7 + 0.6 * k), cos(t * 0.9 + k * 70.0) * 0.5);
  let base = h * L + vec3f(F.wind.x, -F.wind.w * (0.7 + 0.6 * k), F.wind.z) * t;
  let p = F.cam.xyz + (fract((base - F.cam.xyz) / L) - 0.5) * L;
  var o: S; o.clip = vec4f(2.0, 2.0, 2.0, 1.0);
  let back = F.train.x - p.x;
  if (abs(p.z) < 1.65 && p.y > 0.3 && p.y < 4.25 && back > 0.0 && back < 106.0) { return o; } // none inside the train
  if (p.x > 215.0 || distance(p, F.cam.xyz) < 1.4) { return o; }
  let up = vec3f(0.0, 1.0, 0.0); let c = dot(normalize(p - F.cam.xyz), F.moon.xyz);
  let e = F.moon_col.rgb * F.moon.w * (0.20 + 0.55 * pow(sat(c), 6.0)) + vec3f(0.10, 0.13, 0.19) + lamp_at(p) * vec3f(0.9, 1.0, 1.25) * 0.38 + windows_at(p, up, 0.6) * 1.1
    + F.fire_col.rgb * F.fire.w * 0.5 * point_at(p, up, F.fire.xyz + vec3f(-0.6, 0.6, 1.3), 1.0, 4.0) + vec3f(1.0, 0.06, 0.03) * F.tail.w * 0.6 * point_at(p, up, F.tail.xyz, 1.0, 7.0)
    + vec3f(1.0, 0.6, 0.25) * F.grind.w * 5.0 * point_at(p, up, F.grind.xyz, 1.0, 14.0);
  let edge = smoothstep(0.5, 0.40, max(max(abs(p.x - F.cam.x), abs(p.y - F.cam.y)), abs(p.z - F.cam.z)) / L);
  return streak(vi, p, p + v * F.res.z, 0.0042 + 0.0050 * k, e * edge, 0.75);
}
@vertex fn spark_v(@builtin(vertex_index) vi: u32, @builtin(instance_index) i: u32) -> S {
  let a = sparks[i * 2u]; let b = sparks[i * 2u + 1u];
  let c = mix(vec3f(1.0, 0.22, 0.04), vec3f(1.0, 0.72, 0.34), sat(a.w)) * (a.w * a.w * 26.0);
  return streak(vi, a.xyz, b.xyz, b.w, c, 0.7);
}
@fragment fn streak_f(s: S) -> @location(0) vec4f {
  let a = sat(1.0 - s.uv.y * s.uv.y); let ends = sat(min(s.uv.x + 1.0, 1.0)); return vec4f(s.col * a * a * ends * F.misc.z, 0.0);
}
