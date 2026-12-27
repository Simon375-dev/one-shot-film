//! THE LAST CROSSING: every number a director would want to change lives here.
//! Metres, seconds, degrees. X = direction of travel, Y = up, Z = to the side. Rail top is y = 0.
//! After changing anything marked [SIM], run `crossing sim` again before rendering.

// ───────────────────────── picture ─────────────────────────
pub const WIDTH: u32 = 1920; // picture width in pixels
pub const HEIGHT: u32 = 1080; // picture height in pixels
pub const FPS: f32 = 24.0; // frames per second
pub const FRAMES: usize = 720; // length of the film in frames (30 s)
/// Part of each frame the shutter is open, (time, share): 0.4 = 144 degrees, shorter in the fast turns so the picture stays readable.
pub const SHUTTER: [(f32, f32); 12] = [
    (5.9, 0.40), (6.4, 0.25), (8.6, 0.20), (9.0, 0.36), // the dive, and the snap back to full speed
    (16.7, 0.40), (17.1, 0.20), (17.9, 0.20), (18.3, 0.40), // over the cab roof
    (26.4, 0.40), (26.9, 0.24), (27.8, 0.24), (28.3, 0.40), // the turn from the gorge to the train
];
pub const SUBFRAMES: u32 = 64; // pictures averaged into each frame (motion blur, soft shadows, clean edges)

// ───────────────────────── time ─────────────────────────
/// How fast the world runs, (time on screen, speed): 1 = real time, 0.25 = quarter speed. Smooth in between. [SIM]
/// Everything that moves reads this one curve through `world()`: iron, ice, dust, train, wheels, steam, snow, sparks, fire,
/// the driver. Only the camera, the shutter and the exposure live in screen time. Times below marked "world" are on the world's clock.
pub const PACE: [(f32, f32); 10] = [
    (5.95, 1.0), (6.35, 0.25), (7.72, 0.25), (7.86, 1.21), // slow motion inside the breaking span: eases in, snaps out
    (12.1, 1.21), (12.6, 1.0), // the race beside the bridge pays most of it back
    (17.5, 1.0), (17.8, 1.125), (19.7, 1.125), (20.0, 1.0), // the ride over the roofs pays the rest; from 20 s on both clocks agree
];
pub const LATE: f32 = 0.23; // how far the world's clock is behind the screen while we are in the cab

