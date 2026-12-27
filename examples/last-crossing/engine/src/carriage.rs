//! The last carriage: a small rigid-body run of its own. Its front is held by the coupling, its bogies by whatever
//! is under them. When the last span goes, the rear falls, the underframe lands on the broken lip, and the carriage
//! hangs there, grinding, until the train hauls it up.
use crate::film::*;
use crate::util::*;

pub struct Carriage {
    rows: Vec<[f32; 6]>, // front height, rear height, roll, grind strength, height and x of the spot that grinds
}
const T0: f32 = 19.5;
const DT: f32 = 1.0 / 960.0;
pub const FRONT_OFF: f32 = -90.0; // front of the last carriage, from the engine's front
const SILL: f32 = 1.02; // the underframe hangs this far above the rail line
const LIP_Y: f32 = -0.42; // the top of the broken edge
impl Carriage {
    pub fn new() -> Self {
        let (m, len, a) = (30000.0f32, 16.0f32, 5.5f32); // mass, length, bogie distance from the centre
        let inertia = m * len * len / 12.0;
        let (mut y, mut v, mut th, mut w, mut roll, mut rv) = (0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32);
        let mut rows = vec![];
        let mut hit = 0.0f32;
        for i in 0..(11.0 / DT) as usize {
            let t = T0 + i as f32 * DT;
            let xf = train_x(t) + FRONT_OFF - table(&SLACK, t);
            let xc = xf - len * 0.5;
            let support = |x: f32, rear: bool| -> f32 {
                if t < LAST_SPAN_DROP || (x > 180.0 && (!rear || t < BANK_GOES)) {
                    0.0
                } else if x < BANK_EDGE {
                    -100.0
                } else {
                    // the wheels are off the rails: they plough up through the broken edge, then ride the sleepers
                    let up = smooth(BANK_EDGE - 0.6, BANK_EDGE + 3.6, x);
                    lerp(LIP_Y - SILL - 0.05, -0.10, up) + (0.10 * (x * 5.0).sin() * (1.0 - up) + 0.045 * (x * 7.5).sin()) * smooth(0.0, 6.0, train_v(t))
                }
            };
            let (mut fy, mut mo) = (-m * GRAVITY, 0.0);
            let (mut grind, mut gx, mut gy) = (0.0f32, xc - a, 0.0f32);
            let mut push = |off: f32, floor: f32, back: f32| -> f32 {
                let py = y + off * th;
                let pv = v + off * w;
                let pen = floor - py;
                if pen <= 0.0 { return 0.0; }
                // springs squash going down and give little back: 30 tonnes thuds, it does not bounce
                let f = ((3.2e6 * pen).min(2.6e6) * if pv > 0.0 { back } else { 1.0 } + 1.5e5 * -pv).max(0.0);
                fy += f;
                mo += f * off;
                f
            };
            push(a, support(xc + a, false), 0.35);
            let f = push(-a, support(xc - a, true), 0.5);
            if t > LAST_SPAN_DROP && f > 0.0 {
                grind = (f / 3.0e5).min(1.6);
                gy = y - a * th;
            }
            // the underframe on the lip
            let off = BANK_EDGE - xc;
            if t > BANK_GOES && off > -a && off < 7.0 {
                let f = push(off, LIP_Y - SILL + 0.05 * (xc * 4.0).sin(), 0.12);
                let touch = LIP_Y - SILL - (y + off * th) > -0.35; // sawing up and down on the edge, it never quite leaves it
                if f <= 0.0 && touch {
                    grind = 0.5;
                    gx = BANK_EDGE;
                    gy = LIP_Y + 0.1;
                }
                if f > 0.0 {
                    grind = (0.55 + f / 4.0e5).min(1.6);
                    gx = BANK_EDGE;
                    gy = LIP_Y + 0.1;
                    if hit < 0.5 && f > 3.0e5 {
                        hit = 1.0;
                        rv += 0.30; // the first blow tips it sideways
                    }
                }
            }
            // the slip knocks it one way, the catch throws it back
            if t >= 21.62 && t - DT < 21.62 { rv += 0.22; w += 0.16; }
            if t >= 22.03 && t - DT < 22.03 { rv -= 0.40; v += 0.35; }
            // coupling to the carriage in front
            let cy = y + 8.0 * th;
            let f = -1.6e6 * cy - 9.0e4 * (v + 8.0 * w);
            fy += f;
            mo += f * 8.0;
            // while it hangs it sways: the wind of the falling bridge and the snatching of the engine keep it going
            let hang = smooth(LAST_SPAN_DROP + 0.4, LAST_SPAN_DROP + 1.0, t) * (1.0 - smooth(22.6, 23.4, t));
            mo += hang * 1.5e5 * (t * 5.2).sin();
            v += fy / m * DT;
            w += mo / inertia * DT;
            y += v * DT;
            th += w * DT;
            rv += (-14.0 * roll - 1.4 * rv + hang * 0.55 * (t * 3.7).sin() + 0.5 * grind * (t * 31.0).sin()) * DT;
            roll += rv * DT;
            rows.push([y + 8.0 * th, y - 8.0 * th, roll, grind, gy, gx]);
        }
        Carriage { rows }
    }
    /// front height, rear height, roll, grind strength, height and x of the spot that grinds
    pub fn at(&self, t: f32) -> [f32; 6] {
        if t <= T0 {
            return [0.0; 6];
        }
        let f = (t - T0) / DT;
        let i = (f as usize).min(self.rows.len() - 2);
        let k = (f - i as f32).clamp(0.0, 1.0);
        std::array::from_fn(|j| lerp(self.rows[i][j], self.rows[i + 1][j], k))
    }
    /// Height of the carriage's floor line at x, if the carriage is over x.
    pub fn under(&self, t: f32, x: f32) -> Option<f32> {
        let xf = train_x(t) + FRONT_OFF - table(&SLACK, t);
        if x > xf || x < xf - 16.0 {
            return None;
        }
        let r = self.at(t);
        Some(lerp(r[0], r[1], (xf - x) / 16.0))
    }
    /// How bright the last carriage's lamps burn: they flicker when it falls and while it hangs.
    pub fn lamps(&self, t: f32) -> f32 {
        let bad = smooth(LAST_SPAN_DROP + 0.25, LAST_SPAN_DROP + 0.45, t) * (1.0 - smooth(23.4, 24.2, t));
        let n = noise(glam::vec3(t * 11.0, 8.0, 0.0)) * 0.7 + noise(glam::vec3(t * 27.0, 9.0, 0.0)) * 0.3;
        1.0 - bad * (0.80 * smooth(0.52, 0.66, n) + 0.12)
    }
}
