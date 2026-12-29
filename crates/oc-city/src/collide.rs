//! Collision against the static city: turned boxes in a uniform grid, plus the flat raised pavements.

use crate::{
    export::{CURB, City, SOLID, Tree},
    outland,
};
use glam::{IVec2, Mat3, Quat, Vec2, Vec3};
use std::{collections::HashMap, sync::Arc};

pub const CELL: f32 = 8.0;
const ORIGIN: Vec2 = Vec2::new(-640.0, -1024.0);
/// Wide enough for the land across the bay.
const NX: usize = 430;
const NZ: usize = 244;

/// Slopes up to this steep can be walked and driven on.
const WALKABLE: f32 = 0.70;

/// The world's hard limits: the city ends here, and east of the quay is the bay.
pub const EDGE: f32 = 657.0;
pub const QUAY: f32 = 611.0;
/// The park lake (centre, radii).
pub const LAKE: (Vec2, Vec2) = (Vec2::new(-190.0, 600.0), Vec2::new(126.0, 31.0));

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Stops everything.
    Solid,
    /// Only a floor (pavement slabs and pitched ramps and roofs).
    Floor,
    /// Only stops the camera.
    Camera,
}

#[derive(Clone, Copy, Debug)]
pub struct Obb {
    pub centre: Vec3,
    pub half: Vec3,
    /// Columns: right, up, forward.
    pub axes: Mat3,
    pub kind: Kind,
    /// A door that opens for whoever comes: it stops what comes at it shut, but a way may lead through it.
    pub gives: bool,
    min: Vec3,
    max: Vec3,
}

impl Obb {
    pub fn new(centre: Vec3, size: Vec3, yaw: f32, pitch: f32, kind: Kind) -> Self {
        let axes = Mat3::from_quat(Quat::from_rotation_y(yaw) * Quat::from_rotation_x(pitch));
        let half = size * 0.5;
        let extent = axes.x_axis.abs() * half.x + axes.y_axis.abs() * half.y + axes.z_axis.abs() * half.z;
        Obb { centre, half, axes, kind, gives: false, min: centre - extent, max: centre + extent }
    }

    pub fn bottom(&self) -> f32 {
        self.min.y
    }
    pub fn top(&self) -> f32 {
        self.max.y
    }

    /// The height of the box's top face at a point, if the point is over it (`margin` widens the face).
    fn top_at(&self, p: Vec2, margin: f32) -> Option<f32> {
        if p.x < self.min.x - margin || p.x > self.max.x + margin || p.y < self.min.z - margin || p.y > self.max.z + margin {
            return None;
        }
        let up = self.axes.y_axis;
        if up.y < 0.5 {
            return None;
        }
        // The top face's plane, then a containment test in the face's own axes.
        let on = self.centre + up * self.half.y;
        let y = on.y - ((p.x - on.x) * up.x + (p.y - on.z) * up.z) / up.y;
        let d = Vec3::new(p.x, y, p.y) - on;
        (d.dot(self.axes.x_axis).abs() <= self.half.x + margin && d.dot(self.axes.z_axis).abs() <= self.half.z + margin).then_some(y)
    }

    /// The footprint's axes in the ground plane (for unpitched boxes).
    fn plan(&self) -> (Vec2, Vec2, Vec2) {
        let x = self.axes.x_axis;
        let z = self.axes.z_axis;
        (Vec2::new(self.centre.x, self.centre.z), Vec2::new(x.x, x.z), Vec2::new(z.x, z.z))
    }

    /// Its least and greatest corner from above.
    pub fn outline(&self) -> (Vec2, Vec2) {
        (Vec2::new(self.min.x, self.min.z), Vec2::new(self.max.x, self.max.z))
    }

    /// Whether [`World::slide`] would push a round thing at `p` out of it.
    pub fn touches(&self, p: Vec2, radius: f32) -> bool {
        let (c, ax, az) = self.plan();
        let d = p - c;
        let local = Vec2::new(d.dot(ax), d.dot(az));
        let half = Vec2::new(self.half.x, self.half.z);
        let gap = local - local.clamp(-half, half);
        let far = gap.length_squared();
        // The root is only for the last millimetre.
        far < radius * radius && (far < (radius - 1e-3).max(0.0).powi(2) || radius - far.sqrt() > 1e-4)
    }

    /// Distance along a ray to the box grown by `grow`. A ray that starts inside does not hit.
    fn cast(&self, origin: Vec3, dir: Vec3, max: f32, grow: f32) -> Option<f32> {
        let d = self.centre - origin;
        let (mut near, mut far) = (0.0f32, max);
        let mut outside = false;
        for (axis, half) in [(self.axes.x_axis, self.half.x), (self.axes.y_axis, self.half.y), (self.axes.z_axis, self.half.z)] {
            let (e, f, h) = (axis.dot(d), axis.dot(dir), half + grow);
            if f.abs() < 1e-7 {
                if e.abs() > h {
                    return None;
                }
                continue;
            }
            let (mut a, mut b) = ((e - h) / f, (e + h) / f);
            if a > b {
                std::mem::swap(&mut a, &mut b);
            }
            if a > near {
                near = a;
                outside = true;
            }
            far = far.min(b);
            if near > far {
                return None;
            }
        }
        outside.then_some(near)
    }
}

/// How far a moving rectangle overlaps an obstacle: the push out of it, and where they touch.
#[derive(Clone, Copy, Debug)]
pub struct Contact {
    /// Unit vector out of the obstacle.
    pub normal: Vec2,
    pub depth: f32,
    pub point: Vec2,
}

/// The ground beyond the streets. The water crate knows it; the game puts it into its [`World`].
#[derive(Clone, Copy)]
pub struct Shore {
    /// The bare ground at a place: 0 on land, deeper on the beach and under water.
    pub bed: fn(Vec2) -> f32,
    /// Keeps something on wheels, this far round, on the map and out of the water.
    pub wheels: fn(Vec2, f32) -> Vec2,
}

/// Where on the map there are loose boxes at all, in squares of 16 m, a bit for each and four words for a row: nearly every question
/// is asked where there is none, and then nobody goes through them all. What lies outside the map counts for its rim.
#[derive(Clone, Default)]
struct Loose(Vec<[u64; 4]>);
impl Loose {
    /// The rows that a rectangle touches, and its bits in each of them.
    fn span(min: Vec2, max: Vec2) -> (std::ops::RangeInclusive<usize>, [u64; 4]) {
        // The land across the bay is in it, and not the last of the country in the west.
        let square = |v: f32, least: f32| ((v - least) / 16.0).clamp(0.0, 255.0) as usize;
        let (from, to) = (square(min.x, -1280.0), square(max.x, -1280.0));
        let mut bits = [0; 4];
        for (n, word) in bits.iter_mut().enumerate().take(to / 64 + 1).skip(from / 64) {
            *word = u64::MAX << from.saturating_sub(n * 64) & u64::MAX >> (63 - (to - n * 64).min(63));
        }
        (square(min.y, -2048.0)..=square(max.y, -2048.0), bits)
    }
    fn mark(&mut self, b: &Obb) {
        let (rows, bits) = Loose::span(Vec2::new(b.min.x, b.min.z), Vec2::new(b.max.x, b.max.z));
        self.0.resize(256, [0; 4]);
        self.0[rows].iter_mut().for_each(|row| row.iter_mut().zip(bits).for_each(|(word, bits)| *word |= bits));
    }
    fn any(&self, min: Vec2, max: Vec2) -> bool {
        if self.0.is_empty() {
            return false;
        }
        let (rows, bits) = Loose::span(min, max);
        // A rectangle that is none, turned round or not a number, holds nothing.
        self.0.get(rows).is_some_and(|rows| rows.iter().any(|row| row.iter().zip(bits).any(|(word, bits)| word & bits != 0)))
    }
    fn of(boxes: &[(u64, Obb)]) -> Loose {
        let mut all = Loose::default();
        boxes.iter().for_each(|(_, b)| all.mark(b));
        all
    }
}

