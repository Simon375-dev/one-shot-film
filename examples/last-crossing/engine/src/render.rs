//! The renderer: one deferred pass per sub-picture, 16 sub-pictures averaged into every frame.
use crate::camera::*;
use crate::carriage::Carriage;
use crate::effects::*;
use crate::film::*;
use crate::mesh::*;
use crate::train::*;
use crate::util::*;
use crate::{driver, sim, terrain, train};
use glam::*;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use wgpu::util::DeviceExt;
use wgpu::TextureFormat as Tf;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct FrameU {
    m: [[f32; 16]; 7], // vp, ivp, vp2, moon_a, moon_b, head, fire
    v: [[f32; 4]; 21],
}
/// The simulated collapse, read frame by frame from the cache.
pub struct Cache {
    f: File,
    pub members: usize,
    ice: usize,
    icicles: u32,
    pub beam_s: Vec<u8>,
    ice_s: Vec<u8>,
    at: Vec<u64>,
}
pub struct Snap {
    pub beams: Vec<u8>,
    pub ice: Vec<u8>,
    pub puffs: Vec<Ball>,
}
impl Cache {
    pub fn open() -> Self {
        let mut f = File::open(sim::CACHE).expect("no simulation yet: run `crossing sim` first");
        let mut h = [0u8; 16];
        f.read_exact(&mut h).unwrap();
        let h: [u32; 4] = bytemuck::cast(h);
        let (members, ice, frames) = (h[0] as usize, h[1] as usize, h[2] as usize);
        let (mut beam_s, mut ice_s) = (vec![0u8; members * 16], vec![0u8; ice * 16]);
        f.read_exact(&mut beam_s).unwrap();
        f.read_exact(&mut ice_s).unwrap();
        let mut n = [0u8; 4];
        f.read_exact(&mut n).unwrap();
        let icicles = u32::from_le_bytes(n);
        let mut at = vec![];
        let mut p = f.stream_position().unwrap();
        for _ in 0..frames {
            at.push(p);
            f.seek(SeekFrom::Start(p + (members * 48 + ice * 32) as u64)).unwrap();
            if f.read_exact(&mut n).is_err() { at.pop(); break; }
            p += (members * 48 + ice * 32 + 4) as u64 + u32::from_le_bytes(n) as u64 * 20;
        }
        Cache { f, members, ice, icicles, beam_s, ice_s, at }
    }
    pub fn read(&mut self, k: usize) -> Snap {
        self.f.seek(SeekFrom::Start(self.at[k.min(self.at.len() - 1)])).unwrap();
        let (mut beams, mut ice) = (vec![0u8; self.members * 48], vec![0u8; self.ice * 32]);
        self.f.read_exact(&mut beams).unwrap();
        self.f.read_exact(&mut ice).unwrap();
        let mut n = [0u8; 4];
        self.f.read_exact(&mut n).unwrap();
        let mut puffs = vec![[0.0f32; 5]; u32::from_le_bytes(n) as usize];
        self.f.read_exact(bytemuck::cast_slice_mut(&mut puffs)).unwrap();
        Snap { beams, ice, puffs }
    }
}
struct Shape {
    v: wgpu::Buffer,
    i: wgpu::Buffer,
    n: u32,
}
struct Ranges {
    cast: u32,
    train: u32,
    man: u32,
    end: u32,
}
pub struct Renderer {
    dev: wgpu::Device,
    q: wgpu::Queue,
    frame: wgpu::Buffer,
    pass_buf: Vec<wgpu::Buffer>,
    pass_bg: Vec<wgpu::BindGroup>,
    parts: wgpu::Buffer,
    dynb: [wgpu::Buffer; 4], // beams now, beams next, ice now, ice next
    spark: wgpu::Buffer,
    bg_geo: wgpu::BindGroup,
    bg_frame: wgpu::BindGroup,
    bg_streak: wgpu::BindGroup,
    bg_light: wgpu::BindGroup,
    bg_mix: wgpu::BindGroup,
    pipes: std::collections::HashMap<&'static str, wgpu::RenderPipeline>,
    volume: wgpu::ComputePipeline,
    vol_bg: [wgpu::BindGroup; 2],
    vol_src: [wgpu::Texture; 2],
    vol_size: [wgpu::Buffer; 2],
    view: std::collections::HashMap<&'static str, wgpu::TextureView>,
    bloom: Vec<wgpu::TextureView>,
    bloom_bg: Vec<wgpu::BindGroup>,
    bg_final: wgpu::BindGroup,
    out: wgpu::Texture,
    read: wgpu::Buffer,
    world: Shape,
    ranges: Ranges,
    beam: Shape,
    icicle: Shape,
    plate: Shape,
    cache: Cache,
    pub cam: CamPath,
    car: Carriage,
    debris: crate::debris::Debris,
    snaps: Vec<(usize, Snap)>,
    loaded: usize,
}
const MAX_SPARKS: usize = 40000;
const MOON_A: u32 = 4096;
const MOON_B: u32 = 2048;
const HEAD: u32 = 2048;
const FIRE_MAP: u32 = 2048;

