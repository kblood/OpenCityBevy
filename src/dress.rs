//! Small things that make the streets look lived in, planned by rule from the export: posters, paintings, pipes, cables, awnings
//! and fans on blank walls, machines on flat roofs, lids, stains and leaves on the ground, and the light signs and shops throw on it.
//! They go into the meshes the city has anyway, so they cost triangles and no draws. The same tile always gets the same things.

use crate::{
    citymesh::{BAKE, CHUNK, Parts, box_paint, is_pane},
    collide::{Kind, Obb},
    export::{BoxRow, CURB, City, SLAB_MEDIAN, Tile},
    look::*,
};
use bevy::prelude::*;
use oc_sky::signs::{self, Board};
use std::{
    collections::HashMap,
    f32::consts::{FRAC_PI_2, PI},
    sync::OnceLock,
};

/// Faces of small things added to one chunk, at most. Awnings and machines on roofs come on top: they are solid, so none may be left
/// out, and there is one a window and seven a roof at most.
const FACES: usize = 420;
/// The export's colour of the city's flat roofs.
const FLAT_ROOF: u32 = 0xa9a69d;
const WHITE: u32 = 0xffffff;
/// How high the small pictures lie on blocks and pavements.
const ON_PAVING: f32 = CURB + 0.016;

fn boards() -> &'static [Board] {
    static BOARDS: OnceLock<Vec<Board>> = OnceLock::new();
    BOARDS.get_or_init(|| {
        signs::city().unwrap_or_else(|e| {
            error!("{e}");
            Vec::new()
        })
    })
}

/// The solids of what stands on roofs and hangs over pavements, for the city's world.
pub fn solids(city: &City) -> Vec<Obb> {
    let part = |tiles: &[Tile]| tiles.iter().flat_map(|t| dress(t, None)).collect::<Vec<_>>();
    std::thread::scope(|s| {
        let work: Vec<_> = city.tiles.chunks(city.tiles.len().div_ceil(6).max(1)).map(|t| s.spawn(move || part(t))).collect();
        work.into_iter().flat_map(|w| w.join().expect("dressing the city panicked")).collect()
    })
}

/// Adds everything to the meshes of a tile and returns the solids; without meshes only those are planned.
pub fn dress(tile: &Tile, parts: Option<&mut Parts>) -> Vec<Obb> {
    let mut plan = Plan::new(tile, parts);
    plan.awnings();
    plan.roofs();
    if plan.parts.is_some() {
        let walls = plan.walls();
        for w in &walls {
            plan.wall(w);
        }
        plan.cables(&walls);
        plan.ground();
    }
    plan.solids
}

/// The outer face of a wall.
#[derive(Clone, Copy)]
struct Wall {
    /// The middle of its lower edge.
    foot: Vec3,
    /// Away from the house, and to the right for whoever looks at it.
    out: Vec3,
    along: Vec3,
    long: f32,
    high: f32,
}
impl Wall {
    /// A place on it: so far right of the middle, up from its foot, and off the wall.
    fn at(&self, s: f32, y: f32, off: f32) -> Vec3 {
        self.foot + self.along * s + Vec3::Y * y + self.out * off
    }
    fn axes(&self) -> Mat3 {
        Mat3::from_cols(self.along, Vec3::Y, self.out)
    }
    fn roll(&self, k: i32) -> f32 {
        let c = (self.foot * 4.0).round().as_ivec3();
        chance(c.x ^ (c.y << 12), c.z, 500 + k)
    }
}
/// Left, right, low and high edge on a wall, as [`Wall::at`] counts.
type Spot = [f32; 4];

struct Plan<'a> {
    tile: &'a Tile,
    parts: Option<&'a mut Parts>,
    used: HashMap<(i32, i32), usize>,
    /// Boxes by squares of 8 m.
    grid: HashMap<(i32, i32), Vec<u32>>,
    /// Floors and roofs: whatever lies under one is inside.
    covers: Vec<&'a BoxRow>,
    solids: Vec<Obb>,
}

const SQUARE: f32 = 8.0;
fn square(v: f32) -> i32 {
    (v / SQUARE).floor() as i32
}
/// Half its size along x and z.
fn spread(b: &BoxRow) -> Vec2 {
    let (sin, cos) = b.yaw.sin_cos();
    Vec2::new(b.size[0] * cos.abs() + b.size[2] * sin.abs(), b.size[0] * sin.abs() + b.size[2] * cos.abs()) / 2.0
}
fn yaw(way: Vec3) -> f32 {
    way.x.atan2(way.z)
}

