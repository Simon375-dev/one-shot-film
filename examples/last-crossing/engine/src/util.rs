//! Small shared maths: hashing, noise, splines, clocks.
use crate::film::*;
use glam::*;

pub fn hash(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846ca68b);
    x ^ (x >> 16)
}
/// Seeded random stream; everything random in the film comes from here.
#[derive(Clone)]
pub struct Rng(pub u32);
impl Rng {
    pub fn new(a: u32, b: u32) -> Self {
        Rng(hash(a.wrapping_mul(0x9E3779B9) ^ hash(b.wrapping_add(SEED))))
    }
    pub fn f(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x6D2B79F5);
        (hash(self.0) >> 8) as f32 / 16777216.0
    }
    pub fn r(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }
    pub fn dir(&mut self) -> Vec3 {
        let z = self.r(-1.0, 1.0);
        let a = self.r(0.0, 6.2831853);
        let s = (1.0 - z * z).sqrt();
        vec3(s * a.cos(), z, s * a.sin())
    }
}
fn h3(x: i32, y: i32, z: i32) -> f32 {
    (hash((x as u32).wrapping_mul(73856093) ^ (y as u32).wrapping_mul(19349663) ^ (z as u32).wrapping_mul(83492791)) >> 8) as f32 / 16777216.0
}
/// Value noise in 0..1.
pub fn noise(p: Vec3) -> f32 {
    let i = p.floor();
    let f = p - i;
    let u = f * f * (Vec3::splat(3.0) - 2.0 * f);
    let (x, y, z) = (i.x as i32, i.y as i32, i.z as i32);
    let l = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let c = |dx, dy, dz| h3(x + dx, y + dy, z + dz);
    l(
        l(l(c(0, 0, 0), c(1, 0, 0), u.x), l(c(0, 1, 0), c(1, 1, 0), u.x), u.y),
        l(l(c(0, 0, 1), c(1, 0, 1), u.x), l(c(0, 1, 1), c(1, 1, 1), u.x), u.y),
        u.z,
    )
}
pub fn fbm(p: Vec3, oct: u32) -> f32 {
    let (mut s, mut a, mut q, mut n) = (0.0, 0.5, p, 0.0);
    for _ in 0..oct {
        s += a * noise(q);
        n += a;
        a *= 0.5;
        q = q * 2.03 + vec3(17.1, 9.2, 5.7);
    }
    s / n
}
pub fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
/// Smoothly interpolated table.
pub fn table(tab: &[(f32, f32)], t: f32) -> f32 {
    if t <= tab[0].0 {
        return tab[0].1;
    }
    for w in tab.windows(2) {
        if t < w[1].0 {
            return lerp(w[0].1, w[1].1, smooth(w[0].0, w[1].0, t));
        }
    }
    tab[tab.len() - 1].1
}
/// The area under a smooth speed table from its first line to time t (holds the last value after the end).
pub fn area(tab: &[(f32, f32)], t: f32) -> f32 {
    let mut x = 0.0;
    for w in tab.windows(2) {
        let h = w[1].0 - w[0].0;
        let u = ((t - w[0].0) / h).clamp(0.0, 1.0);
        x += h * (w[0].1 * u + (w[1].1 - w[0].1) * (u * u * u - 0.5 * u * u * u * u));
    }
    let e = tab[tab.len() - 1];
    x + e.1 * (t - e.0).max(0.0)
}
/// The world's clock at screen time t.
pub fn world(t: f32) -> f32 {
    t.min(PACE[0].0) + area(&PACE, t)
}
/// The screen time at which the world's clock shows w.
pub fn screen(w: f32) -> f32 {
    if w <= PACE[0].0 { return w; }
    let (mut a, mut b) = (w - 1.0, w + 3.0);
    for _ in 0..26 { let m = 0.5 * (a + b); if world(m) < w { a = m } else { b = m } }
    0.5 * (a + b)
}
/// Engine front at world time t.
pub fn train_x(t: f32) -> f32 {
    ENGINE_FRONT_AT_0 + TRAIN_SPEED * t.min(TRAIN_DRAG[0].0) + area(&TRAIN_DRAG, t)
}
/// How hard the hanging carriage grinds: it saws at the lip whenever the train moves or the engine fights.
pub fn grip_of(t: f32) -> f32 {
    smooth(0.1, 1.6, train_v(t).abs()).max(0.55 * smooth(3.0, 11.0, table(&WHEEL_SLIP, t)))
}
/// How far the driving wheels have turned, in metres of rim.
pub fn rim(t: f32) -> f32 {
    train_x(t) + area(&WHEEL_SLIP, t)
}
/// The rush of fire when the regulator opens: 0..1.
pub fn flare(t: f32) -> f32 {
    let a = t - THROW.0 - 0.10;
    smooth(0.0, 0.12, a) * (0.30 + 0.70 * (-(a - 0.5).max(0.0) / 0.7).exp()) * (1.0 - smooth(2.0, 4.0, a))
}
/// The train's speed at time t.
pub fn train_v(t: f32) -> f32 {
    table(&TRAIN_DRAG, t)
}
/// The rock left standing under the track after the bank has broken away, at depth y below the rails.
pub fn scarp(y: f32) -> f32 {
    (BANK_EDGE - 180.0) * (1.0 - smooth(5.0, 26.0, -y))
}
/// Where the failure has got to at time t.
pub fn front_x(t: f32) -> f32 {
    let (a, b, c) = (FRONT[0], FRONT[1], FRONT[2]);
    if t < b.0 {
        a.1 + (b.1 - a.1) * (t - a.0) / (b.0 - a.0)
    } else {
        b.1 + (c.1 - b.1) * (t - b.0) / (c.0 - b.0)
    }
}
/// When the failure reaches x.
pub fn front_t(x: f32) -> f32 {
    let (a, b, c) = (FRONT[0], FRONT[1], FRONT[2]);
    if x < b.1 {
        a.0 + (x - a.1) * (b.0 - a.0) / (b.1 - a.1)
    } else {
        b.0 + (x - b.1) * (c.0 - b.0) / (c.1 - b.1)
    }
}
/// The broken lip: after the last span goes, the first metres of the east bank are a ragged ramp.
pub fn notch_y(x: f32) -> f32 {
    let t = ((x - 180.0) / 7.0).clamp(0.0, 1.0);
    -1.75 * (1.0 - t).powf(0.9) - 0.30
}

