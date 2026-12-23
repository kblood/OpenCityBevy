//! What a run took, told when it ends.

use crate::draw::Settings;
use bevy::measure::held;
use oc_amiga_render::{
    front::Work,
    gl::{Fog, Gl, Matrix, Scene, Vertex},
};

pub enum Part {
    Rules,
    Gather,
    /// Texts and map into the overlay, and that onto the picture.
    Paint = 4,
    Lay,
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

/// Instructions and float operations of one frame: rules, gather, transform, raster, paint, lay.
pub struct Counted {
    on: bool,
    last: [u64; 2],
    parts: [[u64; 2]; 6],
}
impl Counted {
    pub fn new(on: bool) -> Counted {
        Counted { on, last: [0; 2], parts: [[0; 2]; 6] }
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
impl GlCount {
    /// Calls and triangles.
    pub fn sent(&self) -> [u32; 2] {
        [self.calls, self.vertices / 2]
    }
}
impl Gl for GlCount {
    fn texture(&mut self, _: u16, _: u8, _: u16, _: &[u16]) {}
    fn vertices(&mut self, _: Vec<Vertex>) {}
    fn repaint(&mut self, _: u32, _: &[[u8; 4]]) {}
    fn replace(&mut self, _: u32, _: &[Vertex]) {}
    fn begin(&mut self, _: &Matrix, _: &Matrix, _: &Fog) {}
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
    fn list(&mut self, quads: &[u32]) {
        self.calls += 1;
        self.vertices += quads.len() as u32 * 4;
    }
    fn tile(&mut self, _: u16, _: &[u16]) {}
    fn flat(&mut self, _: u16, _: i32, _: i32) {}
    fn even(&mut self, _: u16, _: u16, _: i32, _: i32) {}
    fn end(&mut self) {}
}

pub struct Frame {
    /// Rules, gather, transform, raster, paint, lay in milliseconds.
    pub times: [f32; 6],
    pub work: Work,
    pub movers: u32,
    /// Of the overlay: tiles in use, and those a 3D card gets anew.
    pub tiles: [u32; 2],
    /// Its dots, and the see-through ones among them.
    pub covered: (u32, u32),
    /// With a 3D card, what the last of `times` holds beside the world: tiles sent, all tiles laid over it, pictures changed.
    pub card_times: [f32; 3],
}

pub struct Tale {
    title: String,
    own: usize,
    /// A 3D card draws.
    carded: bool,
    library: String,
    /// The last ones; `gone` came before them.
    frames: Vec<Frame>,
    gone: usize,
    kept: usize,
    gl: Vec<[u32; 2]>,
    counted: Vec<Counted>,
}

const MB: f32 = 1048576.0;
/// More pictures than these are not remembered: 900 KB, and 70 KB when somebody plays, who seldom reads the figures at the end.
const KEPT: [usize; 2] = [8000, 600];

impl Tale {
    /// `own` is what the renderer holds, in bytes.
    pub fn new(s: &Settings, own: usize, scene: Option<&Scene>, carded: bool) -> Tale {
        Tale {
            title: format!(
                "{}x{}, {} bits, {} setting{}",
                s.size.0,
                s.size.1,
                if s.deep || carded { 16 } else { 8 },
                if s.low { "low" } else { "full" },
                if s.free { ", no cap" } else { "" }
            ),
            own,
            carded,
            library: scene.map_or(String::new(), |s| {
                let (textures, vertices) = (s.texture_bytes as f32 / MB, s.vertices as f32 * 24.0 / MB);
                format!("{} skins, {textures:.2} MB of textures, {vertices:.2} MB of vertices", s.skins)
            }),
            frames: Vec::with_capacity(KEPT[s.own as usize]),
            gone: 0,
            kept: KEPT[s.own as usize],
            gl: Vec::new(),
            counted: Vec::new(),
        }
    }
    pub fn frames(&self) -> usize {
        self.gone + self.frames.len()
    }
    pub fn frame(&mut self, f: Frame) {
        if self.frames.len() == self.kept {
            self.gone += self.frames.drain(..self.kept / 2).count();
        }
        self.frames.push(f);
    }
    /// Milliseconds of work in the last pictures, on average and at most.
    pub fn work(&self, n: usize) -> [f32; 2] {
        let last = &self.frames[self.frames.len().saturating_sub(n)..];
        let each = last.iter().map(|f| f.times.iter().sum::<f32>());
        [each.clone().sum::<f32>() / last.len().max(1) as f32, each.fold(0.0, f32::max)]
    }
    pub fn lately(&self, n: usize) -> String {
        let last = &self.frames[self.frames.len().saturating_sub(n)..];
        let mean = |of: &dyn Fn(&Frame) -> f32| last.iter().map(of).sum::<f32>() / last.len().max(1) as f32;
        format!(
            "rules {:.0}, drawing {:.0}; {:.0} movers, {:.0} triangles",
            mean(&|f| f.times[0]),
            mean(&|f| f.times[1..].iter().sum()),
            mean(&|f| f.movers as f32),
            mean(&|f| f.work.triangles as f32)
        )
    }
    pub fn library(&mut self, sent: [u32; 2]) {
        if self.gl.len() == self.kept {
            self.gl.drain(..self.kept / 2);
        }
        self.gl.push(sent);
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
        println!("## {}: {} frames\n", self.title, self.frames());
        if self.gone > 0 {
            println!("The table is of the last {}.\n", self.frames.len());
        }
        println!("| ms a frame | average | middle | 95 of 100 | most |\n|---|---|---|---|---|");
        let row = |name: &str, digits: usize, of: &dyn Fn(&Frame) -> f32| {
            let [a, m, p, x] = spread(self.frames.iter().map(of).collect());
            println!("| {name} | {a:.digits$} | {m:.digits$} | {p:.digits$} | {x:.digits$} |");
        };
        for (i, name) in ["rules", "gather", "transform", "raster", "paint texts and map", "lay them over"].into_iter().enumerate() {
            row(name, 3, &|f| f.times[i]);
        }
        if self.carded {
            for (i, name) in ["of it: tiles sent to the card", "of it: tiles laid", "of it: change of pictures"].into_iter().enumerate() {
                row(name, 3, &|f| f.card_times[i]);
            }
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
        row("dots of texts and map", 0, &|f| f.covered.0 as f32);
        row("see-through ones", 0, &|f| f.covered.1 as f32);
        row("tiles of texts and map", 0, &|f| f.tiles[0] as f32);
        row("tiles sent anew", 1, &|f| f.tiles[1] as f32);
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
            println!(
                "\n| thousand instructions (float operations) | rules | gather | transform | raster | paint | lay |\n|---|---|---|---|---|---|---|"
            );
            for (i, c) in self.counted.iter().enumerate() {
                let cells: Vec<String> = c.parts.iter().map(|[n, f]| format!("{:.0} ({:.1})", *n as f64 / 1e3, *f as f64 / 1e3)).collect();
                println!("| counted frame {} | {} |", i + 1, cells.join(" | "));
            }
        }
    }
}

/// By system: ms on the wall, on the processor, and the most on the processor in one frame.
#[cfg(feature = "spans")]
type Sums = std::collections::BTreeMap<String, (f64, f64, f64)>;
/// So many pictures get a table of their own.
#[cfg(feature = "spans")]
const FIRST: usize = 32;

/// Finds out about slow frames: the systems that took the longest, by the wall and by the processor.
#[cfg(feature = "spans")]
#[derive(Default)]
pub struct Slow {
    began: u64,
    /// Frame, wall and processor in ms, and the systems with the same two.
    frames: Vec<(usize, f64, f64, Vec<(String, f64, f64)>)>,
    /// Of all frames: every system's sums.
    all: Sums,
    /// The same of the first pictures alone.
    first: Sums,
    pace: Option<f64>,
}
#[cfg(feature = "spans")]
impl Slow {
    pub fn begin(&mut self) {
        if !bevy::spans::on() {
            return;
        }
        bevy::spans::take();
        self.began = bevy::spans::cycles();
    }
    /// The turns between loading and the first picture: what took the longest in each.
    pub fn warm(&mut self, turn: u32) {
        let mut parts = bevy::spans::take();
        if parts.is_empty() {
            return;
        }
        let sum: f64 = parts.iter().map(|p| p.1).sum();
        parts.sort_by(|a, b| b.1.total_cmp(&a.1));
        let parts: Vec<_> = parts.iter().take(12).map(|(name, s, _)| format!("{name} {:.1}", s * 1000.0)).collect();
        println!("warm turn {turn}: {:.1} ms: {}", sum * 1000.0, parts.join(", "));
        let mut kept = bevy::spans::kept();
        for (what, by) in [("kept", 0), ("rose the most by", 1)] {
            kept.sort_by_key(|k| std::cmp::Reverse(if by == 0 { k.1 } else { k.2 as isize }));
            let some: Vec<_> =
                kept.iter().take(30).map(|k| format!("{} {}", k.0, if by == 0 { k.1 } else { k.2 as isize } / 1024)).collect();
            println!("  KB {what}: {}", some.join(", "));
        }
    }
    pub fn look(&mut self, frame: usize, wall: std::time::Duration) {
        if self.began == 0 {
            return;
        }
        // Cycles in a millisecond, from the counter the cycles run with; without one they are nanoseconds.
        let pace = *self.pace.get_or_insert_with(|| {
            let (at, from) = (std::time::Instant::now(), ticks());
            while cfg!(windows) && at.elapsed().as_millis() < 50 {}
            let passed = ticks().wrapping_sub(from) as f64;
            if cfg!(windows) { passed / at.elapsed().as_secs_f64() / 1000.0 } else { 1e6 }
        });
        let cpu = (bevy::spans::cycles() - self.began) as f64 / pace;
        let mut parts: Vec<_> = bevy::spans::take().into_iter().map(|(n, s, c)| (n, s * 1000.0, c as f64 / pace)).collect();
        for (name, s, c) in &parts {
            let sum = if frame < FIRST { &mut self.first } else { &mut self.all }.entry(name.clone()).or_default();
            *sum = (sum.0 + s, sum.1 + c, sum.2.max(*c));
        }
        parts.sort_by(|a, b| b.1.total_cmp(&a.1));
        parts.truncate(4);
        self.frames.push((frame, wall.as_secs_f64() * 1000.0, cpu, parts));
    }
}
#[cfg(feature = "spans")]
impl Drop for Slow {
    fn drop(&mut self) {
        if self.frames.is_empty() {
            return;
        }
        let early = self.frames.len().min(FIRST);
        let first: Vec<_> = std::mem::take(&mut self.first).into_iter().collect();
        let mut all: Vec<_> = std::mem::take(&mut self.all).into_iter().collect();
        let late = self.frames.len() - early;
        for (what, by) in [("processor in the first pictures", 0), ("processor in the later ones", 1), ("processor in one of these", 2)] {
            let (all, n) = if by == 0 { (&mut first.clone(), early as f64) } else { (&mut all, late.max(1) as f64) };
            println!("\n| system, by {what} | ms a frame on the wall | on the processor | most on the processor |\n|---|---|---|---|");
            all.sort_by(|a, b| if by < 2 { b.1.1.total_cmp(&a.1.1) } else { b.1.2.total_cmp(&a.1.2) });
            for (name, (s, c, most)) in all.iter().take(if cfg!(windows) { 2000 } else { 40 }) {
                println!("| {name} | {:.3} | {:.3} | {most:.2} |", s / n, c / n);
            }
        }
        for (what, by) in [("on the wall", 1), ("on the processor", 2)] {
            self.frames.sort_by(|a, b| if by == 1 { b.1.total_cmp(&a.1) } else { b.2.total_cmp(&a.2) });
            println!("\nslowest rules {what}:");
            for (frame, wall, cpu, parts) in self.frames.iter().take(20) {
                let parts: Vec<_> = parts.iter().map(|(n, s, c)| format!("{n} {s:.1} ({c:.1})")).collect();
                println!("frame {frame}: {wall:.1} ms on the wall, {cpu:.1} on the processor: {}", parts.join(", "));
            }
        }
    }
}
