//! Builds the viaduct: every member its own piece, every connection its own joint. Also hangs the ice on it.
use crate::film::*;
use crate::util::*;
use glam::*;
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Debug)]
#[repr(u32)]
pub enum Kind {
    Chord,
    Vertical,
    Diagonal,
    Lateral,
    FloorBeam,
    Stringer,
    Sleeper,
    Rail,
    Hand,
    Leg,
    PierBeam,
    PierDiag,
    Stone,
}
impl Kind {
    /// Sleepers and rails are solved in the plane of the girders and drawn this much higher, where they lie.
    pub fn lift(self) -> f32 {
        match self {
            Kind::Sleeper => 0.32,
            Kind::Rail => 0.535,
            _ => 0.0,
        }
    }
    /// width, height (m), kg per metre with its ice, least joint strength (N)
    pub fn spec(self) -> (f32, f32, f32, f32) {
        match self {
            Kind::Chord => (0.34, 0.40, 210.0, 60e3),
            Kind::Vertical => (0.26, 0.26, 110.0, 40e3),
            Kind::Diagonal => (0.24, 0.24, 100.0, 40e3),
            Kind::Lateral => (0.15, 0.15, 50.0, 15e3),
            Kind::FloorBeam => (0.30, 0.50, 170.0, 40e3),
            Kind::Stringer => (0.24, 0.42, 130.0, 30e3),
            Kind::Sleeper => (0.26, 0.20, 55.0, 7e3),
            Kind::Rail => (0.10, 0.17, 60.0, 45e3),
            Kind::Hand => (0.07, 0.07, 16.0, 2.5e3),
            Kind::Leg => (0.46, 0.46, 300.0, 120e3),
            Kind::PierBeam => (0.30, 0.34, 120.0, 40e3),
            Kind::PierDiag => (0.20, 0.20, 80.0, 30e3),
            Kind::Stone => (0.84, 0.80, 1700.0, 1e3),
        }
    }
}
pub struct Member {
    pub p: [u32; 3], // particles: end, middle, end
    pub len: f32,
    pub kind: Kind,
    pub wake: f32,  // when the failure reaches it
    pub half: [f32; 2], // rest length of the halves
    pub rest: f32,  // rest length end to end (gets shorter when it buckles)
    pub squeeze: f32, // smoothed push along the member (N)
    pub carried: f32, // what it carried standing still (N)
    pub acc: f64,     // push along it, added up over one step
    pub acc_b: DVec3, // push sideways, added up over one step
    pub bent: f32,    // smoothed sideways push at the middle (N)
    pub bent_still: f32,
    pub bend_at: f32, // it folds above this
    pub yield_at: f32, // it folds above this
    pub least: f32,    // how short it can get before it is a solid lump
    pub up: Vec3,
    pub radius: f32,
}
pub struct Pin {
    pub a: [u32; 2],
    pub wa: f32, // point A = a0*(1-wa) + a1*wa
    pub b: [u32; 2],
    pub wb: f32,
    pub rest: f32, // 0 = a pin, more = a short link
    pub force: f32,
    pub carried: f32,
    pub strength: f32,
    pub weak_t: f32,
    pub least: f32,
    pub u: f32,
    pub broken: bool,
    pub weigh: bool,
    pub acc: DVec3, // push added up over one step
}
/// Keeps two rail lengths in line until they are bent for good.
pub struct Bend {
    pub i: [u32; 2],
    pub rest: f32,
    pub pins: usize,
    pub floor: f32, // it cannot bend further than this
}
pub struct Ice {
    pub member: u32,
    pub s: f32,
    pub off: Vec3,
    pub icicle: bool,
    pub size: Vec3, // icicle: radius, length, radius. plate: half sizes
    pub rot: Quat,
    pub drop_t: f32,
    pub pop: f32,
}
#[derive(Default)]
pub struct Bridge {
    pub pos: Vec<Vec3>,
    pub mass: Vec<f32>,
    pub fixed: Vec<bool>,
    pub members: Vec<Member>,
    pub pins: Vec<Pin>,
    pub bends: Vec<Bend>,
    pub ice: Vec<Ice>,
    hubs: HashMap<(i32, i32, i32, i32), u32>,
    pin_x: Vec<(f32, u8, usize)>, // where each pin is, what it belongs to
}
impl Bridge {
    fn hub(&mut self, group: i32, p: Vec3, fixed: bool) -> u32 {
        let k = (group, (p.x * 50.0).round() as i32, (p.y * 50.0).round() as i32, (p.z * 50.0).round() as i32);
        if let Some(h) = self.hubs.get(&k) {
            return *h;
        }
        self.pos.push(p);
        self.mass.push(120.0);
        self.fixed.push(fixed);
        let id = self.pos.len() as u32 - 1;
        self.hubs.insert(k, id);
        id
    }
    fn free(&mut self, a: Vec3, b: Vec3, kind: Kind) -> usize {
        let len = a.distance(b);
        let (w, h, kgm, _) = kind.spec();
        let m = kgm * len;
        let base = self.pos.len() as u32;
        for (p, f) in [(a, 1.0 / 6.0), ((a + b) * 0.5, 2.0 / 3.0), (b, 1.0 / 6.0)] {
            self.pos.push(p);
            self.mass.push(m * f);
            self.fixed.push(false);
        }
        let d = (b - a) / len;
        let up = if d.y.abs() > 0.95 { Vec3::X } else { (Vec3::Y - d * d.y).normalize() };
        self.members.push(Member {
            p: [base, base + 1, base + 2],
            len,
            kind,
            wake: 1e9,
            half: [len * 0.5; 2],
            rest: len,
            squeeze: 0.0,
            carried: 0.0,
            acc: 0.0,
            acc_b: DVec3::ZERO,
            bent: 0.0,
            bent_still: 0.0,
            bend_at: 1e12,
            yield_at: 1e12,
            least: 0.5,
            up,
            radius: (w + h) * 0.25,
        });
        self.members.len() - 1
    }
    fn pin(&mut self, a: ([u32; 2], f32), b: ([u32; 2], f32), rest: f32, kind: Kind, class: u8, pier: usize) {
        let x = self.pos[a.0[0] as usize].lerp(self.pos[a.0[1] as usize], a.1).x;
        self.pins.push(Pin { a: a.0, wa: a.1, b: b.0, wb: b.1, rest, force: 0.0, carried: 0.0, strength: 1e12, weak_t: 1e9, least: kind.spec().3, u: 1.0, broken: false, weigh: kind != Kind::Hand, acc: DVec3::ZERO });
        self.pin_x.push((x, class, pier));
    }
    /// The two particles around a point at share s of a member.
    fn on(&self, m: usize, s: f32) -> ([u32; 2], f32) {
        let p = self.members[m].p;
        if s <= 0.5 { ([p[0], p[1]], s * 2.0) } else { ([p[1], p[2]], s * 2.0 - 1.0) }
    }
    fn between(&mut self, h0: u32, h1: u32, kind: Kind, class: u8, pier: usize) -> usize {
        let (a, b) = (self.pos[h0 as usize], self.pos[h1 as usize]);
        let m = self.free(a, b, kind);
        let p = self.members[m].p;
        self.pin(([p[0], p[0]], 0.0), ([h0, h0], 0.0), 0.0, kind, class, pier);
        self.pin(([p[2], p[2]], 0.0), ([h1, h1], 0.0), 0.0, kind, class, pier);
        m
    }
    fn link(&mut self, a: usize, sa: f32, b: usize, sb: f32, kind: Kind) {
        let (pa, pb) = (self.on(a, sa), self.on(b, sb));
        let at = |q: ([u32; 2], f32)| self.pos[q.0[0] as usize].lerp(self.pos[q.0[1] as usize], q.1);
        let d = at(pa).distance(at(pb));
        self.pin(pa, pb, if d < 0.02 { 0.0 } else { d }, kind, 0, 0);
    }