/// The boxes that stay, and which of them lie in each cell.
#[derive(Default)]
struct Fixed {
    boxes: Vec<Obb>,
    starts: Vec<u32>,
    items: Vec<u32>,
}

/// The crowns of the trees by cell: the middle, how far out the leaves reach, and how high.
type Crowns = HashMap<IVec2, Vec<(Vec2, f32, f32)>>;
const CROWN_CELL: f32 = 16.0;
/// No crown reaches farther out.
const CROWN_REACH: f32 = 4.0;

fn crowns<'a>(trees: impl Iterator<Item = &'a Tree>) -> Crowns {
    let mut cells = Crowns::new();
    for t in trees {
        // The sizes the trees are drawn with: a round crown, or a slim cone.
        let (at, high) = (Vec2::new(t.x, t.z), 4.5 * t.scale);
        let wide = (high * if t.species == 1 { 0.17 } else { 0.35 }).min(CROWN_REACH);
        cells.entry((at / CROWN_CELL).floor().as_ivec2()).or_default().push((at, wide, high + 0.1));
    }
    cells
}

/// Ground behind a hedge or a wall with one way in for those who are called there, such as the zoo.
#[derive(Clone, Copy)]
pub struct Yard {
    /// Where a car stops for this place; `None` when that is not in there.
    pub stop: fn(Vec2) -> Option<Vec2>,
    /// The next place on foot from the first to the second: the second itself when nothing is between.
    pub next: fn(Vec2, Vec2) -> Vec2,
}

/// Cheap to clone.
#[derive(Clone, Default)]
pub struct World {
    pub yards: Vec<Yard>,
    /// Without it everything is flat, and [`stay_in_world`] keeps all from the water.
    pub shore: Option<Shore>,
    /// So many squares of a search for a way are looked at in one step, for a slow machine. None: all of them at once.
    pub patience: Option<u32>,
    /// All that stays. Some 13 MB, so every copy of the world shares it, and it is never written to.
    fixed: Arc<Fixed>,
    /// Only pilots care for them: on the street one walks, drives and shoots under the leaves.
    crowns: Arc<Crowns>,
    /// A bit for each box of `fixed` that is gone for now; empty as long as none ever was.
    gone: Vec<u64>,
    /// The few boxes that came later, by their owner's key.
    extra: Vec<(u64, Obb)>,
    /// Where `extra` has any.
    loose: Loose,
}

fn cell(v: f32, origin: f32, n: usize) -> usize {
    // To a whole number downwards, as below 0 all is 0.
    (((v - origin) / CELL).max(0.0) as usize).min(n - 1)
}

/// Whether a middle is in a rectangle on the ground, edges included.
fn inside_ground(ground: [f32; 4], p: Vec3) -> bool {
    (ground[0]..=ground[2]).contains(&p.x) && (ground[1]..=ground[3]).contains(&p.z)
}

/// The cells a box touches.
fn cells(b: &Obb) -> impl Iterator<Item = usize> {
    let (x0, x1) = (cell(b.min.x, ORIGIN.x, NX), cell(b.max.x, ORIGIN.x, NX));
    let (z0, z1) = (cell(b.min.z, ORIGIN.y, NZ), cell(b.max.z, ORIGIN.y, NZ));
    (z0..=z1).flat_map(move |z| (x0..=x1).map(move |x| z * NX + x))
}

impl World {
    pub fn from_boxes(boxes: Vec<Obb>) -> World {
        // Two passes: count each cell's boxes, then fill one flat list.
        let mut starts = vec![0u32; NX * NZ + 1];
        for b in &boxes {
            for c in cells(b) {
                starts[c + 1] += 1;
            }
        }
        for i in 1..starts.len() {
            starts[i] += starts[i - 1];
        }
        let mut next = starts.clone();
        let mut items = vec![0u32; *starts.last().unwrap() as usize];
        for (i, b) in boxes.iter().enumerate() {
            for c in cells(b) {
                items[next[c] as usize] = i as u32;
                next[c] += 1;
            }
        }
        World { fixed: Arc::new(Fixed { boxes, starts, items }), ..Default::default() }
    }

    /// Adds many boxes that stay, such as the posts of signs. It moves the lists of all cells, so do it once.
    pub fn add(&mut self, more: impl IntoIterator<Item = Obb>) {
        let shared = std::mem::take(&mut self.fixed);
        let mut fixed =
            Arc::try_unwrap(shared).unwrap_or_else(|s| Fixed { boxes: s.boxes.clone(), starts: s.starts.clone(), items: s.items.clone() });
        let Fixed { boxes, starts, items } = &mut fixed;
        let old = boxes.len();
        boxes.extend(more);
        starts.resize(NX * NZ + 1, 0);
        let mut new: Vec<(u32, u32)> = (old..boxes.len()).flat_map(|i| cells(&boxes[i]).map(move |c| (c as u32, i as u32))).collect();
        new.sort_unstable();
        let (mut from, mut to) = (items.len(), items.len() + new.len());
        items.resize(to, 0);
        // From the last cell to the first, so that nothing is written over before it has moved. The new ones come last in their
        // cell, as they do in `from_boxes`.
        let mut above = NX * NZ;
        while let Some(&(c, _)) = new.last() {
            let c = c as usize;
            // The cells above this one move as they are.
            let start = starts[c + 1] as usize;
            items.copy_within(start..from, start + new.len());
            starts[c + 1..=above].iter_mut().for_each(|s| *s += new.len() as u32);
            (from, to, above) = (start, start + new.len(), c);
            while let Some((_, i)) = new.pop_if(|n| n.0 as usize == c) {
                to -= 1;
                items[to] = i;
            }
        }
        self.fixed = Arc::new(fixed);
    }

