//! The gorge: two rock walls with ledges, the plateau on both sides, the frozen river, pines, the tunnel.
use crate::film::*;
use crate::mesh::*;
use crate::train::P_BANK;
use crate::util::*;
use glam::*;

const ROCK: [f32; 3] = [0.20, 0.205, 0.22];

/// How far the rock reaches into the gorge at height y (0 at the lip).
fn inward(side: f32, y: f32, z: f32) -> f32 {
    let d = (-y).max(0.0);
    let s = side * 40.0;
    // two sets of ledges at different spacings, tilted and broken along the wall
    let steps = |q: f32, w: f32| q.floor() + smooth(1.0 - w, 1.0, q.fract()) - q;
    // the wall is split into blocks; every block has slipped a little up or down against its neighbour
    let slip = |w: f32, k: f32| {
        let u = z / w + (noise(vec3(d / 23.0, s + k, z / 30.0)) - 0.5) * 1.6;
        let (c, f) = (u.floor(), smooth(0.80, 1.0, u.fract()));
        lerp(noise(vec3(c * 7.31, k, s)), noise(vec3((c + 1.0) * 7.31, k, s)), f)
    };
    let q1 = d / 19.0 + slip(17.0, 3.0) * 1.9 + z * 0.004;
    let q2 = d / 6.7 + slip(8.0, 11.0) * 2.4 - z * 0.006;
    let there = |k: f32, a: f32, b: f32| smooth(a, b, fbm(vec3(z / 19.0, d / 14.0, s + k), 3));
    let ledge = steps(q1, 0.10) * 5.0 * there(21.0, 0.40, 0.58) + steps(q2, 0.16) * 2.1 * there(47.0, 0.47, 0.62);
    let crack = (1.0 - (noise(vec3(z / 6.5, y / 38.0, s)) * 2.0 - 1.0).abs()).powi(3) + 0.8 * (1.0 - (noise(vec3(z / 2.6, y / 17.0, s + 60.0)) * 2.0 - 1.0).abs()).powi(4);
    let rough = (fbm(vec3(z / 9.0, y / 7.0, s + 3.0), 4) - 0.5) * 5.0 - crack * 2.6;
    let gully = (1.0 - (noise(vec3(z / 24.0 + 0.35 * noise(vec3(y / 30.0, 9.0, s)), y / 300.0, s + 80.0)) * 2.0 - 1.0).abs()).powi(5) * 10.0;
    let big = -gully * smooth(8.0, 16.0, z.abs()) * smooth(0.0, 12.0, d) + (fbm(vec3(z / 60.0, y / 80.0, s + 9.0), 2) - 0.5) * 22.0 * smooth(12.0, 60.0, z.abs());
    let near = smooth(4.0, 11.0, z.abs()).max(smooth(5.0, 14.0, d)); // clean rock where the bridge lands
    let top = smooth(0.0, 5.0, d);
    0.10 * d + 5.0 * smooth(74.0, 95.0, d) * (0.4 + noise(vec3(z / 7.0, 2.0, s))) + (ledge * top + rough * top.max(0.25) + big) * near
}
pub fn plateau(side: f32, x: f32, z: f32) -> f32 {
    let away = smooth(8.0, 46.0, z.abs());
    let lip = smooth(178.0, 200.0, x.abs());
    let hills = fbm(vec3(x / 38.0, side * 7.0, z / 38.0), 4) * 9.0 * away * lip;
    let drift = (fbm(vec3(x / 6.0, side, z / 6.0), 3) - 0.5) * 0.9 * smooth(3.4, 7.0, z.abs());
    -0.34 + hills + drift + smooth(90.0, 260.0, z.abs()) * 14.0 * lip
}
fn wall(m: &mut Mesh, side: f32) {
    m.paint(ROCK, Mat::Ground);
    let nz = 560;
    let zs = move |i: usize| {
        let u = i as f32 / (nz - 1) as f32 * 2.0 - 1.0;
        u.signum() * (u.abs() * 70.0 + u.abs().powi(7) * 3930.0)
    };
    let (na, nb) = (90usize, 230usize);
    // `old`: the rock face as it stands until the bank breaks away; otherwise what is left after that
    let shape = |z: f32, j: usize, old: bool| -> Vec3 {
        // the break is wider than the bridge, ragged at both ends
        let cut = |y: f32| { let q = z + 5.0 * (noise(vec3(3.0, z.signum() * 5.0, y * 0.16)) - 0.5); if old || side < 0.0 { 0.0 } else { smooth(-11.0, -6.5, q) * smooth(16.0, 11.5, q) } };
        let bite = |y: f32| cut(y) * (scarp(y) + (fbm(vec3(z * 0.45, y * 0.30, 12.0), 3) - 0.5) * 2.0 * smooth(26.0, 18.0, -y) * smooth(-0.5, -3.0, y));
        let cut = cut(0.0);
        let lip = 180.0 - inward(side, 0.0, z) + bite(0.0);
        if j < na {
            // plateau, from far away to the lip
            let u = 1.0 - j as f32 / na as f32;
            let x = side * (lip + u * u * 300.0);
            // the track bed: the bank under the bridge's landing is modelled apart, so it can break
            let mut y = plateau(side, x, z);
            if old && side > 0.0 && z.abs() < 4.0 && x < 187.5 { y = y.min(notch_y(x) - 0.12 + 0.5 * (noise(vec3(x * 1.3, 4.0, z * 1.1)) - 0.5)); }
            if cut > 0.0 { y = y.min(-0.40 - 0.35 * smooth(BANK_EDGE + 2.0, BANK_EDGE, x) * noise(vec3(x * 1.3, 4.0, z * 1.1))); }
            vec3(x, y, z)
        } else {
            let k = (j - na) as f32 / (nb - 1) as f32;
            let y0 = { let y = plateau(side, side * lip, z); if cut > 0.0 { y.min(-0.40 - 0.35 * noise(vec3(lip * 1.3, 4.0, z * 1.1))) } else if side > 0.0 && z.abs() < 4.0 { y.min(notch_y(lip)) } else { y } };
            let y = lerp(y0, -97.0, k);
            vec3(side * (180.0 - inward(side, y, z) + bite(y)), y, z)
        }
    };
    m.sheet(nz, na + nb, |i, j| shape(zs(i), j, false), side < 0.0);
    if side > 0.0 {
        // the old face in front of it, in slabs that slide away
        let (i0, i1) = ((0..nz).find(|i| zs(*i) > BREAK_Z.0).unwrap(), (0..nz).rfind(|i| zs(*i) < BREAK_Z.1).unwrap());
        for a in 0..5usize {
            for c in 0..3usize {
                m.part = P_BANK + (a * 3 + c) as u32;
                let (ia, ib) = (i0 + (i1 - i0) * a / 5, i0 + (i1 - i0) * (a + 1) / 5);
                let row = |k: usize| [na - 16, na + 14, na + 34, na + 64][k];
                let (ja, jb) = (row(c), row(c + 1));
                m.sheet(ib - ia + 1, jb - ja + 1, |i, j| shape(zs(ia + i), ja + j, true) + vec3(-0.02, 0.01, 0.0), false);
            }
        }
        m.part = 0;
    }
}
fn pine(m: &mut Mesh, p: Vec3, h: f32, g: &mut Rng) {
    m.paint([0.10, 0.075, 0.06], Mat::Clay);
    m.lathe(p - Vec3::Y * 0.5, Vec3::Y, &[(0.0, h * 0.022), (h, 0.02)], 6);
    m.paint([0.055, 0.085, 0.075], Mat::Pine);
    let layers = 9;
    for l in 0..layers {
        let u = l as f32 / layers as f32;
        let (y, r) = (h * (0.13 + 0.80 * u), h * 0.20 * (1.0 - u).powf(0.85) + 0.12);
        let n = 13;
        let turn = g.r(0.0, 6.28);
        let top = m.vert(p + Vec3::Y * (y + h * 0.17), Vec3::Y);
        let mut ring = vec![];
        for k in 0..n {
            let a = turn + k as f32 / n as f32 * 6.2831853;
            let rr = r * if k % 2 == 0 { g.r(0.85, 1.15) } else { g.r(0.5, 0.7) };
            let q = vec3(a.cos() * rr, -0.10 * rr - if k % 2 == 0 { 0.16 * r } else { 0.0 }, a.sin() * rr);
            ring.push(m.vert(p + Vec3::Y * y + q, vec3(a.cos(), 0.75, a.sin())));
        }
        for k in 0..n { m.tri(top, ring[(k + 1) % n], ring[k]); }
    }
}
fn tunnel(m: &mut Mesh, side: f32, x0: f32) {
    // a rock face with an arch in it, built in rings from the arch outward
    let arch = |u: f32| -> Vec2 {
        // u 0..1 runs from the left foot over the crown to the right foot
        let (hw, spring) = (3.1f32, 3.2f32);
        let l = 2.0 * spring + std::f32::consts::PI * hw;
        let s = u * l;
        if s < spring { vec2(-0.6 + (s / spring) * (spring + 0.6), -hw) }
        else if s > l - spring { vec2(spring - (s - (l - spring)) / spring * (spring + 0.6), hw) }
        else { let a = (s - spring) / hw; vec2(spring + hw * a.sin(), -hw * a.cos()) }
    };
    let (nu, nv) = (110usize, 60usize);
    m.paint(ROCK, Mat::Ground);
    m.sheet(nu, nv, |i, j| {
        let u = i as f32 / (nu - 1) as f32;
        let a = arch(u);
        let v = j as f32 / (nv - 1) as f32;
        let ang = u * std::f32::consts::PI;
        let ridge = 26.0 + 16.0 * noise(vec3(u * 5.0, 3.0, side));
        let far = vec2(ang.sin() * ridge - 3.0, -ang.cos() * 74.0);
        let e = v * v * 0.8 + v * 0.2;
        let p = a.lerp(far, e);
        let n = (fbm(vec3(p.x / 5.0, p.y / 6.0, 8.0 + side), 4) - 0.5) * 6.0 * smooth(0.02, 0.2, v);
        let step = ((p.x / 5.5 + noise(vec3(p.y / 12.0, 0.0, 5.0)) * 2.0).fract() - 0.5) * 1.0 * smooth(0.05, 0.25, v);
        let back = e * 34.0 + p.x.max(0.0) * 0.34 * smooth(0.03, 0.2, v);
        vec3(side * (x0 + back + n + step), p.x, p.y)
    }, side > 0.0);
    // dressed stone ring
    m.paint([0.33, 0.33, 0.35], Mat::Clay);
    let blocks = 23;
    for k in 0..blocks {
        let (a, b) = (arch(k as f32 / blocks as f32 + 0.002), arch((k + 1) as f32 / blocks as f32 - 0.002));
        let c = vec2(2.2, 0.0);
        let out = |p: Vec2| p + (p - c).normalize() * if k % 2 == 0 { 0.95 } else { 0.75 };
        let (oa, ob) = (out(a), out(b));
        let x = side * (x0 - 0.45);
        let x1 = side * (x0 + 1.0);
        let f = |p: Vec2, x: f32| vec3(x, p.x, p.y);
        let mut q = |a: Vec3, b: Vec3, c: Vec3, d: Vec3| if side < 0.0 { m.quad(a, b, c, d) } else { m.quad(d, c, b, a) };
        q(f(a, x), f(b, x), f(ob, x), f(oa, x));
        q(f(oa, x), f(ob, x), f(ob, x1), f(oa, x1));
        q(f(b, x), f(a, x), f(a, x1), f(b, x1));
    }
    // the bore, dark
    m.paint([0.035, 0.035, 0.04], Mat::Clay);
    m.sheet(40, 2, |i, j| { let p = arch(i as f32 / 39.0); vec3(side * (x0 + if j == 0 { 0.5 } else { 140.0 }), p.x, p.y) }, side < 0.0);
}
/// Returns the index where the shadow-casting part starts. The rock walls and the western forest do not cast moon shadows:
/// the moon stands low in the west and would leave the whole gorge black.
pub fn build(m: &mut Mesh) -> usize {
    m.part = 0;
    wall(m, -1.0);
    wall(m, 1.0);
    // frozen river
    m.paint([0.30, 0.36, 0.42], Mat::River);
    m.sheet(120, 240, |i, j| {
        let u = j as f32 / 239.0 * 2.0 - 1.0;
        let (x, z) = (lerp(-182.0, 182.0, i as f32 / 119.0), u.signum() * (u.abs() * 100.0 + u.abs().powi(6) * 3900.0));
        vec3(x, -95.0 + (fbm(vec3(x / 14.0, 0.0, z / 14.0), 3) - 0.5) * 0.7, z)
    }, true);
    pines(m, -1.0, 620);
    let cast = m.i.len();
    // boulders and broken ice along both shores
    let mut g = Rng::new(3, 90);
    for k in 0..420 {
        let s = if k % 2 == 0 { 1.0 } else { -1.0 };
        let z = g.r(-1.0, 1.0).powi(3) * 170.0 + g.r(-20.0, 20.0);
        let r = 0.5 + 2.6 * g.f().powi(3);
        m.paint(ROCK, Mat::Ground);
        let c = vec3(s * (168.0 - g.f() * g.f() * 26.0), -95.0 + r * 0.25, z);
        if c.z.abs() < 7.0 && c.x.abs() < 160.0 { continue; }
        m.ball(c, vec3(r * g.r(0.8, 1.4), r * g.r(0.6, 1.0), r * g.r(0.8, 1.3)), 9);
    }
    // stone feet of the piers
    m.paint([0.30, 0.30, 0.32], Mat::Ground);
    for k in 0..11 {
        let xp = -150.0 + 30.0 * k as f32;
        for (sx, sz) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let c = vec3(xp + 7.0 * sx, 0.0, 5.0 * sz);
            m.cube(c + vec3(-1.5, -96.0, -1.5), c + vec3(1.5, -93.6, 1.5), 0.25);
            m.cube(c + vec3(-1.05, -93.8, -1.05), c + vec3(1.05, -92.7, 1.05), 0.2);
        }
    }
    // masonry where the bridge lands on the rock. On the east side every block is a piece of its own: it goes with the last span
    m.paint([0.27, 0.27, 0.29], Mat::Ground);
    let mut piece = 15u32;
    for s in [-1.0f32, 1.0] {
        let mut next = |m: &mut Mesh| { if s > 0.0 { m.part = P_BANK + piece; piece += 1; } };
        for (r, y) in [(0usize, -9.0f32), (1, -8.0), (2, -7.0)] {
            for k in 0..5 {
                let z0 = -4.4 + 1.76 * k as f32 + if r % 2 == 0 { 0.0 } else { 0.05 };
                let (a, b) = (s * (180.15 - 0.25 * (2 - r) as f32), s * 186.0);
                next(m);
                m.cube(vec3(a.min(b), y, z0), vec3(a.max(b), y + 0.97, z0 + 1.72), 0.05);
            }
        }
        for z in [-3.9f32, 3.9] {
            if s < 0.0 { m.cube(vec3(-187.0, -6.2, z - 0.55), vec3(-180.2, -0.42, z + 0.55), 0.08); continue; }
            for (a, b) in [(180.2f32, 183.6f32), (183.6, 187.0)] { next(m); m.cube(vec3(a, -6.2, z - 0.55), vec3(b, -0.42, z + 0.55), 0.08); }
        }
        if s < 0.0 { m.cube(vec3(-187.0, -6.2, -3.4), vec3(-180.2, -0.45, 3.4), 0.05); }
        else { for (a, b) in [(181.6f32, 184.3f32), (184.3, 187.0)] { for (c, d) in [(-3.4f32, 0.0f32), (0.0, 3.4)] { for (e, f) in [(-6.2f32, -4.3f32), (-4.3, -2.35)] { next(m); m.cube(vec3(a, e, c), vec3(b, f, d), 0.15); } } } }
    }
    m.part = 0;
    // the line on solid ground: sleepers and rails east and west
    for s in [-1.0f32, 1.0] {
        let far = if s > 0.0 { TUNNEL_X } else { 420.0 };
        let mut x = if s > 0.0 { 187.4 } else { 180.42 };
        m.paint([0.13, 0.115, 0.105], Mat::Pine);
        while x < far { m.cube(vec3(s * x - 0.13, -0.42, -1.35), vec3(s * x + 0.13, -0.19, 1.35), 0.02); x += 0.833; }
        m.paint([0.26, 0.26, 0.29], Mat::Metal);
        for z in [-0.7175f32, 0.7175] { let (a, b) = (s * if s > 0.0 { 190.0 } else { 180.0 }, s * far); m.cube(vec3(a.min(b), -0.17, z - 0.04), vec3(a.max(b), 0.0, z + 0.04), 0.012); }
    }
    // the hill and tunnel of the opening shots stand at x = 215; once the camera has turned away (CAMERA_JOIN) the open
    // country the train stops in takes their place. See pose_bank.
    m.part = P_BANK + BANK_PIECES as u32;
    tunnel(m, 1.0, 215.0);
    m.part = 0;
    pines(m, 1.0, 500);
    m.part = P_BANK + BANK_PIECES as u32 + 1;
    tunnel(m, 1.0, TUNNEL_X);
    // more forest where the tunnel's hill used to be; the clearing beside the line stays open
    let mut g = Rng::new(9, 92);
    let mut n = 0;
    while n < 330 {
        let z = g.r(-1.0, 1.0);
        let z = z.signum() * (13.0 + z.abs().powf(1.4) * 80.0);
        let x = 214.0 + g.f() * 180.0;
        if (z > 0.0 && z < 30.0 && x < 300.0) || fbm(vec3(x / 16.0, 1.0, z / 16.0), 2) < 0.44 { continue; }
        let h = g.r(7.0, 17.0) * if z.abs() < 18.0 { 0.75 } else { 1.0 };
        pine(m, vec3(x, plateau(1.0, x, z), z), h, &mut g);
        n += 1;
    }
    m.part = 0;
    cast
}
fn pines(m: &mut Mesh, s: f32, count: usize) {
    let mut g = Rng::new(4, (91.0 + s) as u32);
    let mut n = 0;
    while n < count {
        let z = g.r(-1.0, 1.0);
        let z = z.signum() * (9.5 + z.abs().powf(1.6) * 330.0);
        let x = 184.0 + g.f().powf(1.3) * 170.0;
        if s > 0.0 && (x > 211.0 && z.abs() < 74.0) { continue; }
        if fbm(vec3(x / 16.0, s, z / 16.0), 2) < 0.42 { continue; }
        if s > 0.0 && x < 213.0 && z > -34.0 && z < 24.0 { continue; } // the camera needs this corner
        let h = g.r(7.0, 17.0) * if z.abs() < 16.0 { 0.75 } else { 1.0 };
        pine(m, vec3(s * x, plateau(s, s * x, z), z), h, &mut g);
        n += 1;
    }
}
/// slabs of the old rock face 15, block courses 15, side walls 4, core 8
pub const BANK_PIECES: usize = 42;
const BREAK_Z: (f32, f32) = (-14.0, 19.0); // how wide the slabs of the old face are
/// Where the pieces of the broken bank are: free fall, starting at the edge and running inland.
pub fn pose_bank(t: f32, parts: &mut [Mat4]) {
    let away = Mat4::from_translation(vec3(0.0, -3000.0, 0.0));
    let (near, open) = if t < HILL_SWAP { (Mat4::IDENTITY, away) } else { (away, Mat4::IDENTITY) };
    parts[P_BANK as usize + BANK_PIECES] = near;
    parts[P_BANK as usize + BANK_PIECES + 1] = open;
    for k in 0..BANK_PIECES {
        let mut g = Rng::new(k as u32, 93);
        let slab = k < 15;
        let q = k.saturating_sub(15);
        let c = if slab {
            vec3(180.5, [-3.0, -10.5, -19.0][k % 3], lerp(BREAK_Z.0, BREAK_Z.1, ((k / 3) as f32 + 0.5) / 5.0))
        } else if q < 15 {
            vec3(183.0, -8.5 + (q / 5) as f32, -3.5 + 1.76 * (q % 5) as f32)
        } else if q < 19 {
            vec3(if q % 2 == 1 { 181.9 } else { 185.3 }, -3.3, if q < 17 { -3.9 } else { 3.9 })
        } else {
            let q = q - 19;
            vec3(if q < 4 { 182.9 } else { 185.6 }, if q % 2 == 0 { -5.2 } else { -3.3 }, if q / 2 % 2 == 0 { -1.7 } else { 1.7 })
        };
        let straight = slab || (15..19).contains(&q); // these slide straight down; the blocks tumble
        let a = (t - BANK_GOES - if slab { 0.022 * c.z.abs() } else { 0.03 * (c.x - 180.0) } - g.r(0.0, 0.08)).max(0.0);
        let v = if straight { vec3(-1.2, 0.0, 0.0) } else { vec3(-g.r(4.0, 7.0), 0.0, g.r(-0.8, 0.8)) };
        let deep = 96.0 + c.y + if slab { 30.0 } else { 0.0 };
        let still = (2.0 * deep / GRAVITY).sqrt(); // when it lies on the river
        let b = a.min(still);
        let spin = Quat::from_scaled_axis(vec3(g.r(-0.4, 0.4), g.r(-0.3, 0.3), g.r(0.3, 1.3)) * if straight { 0.0 } else { b });
        parts[P_BANK as usize + k] = Mat4::from_translation(c + v * b - Vec3::Y * (0.5 * GRAVITY * b * b)) * Mat4::from_quat(spin) * Mat4::from_translation(-c);
    }
}