impl<'a> Plan<'a> {
    fn new(tile: &'a Tile, parts: Option<&'a mut Parts>) -> Plan<'a> {
        let mut grid: HashMap<(i32, i32), Vec<u32>> = HashMap::new();
        for (i, b) in tile.boxes.iter().enumerate().filter(|(_, b)| b.centre[1] - b.size[1] / 2.0 < 24.0) {
            let h = spread(b);
            for x in square(b.centre[0] - h.x)..=square(b.centre[0] + h.x) {
                for z in square(b.centre[2] - h.y)..=square(b.centre[2] + h.y) {
                    grid.entry((x, z)).or_default().push(i as u32);
                }
            }
        }
        let covers = tile.boxes.iter().filter(|b| b.size[0].min(b.size[2]) > 6.0 && b.size[1] < 1.2).collect();
        Plan { tile, parts, used: HashMap::new(), grid, covers, solids: Vec::new() }
    }

    /// Where the faces at `p` go: the near or the far mesh of its chunk. `None` when that has enough of them.
    fn mesh(&mut self, p: Vec3, far: bool, faces: usize) -> Option<&mut Builder> {
        let key = ((p.x / CHUNK).floor() as i32, (p.z / CHUNK).floor() as i32);
        let used = self.used.entry(key).or_default();
        if *used + faces > FACES {
            return None;
        }
        *used += faces;
        Some(&mut self.parts.as_mut()?.entry(key).or_default()[!far as usize])
    }

    /// The same for what has a solid.
    fn must(&mut self, p: Vec3) -> Option<&mut Builder> {
        let key = ((p.x / CHUNK).floor() as i32, (p.z / CHUNK).floor() as i32);
        Some(&mut self.parts.as_mut()?.entry(key).or_default()[0])
    }

    fn covered(&self, p: Vec3) -> bool {
        self.covers.iter().any(|b| {
            let (h, up) = (spread(b), b.centre[1] - p.y);
            (0.0..9.0).contains(&up) && (p.x - b.centre[0]).abs() < h.x && (p.z - b.centre[2]).abs() < h.y
        })
    }

    /// The outer face of a thin upright box, if exactly one of its sides is outside.
    fn face(&self, b: &BoxRow, thin: f32) -> Option<Wall> {
        let h = spread(b);
        let (n, deep, long) = if h.x < h.y { (Vec3::X, h.x, h.y) } else { (Vec3::Z, h.y, h.x) };
        let square = (b.yaw / FRAC_PI_2 - (b.yaw / FRAC_PI_2).round()).abs() < 0.01;
        if b.pitch != 0.0 || !square || deep * 2.0 > thin {
            return None;
        }
        let c = Vec3::from(b.centre);
        let open = |out: Vec3| !self.covered(c + out * (deep + 1.6));
        let out = match (open(n), open(-n)) {
            (true, false) => n,
            (false, true) => -n,
            _ => return None,
        };
        let foot = c + out * deep - Vec3::Y * b.size[1] / 2.0;
        Some(Wall { foot, out, along: Vec3::Y.cross(out), long: long * 2.0, high: b.size[1] })
    }

    /// Blank walls that are worth something.
    fn walls(&self) -> Vec<Wall> {
        let blank =
            |b: &&BoxRow| b.colour != 0 && b.facade >= 0 && b.size[1] >= 2.9 && b.size[0].max(b.size[2]) >= 5.0 && !is_pane(b.colour);
        self.tile.boxes.iter().filter(blank).filter_map(|b| self.face(b, 0.45)).collect()
    }

    /// What is on a wall or up to `deep` metres before it already.
    fn taken(&self, w: &Wall, deep: f32) -> Vec<Spot> {
        let mut out = Vec::new();
        let mut seen = Vec::new();
        let steps = (w.long / SQUARE).ceil() as i32;
        for (step, off) in (0..=steps).flat_map(|s| [(s, 0.0), (s, deep)]) {
            let p = w.at((step as f32 * SQUARE - w.long / 2.0).min(w.long / 2.0), 0.0, off);
            let key = (square(p.x), square(p.z));
            if seen.contains(&key) {
                continue;
            }
            seen.push(key);
            for b in self.grid.get(&key).into_iter().flatten().map(|i| &self.tile.boxes[*i as usize]) {
                let (h, to) = (spread(b), Vec3::from(b.centre) - w.foot);
                let half = |way: Vec3| h.x * way.x.abs() + h.y * way.z.abs();
                let (off, s) = (to.dot(w.out), to.dot(w.along));
                if off + half(w.out) > 0.03 && off - half(w.out) < deep {
                    let up = b.size[1] / 2.0 + b.pitch.abs() * 2.0;
                    out.push([s - half(w.along), s + half(w.along), to.y - up, to.y + up]);
                }
            }
        }
        for b in boards() {
            let to = b.at - w.foot;
            if to.dot(w.out).abs() < 0.8 && oc_sky::mesh::facing(b.yaw).dot(w.out) > 0.9 && to.dot(w.along).abs() < w.long {
                let s = to.dot(w.along);
                out.push([s - b.size.x / 2.0, s + b.size.x / 2.0, to.y - b.size.y / 2.0, to.y + b.size.y / 2.0]);
            }
        }
        out
    }

    /// A flat picture on a wall.
    fn stick(&mut self, w: &Wall, [s0, s1, y0, y1]: Spot, off: f32, uvs: [Vec2; 4], paint: Paint, far: bool) {
        let corners = [(s0, y0), (s1, y0), (s1, y1), (s0, y1)].map(|(s, y)| w.at(s, y, off));
        if let Some(m) = self.mesh(corners[0], far, 1) {
            m.quad(corners, uvs, paint);
        }
    }

    fn wall(&mut self, w: &Wall) {
        let mut taken = self.taken(w, 0.9);
        let edge = w.long / 2.0;
        let mut take = |spot: Spot| {
            let ok = spot[0] > -edge + 0.1 && spot[1] < edge - 0.1 && spot[3] < w.high - 0.05;
            let ok = ok && taken.iter().all(|t| spot[1] + 0.1 < t[0] || t[1] + 0.1 < spot[0] || spot[3] < t[2] || t[3] < spot[2]);
            if ok {
                taken.push(spot);
            }
            ok
        };
        let decal = |hex: u32| Paint::new(hex, Layer::Decal).code(DECAL);
        let street = w.foot.y < 0.6;

        // ---- one big painting
        let tall = (w.high - 1.3).min(6.5);
        let wide = (tall * 2.0).min(w.long * 0.6);
        if street && w.long > 11.0 && w.high > 3.8 && w.roll(0) < 0.34 {
            let spot = [-wide / 2.0, wide / 2.0, 0.9, 0.9 + tall];
            if take(spot) {
                let tint = [0xffffff, 0xf4e6ff, 0xe4fff4, 0xfff0d8][(w.roll(1) * 3.99) as usize];
                let uvs = [Vec2::new(0.0, 1.0), Vec2::ONE, Vec2::new(1.0, 0.0), Vec2::ZERO];
                self.stick(w, spot, 0.02, uvs, Paint::new(tint, Layer::Mural), true);
            }
        }

        // ---- pipes from the gutter at the ends
        let pipe = Paint::new(0x7d7a72, Layer::Plain);
        for (k, s) in [(2, -edge + 0.35), (3, edge - 0.35)] {
            if w.roll(k) < 0.6 && take([s - 0.07, s + 0.07, 0.0, w.high - 0.06]) {
                let (at, axes) = (w.at(s, w.high / 2.0, 0.07), w.axes());
                if let Some(m) = self.mesh(at, false, 3) {
                    m.cuboid(at, Vec3::new(0.05, w.high / 2.0, 0.05), axes, 1 | 2 | 16, pipe, pipe);
                }
            }
        }

        let slots = (w.long / 5.5) as i32;
        for i in 0..slots {
            let s = -edge + (i as f32 + 0.5) * w.long / slots as f32;
            let roll = |k: i32| w.roll(10 + i * 16 + k);
            if street {
                // ---- a service door, paint of a spray can, posters in a row
                let kind = roll(0);
                if kind < 0.14 {
                    let spot = [s - 0.55, s + 0.55, 0.0, 2.15];
                    if take(spot) {
                        let hex = [0xffffff, 0xd8b0a0, 0xb0c4d8][(roll(1) * 2.99) as usize];
                        self.stick(w, spot, 0.02, cell_uvs(cell::DOOR), decal(hex), false);
                    }
                } else if kind < 0.40 {
                    let (wide, y) = (1.6 + 1.6 * roll(1), 0.4 + 0.7 * roll(2));
                    let spot = [s - wide / 2.0, s + wide / 2.0, y, y + wide * 0.55];
                    if take(spot) {
                        let which = if roll(3) < 0.5 { cell::SCRAWL } else { cell::TAG };
                        let hex = [0xe4577f, 0x3fb7c4, 0xf2f0e6, 0x3a3f63, 0xe9b23e][(roll(4) * 4.99) as usize];
                        self.stick(w, spot, 0.02, cell_uvs(which), decal(hex), false);
                    }
                } else if kind < 0.72 {
                    let first = (roll(1) * 15.99) as usize;
                    let count = 1 + (roll(2) * 3.6) as usize;
                    for k in 0..count {
                        let left = s + (k as f32 - count as f32 / 2.0) * 1.22;
                        let y = 0.85 + 0.12 * roll(4 + k as i32);
                        let spot = [left, left + 1.08, y, y + 1.55];
                        if take(spot) {
                            // The same one twice, then another, as they are pasted.
                            let uvs = cell_uvs((first + k / 2 * 5) % 16);
                            self.stick(w, spot, 0.02, uvs, Paint::new(WHITE, Layer::Poster).code(DECAL), false);
                        }
                    }
                }
            }
            // ---- a cooling unit with its dirt below it, or a grille
            let low = if street { 3.0 } else { 0.5 };
            if w.high > low + 1.8 && roll(9) < 0.42 {
                let y = low + 0.9 + 0.3 * roll(10);
                let s = s + (roll(11) - 0.5) * 2.0;
                let unit = roll(12) < 0.7;
                let half = if unit { 0.42 } else { 0.35 };
                if !take([s - half, s + half, y - 1.2, y + 0.62]) {
                    continue;
                }
                self.stick(w, [s - half * 0.9, s + half * 0.9, y - 1.2, y], 0.015, cell_uvs(cell::STREAK), decal(WHITE), false);
                let off = if unit { 0.36 } else { 0.02 };
                let picture = if unit { cell::FAN } else { cell::GRILLE };
                if unit {
                    let (at, axes) = (w.at(s, y + 0.3, 0.175), w.axes());
                    let case = Paint::new(0xb4b6b0, Layer::Plain);
                    if let Some(m) = self.mesh(at, false, 6) {
                        m.cuboid(at, Vec3::new(half, 0.3, 0.17), axes, 0x1f, case, case);
                    }
                }
                self.stick(w, [s - half, s + half, y, y + 0.6], off, cell_uvs(picture), decal(WHITE), false);
            }
        }

        // ---- a cable from end to end under the edge
        let y = w.high - 0.4;
        if w.roll(4) < 0.4 && w.foot.y < 9.0 && take([-edge + 0.2, edge - 0.2, y - 0.3, y]) {
            let (from, to) = (w.at(-edge + 0.2, y, 0.05), w.at(edge - 0.2, y - 0.15, 0.05));
            if let Some(m) = self.mesh(w.foot, false, 18) {
                m.cable(from, to, 0.12, Paint::new(0x26272a, Layer::Plain));
            }
        }
    }

    /// Lines across alleys, some with bulbs.
    fn cables(&mut self, walls: &[Wall]) {
        let mut left = 24;
        for (i, a) in walls.iter().enumerate() {
            for b in &walls[i + 1..] {
                let to = b.foot - a.foot;
                let gap = to.dot(a.out);
                if a.out.dot(b.out) > -0.9 || !(3.5..16.0).contains(&gap) || left == 0 {
                    continue;
                }
                let s = to.dot(a.along);
                let (from, till) = ((-a.long / 2.0).max(s - b.long / 2.0) + 0.6, (a.long / 2.0).min(s + b.long / 2.0) - 0.6);
                let roll = |k: i32| a.roll(60 + k) * 0.5 + b.roll(60 + k) * 0.5;
                let low = a.foot.y.max(b.foot.y) + 0.3;
                let y = (a.foot.y + a.high).min(b.foot.y + b.high).min(9.0) - 0.4;
                if from > till || y < low.max(4.6) || roll(0) > 0.55 {
                    continue;
                }
                let start = a.at(from + (till - from) * roll(1), y - a.foot.y, 0.0);
                if self.covered(start + a.out * gap / 2.0) {
                    continue;
                }
                let (end, sag) = (start + a.out * gap, 0.12 + gap * 0.03);
                let bulbs = roll(2) < 0.5;
                let Some(m) = self.mesh(start, false, if bulbs { 48 } else { 18 }) else { continue };
                m.cable(start, end, sag, Paint::new(0x222326, Layer::Plain));
                if bulbs {
                    let shine = Paint::new(0xffe2a0, Layer::Plain).code(LAMP);
                    for k in 1..6 {
                        let t = k as f32 / 6.0;
                        let at = start.lerp(end, t) - Vec3::Y * (sag * 4.0 * t * (1.0 - t) + 0.09);
                        m.block(at, Vec3::splat(0.13), shine);
                    }
                }
                left -= 1;
            }
        }
    }

    /// Striped cloth over shop windows, high enough to walk under.
    fn awnings(&mut self) {
        const DEEP: f32 = 1.05;
        let glass = |b: &&BoxRow| {
            let (low, top) = (b.centre[1] - b.size[1] / 2.0, b.centre[1] + b.size[1] / 2.0);
            is_pane(b.colour) && b.size[0].max(b.size[2]) >= 2.4 && b.size[1] >= 1.5 && low < 1.6 && (2.3..4.0).contains(&top)
        };
        for b in self.tile.boxes.iter().filter(glass) {
            // Neighbours agree.
            let house = |k: i32| chance((b.centre[0] / 14.0).floor() as i32, (b.centre[2] / 14.0).floor() as i32, 700 + k);
            if house(0) > 0.6 {
                continue;
            }
            let Some(w) = self.face(b, 0.4) else { continue };
            let low = (w.high + w.foot.y).max(2.55) - w.foot.y;
            let (y0, y1) = (low + 0.05, low + 0.5);
            let edge = w.long / 2.0;
            let clear = |t: &Spot| t[1] < -edge + 0.1 || t[0] > edge - 0.1 || t[3] < y0 - 0.2 || t[2] > y1;
            // Frames stand out a little; whatever stands out more is in the way.
            let before = Wall { foot: w.foot + w.out * 0.3, ..w };
            if !self.taken(&before, DEEP).iter().all(clear) {
                continue;
            }
            let middle = w.at(0.0, y0 + 0.12, DEEP / 2.0);
            self.solids.push(Obb::new(middle, Vec3::new(w.long, 0.16, DEEP), yaw(w.out), 0.0, Kind::Solid));
            let colour = [0xb8483a, 0x2f6f73, 0x3b5a8c, 0xc08a2e, 0x5d7a3f][(house(1) * 4.99) as usize];
            let stripes = (w.long / 0.6).round().clamp(2.0, 16.0) as usize;
            let Some(m) = self.must(middle) else { continue };
            let uv = [Vec2::ZERO; 4];
            for i in 0..stripes {
                let s = |i: usize| -edge + w.long * i as f32 / stripes as f32;
                let (s0, s1) = (s(i), s(i + 1));
                let cloth = Paint::new(if i.is_multiple_of(2) { colour } else { 0xe6dfcc }, Layer::Plain);
                m.quad([w.at(s0, y0, DEEP), w.at(s1, y0, DEEP), w.at(s1, y1, 0.0), w.at(s0, y1, 0.0)], uv, cloth);
                m.quad([w.at(s0, y0 - 0.2, DEEP), w.at(s1, y0 - 0.2, DEEP), w.at(s1, y0, DEEP), w.at(s0, y0, DEEP)], uv, cloth);
            }
            let under = Paint::new(colour, Layer::Plain);
            m.quad([w.at(edge, y0, DEEP), w.at(-edge, y0, DEEP), w.at(-edge, y1, 0.0), w.at(edge, y1, 0.0)], uv, under);
        }
    }

    /// Machines, tanks, hatches, aerials and mended places on flat roofs.
    fn roofs(&mut self) {
        let flat =
            |b: &&BoxRow| b.colour == FLAT_ROOF && b.facade >= 0 && b.pitch == 0.0 && b.size[0].min(b.size[2]) > 9.0 && b.centre[1] > 6.0;
        for b in self.tile.boxes.iter().filter(flat) {
            let (c, h, top) = (Vec3::from(b.centre), spread(b), b.centre[1] + b.size[1] / 2.0);
            if self.covered(c.with_y(top + 0.1)) {
                continue;
            }
            let inside = |x: f32, z: f32| (x - c.x).abs() < h.x && (z - c.z).abs() < h.y;
            let mut taken: Vec<[f32; 4]> = (self.tile.boxes.iter())
                .filter(|o| (top - 0.25..top + 3.5).contains(&(o.centre[1] - o.size[1] / 2.0)) && inside(o.centre[0], o.centre[2]))
                .map(|o| (o.centre, spread(o)))
                .chain(
                    (self.tile.flats.iter())
                        .filter(|f| (f.y - top).abs() < 0.6 && inside(f.x, f.z))
                        .map(|f| ([f.x, f.y, f.z], Vec2::new(f.width, f.depth) / 2.0)),
                )
                .map(|(c, h)| [c[0] - h.x, c[0] + h.x, c[2] - h.y, c[2] + h.y])
                .collect();
            let roll = |k: i32| chance((c.x * 4.0) as i32, (c.z * 4.0) as i32, 800 + k);
            for i in 0..7 {
                let r = |k: i32| roll(i * 8 + k);
                let kind = r(0);
                // Wide, high, deep.
                let size = match kind {
                    k if k < 0.40 => Vec3::new(2.2, 1.3, 1.5),
                    k if k < 0.55 => Vec3::new(2.0, 2.4, 2.0),
                    k if k < 0.70 => Vec3::new(1.2, 0.45, 1.2),
                    k if k < 0.85 => Vec3::new(0.3, 4.5, 0.3),
                    _ => Vec3::new(5.0, 0.45, 0.55),
                };
                let turned = r(1) < 0.5;
                let half = if turned { Vec2::new(size.z, size.x) } else { Vec2::new(size.x, size.z) } / 2.0;
                let reach = h - half - 1.6;
                if reach.min_element() < 0.5 {
                    continue;
                }
                let (x, z) = (c.x + (r(2) * 2.0 - 1.0) * reach.x, c.z + (r(3) * 2.0 - 1.0) * reach.y);
                let apart =
                    |t: &[f32; 4]| x + half.x + 0.7 < t[0] || t[1] + 0.7 < x - half.x || z + half.y + 0.7 < t[2] || t[3] + 0.7 < z - half.y;
                if !taken.iter().all(apart) {
                    continue;
                }
                taken.push([x - half.x, x + half.x, z - half.y, z + half.y]);
                let foot = Vec3::new(x, top, z);
                let turn = if turned { FRAC_PI_2 } else { 0.0 };
                self.solids.push(Obb::new(foot + Vec3::Y * size.y / 2.0, size, turn, 0.0, Kind::Solid));
                self.on_roof(foot, size, turn, kind);
            }
            // Mended places.
            for i in 0..4 {
                let r = |k: i32| roll(80 + i * 8 + k);
                let half = Vec2::new(0.9 + 1.6 * r(0), 0.8 + 1.4 * r(1));
                let reach = h - half - 0.8;
                if reach.min_element() > 0.0 {
                    let at = Vec3::new(c.x + (r(2) * 2.0 - 1.0) * reach.x, top + 0.02, c.z + (r(3) * 2.0 - 1.0) * reach.y);
                    let which = if r(4) < 0.6 { cell::TAR } else { cell::RUST };
                    self.lay(at, half, which, (r(5) * 3.99) as usize, true);
                }
            }
        }
    }

    fn on_roof(&mut self, foot: Vec3, size: Vec3, turn: f32, kind: f32) {
        let axes = Mat3::from_rotation_y(turn);
        let case = Paint::new(0xaeb0aa, Layer::Concrete);
        let steel = Paint::new(0x5d6266, Layer::Plain);
        let picture = Paint::new(WHITE, Layer::Decal).code(DECAL);
        let Some(m) = self.must(foot) else { return };
        let middle = foot + Vec3::Y * size.y / 2.0;
        // A picture on the side that faces `z`, or on top.
        let front = |m: &mut Builder, z: Vec3, y: Vec3, half: Vec2, off: f32, which: usize| {
            let x = y.cross(z);
            let c = middle + z * off;
            let corners =
                [c - x * half.x - y * half.y, c + x * half.x - y * half.y, c + x * half.x + y * half.y, c - x * half.x + y * half.y];
            m.quad(corners, cell_uvs(which), picture);
        };
        if kind < 0.40 {
            // A cooling machine: two fans on top, grilles at the long sides.
            m.cuboid(middle, size / 2.0, axes, 0x37, case, case);
            for z in [axes.z_axis, -axes.z_axis] {
                front(m, z, Vec3::Y, Vec2::new(size.x * 0.42, size.y * 0.36), size.z / 2.0 + 0.015, cell::GRILLE);
            }
            for x in [-0.5, 0.5] {
                let c = foot + Vec3::Y * (size.y + 0.015) + axes.x_axis * x;
                let (a, b) = (axes.x_axis * 0.45, axes.z_axis * 0.45);
                m.quad([c - a + b, c + a + b, c + a - b, c - a - b], cell_uvs(cell::FAN), picture);
            }
        } else if kind < 0.55 {
            // A water tank on a stand.
            let wood = Paint::new(0x8a6a4c, Layer::Bark);
            for (x, z) in [(-0.6, -0.6), (0.6, -0.6), (-0.6, 0.6), (0.6, 0.6)] {
                m.cuboid(foot + Vec3::new(x, 0.3, z), Vec3::new(0.06, 0.3, 0.06), Mat3::IDENTITY, 0x33, steel, steel);
            }
            m.cone(foot + Vec3::Y * 0.6, 1.0, 0.95, 1.4, 8, 0.0, wood, false);
            m.cone(foot + Vec3::Y * 2.0, 1.05, 0.05, 0.4, 8, 0.0, steel, false);
        } else if kind < 0.70 {
            m.cuboid(middle, size / 2.0, axes, 0x37, case, case);
            let c = foot + Vec3::Y * (size.y + 0.015);
            let (a, b) = (axes.x_axis * 0.55, axes.z_axis * 0.55);
            m.quad([c - a + b, c + a + b, c + a - b, c - a - b], cell_uvs(cell::HATCH), picture);
        } else if kind < 0.85 {
            // An aerial, stayed by two wires.
            m.trunk(foot, 0.05, 0.03, size.y, 4, steel);
            for (up, half) in [(0.97, 0.45), (0.86, 0.65), (0.75, 0.55)] {
                let c = foot + Vec3::Y * size.y * up;
                m.cable(c - axes.x_axis * half, c + axes.x_axis * half, 0.0, steel);
            }
        } else {
            // A duct with a bend up at one end.
            m.cuboid(middle, size / 2.0, axes, 0x37, case, case);
            let end = foot + axes.x_axis * (size.x / 2.0 - 0.3) + Vec3::Y * 0.6;
            m.cuboid(end, Vec3::new(0.27, 0.55, 0.27), axes, 0x37, case, steel);
        }
    }

    /// A picture that lies on the ground, turned by quarters.
    fn lay(&mut self, at: Vec3, half: Vec2, which: usize, quarters: usize, far: bool) {
        let mut uvs = cell_uvs(which);
        uvs.rotate_left(quarters % 4);
        if let Some(m) = self.mesh(at, far, 1) {
            let p = [(-half.x, -half.y), (-half.x, half.y), (half.x, half.y), (half.x, -half.y)];
            // Cracks are pale in paving, and dark in roads and yards.
            let dark = which == cell::CRACK && at.y != ON_PAVING;
            let paint = Paint::new(if dark { CRACK_IN_ASPHALT } else { WHITE }, Layer::Decal).code(DECAL);
            m.quad(p.map(|(x, z)| at + Vec3::new(x, 0.0, z)), uvs, paint);
        }
    }

    fn ground(&mut self) {
        let tile = self.tile;
        for r in &tile.roads {
            let (long, wide) = ((r.x1 - r.x0).max(r.z1 - r.z0), (r.x1 - r.x0).min(r.z1 - r.z0));
            let on_x = r.x1 - r.x0 > r.z1 - r.z0;
            for i in 0..(long / 10.0) as i32 {
                let roll = |k: i32| chance((r.x0 * 2.0) as i32 + i * 31, (r.z0 * 2.0) as i32, 900 + k);
                let side = if roll(1) < 0.5 { -1.0 } else { 1.0 };
                // Which picture, half its size along and across, and how far off the middle.
                let (which, half, off) = match roll(0) {
                    k if k < 0.20 => (cell::MANHOLE, Vec2::splat(0.42), wide * 0.23),
                    k if k < 0.42 => (cell::DRAIN, Vec2::new(0.45, 0.45), wide / 2.0 - 0.4),
                    k if k < 0.58 => (cell::TAR, Vec2::new(1.0 + 1.4 * roll(3), 0.8 + 0.7 * roll(4)), wide * 0.25 * roll(5)),
                    k if k < 0.74 => (cell::SEAMS, Vec2::new(2.2, 2.2), wide * 0.2),
                    k if k < 0.86 => (cell::CRACK, Vec2::new(1.5, 1.5), wide * 0.3 * roll(5)),
                    k if k < 0.95 => (cell::OIL, Vec2::splat(0.6 + 0.7 * roll(3)), wide * 0.25),
                    _ => continue,
                };
                let (s, off) = ((i as f32 + 0.2 + 0.6 * roll(2)) * 10.0, side * off);
                let (mx, mz) = ((r.x0 + r.x1) / 2.0, (r.z0 + r.z1) / 2.0);
                let (at, half) = if on_x {
                    (Vec3::new(r.x0 + s, 0.018, mz + off), half)
                } else {
                    (Vec3::new(mx + off, 0.018, r.z0 + s), Vec2::new(half.y, half.x))
                };
                // The bars of a drain lie across the kerb.
                let turn = if which == cell::DRAIN { on_x as usize } else { (roll(6) * 3.99) as usize };
                self.lay(at, half, which, turn, false);
            }
        }
        // Along the edges of blocks and pavements, where one walks.
        for s in tile.slabs.iter().filter(|s| s.kind != SLAB_MEDIAN) {
            let (w, d) = (s.x1 - s.x0, s.z1 - s.z0);
            for (k, long) in [w, w, d, d].into_iter().enumerate() {
                for i in 0..(long / 8.0) as i32 {
                    let roll = |n: i32| chance((s.x0 * 2.0) as i32 + i * 37, (s.z0 * 2.0) as i32 + k as i32 * 1009, 930 + n);
                    let (which, half) = match roll(0) {
                        r if r < 0.16 => (cell::LITTER, 0.7),
                        r if r < 0.30 => (cell::LEAVES, 0.9),
                        r if r < 0.42 => (cell::OIL, 0.45),
                        r if r < 0.52 => (cell::MANHOLE, 0.33),
                        r if r < 0.60 => (cell::RUST, 0.6),
                        r if r < 0.70 => (cell::CRACK, 0.8),
                        _ => continue,
                    };
                    let off = (1.1 + 1.9 * roll(1)).min(w.min(d) / 2.0);
                    let along = (i as f32 + 0.15 + 0.7 * roll(2)) * 8.0;
                    let (x, z) =
                        [(s.x0 + along, s.z0 + off), (s.x0 + along, s.z1 - off), (s.x0 + off, s.z0 + along), (s.x1 - off, s.z0 + along)][k];
                    self.lay(Vec3::new(x, ON_PAVING, z), Vec2::splat(half), which, (roll(3) * 3.99) as usize, false);
                }
            }
        }
        // Car parks and yards.
        for f in tile.flats.iter().filter(|f| f.kind == 2) {
            for i in 0..((f.width * f.depth / 45.0) as i32).min(16) {
                let roll = |n: i32| chance((f.x * 2.0) as i32 + i * 41, (f.z * 2.0) as i32, 960 + n);
                let (which, half) = match roll(0) {
                    r if r < 0.45 => (cell::OIL, 0.5 + 0.5 * roll(1)),
                    r if r < 0.62 => (cell::CRACK, 1.4),
                    r if r < 0.78 => (cell::SEAMS, 1.9),
                    r if r < 0.90 => (cell::TAR, 1.2),
                    _ => (cell::LEAVES, 1.0),
                };
                let reach = Vec2::new(f.width, f.depth) / 2.0 - half;
                if reach.min_element() > 0.0 {
                    let at = Vec3::new(f.x + (roll(2) * 2.0 - 1.0) * reach.x, f.y + 0.02, f.z + (roll(3) * 2.0 - 1.0) * reach.y);
                    self.lay(at, Vec2::splat(half), which, (roll(4) * 3.99) as usize, false);
                }
            }
        }
        // Fallen leaves round the trees.
        for t in &tile.trees {
            let roll = |n: i32| chance((t.x * 8.0) as i32, (t.z * 8.0) as i32, 990 + n);
            if roll(0) < 0.5 {
                let y = height(tile, t.x, t.z) + 0.03;
                let at = Vec3::new(t.x + roll(1) - 0.5, y, t.z + roll(2) - 0.5);
                self.lay(at, Vec2::splat(1.0 + 0.5 * roll(3)), cell::LEAVES, (roll(4) * 3.99) as usize, false);
            }
        }
    }
}

