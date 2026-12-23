//! Draws views of the city through a 3D library and says whether the pictures are right.
//!
//! `card` uses minigl.library, `plain` works out the same calls dot by dot on any machine, `sums` only checks what is handed
//! over. All three print the same checksums on every machine, because they are of whole numbers made without floating point.
//! Each picture is also compared with the one of the software renderer, which no card matches dot by dot.

mod plain;

use oc_amiga_render::{city::City, fixed::*, front::*, gl::*, overlay::*, soft::Soft};
#[cfg(target_os = "amigaos")]
use oc_minigl::{minigl, stage};
use std::{error::Error, time::Instant};

const HELP: &str = "options: [card | plain | sums | costs | report] [WIDTHxHEIGHT] [low] [window] [save] [way=N] [depth=N] [wait=SECONDS]
  [hold=SECONDS] [times=N] [CITY FILE]
  card      through minigl.library, on a screen or in a window; says every step, also in steps.txt
  costs     how long each kind of call to the library takes
  report    only says what the graphics card and Warp3D offer
  plain     the same calls worked out dot by dot; slow
  sums      only the checksums
  anew      hands over a second city for the night instead of turning the first one
  save      writes each picture as view-N.ppm
  hold=2    leaves each picture that long on the screen
  times=20  draws each picture so often to measure it
  way=1     the library draws in a window we open (as it is without this option)
  way=2     it opens a screen in a mode of its own list
  way=3     it chooses for itself
  depth=32  bits a pixel, 16 otherwise
  wait=2    waits before each step that might stop the machine, so that steps.txt is on the disk";

/// x, height, z in centimetres, yaw and pitch in tenths of a degree, night.
const VIEWS: [([i32; 5], bool); 8] = [
    ([12000, 320, 25100, 840, 20], false),
    ([30000, 550, 26200, 480, 80], false),
    ([32200, 170, 25200, 3060, -180], false),
    ([6000, 9600, 4000, 420, 220], false),
    ([12000, 320, 25100, 2640, 20], false),
    ([33600, 900, 24600, 3020, -60], true),
    ([12000, 320, 25100, 840, 20], true),
    ([6000, 9600, 4000, 420, 220], true),
];

fn eye(([x, y, z, yaw, pitch], night): ([i32; 5], bool)) -> Eye {
    let fixed = |v: i32| (v as i64 * 65536 / 100) as i32;
    let turn = |v: i32| (v as i64 * 65536 / 3600) as u16;
    Eye { at: V3 { x: fixed(x), y: fixed(y), z: fixed(z) }, yaw: turn(yaw), pitch: turn(pitch), night }
}

/// Something that draws and can show what it drew.
trait Card: Gl {
    /// Asked before the end of a picture. Empty if there is none.
    fn picture(&mut self) -> Vec<[u8; 3]>;
}
impl Card for plain::Plain {
    fn picture(&mut self) -> Vec<[u8; 3]> {
        self.picture.clone()
    }
}
#[cfg(target_os = "amigaos")]
impl Card for minigl::MiniGl {
    fn picture(&mut self) -> Vec<[u8; 3]> {
        self.read()
    }
}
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
impl Card for Nothing {
    fn picture(&mut self) -> Vec<[u8; 3]> {
        Vec::new()
    }
}

