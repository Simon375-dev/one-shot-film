// How much moonlight and sky light gets through the dust and the steam to every cell.
@group(1) @binding(0) var src: texture_3d<f32>;
@group(1) @binding(1) var lin: sampler;
@group(1) @binding(2) var dst: texture_storage_3d<rgba16float, write>;
@group(1) @binding(3) var<uniform> size: vec4f; // metres, thickness
@compute @workgroup_size(4, 4, 4) fn main(@builtin(global_invocation_id) id: vec3u) {
  let n = textureDimensions(dst); if (any(id >= n)) { return; }
  let uv = (vec3f(id) + 0.5) / vec3f(n); let d = textureSampleLevel(src, lin, uv, 0.0).r;
  let step_m = size.y / 26.0; var m = 0.0; var s = 0.0;
  for (var i = 1; i <= 22; i++) { let k = step_m * (f32(i) - 0.5); let w = step_m;
    m += w * textureSampleLevel(src, lin, uv + F.moon.xyz * k / size.xyz, 0.0).r;
    if (i <= 12) { s += w * textureSampleLevel(src, lin, uv + vec3f(0.0, k, 0.0) / size.xyz, 0.0).r; } }
  // light that has bounced from flake to flake reaches much deeper than the straight ray does
  let a = m * 0.62 * size.w; let b = s * 0.45 * size.w;
  textureStore(dst, id, vec4f(d, 0.72 * exp(-a) + 0.28 / (1.0 + a * 0.012), 0.6 * exp(-b) + 0.4 / (1.0 + b * 0.010), 1.0));
}
