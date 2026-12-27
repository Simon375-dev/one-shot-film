//! Steam, sparks and dust: where every puff and spark is at time t, and how puffs are poured into 3D grids.
use crate::carriage::Carriage;
use crate::film::*;
use crate::train::*;
use crate::util::*;
use glam::*;
use rayon::prelude::*;

/// centre, radius, thickness
pub type Ball = [f32; 5];

pub struct Grid {
    pub lo: Vec3,
    pub size: Vec3,
    pub n: UVec3,
}
pub fn dust_grid() -> Grid {
    Grid { lo: vec3(-215.0, -98.0, -110.0), size: vec3(465.0, 156.0, 220.0), n: uvec3(186, 64, 88) }
}
pub fn steam_grid(t: f32) -> Grid {
    Grid { lo: vec3(train_x(t) - 152.0, 0.0, -34.0), size: vec3(156.0, 27.0, 40.0), n: uvec3(344, 60, 88) }
}
/// Adds soft balls into a grid; result in half floats, x fastest.
pub fn pour(g: &Grid, balls: &[Ball], gain: f32) -> Vec<u16> {
    let (nx, ny, nz) = (g.n.x as usize, g.n.y as usize, g.n.z as usize);
    let cell = g.size / g.n.as_vec3();
    let slices: Vec<Vec<u16>> = (0..nz).into_par_iter().map(|k| {
        let mut s = vec![0.0f32; nx * ny];
        let z = g.lo.z + (k as f32 + 0.5) * cell.z;
        for b in balls {
            let r = b[3].max(cell.z * 0.9);
            let dz = z - b[2];
            if dz.abs() >= r { continue; }
            let thin = (b[3] / r).powi(3);
            let i0 = (((b[0] - r - g.lo.x) / cell.x).floor().max(0.0)) as usize;
            let i1 = (((b[0] + r - g.lo.x) / cell.x).ceil().max(0.0) as usize).min(nx);
            let j0 = (((b[1] - r - g.lo.y) / cell.y).floor().max(0.0)) as usize;
            let j1 = (((b[1] + r - g.lo.y) / cell.y).ceil().max(0.0) as usize).min(ny);
            for j in j0..j1 {
                let dy = g.lo.y + (j as f32 + 0.5) * cell.y - b[1];
                for i in i0..i1 {
                    let dx = g.lo.x + (i as f32 + 0.5) * cell.x - b[0];
                    let q = 1.0 - (dx * dx + dy * dy + dz * dz) / (r * r);
                    if q > 0.0 { s[j * nx + i] += b[4] * thin * q * q; }
                }
            }
        }
        s.iter().map(|v| half(v * gain)).collect()
    }).collect();
    slices.concat()
}
pub fn half(v: f32) -> u16 {
    let b = v.max(0.0).min(60000.0).to_bits();
    let e = (b >> 23) as i32 - 112;
    if e <= 0 { 0 } else { ((e as u32) << 10 | (b >> 13 & 0x3ff)) as u16 }
}
/// The plume from the chimney, and the jets at the cylinders.
pub fn steam(t: f32) -> Vec<Ball> {
    let mut out = vec![];
    const RATE: f32 = 40.0;
    const LIFE: f32 = 9.0;
    for i in ((t - LIFE) * RATE).ceil() as i32..=(t * RATE) as i32 {
        let te = i as f32 / RATE;
        let x = train_x(te) + CHIMNEY.x;
        if x > TUNNEL_X - 2.0 { continue; } // inside the tunnel
        let a = t - te;
        let mut g = Rng::new((i + 9000) as u32, 61);
        let push = 1.0 + 0.45 * throttle(te);
        let beat = 0.72 + 0.28 * ((rim(te) - ENGINE_FRONT_AT_0) / 0.86 * 4.0).sin();
        let up = g.r(9.0, 12.5) * push;
        let p = vec3(
            x + train_v(te) * 0.22 * (1.0 - (-a / 0.22).exp()) + WIND[0] * 0.5 * a + g.r(-0.4, 0.4) * a.sqrt(),
            CHIMNEY.y + up * 0.34 * (1.0 - (-a / 0.34).exp()) + 0.55 * a + g.r(-0.35, 0.35) * a.sqrt(),
            STEAM_DRIFT * a * smooth(0.0, 1.2, a) + g.r(-0.35, 0.35) * a.sqrt(),
        );
        let r = 0.30 + 1.02 * a.powf(0.62) * g.r(0.8, 1.2);
        let d = 2.6 * beat * push * (0.42 / r).powf(1.95) * smooth(0.0, 0.03, a) * (1.0 - smooth(LIFE * 0.15, LIFE * 0.95, a));
        out.push([p.x, p.y, p.z, r, d * STEAM_DENSITY]);
    }
    const JET: f32 = 34.0;
    for i in ((t - 1.1) * JET).ceil() as i32..=(t * JET) as i32 {
        let te = i as f32 / JET;
        let mut g = Rng::new((i + 9000) as u32, 62);
        let x = train_x(te);
        if x > TUNNEL_X - 1.0 { continue; }
        let a = t - te;
        let s = if i % 2 == 0 { 1.0 } else { -1.0 };
        let fx = if i % 4 < 2 { -1.5 } else { -2.7 };
        let p = vec3(x + fx + train_v(te) * 0.30 * (1.0 - (-a / 0.30).exp()), 0.62 + g.r(-0.1, 0.25) * a + 0.5 * a, s * (1.45 + 3.6 * 0.3 * (1.0 - (-a / 0.3).exp()) * g.r(0.6, 1.2)));
        out.push([p.x, p.y, p.z, 0.16 + 0.95 * a.powf(0.7), 1.1 * (1.0 - a / 1.1) * STEAM_DENSITY]);
    }
    // the train comes to rest: the heating pipes leak at every coupling, and the steam climbs past the windows
    const LEAK: f32 = 9.0;
    for i in ((t - 5.0).max(24.6) * LEAK).ceil() as i32..=(t * LEAK) as i32 {
        let te = i as f32 / LEAK;
        let a = t - te;
        for k in 0..CARRIAGES - 1 {
            let mut g = Rng::new((i * 8 + k as i32) as u32, 65);
            let s = if g.f() < 0.75 { 1.0 } else { -1.0 };
            let p = vec3(train_x(te) + car_front(k) - 16.5 + WIND[0] * 0.5 * a + g.r(-0.5, 0.5) * a.sqrt(), 0.6 + 0.75 * a + g.r(-0.2, 0.3) * a, s * (1.0 + 0.9 * (1.0 - (-a / 0.5).exp())) + WIND[2] * 0.35 * a);
            out.push([p.x, p.y, p.z, 0.22 + 0.60 * a.powf(0.6), 0.50 * smooth(0.0, 0.1, a) * (1.0 - a / 5.0) * smooth(24.6, 26.2, te) * STEAM_DENSITY]);
        }
    }
    out
}
fn fly(p0: Vec3, v0: Vec3, drift: Vec3, k: f32, a: f32) -> Vec3 {
    p0 + drift * a + (v0 - drift) * ((1.0 - (-k * a).exp()) / k)
}
/// Sparks as streaks: (start, heat), (end, width)
pub fn sparks(t: f32, dt: f32, car: &Carriage, out: &mut Vec<[f32; 4]>) {
    let mut add = |i: i32, kind: u32, te: f32, life: f32, p0: Vec3, v0: Vec3, drift: Vec3, k: f32, floor: f32, w: f32| {
        let a = t - te;
        if a < 0.0 || a > life { return; }
        let (mut p, mut q) = (fly(p0, v0, drift, k, a), fly(p0, v0, drift, k, a + dt));
        // they skip off the ground
        for s in [&mut p, &mut q] { if s.y < floor { s.y = floor + (floor - s.y) * 0.35; } }
        let tw = 0.75 + 0.25 * noise(vec3(t * 30.0, i as f32, kind as f32));
        // the thick of the column is red-hot, not white, or it burns out to a blank patch
        let young = if kind == 2 { 0.30 + 0.70 * smooth(0.03, 0.28, a) } else { 1.0 };
        let heat = (1.0 - a / life).powf(0.6) * tw * young;
        out.push([p.x, p.y, p.z, heat]);
        out.push([q.x, q.y, q.z, w]);
    };
    // from the chimney, many more when he opens the regulator
    const R: f32 = 260.0;
    for i in ((t - 2.0) * R).ceil() as i32..=(t * R) as i32 {
        let te = i as f32 / R;
        let x = train_x(te) + CHIMNEY.x;
        let mut g = Rng::new((i + 9000) as u32, 63);
        if g.f() > 0.16 + 0.84 * smooth(THROW.0, THROW.1, te) * (1.0 - 0.95 * smooth(24.0, 26.0, te)) { continue; }
        let v = vec3(train_v(te) * 0.9 + g.r(-2.5, 2.5), g.r(8.0, 16.0), g.r(-2.2, 2.2));
        add(i, 0, te, g.r(0.7, 2.0), vec3(x, CHIMNEY.y, 0.0), v, vec3(1.0, -1.6, STEAM_DRIFT * 0.4 + g.r(-1.2, 1.2)), 2.2, -100.0, 0.011);
    }
    // the engine answers: a column of fire and sparks
    if t > THROW.0 && t < THROW.0 + 6.0 {
        for i in ((t - 2.2).max(THROW.0) * FLARE_SPARKS).ceil() as i32..=(t * FLARE_SPARKS) as i32 {
            let te = i as f32 / FLARE_SPARKS;
            let mut g = Rng::new(i as u32, 66);
            if g.f() > flare(te) { continue; }
            // most go straight up; a third are torn off low and stream back over the cab
            let low = g.f() < 0.45;
            let up = if low { g.r(3.0, 10.0) } else { 6.0 + 23.0 * g.f() };
            let v = vec3(train_v(te) * 0.92 + g.r(-2.0, 2.0), up, if low { g.r(-3.0, 9.0) } else { g.r(-1.0, 1.0) * (0.8 + 0.09 * up) });
            add(i, 2, te, if low { g.r(0.9, 2.2) } else { g.r(0.4, 1.7) }, vec3(train_x(te) + CHIMNEY.x + g.r(-0.2, 0.2), CHIMNEY.y, g.r(-0.2, 0.2)), v, vec3(1.0, -2.4, g.r(-1.6, 1.6)), 2.0, -100.0, if low { 0.015 } else { 0.012 });
        }
        // the driving wheels slip and grind sparks off the rails
        for i in ((t - 0.9).max(THROW.0) * WHEEL_SPARKS).ceil() as i32..=(t * WHEEL_SPARKS) as i32 {
            let te = i as f32 / WHEEL_SPARKS;
            let mut g = Rng::new(i as u32, 67);
            if g.f() > table(&WHEEL_SLIP, te) / 17.0 { continue; }
            let side = if g.f() < 0.75 { 1.0 } else { -1.0 };
            let v = vec3(train_v(te) - g.r(5.0, 17.0), g.r(0.6, 6.0) * g.f(), side * g.r(0.2, 4.0));
            add(i, 3, te, g.r(0.25, 0.9), vec3(train_x(te) + AXLES[2 + (i % 3) as usize].0, 0.06, side * 0.78), v, vec3(1.0, -5.0, 0.0), 1.6, 0.02, 0.011);
        }
    }
    // the last carriage on the lip: a fountain off the steel where it lies on the rock
    const G: f32 = 7000.0;
    if t > LAST_SPAN_DROP && t < 27.0 {
        for i in ((t - 1.5).max(LAST_SPAN_DROP) * G).ceil() as i32..=(t * G) as i32 {
            let te = i as f32 / G;
            let c = car.at(te);
            let mut g = Rng::new(i as u32, 64);
            let pulse = 0.55 + 0.45 * noise(vec3(te * 7.0, 3.0, 0.0)) + 0.25 * noise(vec3(te * 23.0, 4.0, 0.0));
            if g.f() > (c[3] * pulse).min(1.0) * grip_of(te) { continue; }
            let near = g.f() < 0.72; // most of them on the camera's side
            let side = if near { 1.0 } else { -1.0 };
            let v = vec3(g.r(-7.0, 5.0), g.r(1.0, 9.5) * g.f().powf(0.4), side * g.r(0.5, 6.5));
            add(i, 1, te, g.r(0.4, 1.5), vec3(c[5] + g.r(-0.5, 0.5), c[4] + 0.05, side * g.r(1.0, 1.5)), v, vec3(0.0, -7.0, 0.0), 1.2, if c[5] < BANK_EDGE + 0.5 && v.x < 0.0 { -100.0 } else { -0.3 }, 0.013);
        }
    }
}