/// Natural cubic spline (continuous speed and acceleration).
pub struct Spline {
    t: Vec<f32>,
    y: Vec<f32>,
    m: Vec<f32>,
}
impl Spline {
    pub fn new(t: Vec<f32>, y: Vec<f32>, d0: f32, d1: f32) -> Self {
        // clamped ends: given start and end speeds
        let n = t.len();
        let (mut a, mut b, mut c, mut d) = (vec![0.0f64; n], vec![0.0f64; n], vec![0.0f64; n], vec![0.0f64; n]);
        let h = |i: usize| (t[i + 1] - t[i]) as f64;
        let s = |i: usize| (y[i + 1] - y[i]) as f64 / h(i);
        b[0] = 2.0 * h(0);
        c[0] = h(0);
        d[0] = 6.0 * (s(0) - d0 as f64);
        for i in 1..n - 1 {
            a[i] = h(i - 1);
            b[i] = 2.0 * (h(i - 1) + h(i));
            c[i] = h(i);
            d[i] = 6.0 * (s(i) - s(i - 1));
        }
        a[n - 1] = h(n - 2);
        b[n - 1] = 2.0 * h(n - 2);
        d[n - 1] = 6.0 * (d1 as f64 - s(n - 2));
        for i in 1..n {
            let w = a[i] / b[i - 1];
            b[i] -= w * c[i - 1];
            d[i] -= w * d[i - 1];
        }
        let mut m = vec![0.0f64; n];
        m[n - 1] = d[n - 1] / b[n - 1];
        for i in (0..n - 1).rev() {
            m[i] = (d[i] - c[i] * m[i + 1]) / b[i];
        }
        Spline { t, y, m: m.iter().map(|v| *v as f32).collect() }
    }
    pub fn at(&self, t: f32) -> f32 {
        let n = self.t.len();
        let mut i = 0;
        while i + 2 < n && t > self.t[i + 1] {
            i += 1;
        }
        let h = self.t[i + 1] - self.t[i];
        let (a, b) = ((self.t[i + 1] - t) / h, (t - self.t[i]) / h);
        a * self.y[i] + b * self.y[i + 1] + ((a * a * a - a) * self.m[i] + (b * b * b - b) * self.m[i + 1]) * h * h / 6.0
    }
}