    pub fn from_city(city: &City) -> World {
        let mut boxes = Vec::with_capacity(140_000);
        for tile in &city.tiles {
            for s in &tile.slabs {
                let (cx, cz) = ((s.x0 + s.x1) / 2.0, (s.z0 + s.z1) / 2.0);
                boxes.push(Obb::new(Vec3::new(cx, CURB / 2.0, cz), Vec3::new(s.x1 - s.x0, CURB, s.z1 - s.z0), 0.0, 0.0, Kind::Floor));
            }
            for b in tile.boxes.iter().filter(|b| b.flags & SOLID != 0) {
                let size = Vec3::from(b.size);
                // The bus shelters' thin roofs hang where a chase camera flies.
                let shelter = (size.y - 0.08).abs() < 0.005 && (size.x - 1.91).abs() < 0.02 && (size.z - 4.44).abs() < 0.02;
                let kind = if b.pitch != 0.0 && b.pitch.abs() < WALKABLE {
                    Kind::Floor
                } else if shelter {
                    Kind::Camera
                } else {
                    Kind::Solid
                };
                boxes.push(Obb::new(Vec3::from(b.centre), size, b.yaw, b.pitch, kind));
            }
            let mut post = |x: f32, y: f32, z: f32, w: f32, h: f32, d: f32, yaw: f32| {
                boxes.push(Obb::new(Vec3::new(x, y + h / 2.0, z), Vec3::new(w, h, d), yaw, 0.0, Kind::Solid));
            };
            for lamp in &tile.lamps {
                post(lamp.x, 0.0, lamp.z, 0.2, 5.2, 0.2, 0.0);
            }
            for pole in &tile.signal_poles {
                post(pole.x, 0.0, pole.z, 0.24, 3.6, 0.24, 0.0);
            }
            for tree in &tile.trees {
                post(tree.x, 0.0, tree.z, 0.34, 3.0, 0.34, tree.yaw);
            }
            for p in &tile.props {
                match p.kind.as_str() {
                    "hydrant" => post(p.x, p.y, p.z, 0.4, 0.8, 0.4, p.yaw),
                    "bin" => post(p.x, p.y, p.z, 0.54, 0.95, 0.54, p.yaw),
                    "bench" => post(p.x, p.y, p.z, 1.8, 0.85, 0.6, p.yaw),
                    _ => {}
                }
            }
        }
        let crowns = Arc::new(crowns(city.tiles.iter().flat_map(|t| &t.trees)));
        World { crowns, ..World::from_boxes(boxes) }
    }

    /// The top of the highest tree whose leaves are within `margin` of a place, for whoever flies; -infinity without one.
    pub fn treetop(&self, p: Vec2, margin: f32) -> f32 {
        let cell = |q: Vec2| (q / CROWN_CELL).floor().as_ivec2();
        let (from, to) = (cell(p - margin - CROWN_REACH), cell(p + margin + CROWN_REACH));
        let cells = (from.y..=to.y).flat_map(|z| (from.x..=to.x).map(move |x| IVec2::new(x, z)));
        let near = cells.filter_map(|c| self.crowns.get(&c)).flatten().filter(|(at, wide, _)| at.distance(p) < wide + margin);
        near.map(|c| c.2).fold(f32::NEG_INFINITY, f32::max)
    }

    pub fn len(&self) -> usize {
        self.fixed.boxes.len()
    }
    pub fn is_empty(&self) -> bool {
        self.fixed.boxes.is_empty()
    }

    /// A box that stays, unless it is gone for now.
    fn there(&self, i: u32) -> Option<&Obb> {
        if self.is_gone(i) { None } else { Some(&self.fixed.boxes[i as usize]) }
    }
    fn is_gone(&self, i: u32) -> bool {
        self.gone.get(i as usize / 64).is_some_and(|w| (w >> (i % 64)) & 1 != 0)
    }

    /// The numbers of the boxes in a cell.
    fn held(&self, x: usize, z: usize) -> &[u32] {
        let (starts, c) = (&self.fixed.starts, z * NX + x);
        &self.fixed.items[starts[c] as usize..starts[c + 1] as usize]
    }

    /// Takes the city's own post (lamp, sign, bin, bench, hydrant or tree) at a place away. Says whether there was one.
    pub fn hide(&mut self, at: Vec2) -> bool {
        let post = |b: &Obb| {
            b.kind == Kind::Solid
                && b.half.x.max(b.half.z) < 1.2
                && Vec2::new(b.centre.x, b.centre.z).distance(at) < 0.3
                && b.min.y > -100.0
        };
        if self.is_empty() {
            return false;
        }
        let here = self.held(cell(at.x, ORIGIN.x, NX), cell(at.y, ORIGIN.y, NZ));
        let found: Vec<u32> = here.iter().copied().filter(|&i| self.there(i).is_some_and(post)).collect();
        if !found.is_empty() {
            self.gone.resize(self.len().div_ceil(64), 0);
        }
        for &i in &found {
            self.gone[i as usize / 64] |= 1 << (i % 64);
        }
        !found.is_empty()
    }

    /// Puts back what [`World::hide`] took.
    pub fn show(&mut self, at: Vec2) {
        for (n, word) in self.gone.iter_mut().enumerate().filter(|(_, w)| **w != 0) {
            for bit in 0..64 {
                if (*word >> bit) & 1 != 0 {
                    let was = &self.fixed.boxes[n * 64 + bit];
                    if Vec2::new(was.centre.x, was.centre.z).distance(at) < 0.3 {
                        *word &= !(1 << bit);
                    }
                }
            }
        }
    }

    /// Takes out of the world the city's own boxes whose middle is in `ground` (`[min x, min z, max x, max z]`), except the pavement,
    /// which stays as [`crate::clear`] leaves it. Says which it took, for [`World::unlift`]. Nothing is rebuilt.
    pub fn lift(&mut self, ground: [f32; 4]) -> Vec<u32> {
        if self.is_empty() {
            return Vec::new();
        }
        let cells = |lo: f32, hi: f32, origin: f32, n: usize| cell(lo, origin, n)..=cell(hi, origin, n);
        let mut taken: Vec<u32> = Vec::new();
        for z in cells(ground[1], ground[3], ORIGIN.y, NZ) {
            for x in cells(ground[0], ground[2], ORIGIN.x, NX) {
                for &i in self.held(x, z) {
                    let b = &self.fixed.boxes[i as usize];
                    // Pavement is the only floor that is not turned: the pitched roofs and ramps are turned, whatever their size.
                    let pavement = b.kind == Kind::Floor && b.axes == Mat3::IDENTITY;
                    if !pavement && !self.is_gone(i) && inside_ground(ground, b.centre) {
                        taken.push(i);
                    }
                }
            }
        }
        taken.sort_unstable();
        taken.dedup();
        if !taken.is_empty() {
            self.gone.resize(self.len().div_ceil(64), 0);
        }
        for &i in &taken {
            self.gone[i as usize / 64] |= 1 << (i % 64);
        }
        taken
    }

    /// Puts back what [`World::lift`] took out.
    pub fn unlift(&mut self, taken: &[u32]) {
        for &i in taken {
            if let Some(word) = self.gone.get_mut(i as usize / 64) {
                *word &= !(1 << (i % 64));
            }
        }
    }

    /// Adds a box, or moves the one with this key. Meant for tens of them, not thousands.
    pub fn put(&mut self, key: u64, solid: Obb) {
        self.remove(key);
        self.loose.mark(&solid);
        self.extra.push((key, solid));
    }

    /// The boxes that came later: loose parts, wrecks and barriers, and whatever else `put` added.
    pub fn extras(&self) -> &[(u64, Obb)] {
        &self.extra
    }

