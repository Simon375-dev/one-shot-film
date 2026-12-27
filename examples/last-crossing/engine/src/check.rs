//! Measures the camera: how fast it moves and turns on every frame, and how close it comes to anything solid.
use crate::camera::*;
use crate::film::*;
use crate::render::Cache;
use crate::terrain;
use crate::train::*;
use crate::util::*;
use glam::*;

fn train_gap(p: Vec3, t: f32) -> f32 {
    // the engine is a lying cylinder, the rest are boxes
    let x = p.x - train_x(t);
    let bx = |x0: f32, x1: f32, y0: f32, y1: f32, z: f32| { let d = (vec3((x0 - x).max(x - x1), (y0 - p.y).max(p.y - y1), p.z.abs() - z)).max(Vec3::ZERO); d.length() };
    let mut g = bx(-11.0, 0.0, 0.1, 4.2, 1.45).min(bx(-14.0, -10.75, 0.1, 4.2, 1.6)).min(bx(-21.0, -14.0, 0.1, 3.5, 1.5));
    for k in 0..CARRIAGES { g = g.min(bx(car_front(k) - 16.0, car_front(k), 0.1, 4.2, 1.6)); }
    g
}
pub fn run() {
    let cam = CamPath::new();
    let mut cache = Cache::open();
    let size: Vec<[f32; 4]> = cache.beam_s.chunks_exact(16).map(bytemuck::pod_read_unaligned).collect();
    let mut rows = vec![];
    let sub = 4;
    let at = |i: i32| cam.at(i as f32 / FPS / sub as f32);
    let (mut worst_jump, mut worst_turn) = ((0.0f32, 0.0f32), (0.0f32, 0.0f32));
    for f in 0..FRAMES as i32 {
        let (mut v, mut a, mut w, mut dw) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
        let dt = 1.0 / FPS / sub as f32;
        for s in 0..sub {
            let i = f * sub + s;
            let c = [at((i - 1).max(0)), at(i.max(1)), at(i.max(1) + 1)];
            let (v0, v1) = ((c[1].pos - c[0].pos) / dt, (c[2].pos - c[1].pos) / dt);
            // how far the view turned: the bigger of how far the forward and the up arrows moved (rounding-safe for tiny angles)
            let turn = |a: &CamState, b: &CamState| a.fwd.distance(b.fwd).max(a.up.distance(b.up)).to_degrees();
            let (w0, w1) = (turn(&c[0], &c[1]) / dt, turn(&c[1], &c[2]) / dt);
            v = v.max(v1.length());
            a = a.max((v1 - v0).length() / dt);
            w = w.max(w1);
            dw = dw.max((w1 - w0).abs() / dt);
        }
        let t = f as f32 / FPS;
        let c = cam.at(t);
        let snap = cache.read((world(t) * FPS * SNAPS as f32) as usize);
        let b: Vec<[f32; 12]> = snap.beams.chunks_exact(48).map(bytemuck::pod_read_unaligned).collect();
        let nx = cache.read((world(t + 1.0 / FPS) * FPS * SNAPS as f32) as usize);
        let b2: Vec<[f32; 12]> = nx.beams.chunks_exact(48).map(bytemuck::pod_read_unaligned).collect();
        let mut gap = (1e9f32, 0usize);
        // six looks per frame, so a beam cannot slip past between two frames
        for s in 0..6 {
            let u = s as f32 / 6.0;
            let eye = cam.at((f as f32 + u) / FPS).pos;
            for (i, (m, n)) in b.iter().zip(&b2).enumerate() {
                let v = |k: usize| vec3(m[k], m[k + 1], m[k + 2]).lerp(vec3(n[k], n[k + 1], n[k + 2]), u);
                let (p, q, r) = (v(0), v(4), v(8));
                if q.distance_squared(eye) > 500.0 { continue; }
                for (p, q) in [(p, q), (q, r)] {
                    let k = ((eye - p).dot(q - p) / (q - p).length_squared().max(1e-6)).clamp(0.0, 1.0);
                    let d = p.lerp(q, k).distance(eye) - size[i][0].max(size[i][1]) * 0.6;
                    if d < gap.0 { gap = (d, i); }
                }
            }
        }
        let ground = if c.pos.x > 180.0 { c.pos.y - terrain::plateau(1.0, c.pos.x, c.pos.z) } else { c.pos.y + 95.0 };
        let tr = train_gap(c.pos, world(t));
        if a > worst_jump.0 { worst_jump = (a, t); }
        if dw > worst_turn.0 { worst_turn = (dw, t); }
        rows.push((f, t, c.pos, v, a, w, dw, gap.0, tr, ground, c.lens));
        let _ = gap.1;
    }
    println!("frame   time   position                 m/s   m/s2   deg/s  deg/s2  iron   train  ground  lens");
    for r in &rows {
        let close = r.7 < 0.8 || r.8 < 0.8 || r.9 < 0.8;
        if r.0 % 8 == 0 || close { println!("{:4} {:6.2}  {:7.1} {:6.1} {:6.1}  {:6.1} {:6.0} {:6.0} {:7.0}  {:5.2}  {:5.1}  {:5.1}  {:4.0} {}", r.0, r.1, r.2.x, r.2.y, r.2.z, r.3, r.4, r.5, r.6, r.7, r.8, r.9, r.10, if close { "  <-- close" } else { "" }); }
    }
    let m = |f: fn(&(i32, f32, Vec3, f32, f32, f32, f32, f32, f32, f32, f32)) -> f32| rows.iter().map(f).fold(f32::MAX, f32::min);
    let car = crate::carriage::Carriage::new();
    for k in 0..24 { let t = 20.2 + 0.2 * k as f32; println!("last carriage at {t:.1} s: rear x {:.1}, speed {:.1}, front, rear, roll, scrape, its height and x {:.2?}", train_x(t) - TRAIN_LEN, train_v(t), car.at(t)); }
    // the last carriage: how much of the picture it fills, and where its red lamp is (0..1)
    for k in 0..18 {
        let t = 20.6 + 0.2 * k as f32;
        let mut parts = [Mat4::IDENTITY; PARTS];
        pose(world(t), car.at(world(t)), &mut parts);
        let (b, c) = (parts[P_CAR as usize + 5 * (CARRIAGES - 1)], cam.at(t));
        let (inv, view, f) = (b.inverse(), c.view(), (c.fov_y() * 0.5).tan());
        let (o, right) = (inv.transform_point3(c.pos), c.fwd.cross(c.up));
        let mut n = 0;
        for i in 0..160 { for j in 0..90 {
            let (x, y) = ((i as f32 + 0.5) / 80.0 - 1.0, 1.0 - (j as f32 + 0.5) / 45.0);
            let d = inv.transform_vector3(c.fwd + right * x * f * 16.0 / 9.0 + c.up * y * f);
            let (p, q) = ((vec3(-16.0, 0.45, -1.55) - o) / d, (vec3(0.0, 4.0, 1.55) - o) / d);
            let (near, far) = (p.min(q).max_element(), p.max(q).min_element());
            if near < far && far > 0.0 { n += 1; }
        } }
        let q = view.transform_point3(b.transform_point3(vec3(-16.2, 1.62, 1.12)));
        println!("carriage at {t:.1} s: fills {:.0} % of the picture, red lamp at {:.2}, {:.2}", n as f32 / 144.0, 0.5 + 0.5 * q.x / -q.z / f / (16.0 / 9.0), 0.5 - 0.5 * q.y / -q.z / f);
    }
    // the driver's look: how far his face is turned from the lens, and where it is in the picture (0..1)
    for k in 0..15 {
        let t = 14.2 + 0.2 * k as f32;
        let mut parts = [Mat4::IDENTITY; PARTS];
        pose(world(t), car.at(world(t)), &mut parts);
        crate::driver::pose(world(t), parts[P_ENGINE as usize], &mut parts);
        let (h, c) = (parts[P_MAN as usize + 3], cam.at(t));
        let p = h.transform_point3(Vec3::ZERO);
        let q = c.view().transform_point3(p);
        let f = (c.fov_y() * 0.5).tan();
        println!("driver at {t:.1} s: {:.2} m from the lens, face {:.0} degrees off it, at {:.2}, {:.2} of the picture", p.distance(c.pos), h.transform_vector3(Vec3::X).normalize().angle_between(c.pos - p).to_degrees(), 0.5 + 0.5 * q.x / -q.z / f / (16.0 / 9.0), 0.5 - 0.5 * q.y / -q.z / f);
    }
    let (d, s) = crate::debris::Debris::new(&cam).closest(&cam);
    println!("the girder of the slow motion comes within {d:.2} m of the lens at {s:.2} s");
    println!("closest: iron {:.2} m, train {:.2} m, ground {:.2} m", m(|r| r.7), m(|r| r.8), m(|r| r.9));
    println!("hardest push {:.0} m/s2 at {:.2} s, hardest turn change {:.0} deg/s2 at {:.2} s", worst_jump.0, worst_jump.1, worst_turn.0, worst_turn.1);
}
/// The two clocks side by side, with the tail of the train, its engine and the failing front.
pub fn clock() {
    for k in 0..=60 {
        let t = k as f32 * 0.5;
        let w = world(t);
        println!("screen {t:5.2}  world {w:6.3}  pace {:.2}  engine {:6.1}  tail {:6.1}  front {:6.1}", if t < PACE[0].0 { 1.0 } else { table(&PACE, t) }, train_x(w), train_x(w) - TRAIN_LEN, front_x(w));
    }
}
