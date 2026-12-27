//! The train. Local x: 0 = the engine's front buffers, negative toward the tail.
use crate::film::*;
use crate::mesh::*;
use crate::util::*;
use glam::*;

// moving parts, in the order of the matrix table
#[allow(dead_code)]
pub const P_WORLD: u32 = 0;
pub const P_ENGINE: u32 = 1;
pub const P_AXLE: u32 = 2; // 2..=6: two leading axles, three driving axles
pub const P_COUPLING: u32 = 7;
pub const P_ROD_R: u32 = 8;
pub const P_ROD_L: u32 = 9;
pub const P_CROSS_R: u32 = 10;
pub const P_CROSS_L: u32 = 11;
pub const P_TENDER: u32 = 12;
pub const P_TAXLE: u32 = 13; // 13..=15
pub const P_CAR: u32 = 16; // 16 + 5 per carriage: body, four axles
pub const P_LEVER: u32 = 41;
pub const P_MAN: u32 = 44; // the driver's bones start here
pub const P_BANK: u32 = 62; // the pieces of the bank that breaks away
pub const P_DEBRIS: u32 = P_BANK + crate::terrain::BANK_PIECES as u32 + 2; // the girder and the small pieces of the slow motion
pub const PARTS: usize = P_DEBRIS as usize + 1 + crate::debris::BITS;

const BLACK: [f32; 3] = [0.085, 0.09, 0.10];
const DARK: [f32; 3] = [0.05, 0.05, 0.055];
const RED: [f32; 3] = [0.36, 0.045, 0.04];
const STEEL: [f32; 3] = [0.42, 0.43, 0.45];
const BRASS: [f32; 3] = [0.55, 0.38, 0.14];
pub const AXLES: [(f32, f32); 5] = [(-1.35, 0.44), (-2.9, 0.44), (-4.7, 0.86), (-6.55, 0.86), (-8.4, 0.86)];
const CRANK: f32 = 0.30;
const CYL: Vec3 = vec3(-2.1, 0.92, 1.28);
pub const LAMP: Vec3 = vec3(-0.42, 2.62, 0.0);
pub const FIRE: Vec3 = vec3(-11.42, 2.30, 0.10);
pub const CHIMNEY: Vec3 = vec3(-1.75, 4.18, 0.0);
pub const LEVER: Vec3 = vec3(-11.89, 2.02, 1.12);

