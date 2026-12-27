//! What hangs around the lens in the slow motion: one torn girder that turns past, and rivets, shards and splinters.
//! These few pieces are placed by hand (free fall from a chosen spot); everything else in that shot is simulated.
use crate::camera::CamPath;
use crate::film::*;
use crate::mesh::*;
use crate::train::P_DEBRIS;
use crate::util::*;
use glam::*;

pub const BITS: usize = 90;
pub struct Debris {
    fly: Vec<(f32, Vec3, Vec3, Quat, Vec3)>, // world time, where it is then, speed then, how it lies then, spin
}
pub fn build(m: &mut Mesh) {
    // the girder: an I-beam with angle irons, rivets and old snow, torn off at one end
    m.part = P_DEBRIS;
    let l = HERO_LEN * 0.5;
    m.paint([0.17, 0.18, 0.205], Mat::Metal);
    m.cube(vec3(-l, 0.27, -0.19), vec3(l - 0.15, 0.31, 0.19), 0.008);
    m.cube(vec3(-l, -0.31, -0.19), vec3(l, -0.27, 0.19), 0.008);
    m.cube(vec3(-l, -0.27, -0.016), vec3(l - 0.35, 0.27, 0.016), 0.004);
    for s in [-1.0f32, 1.0] {
        for (a, b) in [(0.15f32, 0.27f32), (-0.27, -0.15)] { m.cube(vec3(-l, a, s * 0.03 - 0.014), vec3(l - 0.5, b, s * 0.03 + 0.014), 0.004); }
        for k in 0..7 { let x = -l + 0.4 + k as f32 * 0.8; if x < l - 0.5 { m.cube(vec3(x - 0.05, -0.27, s * 0.10 - 0.07), vec3(x + 0.05, 0.27, s * 0.10 + 0.07), 0.006); } }
        let mut x = -l + 0.1;
        while x < l - 0.55 {
            for y in [0.21f32, -0.21] { m.ball(vec3(x, y, s * 0.046), vec3(0.021, 0.021, 0.014), 8); }
            for y in [0.312f32, -0.312] { m.ball(vec3(x, y, s * 0.12), vec3(0.021, 0.013, 0.021), 8); }
            x += 0.16;
        }
    }
    let mut g = Rng::new(3, 95);
    for _ in 0..5 { let u = g.r(-l, -l + 0.5); m.cube(vec3(u - 0.4, -0.2 + g.r(0.0, 0.3), -0.012), vec3(u, -0.12 + g.r(0.0, 0.3), 0.012), 0.003); }
    m.paint([0.78, 0.84, 0.91], Mat::Clay);
    for _ in 0..16 { let (x, z, a) = (g.r(-l + 0.2, l - 0.6), g.r(-0.09, 0.09), g.r(0.12, 0.45)); m.ball(vec3(x, 0.312, z), vec3(a, g.r(0.02, 0.05), g.r(0.05, 0.10)), 10); }
    for k in 0..BITS {
        m.part = P_DEBRIS + 1 + k as u32;
        let mut g = Rng::new(k as u32, 96);
        match k % 5 {
            0 | 1 => { // a rivet with its shank
                m.paint([0.20, 0.20, 0.22], Mat::Metal);
                m.ball(vec3(0.0, 0.03, 0.0), vec3(0.026, 0.020, 0.026), 10);
                m.tube(vec3(0.0, 0.03, 0.0), vec3(0.0, -g.r(0.03, 0.07), 0.0), 0.013, 8);
            }
            2 | 3 => { // ice
                m.paint([0.62, 0.74, 0.82], Mat::Metal);
                let r = g.r(0.03, 0.11);
                m.lathe(vec3(0.0, -r, 0.0), Vec3::Y, &[(0.0, 0.0), (r * 0.5, r * g.r(0.2, 0.5)), (r * 1.2, r * g.r(0.3, 0.6)), (r * 2.4, 0.0)], 5);
            }
            _ => { // a splinter of sleeper or plate
                m.paint([0.13, 0.115, 0.10], Mat::Clay);
                let (a, b) = (g.r(0.08, 0.28), g.r(0.012, 0.035));
                m.cube(vec3(-a, -b, -b * 0.6), vec3(a, b, b * 0.6), 0.004);
            }
        }
    }
    m.part = 0;
}
impl Debris {
    pub fn new(cam: &CamPath) -> Self {
        let c = cam.clean(HERO.0);
        let right = c.fwd.cross(c.up);
        let at = |o: [f32; 3]| c.pos + right * o[0] + c.up * o[1] + c.fwd * o[2];
        let dir = |o: [f32; 3]| right * o[0] + c.up * o[1] + c.fwd * o[2];
        let lie = Quat::from_mat3(&Mat3::from_cols(right, c.up, -c.fwd));
        let mut fly = vec![(world(HERO.0), at(HERO.1), Vec3::from(HERO.2), lie * Quat::from_euler(EulerRot::ZYX, HERO.3[0], HERO.3[1], HERO.3[2]), dir(HERO.4))];
        for k in 0..BITS {
            let mut g = Rng::new(k as u32, 97);
            let s = lerp(6.15, 7.95, (k as f32 + g.f()) / BITS as f32);
            let c = cam.clean(s);
            let right = c.fwd.cross(c.up);
            let far = g.r(0.9, 5.0);
            let p = c.pos + c.fwd * far + (right * g.r(-0.95, 0.95) + c.up * g.r(-0.6, 0.6)) * far * 0.8;
            fly.push((world(s), p, vec3(g.r(-2.0, 3.0), g.r(-9.0, -2.0), g.r(-1.0, 3.0)), Quat::from_scaled_axis(g.dir() * 3.0), g.dir() * g.r(3.0, 16.0)));
        }
        Debris { fly }
    }
    pub fn pose(&self, w: f32, parts: &mut [Mat4]) {
        for (k, (t, p, v, q, spin)) in self.fly.iter().enumerate() {
            let a = w - t;
            parts[P_DEBRIS as usize + k] = if w < 5.6 || a > 3.0 { Mat4::from_translation(vec3(0.0, -3000.0, 0.0)) } else {
                Mat4::from_translation(*p + *v * a - Vec3::Y * (0.5 * GRAVITY * a * a)) * Mat4::from_quat(Quat::from_scaled_axis(*spin * a) * *q)
            };
        }
    }
    /// How close the girder comes to the lens, and when.
    pub fn closest(&self, cam: &CamPath) -> (f32, f32) {
        let mut parts = vec![Mat4::IDENTITY; crate::train::PARTS];
        let mut best = (9e9f32, 0.0);
        for k in 0..900 {
            let s = 5.8 + k as f32 * 0.003;
            self.pose(world(s), &mut parts);
            let o = parts[P_DEBRIS as usize].inverse().transform_point3(cam.at(s).pos);
            let d = (o.abs() - vec3(HERO_LEN * 0.5, 0.31, 0.19)).max(Vec3::ZERO).length();
            if d < best.0 { best = (d, s); }
        }
        best
    }
}
