// After the sub-pictures are averaged: bloom, exposure, film curve.
@group(1) @binding(0) var src: texture_2d<f32>;
@group(1) @binding(1) var lin: sampler;
@group(1) @binding(2) var glow: texture_2d<f32>;
struct Q { @builtin(position) p: vec4f, @location(0) uv: vec2f };
@vertex fn full(@builtin(vertex_index) i: u32) -> Q {
  let u = vec2f(f32(i & 1u) * 2.0, f32(i >> 1u) * 2.0); return Q(vec4f(u.x * 2.0 - 1.0, 1.0 - u.y * 2.0, 0.0, 1.0), u);
}
@fragment fn down_f(q: Q) -> @location(0) vec4f {
  let px = 1.0 / vec2f(textureDimensions(src)); var s = textureSampleLevel(src, lin, q.uv, 0.0).rgb * 4.0;
  for (var y = -1; y <= 1; y += 2) { for (var x = -1; x <= 1; x += 2) { s += textureSampleLevel(src, lin, q.uv + vec2f(f32(x), f32(y)) * px, 0.0).rgb; } }
  return vec4f(s / 8.0, 1.0);
}
@fragment fn up_f(q: Q) -> @location(0) vec4f {
  let px = 1.0 / vec2f(textureDimensions(src)); var s = vec3f(0.0);
  for (var y = -1; y <= 1; y++) { for (var x = -1; x <= 1; x++) { let w = f32((2 - abs(x)) * (2 - abs(y))) / 16.0; s += w * textureSampleLevel(src, lin, q.uv + vec2f(f32(x), f32(y)) * px, 0.0).rgb; } }
  return vec4f(s, 1.0);
}
fn curve(x: vec3f) -> vec3f { let a = x * (2.51 * x + 0.03); let b = x * (2.43 * x + 0.59) + 0.14; return clamp(a / b, vec3f(0.0), vec3f(1.0)); }
@fragment fn final_f(q: Q) -> @location(0) vec4f {
  var c = textureSampleLevel(src, lin, q.uv, 0.0).rgb; let g = textureSampleLevel(glow, lin, q.uv, 0.0).rgb;
  c = mix(c, g, 0.085) * F.train.w;
  let v = q.uv - 0.5; c *= 1.0 - 0.45 * dot(v, v);
  // bright lights go toward white instead of clipping to a flat colour
  let l = max(c.r, max(c.g, c.b)); c = mix(c, vec3f(l), smoothstep(1.5, 14.0, l) * 0.55);
  c = curve(c * 0.98); c = pow(c, vec3f(1.14)); // a little more contrast, for a small screen
  let s = select(1.055 * pow(c, vec3f(1.0 / 2.4)) - 0.055, c * 12.92, c < vec3f(0.0031308));
  let n = hashv(vec3i(vec2i(q.p.xy), i32(F.cam.w * 24.0))) + hashv(vec3i(vec2i(q.p.xy), 7000 + i32(F.cam.w * 24.0))) - 1.0;
  return vec4f(s + n / 255.0, 1.0);
}
