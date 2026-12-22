//! The city as a picture from above, one dot a metre with smaller copies, for the small map and the full-screen map.
//! x to the right is east, down is +z (south).

use crate::canvas::{Area, Canvas, Ink};
use glam::Vec2;
use oc_city::export::{BoxRow, City};
use serde::Deserialize;
use std::{fs, path::Path};

/// What a dot shows. In the smaller copies the highest wins, so roads never break up.
const OUTSIDE: u8 = 0;
const LAND: u8 = 1;
const BLOCK: u8 = 2;
const HOUSE: u8 = 3;
/// The first of four road kinds, small to large.
const ROAD: u8 = 4;

const COLOURS: [Ink; 8] = [
    [16, 22, 32, 255],
    [32, 42, 48, 255],
    [44, 57, 64, 255],
    [72, 82, 98, 255],
    [104, 122, 130, 255],
    [116, 134, 142, 255],
    [126, 146, 154, 255],
    [150, 170, 178, 255],
];
/// Road classes of the export: arterial, downtown, collector, local, alley.
const CLASSES: [u8; 5] = [ROAD + 3, ROAD + 2, ROAD + 1, ROAD + 1, ROAD];

const LEVELS: usize = 5;

#[derive(Clone, Debug)]
struct Level {
    width: usize,
    height: usize,
    dots: Vec<u8>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct District {
    pub id: String,
    pub polygon: Vec<[f32; 2]>,
}
impl District {
    pub fn name(&self) -> &str {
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
    /// The world point of the first dot, and the size in metres.
    pub from: Vec2,
    pub size: Vec2,
    levels: Vec<Level>,
    pub districts: Vec<District>,
}

struct Brush<'a> {
    level: &'a mut Level,
    from: Vec2,
}
impl Brush<'_> {
    fn rect(&mut self, x0: f32, z0: f32, x1: f32, z1: f32, kind: u8) {
        let side = |v: f32, max: usize| (v.round().max(0.0) as usize).min(max);
        let (w, h) = (self.level.width, self.level.height);
        let (left, right) = (side(x0 - self.from.x, w), side(x1 - self.from.x, w));
        for y in side(z0 - self.from.y, h)..side(z1 - self.from.y, h) {
            for d in &mut self.level.dots[y * w + left..y * w + right.max(left)] {
                *d = (*d).max(kind);
            }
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

    pub fn of(city: &City) -> CityMap {
        let mut from = Vec2::splat(f32::MAX);
        let mut to = Vec2::splat(f32::MIN);
        for t in &city.tiles {
            from = from.min(Vec2::new(t.bounds.min_x, t.bounds.min_z));
            to = to.max(Vec2::new(t.bounds.max_x, t.bounds.max_z));
        }
        if city.tiles.is_empty() {
            (from, to) = (Vec2::ZERO, Vec2::ONE);
        }
        let size = to - from;
        let (width, height) = (size.x.ceil().max(1.0) as usize, size.y.ceil().max(1.0) as usize);
        let mut first = Level { width, height, dots: vec![OUTSIDE; width * height] };
        let mut brush = Brush { level: &mut first, from };
        for t in &city.tiles {
            brush.rect(t.bounds.min_x, t.bounds.min_z, t.bounds.max_x, t.bounds.max_z, LAND);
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
        }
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
        CityMap { from, size, levels, districts: Vec::new() }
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
        let area = c.touch(area);
        for y in area.y..area.y + area.h {
            let mut p = (view.world((area.x as f32 + 0.5, y as f32 + 0.5)) - self.from) * step;
            let row = (y as usize * c.width + area.x as usize) * 4;
            for (x, dot) in (area.x..).zip(c.dots[row..row + area.w as usize * 4].chunks_exact_mut(4)) {
                if keep(x, y) {
                    // West or north of the map the index turns into a huge number and falls outside.
                    let (i, j) = (p.x.floor() as i32 as usize, p.y.floor() as i32 as usize);
                    let kind = if i < level.width && j < level.height { level.dots[j * level.width + i] } else { OUTSIDE };
                    dot.copy_from_slice(&COLOURS[kind as usize]);
                }
                p += across;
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
