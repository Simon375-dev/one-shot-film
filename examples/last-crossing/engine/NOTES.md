# THE LAST CROSSING: notes

The film is `out/guide.mp4` (the same file as `out/pass5.mp4`): 1920x1080, 24 fps, 720 frames, H.264, silent, one shot.

## Build and run

    cargo build --release                          # about 11 s from nothing, once the crates are downloaded
    ./target/release/crossing sim                  # simulate the collapse into out/collapse.bin, about 28 s
    ./target/release/crossing film out/guide.mp4   # render the film, about 6.5 minutes
    ./target/release/crossing frame 360            # one picture by number, into out/frames, about 1 s
    ./target/release/crossing check                # camera speed, turning, and distance to iron, train and ground

- `ffmpeg` must be on the PATH. Rendering uses the Mac's GPU (Metal, through wgpu).
- Every number a director would change is in `src/film.rs`. Lines marked [SIM], and the camera path, need `sim` again.
- `./pass.sh N` renders a numbered pass and its contact sheet.

## The numbers (final version)

- Render time: 393 s (6 min 33 s) for 720 frames; each frame is 64 pictures averaged together.
- Simulated: 4,896 iron members + 12,510 pieces of ice = 17,406 pieces. 9,796 joints, of which 9,185 broke; 3,921 members folded.
- The bridge and its ice weigh 3,972 t. Standing still with a train's load on every sleeper, the most loaded joint carries 977 kN and the bridge sags 15 cm. That test sets how strong each joint is.
- 1,440 solver steps per second of film. Run twice, the simulation file is identical (same checksum).
- Code: 3,707 lines of Rust and 500 lines of shader code (WGSL). Crates: wgpu, glam, bytemuck, pollster, rayon, png.
- Camera: top speed 42.6 m/s, no jump. Closest to iron 1.45 m, train 0.94 m, ground 2.03 m. The fastest turn is over the cab roof at 17.0 s.

## Scores

My own scores, out of 10, from the contact sheet and full-size frames.

| Pass | Light | Weight | Camera | Collapse | Readability | Worst thing |
|---|---|---|---|---|---|---|
| 1 | 8 | 7 | 7 | 6.5 | 7 | the dive at 6-7 s was a blur |
| 2 | 8.5 | 8 | 7.5 | 8 | 7.5 | driver at the edge of frame at 13.6-14.1 s |
| 3 | 8.5 | 8.5 | 8 | 8.5 | 7.5 | train hidden above the deck from 9 to 12 s |
| 4 | 8.5 | 8 | 8 | 8 | 8 | a loose rail tumbling in the air at 21.5-23.7 s |
| 5 | 8.5 | 8.5 | 8 | 8.5 | 8 | see "Still weak" |

## What changed between passes

- **1 to 2:** new camera path for the dive, so the falling span fills the picture; shorter shutter and 64 pictures per frame instead of 48; piers start to buckle earlier; rolls and shadows inside the dust; less window light on the snow.
- **2 to 3:** the camera keeps the driver in frame all the way in; an even shorter shutter in the two fast turns; a higher path over the tender; warm window light falling through the sleepers onto the ironwork; thinner, longer steam; more sparks.
- **3 to 4:** the camera comes out from under the bridge after one pier, so the lit train is in view from about 10.3 s; darker last picture.
- **4 to 5:** the loose rail near the lip now drops instead of whipping up.

## Where it is not pure simulation

- The failing front is directed: `film.rs` sets when each stretch loses strength, and 16 % of the joints give way as the front arrives. The rest break under load.
- How fast a piece can be sped up is limited, so a breaking joint cannot fire a piece like a bullet. The last rails also have their spring-back capped, and the two rail stubs left at the end cannot break.
- Falling iron is nudged away if it comes closer than 1.6 m to the lens.
- The train runs at a fixed 18 m/s. Its weight sets the strength of the joints before the film starts, but it does not press on the bridge during the collapse. Only the drop of the last carriage is simulated, on its own.
- The dust wall at 22-25 s comes from its own source at the east lip, timed in `film.rs`. The steam and sparks follow set paths, not a fluid simulation.
- The rock walls and western pines cast no moon shadow; a low western moon would leave the gorge black.

