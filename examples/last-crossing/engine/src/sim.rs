//! The collapse. A small-step position-based solver, written for this film: every member is three particles
//! (end, middle, end), every connection is a joint that measures the force it carries and breaks above its strength.
//! Single-threaded and seeded, so every run gives the same bytes.
use crate::bridge::*;
use crate::camera::CamPath;
use crate::carriage::Carriage;
use crate::film::*;
use crate::util::*;
use glam::*;
use std::fs::File;
use std::io::{BufWriter, Write};

pub const CACHE: &str = "out/collapse.bin";

struct Puff {
    p: Vec3,
    v: Vec3,
    r0: f32,
    r1: f32,
    age: f32,
    life: f32,
    d: f32,
    drag: f32,
}
struct IceBody {
    p: Vec3,
    v: Vec3,
    q: Quat,
    w: Vec3,
    state: u8, // 0 hanging, 1 falling, 2 lying
    scale: f32,
}
pub struct Sim {
    b: Bridge,
    pos: Vec<DVec3>, // double precision: at 1440 steps a second a step of gravity is a few micrometres
    prev: Vec<DVec3>,
    vel: Vec<DVec3>,
    im: Vec<f64>, // inverse mass, 0 while the piece still stands
    awake: Vec<bool>,
    still: Vec<f32>,
    d0: Vec<Vec3>,
    up: Vec<Vec3>,
    last_d: Vec<Vec3>,
    pairs: Vec<(u32, u32)>,
    ice: Vec<IceBody>,
    puffs: Vec<Puff>,
    hit_t: Vec<f32>,
    rng: Rng,
    cam: CamPath,
    eye: Vec3, // where the lens is now
    car: Carriage,
    rest: Vec<(DVec3, DVec3)>,
    snaps: Vec<(u32, f32)>,
    pub broken: usize,
    pub folded: usize,
}
fn wall_x(y: f32) -> f32 {
    180.0 - 0.10 * (-y).max(0.0) - 6.0 * smooth(-78.0, -95.0, y)
}
/// Where the rock stands under the track once the bank has gone.
fn gone_x(y: f32) -> f32 {
    wall_x(y).max(180.0) + scarp(y)
}
fn start_x(m: &Member, pos: &[DVec3]) -> f64 { pos[m.p[0] as usize].x }
/// Closest points of two segments, as shares along each.
fn closest(p1: DVec3, q1: DVec3, p2: DVec3, q2: DVec3) -> (f64, f64, DVec3) {
    let (d1, d2, r) = (q1 - p1, q2 - p2, p1 - p2);
    let (a, e, f) = (d1.length_squared().max(1e-6), d2.length_squared().max(1e-6), d2.dot(r));
    let (c, b) = (d1.dot(r), d1.dot(d2));
    let den = a * e - b * b;
    let mut s = if den > 1e-6 { ((b * f - c * e) / den).clamp(0.0, 1.0) } else { 0.5 };
    let mut t = (b * s + f) / e;
    if t < 0.0 {
        t = 0.0;
        s = (-c / a).clamp(0.0, 1.0);
    } else if t > 1.0 {
        t = 1.0;
        s = ((b - c) / a).clamp(0.0, 1.0);
    }
    (s, t, (p1 + d1 * s) - (p2 + d2 * t))
}
impl Sim {
    pub fn new() -> Self {
        let b = Bridge::build();
        let n = b.pos.len();
        let d0: Vec<Vec3> = b.members.iter().map(|m| (b.pos[m.p[2] as usize] - b.pos[m.p[0] as usize]).normalize()).collect();
        let nm = b.members.len();
        let ice = b.ice.iter().map(|i| {
            let m = &b.members[i.member as usize];
            IceBody { p: b.pos[m.p[0] as usize].lerp(b.pos[m.p[2] as usize], i.s) + i.off, v: Vec3::ZERO, q: i.rot, w: Vec3::ZERO, state: 0, scale: 1.0 }
        }).collect();
        Sim {
            pos: b.pos.iter().map(|p| p.as_dvec3()).collect(), prev: b.pos.iter().map(|p| p.as_dvec3()).collect(), vel: vec![DVec3::ZERO; n], im: vec![0.0; n], awake: vec![false; nm], still: vec![0.0; nm],
            up: b.members.iter().map(|m| m.up).collect(), last_d: d0.clone(), d0, pairs: vec![], ice, puffs: vec![], hit_t: vec![-9.0; nm],
            rng: Rng::new(5, 5), cam: CamPath::new(), eye: Vec3::ZERO, car: Carriage::new(), snaps: vec![], broken: 0, folded: 0, rest: vec![], b,
        }
    }
    pub fn counts(&self) -> (usize, usize, usize) {
        (self.b.members.len(), self.b.ice.len(), self.b.pins.len())
    }
    /// One sweep forward and one back. The return sweep matters: a one-way sweep over a braced frame slowly pumps
    /// energy into it, a symmetric one cannot.
    fn solve(&mut self, h: f64, t: f32, weighing: bool) {
        self.solve_members(h, weighing, t, false);
        self.solve_pins(h, t, weighing, false);
        self.solve_pins(h, t, weighing, true);
        self.solve_members(h, weighing, t, true);
    }
    #[inline]
    fn solve_pins(&mut self, h: f64, t: f32, weighing: bool, back: bool) {
        let (pos, im) = (&mut self.pos, &self.im);
        let n = self.b.pins.len();
        for qi in 0..n {
            let q = &mut self.b.pins[if back { n - 1 - qi } else { qi }];
            if q.broken || (weighing && !q.weigh) { continue; }
            // Joints let go only between steps. Inside a step the two sweeps nearly cancel, and dropping a joint halfway
            // would leave one of them standing: a few millimetres, which at this step length is a cannon shot.
            if !back && !weighing {
                let sound = 4.0 * q.carried.max(q.least); // what a joint takes before the failure gets to it
                if t > q.weak_t && q.strength > 1e11 { q.strength = q.u * q.carried.max(q.least); }
                if q.force > q.strength.min(sound) && (t > q.weak_t || q.weak_t < 1e8) {
                    q.broken = true;
                    self.broken += 1;
                    self.snaps.push((q.a[0], q.least));
                    continue;
                }
            }
            let [a0, a1] = q.a.map(|i| i as usize);
            let [b0, b1] = q.b.map(|i| i as usize);
            let (wa, wb) = (q.wa as f64, q.wb as f64);
            let (ia0, ia1, ib0, ib1) = (im[a0], im[a1], im[b0], im[b1]);
            let single_a = a0 == a1;
            let single_b = b0 == b1;
            let w = if single_a { ia0 } else { ia0 * (1.0 - wa) * (1.0 - wa) + ia1 * wa * wa } + if single_b { ib0 } else { ib0 * (1.0 - wb) * (1.0 - wb) + ib1 * wb * wb };
            if w == 0.0 { continue; }
            let pa = if single_a { pos[a0] } else { pos[a0] * (1.0 - wa) + pos[a1] * wa };
            let pb = if single_b { pos[b0] } else { pos[b0] * (1.0 - wb) + pos[b1] * wb };
            let mut d = pb - pa;
            if q.rest > 0.0 {
                let l = d.length().max(1e-5);
                d *= (l - q.rest as f64) / l;
            }
            let j = d / w; // correction impulse x h
            if back {
                let force = ((q.acc + j).length() / (h * h)) as f32;
                q.force += (force - q.force) * 0.04;
            } else {
                q.acc = j;
            }
            if single_a { pos[a0] += j * ia0; } else {
                pos[a0] += j * (ia0 * (1.0 - wa));
                pos[a1] += j * (ia1 * wa);
            }
            if single_b { pos[b0] -= j * ib0; } else {
                pos[b0] -= j * (ib0 * (1.0 - wb));
                pos[b1] -= j * (ib1 * wb);
            }
        }
    }
    #[inline]
    fn halves(pos: &mut [DVec3], im: &[f64], m: &Member, a: usize, c: usize, b: usize) {
        for (i, j, l) in [(a, c, m.half[0]), (c, b, m.half[1])] {
            let d = pos[j] - pos[i];
            let len = d.length().max(1e-5);
            let w = im[i] + im[j];
            if w == 0.0 { continue; }
            let k = d * ((len - l as f64) / (len * w));
            pos[i] += k * im[i];
            pos[j] -= k * im[j];
        }
    }
    #[inline]
    fn solve_members(&mut self, h: f64, weighing: bool, t: f32, back: bool) {
        let (pos, im) = (&mut self.pos, &self.im);
        let n = self.b.members.len();
        for i in 0..n {
            let mi = if back { n - 1 - i } else { i };
            let m = &mut self.b.members[mi];
            if !self.awake[mi] { continue; }
            let [a, c, b] = m.p.map(|i| i as usize);
            let w = im[a] + im[b];
            if w == 0.0 && im[c] == 0.0 { continue; }
            if !back && !weighing && t > m.wake {
                if m.rest == m.len {
                    if m.bent > m.bend_at || m.squeeze > m.yield_at {
                        self.folded += 1;
                        m.rest = m.len * 0.999999;
                        // it has to pick a side to fold toward
                        let k = (Rng::new(mi as u32, 41).dir() * m.len * 0.002).as_dvec3();
                        pos[c] += k;
                        self.prev[c] += k;
                    }
                } else if m.squeeze > m.yield_at && m.rest > m.len * m.least {
                    let len = (pos[b] - pos[a]).length();
                    m.rest -= (m.rest - len as f32).max(0.0) * 0.5 + 0.9 * h as f32; // it folds for good
                }
            }
            if back { Self::halves(pos, im, m, a, c, b); }
            // straight until it folds: the middle stays on the line between the ends
            if m.rest == m.len {
                let c3 = pos[c] - (pos[a] + pos[b]) * 0.5;
                let w3 = im[c] + 0.25 * w;
                let j = c3 / w3;
                if back {
                    m.bent += (((m.acc_b + j).length() / (h * h)) as f32 - m.bent) * 0.04;
                } else {
                    m.acc_b = j;
                }
                pos[c] -= j * im[c];
                pos[a] += j * (0.5 * im[a]);
                pos[b] += j * (0.5 * im[b]);
            }
            if w > 0.0 {
                let d = pos[b] - pos[a];
                let len = d.length().max(1e-5);
                let lam = (m.rest as f64 - len) / w; // + = being squeezed
                if back {
                    m.squeeze += (((m.acc + lam) / (h * h)) as f32 - m.squeeze) * 0.04;
                } else {
                    m.acc = lam;
                }
                let k = d * (lam / len);
                pos[a] -= k * im[a];
                pos[b] += k * im[b];
            }
            if !back { Self::halves(pos, im, m, a, c, b); }
        }
        for q in self.b.bends.iter_mut() {
            if self.b.pins[q.pins].broken { continue; }
            let [i, j] = q.i.map(|i| i as usize);
            let w = im[i] + im[j];
            if w == 0.0 { continue; }
            let d = pos[j] - pos[i];
            let len = d.length().max(1e-5);
            let lam = (q.rest as f64 - len) / w;
            if lam / (h * h) > 330e3 && !weighing { q.rest = (q.rest - (q.rest - len as f32) * 0.5).max(q.floor); }
            let k = d * (lam / len);
            pos[i] -= k * im[i];
            pos[j] += k * im[j];
        }
    }
    /// Stand the finished bridge under its own weight and the train's, and note what every joint carries.
    fn weigh(&mut self) {
        let start = self.pos.clone();
        let h = 1.0f64 / 1440.0;
        for (i, m) in self.b.members.iter().enumerate() {
            let on = m.kind != Kind::Hand && m.kind != Kind::Stone;
            self.awake[i] = on;
        }
        for i in 0..start.len() { self.im[i] = if self.b.fixed[i] { 0.0 } else { 1.0 / self.b.mass[i] as f64 }; }
        let mut load = vec![0.0f32; start.len()];
        for m in &self.b.members {
            if m.kind == Kind::Sleeper { load[m.p[1] as usize] = 27e3 / self.b.mass[m.p[1] as usize]; }
            if m.kind == Kind::Hand || m.kind == Kind::Stone { for p in m.p { self.im[p as usize] = 0.0; } }
        }
        let steps = 2600;
        for s in 0..steps {
            for i in 0..start.len() {
                self.prev[i] = self.pos[i];
                if self.im[i] > 0.0 {
                    self.vel[i].y -= (GRAVITY + load[i]) as f64 * h;
                    self.pos[i] += self.vel[i] * h;
                }
            }
            self.solve(h, -99.0, true);
            for i in 0..start.len() { self.vel[i] = (self.pos[i] - self.prev[i]) / h * 0.990; }
            if s > steps - 800 {
                for q in &mut self.b.pins { q.carried += q.force / 799.0; }
                for m in &mut self.b.members { m.carried += m.squeeze / 799.0; m.bent_still += m.bent / 799.0; }
            }
        }
        let sag = start.iter().zip(&self.pos).map(|(a, b)| a.y - b.y).fold(0.0f64, f64::max);
        let top = self.b.pins.iter().map(|q| q.carried).fold(0.0f32, f32::max);
        let total: f32 = self.b.mass.iter().sum();
        println!("weighed: {:.0} t of iron and ice, most loaded joint {:.0} kN, largest sag {:.3} m", total / 1000.0, top / 1000.0, sag);
        self.pos = start.clone();
        self.prev = start;
        for v in &mut self.vel { *v = DVec3::ZERO; }
        for v in &mut self.im { *v = 0.0; }
        for a in &mut self.awake { *a = false; }
        for q in &mut self.b.pins { q.force = q.carried; }
        for (i, m) in self.b.members.iter_mut().enumerate() {
            m.squeeze = m.carried;
            let mut g = Rng::new(i as u32, 31);
            // long thin pieces fold sooner. The numbers follow Euler: stiffness over length squared
            let (w, hh, ..) = m.kind.spec();
            let slender = 2.4e11 * (w * hh * hh * hh * 0.012) / (m.len * m.len) * 9.87;
            let weak = g.r(0.35, 1.3);
            m.yield_at = (slender * weak).max(12e3).max(0.0);
            if matches!(m.kind, Kind::Leg) { m.yield_at = m.carried.max(150e3) * g.r(0.5, 1.7); }
            if matches!(m.kind, Kind::Sleeper | Kind::Stone) { m.yield_at = 1e12; }
            if m.kind == Kind::Rail { m.yield_at = if start_x(m, &self.pos) > 169.0 { 1e12 } else { 330e3 }; }
            m.least = 1.0 - 0.5 * g.f() * g.f() - 0.04;
            // bending: how much sideways push at its middle it takes before it folds
            m.bend_at = (4.0 * 2.2e8 * (w * hh * hh * 0.22) / m.len * weak).max(3.0 * m.bent_still).max(12e3);
            if matches!(m.kind, Kind::Stone) || m.yield_at > 9e11 { m.bend_at = 1e12; }
        }
    }
    fn find_pairs(&mut self) {
        const C: f64 = 5.0;
        let pos = &self.pos;
        let mut cells: Vec<(u64, u32)> = vec![];
        let mut boxes: Vec<(IVec3, IVec3)> = vec![(IVec3::ZERO, IVec3::ZERO); self.b.members.len()];
        for (i, m) in self.b.members.iter().enumerate() {
            let c = pos[m.p[1] as usize];
            if !self.awake[i] && !(m.kind != Kind::Hand) { continue; }
            let _ = c;
            let (a, b) = (pos[m.p[0] as usize], pos[m.p[2] as usize]);
            let e = DVec3::splat(m.radius as f64 + 0.2);
            let lo = ((a.min(b).min(c) - e) / C).floor().as_ivec3();
            let hi = ((a.max(b).max(c) + e) / C).floor().as_ivec3();
            boxes[i] = (lo, hi);
            for x in lo.x..=hi.x { for y in lo.y..=hi.y { for z in lo.z..=hi.z {
                cells.push((((x + 512) as u64) << 40 | ((y + 512) as u64) << 20 | (z + 512) as u64, i as u32));
            } } }
        }
        cells.sort_unstable();
        self.pairs.clear();
        let mut s = 0;
        while s < cells.len() {
            let mut e = s;
            while e < cells.len() && cells[e].0 == cells[s].0 { e += 1; }
            for i in s..e { for j in i + 1..e {
                let (a, b) = (cells[i].1 as usize, cells[j].1 as usize);
                let mov = |k: usize| self.awake[k] && self.still[k] < 1.5;
                if !mov(a) && !mov(b) { continue; }
                // count each pair once: only in the first cell both share
                let lo = boxes[a].0.max(boxes[b].0);
                let key = ((lo.x + 512) as u64) << 40 | ((lo.y + 512) as u64) << 20 | (lo.z + 512) as u64;
                if key != cells[s].0 { continue; }
                let (ma, mb) = (&self.b.members[a], &self.b.members[b]);
                let g = |m: &Member, p: &Vec<DVec3>| (p[m.p[0] as usize], p[m.p[2] as usize]);
                let ((a0, a1), (b0, b1)) = (g(ma, pos), g(mb, pos));
                let r = (ma.radius + mb.radius) as f64;
                let (_, _, d) = closest(a0, a1, b0, b1);
                if d.length_squared() > (r + 0.7) * (r + 0.7) { continue; }
                // pieces that touch in the finished bridge are neighbours, not collisions
                let (ra, rb) = (&self.rest[a], &self.rest[b]);
                let (_, _, d) = closest(ra.0, ra.1, rb.0, rb.1);
                if d.length_squared() < (r + 0.15) * (r + 0.15) { continue; }
                self.pairs.push((a as u32, b as u32));
            } }
            s = e;
        }
    }
    fn collide(&mut self, h: f64) {
        for &(a, b) in &self.pairs {
            let (ma, mb) = (&self.b.members[a as usize], &self.b.members[b as usize]);
            let (pa, pb) = (ma.p.map(|i| i as usize), mb.p.map(|i| i as usize));
            let pos = &mut self.pos;
            let (s, t, d) = closest(pos[pa[0]], pos[pa[2]], pos[pb[0]], pos[pb[2]]);
            let r = (ma.radius + mb.radius) as f64;
            let l2 = d.length_squared();
            if l2 >= r * r || l2 < 1e-8 { continue; }
            let l = l2.sqrt();
            let n = d / l;
            let sh = |s: f64| if s < 0.5 { [1.0 - 2.0 * s, 2.0 * s, 0.0] } else { [0.0, 2.0 - 2.0 * s, 2.0 * s - 1.0] };
            let (wa, wb) = (sh(s), sh(t));
            let mut w = 0.0;
            for k in 0..3 { w += wa[k] * wa[k] * self.im[pa[k]] + wb[k] * wb[k] * self.im[pb[k]]; }
            if w == 0.0 { continue; }
            // stop them approaching; slide them apart without throwing them
            let mut vn = 0.0;
            for k in 0..3 { vn += wa[k] * self.vel[pa[k]].dot(n) - wb[k] * self.vel[pb[k]].dot(n); }
            let push = ((r - l) * 0.5).min(0.02);
            let live = push.min((-vn).max(0.0) * h * 1.15 + 0.10 * h);
            for (amount, both) in [(live / w, false), ((push - live) / w, true)] {
                for k in 0..3 {
                    let (da, db) = (n * (amount * wa[k] * self.im[pa[k]]), n * (amount * wb[k] * self.im[pb[k]]));
                    pos[pa[k]] += da;
                    pos[pb[k]] -= db;
                    if both { self.prev[pa[k]] += da; self.prev[pb[k]] -= db; }
                }
            }
        }
    }
    fn puff(&mut self, p: Vec3, v: Vec3, r0: f32, r1: f32, life: f32, d: f32, drag: f32) {
        if self.puffs.len() < 14000 { self.puffs.push(Puff { p, v, r0, r1, age: 0.0, life, d, drag }); }
    }
    fn step(&mut self, t: f32, hf: f32, n: usize) {
        let h = hf as f64;
        // wake what the failure has reached
        if n % 4 == 0 {
            for i in 0..self.b.members.len() {
                if !self.awake[i] && t >= self.b.members[i].wake {
                    self.awake[i] = true;
                    for p in self.b.members[i].p {
                        let p = p as usize;
                        if !self.b.fixed[p] { self.im[p] = 1.0 / self.b.mass[p] as f64; }
                    }
                }
            }
            // a hub wakes with the first piece fixed to it
            for q in &self.b.pins {
                for (x, y) in [(q.a, q.b), (q.b, q.a)] {
                    let hub = y[0] as usize;
                    if y[0] == y[1] && self.im[hub] == 0.0 && !self.b.fixed[hub] && self.im[x[0] as usize] > 0.0 && !q.broken && t > q.weak_t - 0.5 {
                        self.im[hub] = 1.0 / self.b.mass[hub] as f64;
                    }
                }
            }
        }
        for i in 0..self.pos.len() {
            self.prev[i] = self.pos[i];
            if self.im[i] > 0.0 {
                self.vel[i].y -= GRAVITY as f64 * h;
                self.pos[i] += self.vel[i] * h;
            }
        }
        self.solve(h, t, false);
        // every joint that lets go throws off its frost
        for (i, big) in std::mem::take(&mut self.snaps) {
            if self.rng.f() < 0.55 {
                let (at, v) = (self.pos[i as usize].as_vec3(), self.vel[i as usize].as_vec3() * 0.4);
                let k = (big / 40e3).powf(0.3).min(1.4);
                let mut d = self.rng.dir();
                d.y = d.y * 0.7 + 0.5;
                let (sp, r1, l, dens) = (self.rng.r(1.0, 7.0) * k, self.rng.r(1.4, 3.6) * k, self.rng.r(1.6, 4.0), self.rng.r(0.25, 0.7));
                self.puff(at, v + d * sp, 0.35, r1, l, dens, 0.7);
            }
        }
        if n % 12 == 0 { self.find_pairs(); }
        if n % 2 == 0 { self.collide(h); }
        // ground, cliffs, the bank, the last carriage, the lens
        let cam = self.eye;
        for mi in 0..self.b.members.len() {
            if !self.awake[mi] { continue; }
            let (p, r, kind, len) = { let m = &self.b.members[mi]; (m.p, m.radius, m.kind, m.len) };
            let mut fast = 0.0f32;
            for i in p.map(|i| i as usize) {
                if self.im[i] == 0.0 { continue; }
                let q = self.pos[i].as_vec3();
                fast = fast.max(self.vel[i].length_squared() as f32);
                let mut hit = Vec3::ZERO;
                if q.y < -95.0 + r { hit = Vec3::Y; self.pos[i].y = (-95.0 + r) as f64; }
                let gone = t > BANK_GOES && q.x > 0.0 && q.z.abs() < 4.4 && q.y > -26.0;
                let wx = if gone { gone_x(q.y) } else if q.y > -9.0 && q.z.abs() < 5.0 { 180.1 } else { wall_x(q.y) };
                if q.x.abs() > wx && q.y < -0.6 {
                    if q.x > 0.0 && q.y > -3.0 && q.z.abs() < 4.5 && (!gone || q.x > BANK_EDGE + 0.4) {
                        let g = notch_y(q.x) + r - if kind == Kind::Stone { 0.45 } else if kind == Kind::Rail { 0.50 } else { 0.1 };
                        if q.y < g { self.pos[i].y = g as f64; hit = Vec3::Y * 0.5; }
                    } else {
                        let step = if t > BANK_GOES && q.x > 0.0 { (q.x.abs() - wx).min(0.01) } else { q.x.abs() - wx }; // eased out, so nothing is fired off the new rock face
                        self.pos[i].x = ((q.x.abs() - step) * q.x.signum()) as f64;
                        hit = vec3(-q.x.signum(), 0.2, 0.0);
                    }
                }
                if t > LAST_SPAN_DROP && q.x > 160.0 && q.z.abs() < 2.2 && q.y < 0.5 && kind != Kind::Stone {
                    if let Some(y) = self.car.under(t, q.x) {
                        let top = y - 0.12 - if kind == Kind::Rail { Kind::Rail.lift() } else { 0.0 };
                        if q.y > top { let d = (q.y - top).min(0.02); self.pos[i].y -= d as f64; }
                    }
                }
                if hit != Vec3::ZERO {
                    let v = self.vel[i].as_vec3();
                    let vn = -v.dot(hit.normalize());
                    // friction and a dead bounce
                    let slide = self.pos[i] - self.prev[i];
                    self.prev[i] += dvec3(slide.x, 0.0, slide.z) * 0.12;
                    if vn > 5.0 && t - self.hit_t[mi] > 0.25 {
                        self.hit_t[mi] = t;
                        let m = self.b.mass[i];
                        let big = (vn / 30.0).min(1.4) * (m / 700.0).powf(0.33).min(1.5);
                        let at = self.pos[i].as_vec3();
                        for _ in 0..if m > 500.0 { 2 } else { 1 } {
                            let mut d = self.rng.dir();
                            d.y = d.y.abs() * 1.3 + 0.35;
                            let sp = self.rng.r(5.0, 19.0) * big;
                            let (r1, life) = (self.rng.r(7.0, 14.0) * (0.5 + 0.5 * big), self.rng.r(6.0, 11.0));
                            self.puff(at, d * sp + vec3(0.0, 2.0, 0.0), 1.2 * big + 0.4, r1, life, 0.62 * big, 1.1);
                        }
                    }
                }
            }
            // the lens has a clear space around it
            let (a, b) = (self.pos[p[0] as usize].as_vec3(), self.pos[p[2] as usize].as_vec3());
            if (a - cam).length_squared() < (len + 3.0) * (len + 3.0) {
                let s = ((cam - a).dot(b - a) / (b - a).length_squared().max(1e-4)).clamp(0.0, 1.0);
                let d = a.lerp(b, s) - cam;
                let l = d.length().max(1e-3);
                if l < CAMERA_GUARD + r {
                    let k = (d / l * (CAMERA_GUARD + r - l).min(0.05)).as_dvec3();
                    for i in p.map(|i| i as usize) { if self.im[i] > 0.0 { self.pos[i] += k; self.prev[i] += k; } }
                }
            }
            // powder streams off everything that falls
            if fast > 30.0 && n % 24 == (mi % 24) && self.rng.f() < 0.030 * len / 8.0 {
                let (at, v) = (a.lerp(b, self.rng.f()), self.vel[p[1] as usize].as_vec3());
                let (r1, l, d) = (self.rng.r(2.0, 5.5), self.rng.r(2.5, 6.0), self.rng.r(0.15, 0.42));
                self.puff(at, v * 0.55, 0.5, r1, l, d, 0.9);
            }
            if fast < 0.12 && a.y < -90.0 { self.still[mi] += hf; } else if self.still[mi] < 1.5 { self.still[mi] = 0.0; }
            if self.still[mi] >= 1.5 { for i in p { self.im[i as usize] = 0.0; self.vel[i as usize] = DVec3::ZERO; } }
        }
        for i in 0..self.pos.len() {
            if self.im[i] > 0.0 {
                let mut v = (self.pos[i] - self.prev[i]) / h;
                // Strain let go by a breaking joint goes into cracks and heat, not into speed: pieces fall, they are not fired.
                let (old, dv) = (self.vel[i], v - self.vel[i]);
                let (a, cap) = (dv.length(), 650.0 * h);
                if a > cap && v.length_squared() > old.length_squared() { v = old + dv * (cap / a); }
                let s = v.length();
                // air, and a limit no falling thing here ever reaches
                self.vel[i] = v * (1.0 - 0.0016 * s * h) * if s > 60.0 { 60.0 / s } else { 1.0 };
            } else {
                self.pos[i] = self.prev[i];
                self.vel[i] = DVec3::ZERO;
            }
        }
        // the last rails bend and let go: the steel eats the spring-back, so a freed length drops instead of whipping up
        if t > LAST_SPAN_DROP {
            for m in &self.b.members {
                if m.kind == Kind::Rail { for p in m.p { let v = &mut self.vel[p as usize]; if self.pos[p as usize].x > 140.0 && v.y > 1.0 { v.y = 1.0; } } }
            }
        }
        // the two rails left hanging over the edge stop swinging: bent steel soaks it up at the hinges
        if t > 21.6 {
            for m in &self.b.members {
                if m.kind == Kind::Rail && m.yield_at > 9e11 { for p in m.p { self.vel[p as usize] *= 1.0 - 3.0 * h; } }
            }
        }
        self.soak();
    }
    /// Iron and frozen rivets do not ring like a bell: joints soak up the motion between the pieces they hold,
    /// and each member soaks up its own flexing. Momentum stays as it is.
    fn soak(&mut self) {
        let (vel, im) = (&mut self.vel, &self.im);
        for q in &self.b.pins {
            if q.broken || q.a[0] != q.a[1] || q.b[0] != q.b[1] { continue; }
            let (a, b) = (q.a[0] as usize, q.b[0] as usize);
            let w = im[a] + im[b];
            if w == 0.0 { continue; }
            let d = (vel[b] - vel[a]) * (0.30 / w);
            vel[a] += d * im[a];
            vel[b] -= d * im[b];
        }
        for (i, m) in self.b.members.iter().enumerate() {
            if !self.awake[i] { continue; }
            let [a, c, b] = m.p.map(|i| i as usize);
            let w = im[c] + 0.25 * (im[a] + im[b]);
            if w == 0.0 { continue; }
            let d = (vel[c] - (vel[a] + vel[b]) * 0.5) * (0.30 / w);
            vel[c] -= d * im[c];
            vel[a] += d * (0.5 * im[a]);
            vel[b] += d * (0.5 * im[b]);
        }
    }
    fn step_ice(&mut self, t: f32, h: f32) {
        let cam = self.eye;
        for k in 0..self.ice.len() {
            let src = &self.b.ice[k];
            let mi = src.member as usize;
            let state = self.ice[k].state;
            if state == 2 || (state == 0 && !self.awake[mi] && t < src.drop_t) { continue; }
            let long = src.size.y.max(src.size.x);
            if state == 0 {
                let m = &self.b.members[mi];
                let [a, c, b] = m.p.map(|i| i as usize);
                let (i, j, s) = if src.s < 0.5 { (a, c, src.s * 2.0) } else { (c, b, src.s * 2.0 - 1.0) };
                let q = Quat::from_rotation_arc(self.d0[mi], (self.pos[b] - self.pos[a]).as_vec3().normalize_or(self.d0[mi]));
                let mut g = Rng::new(k as u32, 51);
                let body = &mut self.ice[k];
                body.p = self.pos[i].as_vec3().lerp(self.pos[j].as_vec3(), s) + q * src.off;
                body.q = q * src.rot;
                if t >= src.drop_t {
                    body.state = 1;
                    body.v = self.vel[i].as_vec3().lerp(self.vel[j].as_vec3(), s) + g.dir() * vec3(0.9, 0.3, 0.9) + vec3(0.0, src.pop, 0.0);
                    body.w = g.dir() * g.r(0.3, 4.0) / (0.4 + long);
                    let (at, v) = (body.p, body.v);
                    if g.f() < 0.12 { self.puff(at, v, 0.2, g.r(0.8, 1.8), 2.2, 0.20, 0.6); }
                }
                continue;
            }
            let mut g = Rng::new(k as u32 ^ 0x5555, 52);
            let body = &mut self.ice[k];
            body.v.y -= GRAVITY * h;
            body.v *= 1.0 - 0.0035 * body.v.length() * h;
            body.p += body.v * h;
            body.q = (Quat::from_scaled_axis(body.w * h) * body.q).normalize();
            let d = body.p - cam;
            if d.length_squared() < 0.36 { body.p = cam + d.normalize_or(Vec3::Y) * 0.6; }
            let wx = if t > BANK_GOES && body.p.x > 0.0 && body.p.z.abs() < 4.4 && body.p.y > -26.0 { gone_x(body.p.y) } else { wall_x(body.p.y) };
            if body.p.x.abs() > wx && body.p.y < -1.0 { body.p.x = wx * body.p.x.signum(); body.v.x *= -0.2; }
            if body.p.y < -94.9 {
                body.p.y = -94.9;
                body.state = 2;
                body.scale = 0.55; // it bursts; what is left is a heap
                let at = body.p;
                if g.f() < 0.30 {
                    let mut d = g.dir();
                    d.y = d.y.abs() + 0.4;
                    let s = g.r(2.0, 8.0) * long.min(1.6);
                    let (r1, l) = (g.r(2.0, 5.5), g.r(3.0, 6.0));
                    self.puff(at, d * s, 0.5, r1, l, 0.40, 0.9);
                }
            }
        }
    }
    fn step_puffs(&mut self, t: f32, h: f32) {
        let wind = Vec3::from(WIND);
        // the wall of snow the last spans push up the east side of the gorge
        let (a, b, up) = DUST_WALL;
        if t > a && t < b {
            let k = (t - a) / (b - a);
            let n = (h * 520.0 * (1.0 - 0.45 * k)) as usize + if self.rng.f() < (h * 520.0 * (1.0 - 0.45 * k)).fract() { 1 } else { 0 };
            for _ in 0..n {
                let z = self.rng.r(-1.0, 1.0);
                let p = vec3(self.rng.r(112.0, 168.0), self.rng.r(-93.0, -70.0), z * self.rng.r(8.0, 62.0));
                let v = vec3(self.rng.r(-3.0, 13.0), up * self.rng.r(0.62, 1.0) * (1.0 - 0.28 * z.abs()), self.rng.r(-7.0, 7.0));
                let (r1, l) = (self.rng.r(11.0, 19.0), self.rng.r(8.0, 13.0));
                self.puff(p, v, 4.0, r1, l, 1.9, 3.4);
            }
        }
        for q in &mut self.puffs {
            q.age += h;
            let c = q.p * 0.07 + vec3(0.0, -t * 0.25, 0.0);
            let curl = vec3(noise(c) - 0.5, noise(c + 31.0) - 0.5, noise(c + 67.0) - 0.5) * 9.0;
            // each cloud drifts its own way across the gorge, and low down it surges outward along the river
            let own = ((q.r1 * 37.7).fract() - 0.5) * 13.0;
            let surge = q.p.z.signum() * 7.0 * smooth(-60.0, -92.0, q.p.y);
            let target = wind * smooth(-90.0, 0.0, q.p.y) + curl + vec3(own * 0.3, -0.8, own + surge);
            q.v += (target - q.v) * (h / q.drag);
            q.p += q.v * h;
            let r = q.r0 + (q.r1 - q.r0) * (1.0 - (-q.age / 1.7).exp());
            if q.p.y < -95.0 + 0.3 * r { q.p.y = -95.0 + 0.3 * r; q.v.y = q.v.y.abs() * 0.2; }
        }
        self.puffs.retain(|q| q.age < q.life);
    }
    fn write(&mut self, out: &mut impl Write, h: f32) {
        let _ = h;
        let mut buf: Vec<f32> = Vec::with_capacity(self.b.members.len() * 12);
        for (i, m) in self.b.members.iter().enumerate() {
            let [a, c, b] = m.p.map(|k| self.pos[k as usize].as_vec3());
            let d = (b - a).normalize_or(self.last_d[i]);
            self.up[i] = Quat::from_rotation_arc(self.last_d[i], d) * self.up[i];
            self.up[i] = (self.up[i] - d * self.up[i].dot(d)).normalize_or(d.any_orthonormal_vector());
            self.last_d[i] = d;
            let u = self.up[i];
            let [a, b, c] = [a, b, c].map(|p| p + u * m.kind.lift());
            buf.extend_from_slice(&[a.x, a.y, a.z, u.x, c.x, c.y, c.z, u.y, b.x, b.y, b.z, u.z]);
        }
        out.write_all(bytemuck::cast_slice(&buf)).unwrap();
        buf.clear();
        for i in &self.ice { buf.extend_from_slice(&[i.p.x, i.p.y, i.p.z, i.scale, i.q.x, i.q.y, i.q.z, i.q.w]); }
        out.write_all(bytemuck::cast_slice(&buf)).unwrap();
        out.write_all(&(self.puffs.len() as u32).to_le_bytes()).unwrap();
        buf.clear();
        for q in &self.puffs {
            let k = 1.0 - (-q.age / 1.7).exp();
            let r = q.r0 + (q.r1 - q.r0) * k;
            // the same powder in a bigger ball gets thinner, and it fades out at the end
            let d = q.d * (q.r1 / r).powf(0.6).min(3.0) * smooth(0.0, 0.12, q.age) * (1.0 - smooth(q.life * 0.45, q.life, q.age));
            buf.extend_from_slice(&[q.p.x, q.p.y, q.p.z, r, d]);
        }
        out.write_all(bytemuck::cast_slice(&buf)).unwrap();
    }
    pub fn run(mut self) {
        let clock = std::time::Instant::now();
        self.rest = self.b.members.iter().map(|m| (self.pos[m.p[0] as usize], self.pos[m.p[2] as usize])).collect();
        self.weigh();
        let (m, i, j) = self.counts();
        println!("simulating {m} iron members, {i} pieces of ice, {j} joints");
        let mut out = BufWriter::with_capacity(1 << 22, File::create(CACHE).unwrap());
        out.write_all(bytemuck::cast_slice(&[m as u32, i as u32, (FRAMES * SNAPS) as u32 + 1, 0u32])).unwrap();
        for (k, q) in self.b.members.iter().enumerate() {
            let (w, h, ..) = q.kind.spec();
            out.write_all(bytemuck::cast_slice(&[w, h, q.kind as u32 as f32, (hash(k as u32) % 1000) as f32])).unwrap();
        }
        for (k, q) in self.b.ice.iter().enumerate() {
            out.write_all(bytemuck::cast_slice(&[q.size.x, q.size.y, q.size.z, (hash(k as u32) % 1000) as f32])).unwrap();
        }
        let icicles = self.b.ice.iter().filter(|q| q.icicle).count() as u32;
        out.write_all(&icicles.to_le_bytes()).unwrap();
        let h = 1.0 / (FPS * SUBSTEPS as f32);
        let pre = (PREROLL * FPS) as i32;
        let mut n = 0usize;
        for f in -pre..=FRAMES as i32 {
            if f == FRAMES as i32 { self.write(&mut out, h); break; }
            let t0 = f as f32 / FPS;
            for s in 0..SUBSTEPS {
                let t = t0 + s as f32 * h;
                if f >= 0 && s % (SUBSTEPS / SNAPS) == 0 { self.write(&mut out, h); }
                self.eye = self.cam.clean(screen(t)).pos;
                self.step(t, h, n);
                if n % 6 == 0 { self.step_ice(t, h * 6.0); }
                if n % 15 == 0 { self.step_puffs(t, h * 15.0); }
                n += 1;
            }
            if f % 24 == 0 && f >= 0 {
                let low = |k: Kind| self.b.members.iter().enumerate().filter(|(i, m)| m.kind == k && self.awake[*i]).count();
                let fast = self.b.members.iter().filter(|m| self.vel[m.p[1] as usize].length() > 45.0).count();
                let high = (0..self.pos.len()).filter(|i| self.im[*i] > 0.0 && self.pos[*i].y > 2.0).count();
                let up = self.b.members.iter().map(|m| self.vel[m.p[1] as usize].y).fold(0.0, f64::max);
                print!("up {up:.1} fast {fast} high {high} ");
                println!("t {:5.2}  front x {:6.1}  awake {:5}  broken joints {:5}  folded {:4}  pairs {:6}  puffs {:5}  ice falling {:5}  legs {:4}  {:.0}s", t0, front_x(t0), self.awake.iter().filter(|a| **a).count(), self.broken, self.folded, self.pairs.len(), self.puffs.len(), self.ice.iter().filter(|i| i.state == 1).count(), low(Kind::Leg), clock.elapsed().as_secs_f32());
            }
        }
        out.flush().unwrap();
        let nan = self.pos.iter().filter(|p| !p.is_finite()).count();
        println!("done in {:.1} s: {} of {} joints broke, {} members folded, {} bad numbers", clock.elapsed().as_secs_f32(), self.broken, j, self.folded, nan);
    }
}
