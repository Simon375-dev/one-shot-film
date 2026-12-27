//! The driver: sculpted head, coat and hands, and the three things he does.
//! His own axes: x = the way he faces, y = up from the cab floor, z = his right (toward the camera).
use crate::film::*;
use crate::mesh::*;
use crate::train::*;
use crate::util::*;
use glam::*;

// bones, counted from P_MAN
const B_HIPS: u32 = 0;
const B_CHEST: u32 = 1;
const B_NECK: u32 = 2;
const B_HEAD: u32 = 3;
const B_UPR: u32 = 4; // right arm, left arm: upper, lower, hand
const B_LOR: u32 = 5;
const B_HAR: u32 = 6;
const B_UPL: u32 = 7;
const B_LOL: u32 = 8;
const B_HAL: u32 = 9;
const B_EYER: u32 = 10;
const B_EYEL: u32 = 11;
const B_LIDR: u32 = 12;
const B_LIDL: u32 = 13;
const B_LOWR: u32 = 14;
const B_LOWL: u32 = 15;
const B_BROWR: u32 = 16;
const B_BROWL: u32 = 17;

pub const STAND: Vec3 = vec3(-12.62, 1.45, 0.93); // where his feet are, in engine coordinates
const HEAD: Vec3 = vec3(0.045, 1.672, 0.0); // middle of the head, between the ears
const NECK: Vec3 = vec3(-0.012, 1.49, 0.0);
const SH: Vec3 = vec3(-0.01, 1.425, 0.195); // shoulder, elbow, wrist in the rest pose (right; left is mirrored)
const EL: Vec3 = vec3(0.03, 1.135, 0.262);
const WR: Vec3 = vec3(0.215, 0.955, 0.235);
const EYE: Vec3 = vec3(0.0665, 0.006, 0.0318); // from the middle of the head

const SKIN: [f32; 3] = [0.56, 0.37, 0.27];
const HAIR: [f32; 3] = [0.050, 0.036, 0.030];
const COAT: [f32; 3] = [0.105, 0.115, 0.15];

