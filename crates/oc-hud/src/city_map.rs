//! The city as a picture from above, one dot a metre with smaller copies, for the small map and the full-screen map.
//! x to the right is east, down is +z (south). What lies round the city comes as a [`Chart`].

use crate::canvas::{Area, Canvas, Ink, Order};
use glam::Vec2;
use oc_city::export::{BoxRow, City, Tile};
use oc_platform::fs;
use serde::Deserialize;
use std::{path::Path, sync::Arc};

/// What a dot shows. In the smaller copies the highest wins, so roads never break up.
const OUTSIDE: u8 = 0;
const WATER: u8 = 1;
const COUNTRY: u8 = 2;
const SAND: u8 = 3;
const YARD: u8 = 4;
const BLOCK: u8 = 5;
const PAVED: u8 = 6;
const HOUSE: u8 = 7;
/// The first of four road kinds, small to large.
const ROAD: u8 = 8;
const LINE: u8 = 12;
const PAD: u8 = 13;
/// Lines of public transport, drawn as strokes over everything.
const BUS: u8 = 14;

/// What the dots of a [`Level`] are painted with.
pub const COLOURS: [Ink; 17] = [
    [16, 22, 32, 255],
    [24, 58, 92, 255],
    [36, 52, 42, 255],
    [122, 112, 82, 255],
    [50, 68, 52, 255],
    [44, 57, 64, 255],
    [66, 72, 74, 255],
    [72, 82, 98, 255],
    [104, 122, 130, 255],
    [116, 134, 142, 255],
    [126, 146, 154, 255],
    [150, 170, 178, 255],
    [214, 220, 214, 255],
    PAD_INK,
    [226, 150, 84, 255],
    [92, 196, 204, 255],
    [150, 178, 226, 255],
];
pub const PAD_INK: Ink = [128, 206, 178, 255];
/// Road classes of the export: arterial, downtown, collector, local, alley.
const CLASSES: [u8; 5] = [ROAD + 3, ROAD + 2, ROAD + 1, ROAD + 1, ROAD];

const LEVELS: usize = 5;
/// Metres round what is drawn. It is one dot in the smallest copy; the outermost dots go on for ever.
const MARGIN: usize = 1 << (LEVELS - 1);

/// What can lie round the city, or in it where its export knows nothing of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ground {
    /// Open land. It lies under the city, everything else on top of it. Rectangles of this and of `Water` do not make the map larger.
    Country,
    Water,
    Sand,
    /// Kept grass, such as an airfield's.
    Yard,
    Paved,
    House,
    Road,
    Runway,
    /// Paint on a runway.
    Line,
    /// Where helicopters land.
    Pad,
    /// A bus line, the hanging tram and the way of the ferry.
    Bus,
    Rail,
    Ferry,
}
impl Ground {
    fn kind(self) -> u8 {
        match self {
            Ground::Country => COUNTRY,
            Ground::Water => WATER,
            Ground::Sand => SAND,
            Ground::Yard => YARD,
            Ground::Paved => PAVED,
            Ground::House => HOUSE,
            Ground::Road => ROAD + 1,
            Ground::Runway => ROAD + 2,
            Ground::Line => LINE,
            Ground::Pad => PAD,
            Ground::Bus => BUS,
            Ground::Rail => BUS + 1,
            Ground::Ferry => BUS + 2,
        }
    }
}

/// A level rectangle, or the oval in it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Patch {
    pub ground: Ground,
    pub low: Vec2,
    pub high: Vec2,
    pub oval: bool,
}
impl Patch {
    pub fn new(ground: Ground, a: Vec2, b: Vec2) -> Patch {
        Patch { ground, low: a.min(b), high: a.max(b), oval: false }
    }
    pub fn oval(ground: Ground, middle: Vec2, radii: Vec2) -> Patch {
        Patch { oval: true, ..Patch::new(ground, middle - radii, middle + radii) }
    }
    fn endless(&self) -> bool {
        !self.oval && matches!(self.ground, Ground::Country | Ground::Water)
    }
}

/// Something thin, such as a wall or paint. It is drawn at least one dot wide at every scale; as a patch it would come and go.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stroke {
    pub ground: Ground,
    pub from: Vec2,
    pub to: Vec2,
    pub width: f32,
}