    pub fn remove(&mut self, key: u64) {
        let before = self.extra.len();
        self.extra.retain(|(k, _)| *k != key);
        if self.extra.len() < before {
            self.loose = Loose::of(&self.extra);
        }
    }
    /// For a copy of the world of one's own: without the boxes that came later and are farther than this from a place.
    pub fn forget_beyond(&mut self, at: Vec2, far: f32) {
        self.extra.retain(|(_, b)| Vec2::new(b.centre.x, b.centre.z).distance(at) < far + b.half.max_element());
        self.loose = Loose::of(&self.extra);
    }

    /// Visits every box whose outline touches a rectangle, give or take a millimetre; a box in several cells is visited once.
    fn near(&self, min: Vec2, max: Vec2, mut visit: impl FnMut(&Obb)) {
        let (least, most) = (min - 1e-3, max + 1e-3);
        let beside = |b: &Obb| b.min.x > most.x || b.max.x < least.x || b.min.z > most.y || b.max.z < least.y;
        let extra = if self.loose.any(min, max) { &self.extra[..] } else { &[] };
        for (_, b) in extra {
            if b.min.x <= max.x && b.max.x >= min.x && b.min.z <= max.y && b.max.z >= min.y {
                visit(b);
            }
        }
        if self.is_empty() {
            return;
        }
        let (x0, x1) = (cell(min.x, ORIGIN.x, NX), cell(max.x, ORIGIN.x, NX));
        let (z0, z1) = (cell(min.y, ORIGIN.y, NZ), cell(max.y, ORIGIN.y, NZ));
        let one = (x0, z0) == (x1, z1);
        for z in z0..=z1 {
            for x in x0..=x1 {
                for &i in self.held(x, z) {
                    let b = &self.fixed.boxes[i as usize];
                    if beside(b) || self.is_gone(i) {
                        continue;
                    }
                    // Only the first shared cell reports the box.
                    if one || x == cell(b.min.x, ORIGIN.x, NX).max(x0) && z == cell(b.min.z, ORIGIN.y, NZ).max(z0) {
                        visit(b);
                    }
                }
            }
        }
    }

    /// Visits every solid box that touches a rectangle between two heights.
    pub fn solids_between(&self, min: Vec2, max: Vec2, low: f32, high: f32, mut visit: impl FnMut(&Obb)) {
        self.near(min, max, |b| {
            if b.kind == Kind::Solid && b.max.y > low && b.min.y < high {
                visit(b);
            }
        });
    }

    /// The bare ground, without anything on it.
    fn bed(&self, p: Vec2) -> f32 {
        self.shore.map_or(0.0, |s| (s.bed)(p))
    }

    /// Where something on wheels may be, nearest to `p`.
    pub fn keep_wheels(&self, p: Vec2, radius: f32) -> Vec2 {
        self.shore.map_or(stay_in_world as fn(Vec2, f32) -> Vec2, |s| s.wheels)(p, radius)
    }

    /// Whether somebody on foot gets there: dry land, the shallow wetland, and the beach down into knee-deep water; no island, but the
    /// coast across the bay.
    pub fn walks(&self, p: Vec2, radius: f32) -> bool {
        const KNEE_DEEP: f32 = -2.5;
        if outland::marsh(p) || outland::COAST.near(p) {
            return self.shore.is_none_or(|s| (s.bed)(p) > KNEE_DEEP - 0.1);
        }
        stay_in_world(p, radius).distance_squared(p) < 1e-4
            || p.x > QUAY && outland::isle(p) < KNEE_DEEP && self.shore.is_some_and(|s| (KNEE_DEEP..-1e-3).contains(&(s.bed)(p)))
    }

    /// Where a car stops for somebody at a place no street leads to.
    pub fn car_stop(&self, p: Vec2) -> Option<Vec2> {
        self.yards.iter().find_map(|y| (y.stop)(p))
    }
    /// Where to walk first on the way to a place.
    pub fn way_on(&self, from: Vec2, to: Vec2) -> Vec2 {
        self.yards.iter().fold(to, |to, y| (y.next)(from, to))
    }

    /// Where on foot one gets nearest to somebody in the water: straight to the shore from them.
    pub fn ashore(&self, p: Vec2) -> Vec2 {
        if self.walks(p, 0.5) {
            return p;
        }
        if outland::marsh(p) || outland::COAST.near(p) {
            return outland::shallow(p).unwrap_or(p);
        }
        // No beach reaches out farther than this.
        let out = p.x.min(QUAY + 52.0);
        let beach = (0..18).map(|i| Vec2::new(out - 3.0 * i as f32, p.y)).take_while(|q| q.x > QUAY).find(|q| self.walks(*q, 0.5));
        beach.unwrap_or_else(|| stay_in_world(p, 2.0))
    }

    /// The highest floor at or below `reach`. Streets and open ground are 0; the beach and the bottom of the water lie lower.
    pub fn ground(&self, p: Vec2, reach: f32, margin: f32) -> f32 {
        let mut best = self.bed(p);
        self.near(p - margin, p + margin, |b| {
            if b.kind != Kind::Camera
                && b.max.y > best
                && let Some(y) = b.top_at(p, margin)
                && y <= reach
            {
                best = best.max(y);
            }
        });
        best
    }

    /// The lowest ceiling above `from` at a point.
    pub fn ceiling(&self, p: Vec2, from: f32) -> f32 {
        let mut best = f32::INFINITY;
        self.near(p, p, |b| {
            if b.kind == Kind::Solid && b.min.y >= from && b.min.y < best && b.top_at(p, 0.0).is_some() {
                best = b.min.y;
            }
        });
        best
    }

    /// Pushes an upright cylinder out of every solid between `low` and `high`. Returns the new position and the last push.
    pub fn slide(&self, p: Vec2, radius: f32, low: f32, high: f32) -> (Vec2, Option<Vec2>) {
        self.slide_past(p, radius, low, high, |_| false)
    }

    /// The same without the boxes that `past` picks: an animal does not bump into its own back.
    pub fn slide_past(&self, mut p: Vec2, radius: f32, low: f32, high: f32, past: impl Fn(&Obb) -> bool) -> (Vec2, Option<Vec2>) {
        let mut hit = None;
        for _ in 0..4 {
            let mut worst: Option<(f32, Vec2)> = None;
            self.near(p - radius, p + radius, |b| {
                if b.kind != Kind::Solid || b.max.y <= low || b.min.y >= high || past(b) {
                    return;
                }
                let (c, ax, az) = b.plan();
                let d = p - c;
                let local = Vec2::new(d.dot(ax), d.dot(az));
                let half = Vec2::new(b.half.x, b.half.z);
                let q = local.clamp(-half, half);
                let gap = local - q;
                let distance = gap.length();
                let (depth, normal) = if distance > 1e-5 {
                    (radius - distance, gap / distance)
                } else {
                    // The centre is inside: leave by the nearest side.
                    let out = half - local.abs();
                    if out.x < out.y {
                        (radius + out.x, Vec2::new(local.x.signum(), 0.0))
                    } else {
                        (radius + out.y, Vec2::new(0.0, local.y.signum()))
                    }
                };
                if depth > 1e-4 && worst.is_none_or(|(w, _)| depth > w) {
                    worst = Some((depth, ax * normal.x + az * normal.y));
                }
            });
            let Some((depth, normal)) = worst else { break };
            p += normal * (depth + 1e-4);
            hit = Some(normal);
        }
        (p, hit)
    }