fn smin(a: f32, b: f32, k: f32) -> f32 {
    let h = (0.5 + 0.5 * (b - a) / k).clamp(0.0, 1.0);
    lerp(b, a, h) - k * h * (1.0 - h)
}
fn smax(a: f32, b: f32, k: f32) -> f32 {
    -smin(-a, -b, k)
}
fn ell(p: Vec3, c: Vec3, r: Vec3) -> f32 {
    let q = (p - c) / r;
    let k = q.length();
    let g = (q / r).length().max(1e-4);
    k * (k - 1.0) / g
}
fn cap(p: Vec3, a: Vec3, b: Vec3, ra: f32, rb: f32) -> f32 {
    let (pa, ba) = (p - a, b - a);
    let h = (pa.dot(ba) / ba.length_squared()).clamp(0.0, 1.0);
    (pa - ba * h).length() - lerp(ra, rb, h)
}
/// Head without hair and beard. Origin between the ears, x = forward, z mirrored.
fn face(q: Vec3) -> f32 {
    let p = vec3(q.x, q.y, q.z.abs());
    // skull and forehead
    let mut d = ell(p, vec3(-0.012, 0.036, 0.0), vec3(0.099, 0.082, 0.0735));
    d = smin(d, ell(p, vec3(0.040, 0.040, 0.0), vec3(0.051, 0.052, 0.056)), 0.020);
    // middle of the face, cheekbones, jaw, chin
    d = smin(d, ell(p, vec3(0.036, -0.030, 0.0), vec3(0.049, 0.066, 0.050)), 0.022);
    d = smin(d, ell(p, vec3(0.051, -0.016, 0.043), vec3(0.021, 0.017, 0.018)), 0.018);
    d = smin(d, cap(p, vec3(0.000, -0.052, 0.054), vec3(0.060, -0.093, 0.022), 0.014, 0.016), 0.030);
    d = smin(d, ell(p, vec3(0.071, -0.096, 0.0), vec3(0.017, 0.016, 0.022)), 0.016);
    d = smin(d, ell(p, vec3(0.074, -0.066, 0.0), vec3(0.018, 0.026, 0.026)), 0.012); // muzzle
    // brow
    d = smin(d, cap(p, vec3(0.0850, 0.0275, 0.010), vec3(0.0690, 0.0270, 0.046), 0.0075, 0.0070), 0.013);
    // eye sockets
    d = smax(d, -ell(p, EYE + vec3(0.0220, 0.000, 0.0005), vec3(0.018, 0.0120, 0.0190)), 0.010);
    // nose: bridge, tip, wings
    d = smin(d, cap(p, vec3(0.0830, 0.020, 0.0), vec3(0.1035, -0.026, 0.0), 0.0072, 0.0088), 0.009);
    d = smin(d, ell(p, vec3(0.1065, -0.0305, 0.0), vec3(0.0110, 0.0095, 0.0100)), 0.006);
    d = smin(d, ell(p, vec3(0.0935, -0.0350, 0.0115), vec3(0.0110, 0.0075, 0.0065)), 0.005);
    d = smax(d, -ell(p, vec3(0.0985, -0.0425, 0.0068), vec3(0.0062, 0.0040, 0.0034)), 0.003);
    // lips, pressed together, the corners a little down
    d = smin(d, cap(p, vec3(0.0905, -0.0605, 0.0), vec3(0.0790, -0.0635, 0.0215), 0.0034, 0.0020), 0.005);
    d = smin(d, cap(p, vec3(0.0890, -0.0715, 0.0), vec3(0.0785, -0.0675, 0.0195), 0.0042, 0.0022), 0.005);
    d = smax(d, -cap(p, vec3(0.0985, -0.0655, 0.0), vec3(0.0825, -0.0668, 0.0260), 0.0020, 0.0016), 0.0035);
    d = smax(d, -ell(p, vec3(0.0945, -0.0830, 0.0), vec3(0.0080, 0.0050, 0.0160)), 0.008); // under the lip
    // fold from the nose to the corner of the mouth, hollow of the cheek and the temple
    d = smax(d, -cap(p, vec3(0.0890, -0.036, 0.0215), vec3(0.0820, -0.062, 0.0330), 0.0016, 0.0016), 0.007);
    d = smax(d, -ell(p, vec3(0.056, -0.052, 0.063), vec3(0.030, 0.022, 0.012)), 0.018);
    d = smax(d, -ell(p, vec3(0.050, 0.032, 0.080), vec3(0.026, 0.024, 0.012)), 0.016);
    // ear
    let e = vec3(-0.006, -0.004, 0.0745);
    let r = Quat::from_rotation_y(-0.45) * Quat::from_rotation_z(-0.16);
    let l = r * (p - e);
    let mut ear = ell(l, Vec3::ZERO, vec3(0.0175, 0.0310, 0.0070));
    ear = smax(ear, -ell(l, vec3(0.002, 0.004, 0.0075), vec3(0.0105, 0.0200, 0.0060)), 0.004);
    ear = smin(ear, ell(l, vec3(0.010, -0.002, 0.0015), vec3(0.0050, 0.0070, 0.0050)), 0.004);
    d = smin(d, ear, 0.005);
    // neck, with the cords and the apple
    d = smin(d, cap(p, vec3(-0.022, -0.050, 0.0), vec3(-0.050, -0.200, 0.0), 0.054, 0.058), 0.022);
    d = smin(d, cap(p, vec3(-0.018, -0.055, 0.052), vec3(0.000, -0.180, 0.014), 0.010, 0.010), 0.016);
    d = smin(d, ell(p, vec3(0.018, -0.128, 0.0), vec3(0.012, 0.012, 0.009)), 0.012);
    d
}
/// How much a spot on the head is covered: (hair, beard)
fn cover(q: Vec3) -> (f32, f32) {
    let p = vec3(q.x, q.y, q.z.abs());
    // hairline: high on the forehead, back at the temples, down in front of the ear, round behind it
    let line = 0.087 - 0.012 * smooth(0.018, 0.045, p.z) + 0.004 * (noise(p * 160.0) - 0.5);
    let front = smooth(line - 0.004, line + 0.004, p.y + 0.10 * (0.045 - p.x).max(-0.02));
    let side = smooth(0.034, 0.022, p.x + 0.006 * (noise(p * 220.0) - 0.5)) * smooth(-0.022, -0.010, p.y);
    let back = smooth(-0.016, -0.028, p.x) * smooth(-0.098, -0.080, p.y);
    let hair = front.max(side).max(back);
    // beard: along the jaw and chin, moustache, open cheek
    let cheek = -0.047 + 0.028 * smooth(0.055, 0.010, p.x) + 0.004 * (noise(p * 180.0) - 0.5);
    let jaw = smooth(cheek + 0.005, cheek - 0.005, p.y) * smooth(-0.012, 0.002, p.x) * smooth(-0.122, -0.108, p.y);
    let burn = smooth(0.004, 0.010, p.x) * smooth(0.036, 0.026, p.x) * smooth(0.012, 0.0, p.y) * smooth(0.045, 0.055, p.z);
    let lips = ell(p, vec3(0.088, -0.0665, 0.0), vec3(0.020, 0.0098, 0.0235));
    let nose = smooth(-0.047, -0.051, p.y);
    let beard = (jaw * nose).max(burn) * smooth(-0.001, 0.003, lips);
    (hair, beard)
}
fn head_shape(p: Vec3) -> f32 {
    let d = face(p);
    let (h, b) = cover(p);
    // tied behind the head: a small knot and a short tail
    let furrow = 0.0035 * (noise(vec3(p.x * 40.0, p.y * 60.0, p.z * 190.0)) - 0.5);
    let knot = smin(ell(p, vec3(-0.128, 0.012, 0.0), vec3(0.030, 0.034, 0.031)), cap(p, vec3(-0.138, 0.0, 0.0), vec3(-0.150, -0.075, 0.0), 0.017, 0.008), 0.012) + furrow;
    let d = if p.x < -0.06 { smin(d, knot, 0.010) } else { d };
    if h <= 0.0 && b <= 0.0 { return d; }
    // strands: long noise combed back over the skull, short and rough in the beard
    let comb = vec3(p.x * 34.0 + p.y * 22.0, p.y * 40.0 - p.x * 30.0, p.z * 210.0);
    let s = fbm(comb, 3) - 0.5 + 0.6 * (noise(vec3(p.x * 12.0, p.y * 14.0, p.z * 60.0)) - 0.5);
    let top = smooth(0.03, 0.10, p.y);
    // slicked straight back: flat, with the comb's furrows
    let hair = h * (0.007 + 0.004 * top + 0.0045 * s);
    let beard = b * (0.0052 + 0.0045 * (noise(vec3(p.x * 190.0, p.y * 80.0, p.z * 190.0)) - 0.5));
    d - hair.max(beard)
}
fn mirror(v: Vec3, s: f32) -> Vec3 {
    vec3(v.x, v.y, v.z * s)
}
fn coat(q: Vec3) -> f32 {
    let p = vec3(q.x, q.y, q.z.abs());
    let mut d = ell(p, vec3(0.0, 1.27, 0.0), vec3(0.145, 0.26, 0.205));
    d = smin(d, ell(p, vec3(0.0, 0.98, 0.0), vec3(0.150, 0.24, 0.190)), 0.08);
    d = smin(d, cap(p, vec3(-0.015, 1.455, 0.05), SH + vec3(0.0, 0.012, 0.0), 0.062, 0.078), 0.05);
    // chest and shoulder blades
    d = smin(d, ell(p, vec3(0.065, 1.34, 0.085), vec3(0.07, 0.10, 0.10)), 0.05);
    let arm = smin(cap(p, SH, EL, 0.079, 0.060), cap(p, EL, WR, 0.060, 0.049), 0.03);
    d = smin(d, arm, 0.028);
    // folds: across the elbow, at the armpit, long ones down the chest
    let along = (p - SH).dot((EL - SH).normalize());
    let near_arm = smooth(0.09, 0.0, arm.max(0.0)) * smooth(0.14, 0.19, p.z);
    let f1 = (along * 95.0 + 3.0 * noise(p * 14.0)).sin() * 0.0042 * near_arm * smooth(0.02, 0.14, along);
    let f2 = (noise(vec3(p.x * 10.0, p.y * 5.0, p.z * 26.0)) - 0.5) * 0.017;
    d + f1 + f2 + (noise(p * 90.0) - 0.5) * 0.0010
}
fn collar(q: Vec3) -> f32 {
    // stand-up collar and two broad lapels, open at the throat
    let c = q - vec3(-0.020 - (q.y - 1.50) * 0.25, 0.0, 0.0);
    let r = vec2(c.x * 0.92, c.z).length();
    let open = smooth(0.40, 0.75, (c.x).atan2(c.z.abs()));
    let top = 1.565 - 0.055 * open + 0.012 * (c.z.abs() * 20.0).sin();
    let ring = ((r - 0.090 - 0.10 * (1.505 - q.y).max(0.0)).abs() - 0.0085).max(q.y - top).max(1.42 - q.y);
    let gap = c.z.abs() - 0.004 - 0.55 * (q.y - 1.40).max(0.0) * 0.35;
    let ring = if c.x > 0.02 { ring.max(-gap) } else { ring };
    let p = vec3(q.x, q.y, q.z.abs());
    let lapel = {
        let l = p - vec3(0.118, 1.40, 0.062);
        let w = 0.052 * smooth(-0.21, 0.05, l.y);
        ((l.z.abs() - w).max(l.y.abs() - 0.105)).max((coat(p) - 0.012).abs() - 0.006)
    };
    smin(ring, lapel, 0.006)
}
/// A fist closed round a bar that stands along y; wrist toward -x, for the right hand the back of the hand is +z.
fn fist(p: Vec3) -> f32 {
    let mut d = ell(p, vec3(-0.052, 0.0, 0.016), vec3(0.046, 0.043, 0.022));
    for k in 0..4 {
        let y = 0.034 - 0.0215 * k as f32;
        let r = [0.0102, 0.0108, 0.0102, 0.0090][k];
        let l = [0.96, 1.0, 0.97, 0.88][k];
        let a = vec3(-0.016, y, 0.031);
        let b = vec3(0.027 * l, y * 0.96, 0.026);
        let c = vec3(0.033 * l, y * 0.93, -0.006);
        let e = vec3(0.008, y * 0.92, -0.024);
        let f = smin(smin(cap(p, a, b, r * 1.12, r), cap(p, b, c, r, r * 0.95), 0.004), cap(p, c, e, r * 0.95, r * 0.86), 0.004);
        d = smin(d, f, if k == 0 { 0.008 } else { 0.0045 });
    }
    let thumb = smin(cap(p, vec3(-0.058, 0.022, -0.004), vec3(-0.022, 0.040, -0.022), 0.014, 0.0115), cap(p, vec3(-0.022, 0.040, -0.022), vec3(0.012, 0.034, -0.027), 0.0112, 0.0092), 0.006);
    d = smin(d, thumb, 0.008);
    smin(d, cap(p, vec3(-0.075, 0.0, 0.012), vec3(-0.135, 0.0, 0.010), 0.027, 0.027), 0.018)
}
fn lid(m: &mut Mesh, up: bool) {
    // a slice of a ball just bigger than the eye, hinged at its corners
    let (r, n) = (0.01335f32, 20);
    m.sheet(n + 1, 9, |i, j| {
        let a = (i as f32 / n as f32 - 0.5) * 3.05; // corner to corner
        let e = j as f32 / 8.0 * 1.25; // from the edge back over the ball
        let rr = r + if j == 0 { 0.0008 } else { 0.0 } + 0.0006 * (1.0 - j as f32 / 8.0);
        let c = a.cos();
        let y = (e).sin();
        let x = (e).cos();
        vec3(rr * c * x, rr * c * y * if up { 1.0 } else { -1.0 }, rr * a.sin())
    }, up);
}
pub fn build(m: &mut Mesh) {
    m.xf = Affine3A::IDENTITY;
    let b = |k: u32| bind(P_MAN + k, 0, 0.0);
    // head
    m.sculpt(vec3(-0.180, -0.205, -0.10), vec3(0.135, 0.15, 0.10), 0.0021, |p| head_shape(p), |p| {
        let (mut h, bd) = cover(p);
        if p.x < -0.104 && p.y > -0.10 { h = 1.0; }
        let cov = h.max(bd * 0.93);
        let mut s = SKIN;
        // cold red on nose, cheeks and ears; soot and stubble around the beard
        let q = vec3(p.x, p.y, p.z.abs());
        let red = (smooth(0.026, 0.0, (q - vec3(0.105, -0.028, 0.0)).length()) + smooth(0.030, 0.006, (q - vec3(0.064, -0.018, 0.046)).length()) + smooth(0.034, 0.02, (q - vec3(-0.006, -0.004, 0.078)).length())).min(1.0);
        let lips = smooth(0.0022, -0.0005, ell(q, vec3(0.088, -0.0665, 0.0), vec3(0.016, 0.0088, 0.0225)));
        for (k, c) in [(0, [0.62, 0.30, 0.22]), (1, [0.34, 0.18, 0.15])] { let w = if k == 0 { red * 0.6 } else { lips * 0.8 }; for i in 0..3 { s[i] = lerp(s[i], c[i], w); } }
        let soot = 0.80 + 0.20 * smooth(0.40, 0.62, fbm(p * 38.0, 3));
        let sock = 1.0 - 0.25 * smooth(0.024, 0.014, (q - EYE - vec3(0.006, 0.0, 0.0)).length());
        let c: [f32; 3] = std::array::from_fn(|i| lerp(s[i] * soot * sock, HAIR[i], cov));
        (c, if cov > 0.5 { Mat::Hair } else { Mat::Skin }, bind(P_MAN + B_HEAD, P_MAN + B_NECK, smooth(-0.095, -0.185, p.y)))
    });
    for (s, e, u, l, br) in [(1.0f32, B_EYER, B_LIDR, B_LOWR, B_BROWR), (-1.0, B_EYEL, B_LIDL, B_LOWL, B_BROWL)] {
        m.part = P_MAN + e;
        // eyeball, painted from the front
        let start = m.v.len();
        m.paint([0.78, 0.76, 0.74], Mat::Eye);
        m.ball(Vec3::ZERO, Vec3::splat(0.0126), 40);
        for v in &mut m.v[start..] {
            let a = Vec3::from(v.p).normalize().x.clamp(-1.0, 1.0).acos();
            let c = if a < 0.17 { [0.005, 0.005, 0.006] } else if a < 0.47 { [0.16, 0.085, 0.035] } else if a < 0.52 { [0.03, 0.02, 0.018] } else { [0.74, 0.70, 0.67] };
            v.c = pack(c, Mat::Eye);
        }
        m.paint([0.47, 0.30, 0.22], Mat::Skin);
        m.part = P_MAN + u;
        lid(m, true);
        m.part = P_MAN + l;
        lid(m, false);
        // eyebrow: a tapered tuft
        m.part = P_MAN + br;
        m.sculpt(vec3(0.045, 0.012, s * 0.030 - 0.032), vec3(0.105, 0.048, s * 0.030 + 0.032), 0.0016, |p| {
            let q = vec3(p.x, p.y, p.z * s);
            let c = cap(q, vec3(0.0950, 0.0265, 0.0115), vec3(0.0845, 0.0325, 0.036), 0.0052, 0.0046).min(cap(q, vec3(0.0845, 0.0325, 0.036), vec3(0.0680, 0.0270, 0.052), 0.0046, 0.0022));
            c + (noise(vec3(p.x * 130.0, p.y * 420.0 + p.z * 160.0, p.z * 150.0)) - 0.5) * 0.0028
        }, |_| (HAIR, Mat::Hair, b(br)));
    }
    // coat, bound to the bones by nearness
    let skin_coat = |p: Vec3| -> u32 {
        let s = p.z.signum();
        let q = vec3(p.x, p.y, p.z.abs());
        let (up, lo) = if s > 0.0 { (B_UPR, B_LOR) } else { (B_UPL, B_LOL) };
        let seg = |a: Vec3, b: Vec3| { let h = ((q - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0); (q - a - (b - a) * h).length() };
        let (du, dl) = (seg(SH, EL), seg(EL, WR));
        let arm = du.min(dl);
        let out = smooth(0.105, 0.225, q.z + 0.35 * (SH.y - q.y).max(0.0) * 0.4);
        if arm < 0.10 && out > 0.0 {
            if du < dl || q.y > EL.y + 0.03 {
                let w = smooth(0.06, -0.06, (q - EL).dot((SH - EL).normalize()));
                if w > 0.01 { return bind(P_MAN + up, P_MAN + lo, w); }
                return bind(P_MAN + B_CHEST, P_MAN + up, out);
            }
            let w = smooth(-0.06, 0.06, (q - EL).dot((WR - EL).normalize()));
            return bind(P_MAN + up, P_MAN + lo, w);
        }
        bind(P_MAN + B_CHEST, P_MAN + B_HIPS, smooth(1.22, 1.0, p.y))
    };
    m.sculpt(vec3(-0.21, 0.74, -0.36), vec3(0.30, 1.56, 0.36), 0.0075, coat, |p| (COAT, Mat::Cloth, skin_coat(p)));
    m.sculpt(vec3(-0.18, 1.26, -0.17), vec3(0.20, 1.60, 0.17), 0.0040, collar, |p| ([0.085, 0.09, 0.115], Mat::Cloth, { let _ = p; b(B_CHEST) }));
    // shirt at the throat, buttons
    m.part = P_MAN + B_CHEST;
    m.paint([0.26, 0.25, 0.23], Mat::Cloth);
    m.ball(vec3(0.012, 1.435, 0.0), vec3(0.108, 0.085, 0.088), 24);
    m.paint([0.35, 0.27, 0.14], Mat::Metal);
    for k in 0..4 { m.ball(vec3(0.150 - 0.004 * k as f32, 1.27 - 0.10 * k as f32, 0.045), vec3(0.006, 0.013, 0.013), 10); }
    // trousers, plain
    m.part = P_MAN + B_HIPS;
    m.paint([0.07, 0.07, 0.08], Mat::Cloth);
    for s in [-1.0f32, 1.0] { m.tube(vec3(0.0, 0.0, s * 0.10), vec3(0.0, 0.92, s * 0.09), 0.085, 14); }
    // hands
    for (s, k) in [(1.0f32, B_HAR), (-1.0, B_HAL)] {
        m.part = P_MAN + k;
        m.sculpt(vec3(-0.15, -0.065, -0.055), vec3(0.06, 0.065, 0.055), 0.0024, |p| fist(vec3(p.x, p.y, p.z * s)), |p| {
            let soot = 0.72 + 0.25 * noise(p * 60.0);
            ([SKIN[0] * soot, SKIN[1] * soot, SKIN[2] * soot], Mat::Skin, b(k))
        });
        m.paint([0.075, 0.08, 0.10], Mat::Cloth);
        m.lathe(vec3(-0.088, 0.0, 0.011 * s), Vec3::NEG_X, &[(0.0, 0.034), (0.0, 0.043), (0.05, 0.046)], 20);
    }
}
/// How hard his jaw is set and his eyes are wide, for the light touches.
fn ease(a: f32, b: f32, t: f32) -> f32 {
    let u = ((t - a) / (b - a)).clamp(0.0, 1.0);
    u * u * u * (u * (u * 6.0 - 15.0) + 10.0)
}
pub fn pose(t: f32, engine: Mat4, parts: &mut [Mat4]) {
    let back = ease(LOOK_BACK.0, LOOK_BACK.1, t) - ease(LOOK_AHEAD.0, LOOK_AHEAD.1, t);
    let eyes_back = ease(LOOK_BACK.0 - 0.10, LOOK_BACK.0 + 0.12, t) - ease(LOOK_AHEAD.0 - 0.08, LOOK_AHEAD.0 + 0.12, t);
    let set = ease(LOOK_AHEAD.0 + 0.1, LOOK_AHEAD.1 + 0.1, t);
    let pull = throttle(t);
    let wind = ease(REACH.1 - 0.1, THROW.0, t) * (1.0 - pull.min(1.0)); // he gathers himself before the pull
    let rock = |f: f32, s: f32| (noise(vec3(t * f, s, 0.7)) - 0.5) * 2.0;
    let breath = (t * 2.4).sin();
    let root = engine * Mat4::from_translation(STAND);
    // spine
    let lean = 0.05 + 0.10 * wind - 0.20 * pull - 0.03 * back + 0.006 * rock(2.2, 1.0);
    let hips = Mat4::from_translation(vec3(-0.02 * pull, 0.0, 0.03 * back)) * Mat4::from_rotation_y(-0.42 * back);
    let pivot = |c: Vec3, r: Quat| Mat4::from_translation(c) * Mat4::from_quat(r) * Mat4::from_translation(-c);
    let chest = hips * pivot(vec3(0.0, 1.0, 0.0), Quat::from_rotation_y(-0.62 * back - 0.10 * pull) * Quat::from_rotation_z(-lean) * Quat::from_rotation_x(0.05 * back + 0.008 * rock(1.7, 2.0)));
    let chest = chest * Mat4::from_translation(vec3(0.0, 0.002 * breath, 0.0));
    let yaw = -(0.30 * (1.0 - set) * (1.0 - back) + 0.13 * set + 1.07 * back) + 0.015 * rock(1.5, 3.0);
    let nod = -0.02 - 0.07 * set * (1.0 - 0.5 * pull) + 0.02 * back + 0.10 * pull * 0.6 + 0.012 * rock(2.0, 4.0);
    let neck = chest * pivot(NECK, Quat::from_rotation_y(yaw * 0.4) * Quat::from_rotation_z(nod * 0.4 + lean * 0.5));
    let head = neck * pivot(NECK + vec3(0.01, 0.07, 0.0), Quat::from_rotation_y(yaw * 0.6) * Quat::from_rotation_z(nod * 0.6 + lean * 0.4) * Quat::from_rotation_x(0.05 * back));
    let put = |parts: &mut [Mat4], k: u32, m: Mat4| parts[(P_MAN + k) as usize] = m;
    put(parts, B_HIPS, root * hips);
    put(parts, B_CHEST, root * chest);
    put(parts, B_NECK, root * neck * Mat4::from_translation(HEAD));
    let h = root * head * Mat4::from_translation(HEAD);
    put(parts, B_HEAD, h);
    // eyes, lids, brows
    let look = -(0.10 * (1.0 - back) + 0.10 * back + 0.40 * (eyes_back - back)) + 0.03 * rock(3.0, 5.0) * (1.0 - set);
    let wide = back * 0.9 + 0.15;
    let narrow = set;
    let blink = |c: f32| (1.0 - ((t - c) / 0.075).abs()).max(0.0);
    let shut = blink(LOOK_AHEAD.0 + 0.10).max(blink(LOOK_BACK.0 + 0.16)).powf(0.6);
    let up = lerp(0.31 + 0.07 * wide - 0.10 * narrow, -0.22, shut);
    let low = lerp(0.34 - 0.06 * narrow, 0.24, shut);
    for (s, e, u, l, br) in [(1.0f32, B_EYER, B_LIDR, B_LOWR, B_BROWR), (-1.0, B_EYEL, B_LIDL, B_LOWL, B_BROWL)] {
        let c = h * Mat4::from_translation(mirror(EYE, s));
        put(parts, e, c * Mat4::from_rotation_y(look) * Mat4::from_rotation_z(-0.02));
        put(parts, u, c * Mat4::from_rotation_y(-0.10 * s) * Mat4::from_rotation_z(up));
        put(parts, l, c * Mat4::from_rotation_y(-0.10 * s) * Mat4::from_rotation_z(-low));
        let raise = 0.0042 * back - 0.0040 * set;
        put(parts, br, h * Mat4::from_translation(vec3(0.0, raise, 0.0)) * pivot(vec3(0.08, 0.03, s * 0.03), Quat::from_rotation_x(s * (0.10 * set - 0.06 * back))));
    }
    // arms: the right hand rests on the window ledge, goes to the regulator, throws it; the left holds the handrail ahead
    let man_from_engine = Mat4::from_translation(STAND).inverse();
    let reach = ease(REACH.0, REACH.1, t);
    let ledge = man_from_engine.transform_point3(vec3(-12.02, 2.475, 1.44));
    let g = man_from_engine.transform_point3(grip(t));
    let mid = vec3(0.0, 0.10, -0.02) * (reach * (1.0 - reach) * 4.0);
    let hand = ledge.lerp(g, reach) + mid;
    let ang = lever_angle(t);
    let q_ledge = Quat::from_rotation_y(0.15) * Quat::from_rotation_x(1.25);
    let q_grip = Quat::from_rotation_z(ang) * Quat::from_rotation_y(0.25);
    let qh = q_ledge.slerp(q_grip, reach);
    arm(parts, root, chest, 1.0, hand, qh, B_UPR);
    let rail = man_from_engine.transform_point3(vec3(-11.95, 2.33, 0.62)) + vec3(0.0, 0.004 * breath, 0.0);
    arm(parts, root, chest, -1.0, rail, Quat::from_rotation_y(-0.1) * Quat::from_rotation_x(-1.2), B_UPL);
}
fn arm(parts: &mut [Mat4], root: Mat4, chest: Mat4, s: f32, hand: Vec3, qh: Quat, first: u32) {
    let (sh0, el0, wr0) = (mirror(SH, s), mirror(EL, s), mirror(WR, s));
    let sh = chest.transform_point3(sh0);
    let wrist = hand + qh * vec3(-0.105, 0.0, 0.011 * s);
    let (l1, l2) = (sh0.distance(el0), el0.distance(wr0));
    let d = wrist - sh;
    let dist = d.length().clamp(0.05, l1 + l2 - 0.004);
    let n = d.normalize();
    let a = (l1 * l1 - l2 * l2 + dist * dist) / (2.0 * dist);
    let hgt = (l1 * l1 - a * a).max(0.0).sqrt();
    let pole = vec3(-0.35, -1.0, 0.55 * s);
    let o = (pole - n * pole.dot(n)).normalize();
    let el = sh + n * a + o * hgt;
    let wr = sh + n * dist;
    // turn a rest segment onto a posed one, keeping the elbow's plane
    let frame = |a: Vec3, b: Vec3, side: Vec3| { let x = (b - a).normalize(); let z = x.cross(side).normalize(); Mat3::from_cols(x, z.cross(x), z) };
    let rest_side = (el0 - (sh0 + wr0) * 0.5).normalize();
    let side = o;
    let seg = |a0: Vec3, b0: Vec3, a: Vec3, b: Vec3| {
        let r = frame(a, b, side) * frame(a0, b0, rest_side).transpose();
        Mat4::from_translation(a) * Mat4::from_mat3(r) * Mat4::from_translation(-a0)
    };
    parts[(P_MAN + first) as usize] = root * seg(sh0, el0, sh, el);
    parts[(P_MAN + first + 1) as usize] = root * seg(el0, wr0, el, wr);
    parts[(P_MAN + first + 2) as usize] = root * Mat4::from_translation(wr - wrist + hand) * Mat4::from_quat(qh);
}