## Still weak

- The leaning pier far behind the train at 0-2.5 s cannot be made out.
- Around 9-10 s the train is hidden above the deck; only its warm light shows.
- The camera goes through one pier, then runs beside the others.
- 17.0-17.4 s is a fast turn over a dark tender.
- 24.5-27 s is nearly all white. That is the design, but it is long.
- The driver is clearly a man doing the three things, but he looks modelled: plastic hair, a lumpy sleeve.
- The snow ledges on the cliffs repeat, most visibly in the last picture.
- The last carriage drops 1.9 m, but it goes by in about half a second.

# Director's round (24 December)

The new film is `out/guide2.mp4` (the same file as `out/pass8.mp4`): 1920x1080, 24 fps, 720 frames, H.264, silent, one shot. `out/guide.mp4` is still the old version. The source now makes the new film, so **render to a new name, not over `guide.mp4`**: `./target/release/crossing film out/guide2.mp4`. The numbers above this section describe pass 5.

## New clock

| Time | What happens |
|---|---|
| 0-13.5 | as pass 5: same camera and same collapse; two small background differences, see below |
| 14.36-14.78 | the driver turns to the lens |
| 14.8-16.2 | face to the lens, 7-8 degrees off it, 1.45 m away, nearly still |
| 16.2-16.5 | turns ahead and reaches |
| 16.5-16.8 | throws the regulator open |
| 17.0-20.2 | over the tender, back along the roofs, down to the lip |
| 20.4-21.2 | the train is dragged from 18 to 3 m/s; the bank breaks back 7 m to x = 187 |
| 20.8-23.0 | the last carriage hangs, its rear end 1.7 to 4.0 m low, sparks at the lip |
| 23.0-23.6 | hauled up over the lip and out of the picture |
| 24.2-24.85 | dust fills the picture; whitest, with almost nothing to see, 24.3-24.7 |
| 25.0-26.3 | looking down past two bent rails to the wreck and the ice |
| 26.3-28.0 | turns from the gorge along the track to the train |
| 27.3 | the train is at rest |
| 28.8-30.0 | last picture, almost still |

## New camera, from 13.5 s

"Cab" positions move with the engine (measured from its front); the others are fixed. Full list with aim points: `CAMERA_TWO` in `src/film.rs`.

| Time | Position (x, y, z) | Lens | What for |
|---|---|---|---|
| 13.95 | cab -12.6, 2.9, 3.8 | 43 | slides back along the cab, closing in |
| 14.75-16.15 | cab -13.6, 3.1, 2.2 | 50 | holds on his face |
| 16.75 | cab -14.0, 3.4, 2.7 | 40 | draws back for the throw |
| 17.20 | 205.2, 5.1, 4.6 | 36 | rises off the cab, turning back |
| 18.15 | 209.6, 7.2, 4.7 | 28 | whole train and the collapse behind |
| 20.20 | 187.0, 4.3, 9.2 | 27 | past the end of the rock |
| 21.40-22.70 | 177.8, 3.5, 11.1 | 34 | the hanging carriage |
| 24.10 | 178.8, 4.3, 10.8 | 26 | back to the gorge |
| 25.40-26.20 | 179.0, 4.6, 9.6 | 24 | looks down |
| 27.10 | 183.6, 3.9, 11.4 | 28 | turns away |
| 28.80-30.0 | 199.2, 2.8, 11.4 | 33 | the train, standing |

Closest to iron 1.45 m, ground 2.99 m, train 0.55 m (at the cab window). No jump: the hardest push is still the old one at 9.58 s, and the hardest turn change is 400 deg/s2 at 16.75 s (pass 5: 419).

## What changed

- **Cab:** camera outside the window and behind him; he turns about 125 degrees; hair slicked back and tied; firelight on one side of the face, moonlight on the other.
- **Last carriage:** it now rests on the lip, swings and grinds. The bank breaks back so there is a drop to hang over. The train slows, then pulls free.
- **Ending:** shorter dust, a real look down, tunnel moved to x = 400, more pines, train at rest in the open.
- **0-13.5 s:** the first pass of this round lost the white hill behind the bridge. The old hill and tunnel are back until 13.5 s and are swapped for the open country while the camera is on the cab. What still differs is a few pines and small changes to the driver (39 dB average match, 34 at worst).