    /// The deepest contact of a turned rectangle (`forward` is its long axis) with the solids between `low` and `high`.
    pub fn rect_contact(&self, centre: Vec2, forward: Vec2, half: Vec2, low: f32, high: f32) -> Option<Contact> {
        let side = Vec2::new(forward.y, -forward.x);
        let reach = side.abs() * half.x + forward.abs() * half.y;
        let mut worst: Option<Contact> = None;
        self.near(centre - reach, centre + reach, |b| {
            if b.kind != Kind::Solid || b.max.y <= low || b.min.y >= high {
                return;
            }
            let (c, ax, az) = b.plan();
            if let Some(contact) = rects((centre, side, forward, half), (c, ax, az, Vec2::new(b.half.x, b.half.z)))
                && worst.is_none_or(|w| contact.depth > w.depth)
            {
                worst = Some(contact);
            }
        });
        worst
    }

    /// Where a small sphere first meets a box. Looks only into the cells along its way, the nearest first, and stops at the
    /// first that lies behind what it has met: a sight line across a block crosses some twenty cells of the rectangle's 150.
    fn first_box(&self, origin: Vec3, dir: Vec3, max: f32, radius: f32) -> f32 {
        self.first_box_past(origin, dir, max, radius, |_| false)
    }

    /// The same without the boxes that `past` picks.
    fn first_box_past(&self, origin: Vec3, dir: Vec3, max: f32, radius: f32, past: impl Fn(&Obb) -> bool) -> f32 {
        let end = origin + dir * max;
        let (a, b) = (Vec2::new(origin.x, origin.z), Vec2::new(end.x, end.z));
        // A turned box grown along its own axes reaches at most the root of three times as far along the grid's.
        let wide = radius * 1.75 + 0.01;
        let (low, high) = (a.min(b) - wide, a.max(b) + wide);
        let mut best = max;
        let extra = if self.loose.any(low, high) { &self.extra[..] } else { &[] };
        for (_, b) in extra {
            if b.min.x <= high.x
                && b.max.x >= low.x
                && b.min.z <= high.y
                && b.max.z >= low.y
                && let Some(t) = b.cast(origin, dir, best, radius)
                && !past(b)
            {
                best = best.min(t);
            }
        }
        if self.is_empty() {
            return best;
        }
        // When the ray enters and leaves one strip of cells; the outermost strips go on for ever.
        let cross = |from: f32, way: f32, strip: usize, first: f32, count: usize| {
            if way.abs() < 1e-6 {
                return (0.0, max);
            }
            let low = if strip == 0 { f32::NEG_INFINITY } else { first + strip as f32 * CELL - wide };
            let high = if strip == count - 1 { f32::INFINITY } else { first + (strip + 1) as f32 * CELL + wide };
            let (s, t) = ((low - from) / way, (high - from) / way);
            (s.min(t).max(0.0), s.max(t).min(max))
        };
        let (x0, x1) = (cell(low.x, ORIGIN.x, NX), cell(high.x, ORIGIN.x, NX));
        let (z0, z1) = (cell(low.y, ORIGIN.y, NZ), cell(high.y, ORIGIN.y, NZ));
        for n in 0..=z1 - z0 {
            let z = if dir.z < 0.0 { z1 - n } else { z0 + n };
            let (enter, leave) = cross(origin.z, dir.z, z, ORIGIN.y, NZ);
            if enter > best {
                break;
            }
            let (from, to) = (origin.x + dir.x * enter, origin.x + dir.x * leave.min(best));
            let left = cell(from.min(to) - wide, ORIGIN.x, NX).max(x0);
            let right = cell(from.max(to) + wide, ORIGIN.x, NX).min(x1);
            for n in 0..(right + 1).saturating_sub(left) {
                let x = if dir.x < 0.0 { right - n } else { left + n };
                if cross(origin.x, dir.x, x, ORIGIN.x, NX).0 > best {
                    break;
                }
                for b in self.held(x, z).iter().filter_map(|&i| self.there(i)) {
                    if let Some(t) = b.cast(origin, dir, best, radius)
                        && !past(b)
                    {
                        best = best.min(t);
                    }
                }
            }
        }
        best
    }

    /// Whether no box is between two places, but for those that `past` picks: what one looks over or through.
    pub fn is_clear(&self, from: Vec3, to: Vec3, past: impl Fn(&Obb) -> bool) -> bool {
        let way = to - from;
        let far = way.length();
        far < 1e-3 || self.first_box_past(from, way / far, far, 0.0, past) >= far
    }

    /// How far somebody could go level along the unit vector `dir`, with every door that opens for them open.
    pub fn passes(&self, origin: Vec3, dir: Vec3, max: f32, radius: f32) -> f32 {
        self.first_box_past(origin, dir, max, radius, |b| b.gives)
    }

    /// Whether an upright cylinder has room between `low` and `high`, with every such door open.
    pub fn has_room(&self, p: Vec2, radius: f32, low: f32, high: f32) -> bool {
        self.slide_past(p, radius, low, high, |b| b.gives).1.is_none()
    }

    /// How far a small sphere can fly from `origin` along the unit vector `dir`.
    pub fn sweep(&self, origin: Vec3, dir: Vec3, max: f32, radius: f32) -> f32 {
        let mut best = self.first_box(origin, dir, max, radius);
        // The bare ground: flat at first, then as deep as it is where the ray came down.
        if dir.y < 0.0 {
            let mut floor = 0.0;
            for _ in 0..8 {
                let t = ((origin.y - radius * 0.6 - floor) / -dir.y).max(0.0);
                let there = origin + dir * t.min(best);
                let bed = self.bed(Vec2::new(there.x, there.z));
                if (bed - floor).abs() < 0.02 {
                    break;
                }
                floor = if bed < floor { bed } else { (bed + floor) / 2.0 };
            }
            best = best.min(((origin.y - radius * 0.6 - floor) / -dir.y).max(0.0));
        }
        best
    }
}

/// A rectangle in the ground plane: centre, unit side axis, unit forward axis, half sizes along them.
pub type Plan = (Vec2, Vec2, Vec2, Vec2);