/// Passes everything on. When it `looks`, it also adds it all up (FNV-1a over 32-bit numbers) and keeps the picture.
struct Watch<G> {
    card: G,
    looks: bool,
    sum: u32,
    calls: u32,
    triangles: u32,
    picture: Vec<[u8; 3]>,
}
impl<G: Card> Watch<G> {
    fn note(&mut self, all: impl IntoIterator<Item = u32>) {
        if self.looks {
            self.calls += 1;
            self.sum = all.into_iter().fold(self.sum, |s, v| (s ^ v).wrapping_mul(0x0100_0193));
        }
    }
    fn afresh(&mut self) {
        (self.sum, self.calls, self.triangles) = (0x811C_9DC5, 0, 0);
    }
}
impl<G: Card> Gl for Watch<G> {
    fn texture(&mut self, id: u16, level: u8, size: u16, pixels: &[u16]) {
        self.note([1, id as u32, level as u32, size as u32].into_iter().chain(pixels.iter().map(|p| *p as u32)));
        self.card.texture(id, level, size, pixels);
    }
    fn vertices(&mut self, all: Vec<Vertex>) {
        self.note([2].into_iter().chain(all.iter().flat_map(|v| {
            let [x, y, z] = v.place;
            [x, y, z, v.uv[0], v.uv[1], u32::from_be_bytes(v.rgba)]
        })));
        self.card.vertices(all);
    }
    fn repaint(&mut self, first: u32, colours: &[[u8; 4]]) {
        self.note([12, first].into_iter().chain(colours.iter().map(|c| u32::from_be_bytes(*c))));
        self.card.repaint(first, colours);
    }
    fn replace(&mut self, first: u32, with: &[Vertex]) {
        self.card.replace(first, with);
    }
    fn begin(&mut self, projection: &Matrix, view: &Matrix, fog: &Fog) {
        let [r, g, b] = fog.colour.map(|c| c as u32);
        self.note([3].into_iter().chain(*projection).chain(*view).chain([r, g, b, fog.start, fog.end]));
        self.card.begin(projection, view, fog);
    }
    fn depth(&mut self, on: bool) {
        self.note([4, on as u32]);
        self.card.depth(on);
    }
    fn skin(&mut self, id: u16) {
        self.note([5, id as u32]);
        self.card.skin(id);
    }
    fn model(&mut self, matrix: Option<&Matrix>) {
        self.note([6].into_iter().chain(matrix.into_iter().flatten().copied()));
        self.card.model(matrix);
    }
    fn quads(&mut self, first: u32, vertices: u32) {
        self.triangles += vertices / 2;
        self.note([7, first, vertices]);
        self.card.quads(first, vertices);
    }
    fn list(&mut self, quads: &[u32]) {
        self.triangles += quads.len() as u32 * 2;
        self.note([11].into_iter().chain(quads.iter().copied()));
        self.card.list(quads);
    }
    fn tile(&mut self, id: u16, pixels: &[u16]) {
        self.note([8, id as u32].into_iter().chain(pixels.iter().map(|p| *p as u32)));
        self.card.tile(id, pixels);
    }
    fn flat(&mut self, id: u16, x: i32, y: i32) {
        self.note([9, id as u32, x as u32, y as u32]);
        self.card.flat(id, x, y);
    }
    fn even(&mut self, id: u16, colour: u16, x: i32, y: i32) {
        self.note([13, id as u32, colour as u32, x as u32, y as u32]);
        self.card.even(id, colour, x, y);
    }
    fn end(&mut self) {
        self.note([10]);
        if self.looks {
            self.picture = self.card.picture();
        }
        self.card.end();
    }
}

/// Seven rows of five dots, enough for `VIEW 0` to `VIEW 9`.
fn letter(c: char) -> &'static str {
    match c {
        '0' => "EHHHHHE",
        '1' => "4C4444E",
        '2' => "EH1248V",
        '3' => "EH161HE",
        '4' => "26AIV22",
        '5' => "VGU11HE",
        '6' => "68GUHHE",
        '7' => "V124888",
        '8' => "EHHEHHE",
        '9' => "EHHF12C",
        'V' => "HHHHHA4",
        'I' => "E44444E",
        'E' => "VGGUGGV",
        'W' => "HHHLLRH",
        _ => "0000000",
    }
}
/// A text on a see-through plate, a bar and a frame at the lower right corner.
fn paint(over: &mut Overlay, n: usize) {
    let all = over.whole();
    over.wipe(all);
    over.rect(Area::new(8, 8, 90, 24), [0, 0, 0, 144]);
    // A veil that fills whole tiles and parts of others.
    over.rect(Area::new(100, 64, 150, 70), [10, 12, 24, 130]);
    over.text(14, 13, &format!("VIEW {n}"), 2, [255, 255, 255, 255], 0, all);
    over.rect(Area::new(all.w - 74, all.h - 18, 66, 10), [0, 0, 0, 255]);
    over.rect(Area::new(all.w - 72, all.h - 16, 8 * (n as i32 + 1).min(8) - 2, 6), [220, 60, 40, 255]);
}

