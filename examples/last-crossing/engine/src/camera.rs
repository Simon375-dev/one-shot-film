//! The one camera path: film.rs points -> one smooth curve for position, direction and lens.
use crate::film::*;
use crate::util::*;
use glam::*;

pub struct CamPath {
    one: Part,
    two: Part,
}
struct Part {
    x: Spline,
    y: Spline,
    z: Spline,
    yaw: Spline,
    pitch: Spline,
    lens: Spline,
    roll: Spline,
}
#[derive(Clone, Copy)]
pub struct CamState {
    pub pos: Vec3,
    pub fwd: Vec3,
    pub up: Vec3,
    pub lens: f32,
}
impl CamState {
    pub fn fov_y(&self) -> f32 {
        2.0 * (36.0 * HEIGHT as f32 / WIDTH as f32 / 2.0 / self.lens).atan()
    }
    pub fn view(&self) -> Mat4 {
        Mat4::look_to_rh(self.pos, self.fwd, self.up)
    }
}
impl CamPath {
    pub fn new() -> Self {
        let one = Part::new(CAMERA_ONE, None);
        let two = Part::new(CAMERA_TWO, Some(&one));
        CamPath { one, two }
    }
    /// The path without the hand-held movement.
    pub fn clean(&self, t: f32) -> CamState {
        if t < CAMERA_JOIN { self.one.clean(t) } else { self.two.clean(t) }
    }
    pub fn at(&self, t: f32) -> CamState {
        let mut c = self.clean(t);
        // the bridge trembles as the train passes, the lip as the carriage is hauled over it
        let near = |a: f32, b: f32, w: f32| smooth(a - w, a, t) * (1.0 - smooth(b, b + w, t));
        let amp = CAMERA_SHAKE * (0.10 + 1.0 * near(1.3, 5.2, 0.9) + 0.5 * near(6.0, 13.0, 1.0) + 0.05 * near(14.0, 17.0, 0.5) + 0.8 * near(20.7, 23.0, 0.6) + 0.5 * near(23.6, 24.8, 0.6));
        let n = |s: f32, f: f32| (fbm(vec3(t * f, s, 0.5), 2) - 0.5) * 2.0;
        c.pos += amp * vec3(0.4 * n(1.0, 5.0), n(2.0, 6.0), 0.7 * n(3.0, 5.0));
        let right = c.fwd.cross(c.up);
        c.fwd = (c.fwd + amp * 0.45 * (right * n(4.0, 5.0) + c.up * n(5.0, 6.0))).normalize();
        c
    }
}
impl Part {
    /// `before`: the part this one grows out of. Its last moments are the new curve's first points, so nothing jumps at the join.
    fn new(points: &[Cam], before: Option<&Part>) -> Self {
        let mut t = vec![];
        let mut c: [Vec<f32>; 7] = Default::default();
        let mut last = 0.0f32;
        let mut d0 = [-10.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
        if let Some(b) = before {
            let all = [&b.x, &b.y, &b.z, &b.yaw, &b.pitch, &b.lens, &b.roll];
            for k in 0..3 {
                let s = CAMERA_JOIN - 0.3 + 0.15 * k as f32;
                t.push(s);
                for (a, v) in c.iter_mut().zip(all) { a.push(v.at(s)); }
                if k == 0 { d0 = all.map(|v| (v.at(s + 0.01) - v.at(s - 0.01)) / 0.02); }
            }
            last = c[3][2];
        }
        // while it rides with the train, extra points hold it there between the ones in film.rs
        let mut keys: Vec<Cam> = vec![];
        let mix = |a: [f32; 3], b: [f32; 3], u: f32| std::array::from_fn(|i| lerp(a[i], b[i], u));
        for (i, k) in points.iter().enumerate() {
            keys.push(Cam { ..*k });
            if let Some(n) = points.get(i + 1) {
                if k.from == From::Train && n.from == From::Train && n.t - k.t > 1.0 {
                    let m = ((n.t - k.t) / 0.3).round();
                    for j in 1..m as i32 {
                        let u = j as f32 / m;
                        keys.push(Cam { t: lerp(k.t, n.t, u), from: From::Train, at: mix(k.at, n.at, u), look: mix(k.look, n.look, u), lens: lerp(k.lens, n.lens, u), roll: lerp(k.roll, n.roll, u) });
                    }
                }
            }
        }
        for (i, k) in keys.iter().enumerate() {
            let off = if k.from == From::Train { train_x(world(k.t)) } else { 0.0 };
            let p = Vec3::from(k.at) + vec3(off, 0.0, 0.0);
            let d = (Vec3::from(k.look) + vec3(off, 0.0, 0.0) - p).normalize();
            // yaw 0 = east, 90 = toward -z, 180 = west; unwrapped so it never spins the long way
            let mut yaw = (-d.z).atan2(d.x);
            if i == 0 && before.is_none() && yaw < 0.0 {
                yaw += std::f32::consts::TAU;
            }
            if i > 0 || before.is_some() {
                while yaw - last > std::f32::consts::PI {
                    yaw -= std::f32::consts::TAU;
                }
                while yaw - last < -std::f32::consts::PI {
                    yaw += std::f32::consts::TAU;
                }
            }
            last = yaw;
            t.push(k.t);
            for (a, v) in c.iter_mut().zip([p.x, p.y, p.z, yaw, d.y.asin(), k.lens, k.roll.to_radians()]) {
                a.push(v);
            }
        }
        let mk = |v: &Vec<f32>, d0: f32| Spline::new(t.clone(), v.clone(), d0, 0.0);
        Part { x: mk(&c[0], d0[0]), y: mk(&c[1], d0[1]), z: mk(&c[2], d0[2]), yaw: mk(&c[3], d0[3]), pitch: mk(&c[4], d0[4]), lens: mk(&c[5], d0[5]), roll: mk(&c[6], d0[6]) }
    }
    fn clean(&self, t: f32) -> CamState {
        let (yaw, pitch, roll) = (self.yaw.at(t), self.pitch.at(t), self.roll.at(t));
        let fwd = vec3(yaw.cos() * pitch.cos(), pitch.sin(), -yaw.sin() * pitch.cos());
        let right = fwd.cross(Vec3::Y).normalize();
        let up = Quat::from_axis_angle(fwd, roll) * right.cross(fwd);
        CamState { pos: vec3(self.x.at(t), self.y.at(t), self.z.at(t)), fwd, up, lens: self.lens.at(t) }
    }
}