/// How high the ground is drawn.
fn height(tile: &Tile, x: f32, z: f32) -> f32 {
    let on = |x0: f32, z0: f32, x1: f32, z1: f32| (x0..x1).contains(&x) && (z0..z1).contains(&z);
    let slab = if tile.slabs.iter().any(|s| on(s.x0, s.z0, s.x1, s.z1)) { CURB } else { 0.0 };
    let half = |f: &crate::export::Flat| (f.width / 2.0, f.depth / 2.0);
    let flats = tile.flats.iter().filter(|f| f.y < 1.0 && on(f.x - half(f).0, f.z - half(f).1, f.x + half(f).0, f.z + half(f).1));
    flats.map(|f| f.y + 0.012).fold(slab, f32::max)
}

/// The light of signs and lit shop windows on the ground: colour, and in alpha how much of it burns all night. The square is that of
/// `citymesh::bake`.
pub fn bake_signs(city: &City, size: usize) -> Vec<u8> {
    let scale = size as f32 / BAKE;
    // Colour, and the share that never goes out.
    let mut sum = vec![Vec4::ZERO; size * size];
    let mut shine = |at: Vec3, out: Vec3, half: f32, reach: f32, colour: Vec3, always: f32| {
        let along = Vec2::new(out.z, -out.x);
        let (at, out) = (Vec2::new(at.x, at.z), Vec2::new(out.x, out.z));
        let texel = |v: f32| ((v + BAKE / 2.0) * scale).clamp(0.0, size as f32) as usize;
        let far = reach + half;
        for y in texel(at.y - far)..(texel(at.y + far) + 1).min(size) {
            for x in texel(at.x - far)..(texel(at.x + far) + 1).min(size) {
                let to = (Vec2::new(x as f32, y as f32) + 0.5) / scale - BAKE / 2.0 - at;
                let before = to.dot(out);
                if before < -0.8 {
                    continue;
                }
                let d = Vec2::new((to.dot(along).abs() - half).max(0.0), before - 1.0).length() / reach;
                let light = (1.0 - d * d).max(0.0).powi(2);
                sum[y * size + x] += (colour * light).extend(colour.max_element() * light * always);
            }
        }
    };
    let part = |c: [u8; 3]| Vec3::from(c.map(|v| v as f32 / 255.0));
    for b in boards().iter().filter(|b| signs::is_low(b)) {
        // Of a panel its back shines too; a bright one lights the street like a neon tube.
        let colour = if b.neon { part(b.ink) * 0.85 } else { (part(b.ink) * 0.4 + part(b.back) * 0.6) * 0.34 };
        let always = (b.group == 0) as u8 as f32;
        shine(b.at, oc_sky::mesh::facing(b.yaw), (b.size.x / 2.0 - 0.5).max(0.0), if b.neon { 8.5 } else { 6.0 }, colour, always);
    }
    for tile in &city.tiles {
        for b in tile.boxes.iter().filter(|b| is_pane(b.colour) && b.centre[1] < 3.0 && b.size[1] > 1.2 && b.pitch == 0.0) {
            let half = b.size[0].max(b.size[2]) / 2.0;
            let colour = match box_paint(b, tile).0.code {
                _ if half < 0.7 => continue,
                LIT_WARM => Vec3::new(1.0, 0.78, 0.42) * 0.30,
                LIT_COOL => Vec3::new(0.66, 0.84, 0.92) * 0.26,
                CURTAIN => Vec3::new(0.80, 0.86, 0.86) * 0.18,
                _ => continue,
            };
            let turn = if b.size[0] >= b.size[2] { b.yaw } else { b.yaw + FRAC_PI_2 };
            // The room behind it is as bright as the pavement before it.
            for turn in [turn, turn + PI] {
                shine(b.centre.into(), oc_sky::mesh::facing(turn), half * 0.8, 4.5, colour, 0.0);
            }
        }
    }
    let mut out = Vec::with_capacity(size * size * 4);
    for v in sum {
        let brightest = v.truncate().max_element();
        // Where much comes together it stays a colour and does not turn white.
        let fit = 1.0 / brightest.max(1.0);
        let always = if brightest > 0.0 { (v.w / brightest).min(1.0) } else { 0.0 };
        out.extend((v.truncate() * fit).extend(always).to_array().map(|v| (v * 255.0 + 0.5) as u8));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::export::{Bounds, Facade, Flat, Lamp, Rect, Tree};

    fn boxed(centre: [f32; 3], size: [f32; 3], colour: u32, facade: i32) -> BoxRow {
        BoxRow { centre, size, yaw: 0.0, pitch: 0.0, colour, flags: 1, facade }
    }

    /// A house of 20 x 20 m with a blank wall to +z, a glass front to -z, a flat roof at 7 m, and a street beside it.
    fn tile() -> Tile {
        let wall = 0xc8b69a;
        Tile {
            key: "t".into(),
            bounds: Bounds { min_x: 0.0, min_z: 0.0, max_x: 60.0, max_z: 60.0 },
            roads: vec![Rect { x0: 0.0, z0: 40.0, x1: 60.0, z1: 52.0, kind: 0 }],
            slabs: vec![Rect { x0: 0.0, z0: 0.0, x1: 60.0, z1: 40.0, kind: 0 }],
            flats: vec![Flat { x: 50.0, y: 0.17, z: 10.0, width: 16.0, depth: 16.0, colour: 0x5d6063, kind: 2 }],
            boxes: vec![
                boxed([20.0, 3.35, 29.85], [20.0, 6.4, 0.3], wall, 0),
                boxed([20.0, 1.6, 10.1], [8.0, 2.6, 0.1], 0x4a6f7c, -1),
                boxed([20.0, 6.8, 20.0], [20.0, 0.4, 20.0], FLAT_ROOF, 0),
            ],
            trees: vec![Tree { x: 5.0, z: 5.0, scale: 2.4, yaw: 0.0, species: 0, crown: 0x4f7a3a }],
            facades: vec![Facade { layer: "stucco".into(), roof: None }],
            sites: 0,
            props: Vec::new(),
            lamps: vec![Lamp { x: 2.0, z: 38.0, bulb: [2.0, 5.34, 39.0] }],
            signal_poles: Vec::new(),
        }
    }

    #[test]
    fn the_blank_wall_is_found_with_its_outside() {
        let tile = tile();
        let plan = Plan::new(&tile, None);
        let walls = plan.walls();
        assert_eq!(walls.len(), 1);
        let w = &walls[0];
        assert!(w.out.distance(Vec3::Z) < 1e-6 && w.along.distance(Vec3::X) < 1e-6, "{} {}", w.out, w.along);
        assert!(w.foot.distance(Vec3::new(20.0, 0.15, 30.0)) < 1e-4, "{}", w.foot);
        assert!(plan.taken(w, 0.9).iter().all(|t| t[2] > 5.0 || t[3] < 0.2), "nothing but the roof's edge is before it");
    }

    #[test]
    fn a_tile_is_dressed_the_same_way_each_time_and_within_its_cap() {
        let tile = tile();
        let run = || {
            let mut parts = Parts::default();
            let solids = dress(&tile, Some(&mut parts));
            let triangles = parts.values().flatten().map(|b| b.triangles()).sum::<usize>();
            (solids.iter().map(|s| s.centre).collect::<Vec<_>>(), triangles, parts.len())
        };
        let first = run();
        assert_eq!(first, run());
        assert!(first.1 > 20 && first.1 <= 2 * FACES * first.2 + 90 * first.0.len(), "{} triangles in {} chunks", first.1, first.2);
        assert_eq!(first.0, dress(&tile, None).iter().map(|s| s.centre).collect::<Vec<_>>(), "the solids do not need the meshes");
    }

    #[test]
    fn what_stands_on_the_roof_stays_on_it_and_awnings_hang_high() {
        let solids = dress(&tile(), None);
        assert!(!solids.is_empty());
        for s in &solids {
            if s.bottom() > 6.0 {
                let off = (s.centre - Vec3::new(20.0, 0.0, 20.0)).abs();
                assert!((s.bottom() - 7.0).abs() < 0.01 && off.x.max(off.z) + s.half.x.min(s.half.z) < 10.0, "{s:?}");
            } else {
                assert!(s.bottom() > 2.3 && s.centre.z < 10.1, "an awning in the way: {s:?}");
            }
        }
    }

    #[test]
    fn lit_windows_light_the_pavement_before_them() {
        // Seen from the ground this pane has no lamp behind it or has one, by its place; move it until it has.
        let (mut tile, size) = (tile(), 512);
        let lit = (0..60).any(|i| {
            tile.boxes[1] = boxed([20.0 + i as f32 * 0.25, 1.6, 10.1], [3.0, 2.6, 0.1], 0x4a6f7c, -1);
            matches!(box_paint(&tile.boxes[1], &tile).0.code, LIT_WARM | LIT_COOL)
        });
        assert!(lit);
        let x = tile.boxes[1].centre[0];
        let city = City { tiles: vec![tile], parking: Vec::new(), spawn: [0.0; 3], spawn_yaw: 0.0 };
        let light = bake_signs(&city, size);
        assert_eq!(light.len(), size * size * 4);
        let at = |x: f32, z: f32| {
            let t = |v: f32| ((v + BAKE / 2.0) * size as f32 / BAKE) as usize;
            let i = (t(z) * size + t(x)) * 4;
            light[i..i + 3].iter().map(|v| *v as u32).sum::<u32>()
        };
        assert!(at(x, 8.5) > 60 && at(x, 8.5) > 3 * at(x, -14.0), "{} {}", at(x, 8.5), at(x, -14.0));
    }
}