/// Means of squares of 20 x 20 dots: the mean difference of all, and how many of them are more than 24 of 255 apart.
fn apart(a: &[[u8; 3]], b: &[[u8; 3]], width: usize) -> (u32, usize, usize) {
    const EDGE: usize = 20;
    let (across, down) = (width / EDGE, a.len() / width / EDGE);
    let (mut sum, mut wrong) = (0, 0);
    for cell in 0..across * down {
        let mean = |p: &[[u8; 3]], c: usize| {
            let (x, y) = (cell % across * EDGE, cell / across * EDGE);
            let rows = (y..y + EDGE).flat_map(|y| &p[y * width + x..][..EDGE]);
            rows.map(|d| d[c] as u32).sum::<u32>() as i32 / (EDGE * EDGE) as i32
        };
        let far = (0..3).map(|c| (mean(a, c) - mean(b, c)).unsigned_abs()).max().unwrap_or(0);
        sum += far;
        wrong += (far > 24) as usize;
    }
    (sum * 10 / (across * down).max(1) as u32, wrong, across * down)
}

fn save(name: &str, picture: &[[u8; 3]], width: usize) -> std::io::Result<()> {
    let mut out = format!("P6 {width} {} 255\n", picture.len() / width).into_bytes();
    out.extend(picture.iter().flatten());
    std::fs::write(name, out)
}

struct Options {
    how: &'static str,
    size: (i32, i32),
    low: bool,
    anew: bool,
    window: bool,
    save: bool,
    hold: u64,
    times: u32,
    /// Only an Amiga looks at these.
    #[cfg_attr(not(target_os = "amigaos"), allow(dead_code))]
    ask: (u32, u32, u64),
    file: String,
}
fn options() -> Options {
    let amiga = cfg!(target_os = "amigaos");
    let file = if amiga { "PROGDIR:downtown.oca" } else { "downtown.oca" }.to_string();
    let how = if amiga { "card" } else { "plain" };
    let mut o =
        Options { how, size: (320, 240), low: false, anew: false, window: false, save: false, hold: 0, times: 1, ask: (1, 16, 0), file };
    for a in std::env::args().skip(1) {
        let size = a.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)));
        let number = a.split_once('=').and_then(|(name, n)| Some((name, n.parse::<u32>().ok()?)));
        match (&a[..], number, size) {
            ("card", ..) => o.how = "card",
            ("plain", ..) => o.how = "plain",
            ("sums", ..) => o.how = "sums",
            ("report", ..) => o.how = "report",
            ("costs", ..) => o.how = "costs",
            ("low", ..) => o.low = true,
            ("anew", ..) => o.anew = true,
            ("window", ..) => o.window = true,
            ("save", ..) => o.save = true,
            (_, Some(("hold", n)), _) => o.hold = n as u64,
            (_, Some(("times", n)), _) => o.times = n.max(1),
            (_, Some(("way", n @ 1..=3)), _) => o.ask.0 = n,
            (_, Some(("depth", n @ (16 | 32))), _) => o.ask.1 = n,
            (_, Some(("wait", n)), _) => o.ask.2 = n as u64,
            (_, _, Some((w, h))) if (160..=1280).contains(&w) && (120..=960).contains(&h) => o.size = (w, h),
            (name, ..) if name.ends_with(".oca") => o.file = a,
            _ => {
                println!("{HELP}");
                std::process::exit(if a == "help" || a == "?" { 0 } else { 5 });
            }
        }
    }
    o
}

fn free() -> u32 {
    #[cfg(target_os = "amigaos")]
    return minigl::free();
    #[cfg(not(target_os = "amigaos"))]
    0
}