## Scores

My own, out of 10.

| Pass | Light | Weight | Camera | Collapse | Readability | Worst thing |
|---|---|---|---|---|---|---|
| 6 | 8.5 | 8 | 8.5 | 8.5 | 8.5 | hill missing at 7-13 s |
| 7 | 8.5 | 8 | 8.5 | 8.5 | 8.5 | hanging carriage under a third of the picture |
| 8 | 8.5 | 8 | 8.5 | 8.5 | 9 | see below |

## Not simulated

The bank breaking off is set by hand (free fall), and so are the train's speed and the time the last pier lets go. The carriage on the lip has its own small simulation.

## Still weak

- During the hang you see the broken rock under the carriage, but hardly the river: closer in for size cost the view down. The depth only lands at 25 s.
- The train crawls at 3 m/s, not 5: at 5 the carriage is over the lip before 2 s are up. It loses 15 m/s in 0.8 s, which is brutal.
- The rear end drops 4.0 m for a moment, then settles at 2.4-3 m.
- The last pier lets go at 23.0, off screen, so it is seen falling out of the dust at 24.8-25.3.
- The dust is pale blue-grey, never pure white, and the two rails stay faintly visible in it.
- 17.0-17.6 is still a fast turn over a dark tender.
- 26.8-27.6 is mostly empty snow and track before the lamp comes in.
- The driver still looks modelled: shiny skin, white specks along the hairline, a ball for a shoulder.
- Boulders at the foot of the cliff are too round, and the near rock beside the carriage is soft and blurry.

# Round two (24 December)

The new film is `out/guide3.mp4` (the same file as `out/pass11.mp4`): 1920x1080, 24 fps, 720 frames, H.264, silent, one shot. The source now makes this film, so do not render over `guide.mp4` or `guide2.mp4`. The source of `guide2.mp4` is in `../film_v8/`.

## Clock

| Time | What happens |
|---|---|
| 0-5.4 | as guide2 |
| 5.4-6.35 | over the edge into the breaking span; the world slows |
| 6.35-7.72 | quarter speed; a snowy girder turns past (closest 1.9 m, at 7.5 s) with ice and rivets around the lens |
| 7.72-7.86 | time snaps back |
| 8.1-9.6 | under the last carriage, then running backward ahead of the collapse, through the pier at x = 0 |
| 9.6-12.4 | train, falling bridge and moon in one picture; the deck goes about 3 m behind the last carriage |
| 12.9-14.4 | up to the cab window |
| 14.8-16.2 | the driver's face to the lens, 7-8 degrees off it |
| 16.5-16.8 | throws the regulator open |
| 16.65-17.7 | firebox flares, fire and sparks from the chimney, driving wheels slip, then bite |
| 17.3-18.2 | turn over the tender, back along the roofs |
| 20.8-23.0 | the last carriage hangs (36-41 % of the picture until 22.8) |
| 21.6-22.0 | the train is jerked back about 1 m |
| 22.4-23.6 | the engine wins; up over the lip and out of the picture |
| 24.04-24.5 | whitest: 0.5 s with almost nothing to see |
| 24.6-26.3 | the look down to the wreck |
| 26.7 | the red rear end comes into the picture, about 0.4 s after the camera starts to turn |
| 25.5 | the train is at rest (still off screen) |
| 28.8-30.0 | last picture, almost still |

## The time curve

One table, `PACE` in `src/film.rs`: screen time, then how fast the world runs. Smooth in between.

| Screen time | Speed of the world |
|---|---|
| to 5.95 | 1 |
| 6.35-7.72 | 0.25 |
| 7.86-12.1 | 1.21 |
| 12.6-17.5 | 1 (0.23 s behind the screen) |
| 17.8-19.7 | 1.125 |
| from 20.0 | 1 (both clocks agree) |

Train, wheels, collapse, steam, snow, sparks, dust, driver and the length of the motion blur all read it. The camera, exposure and dust clearing run on screen time. `./target/release/crossing clock` prints both clocks. The simulation is now written down 96 times a second instead of 24, so `out/collapse.bin` is 2.2 GB.

## New camera