/// Separating-axis test of two rectangles; the contact pushes `a` out of `b`.
pub fn rects(a: Plan, b: Plan) -> Option<Contact> {
    let between = a.0 - b.0;
    let spread = |r: &Plan, n: Vec2| r.1.dot(n).abs() * r.3.x + r.2.dot(n).abs() * r.3.y;
    let mut best: Option<(f32, Vec2)> = None;
    for axis in [a.1, a.2, b.1, b.2] {
        let gap = between.dot(axis);
        let depth = spread(&a, axis) + spread(&b, axis) - gap.abs();
        if depth <= 0.0 {
            return None;
        }
        if best.is_none_or(|(d, _)| depth < d) {
            best = Some((depth, if gap < 0.0 { -axis } else { axis }));
        }
    }
    let (depth, normal) = best?;
    // The contact point is the mean of the corners of each that lie inside the other.
    let corners = |r: &Plan| [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)].map(|(u, v)| r.0 + r.1 * r.3.x * u + r.2 * r.3.y * v);
    let inside = |r: &Plan, p: Vec2| {
        let d = p - r.0;
        d.dot(r.1).abs() <= r.3.x + 0.02 && d.dot(r.2).abs() <= r.3.y + 0.02
    };
    let mut sum = Vec2::ZERO;
    let mut n = 0.0;
    for p in corners(&a).into_iter().filter(|p| inside(&b, *p)).chain(corners(&b).into_iter().filter(|p| inside(&a, *p))) {
        sum += p;
        n += 1.0;
    }
    let point = if n > 0.0 { sum / n } else { a.0 - normal * spread(&a, normal) };
    Some(Contact { normal, depth, point })
}

/// Whether one of these clouds (middle, radius) is thick enough between two points that nobody sees through.
pub fn clouded(clouds: &[(Vec3, f32)], a: Vec3, b: Vec3) -> bool {
    let way = b - a;
    clouds.iter().any(|(middle, radius)| {
        let t = ((*middle - a).dot(way) / way.length_squared().max(1e-3)).clamp(0.0, 1.0);
        middle.distance(a + way * t) < radius * 0.8
    })
}

/// The land, least and greatest corner. West, north and south of the city it is open country as far as aircraft fly, with the
/// airfield in it: nobody who lands out there may be pulled back.
pub const LAND: (Vec2, Vec2) = (Vec2::new(-1875.0, -1675.0), Vec2::new(EDGE, 1675.0));

/// Keeps a round body inside the outer edge of the land. The bay and the lake are open: who swims or floats uses this.
pub fn stay_on_land(p: Vec2, radius: f32) -> Vec2 {
    p.clamp(LAND.0 + radius, LAND.1 - radius)
}