// ───────────────────────── the train ─────────────────────────
pub const TRAIN_SPEED: f32 = 18.0; // m/s until the last carriage drags [SIM]
pub const ENGINE_FRONT_AT_0: f32 = -90.0; // where the engine's front is at t = 0 [SIM]
/// The train's speed once the last carriage drags on the edge: (time, m/s), smooth in between. Before the first line it does TRAIN_SPEED. [SIM]
pub const TRAIN_DRAG: [(f32, f32); 9] = [
    (20.4, 18.0), (21.1, 1.3), // the hanging carriage bites into the lip
    (21.55, 1.3), // the engine fights it
    (21.80, -4.4), (22.03, 0.0), // and loses: everything slips back a metre
    (22.25, 0.0), // a heartbeat
    (23.2, 13.0), (23.7, 13.0), // it wins
    (25.5, 0.0), // and stops on the safe side
];
/// The coupling of the last carriage: how far it stretches open, (time, metres). It gives before the train does. [SIM]
pub const SLACK: [(f32, f32); 6] = [(20.7, 0.0), (21.1, 0.12), (21.5, 0.12), (21.66, 0.42), (22.0, 0.42), (22.12, 0.10)];
/// The driving wheels spin faster than the train goes, (world time, m/s too fast).
pub const WHEEL_SLIP: [(f32, f32); 9] = [
    (THROW.0 + 0.10, 0.0), (THROW.0 + 0.28, 17.0), (THROW.0 + 0.95, 14.0), (THROW.0 + 1.25, 0.0), // he opens the regulator: they slip, then bite
    (20.8, 0.0), (21.1, 9.0), (21.9, 15.0), (22.2, 11.0), (22.6, 0.0), // the tug of war
];
pub const CARRIAGES: usize = 5; // carriages behind the tender
pub const TRAIN_LEN: f32 = 106.0; // engine 14 + tender 7 + 5 x 16 + gaps
pub const LAMP_POWER: f32 = 4200.0; // brightness of the headlamp beam
pub const LAMP_COLOR: [f32; 3] = [1.0, 0.76, 0.44]; // headlamp, warm
pub const LAMP_DOWN: f32 = 2.2; // degrees the headlamp points down
pub const FIRE_POWER: f32 = 9.0; // firebox light in the cab
pub const FIRE_COLOR: [f32; 3] = [1.0, 0.40, 0.11]; // firebox, orange
pub const FIRE_SURGE: f32 = 1.5; // how much brighter the fire stays once the regulator is open
pub const FLARE_FIRE: f32 = 5.0; // the first rush of draught: how many times brighter the firebox flares
pub const FLARE_POWER: f32 = 170.0; // light of the fire that shoots out of the chimney
pub const FLARE_SPARKS: f32 = 9500.0; // sparks a second out of the chimney at the peak
pub const WHEEL_SPARKS: f32 = 3000.0; // sparks a second off the slipping wheels
pub const WINDOW_POWER: f32 = 22.0; // light the carriage windows throw on the ironwork
pub const WINDOW_COLOR: [f32; 3] = [1.0, 0.66, 0.32]; // carriage windows, warm
pub const STEAM_DENSITY: f32 = 1.0; // how thick the chimney plume is
pub const STEAM_DRIFT: f32 = -3.0; // side wind on the plume in m/s (minus = away from the camera side)

// ───────────────────────── the failure ─────────────────────────
/// The failing front, (time, x). It runs east and never stops. [SIM]
pub const FRONT: [(f32, f32); 3] = [(1.2, -180.0), (5.2, -106.0), (21.0, 180.0)]; // starts, passes under the tail, reaches the east lip [SIM]
pub const LAST_SPAN_DROP: f32 = 20.2; // the last span loses its pier and goes, all at once [SIM]
pub const BANK_EDGE: f32 = 187.0; // the bank under the bridge's landing breaks away back to here; this is the lip the carriage hangs on [SIM]
pub const BANK_GOES: f32 = 20.45; // when it does, just behind the last carriage's front wheels [SIM]
pub const LAST_PIER_GOES: f32 = 23.0; // the last pier stands alone until now [SIM]
pub const PIER_LEAD: f32 = 55.0; // metres ahead of the front at which a pier's lower part starts to buckle [SIM]
pub const WEAK_SHARE: f32 = 0.16; // share of joints that give way as the front reaches them (the rest break by load) [SIM]
pub const SAFETY: (f32, f32) = (1.4, 4.0); // strength of the other joints, times the load they carried standing still [SIM]
/// Which way each pier goes first: (along x, toward +z). Pier 1 is the western one. [SIM]
pub const PIER_LEAN: [(f32, f32); 11] = [
    (-0.2, 1.0), (0.6, 0.7), (-0.5, 0.8), (0.8, -0.5), (-0.3, 0.9), (0.7, 0.6), // piers 1 to 6
    (-0.8, -0.4), (0.5, 0.8), (-0.6, 0.7), (0.4, -0.8), (-0.7, 0.6), // piers 7 to 11
];
pub const SEED: u32 = 1907; // the one random seed; same seed, same collapse [SIM]

// ───────────────────────── ice ─────────────────────────
pub const ICICLES_PER_SPAN: usize = 480; // icicles hanging under each 30 m of deck [SIM]
pub const PLATES_PER_SPAN: usize = 260; // ice plates and crusts on each 30 m of deck [SIM]
pub const ICE_PER_PIER: usize = 330; // icicles and plates on each pier [SIM]
pub const ICICLE_MAX: f32 = 3.0; // longest icicle [SIM]
pub const SHAKE_SHARE: f32 = 0.55; // share of the ice that the passing train alone shakes off [SIM]