/// What the maps show beside the city: later patches lie on earlier ones, strokes on all of them, and places have names on the big
/// map.
#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(feature = "game", derive(bevy::prelude::Resource))]
pub struct Chart {
    pub patches: Vec<Patch>,
    /// Land across the water: it lies on all patches, and the part of the city that stands on it lies on it.
    pub land: Vec<Patch>,
    pub strokes: Vec<Stroke>,
    pub names: Vec<(&'static str, Vec2)>,
}

/// The city from above, every dot a number in `COLOURS`.
#[derive(Clone, Debug)]
pub struct Level {
    pub width: usize,
    pub height: usize,
    pub dots: Vec<u8>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct District {
    pub id: String,
    /// Those of the towns after the first bring their name.
    #[serde(default)]
    pub name: Option<String>,
    pub polygon: Vec<[f32; 2]>,
}
impl District {
    pub fn name(&self) -> &str {
        if let Some(name) = &self.name {
            return name;
        }
        match self.id.as_str() {
            "downtown" => "Downtown",
            "midrise" => "Midtown",
            "corridor" => "Westway",
            "suburb" => "Northside",
            other => other,
        }
    }
    pub fn holds(&self, p: Vec2) -> bool {
        let mut inside = false;
        let mut last = self.polygon.len().wrapping_sub(1);
        for (i, a) in self.polygon.iter().enumerate() {
            let b = self.polygon[last];
            if (a[1] > p.y) != (b[1] > p.y) && p.x < (b[0] - a[0]) * (p.y - a[1]) / (b[1] - a[1]) + a[0] {
                inside = !inside;
            }
            last = i;
        }
        inside
    }
    pub fn middle(&self) -> Vec2 {
        self.polygon.iter().map(|p| Vec2::from(*p)).sum::<Vec2>() / self.polygon.len().max(1) as f32
    }
}

#[derive(Clone, Debug, Default)]
pub struct CityMap {
    /// The corner and the size of what is drawn in detail, in metres.
    pub from: Vec2,
    pub size: Vec2,
    /// How far one can look on the big map: least and greatest corner.
    pub reach: (Vec2, Vec2),
    /// A metre a dot, and smaller copies, each half as large as the one before.
    pub levels: Arc<Vec<Level>>,
    strokes: Vec<Stroke>,
    /// Where helicopters land.
    pub pads: Vec<Vec2>,
    pub districts: Vec<District>,
    pub names: Vec<(&'static str, Vec2)>,
}

struct Brush<'a> {
    level: &'a mut Level,
    from: Vec2,
}
/// The dot nearest to an edge.
fn side(v: f32, max: usize) -> usize {
    (v.round().max(0.0) as usize).min(max)
}
impl Brush<'_> {
    /// Adds to the city: the highest kind stays.
    fn rect(&mut self, x0: f32, z0: f32, x1: f32, z1: f32, kind: u8) {
        let (w, h) = (self.level.width, self.level.height);
        let (left, right) = (side(x0 - self.from.x, w), side(x1 - self.from.x, w));
        for y in side(z0 - self.from.y, h)..side(z1 - self.from.y, h) {
            for d in &mut self.level.dots[y * w + left..y * w + right.max(left)] {
                *d = (*d).max(kind);
            }
        }
    }

    /// Covers what is there.
    fn patch(&mut self, p: &Patch) {
        let (w, h) = (self.level.width, self.level.height);
        let (middle, half) = ((p.low + p.high) / 2.0 - self.from, (p.high - p.low) / 2.0);
        for y in side(middle.y - half.y, h)..side(middle.y + half.y, h) {
            let off = if p.oval { ((y as f32 + 0.5 - middle.y) / half.y).powi(2) } else { 0.0 };
            let wide = half.x * (1.0 - off).max(0.0).sqrt();
            let (left, right) = (side(middle.x - wide, w), side(middle.x + wide, w));
            self.level.dots[y * w + left..y * w + right.max(left)].fill(p.ground.kind());
        }
    }
}

impl CityMap {
    /// Districts come from the export's `layout.json`; without it the map only lacks their names.
    pub fn read_districts(&mut self, folder: &Path) {
        #[derive(Deserialize)]
        struct Layout {
            districts: Vec<District>,
        }
        if let Ok(layout) =
            fs::read(folder.join("layout.json")).map_err(|_| ()).and_then(|b| serde_json::from_slice::<Layout>(&b).map_err(|_| ()))
        {
            self.districts = layout.districts;
        }
    }