fn run<G: Card>(o: &Options, card: G) -> Result<(), Box<dyn Error>> {
    let before = free();
    let city = City::read(&std::fs::read(&o.file).map_err(|e| format!("{}: {e}", o.file))?).map_err(|e| format!("{}: {e:?}", o.file))?;
    let (w, h) = o.size;
    let (r, sines) = (Reciprocals::default(), Sines::default());
    let mut front = Front::default();
    let mut watch = Watch { card, looks: true, sum: 0, calls: 0, triangles: 0, picture: Vec::new() };
    let mut whole = 0u32;
    println!("view  checksum  calls  triangles    ms  apart  squares apart");
    let mut made = None;
    for night in [false, true] {
        watch.afresh();
        watch.looks = true;
        let t = Instant::now();
        // By night the same scene is turned; `anew` makes another one, which must look the same.
        let scene = match made.take().filter(|_| !o.anew) {
            None => Scene::new(&city, night, &mut watch),
            Some(mut scene) => {
                while !Scene::turn(&mut scene, &city, night, &mut watch) {}
                scene
            }
        };
        let scene = made.insert(scene);
        println!(
            "city  {:08x}  {} skins, {} vertices, {} ms{}",
            watch.sum,
            scene.skins,
            scene.vertices,
            t.elapsed().as_millis(),
            if night { ", by night" } else { "" }
        );
        whole = whole.rotate_left(1) ^ watch.sum;
        let mut over = Overlay::new(w, h, letter);
        for (n, v) in VIEWS.iter().enumerate().filter(|(_, v)| v.1 == night) {
            let mut view = View::new(eye(*v), w, h, &sines, &r);
            view.detail = if o.low { Detail::LOW } else { Detail::FULL };
            paint(&mut over, n);
            front.look(&city, &view, &mut Work::default());
            watch.afresh();
            watch.looks = true;
            scene.draw(&city, &view, &front, &sines, Some(&mut over), &mut watch);
            let (sum, calls, triangles) = (watch.sum, watch.calls, watch.triangles);
            whole = whole.rotate_left(1) ^ sum;
            // Without checksums and reading back.
            watch.looks = false;
            let t = Instant::now();
            for _ in 0..o.times {
                front.look(&city, &view, &mut Work::default());
                scene.draw(&city, &view, &front, &sines, Some(&mut over), &mut watch);
            }
            let ms = t.elapsed().as_micros() as u32 / 100 / o.times;
            print!("{n:4}  {sum:08x}  {calls:5}  {triangles:9}  {:2}.{}", ms / 10, ms % 10);
            if watch.picture.is_empty() {
                println!();
                continue;
            }
            let mut soft = Soft::new(w, h);
            soft.draw(&city, &view, &front, &r, &sines);
            let look = &city.looks[night as usize];
            over.onto(&mut soft.pixels, w as usize, look, night);
            let ours: Vec<[u8; 3]> = soft.pixels.iter().map(|p| std::array::from_fn(|c| look.palette[*p as usize * 3 + c])).collect();
            let (mean, wrong, of) = apart(&watch.picture, &ours, w as usize);
            println!("  {:3}.{}  {wrong} of {of}", mean / 10, mean % 10);
            if o.save {
                save(&format!("view-{n}.ppm"), &watch.picture, w as usize)?;
                save(&format!("view-{n}-soft.ppm"), &ours, w as usize)?;
            }
            std::thread::sleep(std::time::Duration::from_secs(o.hold));
        }
    }
    println!("{} {w}x{h}, checksum {whole:08x}", if o.low { "low" } else { "full" });
    if before != 0 {
        println!("memory taken: {} KB of {} KB", before.saturating_sub(free()) / 1024, before / 1024);
    }
    Ok(())
}

#[cfg(target_os = "amigaos")]
fn costs(o: &Options, mut card: minigl::MiniGl) -> Result<(), Box<dyn Error>> {
    let city = City::read(&std::fs::read(&o.file).map_err(|e| format!("{}: {e}", o.file))?).map_err(|e| format!("{}: {e:?}", o.file))?;
    let (sines, mut front) = (Sines::default(), Front::default());
    let mut scene = Scene::new(&city, false, &mut card);
    let view = View::new(eye(VIEWS[0]), o.size.0, o.size.1, &sines, &Reciprocals::default());
    front.look(&city, &view, &mut Work::default());
    scene.draw(&city, &view, &front, &sines, None, &mut card);
    card.costs();
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let o = options();
    match o.how {
        "sums" => run(&o, Nothing),
        "plain" => run(&o, plain::Plain::new(o.size.0, o.size.1)),
        #[cfg(target_os = "amigaos")]
        "report" => {
            stage::report(o.size.0, o.size.1, o.ask.1);
            Ok(())
        }
        #[cfg(target_os = "amigaos")]
        _ => {
            use minigl::{MiniGl, Way, Wish};
            let before = minigl::free();
            let (way, depth, wait) = o.ask;
            let way = [Way::Ours, Way::Listed, Way::Its][way as usize - 1];
            let card = MiniGl::open(&Wish { width: o.size.0, height: o.size.1, depth, way, window: o.window, wait, input: false })?;
            let mut o = o;
            o.size = card.size();
            println!("drawn by {}", card.name());
            println!("memory taken by the library: {} KB", before.saturating_sub(minigl::free()) / 1024);
            if o.how == "costs" {
                return costs(&o, card);
            }
            run(&o, card)
        }
        #[cfg(not(target_os = "amigaos"))]
        _ => Err("only an Amiga has minigl.library; try `plain`".into()),
    }
}
