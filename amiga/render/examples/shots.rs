//! Draws five views to PNG and counts the work: `cargo run --release --example shots -- data/downtown.oca shots`.
//! With `count` at the end it also counts every instruction, which takes some minutes. With the name of a text file there it
//! draws other views: lines of name, x, y, z, yaw, pitch in metres and degrees, then `night` or `fire` if wanted.
//! Only this program knows a PC; the library it uses has neither std nor floating point.

#[cfg(all(windows, target_arch = "x86_64"))]
#[path = "../../bevy/stand-in/src/steps.rs"]
mod steps;

use oc_amiga_render::{
    city::City,
    effects::{Burst, Effects},
    fixed::*,
    front::*,
    gl::*,
    soft::Soft,
};
use std::{error::Error, fs, io::BufWriter, path::Path, time::Instant};

#[derive(Clone)]
struct Shot {
    name: String,
    x: f32,
    y: f32,
    z: f32,
    yaw: f32,
    pitch: f32,
    night: bool,
    fire: bool,
}
const SHOTS: &str = "
1-street 120 3.2 251 84 2
2-crossing 300 5.5 262 48 8
3-towers 322 1.7 252 306 -18
4-roofs 60 96 40 42 22
5-night 336 9 246 302 -6 night";

fn shots(text: &str) -> Result<Vec<Shot>, Box<dyn Error>> {
    let mut all = Vec::new();
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let words: Vec<&str> = line.split_whitespace().collect();
        let [name, x, y, z, yaw, pitch, rest @ ..] = &words[..] else { return Err(format!("not a view: {line}").into()) };
        let [x, y, z, yaw, pitch] = [x, y, z, yaw, pitch].map(|w| w.parse::<f32>());
        let (night, fire) = (rest.contains(&"night"), rest.contains(&"fire"));
        all.push(Shot { name: name.to_string(), x: x?, y: y?, z: z?, yaw: yaw?, pitch: pitch?, night, fire });
    }
    Ok(all)
}

/// A shot, a fire and a cloud of smoke eight metres ahead, half a second old; the shot is fresh.
fn effects(city: &mut City, s: &Shot, r: &Reciprocals) {
    let (sin, cos) = s.yaw.to_radians().sin_cos();
    let fx = |v: f32| (v * 65536.0) as i32;
    let at =
        |ahead: f32, right: f32, up: f32| V3 { x: fx(s.x + sin * ahead - cos * right), y: fx(up), z: fx(s.z + cos * ahead + sin * right) };
    let still = V3 { x: 0, y: 0, z: 0 };
    let mut all = Effects::new(64);
    for _ in 0..12 {
        all.burst(Burst::Flame, at(9.0, -1.5, 0.4), still, fx(1.0));
        all.burst(Burst::Smoke, at(9.0, -1.5, 1.6), still, fx(1.0));
        all.step(fx(0.05));
    }
    all.burst(Burst::Spark, at(8.0, 0.5, 1.0), still, fx(1.0));
    all.burst(Burst::Muzzle, at(6.0, 2.0, 1.4), V3 { x: fx(-cos), y: 0, z: fx(sin) }, fx(1.0));
    all.show(r, at(0.0, 0.0, s.y), &mut city.movers);
}

fn eye(s: &Shot) -> Eye {
    let fx = |v: f32| (v * 65536.0) as i32;
    let turn = |d: f32| (d / 360.0 * 65536.0).round() as i32 as u16;
    Eye { at: V3 { x: fx(s.x), y: fx(s.y), z: fx(s.z) }, yaw: turn(s.yaw), pitch: turn(s.pitch), night: s.night }
}