fn beam_shape() -> Mesh {
    // an I section, bent along eight steps
    let mut m = Mesh::new();
    let (w, f, s) = (1.0f32, 0.62f32, 0.30f32);
    let o = [vec2(-w, -1.0), vec2(w, -1.0), vec2(w, -f), vec2(s, -f), vec2(s, f), vec2(w, f), vec2(w, 1.0), vec2(-w, 1.0), vec2(-w, f), vec2(-s, f), vec2(-s, -f), vec2(-w, -f)];
    const N: usize = 8;
    for k in 0..12 {
        let (a, b) = (o[k], o[(k + 1) % 12]);
        let n = vec2(b.y - a.y, a.x - b.x).normalize();
        let mut ring = vec![];
        for i in 0..=N { let t = i as f32 / N as f32; ring.push((m.vert(vec3(a.x, a.y, t), vec3(n.x, n.y, 0.0)), m.vert(vec3(b.x, b.y, t), vec3(n.x, n.y, 0.0)))); }
        for i in 0..N { m.tri(ring[i].0, ring[i].1, ring[i + 1].1); m.tri(ring[i].0, ring[i + 1].1, ring[i + 1].0); }
    }
    for (t, s2) in [(0.0f32, -1.0f32), (1.0, 1.0)] {
        for r in [[0usize, 1, 2, 11], [8, 5, 6, 7], [10, 3, 4, 9]] {
            let k = r.map(|i| m.vert(vec3(o[i].x, o[i].y, t), vec3(0.0, 0.0, s2)));
            m.tri(k[0], k[1], k[2]);
            m.tri(k[0], k[2], k[3]);
        }
    }
    m
}
fn icicle_shape() -> Mesh {
    let mut m = Mesh::new();
    m.lathe(Vec3::ZERO, Vec3::NEG_Y, &[(-0.03, 0.0), (0.0, 1.0), (0.10, 0.80), (0.28, 0.66), (0.5, 0.42), (0.78, 0.22), (1.0, 0.02)], 8);
    m
}
fn plate_shape() -> Mesh {
    // a broken slab: ragged outline, thick in the middle
    let mut m = Mesh::new();
    let n = 9;
    let e: Vec<Vec3> = (0..n).map(|k| { let a = k as f32 / n as f32 * 6.2831853; let r = 0.75 + 0.45 * noise(vec3(k as f32 * 1.7, 2.0, 0.0)); vec3(a.cos() * r, 0.0, a.sin() * r) }).collect();
    for s in [-1.0f32, 1.0] {
        for k in 0..n {
            let (a, b, c) = (e[k] + Vec3::Y * 0.45 * s, e[(k + 1) % n] + Vec3::Y * 0.45 * s, vec3(0.1, s, 0.05));
            let nn = (b - a).cross(c - a).normalize() * if (b - a).cross(c - a).y * s < 0.0 { -1.0 } else { 1.0 };
            let q = [a, b, c].map(|p| m.vert(p, nn));
            m.tri(q[0], q[1], q[2]);
        }
    }
    for k in 0..n { let (a, b) = (e[k], e[(k + 1) % n]); m.quad(a - Vec3::Y * 0.45, a + Vec3::Y * 0.45, b + Vec3::Y * 0.45, b - Vec3::Y * 0.45); }
    m
}
impl Renderer {
    pub fn new() -> Self {
        let inst = wgpu::Instance::new(&wgpu::InstanceDescriptor { backends: wgpu::Backends::METAL, ..Default::default() });
        let ad = pollster::block_on(inst.request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, ..Default::default() })).expect("no graphics card");
        let (dev, q) = pollster::block_on(ad.request_device(&wgpu::DeviceDescriptor { label: None, required_features: wgpu::Features::empty(), required_limits: ad.limits(), memory_hints: Default::default() }, None)).unwrap();
        let cache = Cache::open();
        // ── shapes ──
        let mut m = Mesh::new();
        let cast = terrain::build(&mut m) as u32;
        let train_at = m.i.len() as u32;
        train::build(&mut m);
        let man = m.i.len() as u32;
        driver::build(&mut m);
        crate::debris::build(&mut m);
        let ranges = Ranges { cast, train: train_at, man, end: m.i.len() as u32 };
        let up = |m: &Mesh| Shape {
            v: dev.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: bytemuck::cast_slice(&m.v), usage: wgpu::BufferUsages::VERTEX }),
            i: dev.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: bytemuck::cast_slice(&m.i), usage: wgpu::BufferUsages::INDEX }),
            n: m.i.len() as u32,
        };
        let (world, beam, icicle, plate) = (up(&m), up(&beam_shape()), up(&icicle_shape()), up(&plate_shape()));
        println!("shapes: {} triangles in the world, the train and the driver", m.i.len() / 3);
        // ── buffers ──
        let buf = |size: usize, usage: wgpu::BufferUsages| dev.create_buffer(&wgpu::BufferDescriptor { label: None, size: size as u64, usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let st = wgpu::BufferUsages::STORAGE;
        let un = wgpu::BufferUsages::UNIFORM;
        let frame = buf(std::mem::size_of::<FrameU>(), un);
        let parts = buf(PARTS * 64, st);
        let dynb = [buf(cache.members * 48, st), buf(cache.members * 48, st), buf(cache.ice * 32, st), buf(cache.ice * 32, st)];
        let fixed = |d: &[u8]| dev.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: d, usage: st });
        let (beam_s, ice_s) = (fixed(&cache.beam_s), fixed(&cache.ice_s));
        let spark = buf(MAX_SPARKS * 32, st);
        let pass_buf: Vec<_> = (0..5).map(|_| buf(64, un)).collect();
        // ── pictures ──
        let tex = |w: u32, h: u32, f: Tf, extra: wgpu::TextureUsages| dev.create_texture(&wgpu::TextureDescriptor {
            label: None, size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1,
            dimension: wgpu::TextureDimension::D2, format: f, usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | extra, view_formats: &[],
        });
        let vw = |t: &wgpu::Texture| t.create_view(&Default::default());
        let none = wgpu::TextureUsages::empty();
        let mut view = std::collections::HashMap::new();
        for (n, w, h, f) in [("col", WIDTH, HEIGHT, Tf::Rgba8Unorm), ("norm", WIDTH, HEIGHT, Tf::Rgba16Float), ("depth", WIDTH, HEIGHT, Tf::Depth32Float), ("hdr", WIDTH, HEIGHT, Tf::Rgba16Float), ("air", WIDTH / 2, HEIGHT / 2, Tf::Rgba16Float), ("accum", WIDTH, HEIGHT, Tf::Rgba16Float),
            ("moon_a", MOON_A, MOON_A, Tf::Depth32Float), ("moon_b", MOON_B, MOON_B, Tf::Depth32Float), ("head", HEAD, HEAD, Tf::Depth32Float), ("fire", FIRE_MAP, FIRE_MAP, Tf::Depth32Float)] {
            view.insert(n, vw(&tex(w, h, f, none)));
        }
        let out = tex(WIDTH, HEIGHT, Tf::Rgba8Unorm, wgpu::TextureUsages::COPY_SRC);
        view.insert("out", vw(&out));
        let bloom: Vec<_> = (1..=6).map(|k| vw(&tex(WIDTH >> k, HEIGHT >> k, Tf::Rgba16Float, none))).collect();
        let vol = |n: UVec3, f: Tf, u: wgpu::TextureUsages| dev.create_texture(&wgpu::TextureDescriptor {
            label: None, size: wgpu::Extent3d { width: n.x, height: n.y, depth_or_array_layers: n.z }, mip_level_count: 1, sample_count: 1,
            dimension: wgpu::TextureDimension::D3, format: f, usage: wgpu::TextureUsages::TEXTURE_BINDING | u, view_formats: &[],
        });
        let dims = [dust_grid().n, steam_grid(0.0).n];
        let vol_src = dims.map(|n| vol(n, Tf::R16Float, wgpu::TextureUsages::COPY_DST));
        let vol_lit = dims.map(|n| vol(n, Tf::Rgba16Float, wgpu::TextureUsages::STORAGE_BINDING));
        // tiling noise for the billows
        const NN: u32 = 64;
        let grain: Vec<u8> = {
            use rayon::prelude::*;
            let raw: Vec<f32> = (0..NN * NN * NN).into_par_iter().map(|i| {
                let p = vec3((i % NN) as f32, (i / NN % NN) as f32, (i / NN / NN) as f32) / NN as f32;
                // rounded cells at three sizes: reads as billowing
                let mut s = 0.0;
                for (f, a) in [(4i32, 0.55f32), (8, 0.29), (16, 0.16)] {
                    let q = p * f as f32;
                    let c = q.floor().as_ivec3();
                    let mut best = 9.0f32;
                    for dz in -1..=1 { for dy in -1..=1 { for dx in -1..=1 {
                        let n = c + ivec3(dx, dy, dz);
                        let w = ivec3(n.x.rem_euclid(f), n.y.rem_euclid(f), n.z.rem_euclid(f));
                        let mut g = Rng::new((w.x + w.y * 64 + w.z * 4096) as u32, 70 + f as u32);
                        let o = n.as_vec3() + vec3(g.f(), g.f(), g.f());
                        best = best.min(o.distance_squared(q));
                    } } }
                    s += a * (1.0 - best.sqrt()).clamp(0.0, 1.0);
                }
                s
            }).collect();
            let (lo, hi) = raw.iter().fold((9.0f32, -9.0f32), |a, v| (a.0.min(*v), a.1.max(*v)));
            raw.iter().map(|v| ((v - lo) / (hi - lo) * 255.0) as u8).collect()
        };
        let t_noise = vol(uvec3(NN, NN, NN), Tf::R8Unorm, wgpu::TextureUsages::COPY_DST);
        q.write_texture(t_noise.as_image_copy(), &grain, wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(NN), rows_per_image: Some(NN) }, wgpu::Extent3d { width: NN, height: NN, depth_or_array_layers: NN });
        // ── layouts ──
        use wgpu::ShaderStages as Ss;
        let e_uni = |b, s| wgpu::BindGroupLayoutEntry { binding: b, visibility: s, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, count: None };
        let e_sto = |b| wgpu::BindGroupLayoutEntry { binding: b, visibility: Ss::VERTEX, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only: true }, has_dynamic_offset: false, min_binding_size: None }, count: None };
        let frag = Ss::FRAGMENT | Ss::COMPUTE;
        let e_tex = |b, d3: bool, depth: bool| wgpu::BindGroupLayoutEntry { binding: b, visibility: frag, ty: wgpu::BindingType::Texture { sample_type: if depth { wgpu::TextureSampleType::Depth } else { wgpu::TextureSampleType::Float { filterable: true } }, view_dimension: if d3 { wgpu::TextureViewDimension::D3 } else { wgpu::TextureViewDimension::D2 }, multisampled: false }, count: None };
        let e_smp = |b, c: bool| wgpu::BindGroupLayoutEntry { binding: b, visibility: frag, ty: wgpu::BindingType::Sampler(if c { wgpu::SamplerBindingType::Comparison } else { wgpu::SamplerBindingType::Filtering }), count: None };
        let lay = |e: &[wgpu::BindGroupLayoutEntry]| dev.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries: e });
        let all = Ss::VERTEX | Ss::FRAGMENT | Ss::COMPUTE;
        let l_frame = lay(&[e_uni(0, all)]);
        let l_geo = lay(&[e_uni(0, all), e_sto(1), e_sto(2), e_sto(3), e_sto(4), e_sto(5), e_sto(6), e_sto(7)]);
        let l_streak = lay(&[e_uni(0, all), e_sto(8)]);
        let l_pass = lay(&[e_uni(0, all)]);
        let l_light = lay(&[e_tex(0, false, false), e_tex(1, false, false), e_tex(2, false, true), e_tex(3, false, true), e_tex(4, false, true), e_tex(5, false, true), e_tex(6, false, true), e_smp(7, true), e_smp(8, false), e_tex(9, true, false), e_tex(10, true, false), e_tex(11, true, false)]);
        let l_mix = lay(&[e_tex(2, false, true), e_tex(12, false, false), e_tex(13, false, false)]);
        let l_post = lay(&[e_tex(0, false, false), e_smp(1, false), e_tex(2, false, false)]);
        let l_vol = lay(&[e_tex(0, true, false), e_smp(1, false), wgpu::BindGroupLayoutEntry { binding: 2, visibility: Ss::COMPUTE, ty: wgpu::BindingType::StorageTexture { access: wgpu::StorageTextureAccess::WriteOnly, format: Tf::Rgba16Float, view_dimension: wgpu::TextureViewDimension::D3 }, count: None }, e_uni(3, Ss::COMPUTE)]);
        let cmp = dev.create_sampler(&wgpu::SamplerDescriptor { compare: Some(wgpu::CompareFunction::LessEqual), mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
        let lin = dev.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
        let wrap = dev.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, address_mode_u: wgpu::AddressMode::Repeat, address_mode_v: wgpu::AddressMode::Repeat, address_mode_w: wgpu::AddressMode::Repeat, ..Default::default() });
        let group = |l: &wgpu::BindGroupLayout, r: Vec<(u32, wgpu::BindingResource)>| dev.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: l, entries: &r.into_iter().map(|(b, r)| wgpu::BindGroupEntry { binding: b, resource: r }).collect::<Vec<_>>() });
        let tv = wgpu::BindingResource::TextureView;
        let sm = wgpu::BindingResource::Sampler;
        let bg_frame = group(&l_frame, vec![(0, frame.as_entire_binding())]);
        let bg_geo = group(&l_geo, vec![(0, frame.as_entire_binding()), (1, parts.as_entire_binding()), (2, dynb[0].as_entire_binding()), (3, dynb[1].as_entire_binding()), (4, beam_s.as_entire_binding()), (5, dynb[2].as_entire_binding()), (6, dynb[3].as_entire_binding()), (7, ice_s.as_entire_binding())]);
        let bg_streak = group(&l_streak, vec![(0, frame.as_entire_binding()), (8, spark.as_entire_binding())]);
        let pass_bg: Vec<_> = pass_buf.iter().map(|b| group(&l_pass, vec![(0, b.as_entire_binding())])).collect();
        let lit_v = [vw(&vol_lit[0]), vw(&vol_lit[1])];
        let nv = vw(&t_noise);
        let bg_light = group(&l_light, vec![(0, tv(&view["col"])), (1, tv(&view["norm"])), (2, tv(&view["depth"])), (3, tv(&view["moon_a"])), (4, tv(&view["moon_b"])), (5, tv(&view["head"])), (6, tv(&view["fire"])), (7, sm(&cmp)), (8, sm(&wrap)), (9, tv(&lit_v[0])), (10, tv(&lit_v[1])), (11, tv(&nv))]);
        let bg_mix = group(&l_mix, vec![(2, tv(&view["depth"])), (12, tv(&view["hdr"])), (13, tv(&view["air"]))]);
        // bloom: accum -> b0 -> ... -> b5 -> back up
        let mut bloom_bg = vec![];
        for k in 0..6 { let s = if k == 0 { &view["accum"] } else { &bloom[k - 1] }; bloom_bg.push(group(&l_post, vec![(0, tv(s)), (1, sm(&lin)), (2, tv(&view["hdr"]))])); }
        for k in 0..5 { bloom_bg.push(group(&l_post, vec![(0, tv(&bloom[5 - k])), (1, sm(&lin)), (2, tv(&view["hdr"]))])); }
        let bg_final = group(&l_post, vec![(0, tv(&view["accum"])), (1, sm(&lin)), (2, tv(&bloom[0]))]);
        let vol_size = [buf(16, un), buf(16, un)];
        let sv = [vw(&vol_src[0]), vw(&vol_src[1])];
        let vol_bg = [0, 1].map(|k| group(&l_vol, vec![(0, tv(&sv[k])), (1, sm(&lin)), (2, tv(&lit_v[k])), (3, vol_size[k].as_entire_binding())]));
        // ── programs ──
        let common = include_str!("../shaders/common.wgsl");
        let sh = |s: &str| dev.create_shader_module(wgpu::ShaderModuleDescriptor { label: None, source: wgpu::ShaderSource::Wgsl(format!("{common}\n{s}").into()) });
        let (s_geo, s_light, s_streak, s_post, s_vol) = (sh(include_str!("../shaders/geometry.wgsl")), sh(include_str!("../shaders/light.wgsl")), sh(include_str!("../shaders/streaks.wgsl")), sh(include_str!("../shaders/post.wgsl")), sh(include_str!("../shaders/volume.wgsl")));
        let pl = |l: &[&wgpu::BindGroupLayout]| dev.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: l, push_constant_ranges: &[] });
        let vb = [wgpu::VertexBufferLayout { array_stride: 32, step_mode: wgpu::VertexStepMode::Vertex, attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Uint32, 3 => Uint32] }];
        let add = Some(wgpu::BlendState { color: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add }, alpha: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add } });
        let mut pipes = std::collections::HashMap::new();
        let mut mk = |name: &'static str, l: &wgpu::PipelineLayout, md: &wgpu::ShaderModule, vs: &str, verts: bool, fs: Option<(&str, &[Tf])>, blend: bool, depth: u8| {
            let t: Vec<_> = fs.map(|f| f.1.iter().map(|t| Some(wgpu::ColorTargetState { format: *t, blend: if blend { add } else { None }, write_mask: wgpu::ColorWrites::ALL })).collect()).unwrap_or_default();
            pipes.insert(name, dev.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(name), layout: Some(l),
                vertex: wgpu::VertexState { module: md, entry_point: Some(vs), compilation_options: Default::default(), buffers: if verts { &vb } else { &[] } },
                fragment: fs.map(|f| wgpu::FragmentState { module: md, entry_point: Some(f.0), compilation_options: Default::default(), targets: &t }),
                primitive: Default::default(), multisample: Default::default(), multiview: None, cache: None,
                depth_stencil: if depth > 0 { Some(wgpu::DepthStencilState { format: Tf::Depth32Float, depth_write_enabled: depth == 1, depth_compare: wgpu::CompareFunction::LessEqual, stencil: Default::default(), bias: Default::default() }) } else { None },
            }));
        };
        let p_geo = pl(&[&l_geo, &l_pass]);
        let gb: &[Tf] = &[Tf::Rgba8Unorm, Tf::Rgba16Float];
        for (n, ns, vs) in [("mesh", "mesh_s", "mesh_v"), ("beam", "beam_s", "beam_v"), ("ice", "ice_s", "ice_v")] {
            mk(n, &p_geo, &s_geo, vs, true, Some(("paint_f", gb)), false, 1);
            mk(ns, &p_geo, &s_geo, vs, true, None, false, 1);
        }
        let h: &[Tf] = &[Tf::Rgba16Float];
        let p_light = pl(&[&l_frame, &l_light]);
        mk("light", &p_light, &s_light, "full", false, Some(("light_f", h)), false, 0);
        mk("air", &p_light, &s_light, "full", false, Some(("air_f", h)), false, 0);
        mk("mix", &pl(&[&l_frame, &l_mix]), &s_light, "full", false, Some(("mix_f", h)), true, 0);
        let p_st = pl(&[&l_streak]);
        mk("flake", &p_st, &s_streak, "flake_v", false, Some(("streak_f", h)), true, 2);
        mk("spark", &p_st, &s_streak, "spark_v", false, Some(("streak_f", h)), true, 2);
        let p_post = pl(&[&l_frame, &l_post]);
        mk("down", &p_post, &s_post, "full", false, Some(("down_f", h)), false, 0);
        mk("up", &p_post, &s_post, "full", false, Some(("up_f", h)), true, 0);
        mk("final", &p_post, &s_post, "full", false, Some(("final_f", &[Tf::Rgba8Unorm])), false, 0);
        let volume = dev.create_compute_pipeline(&wgpu::ComputePipelineDescriptor { label: None, layout: Some(&pl(&[&l_frame, &l_vol])), module: &s_vol, entry_point: Some("main"), compilation_options: Default::default(), cache: None });
        let read = dev.create_buffer(&wgpu::BufferDescriptor { label: None, size: (WIDTH * HEIGHT * 4) as u64, usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        Renderer { dev, q, frame, pass_buf, pass_bg, parts, dynb, spark, bg_geo, bg_frame, bg_streak, bg_light, bg_mix, pipes, volume, vol_bg, vol_src, vol_size, view, bloom, bloom_bg, bg_final, out, read, world, ranges, beam, icicle, plate, cache, cam: CamPath::new(), car: Carriage::new(), debris: crate::debris::Debris::new(&CamPath::new()), snaps: vec![], loaded: usize::MAX }
    }
    fn snap(&mut self, k: usize) -> usize {
        if let Some(i) = self.snaps.iter().position(|s| s.0 == k) { return i; }
        let s = self.cache.read(k);
        self.snaps.push((k, s));
        if self.snaps.len() > 2 { self.snaps.remove(0); }
        self.snaps.iter().position(|s| s.0 == k).unwrap()
    }
    /// Renders one frame; `subs` sub-pictures. Returns RGBA bytes.
    pub fn frame(&mut self, f: usize, subs: u32) -> Vec<u8> {
        let t0 = f as f32 / FPS;
        // air, once per frame
        let open = table(&SHUTTER, t0);
        let tm = world(t0 + 0.5 * open / FPS);
        let clear = DUST_LEFT.powf(smooth(DUST_CLEAR.0, DUST_CLEAR.1, t0));
        let (dg, sg) = (dust_grid(), steam_grid(tm));
        let a = self.snap((tm * FPS * SNAPS as f32).round() as usize);
        let dust = pour(&dg, &self.snaps[a].1.puffs, 0.22 * clear);
        let steam = pour(&sg, &steam(tm), 1.0);
        for (k, (g, d)) in [(&dg, &dust), (&sg, &steam)].into_iter().enumerate() {
            self.q.write_texture(self.vol_src[k].as_image_copy(), bytemuck::cast_slice(d), wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(g.n.x * 2), rows_per_image: Some(g.n.y) }, wgpu::Extent3d { width: g.n.x, height: g.n.y, depth_or_array_layers: g.n.z });
            let s = [g.size.x, g.size.y, g.size.z, if k == 0 { DUST_DENSITY } else { 1.0 }];
            self.q.write_buffer(&self.vol_size[k], 0, bytemuck::cast_slice(&s));
        }
        let dt = open / FPS / subs as f32;
        for s in 0..subs {
            let t = t0 + (s as f32 + 0.5) * dt;
            self.sub(f, s, subs, t, dt, &dg, &sg);
        }
        self.finish()
    }
    /// Puts the simulated moment at world time w on the graphics card; returns how far between two written moments it lies.
    fn load(&mut self, w: f32) -> f32 {
        let x = (w * FPS * SNAPS as f32).max(0.0);
        let k = x as usize;
        if self.loaded != k {
            for (j, n) in [k, k + 1].into_iter().enumerate() {
                let i = self.snap(n);
                self.q.write_buffer(&self.dynb[j], 0, &self.snaps[i].1.beams);
                self.q.write_buffer(&self.dynb[2 + j], 0, &self.snaps[i].1.ice);
            }
            self.loaded = k;
        }
        x - k as f32
    }
    /// One sub-picture. `t` is screen time (camera), `w` the world's clock (everything else).
    fn sub(&mut self, f: usize, s: u32, subs: u32, t: f32, dt: f32, dg: &Grid, sg: &Grid) {
        let cam = self.cam.at(t);
        let cam2 = self.cam.at(t + dt);
        let w = world(t);
        let dw = world(t + dt) - w;
        let between = self.load(w);
        let jit = |i: u32, b: u32| { let (mut r, mut k, mut f) = (0.0f32, i, 1.0 / b as f32); while k > 0 { r += f * (k % b) as f32; k /= b; f /= b as f32; } r - 0.5 };
        let (jx, jy) = (jit(s + 1, 2), jit(s + 1, 3));
        let near = 0.12;
        let proj = |c: &CamState| {
            let mut p = Mat4::perspective_rh(c.fov_y(), WIDTH as f32 / HEIGHT as f32, near, 6000.0);
            p.z_axis.x += jx * 2.0 / WIDTH as f32;
            p.z_axis.y += jy * 2.0 / HEIGHT as f32;
            p * c.view()
        };
        let (vp, vp2) = (proj(&cam), proj(&cam2));
        // the moon and its two shadow cameras
        let (el, az) = (MOON_ELEVATION.to_radians(), MOON_AZIMUTH.to_radians());
        let moon = vec3(-el.cos() * az.cos(), el.sin(), el.cos() * az.sin());
        let ortho = |c: Vec3, hw: f32, hh: f32, depth: f32| Mat4::orthographic_rh(-hw, hw, -hh, hh, 0.0, depth * 2.0) * Mat4::look_at_rh(c + moon * depth, c, Vec3::Y);
        let moon_a = ortho(vec3(12.0, -42.0, 0.0), 62.0, 98.0, 320.0);
        let tight = smooth(13.9, 14.3, t) * (1.0 - smooth(16.9, 17.3, t));
        let r = lerp(15.0, 2.2, tight);
        let c = cam.pos + cam.fwd * lerp(11.0, 1.6, tight);
        let moon_b = ortho(c, r, r, 60.0);
        // the train
        let mut parts = [Mat4::IDENTITY; PARTS];
        let last = self.car.at(w);
        train::pose(w, last, &mut parts);
        driver::pose(w, parts[P_ENGINE as usize], &mut parts);
        terrain::pose_bank(w, &mut parts);
        self.debris.pose(w, &mut parts);
        let e = parts[P_ENGINE as usize];
        let lamp = e.transform_point3(LAMP + vec3(0.12, 0.0, 0.0));
        let ld = vec3(1.0, -LAMP_DOWN.to_radians().tan(), 0.0).normalize();
        let head = Mat4::perspective_rh(1.0, 1.0, 0.25, 260.0) * Mat4::look_to_rh(lamp, ld, Vec3::Y);
        let fire = e.transform_point3(FIRE);
        let fire_m = Mat4::perspective_rh(2.35, 1.0, 0.06, 10.0) * Mat4::look_to_rh(fire, vec3(-1.0, 0.36, 0.42).normalize(), Vec3::Y);
        let flick = 0.86 + 0.30 * noise(vec3(w * 9.0, 0.0, 0.0)) * noise(vec3(w * 23.0, 5.0, 0.0)) + 0.10 * noise(vec3(w * 3.0, 9.0, 0.0));
        let fire_p = FIRE_POWER * flick * (1.0 + FIRE_SURGE * throttle(w) * 0.6 + FLARE_FIRE * flare(w) * (0.7 + 0.6 * noise(vec3(w * 17.0, 2.0, 0.0))));
        let blaze = e.transform_point3(CHIMNEY + vec3(-0.6, 1.5, 0.0));
        let blaze_p = FLARE_POWER * flare(w) * (0.65 + 0.7 * noise(vec3(w * 15.0, 6.0, 0.0)));
        let grind = [last[5], last[4], 0.8, last[3].min(1.4) * grip_of(w)];
        // firelight thrown back off the cab side: only while he looks at us
        let kick = e.transform_point3(vec3(-11.90, 2.95, 1.42));
        let kick_p = FIRE_KICK * flick * smooth(LOOK_BACK.0, LOOK_BACK.1, w) * (1.0 - smooth(LOOK_AHEAD.0, LOOK_AHEAD.1, w));
        let u = FrameU {
            m: [vp, vp.inverse(), vp2, moon_a, moon_b, head, fire_m].map(|m| m.to_cols_array()),
            v: [
                [cam.pos.x, cam.pos.y, cam.pos.z, w],
                [moon.x, moon.y, moon.z, MOON_POWER],
                [MOON_COLOR[0], MOON_COLOR[1], MOON_COLOR[2], AMBIENT],
                [lamp.x, lamp.y, lamp.z, LAMP_POWER],
                [ld.x, ld.y, ld.z, self.car.lamps(w)],
                [LAMP_COLOR[0], LAMP_COLOR[1], LAMP_COLOR[2], 0.0],
                [fire.x, fire.y, fire.z, fire_p],
                [FIRE_COLOR[0], FIRE_COLOR[1], FIRE_COLOR[2], 0.0],
                [WINDOW_COLOR[0], WINDOW_COLOR[1], WINDOW_COLOR[2], WINDOW_POWER],
                [train_x(w), last[0], last[1], table(&EXPOSURE, t)],
                grind,
                [train_x(w) - 106.25 - table(&SLACK, w), 1.62 + last[1], 1.12, 2.4],
                [(f as u32 * 0 + s) as f32 + (f % 64) as f32 * 0.37, between, 1.0 / subs as f32, HAZE],
                [dg.lo.x, dg.lo.y, dg.lo.z, 0.0],
                [dg.size.x, dg.size.y, dg.size.z, 0.0],
                [sg.lo.x, sg.lo.y, sg.lo.z, 0.0],
                [sg.size.x, sg.size.y, sg.size.z, 0.0],
                [WIDTH as f32, HEIGHT as f32, dw, DUST_DENSITY],
                [WIND[0], WIND[1], WIND[2], SNOW_FALL],
                [kick.x, kick.y, kick.z, kick_p],
                [blaze.x, blaze.y, blaze.z, blaze_p],
            ],
        };
        self.q.write_buffer(&self.frame, 0, bytemuck::bytes_of(&u));
        for (b, m) in self.pass_buf.iter().zip([vp, moon_a, moon_b, head, fire_m]) { self.q.write_buffer(b, 0, bytemuck::bytes_of(&m.to_cols_array())); }
        self.q.write_buffer(&self.parts, 0, bytemuck::cast_slice(&parts.map(|m| m.to_cols_array())));
        let mut sp = vec![];
        sparks(w, dw, &self.car, &mut sp);
        sp.truncate(MAX_SPARKS * 2);
        if !sp.is_empty() { self.q.write_buffer(&self.spark, 0, bytemuck::cast_slice(&sp)); }

        let mut enc = self.dev.create_command_encoder(&Default::default());
        if s == 0 {
            let mut p = enc.begin_compute_pass(&Default::default());
            p.set_pipeline(&self.volume);
            p.set_bind_group(0, &self.bg_frame, &[]);
            for (k, n) in [dg.n, sg.n].into_iter().enumerate() {
                p.set_bind_group(1, &self.vol_bg[k], &[]);
                p.dispatch_workgroups(n.x.div_ceil(4), n.y.div_ceil(4), n.z.div_ceil(4));
            }
        }
        let depth = |v, load: bool| Some(wgpu::RenderPassDepthStencilAttachment { view: v, depth_ops: if load { None } else { Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }) }, stencil_ops: None });
        // the big moon map moves so little within a frame that every fourth sub-picture is enough
        let in_cab = t > 13.2 && t < 17.6;
        for (k, name) in ["", "moon_a", "moon_b", "head", "fire"].into_iter().enumerate().skip(1) {
            if k == 1 && s % 4 != 0 { continue; }
            if k == 4 && !in_cab && s % 4 != 0 { continue; }
            if k == 3 && s % 2 != 0 { continue; }
            let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: None, color_attachments: &[], depth_stencil_attachment: depth(&self.view[name], false), timestamp_writes: None, occlusion_query_set: None });
            self.solid(&mut p, k, true);
        }
        let ca = |v, clear: bool| Some(wgpu::RenderPassColorAttachment { view: v, resolve_target: None, ops: wgpu::Operations { load: if clear { wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT) } else { wgpu::LoadOp::Load }, store: wgpu::StoreOp::Store } });
        {
            let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: None, color_attachments: &[ca(&self.view["col"], true), ca(&self.view["norm"], true)], depth_stencil_attachment: depth(&self.view["depth"], false), timestamp_writes: None, occlusion_query_set: None });
            self.solid(&mut p, 0, false);
        }
        for (pipe, target, bg) in [("light", "hdr", &self.bg_light), ("air", "air", &self.bg_light), ("mix", "accum", &self.bg_mix)] {
            let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: None, color_attachments: &[ca(&self.view[target], target != "accum" || s == 0)], depth_stencil_attachment: None, timestamp_writes: None, occlusion_query_set: None });
            p.set_pipeline(&self.pipes[pipe]);
            p.set_bind_group(0, &self.bg_frame, &[]);
            p.set_bind_group(1, bg, &[]);
            p.draw(0..3, 0..1);
        }
        {
            let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: None, color_attachments: &[ca(&self.view["accum"], false)], depth_stencil_attachment: depth(&self.view["depth"], true), timestamp_writes: None, occlusion_query_set: None });
            p.set_bind_group(0, &self.bg_streak, &[]);
            p.set_pipeline(&self.pipes["flake"]);
            p.draw(0..6, 0..SNOW_FLAKES);
            p.set_pipeline(&self.pipes["spark"]);
            p.draw(0..6, 0..sp.len() as u32 / 2);
        }
        self.q.submit([enc.finish()]);
    }
    fn solid(&self, p: &mut wgpu::RenderPass, k: usize, shadow: bool) {
        p.set_bind_group(0, &self.bg_geo, &[]);
        p.set_bind_group(1, &self.pass_bg[k], &[]);
        let name = |a: &'static str, b: &'static str| if shadow { b } else { a };
        let r = &self.ranges;
        p.set_pipeline(&self.pipes[name("mesh", "mesh_s")]);
        p.set_vertex_buffer(0, self.world.v.slice(..));
        p.set_index_buffer(self.world.i.slice(..), wgpu::IndexFormat::Uint32);
        match k {
            0 | 3 => p.draw_indexed(0..r.end, 0, 0..1),
            4 => p.draw_indexed(r.train..r.end, 0, 0..1),
            _ => p.draw_indexed(r.cast..r.end, 0, 0..1),
        }
        let _ = r.man;
        if k == 4 { return; }
        for (pipe, sh, i) in [("beam", &self.beam, 0..self.cache.members as u32), ("ice", &self.icicle, 0..self.cache.icicles), ("ice", &self.plate, self.cache.icicles..self.cache.ice as u32)] {
            p.set_pipeline(&self.pipes[match (pipe, shadow) { ("beam", false) => "beam", ("beam", true) => "beam_s", (_, false) => "ice", _ => "ice_s" }]);
            p.set_vertex_buffer(0, sh.v.slice(..));
            p.set_index_buffer(sh.i.slice(..), wgpu::IndexFormat::Uint32);
            p.draw_indexed(0..sh.n, 0, i);
        }
    }
    fn finish(&mut self) -> Vec<u8> {
        let mut enc = self.dev.create_command_encoder(&Default::default());
        let mut go = |pipe: &str, to: &wgpu::TextureView, bg: &wgpu::BindGroup, clear: bool| {
            let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: None, color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: to, resolve_target: None, ops: wgpu::Operations { load: if clear { wgpu::LoadOp::Clear(wgpu::Color::BLACK) } else { wgpu::LoadOp::Load }, store: wgpu::StoreOp::Store } })], depth_stencil_attachment: None, timestamp_writes: None, occlusion_query_set: None });
            p.set_pipeline(&self.pipes[pipe]);
            p.set_bind_group(0, &self.bg_frame, &[]);
            p.set_bind_group(1, bg, &[]);
            p.draw(0..3, 0..1);
        };
        for k in 0..6 { go("down", &self.bloom[k], &self.bloom_bg[k], true); }
        for k in 0..5 { go("up", &self.bloom[4 - k], &self.bloom_bg[6 + k], false); }
        go("final", &self.view["out"], &self.bg_final, true);
        enc.copy_texture_to_buffer(self.out.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &self.read, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(WIDTH * 4), rows_per_image: Some(HEIGHT) } }, wgpu::Extent3d { width: WIDTH, height: HEIGHT, depth_or_array_layers: 1 });
        self.q.submit([enc.finish()]);
        let sl = self.read.slice(..);
        sl.map_async(wgpu::MapMode::Read, |r| r.unwrap());
        self.dev.poll(wgpu::Maintain::Wait);
        let v = sl.get_mapped_range().to_vec();
        self.read.unmap();
        v
    }
}
