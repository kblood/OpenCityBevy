//! What a run took, told when it ends.

use crate::draw::Settings;
use bevy::measure::held;
use oc_amiga_render::{
    front::Work,
    gl::{Gl, Matrix, Scene, Vertex},
};

pub enum Part {
    Rules,
    Gather,
}

/// A counter that runs with the processor.
pub fn ticks() -> u32 {
    #[cfg(target_arch = "x86_64")]
    return unsafe { core::arch::x86_64::_rdtsc() as u32 };
    #[cfg(not(target_arch = "x86_64"))]
    0
}
pub fn instructions() -> u32 {
    bevy::steps::so_far()[0] as u32
}

/// Instructions and float operations of one frame: rules, gather, transform, raster.
pub struct Counted {
    on: bool,
    last: [u64; 2],
    parts: [[u64; 2]; 4],
}
impl Counted {
    pub fn new(on: bool) -> Counted {
        Counted { on, last: [0; 2], parts: [[0; 2]; 4] }
    }
    fn step(&mut self) -> [u64; 2] {
        let now = if self.on { bevy::steps::so_far() } else { [0; 2] };
        let part = [now[0] - self.last[0], now[1] - self.last[1]];
        self.last = now;
        part
    }
    pub fn close(&mut self, part: Part) {
        self.parts[part as usize] = self.step();
    }
    pub fn close_drawing(&mut self, spent: [u32; 2]) {
        let [all, floats] = self.step();
        self.parts[2] = [all.saturating_sub(spent[1] as u64), floats];
        self.parts[3] = [spent[1] as u64, 0];
    }
}

/// Stands where the 3D library would be, and counts.
#[derive(Default)]
pub struct GlCount {
    calls: u32,
    vertices: u32,
}
impl Gl for GlCount {
    fn texture(&mut self, _: u16, _: u8, _: u16, _: &[u16]) {}
    fn vertices(&mut self, _: &[Vertex]) {}
    fn begin(&mut self, _: &Matrix, _: &Matrix, _: [u8; 3]) {}
    fn depth(&mut self, _: bool) {
        self.calls += 1;
    }
    fn skin(&mut self, _: u16) {
        self.calls += 1;
    }
    fn model(&mut self, _: Option<&Matrix>) {
        self.calls += 1;
    }
    fn quads(&mut self, _: u32, vertices: u32) {
        self.calls += 1;
        self.vertices += vertices;
    }
    fn end(&mut self) {}
}

pub struct Frame {
    /// Rules, gather, transform, raster in milliseconds.
    pub times: [f32; 4],
    pub work: Work,
    pub movers: u32,
}

pub struct Tale {
    title: String,
    own: usize,
    library: String,
    frames: Vec<Frame>,
    gl: Vec<[u32; 2]>,
    counted: Vec<Counted>,
}

const MB: f32 = 1048576.0;

impl Tale {
    /// `own` is what the renderer holds, in bytes.
    pub fn new(s: &Settings, own: usize, scene: &Scene) -> Tale {
        Tale {
            title: format!(
                "{}x{}, {} bits, {} setting{}",
                s.size.0,
                s.size.1,
                if s.deep { 16 } else { 8 },
                if s.low { "low" } else { "full" },
                if s.free { ", no cap" } else { "" }
            ),
            own,
            library: format!(
                "{} skins, {:.2} MB of textures, {:.2} MB of vertices",
                scene.skins,
                scene.texture_bytes as f32 / MB,
                scene.vertices as f32 * 24.0 / MB
            ),
            frames: Vec::with_capacity(4000),
            gl: Vec::new(),
            counted: Vec::new(),
        }
    }
    pub fn frames(&self) -> usize {
        self.frames.len()
    }
    pub fn frame(&mut self, f: Frame) {
        self.frames.push(f);
    }
    pub fn library(&mut self, gl: &GlCount) {
        self.gl.push([gl.calls, gl.vertices / 2]);
    }
    pub fn counted(&mut self, c: Counted) {
        self.counted.push(c);
    }
}

/// Average, middle, 95th of a hundred, most.
fn spread(mut all: Vec<f32>) -> [f32; 4] {
    if all.is_empty() {
        return [0.0; 4];
    }
    all.sort_by(f32::total_cmp);
    let at = |q: f32| all[((all.len() - 1) as f32 * q) as usize];
    [all.iter().sum::<f32>() / all.len() as f32, at(0.5), at(0.95), at(1.0)]
}

impl Drop for Tale {
    fn drop(&mut self) {
        let (now, most) = held();
        println!("## {}: {} frames\n", self.title, self.frames.len());
        println!("| ms a frame | average | middle | 95 of 100 | most |\n|---|---|---|---|---|");
        let row = |name: &str, digits: usize, of: &dyn Fn(&Frame) -> f32| {
            let [a, m, p, x] = spread(self.frames.iter().map(of).collect());
            println!("| {name} | {a:.digits$} | {m:.digits$} | {p:.digits$} | {x:.digits$} |");
        };
        for (i, name) in ["rules", "gather", "transform", "raster"].into_iter().enumerate() {
            row(name, 3, &|f| f.times[i]);
        }
        row("whole frame", 3, &|f| f.times.iter().sum());
        println!("\n| a frame | average | middle | 95 of 100 | most |\n|---|---|---|---|---|");
        row("movers in the world", 0, &|f| f.movers as f32);
        row("movers in view", 0, &|f| f.work.movers as f32);
        row("houses, trees, posts in view", 0, &|f| f.work.objects as f32);
        row("of these behind others", 0, &|f| f.work.hidden as f32);
        row("triangles drawn", 0, &|f| f.work.triangles as f32);
        row("textured pixels", 0, &|f| f.work.textured as f32);
        row("multiplies", 0, &|f| f.work.multiplies as f32);
        row("reciprocals", 0, &|f| f.work.reciprocals as f32);
        let [calls, triangles] = [0, 1].map(|i| spread(self.gl.iter().map(|g| g[i] as f32).collect()));
        for (name, [a, m, p, x]) in [("3D library: calls", calls), ("3D library: triangles sent", triangles)] {
            println!("| {name} | {a:.0} | {m:.0} | {p:.0} | {x:.0} |");
        }
        println!("\n3D library: {}", self.library);
        println!(
            "memory: {:.1} MB held at the end, {:.1} at most, of it the renderer with the city {:.2}",
            now as f32 / MB,
            most as f32 / MB,
            self.own as f32 / MB
        );
        if !self.counted.is_empty() {
            println!("\n| thousand instructions (float operations) | rules | gather | transform | raster |\n|---|---|---|---|---|");
            for (i, c) in self.counted.iter().enumerate() {
                let cells: Vec<String> = c.parts.iter().map(|[n, f]| format!("{:.0} ({:.1})", *n as f64 / 1e3, *f as f64 / 1e3)).collect();
                println!("| counted frame {} | {} |", i + 1, cells.join(" | "));
            }
        }
    }
}