// ───────────────────────── moon, sky, air ─────────────────────────
pub const MOON_ELEVATION: f32 = 18.5; // height of the moon above the horizon
pub const MOON_AZIMUTH: f32 = 13.0; // degrees from due west toward +z (it stands left of the bridge when we look west)
pub const MOON_POWER: f32 = 1.6; // moonlight
pub const MOON_COLOR: [f32; 3] = [0.60, 0.76, 1.0]; // cold blue white
pub const AMBIENT: f32 = 0.27; // light from the sky into the shadows
pub const HAZE: f32 = 0.00028; // frost haze in the air (makes beams visible)
pub const SNOW_FLAKES: u32 = 42000; // flakes around the camera
pub const SNOW_FALL: f32 = 1.5; // m/s down
pub const WIND: [f32; 3] = [0.9, 0.0, -1.1]; // m/s, carries snow and dust
/// Exposure over the film, (time, stops-like multiplier). Smoothed between the points.
pub const EXPOSURE: [(f32, f32); 13] = [
    (0.0, 0.42), (5.5, 0.46), // on the deck
    (8.0, 0.55), (13.0, 0.52), // under the bridge, opened up a little
    (14.3, 0.46), (16.8, 0.46), // the cab
    (17.2, 0.62), (17.9, 0.46), // lifted for the dark tender
    (24.0, 0.46), (24.5, 0.66), (25.2, 0.50), // the lip, the white, then the look down
    (26.6, 0.50), (28.2, 0.46), // the train on the safe side
];

// ───────────────────────── the dust ─────────────────────────
pub const DUST_DENSITY: f32 = 1.0; // thickness of all snow and ice dust
/// The wall that rises out of the gorge at the east lip: (first puff, last puff, speed up in m/s). [SIM]
pub const DUST_WALL: (f32, f32, f32) = (22.5, 24.2, 66.0); // the wall of dust [SIM]
pub const DUST_CLEAR: (f32, f32) = (24.14, 25.1); // the dust starts to thin, and is nearly gone
pub const DUST_LEFT: f32 = 0.0004; // how much of it still hangs in the gorge at the end

// ───────────────────────── the driver ─────────────────────────
pub const LOOK_BACK: (f32, f32) = (14.36 - LATE, 14.78 - LATE); // he turns to what is coming behind him, almost into the lens (starts, there)
pub const LOOK_AHEAD: (f32, f32) = (16.20 - LATE, 16.52 - LATE); // he turns back to the line ahead, jaw set
pub const REACH: (f32, f32) = (16.16 - LATE, 16.50 - LATE); // his hand goes to the regulator
pub const THROW: (f32, f32) = (16.52 - LATE, 16.80 - LATE); // he throws it open
pub const FIRE_KICK: f32 = 3.6; // firelight thrown back off the cab side onto his face while he looks at us

// ───────────────────────── the safe side ─────────────────────────
pub const TUNNEL_X: f32 = 400.0; // the tunnel mouth, far enough east that the train stops in the open

pub const HILL_SWAP: f32 = 13.4; // world time at which the hill of the opening shots gives way to the open country, while we look into the cab

// ───────────────────────── the girder that turns past in the slow motion ─────────────────────────
pub const HERO_LEN: f32 = 5.4; // metres
/// (screen time, where it is then as the camera sees it: right, up, ahead; its speed in the world; how it lies: roll, turn, tip; its spin about right, up, ahead)
pub const HERO: (f32, [f32; 3], [f32; 3], [f32; 3], [f32; 3]) = (7.0, [-0.9, 0.35, 3.4], [2.0, -11.0, 1.0], [0.5, 0.5, 0.3], [1.6, 5.0, -4.2]);