/// Stands in for the library on the other side: counts calls, corners and the pixels they would fill.
#[derive(Default)]
struct Counter {
    all: Vec<Vertex>,
    size: (f64, f64),
    projection: [f64; 16],
    view: [f64; 16],
    model: Option<[f64; 16]>,
    skin: u16,
    depth: bool,
    calls: u32,
    vertices: u32,
    models: u32,
    seen: u32,
    away: u32,
    fill: f64,
    textured: f64,
    /// Pixels a depth test would let through, in the order they come.
    passed: f64,
    buffer: Vec<f32>,
}
fn floats(m: &Matrix) -> [f64; 16] {
    m.map(|b| f32::from_bits(b) as f64)
}
fn turn(m: &[f64; 16], v: [f64; 4]) -> [f64; 4] {
    std::array::from_fn(|r| (0..4).map(|c| m[c * 4 + r] * v[c]).sum())
}
impl Gl for Counter {
    fn texture(&mut self, _: u16, _: u8, _: u16, _: &[u16]) {}
    fn vertices(&mut self, all: Vec<Vertex>) {
        self.all = all;
    }
    fn repaint(&mut self, _: u32, _: &[[u8; 4]]) {}
    fn replace(&mut self, first: u32, with: &[Vertex]) {
        self.all[first as usize * 4..][..with.len()].copy_from_slice(with);
    }
    fn begin(&mut self, projection: &Matrix, view: &Matrix, _: &Fog) {
        (self.projection, self.view) = (floats(projection), floats(view));
        self.buffer = vec![f32::MAX; (self.size.0 * self.size.1) as usize];
        self.calls += 4;
    }
    fn depth(&mut self, on: bool) {
        self.depth = on;
        self.calls += 1;
    }
    fn skin(&mut self, id: u16) {
        self.calls += (self.skin != id) as u32;
        self.skin = id;
    }
    fn model(&mut self, matrix: Option<&Matrix>) {
        self.model = matrix.map(floats);
        self.calls += 3;
        self.models += matrix.is_some() as u32;
    }
    fn quads(&mut self, first: u32, count: u32) {
        self.calls += 1;
        self.vertices += count;
        for quad in self.all[first as usize..][..count as usize].to_vec().chunks_exact(4) {
            let corners: Vec<[f64; 4]> = quad
                .iter()
                .map(|v| {
                    let p = v.place.map(|b| f32::from_bits(b) as f64);
                    let p = self.model.map_or([p[0], p[1], p[2], 1.0], |m| turn(&m, [p[0], p[1], p[2], 1.0]));
                    turn(&self.projection, turn(&self.view, p))
                })
                .collect();
            let mut poly = corners;
            for side in 0..5 {
                let inside = |p: &[f64; 4]| match side {
                    0 => p[2] + p[3],
                    1 => p[3] + p[0],
                    2 => p[3] - p[0],
                    3 => p[3] + p[1],
                    _ => p[3] - p[1],
                };
                let mut out = Vec::new();
                for i in 0..poly.len() {
                    let (p, q) = (poly[i], poly[(i + 1) % poly.len()]);
                    let (a, b) = (inside(&p), inside(&q));
                    if a >= 0.0 {
                        out.push(p);
                    }
                    if (a >= 0.0) != (b >= 0.0) {
                        out.push(std::array::from_fn(|k| p[k] + (q[k] - p[k]) * a / (a - b)));
                    }
                }
                poly = out;
            }
            if poly.len() < 3 {
                continue;
            }
            let (w, h) = self.size;
            let s: Vec<[f64; 3]> =
                poly.iter().map(|p| [(p[0] / p[3] + 1.0) * w / 2.0, (1.0 - p[1] / p[3]) * h / 2.0, 1.0 / p[3]]).collect();
            // Screen y runs down, so what faces us turns the other way here.
            let area = (0..s.len()).map(|i| (s[i], s[(i + 1) % s.len()])).map(|(a, b)| a[0] * b[1] - a[1] * b[0]).sum::<f64>() / -2.0;
            if area <= 0.0 {
                self.away += 1;
                continue;
            }
            self.seen += 1;
            self.fill += area;
            self.textured += if self.skin != 0 { area } else { 0.0 };
            if self.depth {
                self.fan(&s);
            }
        }
    }
    fn list(&mut self, quads: &[u32]) {
        let calls = self.calls;
        quads.iter().for_each(|q| self.quads(q * 4, 4));
        self.calls = calls + 1;
    }
    fn tile(&mut self, _: u16, _: &[u16]) {}
    fn flat(&mut self, _: u16, _: i32, _: i32) {}
    fn end(&mut self) {
        self.calls += 1;
    }
}
impl Counter {
    /// A plain depth buffer, to see how much of the fill would be written.
    fn fan(&mut self, s: &[[f64; 3]]) {
        let w = self.size.0 as usize;
        for i in 1..s.len() - 1 {
            let (a, b, c) = (s[0], s[i], s[i + 1]);
            let whole = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
            if whole.abs() < 1e-9 {
                continue;
            }
            let span = |k: usize, max: f64| (a[k].min(b[k]).min(c[k]).max(0.0) as usize, a[k].max(b[k]).max(c[k]).min(max) as usize);
            let ((x0, x1), (y0, y1)) = (span(0, self.size.0), span(1, self.size.1));
            for y in y0..y1 {
                for x in x0..x1 {
                    let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
                    let u = ((px - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (py - a[1])) / whole;
                    let v = ((b[0] - a[0]) * (py - a[1]) - (px - a[0]) * (b[1] - a[1])) / whole;
                    if u >= 0.0 && v >= 0.0 && u + v <= 1.0 {
                        let away = 1.0 / (a[2] + (b[2] - a[2]) * u + (c[2] - a[2]) * v) as f32;
                        let at = &mut self.buffer[y * w + x];
                        if away < *at {
                            *at = away;
                            self.passed += 1.0;
                        }
                    }
                }
            }
        }
    }
}

/// Takes everything and does nothing, to weigh our own side of the 3D library.
struct Nothing;
impl Gl for Nothing {
    fn texture(&mut self, _: u16, _: u8, _: u16, _: &[u16]) {}
    fn vertices(&mut self, _: Vec<Vertex>) {}
    fn repaint(&mut self, _: u32, _: &[[u8; 4]]) {}
    fn replace(&mut self, _: u32, _: &[Vertex]) {}
    fn begin(&mut self, _: &Matrix, _: &Matrix, _: &Fog) {}
    fn depth(&mut self, _: bool) {}
    fn skin(&mut self, _: u16) {}
    fn model(&mut self, _: Option<&Matrix>) {}
    fn quads(&mut self, _: u32, _: u32) {}
    fn list(&mut self, _: &[u32]) {}
    fn tile(&mut self, _: u16, _: &[u16]) {}
    fn flat(&mut self, _: u16, _: i32, _: i32) {}
    fn end(&mut self) {}
}

/// Millions of processor instructions of one frame, and the KB of code they lie in.
#[cfg(all(windows, target_arch = "x86_64"))]
fn weigh(mut frame: impl FnMut()) -> (f64, usize) {
    steps::begin();
    frame();
    steps::sum()
}
#[cfg(not(all(windows, target_arch = "x86_64")))]
fn weigh(_: impl FnMut()) -> (f64, usize) {
    (0.0, 0)
}

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().collect();
    let (file, folder, count, views) = match &args[..] {
        [_, file, folder] => (file, folder, false, shots(SHOTS)?),
        [_, file, folder, count] if count == "count" => (file, folder, true, shots(SHOTS)?),
        [_, file, folder, views] => (file, folder, false, shots(&fs::read_to_string(views)?)?),
        _ => return Err("shots <district.oca> <folder> [count | views.txt]".into()),
    };
    fs::create_dir_all(folder)?;
    let mut city = City::read(&fs::read(file)?).map_err(|e| format!("{e:?}"))?;
    let (r, sines) = (Reciprocals::default(), Sines::default());
    let mut front = Front::default();
    println!(
        "| view | size | nodes | things | hidden | cars, people | faces | clipped | triangles | rows | runs | 16-pixel pieces | textured | flat | sky | multiplies | reciprocals | PC ms |"
    );
    println!("|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|");
    let (mut second, mut third) = (Vec::new(), Vec::new());
    for (width, height) in [(320, 240), (640, 480)] {
        let mut soft = Soft::new(width, height);
        for shot in &views {
            let standing = city.movers.len();
            if shot.fire {
                effects(&mut city, shot, &r);
            }
            let view = View::new(eye(shot), width, height, &sines, &r);
            let mut best = f64::MAX;
            for _ in 0..60 {
                soft.work = Work::default();
                let start = Instant::now();
                let mut work = Work::default();
                front.look(&city, &view, &mut work);
                soft.work = work;
                soft.draw(&city, &view, &front, &r, &sines);
                best = best.min(start.elapsed().as_secs_f64() * 1000.0);
            }
            let w = soft.work;
            println!(
                "| {} | {width}x{height} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {best:.2} |",
                shot.name,
                w.nodes,
                w.objects,
                w.hidden,
                w.movers,
                w.faces,
                w.clipped,
                w.triangles,
                w.rows,
                w.runs,
                w.pieces,
                w.textured,
                w.flat,
                w.sky,
                w.multiplies,
                w.reciprocals
            );
            if w.textured + w.flat + w.sky != (width * height) as u32 {
                println!("  !! {} pixels written", w.textured + w.flat + w.sky);
            }
            let weigh = |frame: &mut dyn FnMut()| if count { weigh(frame) } else { (0.0, 0) };
            let whole = weigh(&mut || {
                front.look(&city, &view, &mut Work::default());
                soft.draw(&city, &view, &front, &r, &sines);
            });
            let look = &city.looks[shot.night as usize];
            let mut png = png::Encoder::new(
                BufWriter::new(fs::File::create(Path::new(folder).join(format!("{}-{width}.png", shot.name)))?),
                width as u32,
                height as u32,
            );
            png.set_color(png::ColorType::Indexed);
            png.set_palette(&look.palette[..]);
            png.write_header()?.write_image_data(&soft.pixels)?;

            let mut gl = Counter { size: (width as f64, height as f64), ..Default::default() };
            let mut scene = Scene::new(&city, shot.night, &mut gl);
            gl.calls = 0;
            scene.draw(&city, &view, &front, &sines, None, &mut gl);
            let mut nothing = Scene::new(&city, shot.night, &mut Nothing);
            let ours = weigh(&mut || {
                front.look(&city, &view, &mut Work::default());
                nothing.draw(&city, &view, &front, &sines, None, &mut Nothing);
            });
            third.push(format!("| {} | {width}x{height} | {:.2} | {} | {:.2} | {} |", shot.name, whole.0, whole.1, ours.0, ours.1));
            let screen = (width * height) as f64;
            second.push(format!(
                "| {} | {width}x{height} | {} | {} | {} | {} | {} | {:.2} | {:.2} | {:.2} |",
                shot.name,
                gl.calls,
                gl.vertices,
                gl.seen,
                gl.away,
                gl.models,
                gl.fill / screen,
                gl.textured / screen,
                gl.passed / screen
            ));
            city.movers.truncate(standing);
            if width == 320 && shot.night {
                println!(
                    "GL: {} skins, {} KB of textures, {} vertices, {} KB of vertices",
                    scene.skins,
                    scene.texture_bytes / 1024,
                    scene.vertices,
                    scene.vertices * 24 / 1024
                );
            }
        }
    }
    println!(
        "\n| view | size | GL calls | vertices sent | quads drawn | facing away | models | fill in screens | of it textured | passes depth |\n|---|---|---|---|---|---|---|---|---|---|"
    );
    second.iter().for_each(|l| println!("{l}"));
    println!(
        "\n| view | size | software: million PC instructions | in KB of code | our side of the 3D library: million | in KB |\n|---|---|---|---|---|---|"
    );
    if count {
        third.iter().for_each(|l| println!("{l}"));
    }
    Ok(())
}