    pub fn of(city: &City, chart: &Chart) -> CityMap {
        let mut from = Vec2::splat(f32::MAX);
        let mut to = Vec2::splat(f32::MIN);
        for t in &city.tiles {
            from = from.min(Vec2::new(t.bounds.min_x, t.bounds.min_z));
            to = to.max(Vec2::new(t.bounds.max_x, t.bounds.max_z));
        }
        for p in chart.patches.iter().filter(|p| !p.endless()).chain(&chart.land) {
            (from, to) = (from.min(p.low), to.max(p.high));
        }
        if from.x > to.x {
            (from, to) = (Vec2::ZERO, Vec2::ONE);
        }
        let reach = chart.patches.iter().fold((from, to), |(low, high), p| (low.min(p.low), high.max(p.high)));
        let size = to - from;
        let across = |v: f32| (v.ceil().max(1.0) as usize).next_multiple_of(MARGIN) + 2 * MARGIN;
        let (width, height) = (across(size.x), across(size.y));
        let mut first = Level { width, height, dots: vec![OUTSIDE; width * height] };
        let mut brush = Brush { level: &mut first, from: from - MARGIN as f32 };
        let (under, over): (Vec<&Patch>, Vec<&Patch>) = chart.patches.iter().partition(|p| p.ground == Ground::Country);
        under.into_iter().for_each(|p| brush.patch(p));
        let abroad = |t: &&Tile| {
            let middle = Vec2::new(t.bounds.min_x + t.bounds.max_x, t.bounds.min_z + t.bounds.max_z) / 2.0;
            chart.land.iter().any(|p| middle.cmpge(p.low).all() && middle.cmple(p.high).all())
        };
        let streets = |brush: &mut Brush, t: &Tile| {
            for s in t.slabs.iter().filter(|s| s.kind != oc_city::export::SLAB_MEDIAN) {
                brush.rect(s.x0, s.z0, s.x1, s.z1, BLOCK);
            }
            // Walls and solid houses, and the roofs that close the space between thin walls.
            let house = |b: &&BoxRow| b.size[1] > 2.5 || b.centre[1] > 2.5 && b.size[0].min(b.size[2]) > 4.0;
            for b in t.boxes.iter().filter(house).filter(|b| b.pitch.abs() < 0.1) {
                let (sin, cos) = b.yaw.sin_cos();
                let half = Vec2::new(cos.abs() * b.size[0] + sin.abs() * b.size[2], sin.abs() * b.size[0] + cos.abs() * b.size[2]) / 2.0;
                // Poles and rails would only be noise.
                if half.max_element() > 2.0 {
                    let half = half.max(Vec2::splat(0.6));
                    brush.rect(b.centre[0] - half.x, b.centre[2] - half.y, b.centre[0] + half.x, b.centre[2] + half.y, HOUSE);
                }
            }
            for r in &t.roads {
                brush.rect(r.x0, r.z0, r.x1, r.z1, CLASSES[(r.kind as usize).min(4)]);
            }
        };
        for t in city.tiles.iter().filter(|t| !abroad(t)) {
            brush.rect(t.bounds.min_x, t.bounds.min_z, t.bounds.max_x, t.bounds.max_z, COUNTRY);
            streets(&mut brush, t);
        }
        over.into_iter().chain(&chart.land).for_each(|p| brush.patch(p));
        city.tiles.iter().filter(abroad).for_each(|t| streets(&mut brush, t));
        let mut levels = vec![first];
        for _ in 1..LEVELS {
            let up = &levels[levels.len() - 1];
            let (w, h) = (up.width.div_ceil(2), up.height.div_ceil(2));
            let mut dots = vec![OUTSIDE; w * h];
            for (y, row) in up.dots.chunks_exact(up.width).enumerate() {
                for (x, d) in row.iter().enumerate() {
                    let out = &mut dots[y / 2 * w + x / 2];
                    *out = (*out).max(*d);
                }
            }
            levels.push(Level { width: w, height: h, dots });
        }
        let pads = chart.patches.iter().filter(|p| p.ground == Ground::Pad).map(|p| (p.low + p.high) / 2.0).collect();
        CityMap {
            from,
            size,
            reach,
            levels: Arc::new(levels),
            strokes: chart.strokes.clone(),
            pads,
            districts: Vec::new(),
            names: chart.names.clone(),
        }
    }