// ───────────────────────── the camera ─────────────────────────
/// What a camera point is measured from.
#[derive(Clone, Copy, PartialEq)]
pub enum From {
    World, // plain world position
    Train, // x is measured from the engine's front, so the point rides with the train
}
/// One point on the one camera path. `look` is the spot in the middle of the picture, same frame as `at`.
pub struct Cam {
    pub t: f32,         // time
    pub from: From,     // world or riding with the train
    pub at: [f32; 3],   // where the camera is
    pub look: [f32; 3], // what it looks at
    pub lens: f32,      // focal length in mm (36 mm wide sensor)
    pub roll: f32,      // degrees, plus = horizon tips clockwise in the picture
}
const fn w(t: f32, at: [f32; 3], look: [f32; 3], lens: f32, roll: f32) -> Cam {
    Cam { t, from: From::World, at, look, lens, roll }
}
const fn r(t: f32, at: [f32; 3], look: [f32; 3], lens: f32, roll: f32) -> Cam {
    Cam { t, from: From::Train, at, look, lens, roll }
}
/// Part one, used until CAMERA_JOIN: the approved opening. The points after the join only keep its curve as it was.
pub const CAMERA_ONE: &[Cam] = &[
    // the lamp comes at us
    w(0.0, [-50.0, 1.6, 4.5], [-90.0, 2.6, -3.0], 28.0, 0.0), // deck edge, looking west: the headlamp far off, the lens already gliding toward it
    w(1.25, [-62.5, 1.6, 4.5], [-92.5, 2.6, -3.5], 28.0, 0.0), // same glide, same height
    // the train tears past
    w(2.5, [-75.0, 1.6, 4.5], [-100.0, 1.6, -4.0], 28.0, 0.0), // the engine reaches us and goes by
    w(3.75, [-87.5, 1.6, 4.5], [-112.0, 1.0, -4.0], 28.0, 0.0), // carriage windows fill the right of the picture
    w(4.9, [-99.0, 1.7, 4.6], [-122.0, -0.6, -4.0], 28.0, 0.0), // the red tail lamp leaves; the deck behind it is dropping
    // over the edge and down
    w(5.6, [-104.5, 1.0, 6.6], [-119.0, -6.5, -3.0], 27.0, -4.0), // tips over the edge
    // falling with it: the span we stood on goes down in front of us, the river far below
    w(6.35, [-105.0, -8.0, 13.5], [-108.0, -18.0, -2.0], 25.0, -7.0), // falling beside the span that just went
    w(7.15, [-91.0, -19.0, 21.0], [-75.0, -16.5, 0.0], 24.0, -6.0), // low over the river, turning east
    w(8.1, [-58.5, -21.5, 20.0], [-28.0, -8.0, -1.0], 24.0, -2.0), // the whole lit train on the bridge above
    // the race under the bridge: in between the piers, through one of them, and out again
    w(8.85, [-30.5, -21.0, 8.9], [8.0, -8.0, -0.5], 23.0, 3.0), // swings in under the bridge
    w(9.42, [-7.6, -19.9, 1.8], [32.0, -8.5, 0.2], 23.0, 4.0), // lines up with the opening in the pier
    w(9.62, [0.6, -19.5, 1.5], [40.0, -8.5, 0.3], 23.0, 4.0), // through the pier at x = 0
    w(10.3, [27.5, -16.5, 9.5], [66.0, -4.0, 0.0], 24.0, -3.0), // swings out past the next pier, windows above
    w(11.05, [57.0, -12.0, 16.0], [92.0, 0.0, 0.0], 25.0, -2.0), // the lit train over us, piers going beside it
    w(11.8, [87.0, -8.6, 16.5], [117.0, 1.4, 0.0], 27.0, -1.0), // climbing, engine above and ahead
    w(12.5, [114.0, -4.2, 13.6], [131.0, 1.9, 0.0], 29.0, 0.0), // up past the edge of the deck
    // up to the cab
    r(13.25, [-10.6, 1.6, 8.6], [-10.2, 2.6, 0.0], 33.0, 0.0), // level with the engine, cab in the middle
    r(13.75, [-11.6, 2.7, 4.9], [-11.9, 2.95, 0.6], 40.0, 0.0), // closing in on the cab window
    r(14.2, [-11.95, 3.12, 2.72], [-12.33, 3.06, 1.02], 50.0, 0.0), // 1.6 m from his face, eye height
    r(15.4, [-11.90, 3.12, 2.70], [-12.32, 3.05, 1.02], 50.0, 0.0), // holds
    r(16.7, [-11.92, 3.13, 2.70], [-12.34, 3.05, 1.02], 50.0, 0.0), // holds until the throttle is open
    // over the roof and back along the train
    w(17.2, [205.6, 5.5, 5.4], [197.0, 2.6, -0.4], 40.0, 0.0), // rises off the cab, starts to turn back
    w(17.75, [206.6, 6.6, 4.1], [190.0, 2.9, -0.8], 31.0, 0.0), // over the tender
];
pub const CAMERA_JOIN: f32 = 5.4; // here part two takes over, at the same place, speed and direction
pub const CAMERA_TWO: &[Cam] = &[
    // down through the breaking span while time all but stops
    w(5.75, [-105.0, 0.0, 6.8], [-116.0, -7.5, -3.0], 27.0, -4.0), // tips over the edge
    w(6.35, [-104.0, -4.8, 9.8], [-96.0, -7.0, -1.0], 25.0, -5.0), // out beside the falling iron
    w(7.00, [-101.5, -8.2, 10.6], [-84.0, 0.0, 0.0], 24.0, -3.0), // the tail of the train above, everything hanging in the air
    w(7.60, [-97.0, -11.6, 10.4], [-79.5, 0.0, 0.0], 24.0, -1.0), // still gliding
    // time snaps back: under the tail and ahead of it, looking back at the bridge coming down at its heels
    w(8.10, [-82.0, -16.0, 10.0], [-71.0, -3.0, -1.0], 24.0, 1.0), // passing under the last carriage
    w(8.60, [-56.0, -19.8, 9.4], [-64.0, -4.0, -1.0], 23.0, 2.0), // turned to look back
    w(9.15, [-23.0, -20.3, 4.6], [-52.0, -8.0, -0.5], 23.0, 2.0), // running backward ahead of the collapse
    w(9.62, [0.6, -19.5, 1.5], [-32.0, -10.0, 0.0], 23.0, 2.0), // through the pier at x = 0
    w(10.30, [28.0, -16.5, 9.5], [-8.0, -7.0, 0.0], 24.0, 0.0), // it folds behind us
    w(11.05, [57.0, -12.0, 16.5], [18.0, -4.5, 0.0], 25.0, 0.0), // out to the side: train and collapse in one picture
    w(11.80, [87.0, -7.0, 17.5], [55.0, -2.0, 0.0], 26.0, 0.0), // climbing along the carriages
    r(12.40, [-18.5, -1.8, 14.5], [-26.0, 1.0, 0.0], 28.0, 0.0), // level with the train
    // up to the cab
    r(12.95, [-12.6, 1.0, 10.4], [-13.2, 2.4, 0.0], 32.0, 0.0), // the cab slides into the middle
    r(13.50, [-11.7, 2.35, 6.0], [-11.7, 2.85, 0.4], 37.0, 0.0), // closing in on the cab window
    r(13.95, [-12.62, 2.92, 3.80], [-12.45, 3.02, 0.90], 43.0, 0.0), // slides back along the cab while closing in
    r(14.40, [-13.46, 3.13, 2.42], [-12.56, 3.03, 0.94], 50.0, 0.0), // almost there as he starts to turn
    r(14.75, [-13.56, 3.14, 2.19], [-12.58, 3.04, 0.94], 50.0, 0.0), // 1.6 m from his face, eye height
    r(16.15, [-13.55, 3.14, 2.17], [-12.58, 3.04, 0.94], 50.0, 0.0), // holds his look
    r(16.72, [-14.05, 3.45, 2.80], [-12.0, 3.05, 0.86], 38.0, 0.0), // draws back as he throws the regulator open
    // the engine answers: along the boiler to the fire in the chimney, then round over the roof in its sparks
    r(17.08, [-15.4, 4.8, 5.6], [-6.4, 4.7, 0.0], 27.0, 0.0), // the column of fire
    r(17.45, [-17.6, 5.9, 6.9], [-13.6, 4.0, 0.0], 25.0, 0.0), // turning in the sparks, the train always in the picture
    r(17.85, [-21.6, 6.7, 6.7], [-25.4, 3.2, 0.0], 25.0, 0.0), // along the tender and the first windows
    // back along the train
    w(18.30, [206.5, 7.2, 5.4], [184.0, 1.4, -1.2], 26.5, 0.0), // the whole train below, the collapse behind it
    w(18.85, [203.0, 6.9, 4.8], [171.0, 0.0, -1.0], 27.0, 0.0), // back along the carriage roofs
    w(19.50, [195.5, 5.6, 6.0], [165.0, -0.6, -1.2], 27.0, 0.0), // down the side of the train toward the lip
    // the lip: out over the edge, square on to the carriage that is about to fall
    w(20.20, [187.0, 4.3, 9.2], [171.0, 0.2, -0.5], 27.0, 0.0), // slides past the end of the rock
    w(20.80, [178.4, 3.9, 11.5], [178.8, -0.8, 0.0], 30.5, 0.0), // the rear end drops
    w(21.40, [176.8, 3.6, 11.9], [180.6, -1.2, 0.0], 32.5, 0.0), // it hangs
    w(22.40, [176.8, 3.4, 11.5], [180.6, -1.2, 0.0], 32.5, 0.0), // slips, and still hangs
    w(23.05, [177.4, 3.5, 11.0], [183.4, -0.9, 0.0], 32.0, 0.0), // the engine wins
    w(23.50, [178.4, 3.8, 10.8], [184.6, -1.0, 0.0], 29.0, 0.0), // ripped up and past
    w(24.10, [178.8, 4.3, 10.8], [168.0, -4.0, 0.0], 26.0, 0.0), // back to the gorge: the last pier goes
    // the look down
    w(24.75, [179.0, 4.6, 10.2], [170.0, -7.0, 0.0], 25.0, 0.0), // tilts down inside the white
    w(25.40, [179.0, 4.6, 9.6], [170.8, -9.5, 0.6], 24.0, 0.0), // past the two bent rails to the wreck below
    w(26.15, [179.4, 4.4, 9.8], [171.8, -9.0, 0.0], 24.0, 0.0), // holds
    // they made it
    w(26.90, [181.6, 4.0, 10.8], [191.0, 0.6, 0.0], 26.0, 0.0), // turns away from the gorge; the red lamp is already there
    w(27.70, [186.0, 3.2, 11.4], [200.0, 1.9, 0.4], 30.0, 0.0), // finds the train
    w(28.50, [188.6, 2.8, 11.4], [206.9, 2.1, 0.0], 33.0, 0.0), // the train, standing
    w(30.40, [189.0, 2.8, 11.4], [207.3, 2.1, 0.0], 33.0, 0.0), // stillness (past the last frame, so nothing brakes in view)
];
pub const CAMERA_SHAKE: f32 = 0.012; // metres of hand-held movement at the loudest moments
pub const CAMERA_GUARD: f32 = 1.6; // falling iron never comes closer to the lens than this [SIM]

// ───────────────────────── simulation ─────────────────────────
pub const SUBSTEPS: usize = 60; // physics steps per 1/24 s [SIM]
pub const SNAPS: usize = 4; // how often the simulation is written down per 1/24 s, so slow motion stays smooth [SIM]
pub const PREROLL: f32 = 2.0; // seconds simulated before the first frame (ice is already falling) [SIM]
pub const GRAVITY: f32 = 9.81; // [SIM]