    pub fn build() -> Self {
        let mut s = Bridge::default();
        const TOP: f32 = -0.62; // top chord
        const BOT: f32 = -5.7; // bottom chord
        const ZT: f32 = 2.6; // the two trusses
        let stone_x0 = 180.0;
        let mut rails: [Vec<usize>; 2] = [vec![], vec![]];
        let mut sleepers: Vec<(f32, usize)> = vec![];
        for k in 0..12 {
            let g = 100 + k;
            let x0 = -180.0 + 30.0 * k as f32;
            let n = |s: &mut Self, i: i32, y: f32, z: f32| {
                // spans rest on the piers: end nodes at the bottom are tied to the pier tops below
                s.hub(g, vec3(x0 + 5.0 * i as f32 + if i == 0 { 0.25 } else if i == 6 { -0.25 } else { 0.0 }, y, z), false)
            };
            for z in [-ZT, ZT] {
                for i in 0..6 {
                    let (a, b) = (n(&mut s, i, TOP, z), n(&mut s, i + 1, TOP, z));
                    s.between(a, b, Kind::Chord, 0, 0);
                    let (c, d) = (n(&mut s, i, BOT, z), n(&mut s, i + 1, BOT, z));
                    s.between(c, d, Kind::Chord, 0, 0);
                    // diagonals lean toward the middle of the span, with light counters in the middle panels
                    if i < 3 { s.between(a, d, Kind::Diagonal, 0, 0); } else { s.between(c, b, Kind::Diagonal, 0, 0); }
                    if i == 2 { s.between(c, b, Kind::Lateral, 0, 0); }
                    if i == 3 { s.between(a, d, Kind::Lateral, 0, 0); }
                }
                for i in 0..7 {
                    let (a, b) = (n(&mut s, i, BOT, z), n(&mut s, i, TOP, z));
                    s.between(a, b, Kind::Vertical, 0, 0);
                }
            }
            let mut floor = vec![];
            for i in 0..7 {
                let (a, b) = (n(&mut s, i, TOP, -ZT), n(&mut s, i, TOP, ZT));
                floor.push(s.between(a, b, Kind::FloorBeam, 0, 0));
                let (c, d) = (n(&mut s, i, BOT, -ZT), n(&mut s, i, BOT, ZT));
                s.between(c, d, Kind::Lateral, 0, 0);
                s.between(c, b, Kind::Lateral, 0, 0);
                s.between(d, a, Kind::Lateral, 0, 0);
            }
            for i in 0..6 {
                for y in [TOP, BOT] {
                    let (a, b) = (n(&mut s, i, y, -ZT), n(&mut s, i + 1, y, ZT));
                    s.between(a, b, Kind::Lateral, 0, 0);
                    let (a, b) = (n(&mut s, i, y, ZT), n(&mut s, i + 1, y, -ZT));
                    s.between(a, b, Kind::Lateral, 0, 0);
                }
                let xa = { let h = n(&mut s, i, TOP, ZT); s.pos[h as usize].x };
                let xb = { let h = n(&mut s, i + 1, TOP, ZT); s.pos[h as usize].x };
                let mut st = [0; 2];
                for (q, z) in [-0.78f32, 0.78].into_iter().enumerate() {
                    let m = s.free(vec3(xa, TOP, z), vec3(xb, TOP, z), Kind::Stringer);
                    st[q] = m;
                    let u = (z + ZT) / (2.0 * ZT);
                    s.link(m, 0.0, floor[i as usize], u, Kind::Stringer);
                    s.link(m, 1.0, floor[i as usize + 1], u, Kind::Stringer);
                }
                for j in 0..6 {
                    let x = x0 + 5.0 * i as f32 + 0.42 + j as f32 * 0.833;
                    let m = s.free(vec3(x, TOP, -3.05), vec3(x, TOP, 3.05), Kind::Sleeper);
                    sleepers.push((x, m));
                    for (q, z) in [-0.78f32, 0.78].into_iter().enumerate() {
                        s.link(m, (z + 3.05) / 6.1, st[q], ((x - xa) / (xb - xa)).clamp(0.0, 1.0), Kind::Sleeper);
                    }
                }
            }
            // handrails
            for z in [-3.0f32, 3.0] {
                let mut posts = vec![];
                for i in 0..13 {
                    let x = x0 + 0.42 + 0.833 * (i as f32 * 2.95).round();
                    let (x, near) = *sleepers.iter().filter(|q| (q.0 - x).abs() < 0.5).next().unwrap();
                    let m = s.free(vec3(x, TOP, z), vec3(x, 0.95, z), Kind::Hand);
                    s.link(m, 0.0, near, (z + 3.05) / 6.1, Kind::Hand);
                    posts.push((x, m));
                }
                for w in posts.windows(2) {
                    for y in [0.95f32, 0.4] {
                        let m = s.free(vec3(w[0].0, y, z), vec3(w[1].0, y, z), Kind::Hand);
                        let sy = (y - TOP) / (0.95 - TOP);
                        s.link(m, 0.0, w[0].1, sy, Kind::Hand);
                        s.link(m, 1.0, w[1].1, sy, Kind::Hand);
                    }
                }
            }
        }
        // the first metres of the bank: stone bed that breaks away with the last span
        for i in 0..8 {
            let x = stone_x0 + 0.44 + 0.875 * i as f32;
            s.free(vec3(x, -0.78, -3.1), vec3(x, -0.78, 3.1), Kind::Stone);
        }
        // rails, 5 m lengths, running on into the bank
        for (q, z) in [-0.7175f32, 0.7175].into_iter().enumerate() {
            for i in 0..75 {
                let x = -180.0 + 5.0 * i as f32;
                let m = s.free(vec3(x, TOP, z), vec3(x + 5.0, TOP, z), Kind::Rail);
                if let Some(&l) = rails[q].last() {
                    s.link(l, 1.0, m, 0.0, Kind::Rail);
                    let pins = s.pins.len() - 1;
                    let i2 = [s.members[l].p[1], s.members[m].p[1]];
                    // the two ends that will stick out over the edge bend, but the steel holds
                    let floor = if x > 169.0 { if q == 0 { 4.995 } else { 4.982 } } else { 4.0 };
                    s.bends.push(Bend { i: i2, rest: 5.0, pins, floor });
                }
                for &(sx, sm) in sleepers.iter().filter(|q| q.0 > x && q.0 < x + 5.0).step_by(2) {
                    s.link(m, (sx - x) / 5.0, sm, (z + 3.05) / 6.1, Kind::Sleeper);
                }
                if x >= 185.0 {
                    for p in s.members[m].p { s.fixed[p as usize] = true; }
                }
                rails[q].push(m);
            }
        }
        // piers: 10 storeys, 4 legs, cross-braced on every side
        for k in 0..11usize {
            let g = 200 + k as i32;
            let xp = -150.0 + 30.0 * k as f32;
            let (y0, y1) = (-5.7f32, -92.6f32);
            const N: i32 = 10;
            const PORTAL: i32 = 1;
            let at = |lv: i32, c: usize| {
                let u = lv as f32 / N as f32;
                let (hx, hz) = (lerp(4.0, 7.0, u), lerp(3.0, 5.0, u));
                let sg = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)][c];
                vec3(xp + hx * sg.0, lerp(y0, y1, u), hz * sg.1)
            };
            for lv in 0..=N {
                let h: Vec<u32> = (0..4).map(|c| s.hub(g, at(lv, c), lv == N)).collect();
                if lv < N {
                    let beam: Vec<usize> = (0..4).map(|c| s.between(h[c], h[(c + 1) % 4], Kind::PierBeam, 1, k)).collect();
                    s.between(h[0], h[2], Kind::Lateral, 1, k);
                    s.between(h[1], h[3], Kind::Lateral, 1, k);
                    let l: Vec<u32> = (0..4).map(|c| s.hub(g, at(lv + 1, c), lv + 1 == N)).collect();
                    let leg: Vec<usize> = (0..4).map(|c| s.between(h[c], l[c], Kind::Leg, 1, k)).collect();
                    for c in 0..4 {
                        // the second storey is an open portal along the line of the bridge, with knee braces: the camera flies through it
                        if lv == PORTAL && c % 2 == 1 {
                            for (lg, sb) in [(leg[c], 0.28f32), (leg[(c + 1) % 4], 0.72)] {
                                let at = |s: &Self, m: usize, u: f32| s.pos[s.members[m].p[0] as usize].lerp(s.pos[s.members[m].p[2] as usize], u);
                                let (a, b) = (at(&s, lg, 0.36), at(&s, beam[c], sb));
                                let m = s.free(a, b, Kind::PierDiag);
                                for (sm, o, u) in [(0.0, lg, 0.36), (1.0, beam[c], sb)] {
                                    let (pa, pb) = (s.on(m, sm), s.on(o, u));
                                    s.pin(pa, pb, 0.0, Kind::PierDiag, 1, k);
                                }
                            }
                            continue;
                        }
                        s.between(h[c], l[(c + 1) % 4], Kind::PierDiag, 1, k);
                        s.between(h[(c + 1) % 4], l[c], Kind::PierDiag, 1, k);
                    }
                }
            }
            // cap beams that carry the spans' ends
            for z in [-ZT, ZT] {
                let sz = (z + 3.0) / 6.0;
                let top: Vec<u32> = (0..4).map(|c| s.hub(g, at(0, c), false)).collect();
                // members made in order: beams 0-1, 1-2, 2-3, 3-0. The cross beams at x -4 and +4 carry a girder on each truss line
                let a = s.free(vec3(xp - 4.0, y0, z), vec3(xp + 4.0, y0, z), Kind::Chord);
                let p = s.members[a].p;
                let west = if z < 0.0 { ([top[0], top[3]], sz) } else { ([top[0], top[3]], sz) };
                let east = ([top[1], top[2]], sz);
                s.pin(([p[0], p[0]], 0.0), west, 0.0, Kind::Chord, 1, k);
                s.pin(([p[2], p[2]], 0.0), east, 0.0, Kind::Chord, 1, k);
                for (span, i) in [(k as i32, 6), (k as i32 + 1, 0)] {
                    let hx = -180.0 + 30.0 * span as f32 + 5.0 * i as f32 + if i == 0 { 0.25 } else { -0.25 };
                    let h = s.hub(100 + span, vec3(hx, BOT, z), false);
                    let q = s.on(a, (hx - (xp - 4.0)) / 8.0);
                    s.pin(([h, h], 0.0), q, 0.0, Kind::Chord, 0, k);
                }
            }
        }
        // bearings in the rock at both ends
        for (span, i) in [(0, 0), (11, 6)] {
            for z in [-ZT, ZT] {
                for y in [BOT, TOP] {
                    let p = vec3(-180.0 + 30.0 * span as f32 + 5.0 * i as f32 + if i == 0 { 0.25 } else { -0.25 }, y, z);
                    let h = s.hub(100 + span, p, false);
                    let f = s.hub(300, p, true);
                    s.pin(([h, h], 0.0), ([f, f], 0.0), 0.0, Kind::Chord, 0, 0);
                }
            }
        }
        s.clock();
        s.hang_ice();
        s
    }

    /// Where and when it starts to fail. After this, only the physics decides.
    fn clock(&mut self) {
        let when = |x: f32| -> f32 { if x > 150.5 { LAST_SPAN_DROP } else { front_t(x.max(-180.0)) } };
        for (i, m) in self.members.iter_mut().enumerate() {
            let (a, b) = (self.pos[m.p[0] as usize], self.pos[m.p[2] as usize]);
            let c = (a + b) * 0.5;
            let mut g = Rng::new(i as u32, 11);
            m.wake = match m.kind {
                Kind::Leg | Kind::PierBeam | Kind::PierDiag => 0.0, // set below with the pier
                Kind::Stone => BANK_GOES + 0.028 * (c.x - 180.0) + g.r(0.0, 0.03),
                Kind::Rail if a.x >= 169.0 => LAST_SPAN_DROP + 0.02,
                _ => when(a.x.min(b.x)) - 0.02,
            };
        }
        for i in 0..self.members.len() {
            // everything that belongs to a pier
            let (a, b, k) = { let m = &self.members[i]; (self.pos[m.p[0] as usize], self.pos[m.p[2] as usize], m.kind) };
            let c = (a + b) * 0.5;
            let is_pier = matches!(k, Kind::Leg | Kind::PierBeam | Kind::PierDiag) || c.y < -5.95;
            if !is_pier || k == Kind::Stone { continue; }
            let p = (((c.x + 150.0) / 30.0).round() as i32).clamp(0, 10) as usize;
            self.members[i].wake = pier_t(p, c);
        }
        for i in 0..self.pins.len() {
            let (x, class, k) = self.pin_x[i];
            let mut g = Rng::new(i as u32, 12);
            let q = &mut self.pins[i];
            let p = self.pos[q.a[0] as usize].lerp(self.pos[q.a[1] as usize], q.wa);
            q.weak_t = if class == 1 { pier_t(k, p) + g.r(0.0, 0.35) } else { when(x + g.r(-0.8, 0.8)) + g.r(0.0, 0.10) };
            q.u = if g.f() < WEAK_SHARE { g.r(0.05, 0.6) } else { g.r(SAFETY.0, SAFETY.1) };
            if class == 0 && p.x > 168.0 && q.least != Kind::Rail.spec().3 { q.u = q.u.min(0.05); } // nothing of the last span stays hanging on the lip
            if p.x > 171.0 && q.least == Kind::Rail.spec().3 { q.weak_t = 1e9; } // the last two rails hold to the rock
            if class == 0 && p.x > 179.0 && p.y < -0.5 && q.least != Kind::Rail.spec().3 { q.weak_t = when(180.0) + 0.30; q.u = 0.02; } // the last bearings go last
        }
    }

    fn hang_ice(&mut self) {
        let mut span: Vec<Vec<u32>> = vec![vec![]; 12];
        let mut pier: Vec<Vec<u32>> = vec![vec![]; 11];
        for (i, m) in self.members.iter().enumerate() {
            let c = self.pos[m.p[1] as usize];
            if m.kind == Kind::Stone || c.x > 180.0 { continue; }
            if c.y < -5.95 {
                pier[(((c.x + 150.0) / 30.0).round() as i32).clamp(0, 10) as usize].push(i as u32);
            } else {
                span[(((c.x + 180.0) / 30.0) as usize).min(11)].push(i as u32);
            }
        }
        let mut n = 0u32;
        let mut hang = |s: &mut Self, set: &Vec<u32>, icicle: bool, deck: bool| {
            let mut g = Rng::new(n, 21);
            n += 1;
            for _ in 0..40 {
                let mi = set[(g.f() * set.len() as f32) as usize % set.len()];
                let m = &s.members[mi as usize];
                let (a, b) = (s.pos[m.p[0] as usize], s.pos[m.p[2] as usize]);
                let flat = ((b - a) / m.len).y.abs() < 0.3;
                if icicle && (!flat || m.kind == Kind::Rail) { continue; }
                if m.kind == Kind::Rail && !icicle && g.f() < 0.6 { continue; }
                let u = if icicle && m.kind == Kind::Sleeper { if g.f() < 0.75 { g.r(0.90, 1.0) } else { g.r(0.0, 0.1) } } else { g.f() };
                let p = a.lerp(b, u);
                let (w, h, ..) = m.kind.spec();
                let lift = vec3(0.0, m.kind.lift(), 0.0);
                let (size, mut off, rot);
                if icicle {
                    let big = if c_low(p) { ICICLE_MAX } else { ICICLE_MAX * 0.55 };
                    let len = 0.25 + (big - 0.25) * g.f().powf(2.4);
                    let r = 0.035 + 0.045 * len.min(2.4) * g.r(0.7, 1.3);
                    size = vec3(r, len, r);
                    off = vec3(0.0, -h * 0.45, g.r(-0.3, 0.3) * w);
                    rot = Quat::from_rotation_y(g.r(0.0, 6.28));
                } else {
                    let top = flat && g.f() < 0.7;
                    let q = g.r(0.12, 0.42);
                    size = vec3(q * g.r(0.8, 1.8), g.r(0.03, 0.08), q.min(w * 1.6));
                    let d = (b - a) / m.len;
                    if top {
                        off = vec3(0.0, h * 0.5 + 0.03, 0.0);
                        rot = Quat::from_rotation_arc(Vec3::X, d);
                    } else {
                        let side = if g.f() < 0.5 { 1.0 } else { -1.0 };
                        let nn = d.cross(vec3(0.3, 0.2, side)).cross(d).normalize();
                        off = nn * (w * 0.5 + 0.03);
                        let zz = d.cross(nn).normalize();
                        rot = Quat::from_mat3(&Mat3::from_cols(d, nn, zz)).normalize();
                    }
                }
                off += lift;
                // it falls when the failure gets there, or earlier, when the train shakes it off
                let own = m.wake + g.r(0.0, 0.5);
                let mut drop_t = own;
                if g.f() < SHAKE_SHARE {
                    let ahead = if deck { g.r(-70.0, 34.0) } else { g.r(-95.0, 6.0) };
                    drop_t = drop_t.min((p.x - ahead - ENGINE_FRONT_AT_0) / TRAIN_SPEED);
                }
                let pop = if deck && p.y > -1.2 { g.r(0.6, 3.2) } else { g.r(0.0, 0.6) };
                s.ice.push(Ice { member: mi, s: u, off, icicle, size, rot, drop_t, pop });
                return;
            }
        };
        for k in 0..12 {
            for _ in 0..ICICLES_PER_SPAN { hang(self, &span[k], true, true); }
            for _ in 0..PLATES_PER_SPAN { hang(self, &span[k], false, true); }
        }
        for k in 0..11 {
            for i in 0..ICE_PER_PIER { hang(self, &pier[k], i % 5 < 3, false); }
        }
        self.ice.sort_by_key(|i| !i.icicle); // icicles first: the renderer draws the two shapes separately
    }
}
fn c_low(p: Vec3) -> bool {
    p.y < -4.0
}
/// When the failure reaches a point of pier k: from one side to the other, the lower part ahead of the deck.
fn pier_t(k: usize, p: Vec3) -> f32 {
    let xp = -150.0 + 30.0 * k as f32;
    let lean = PIER_LEAN[k];
    let last = k == 10; // it is left standing on its own after its spans have gone
    let top = if last { LAST_PIER_GOES + 0.4 } else { front_t(xp - 1.0) };
    let lead = if last { 0.35 } else { PIER_LEAD / 18.2 };
    let low = smooth(-9.0, -22.0, p.y);
    let side = (p.x - xp) / 7.0 * lean.0 + p.z / 5.0 * lean.1; // + = the side it falls toward goes first
    let t = top - lead * low - 0.32 * side + 0.12;
    t.max(FRONT[0].0 + 0.02)
}