fn wheel(m: &mut Mesh, r: f32, z: f32, spokes: usize, col: [f32; 3], crank: bool) {
    let s = z.signum();
    m.paint(STEEL, Mat::Metal);
    m.lathe(vec3(0.0, 0.0, z - 0.07 * s), Vec3::Z * s, &[(0.0, r * 0.86), (0.0, r + 0.03), (0.03, r + 0.03), (0.03, r), (0.14, r), (0.14, r * 0.88)], 40);
    m.paint(col, Mat::Paint);
    m.lathe(vec3(0.0, 0.0, z - 0.05 * s), Vec3::Z * s, &[(0.0, r * 0.88), (0.02, r * 0.76), (0.12, r * 0.76), (0.13, r * 0.88)], 40);
    m.tube(vec3(0.0, 0.0, z - 0.08 * s), vec3(0.0, 0.0, z + 0.12 * s), r * 0.2, 16);
    for k in 0..spokes {
        let a = k as f32 / spokes as f32 * 6.2831853;
        let d = vec3(a.cos(), a.sin(), 0.0);
        m.lathe(d * r * 0.15 + Vec3::Z * z, d, &[(0.0, 0.05), (r * 0.66, 0.032)], 6);
    }
    if crank {
        m.cube(vec3(-0.12, -0.12, z), vec3(CRANK + 0.12, 0.12, z + 0.13 * s), 0.02);
        // balance weight
        for k in 0..6 {
            let a = 2.55 + k as f32 * 0.236;
            let d = vec3(a.cos(), a.sin(), 0.0);
            let u = vec3(-a.sin(), a.cos(), 0.0);
            let (p, q) = (d * r * 0.5, d * r * 0.8);
            let z1 = z + 0.09 * s;
            m.quad(p - u * 0.07 + Vec3::Z * z1, q - u * 0.11 + Vec3::Z * z1, q + u * 0.11 + Vec3::Z * z1, p + u * 0.07 + Vec3::Z * z1);
        }
    }
}
fn axle(m: &mut Mesh, part: u32, r: f32, spokes: usize, col: [f32; 3], crank: bool) {
    m.part = part;
    for z in [-0.76f32, 0.76] {
        wheel(m, r, z, spokes, col, false);
        if crank {
            // right crank a quarter turn from the left
            m.xf = if z < 0.0 { Affine3A::from_rotation_z(1.5707963) } else { Affine3A::IDENTITY };
            wheel(m, r * 0.999, z, 0, col, true);
            m.paint(STEEL, Mat::Metal);
            m.tube(vec3(CRANK, 0.0, z), vec3(CRANK, 0.0, z + 0.52 * z.signum()), 0.055, 12);
            m.xf = Affine3A::IDENTITY;
        }
    }
    m.paint(DARK, Mat::Paint);
    m.tube(vec3(0.0, 0.0, -0.8), vec3(0.0, 0.0, 0.8), 0.08, 10);
}
fn engine(m: &mut Mesh) {
    m.part = P_ENGINE;
    m.paint(BLACK, Mat::Paint);
    // frames, buffer beam, plough
    for z in [-0.55f32, 0.55] { m.cube(vec3(-10.9, 0.75, z - 0.04), vec3(-0.35, 1.35, z + 0.04), 0.01); }
    m.paint(RED, Mat::Paint);
    m.cube(vec3(-0.55, 0.92, -1.38), vec3(-0.38, 1.36, 1.38), 0.02);
    m.paint(BLACK, Mat::Paint);
    for z in [-0.88f32, 0.88] {
        m.lathe(vec3(-0.40, 1.12, z), Vec3::X, &[(0.0, 0.15), (0.22, 0.12), (0.22, 0.09), (0.36, 0.09), (0.36, 0.24), (0.41, 0.22), (0.42, 0.0)], 20);
    }
    let bars = 11;
    for k in 0..bars {
        let z = lerp(-1.25, 1.25, k as f32 / (bars - 1) as f32);
        let nose = 0.05 - 0.62 * (z.abs() / 1.25);
        m.tube(vec3(-0.45, 0.92, z * 0.9), vec3(nose - 0.1, 0.17, z), 0.035, 6);
    }
    m.tube(vec3(-0.68, 0.17, -1.25), vec3(-0.05, 0.17, 0.0), 0.045, 6);
    m.tube(vec3(-0.05, 0.17, 0.0), vec3(-0.68, 0.17, 1.25), 0.045, 6);
    // running plate with its curved front
    m.cube(vec3(-11.0, 1.60, -1.42), vec3(-3.4, 1.66, 1.42), 0.01);
    m.cube(vec3(-11.0, 1.48, 1.36), vec3(-3.4, 1.62, 1.42), 0.01);
    m.cube(vec3(-11.0, 1.48, -1.42), vec3(-3.4, 1.62, -1.36), 0.01);
    m.cube(vec3(-3.4, 1.34, -1.42), vec3(-0.42, 1.42, 1.42), 0.01);
    for z in [-1.42f32, 0.95] { m.quad(vec3(-3.4, 1.42, z), vec3(-3.4, 1.42, z + 0.47), vec3(-3.7, 1.66, z + 0.47), vec3(-3.7, 1.66, z)); }
    // smokebox, boiler, firebox
    let ax = 2.62;
    m.lathe(vec3(-0.62, ax, 0.0), Vec3::NEG_X, &[(-0.10, 0.0), (-0.08, 0.35), (0.0, 0.72), (0.02, 0.80), (0.02, 0.93), (0.05, 0.97), (2.15, 0.97), (2.16, 0.90)], 48);
    m.lathe(vec3(-2.78, ax, 0.0), Vec3::NEG_X, &[(0.0, 0.90), (4.2, 0.90), (6.3, 1.0), (8.3, 1.0)], 48);
    m.paint([0.16, 0.165, 0.17], Mat::Metal);
    for x in [-2.8f32, -4.1, -5.5, -6.9, -8.4, -9.9] {
        let r = if x < -7.0 { lerp(0.90, 1.0, ((-x - 6.98) / 2.1).clamp(0.0, 1.0)) } else { 0.90 };
        m.lathe(vec3(x, ax, 0.0), Vec3::NEG_X, &[(0.0, r), (0.0, r + 0.02), (0.08, r + 0.02), (0.08, r)], 48);
    }
    m.lathe(vec3(-0.60, ax, 0.0), Vec3::X, &[(-0.02, 0.86), (0.03, 0.86), (0.05, 0.82), (0.05, 0.76)], 48);
    // smokebox door bolts
    for k in 0..14 {
        let a = k as f32 / 14.0 * 6.2831853;
        m.ball(vec3(-0.575, ax + 0.91 * a.cos(), 0.91 * a.sin()), Vec3::splat(0.028), 6);
    }
    // the one big round headlamp
    m.paint(BRASS, Mat::Metal);
    m.lathe(LAMP + vec3(-0.16, 0.0, 0.0), Vec3::X, &[(0.0, 0.20), (0.05, 0.33), (0.24, 0.37), (0.25, 0.37), (0.25, 0.32)], 40);
    m.paint([1.0, 0.86, 0.60], Mat::Glow);
    m.lathe(LAMP + vec3(0.02, 0.0, 0.0), Vec3::X, &[(0.05, 0.32), (0.09, 0.22), (0.10, 0.0)], 40);
    // chimney, domes, whistle, handrails, pipes
    m.paint(BLACK, Mat::Paint);
    m.lathe(vec3(CHIMNEY.x, 3.45, 0.0), Vec3::Y, &[(0.0, 0.42), (0.10, 0.31), (0.16, 0.27), (0.58, 0.25), (0.62, 0.34), (0.72, 0.36), (0.74, 0.30), (0.74, 0.23), (0.3, 0.2)], 32);
    m.lathe(vec3(-4.9, 3.42, 0.0), Vec3::Y, &[(0.0, 0.50), (0.06, 0.42), (0.38, 0.40), (0.56, 0.31), (0.65, 0.16), (0.68, 0.0)], 32);
    m.lathe(vec3(-6.7, 3.45, 0.0), Vec3::Y, &[(0.0, 0.44), (0.06, 0.36), (0.32, 0.34), (0.46, 0.26), (0.54, 0.0)], 32);
    m.paint(BRASS, Mat::Metal);
    for z in [-0.12f32, 0.12] { m.lathe(vec3(-9.0, 3.6, z), Vec3::Y, &[(0.0, 0.07), (0.28, 0.07), (0.30, 0.10), (0.36, 0.10), (0.38, 0.0)], 12); }
    m.paint(STEEL, Mat::Metal);
    for s in [-1.0f32, 1.0] {
        m.tube(vec3(-0.9, ax + 0.42, s * 0.99), vec3(-10.9, ax + 0.42, s * 1.12), 0.022, 6);
        for k in 0..6 { let x = -1.2 - k as f32 * 1.85; m.tube(vec3(x, ax + 0.40, s * 0.84), vec3(x, ax + 0.42, s * 1.04), 0.018, 5); }
        m.paint(BLACK, Mat::Paint);
        // steam pipe down to the cylinder
        m.tube(vec3(-2.0, 3.1, s * 0.75), vec3(-2.05, 1.3, s * 1.18), 0.13, 12);
        m.lathe(vec3(CYL.x + 0.62, CYL.y, s * CYL.z), Vec3::NEG_X, &[(-0.05, 0.0), (-0.04, 0.22), (0.0, 0.34), (0.05, 0.36), (1.2, 0.36), (1.25, 0.34), (1.27, 0.0)], 28);
        m.cube(vec3(CYL.x - 0.55, CYL.y + 0.3, s * CYL.z - 0.2), vec3(CYL.x + 0.55, CYL.y + 0.62, s * CYL.z + 0.2), 0.04);
        m.paint(STEEL, Mat::Metal);
        m.cube(vec3(-4.55, CYL.y + 0.14, s * CYL.z - 0.05), vec3(CYL.x - 0.6, CYL.y + 0.2, s * CYL.z + 0.05), 0.01);
        m.cube(vec3(-4.55, CYL.y - 0.20, s * CYL.z - 0.05), vec3(CYL.x - 0.6, CYL.y - 0.14, s * CYL.z + 0.05), 0.01);
        m.paint(BLACK, Mat::Paint);
        // springs, sandboxes, air tank, steps
        m.lathe(vec3(-5.2, 1.86, s * 1.12), Vec3::NEG_X, &[(0.0, 0.0), (0.02, 0.2), (2.3, 0.2), (2.32, 0.0)], 16);
        m.cube(vec3(-11.0, 0.55, s * 1.2 - 0.12), vec3(-10.6, 0.60, s * 1.2 + 0.2), 0.01);
        m.cube(vec3(-11.0, 0.95, s * 1.2 - 0.12), vec3(-10.6, 1.0, s * 1.2 + 0.2), 0.01);
    }
    // ashpan with the fire showing under it
    m.cube(vec3(-11.0, 0.85, -0.5), vec3(-9.3, 1.6, 0.5), 0.02);
    m.paint([1.0, 0.42, 0.10], Mat::Glow);
    m.cube(vec3(-10.7, 0.80, -0.44), vec3(-9.5, 0.86, 0.44), 0.0);
    // cab: floor, front wall with the backhead, two sides with big open windows, roof
    m.paint(BLACK, Mat::Paint);
    m.cube(vec3(-13.75, 1.32, -1.48), vec3(-10.9, 1.45, 1.48), 0.01);
    for s in [-1.0f32, 1.0] {
        let z = |a: f32| s * a;
        let mut slab = |x0: f32, x1: f32, y0: f32, y1: f32| m.cube(vec3(x0, y0, z(1.45).min(z(1.50))), vec3(x1, y1, z(1.45).max(z(1.50))), 0.008);
        slab(-13.70, -10.95, 1.05, 2.40);
        slab(-13.70, -13.42, 2.40, 3.72);
        slab(-11.62, -10.95, 2.40, 3.72);
        slab(-13.70, -10.95, 3.62, 3.80);
        m.paint(BRASS, Mat::Metal);
        m.cube(vec3(-13.46, 2.38, z(1.42).min(z(1.56))), vec3(-11.58, 2.43, z(1.42).max(z(1.56))), 0.01);
        m.paint(BLACK, Mat::Paint);
    }
    m.cube(vec3(-11.0, 1.45, -1.46), vec3(-10.94, 2.75, 1.46), 0.0);
    m.cube(vec3(-11.0, 3.45, -1.46), vec3(-10.94, 3.75, 1.46), 0.0);
    for (a, b) in [(-1.46f32, -1.30f32), (-0.92, 0.92), (1.30, 1.46)] { m.cube(vec3(-11.0, 2.7, a), vec3(-10.94, 3.5, b), 0.0); }
    let roof: Vec<Vec2> = (0..=16).map(|k| { let u = k as f32 / 8.0 - 1.0; vec2(4.20 - 0.42 * u * u, u * 1.60) }).collect();
    let mut shell = roof.clone();
    shell.extend(roof.iter().rev().map(|p| *p - vec2(0.05, 0.0)));
    m.extrude(&shell, -14.0, -10.75, true, true);
    // backhead: round plate, fire door glowing, gauges, pipes
    m.paint([0.12, 0.115, 0.11], Mat::Metal);
    m.lathe(vec3(-11.0, 2.55, 0.0), Vec3::NEG_X, &[(0.0, 1.0), (0.25, 1.0), (0.33, 0.90), (0.34, 0.0)], 40);
    m.paint([1.0, 0.50, 0.14], Mat::Glow);
    m.cube(vec3(-11.37, 1.92, -0.26), vec3(-11.33, 2.26, 0.26), 0.0);
    m.paint(BRASS, Mat::Metal);
    for (y, z, r) in [(3.05f32, -0.35f32, 0.11f32), (3.10, 0.0, 0.13), (3.05, 0.36, 0.11), (2.7, 0.55, 0.08), (2.72, -0.55, 0.08)] {
        m.lathe(vec3(-11.33, y, z), Vec3::NEG_X, &[(0.0, r), (0.08, r), (0.09, r * 0.85)], 20);
        m.paint([0.75, 0.70, 0.60], Mat::Clay);
        m.lathe(vec3(-11.40, y, z), Vec3::NEG_X, &[(0.0, r * 0.86), (0.005, 0.0)], 20);
        m.paint(BRASS, Mat::Metal);
    }
    for (a, b) in [(vec3(-11.38, 3.3, -0.6), vec3(-11.38, 3.3, 0.6)), (vec3(-11.38, 3.3, 0.6), vec3(-11.42, 2.2, 0.72)), (vec3(-11.38, 2.5, -0.7), vec3(-11.42, 1.6, -0.75))] { m.tube(a, b, 0.022, 8); }
    m.paint([0.25, 0.05, 0.04], Mat::Metal);
    m.lathe(vec3(-11.46, 2.62, 0.72), Vec3::NEG_X, &[(0.0, 0.10), (0.02, 0.12), (0.04, 0.10)], 20);
    // regulator quadrant
    m.paint(BRASS, Mat::Metal);
    m.cube(LEVER + vec3(-0.10, -0.55, -0.05), LEVER + vec3(0.10, 0.02, 0.05), 0.01);
    m.part = P_LEVER;
    m.paint(STEEL, Mat::Metal);
    m.tube(Vec3::ZERO, vec3(0.0, 0.86, 0.0), 0.020, 10);
    m.tube(vec3(0.0, 0.52, 0.03), vec3(0.0, 0.80, 0.045), 0.009, 6);
    m.ball(Vec3::ZERO, Vec3::splat(0.05), 12);
    m.paint([0.30, 0.085, 0.05], Mat::Paint);
    m.lathe(vec3(0.0, 0.80, 0.0), Vec3::Y, &[(0.0, 0.0), (0.0, 0.017), (0.13, 0.021), (0.15, 0.017), (0.155, 0.0)], 14);
    // running gear
    for (k, (_, r)) in AXLES.iter().enumerate() { axle(m, P_AXLE + k as u32, *r, if k < 2 { 9 } else { 15 }, if k < 2 { BLACK } else { [0.13, 0.03, 0.03] }, k >= 2); }
    m.part = P_COUPLING;
    m.paint(STEEL, Mat::Metal);
    // the coupling rods ride on the crank pins: right side here, left side drawn a quarter turn on
    for (z, o) in [(1.06f32, vec3(0.0, 0.0, 0.0)), (-1.06, vec3(0.0, 0.0, 0.0))] {
        m.part = if z > 0.0 { P_COUPLING } else { P_COUPLING + 35 }; // 42 = left coupling rod
        m.cube(o + vec3(-8.52, -0.07, z - 0.035), o + vec3(-4.58, 0.07, z + 0.035), 0.012);
        for a in &AXLES[2..] { m.tube(vec3(a.0, 0.0, z - 0.06), vec3(a.0, 0.0, z + 0.06), 0.12, 14); }
    }
    for (p, z) in [(P_ROD_R, 1.24f32), (P_ROD_L, -1.24)] {
        m.part = p;
        m.cube(vec3(0.0, -0.075, z - 0.035), vec3(1.0, 0.075, z + 0.035), 0.0); // stretched to length by its matrix
        m.part = p + 2;
        m.cube(vec3(-0.18, -0.13, z - 0.08), vec3(0.18, 0.13, z + 0.08), 0.02);
        m.tube(vec3(0.1, 0.0, z), vec3(1.9, 0.0, z), 0.04, 10);
    }
}
fn tender(m: &mut Mesh) {
    m.part = P_TENDER;
    m.paint(BLACK, Mat::Paint);
    m.cube(vec3(-20.9, 1.0, -1.45), vec3(-14.15, 1.35, 1.45), 0.02);
    m.cube(vec3(-20.8, 1.35, -1.42), vec3(-14.9, 3.05, 1.42), 0.05);
    for s in [-1.0f32, 1.0] {
        m.cube(vec3(-20.8, 3.0, s * 1.40 - 0.04), vec3(-14.6, 3.35, s * 1.40 + 0.04), 0.01);
        m.cube(vec3(-20.6, 0.55, s * 1.05 - 0.05), vec3(-14.6, 1.05, s * 1.05 + 0.05), 0.02);
        for x in [-15.6f32, -17.5, -19.4] { m.cube(vec3(x - 0.18, 0.32, s * 1.10 - 0.1), vec3(x + 0.18, 0.72, s * 1.10 + 0.1), 0.03); }
    }
    m.cube(vec3(-20.8, 3.0, -1.4), vec3(-20.72, 3.35, 1.4), 0.01);
    // coal
    m.paint([0.03, 0.03, 0.033], Mat::Metal);
    m.sheet(40, 16, |i, j| {
        let (x, z) = (lerp(-20.6, -15.0, i as f32 / 39.0), lerp(-1.35, 1.35, j as f32 / 15.0));
        vec3(x, 3.02 + 0.55 * (1.0 - (z / 1.4).powi(2)) * smooth(-20.7, -18.5, x) * (1.0 - 0.4 * smooth(-17.0, -15.0, x)) + 0.22 * noise(vec3(x * 4.0, 1.0, z * 4.0)), z)
    }, true);
    for k in 0..3 { axle(m, P_TAXLE + k, 0.5, 10, BLACK, false); }
}
pub const CAR_WHEELS: [f32; 4] = [-1.6, -3.5, -12.5, -14.4];
fn carriage(m: &mut Mesh, k: usize) {
    let p = P_CAR + 5 * k as u32;
    m.part = p;
    let wall = |m: &mut Mesh, x0: f32, x1: f32, y0: f32, y1: f32, s: f32, z: f32| m.cube(vec3(x0, y0, (s * z).min(s * (z - 0.07))), vec3(x1, y1, (s * z).max(s * (z - 0.07))), 0.006);
    let cream = [0.42, 0.30, 0.17];
    for s in [-1.0f32, 1.0] {
        m.paint(RED, Mat::Paint);
        wall(m, -15.9, -0.1, 1.02, 1.98, s, 1.50);
        wall(m, -15.9, -0.1, 2.92, 3.34, s, 1.50);
        let w0 = |i: usize| -1.55 - 1.72 * i as f32; // front edge of each window
        let mut x = -0.1;
        for i in 0..8 {
            wall(m, w0(i), x, 1.98, 2.92, s, 1.50);
            x = w0(i) - 1.22;
            // the lit pane, a little way in, and its frame
            m.paint(cream, Mat::Paint);
            wall(m, x, w0(i), 1.94, 2.0, s, 1.535);
            wall(m, x, w0(i), 2.90, 2.96, s, 1.525);
            wall(m, x + 0.585, x + 0.635, 1.98, 2.92, s, 1.47);
            m.paint([1.0, 0.70, 0.36], Mat::Window);
            let z = s * 1.40;
            let (a, b) = if s > 0.0 { (x, w0(i)) } else { (w0(i), x) };
            m.quad(vec3(a, 1.98, z), vec3(b, 1.98, z), vec3(b, 2.92, z), vec3(a, 2.92, z));
            // passengers: heads and shoulders against the light
            let mut g = Rng::new((k * 16 + i) as u32 + if s > 0.0 { 0 } else { 500 }, 77);
            for q in 0..2 {
                if g.f() < 0.45 {
                    m.paint([0.05, 0.035, 0.03], Mat::Clay);
                    let px = x + 0.32 + 0.6 * q as f32 + g.r(-0.05, 0.05);
                    let py = 2.32 + g.r(-0.06, 0.06);
                    m.ball(vec3(px, py, z + s * 0.012), vec3(0.095, 0.125, 0.008), 14);
                    m.ball(vec3(px, py - 0.34, z + s * 0.012), vec3(0.22, 0.22, 0.008), 14);
                }
            }
            m.paint(RED, Mat::Paint);
        }
        wall(m, -15.9, x, 1.98, 2.92, s, 1.50);
        // waist lines, step boards, truss rods
        m.paint(BRASS, Mat::Metal);
        wall(m, -15.9, -0.1, 1.80, 1.83, s, 1.515);
        wall(m, -15.9, -0.1, 3.02, 3.05, s, 1.515);
        m.paint(DARK, Mat::Paint);
        wall(m, -15.6, -0.4, 0.84, 1.03, s, 1.40);
        m.tube(vec3(-5.0, 0.9, s * 1.1), vec3(-6.8, 0.42, s * 1.1), 0.03, 6);
        m.tube(vec3(-6.8, 0.42, s * 1.1), vec3(-9.2, 0.42, s * 1.1), 0.03, 6);
        m.tube(vec3(-9.2, 0.42, s * 1.1), vec3(-11.0, 0.9, s * 1.1), 0.03, 6);
    }
    // ends, floor, roof with a raised lantern, snow along it
    m.paint(RED, Mat::Paint);
    for x in [-15.95f32, -0.1] {
        m.cube(vec3(x, 1.02, -1.46), vec3(x + 0.05, 3.45, -0.42), 0.0);
        m.cube(vec3(x, 1.02, 0.42), vec3(x + 0.05, 3.45, 1.46), 0.0);
        m.cube(vec3(x, 3.0, -0.42), vec3(x + 0.05, 3.7, 0.42), 0.0);
        m.paint(DARK, Mat::Paint);
        m.cube(vec3(x, 1.02, -0.42), vec3(x + 0.03, 3.0, 0.42), 0.0);
        m.paint(RED, Mat::Paint);
    }
    m.paint(DARK, Mat::Paint);
    m.cube(vec3(-15.9, 0.92, -1.42), vec3(-0.1, 1.06, 1.42), 0.0);
    m.cube(vec3(-10.4, 0.45, -0.7), vec3(-7.0, 0.92, 0.7), 0.03);
    m.paint([0.15, 0.15, 0.165], Mat::Paint);
    let arc = |hw: f32, top: f32, drop: f32, n: usize| -> Vec<Vec2> { (0..=n).map(|k| { let u = k as f32 / n as f32 * 2.0 - 1.0; vec2(top - drop * u * u, u * hw) }).collect() };
    let mut r = arc(1.60, 3.82, 0.46, 14);
    r.extend([vec2(3.30, 1.60), vec2(3.30, -1.60)]);
    m.extrude(&r, -16.0, 0.0, true, true);
    let mut r = arc(0.72, 4.17, 0.09, 6);
    r.extend([vec2(3.7, 0.66), vec2(3.7, -0.66)]);
    m.extrude(&r, -15.4, -0.6, true, true);
    // lantern lights: small and dim
    m.paint([0.55, 0.33, 0.13], Mat::Glow);
    for i in 0..9 { for s in [-1.0f32, 1.0] { let x = -1.6 - i as f32 * 1.55; let z = s * 0.70; let (a, b) = if s > 0.0 { (x - 0.9, x) } else { (x, x - 0.9) }; m.quad(vec3(a, 3.84, z), vec3(b, 3.84, z), vec3(b, 3.98, z), vec3(a, 3.98, z)); } }
    m.paint(DARK, Mat::Paint);
    for i in 0..4 { m.lathe(vec3(-2.4 - i as f32 * 3.7, 4.12, 0.0), Vec3::Y, &[(0.0, 0.09), (0.12, 0.09), (0.12, 0.16), (0.19, 0.0)], 12); }
    // couplings and bellows between carriages
    m.cube(vec3(-16.35, 1.1, -0.5), vec3(-15.9, 3.1, 0.5), 0.05);
    m.cube(vec3(-0.1, 1.1, -0.5), vec3(0.35, 3.1, 0.5), 0.05);
    for s in [-1.0f32, 1.0] { m.lathe(vec3(-15.9, 1.05, s * 0.88), Vec3::NEG_X, &[(0.0, 0.10), (0.25, 0.08), (0.25, 0.2), (0.3, 0.2), (0.31, 0.0)], 14); }
    // bogies
    for c in [-2.55f32, -13.45] {
        for s in [-1.0f32, 1.0] {
            m.cube(vec3(c - 1.5, 0.42, s * 1.02 - 0.05), vec3(c + 1.5, 0.66, s * 1.02 + 0.05), 0.03);
            for d in [-0.95f32, 0.95] { m.cube(vec3(c + d - 0.17, 0.28, s * 1.05 - 0.09), vec3(c + d + 0.17, 0.62, s * 1.05 + 0.09), 0.03); }
        }
        m.cube(vec3(c - 0.35, 0.4, -1.0), vec3(c + 0.35, 0.8, 1.0), 0.03);
    }
    if k == CARRIAGES - 1 {
        // the red lamp on the tail
        m.paint(DARK, Mat::Metal);
        m.lathe(vec3(-15.95, 1.62, 1.12), Vec3::NEG_X, &[(0.0, 0.10), (0.14, 0.14), (0.30, 0.16), (0.31, 0.13)], 20);
        m.paint([1.0, 0.08, 0.04], Mat::Glow);
        m.lathe(vec3(-16.22, 1.62, 1.12), Vec3::NEG_X, &[(0.0, 0.14), (0.07, 0.10), (0.09, 0.0)], 20);
        m.ball(vec3(-16.12, 1.62, 1.12), vec3(0.05, 0.17, 0.17), 14);
    }
    for (a, _) in CAR_WHEELS.iter().enumerate() { axle(m, p + 1 + a as u32, 0.46, 0, DARK, false); m.paint(DARK, Mat::Paint); for z in [-0.76f32, 0.76] { m.lathe(vec3(0.0, 0.0, z), Vec3::Z * z.signum(), &[(0.03, 0.0), (0.05, 0.2), (0.0, 0.42)], 20); } }
}
pub fn build(m: &mut Mesh) {
    engine(m);
    tender(m);
    for k in 0..CARRIAGES { carriage(m, k); }
    m.xf = Affine3A::IDENTITY;
}
pub fn car_front(k: usize) -> f32 {
    -22.0 - 17.0 * k as f32
}
/// How far the regulator is open, 0..1
pub fn throttle(t: f32) -> f32 {
    let u = ((t - THROW.0) / (THROW.1 - THROW.0)).clamp(0.0, 1.0);
    // slow first centimetre, then it goes all at once, small overshoot
    let a = u * u * (3.0 - 2.0 * u);
    a + 0.06 * (std::f32::consts::PI * smooth(THROW.1, THROW.1 + 0.25, t)).sin()
}
/// Where every moving part is at time t.
pub fn pose(t: f32, last: [f32; 6], parts: &mut [Mat4]) {
    let x = train_x(t);
    let sway = |k: f32, a: f32| {
        let n = |s: f32, f: f32| (noise(vec3(x * f, s + k * 13.0, 0.3)) - 0.5) * 2.0;
        (n(1.0, 0.22) * 0.012 * a, n(2.0, 0.16) * 0.010 * a, n(3.0, 0.12) * 0.004 * a)
    };
    let body = |x: f32, k: f32| {
        let (y, roll, pitch) = sway(k, 1.0);
        Mat4::from_translation(vec3(x, y, 0.0)) * Mat4::from_rotation_x(roll) * Mat4::from_rotation_z(pitch)
    };
    parts[0] = Mat4::IDENTITY;
    let e = body(x, 0.0);
    parts[P_ENGINE as usize] = e;
    let spin = |r: f32| -x / r;
    let turn = -rim(t) / 0.86; // the driving wheels
    for (k, (ax, r)) in AXLES.iter().enumerate() { parts[P_AXLE as usize + k] = Mat4::from_translation(vec3(x + ax, *r, 0.0)) * Mat4::from_rotation_z(if k < 2 { spin(*r) } else { turn }); }
    let a = turn;
    for (p, a, rod, cross) in [(P_COUPLING, a, P_ROD_R, P_CROSS_R), (P_COUPLING + 35, a + 1.5707963, P_ROD_L, P_CROSS_L)] {
        let c = vec3(CRANK * a.cos(), CRANK * a.sin(), 0.0);
        parts[p as usize] = Mat4::from_translation(vec3(x, 0.86, 0.0) + c);
        let pin = vec3(AXLES[3].0 - AXLES[3].0 + AXLES[2].0, 0.86, 0.0) + c;
        // main rod from the front driving axle's pin to the crosshead
        let len = 1.55f32;
        let hx = pin.x + (len * len - (CYL.y - pin.y).powi(2)).max(0.01).sqrt();
        let d = vec3(hx, CYL.y, 0.0) - pin;
        parts[rod as usize] = Mat4::from_translation(vec3(x, 0.0, 0.0) + pin) * Mat4::from_rotation_z(d.y.atan2(d.x)) * Mat4::from_scale(vec3(len, 1.0, 1.0));
        parts[cross as usize] = Mat4::from_translation(vec3(x + hx, CYL.y, 0.0));
    }
    parts[P_LEVER as usize] = e * Mat4::from_translation(LEVER) * Mat4::from_rotation_z(lever_angle(t));
    parts[P_TENDER as usize] = body(x, 1.0);
    for (k, ax) in [-15.6f32, -17.5, -19.4].iter().enumerate() { parts[P_TAXLE as usize + k] = Mat4::from_translation(vec3(x + ax, 0.5, 0.0)) * Mat4::from_rotation_z(spin(0.5)); }
    for k in 0..CARRIAGES {
        let cx = x + car_front(k) - if k == CARRIAGES - 1 { table(&SLACK, t) } else { 0.0 };
        let mut b = body(cx, 2.0 + k as f32);
        if k == CARRIAGES - 1 {
            let pitch = (last[0] - last[1]) / 16.0;
            b = Mat4::from_translation(vec3(0.0, last[0], 0.0)) * b * Mat4::from_rotation_z(pitch) * Mat4::from_rotation_x(last[2]);
        }
        let i = P_CAR as usize + 5 * k;
        parts[i] = b;
        for (a, wx) in CAR_WHEELS.iter().enumerate() { parts[i + 1 + a] = b * Mat4::from_translation(vec3(*wx, 0.46, 0.0)) * Mat4::from_rotation_z(spin(0.46)); }
    }
}
/// Regulator lever: leaning forward when shut, hauled back toward him when open.
pub fn lever_angle(t: f32) -> f32 {
    lerp(0.02, 0.50, throttle(t))
}
/// The middle of the grip, in engine coordinates.
pub fn grip(t: f32) -> Vec3 {
    let a = lever_angle(t);
    LEVER + vec3(-a.sin(), a.cos(), 0.0) * 0.89
}