"Train" positions move with the engine (measured from its front); the others are fixed. Every key and aim point: `CAMERA_TWO` in `src/film.rs`. The cab (13.95-16.15) is unchanged.

| Time | Position (x, y, z) | Lens | What for |
|---|---|---|---|
| 6.35 | -104.0, -4.8, 9.8 | 25 | beside the falling iron |
| 7.00 | -101.5, -8.2, 10.6 | 24 | tail of the train above |
| 7.60 | -97.0, -11.6, 10.4 | 24 | still gliding |
| 8.10 | -82.0, -16.0, 10.0 | 24 | under the last carriage |
| 8.60 | -56.0, -19.8, 9.4 | 23 | turned to look back |
| 9.62 | 0.6, -19.5, 1.5 | 23 | through the pier |
| 11.05 | 57.0, -12.0, 16.5 | 25 | train and collapse together |
| 12.40 | train -18.5, -1.8, 14.5 | 28 | level with the train |
| 16.72 | train -14.1, 3.5, 2.8 | 38 | draws back |
| 17.08 | train -15.4, 4.8, 5.6 | 27 | the column of fire |
| 17.45 | train -17.6, 5.9, 6.9 | 25 | turning |
| 17.85 | train -21.6, 6.7, 6.7 | 25 | along the tender |
| 18.30 | 206.5, 7.2, 5.4 | 26.5 | whole train, collapse behind |
| 20.20 | 187.0, 4.3, 9.2 | 27 | past the end of the rock |
| 21.40 | 176.8, 3.6, 11.9 | 32.5 | it hangs |
| 22.40 | 176.8, 3.4, 11.5 | 32.5 | slips, still hangs |
| 23.05 | 177.4, 3.5, 11.0 | 32 | the engine wins |
| 24.10 | 178.8, 4.3, 10.8 | 26 | back to the gorge |
| 25.40 | 179.0, 4.6, 9.6 | 24 | looks down |
| 26.90 | 181.6, 4.0, 10.8 | 26 | turns away |
| 28.50 | 188.6, 2.8, 11.4 | 33 | the train, standing |

Closest to iron 1.45 m, ground 2.99 m, train 0.43 m (at the cab). Hardest push 56 m/s2 at 9.62 s (guide2: 48); hardest turn change 480 deg/s2 at 17.08 s (guide2: 400). No jump.

## Numbers

- 4,896 iron members, 12,510 pieces of ice, 9,796 joints. 9,202 joints broke, 3,903 members folded.
- Render time: 366 s (6 min 6 s) for 720 frames, 64 pictures averaged per frame. Simulation: 27 s.
- Code: 4,195 lines of Rust and 507 lines of shader code.

## Scores

My own, out of 10.

| Film | Light | Weight | Camera | Collapse | Readability | Worst thing |
|---|---|---|---|---|---|---|
| guide2 (pass 8) | 8.5 | 8 | 8.5 | 8.5 | 9 | empty snow at 27 s, dark turn at 17 s |
| pass 9 | 8.5 | 8.5 | 8.5 | 9 | 8.5 | chimney fire burned out to white, white held 0.67 s |
| pass 10 | 9 | 8.5 | 8.5 | 9 | 8.5 | hanging carriage 31-35 % of the picture |
| guide3 (pass 11) | 9 | 8.5 | 8.5 | 9 | 8.5 | see below |

## Not simulated

On top of the earlier list: the big girder and 90 bits of ice, rivets and splinters around the lens in the slow motion are placed by hand and fall freely. The slip back, the coupling jerk, the wheel slip and the fire are set by hand.

## Still weak

- 5.6-6.3 s, before the girder arrives, is a blur of crossing iron.
- 8.1-9.6 s: dark, seen from below, and the train is hidden behind the deck until about 10.5 s.
- The camera passes beside the column of sparks, not through it. By 17.7 s the light is gone and the dark tender fills the lower half.
- The slip is about a metre and small on screen: the lamp moves some 8 % of the picture width.
- The carriage windows flicker hard while it hangs. A video model may read that as strobing.
- For about 0.4 s after the camera leaves the gorge it shows rock and rails, before the red carriage comes in.
- The driver still looks modelled, and the near rock beside the hanging carriage is soft and blurry.
