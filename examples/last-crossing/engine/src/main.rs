//! THE LAST CROSSING: a 30-second shot, simulated and rendered from scratch.
//!   crossing sim                      simulate the collapse once (out/collapse.bin)
//!   crossing frame N [N ...]          render single frames to out/frames/
//!   crossing film out/guide.mp4 [subs] [from] [to]
//!   crossing check                    camera speed, turning speed, and clearance to everything solid
mod bridge;
mod camera;
mod carriage;
mod check;
mod debris;
mod driver;
mod effects;
mod film;
mod mesh;
mod render;
mod sim;
mod terrain;
mod train;
mod util;
use film::*;
use std::io::Write;

fn png(path: &str, data: &[u8]) {
    let mut e = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(path).unwrap()), WIDTH, HEIGHT);
    e.set_color(png::ColorType::Rgba);
    e.set_compression(png::Compression::Fast);
    e.write_header().unwrap().write_image_data(data).unwrap();
}
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    std::fs::create_dir_all("out/frames").unwrap();
    let num = |i: usize, d: usize| a.get(i).and_then(|s| s.parse().ok()).unwrap_or(d);
    match a.first().map(|s| s.as_str()) {
        Some("sim") => sim::Sim::new().run(),
        Some("check") => check::run(),
        Some("clock") => check::clock(),
        Some("frame") => {
            let mut r = render::Renderer::new();
            for s in &a[1..] {
                let f: usize = s.parse().expect("frame number");
                let t = std::time::Instant::now();
                let d = r.frame(f, SUBFRAMES);
                png(&format!("out/frames/f{f:03}.png"), &d);
                println!("frame {f} ({:.2} s in the film) in {:.2} s", f as f32 / FPS, t.elapsed().as_secs_f32());
            }
        }
        Some("film") => {
            let path = a.get(1).cloned().unwrap_or("out/guide.mp4".into());
            let (subs, from, to) = (num(2, SUBFRAMES as usize) as u32, num(3, 0), num(4, FRAMES));
            let mut r = render::Renderer::new();
            let clock = std::time::Instant::now();
            let mut ff = std::process::Command::new("ffmpeg")
                .args(["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", &format!("{WIDTH}x{HEIGHT}"), "-r", &format!("{FPS}"), "-i", "-", "-an", "-vf", "scale=out_color_matrix=bt709:out_range=tv", "-c:v", "libx264", "-preset", "medium", "-crf", "14", "-pix_fmt", "yuv420p", "-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709", "-movflags", "+faststart", &path])
                .stdin(std::process::Stdio::piped()).spawn().expect("ffmpeg");
            let mut pipe = ff.stdin.take().unwrap();
            for f in from..to {
                pipe.write_all(&r.frame(f, subs)).unwrap();
                if f % 48 == 47 { println!("frame {} / {}   {:.0} s", f + 1, to, clock.elapsed().as_secs_f32()); }
            }
            drop(pipe);
            assert!(ff.wait().unwrap().success());
            println!("{path}: {} frames in {:.1} s", to - from, clock.elapsed().as_secs_f32());
        }
        _ => println!("usage: crossing sim | check | frame N ... | film out/guide.mp4 [subs] [from] [to]"),
    }
}