/// Keeps a round body on dry land: out of the bay and the lake, and inside [`LAND`] or on the coast across the bay.
pub fn stay_in_world(p: Vec2, radius: f32) -> Vec2 {
    let coast = &outland::COAST;
    if coast.near(p) {
        return coast.within(p, coast.brow() + radius);
    }
    let mut p = stay_on_land(p, radius);
    // The bay lies between two headlands. Out of it by the shorter way.
    let (east, along) = (p.x - (QUAY - radius), EDGE + radius - p.y.abs());
    if east > 0.0 && along > 0.0 {
        if east < along {
            p.x -= east;
        } else {
            p.y += along.copysign(p.y);
        }
    }
    let (c, r) = LAKE;
    let r = r + radius;
    let d = (p - c) / r;
    let l = d.length();
    if l < 1.0 {
        p = c + if l > 1e-4 { d / l } else { Vec2::NEG_Y } * r;
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wall() -> World {
        World::from_boxes(vec![
            Obb::new(Vec3::new(5.0, 2.0, 0.0), Vec3::new(1.0, 4.0, 10.0), 0.0, 0.0, Kind::Solid),
            Obb::new(Vec3::new(-20.0, 0.1, 0.0), Vec3::new(6.0, 0.2, 6.0), 0.0, 0.0, Kind::Solid),
            Obb::new(Vec3::new(-40.0, 1.0, 0.0), Vec3::new(4.0, 0.2, 10.0), 0.0, 0.2, Kind::Floor),
            Obb::new(Vec3::new(20.0, 1.0, 20.0), Vec3::new(4.0, 2.0, 1.0), 0.6, 0.0, Kind::Solid),
        ])
    }

    #[test]
    fn boxes_added_later_lie_in_the_same_lists() {
        let post = |n: i32| {
            let at = Vec3::new((n * 37 % 400 - 200) as f32, 1.0, (n * 91 % 300 - 150) as f32);
            Obb::new(at, Vec3::new((n % 50) as f32, 2.0, (n % 7) as f32), n as f32, 0.0, Kind::Solid)
        };
        let boxes: Vec<Obb> = (1..400).map(post).collect();
        let whole = World::from_boxes(boxes.clone());
        for parts in [vec![0, 399], vec![150, 399], vec![398, 399], vec![100, 101, 300, 399]] {
            let mut w = if parts[0] == 0 { World::default() } else { World::from_boxes(boxes[..parts[0]].to_vec()) };
            parts.windows(2).for_each(|p| w.add(boxes[p[0]..p[1]].iter().copied()));
            assert_eq!((&w.fixed.starts, &w.fixed.items, w.len()), (&whole.fixed.starts, &whole.fixed.items, whole.len()));
        }
    }

    #[test]
    fn a_copy_can_forget_loose_things_that_are_far_away() {
        let mut w = wall();
        let block = |x: f32, wide: f32| Obb::new(Vec3::new(x, 0.5, 0.0), Vec3::new(wide, 1.0, 1.0), 0.0, 0.0, Kind::Solid);
        [(1, block(10.0, 1.0)), (2, block(90.0, 1.0)), (3, block(-90.0, 90.0))].into_iter().for_each(|(key, b)| w.put(key, b));
        let all = w.clone();
        w.forget_beyond(Vec2::ZERO, 50.0);
        let keys = |w: &World| w.extras().iter().map(|(key, _)| *key).collect::<Vec<_>>();
        assert_eq!((keys(&w), keys(&all), w.len()), (vec![1, 3], vec![1, 2, 3], all.len()));
    }

    /// The squares only spare the walk through the loose boxes: every question finds the same ones in the same order.
    #[test]
    fn loose_boxes_are_found_wherever_they_lie() {
        let mut seed = 11u64;
        let mut random = move |low: f32, high: f32| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            low + (high - low) * ((seed >> 40) as f32 / (1u64 << 24) as f32)
        };
        let mut w = World::default();
        // Also far outside the map, and some as long as a street.
        for key in 0..160 {
            let long = if key % 9 == 0 { 300.0 } else { 6.0 };
            let size = Vec3::new(random(0.1, long), 1.0, random(0.1, 6.0));
            let centre = Vec3::new(random(-2600.0, 2600.0), 0.5, random(-2600.0, 2600.0));
            w.put(key, Obb::new(centre, size, random(-3.0, 3.0), 0.0, Kind::Solid));
        }
        for round in 0..3 {
            let mut found = 0;
            for i in 0..4000 {
                // Half of them beside a box, half anywhere.
                let by = w.extra[i % w.extra.len()].1.centre;
                let by = if i % 2 == 0 { Vec2::new(by.x, by.z) } else { Vec2::new(random(-2700.0, 2700.0), random(-2700.0, 2700.0)) };
                let min = by + Vec2::new(random(-9.0, 3.0), random(-9.0, 3.0));
                let max = min + Vec2::new(random(0.0, 90.0), random(0.0, 9.0));
                let all = w.extra.iter().map(|e| &e.1);
                let all = all.filter(|b| b.min.x <= max.x && b.max.x >= min.x && b.min.z <= max.y && b.max.z >= min.y);
                let all: Vec<Vec3> = all.map(|b| b.centre).collect();
                let mut near = Vec::new();
                w.near(min, max, |b| near.push(b.centre));
                assert_eq!(near, all, "round {round}: {min} {max}");
                found += near.len();
            }
            assert!(found > 500, "{found}");
            match round {
                // Some move, some go.
                0 => (0..40).for_each(|key| w.put(key, Obb::new(Vec3::new(key as f32 * 9.0, 0.5, 70.0), Vec3::ONE, 0.0, 0.0, Kind::Solid))),
                1 => (20..90).for_each(|key| w.remove(key)),
                _ => w.forget_beyond(Vec2::ZERO, 900.0),
            }
        }
        assert!(!w.loose.any(Vec2::splat(-1990.0), Vec2::splat(-1980.0)), "nothing is left out there");
        assert!(!w.loose.any(Vec2::splat(5.0), Vec2::splat(-500.0)) && !World::default().loose.any(Vec2::ZERO, Vec2::ZERO));
    }

    #[test]
    fn pilots_know_how_high_the_trees_are_and_nobody_else_minds_the_leaves() {
        let tree = |x: f32, species: u8| Tree { x, z: -1.0, scale: 2.0, yaw: 0.0, species, crown: 0 };
        let w = World { crowns: Arc::new(crowns([tree(15.0, 0), tree(60.0, 1)].iter())), ..World::from_boxes(vec![]) };
        let top = |x: f32, margin: f32| w.treetop(Vec2::new(x, -1.0), margin);
        assert!((top(15.0, 0.0) - 9.1).abs() < 0.01 && top(18.0, 0.0) > 9.0, "a round crown");
        assert!(top(18.5, 0.0) < 0.0 && top(20.0, 2.0) > 9.0 && top(26.0, 6.0) < 0.0, "with room beside it");
        assert!(top(61.0, 0.0) > 9.0 && top(62.0, 0.0) < 0.0, "a slim one");
        assert_eq!(w.ground(Vec2::new(15.0, -1.0), 500.0, 2.0), 0.0);
        let mut more = w.clone();
        more.add([Obb::new(Vec3::ZERO, Vec3::ONE, 0.0, 0.0, Kind::Solid)]);
        assert!(more.treetop(Vec2::new(15.0, -1.0), 0.0) > 9.0, "still there when signs are added");
    }

    #[test]
    fn a_cylinder_is_pushed_out_of_a_wall_and_slides_along_it() {
        let (p, hit) = wall().slide(Vec2::new(4.4, 1.0), 0.34, 0.3, 1.7);
        assert!((p.x - 4.16).abs() < 0.01 && (p.y - 1.0).abs() < 1e-4, "{p}");
        assert_eq!(hit, Some(Vec2::NEG_X));
        let (free, none) = wall().slide(Vec2::new(3.0, 1.0), 0.34, 0.3, 1.7);
        assert_eq!((free, none), (Vec2::new(3.0, 1.0), None));
    }

    #[test]
    fn a_turned_box_pushes_along_its_own_normal() {
        let (p, hit) = wall().slide(Vec2::new(20.0, 19.3), 0.34, 0.3, 1.7);
        let n = hit.unwrap();
        assert!((n - Vec2::new(-0.6f32.sin(), -0.6f32.cos())).length() < 0.01, "{n}");
        assert!(wall().slide(p, 0.34, 0.3, 1.7).1.is_none());
    }

    #[test]
    fn low_boxes_are_steps_and_ramps_are_floors() {
        let w = wall();
        assert!((w.ground(Vec2::new(-20.0, 0.0), 0.35, 0.0) - 0.2).abs() < 1e-4);
        assert_eq!(w.ground(Vec2::new(5.0, 0.0), 0.35, 0.0), 0.0);
        // Rx(+pitch) tips forward (+z) down.
        let (low, high) = (w.ground(Vec2::new(-40.0, 4.0), 5.0, 0.0), w.ground(Vec2::new(-40.0, -4.0), 5.0, 0.0));
        assert!(high - low > 1.4 && high - low < 1.8, "{low} {high}");
    }

    #[test]
    fn the_camera_stops_before_a_wall_but_not_when_it_starts_inside() {
        let w = wall();
        let d = w.sweep(Vec3::new(0.0, 1.5, 0.0), Vec3::X, 10.0, 0.25);
        assert!((d - 4.25).abs() < 1e-3, "{d}");
        assert_eq!(w.sweep(Vec3::new(0.0, 1.5, 0.0), Vec3::NEG_X, 3.0, 0.25), 3.0);
    }

    #[test]
    fn a_ray_through_its_own_cells_meets_what_the_whole_rectangle_holds() {
        let mut seed = 7u64;
        let mut random = move |low: f32, high: f32| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            low + (high - low) * ((seed >> 40) as f32 / (1u64 << 24) as f32)
        };
        // One heap in the middle of the map, one across the corner of the grid.
        let heaps = [Vec2::ZERO, ORIGIN];
        let mut boxes = Vec::new();
        for i in 0..1600 {
            let at = heaps[i % 2];
            let centre = Vec3::new(at.x + random(-90.0, 90.0), random(0.0, 9.0), at.y + random(-90.0, 90.0));
            let size = Vec3::new(random(0.1, 9.0), random(0.1, 6.0), random(0.1, 9.0));
            boxes.push(Obb::new(centre, size, random(-3.0, 3.0), random(-0.6, 0.6), Kind::Solid));
        }
        let late = boxes.split_off(1560);
        let mut w = World::from_boxes(boxes);
        for (key, b) in late.into_iter().enumerate() {
            w.put(key as u64, b);
        }
        let mut met = 0;
        for i in 0..3000 {
            let at = heaps[i % 2];
            let origin = Vec3::new(at.x + random(-100.0, 100.0), random(0.5, 12.0), at.y + random(-100.0, 100.0));
            let dir = match i % 10 {
                0 => Vec3::X,
                1 => Vec3::NEG_Z,
                2 => Vec3::Y,
                _ => Vec3::new(random(-1.0, 1.0), random(-0.1, 0.2), random(-1.0, 1.0)).normalize_or(Vec3::NEG_X),
            };
            let (max, radius) = (random(1.0, 110.0), [0.0, 0.05, 0.3, 1.5][i / 10 % 4]);
            let end = origin + dir * max;
            let (a, b) = (Vec2::new(origin.x, origin.z), Vec2::new(end.x, end.z));
            // Farther out than any box that it could touch: `cast` grows a turned box along its own axes.
            let wide = radius * 1.75 + 0.01;
            let mut best = max;
            w.near(a.min(b) - wide, a.max(b) + wide, |b| {
                if let Some(t) = b.cast(origin, dir, best, radius) {
                    best = best.min(t);
                }
            });
            assert_eq!(w.first_box(origin, dir, max, radius), best, "ray {i}: {origin} {dir} {max} {radius}");
            met += (best < max) as u32;
        }
        assert!((500..2950).contains(&met), "{met}");
    }

    #[test]
    fn a_wall_is_in_the_way_unless_one_looks_past_it() {
        let wall = |x: f32, size: Vec3| Obb::new(Vec3::new(x, 1.0, 0.0), size, 0.0, 0.0, Kind::Solid);
        let (glass, house) = (wall(3.0, Vec3::new(0.2, 2.0, 4.0)), wall(6.0, Vec3::new(1.0, 2.0, 4.0)));
        let through = |b: &Obb| b.half == glass.half;
        let (from, to) = (Vec3::Y, Vec3::new(9.0, 1.0, 0.0));
        // As a box that stays, and as one that came later.
        for late in [false, true] {
            let world = |all: &[Obb]| {
                let mut w = World::from_boxes(if late { Vec::new() } else { all.to_vec() });
                all.iter().filter(|_| late).zip(0..).for_each(|(b, key)| w.put(key, *b));
                w
            };
            assert!(!world(&[glass]).is_clear(from, to, |_| false));
            assert!(world(&[glass]).is_clear(from, to, through));
            assert!(!world(&[glass, house]).is_clear(from, to, through), "the house behind the glass");
            assert!(world(&[glass, house]).is_clear(from, Vec3::new(5.0, 1.0, 0.0), through), "in front of the house");
        }
    }

    #[test]
    fn a_post_can_go_and_come_back_and_new_boxes_count() {
        let mut w = World::from_boxes(vec![Obb::new(Vec3::new(1.0, 2.0, 1.0), Vec3::new(0.2, 4.0, 0.2), 0.0, 0.0, Kind::Solid)]);
        let at = Vec2::new(1.0, 1.0);
        let blocked = |w: &World| w.slide(at, 0.3, 0.3, 1.7).1.is_some();
        let seen = |w: &World| w.sweep(Vec3::new(-2.0, 1.0, 1.0), Vec3::X, 6.0, 0.05) < 5.9;
        assert!(blocked(&w) && seen(&w));
        assert!(w.hide(at) && !w.hide(at) && !blocked(&w) && !seen(&w));
        w.show(at);
        assert!(blocked(&w) && seen(&w));
        w.hide(at);
        w.put(7, Obb::new(Vec3::new(1.0, 1.0, 1.0), Vec3::splat(1.0), 0.0, 0.0, Kind::Solid));
        assert!(blocked(&w));
        w.remove(7);
        assert!(!blocked(&w));
    }

    #[test]
    fn copies_of_the_world_share_the_city_but_not_what_changed() {
        let post = |x: f32| Obb::new(Vec3::new(x, 2.0, 1.0), Vec3::new(0.2, 4.0, 0.2), 0.0, 0.0, Kind::Solid);
        let blocked = |w: &World, x: f32| w.slide(Vec2::new(x, 1.0), 0.3, 0.3, 1.7).1.is_some();
        // More than one word of bits.
        let mut w = World::from_boxes((0..100).map(|i| post(i as f32 * 2.0)).collect());
        let before = w.clone();
        assert!(w.hide(Vec2::new(4.0, 1.0)) && w.hide(Vec2::new(180.0, 1.0)));
        assert!(Arc::ptr_eq(&w.fixed, &before.fixed), "hiding a post copies nothing");
        assert!(blocked(&before, 4.0) && blocked(&before, 180.0) && !blocked(&w, 4.0) && !blocked(&w, 180.0));
        // New posts for good, while another copy is alive: what is gone stays gone.
        w.add([post(-50.0)]);
        assert_eq!((w.len(), before.len()), (101, 100));
        assert!(blocked(&w, -50.0) && !blocked(&before, -50.0) && !blocked(&w, 4.0));
        w.show(Vec2::new(180.0, 1.0));
        assert!(blocked(&w, 180.0) && !blocked(&w, 4.0));
        // The new one can go too, though the bits were laid out before it came.
        assert!(w.hide(Vec2::new(-50.0, 1.0)) && !blocked(&w, -50.0));
        w.show(Vec2::new(4.0, 1.0));
        assert!(blocked(&w, 4.0) && !blocked(&w, -50.0));
        assert!(!World::default().hide(Vec2::ZERO));
    }

    #[test]
    fn rays_and_feet_go_down_to_the_bed_past_the_shore() {
        let mut w = wall();
        let down = Vec3::new(1.0, -0.2, 0.0).normalize();
        let flat = w.sweep(Vec3::new(30.0, 2.0, 0.0), down, 80.0, 0.0);
        w.shore = Some(Shore { bed: |p| -((p.x - 35.0) * 0.1).clamp(0.0, 3.0), wheels: |p, _| p.min(Vec2::splat(36.0)) });
        let wet = w.sweep(Vec3::new(30.0, 2.0, 0.0), down, 80.0, 0.0);
        let there = Vec3::new(30.0, 2.0, 0.0) + down * wet;
        assert!((flat - 10.2).abs() < 0.05 && wet > 11.0 && (there.y - w.ground(Vec2::new(there.x, 0.0), 1.0, 0.0)).abs() < 0.2, "{there}");
        assert_eq!(w.sweep(Vec3::new(10.0, 2.0, 0.0), Vec3::NEG_Y, 80.0, 0.0), 2.0);
        assert_eq!(w.keep_wheels(Vec2::new(50.0, 0.0), 1.0).x, 36.0);
        // A beach on one half of the bay, a quay on the other.
        let bed = |p: Vec2| {
            if p.x < QUAY {
                0.0
            } else if p.y < 0.0 {
                -(p.x - QUAY) * 0.05
            } else {
                -6.0
            }
        };
        w.shore = Some(Shore { bed, wheels: |p, _| p });
        let (beach, quay) = (w.ashore(Vec2::new(900.0, -50.0)), w.ashore(Vec2::new(900.0, 50.0)));
        assert!((QUAY + 40.0..QUAY + 50.0).contains(&beach.x) && w.walks(beach, 0.3), "{beach}");
        assert!((QUAY - 3.0..QUAY).contains(&quay.x) && !w.walks(Vec2::new(QUAY + 1.0, 50.0), 0.3), "{quay}");
    }

    #[test]
    fn rectangles_touch_with_the_smallest_push() {
        let unit = |x: f32, z: f32| (Vec2::new(x, z), Vec2::X, Vec2::Y, Vec2::new(1.0, 2.0));
        let c = rects(unit(1.8, 0.0), unit(0.0, 0.0)).unwrap();
        assert_eq!(c.normal, Vec2::X);
        assert!((c.depth - 0.2).abs() < 1e-5);
        assert!(rects(unit(2.1, 0.0), unit(0.0, 0.0)).is_none());
    }

    #[test]
    fn water_and_the_map_edge_are_closed() {
        assert!(stay_in_world(Vec2::new(900.0, 0.0), 0.3).x < QUAY);
        // A step off a headland does not end 40 m away.
        assert_eq!(stay_in_world(Vec2::new(640.0, 656.0), 0.3), Vec2::new(640.0, EDGE + 0.3));
        let field = Vec2::new(-900.0, 150.0);
        assert_eq!(stay_in_world(field, 1.3), field);
        assert!(stay_in_world(Vec2::new(-5000.0, 0.0), 0.3).x > LAND.0.x);
        let p = stay_in_world(LAKE.0, 0.3);
        assert!(((p - LAKE.0) / LAKE.1).length() >= 1.0);
    }
}
