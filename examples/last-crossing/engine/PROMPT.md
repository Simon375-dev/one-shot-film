Read SHOT.md. Build that film as a 3D rehearsal in Rust, in this folder, and render it to out/guide.mp4: 1920 x 1080, 24 fps, exactly 720 frames, H.264, silent, one unbroken shot.

An AI video model will use it as its guide. It copies the camera, the size and position of things, how they move, and the light. So surfaces can be plain clay, but the movement and the light have to be right.

What has to be real:
- The collapse is simulated, not animated. Every beam of the viaduct is its own piece, held by joints that break under load. A pier goes, its span loses support, the load moves to the next one. Pieces bend away, spin, hit each other and hit the river. You decide where and when it starts to fail so it keeps the clock in SHOT.md, and the physics decides how each piece falls. Write the solver yourself, and make it give the same result on every run.
- The ice: icicles and plates break off when the ironwork shakes, and fall as thousands of pieces. Snow dust bursts where things hit, and hangs in the air.
- The light: cold moon with real shadows, the headlamp as a beam you can see in the snow, warm windows moving across the ironwork, orange fire in the cab, sparks.
- The steam: a long white plume from the chimney, streaming back over the roofs and lit from below.
- The driver: a simple but well-proportioned figure who does the three things in SHOT.md at the times given.

Rules:
- Rust only, with your own renderer and your own shaders. No game engine, no physics crate, no downloaded models or textures. You may use wgpu, glam, bytemuck, pollster and small helper crates. ffmpeg is installed.
- Keep every number a director would want to change (times, train speed, camera points and lenses, moon, snow, light) in one file, src/film.rs, with a short comment on each line.
- It must be able to render one single frame by number, so you can look at your own work. The full film has to render in under ten minutes on this Mac (M6, 16 GB). Other work is running on it, so never run two renders at once.

Then be the director. Render a contact sheet with a frame every second, open it, and open full-size frames at 0, 4, 7, 11, 15, 16, 19, 21, 25 and 30 seconds. Does each one read in one second on a phone? Is the train always clearly a train? Does it feel huge and dangerous? Give light, weight, camera, collapse and readability a score out of ten in NOTES.md, fix the worst one, and render again. Keep going until every score is at least 8 and you would show it to a film crew. Save each full version as out/pass1.mp4, out/pass2.mp4 and so on.

When you're done, NOTES.md also says how to build and run it, how long a render takes, how many pieces are simulated, and what you changed between passes. Work only inside this folder. Don't ask me anything.