    pub fn district(&self, at: Vec2) -> Option<&District> {
        self.districts.iter().find(|d| d.holds(at))
    }

    /// Fills `area` with the city: `centre` in the middle, `scale` dots a metre, `up` the world direction that points up.
    /// Dots for which `keep` is false are left alone.
    pub fn draw(&self, c: &mut Canvas, area: Area, view: &Flat, keep: impl Fn(i32, i32) -> bool) {
        if self.levels.is_empty() {
            c.rect(area, COLOURS[0]);
            return;
        }
        let n = (1.0 / view.scale).log2().round().clamp(0.0, (LEVELS - 1) as f32) as usize;
        let level = &self.levels[n];
        let step = 1.0 / (1 << n) as f32;
        let across = view.right() / view.scale * step;
        let first = self.from - MARGIN as f32;
        let last = (level.width as i32 - 1, level.height as i32 - 1);
        let area = c.touch(area);
        for y in area.y..area.y + area.h {
            let mut p = (view.world((area.x as f32 + 0.5, y as f32 + 0.5)) - first) * step;
            if let Some(orders) = &mut c.orders {
                // What is kept is one piece in every row.
                let whole = area.x..area.x + area.w;
                if let Some(from) = whole.clone().find(|&x| keep(x, y)) {
                    let to = whole.rev().find(|&x| keep(x, y)).map_or(from, |x| x + 1);
                    let fixed = |v: Vec2| (v * 65536.0).floor().as_ivec2().to_array();
                    let at = fixed(p + across * (from - area.x) as f32);
                    orders.push(Order::Plan { y, from, to, copy: n as u8, at, step: fixed(across) });
                }
                continue;
            }
            let row = (y as usize * c.width + area.x as usize) * 4;
            for (x, dot) in (area.x..).zip(c.dots[row..row + area.w as usize * 4].chunks_exact_mut(4)) {
                if keep(x, y) {
                    // Past the edge the outermost dots go on: open land, and the sea.
                    let (i, j) = ((p.x.floor() as i32).clamp(0, last.0) as usize, (p.y.floor() as i32).clamp(0, last.1) as usize);
                    dot.copy_from_slice(&COLOURS[level.dots[j * level.width + i] as usize]);
                }
                p += across;
            }
        }
        for s in &self.strokes {
            // Dots are counted by their corner, not by their middle.
            let [a, b] = [s.from, s.to].map(|p| Vec2::from(view.dot(p)) - 0.5);
            let thick = (s.width * view.scale).round().max(1.0);
            let (low, high) = (a.min(b) - thick, a.max(b) + thick);
            let (x, y) = (area.x as f32, area.y as f32);
            if high.x > x && high.y > y && low.x < x + area.w as f32 && low.y < y + area.h as f32 {
                let ink = COLOURS[s.ground.kind() as usize];
                c.line_in(area, a.into(), b.into(), thick as i32, ink, |x, y| area.holds(x, y) && keep(x, y));
            }
        }
    }
}

/// How the flat world lies on the picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flat {
    /// The world point (x, z) at the dot `mid`.
    pub centre: Vec2,
    pub mid: (f32, f32),
    /// Dots a metre.
    pub scale: f32,
    /// The world direction that points up, length 1. North is (0, -1).
    pub up: Vec2,
}
pub const NORTH: Vec2 = Vec2::new(0.0, -1.0);

impl Flat {
    fn right(&self) -> Vec2 {
        Vec2::new(-self.up.y, self.up.x)
    }
    pub fn dot(&self, world: Vec2) -> (f32, f32) {
        let d = (world - self.centre) * self.scale;
        (self.mid.0 + d.dot(self.right()), self.mid.1 - d.dot(self.up))
    }
    pub fn world(&self, dot: (f32, f32)) -> Vec2 {
        self.centre + (self.right() * (dot.0 - self.mid.0) - self.up * (dot.1 - self.mid.1)) / self.scale
    }
}
