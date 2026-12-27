//! A small modelling kit: boxes, tubes, lathes, extrusions, and a surface extractor for sculpted shapes.
use glam::*;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vtx {
    pub p: [f32; 3],
    pub n: [f32; 3],
    pub c: u32, // r g b, material
    pub b: u32, // part 0 (12 bits), part 1 (12 bits), share of part 1 (8 bits)
}
#[derive(Clone, Copy, PartialEq)]
#[repr(u32)]
pub enum Mat {
    Clay = 0,
    Ground = 1, // rock where it is steep, snow where it is flat
    Paint = 2,  // engine and carriages: slight shine, frost on top
    Glow = 3,   // gives light
    Window = 4,
    Skin = 5,
    Hair = 6,
    Eye = 7,
    River = 8,
    Pine = 9,
    Cloth = 10,
    Metal = 11,
}
pub struct Mesh {
    pub v: Vec<Vtx>,
    pub i: Vec<u32>,
    pub col: [f32; 3],
    pub mat: Mat,
    pub part: u32,
    pub xf: Affine3A,
}
pub fn pack(col: [f32; 3], mat: Mat) -> u32 {
    let q = |x: f32| (x.clamp(0.0, 1.0) * 255.0) as u32;
    q(col[0]) | q(col[1]) << 8 | q(col[2]) << 16 | (mat as u32) << 24
}
pub fn bind(p0: u32, p1: u32, w: f32) -> u32 {
    p0 | p1 << 12 | ((w.clamp(0.0, 1.0) * 255.0) as u32) << 24
}
impl Mesh {
    pub fn new() -> Self {
        Mesh { v: vec![], i: vec![], col: [0.5; 3], mat: Mat::Clay, part: 0, xf: Affine3A::IDENTITY }
    }
    pub fn paint(&mut self, col: [f32; 3], mat: Mat) -> &mut Self {
        self.col = col;
        self.mat = mat;
        self
    }
    pub fn vert(&mut self, p: Vec3, n: Vec3) -> u32 {
        let (p, n) = (self.xf.transform_point3(p), self.xf.transform_vector3(n).normalize_or(Vec3::Y));
        self.v.push(Vtx { p: p.into(), n: n.into(), c: pack(self.col, self.mat), b: bind(self.part, 0, 0.0) });
        self.v.len() as u32 - 1
    }
    pub fn tri(&mut self, a: u32, b: u32, c: u32) {
        self.i.extend_from_slice(&[a, b, c]);
    }
    /// Flat four-sided face, corners in order.
    pub fn quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3) {
        let n = (b - a).cross(d - a).normalize_or((c - b).cross(d - b).normalize_or(Vec3::Y));
        let k = [a, b, c, d].map(|p| self.vert(p, n));
        self.tri(k[0], k[1], k[2]);
        self.tri(k[0], k[2], k[3]);
    }
    /// Box between two corners, with chamfered edges.
    pub fn cube(&mut self, lo: Vec3, hi: Vec3, bevel: f32) {
        let (c, h) = ((lo + hi) * 0.5, (hi - lo).abs() * 0.5);
        let b = bevel.min(h.min_element() * 0.9);
        for ax in 0..3 {
            for s in [-1.0f32, 1.0] {
                let (u, v) = ((ax + 1) % 3, (ax + 2) % 3);
                let mk = |su: f32, sv: f32| {
                    let mut p = Vec3::ZERO;
                    p[ax] = s * h[ax];
                    p[u] = su * (h[u] - b);
                    p[v] = sv * (h[v] - b);
                    c + p
                };
                let q = [mk(-s, -1.0), mk(s, -1.0), mk(s, 1.0), mk(-s, 1.0)];
                self.quad(q[0], q[1], q[2], q[3]);
                if b > 0.0 {
                    // chamfers toward the +u / -u neighbours
                    for t in [-1.0f32, 1.0] {
                        let mut p = [Vec3::ZERO; 4];
                        for (k, sv) in [(0, -1.0f32), (1, 1.0)] {
                            p[k][ax] = s * h[ax];
                            p[k][u] = t * (h[u] - b);
                            p[k][v] = sv * (h[v] - b);
                            p[3 - k][ax] = s * (h[ax] - b);
                            p[3 - k][u] = t * h[u];
                            p[3 - k][v] = sv * (h[v] - b);
                        }
                        let p = p.map(|q| c + q);
                        if s * t > 0.0 { self.quad(p[0], p[3], p[2], p[1]); } else { self.quad(p[0], p[1], p[2], p[3]); }
                    }
                }
            }
        }
    }
    /// Surface of revolution about the axis a->b. Profile: (distance along the axis, radius).
    pub fn lathe(&mut self, a: Vec3, dir: Vec3, prof: &[(f32, f32)], seg: usize) {
        let d = dir.normalize();
        let u = d.any_orthonormal_vector();
        let v = d.cross(u);
        for w in prof.windows(2) {
            let ((x0, r0), (x1, r1)) = (w[0], w[1]);
            let sl = vec2(x1 - x0, r1 - r0).normalize_or(Vec2::X);
            let mut ring = vec![];
            for k in 0..=seg {
                let t = k as f32 / seg as f32 * std::f32::consts::TAU;
                let o = u * t.cos() + v * t.sin();
                let n = o * sl.x - d * sl.y;
                ring.push((self.vert(a + d * x0 + o * r0, n), self.vert(a + d * x1 + o * r1, n)));
            }
            for k in 0..seg {
                let (p, q) = (ring[k], ring[k + 1]);
                self.tri(p.0, q.0, q.1);
                self.tri(p.0, q.1, p.1);
            }
        }
    }
    pub fn tube(&mut self, a: Vec3, b: Vec3, r: f32, seg: usize) {
        let l = a.distance(b);
        self.lathe(a, b - a, &[(0.0, 0.0), (0.0, r), (l, r), (l, 0.0)], seg);
    }
    pub fn ball(&mut self, c: Vec3, r: Vec3, seg: usize) {
        let n = seg / 2;
        let base = self.v.len() as u32;
        for i in 0..=n {
            for j in 0..=seg {
                let (t, f) = (i as f32 / n as f32 * std::f32::consts::PI, j as f32 / seg as f32 * std::f32::consts::TAU);
                let o = vec3(t.sin() * f.cos(), t.cos(), t.sin() * f.sin());
                self.vert(c + o * r, o / r);
            }
        }
        let w = seg as u32 + 1;
        for i in 0..n as u32 {
            for j in 0..seg as u32 {
                let a = base + i * w + j;
                self.tri(a, a + 1, a + w + 1);
                self.tri(a, a + w + 1, a + w);
            }
        }
    }
    /// Pushes an outline (in y,z) along x from x0 to x1.
    pub fn extrude(&mut self, prof: &[Vec2], x0: f32, x1: f32, closed: bool, caps: bool) {
        let n = prof.len();
        for k in 0..if closed { n } else { n - 1 } {
            let (a, b) = (prof[k], prof[(k + 1) % n]);
            self.quad(vec3(x0, a.x, a.y), vec3(x1, a.x, a.y), vec3(x1, b.x, b.y), vec3(x0, b.x, b.y));
        }
        if caps {
            let c = prof.iter().fold(Vec2::ZERO, |s, p| s + *p) / n as f32;
            for (x, s) in [(x0, -1.0f32), (x1, 1.0)] {
                let m = self.vert(vec3(x, c.x, c.y), Vec3::X * s);
                let ring: Vec<u32> = prof.iter().map(|p| self.vert(vec3(x, p.x, p.y), Vec3::X * s)).collect();
                for k in 0..n {
                    self.tri(m, ring[k], ring[(k + 1) % n]);
                }
            }
        }
    }
    /// Grid of points -> smooth surface.
    pub fn sheet(&mut self, nu: usize, nv: usize, f: impl Fn(usize, usize) -> Vec3, flip: bool) {
        let p: Vec<Vec3> = (0..nv).flat_map(|j| (0..nu).map(move |i| (i, j))).map(|(i, j)| f(i, j)).collect();
        let base = self.v.len() as u32;
        for j in 0..nv {
            for i in 0..nu {
                let g = |i: usize, j: usize| p[j * nu + i];
                let du = g((i + 1).min(nu - 1), j) - g(i.saturating_sub(1), j);
                let dv = g(i, (j + 1).min(nv - 1)) - g(i, j.saturating_sub(1));
                let n = du.cross(dv).normalize_or(Vec3::Y) * if flip { -1.0 } else { 1.0 };
                self.vert(g(i, j), n);
            }
        }
        for j in 0..nv as u32 - 1 {
            for i in 0..nu as u32 - 1 {
                let a = base + j * nu as u32 + i;
                self.tri(a, a + 1, a + nu as u32 + 1);
                self.tri(a, a + nu as u32 + 1, a + nu as u32);
            }
        }
    }
    /// Turns a sculpted shape (distance field) into a surface, `s` metres per cell. `col` paints each point.
    pub fn sculpt(&mut self, lo: Vec3, hi: Vec3, s: f32, d: impl Fn(Vec3) -> f32 + Sync, col: impl Fn(Vec3) -> ([f32; 3], Mat, u32)) {
        use rayon::prelude::*;
        let n = ((hi - lo) / s).ceil().as_uvec3() + 1;
        let (nx, ny, nz) = (n.x as usize, n.y as usize, n.z as usize);
        let at = |i: usize, j: usize, k: usize| lo + vec3(i as f32, j as f32, k as f32) * s;
        let g: Vec<f32> = (0..nx * ny * nz).into_par_iter().map(|q| d(at(q % nx, q / nx % ny, q / nx / ny))).collect();
        let id = |i: usize, j: usize, k: usize| i + nx * (j + ny * k);
        let mut cell = vec![u32::MAX; nx * ny * nz];
        for k in 0..nz - 1 {
            for j in 0..ny - 1 {
                for i in 0..nx - 1 {
                    let (mut sum, mut cnt) = (Vec3::ZERO, 0.0);
                    let c = |b: usize| (i + (b & 1), j + (b >> 1 & 1), k + (b >> 2));
                    for (a, b) in [(0, 1), (2, 3), (4, 5), (6, 7), (0, 2), (1, 3), (4, 6), (5, 7), (0, 4), (1, 5), (2, 6), (3, 7)] {
                        let (ca, cb) = (c(a), c(b));
                        let (da, db) = (g[id(ca.0, ca.1, ca.2)], g[id(cb.0, cb.1, cb.2)]);
                        if (da < 0.0) != (db < 0.0) {
                            sum += at(ca.0, ca.1, ca.2).lerp(at(cb.0, cb.1, cb.2), da / (da - db));
                            cnt += 1.0;
                        }
                    }
                    if cnt > 0.0 {
                        let mut p = sum / cnt;
                        let e = s * 0.5;
                        let grad = |p: Vec3| vec3(d(p + Vec3::X * e) - d(p - Vec3::X * e), d(p + Vec3::Y * e) - d(p - Vec3::Y * e), d(p + Vec3::Z * e) - d(p - Vec3::Z * e)).normalize_or(Vec3::Y);
                        p -= grad(p) * d(p).clamp(-s, s) * 0.8;
                        let (c3, m, b) = col(p);
                        let v = self.vert(p, grad(p));
                        self.v[v as usize].c = pack(c3, m);
                        self.v[v as usize].b = b;
                        cell[id(i, j, k)] = v;
                    }
                }
            }
        }
        for k in 1..nz - 1 {
            for j in 1..ny - 1 {
                for i in 1..nx - 1 {
                    let a = g[id(i, j, k)] < 0.0;
                    let mut face = |o: [usize; 4], b: bool| {
                        if a != b {
                            let q = o.map(|x| cell[x]);
                            if q.contains(&u32::MAX) { return; }
                            self.tri(q[0], q[1], q[2]);
                            self.tri(q[0], q[2], q[3]);
                        }
                    };
                    face([id(i, j - 1, k - 1), id(i, j, k - 1), id(i, j, k), id(i, j - 1, k)], g[id(i + 1, j, k)] < 0.0);
                    face([id(i - 1, j, k - 1), id(i, j, k - 1), id(i, j, k), id(i - 1, j, k)], g[id(i, j + 1, k)] < 0.0);
                    face([id(i - 1, j - 1, k), id(i, j - 1, k), id(i, j, k), id(i - 1, j, k)], g[id(i, j, k + 1)] < 0.0);
                }
            }
        }
    }
}
