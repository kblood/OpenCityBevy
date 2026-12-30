//! What stands on the ground the export leaves bare inside the blocks: car parks, parks, courts, lock-ups, yards, workshops, corner
//! shops and building sites. `lots.txt` says what lies where; it was laid so that nothing comes near a place that another part of the
//! game uses. Here every line becomes boxes, flats and trees like those of the export, so all that reads the city knows them: walls,
//! sight, shots, ways, birds and the map. The same line always gives the same things.

use crate::export::{BoxRow, CURB, City, Facade, Flat, Lamp, Prop, SOLID, Tile, Tree};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// Marked bays on both sides of one lane, or of two.
    Cars,
    Park,
    Grove,
    Hoops,
    /// Half a court between two houses.
    HalfCourt,
    Tennis,
    Five,
    Lockups,
    Yard,
    Lorries,
    Shop,
    Works,
    Site,
    Play,
    Plots,
    Garden,
}
use Kind::*;

const NAMES: [(&str, Kind); 17] = [
    ("cars", Cars),
    ("cars2", Cars),
    ("park", Park),
    ("grove", Grove),
    ("hoops", Hoops),
    ("court2", HalfCourt),
    ("tennis", Tennis),
    ("five", Five),
    ("lockups", Lockups),
    ("yard", Yard),
    ("lorries", Lorries),
    ("shop", Shop),
    ("works", Works),
    ("site", Site),
    ("play", Play),
    ("plots", Plots),
    ("garden", Garden),
];

/// A piece of ground. It looks to -z when `turn` is 0, then to -x, +z and +x.
#[derive(Clone, Copy, Debug)]
pub struct Lot {
    pub kind: Kind,
    pub x: f32,
    pub z: f32,
    /// Along its front, and back from it.
    pub wide: f32,
    pub deep: f32,
    pub turn: u8,
    /// So far it is from its front to the pavement, if a car can go there straight.
    pub drive: f32,
}

impl Lot {
    /// Its least and greatest corner.
    pub fn rect(&self) -> [f32; 4] {
        footprint(self.x, self.z, self.wide, self.deep, self.turn)
    }
    /// A place on it, `u` to the right along the front and `v` to the back.
    pub fn at(&self, u: f32, v: f32) -> [f32; 2] {
        let [u, v] = match self.turn % 4 {
            0 => [u, v],
            1 => [v, -u],
            2 => [-u, -v],
            _ => [-v, u],
        };
        [self.x + u, self.z + v]
    }
    /// How far a place lies to the right of the middle of the front, where the gate is, and how far before the front.
    pub fn before(&self, [x, z]: [f32; 2]) -> [f32; 2] {
        let (x, z) = (x - self.x, z - self.z);
        let [u, v] = match self.turn % 4 {
            0 => [x, z],
            1 => [-z, x],
            2 => [-x, -z],
            _ => [z, -x],
        };
        [u, -v - self.deep / 2.0]
    }
    fn yaw(&self) -> f32 {
        self.turn as f32 * FRAC_PI_2
    }
    /// How far the paved place in the middle of a park goes.
    fn place(&self) -> f32 {
        ((self.wide / 2.0).min(self.deep / 2.0) * 0.38).min(5.0)
    }
    /// Half a court: half its width, and from where to where it goes back.
    fn half_court(&self) -> [f32; 3] {
        let v = self.deep / 2.0;
        [(self.wide / 2.0 - 1.4).min(6.0), -v + 4.0, (-v + 16.0).min(v - 2.0)]
    }
    /// How far back from its middle the lanes of a car park are, the one at the way in first.
    pub fn lanes(&self) -> Vec<f32> {
        if rows(self).len() > 2 { vec![-8.0, 8.0] } else { vec![0.0] }
    }
    /// The bays of a car park: the middle of each, and which way its car looks.
    pub fn bays(&self) -> Vec<([f32; 2], f32)> {
        if self.kind != Cars {
            return Vec::new();
        }
        rows(self).into_iter().flat_map(|r| r.middles().map(move |u| (self.at(u, r.v), self.yaw() + r.yaw)).collect::<Vec<_>>()).collect()
    }
}

/// All of them, in the order of the table.
pub fn lots() -> Vec<Lot> {
    let line = |line: &str| {
        let mut words = line.split_whitespace();
        let name = words.next()?;
        let kind = NAMES.iter().find(|n| n.0 == name)?.1;
        let n: Vec<f32> = words.filter_map(|w| w.parse().ok()).collect();
        let [x, z, wide, deep, turn, drive] = n[..] else { return None };
        Some(Lot { kind, x, z, wide, deep, turn: turn as u8, drive })
    };
    include_str!("lots.txt").lines().filter(|l| !l.starts_with('#')).filter_map(line).collect()
}

/// The ways on foot through a lot, for whoever leads people through the city.
#[derive(Clone, Debug)]
pub struct Walk {
    pub kind: Kind,
    /// Places on it, the way out at a mouth last of all.
    pub places: Vec<[f32; 2]>,
    /// Which of them a straight way joins.
    pub ways: Vec<(usize, usize)>,
    /// The places at its edge, from where a pavement may be near, and the way out there.
    pub mouths: Vec<(usize, [f32; 2])>,
}

/// The paths of the parks, woods and gardens, and the lanes of the car parks that have a way in from the street.
pub fn walks() -> Vec<Walk> {
    lots().iter().filter_map(walk).collect()
}

fn walk(lot: &Lot) -> Option<Walk> {
    let (u, v) = (lot.wide / 2.0, lot.deep / 2.0);
    let mut pen = Pen::new(lot);
    let (front, back, left, right) = ([0.0, -1.0], [0.0, 1.0], [-1.0, 0.0], [1.0, 0.0]);
    // Places and mouths in the lot's own frame.
    let (places, ways, mouths) = match lot.kind {
        Park => {
            // Round whatever stands in the middle, on the paved square.
            let (cross, r) = (pen.cross(), lot.place());
            let round = [[cross, -r], [cross + r, 0.0], [cross, r], [cross - r, 0.0]];
            let ends = [[cross, -v], [u, 0.0], [cross, v], [-u, 0.0]];
            let ways = vec![(0, 1), (1, 2), (2, 3), (3, 0), (0, 4), (1, 5), (2, 6), (3, 7)];
            ([round, ends].concat(), ways, vec![(4, front), (5, right), (6, back), (7, left)])
        }
        Grove => {
            let way = pen.cross();
            // With a wood as small as this one also comes in from the front.
            let ways = vec![(0, 1), (1, 2), (1, 3)];
            (vec![[-u, way], [0.0, way], [u, way], [0.0, -v]], ways, vec![(0, left), (2, right), (3, front)])
        }
        Garden => (vec![[0.0, -v], [0.0, 0.0], [0.0, v]], vec![(0, 1), (1, 2)], vec![(0, front), (2, back)]),
        Cars if lot.drive > 0.0 => {
            let lanes = lot.lanes();
            let end = u - if lanes.len() > 1 { 3.9 } else { 2.0 };
            let mut places = vec![[0.0, -v]];
            for lane in &lanes {
                places.extend([[-end, *lane], [0.0, *lane], [end, *lane]]);
            }
            let mut ways = vec![(0, 2), (1, 2), (2, 3)];
            if lanes.len() > 1 {
                ways.extend([(4, 5), (5, 6), (1, 4), (3, 6)]);
            }
            (places, ways, vec![(0, front)])
        }
        _ => return None,
    };
    let way = |[a, b]: [f32; 2]| {
        let ([x0, z0], [x1, z1]) = (lot.at(0.0, 0.0), lot.at(a, b));
        [x1 - x0, z1 - z0]
    };
    Some(Walk {
        kind: lot.kind,
        places: places.into_iter().map(|[a, b]| lot.at(a, b)).collect(),
        ways,
        mouths: mouths.into_iter().map(|(i, out)| (i, way(out))).collect(),
    })
}

/// A court, for whoever leads people to play on it.
#[derive(Clone, Copy, Debug)]
pub struct Court {
    pub lot: Lot,
    /// The middle of the net or of the pitch; where there is a hoop, the ground under its ring.
    pub at: [f32; 2],
    /// Along the court; where there is a hoop, to its board.
    pub ahead: [f32; 2],
    /// The gap in the fence, and a place outside it.
    pub door: [f32; 2],
    pub gate: [f32; 2],
}

/// The courts for tennis, football and basketball.
pub fn courts() -> Vec<Court> {
    lots().iter().filter_map(court).collect()
}

fn court(lot: &Lot) -> Option<Court> {
    let front = -lot.deep / 2.0;
    let (at, along, door) = match lot.kind {
        Tennis => ([0.0, 0.0], true, -4.0),
        Five => ([0.0, 0.0], true, -6.0),
        Hoops => ([12.42, 0.0], true, 0.0),
        HalfCourt => ([0.0, lot.half_court()[2] - 1.05], false, 0.0),
        _ => return None,
    };
    let ([x, z], [x1, z1]) = (lot.at(0.0, 0.0), if along { lot.at(1.0, 0.0) } else { lot.at(0.0, 1.0) });
    let (door, gate) = (lot.at(door, front + 0.4), lot.at(door, front - 1.5));
    Some(Court { lot: *lot, at: lot.at(at[0], at[1]), ahead: [x1 - x, z1 - z], door, gate })
}

/// The least and greatest corner of a piece of ground with its middle at `x`, `z`, `wide` along its front and `deep` back, turned by
/// `turn` quarter turns as [`Lot`] has them.
pub fn footprint(x: f32, z: f32, wide: f32, deep: f32, turn: u8) -> [f32; 4] {
    let (half_x, half_z) = if turn.is_multiple_of(2) { (wide / 2.0, deep / 2.0) } else { (deep / 2.0, wide / 2.0) };
    [x - half_x, z - half_z, x + half_x, z + half_z]
}

/// Puts everything into the tiles.
pub fn fill(city: &mut City) {
    fill_except(city, |_| false);
}

/// As [`fill`], but a lot that `empty` says so stays bare: nothing is put on it, for a plot somebody has bought and not yet built on.
pub fn fill_except(city: &mut City, empty: impl Fn(&Lot) -> bool) {
    for lot in lots().into_iter().filter(|lot| !empty(lot)) {
        build(&lot).into_tiles(&mut city.tiles, matches!(lot.kind, Shop | Works | Lockups).then_some([lot.x, lot.z]));
    }
    clear_gates(&mut city.tiles, &lots());
}

/// So far to each side of the middle of a gate nothing of the street may stand.
const GATE_CLEAR: f32 = GATE / 2.0 + 1.0;

/// The export put trees, lamps, hydrants, bins and benches along the pavement before there were gates. Those that stand in one move
/// along the pavement to beside it.
fn clear_gates(tiles: &mut [Tile], lots: &[Lot]) {
    let gates: Vec<&Lot> = lots.iter().filter(|l| l.drive > 0.0).collect();
    let within = |g: &Lot, p: [f32; 2]| {
        let [aside, out] = g.before(p);
        aside.abs() < GATE_CLEAR && (0.0..g.drive + 5.0).contains(&out)
    };
    // A lamp is in two lists, at the same place.
    let mut all: Vec<[f32; 2]> = Vec::new();
    for t in tiles.iter() {
        all.extend(t.trees.iter().map(|t| [t.x, t.z]).chain(t.props.iter().map(|p| [p.x, p.z])).chain(t.lamps.iter().map(|l| [l.x, l.z])));
    }
    for g in &gates {
        let mut here: Vec<[f32; 2]> = all.iter().copied().filter(|p| within(g, *p)).collect();
        here.dedup();
        for from in here {
            if !all.contains(&from) {
                continue;
            }
            let [aside, out] = g.before(from);
            let near = if aside < 0.0 { -1.0 } else { 1.0 };
            let sides = [4.6, 5.8, 7.2, 8.8].into_iter().flat_map(|u| [u * near, -u * near]);
            let mut beside = sides.map(|u| g.at(u, -g.deep / 2.0 - out));
            let free = |to: &[f32; 2]| {
                let apart = |p: &[f32; 2]| *p == from || (p[0] - to[0]).hypot(p[1] - to[1]) > 1.5;
                all.iter().all(apart) && !gates.iter().any(|g| within(g, *to)) && !tiles.iter().any(|t| built(t, *to))
            };
            let Some(to) = beside.find(free) else { continue };
            all.iter_mut().filter(|p| **p == from).for_each(|p| *p = to);
            let by = [to[0] - from[0], to[1] - from[1]];
            for t in tiles.iter_mut() {
                t.trees.iter_mut().filter(|t| [t.x, t.z] == from).for_each(|t| [t.x, t.z] = to);
                t.props.iter_mut().filter(|p| [p.x, p.z] == from).for_each(|p| [p.x, p.z] = to);
                for l in t.lamps.iter_mut().filter(|l| [l.x, l.z] == from) {
                    [l.x, l.z] = to;
                    l.bulb = [l.bulb[0] + by[0], l.bulb[1], l.bulb[2] + by[1]];
                }
            }
        }
    }
}

/// Whether a wall or a fence stands within a metre of a place.
fn built(t: &Tile, [x, z]: [f32; 2]) -> bool {
    let b = &t.bounds;
    if x < b.min_x - 9.0 || x > b.max_x + 9.0 || z < b.min_z - 9.0 || z > b.max_z + 9.0 {
        return false;
    }
    t.boxes.iter().any(|b| {
        let ((sin, cos), (dx, dz)) = (b.yaw.sin_cos(), (x - b.centre[0], z - b.centre[2]));
        let (low, high) = (b.centre[1] - b.size[1] / 2.0, b.centre[1] + b.size[1] / 2.0);
        let beside = (dx * cos - dz * sin).abs() - b.size[0] / 2.0;
        b.flags & SOLID != 0 && high > 0.45 && low < 2.0 && beside < 1.0 && (dx * sin + dz * cos).abs() - b.size[2] / 2.0 < 1.0
    })
}

const GRASS: u32 = 0x6f8a52;
const TAR: u32 = 0x54585a;
const WORN: u32 = 0x6d6c67;
const PATH: u32 = 0xb9ad93;
const WHITE: u32 = 0xe4e1d6;
const YELLOW: u32 = 0xd9b13c;
const STEEL: u32 = 0x565c60;
const STONE: u32 = 0xa7a296;
const WOOD: u32 = 0x8b6a48;
const HEDGE: u32 = 0x55794f;
const CROWNS: [u32; 5] = [0x486b46, 0x4d724d, 0x5b7f4a, 0x62804f, 0x55794f];
const PANE: u32 = 0x4a6f7c;
/// The city's flat roofs: those that are wide enough get their machines from the game.
const ROOF: u32 = 0xa9a69d;
/// The ground, and what lies on it, a little above the yards of the export.
const GROUND: f32 = 0.176;
const UPON: f32 = 0.182;
/// Bays, and the lane between them.
const BAY: f32 = 2.5;
const BAY_LONG: f32 = 5.0;
/// From the edge of a car park to the middle of its outer bays, and from its middle to those of the inner ones: the longest cars that
/// park in the city are 5.6 m, and stand a little askew.
const OUTER: f32 = 3.6;
const INNER: f32 = 3.1;
pub const GATE: f32 = 6.0;

/// A stretch of bays beside each other: their middle line, from where to where, and the way their cars look.
struct Row {
    v: f32,
    from: f32,
    to: f32,
    yaw: f32,
    /// None before the way in.
    gap: bool,
}
impl Row {
    fn count(&self) -> usize {
        ((self.to - self.from) / BAY + 0.01) as usize
    }
    fn free(&self, u: f32) -> bool {
        !self.gap || u.abs() > GATE / 2.0 + BAY / 2.0 - 0.01
    }
    fn middles(&self) -> impl Iterator<Item = f32> + '_ {
        (0..self.count()).map(|i| self.from + (i as f32 + 0.5) * BAY).filter(|u| self.free(*u))
    }
}

/// The rows of a car park. Bays are counted from its middle, so that the way in is as wide on both sides.
fn rows(lot: &Lot) -> Vec<Row> {
    let row = |v: f32, reach: f32, back: bool, gap: bool| {
        let half = (reach / BAY).floor() * BAY;
        Row { v, from: -half, to: half, yaw: if back { PI } else { 0.0 }, gap }
    };
    let (half, edge) = (lot.wide / 2.0 - 0.9, lot.deep / 2.0 - OUTER);
    let mut all = vec![row(-edge, half, true, true), row(edge, half, false, false)];
    if lot.deep > 28.0 && half > 9.0 {
        // A strip of ground between them, for the trees.
        all.extend([row(-INNER, half - 6.0, false, false), row(INNER, half - 6.0, true, false)]);
    }
    all
}

/// What a lot is made of, in the city's own frame.
struct Pen {
    lot: Lot,
    dice: u32,
    boxes: Vec<(BoxRow, Option<&'static str>)>,
    flats: Vec<Flat>,
    trees: Vec<Tree>,
    props: Vec<Prop>,
    lamps: Vec<Lamp>,
}

impl Pen {
    fn new(lot: &Lot) -> Pen {
        let dice = (lot.x * 4.0) as i32 as u32 ^ ((lot.z * 4.0) as i32 as u32).rotate_left(16);
        let (boxes, flats, trees, props, lamps) = Default::default();
        Pen { lot: *lot, dice, boxes, flats, trees, props, lamps }
    }
    /// How far beside the middle the path of a park or a wood runs. The first throw of the dice, so that [`walk`] knows it too.
    fn cross(&mut self) -> f32 {
        if self.lot.kind == Grove { self.between(-0.3, 0.3) * self.lot.deep / 2.0 } else { self.between(-0.25, 0.25) * self.lot.wide / 2.0 }
    }

    fn roll(&mut self) -> f32 {
        self.dice = self.dice.wrapping_add(0x9E37_79B9);
        let mut h = self.dice;
        h = (h ^ (h >> 16)).wrapping_mul(0x21F0_AAAD);
        h = (h ^ (h >> 15)).wrapping_mul(0x735A_2D97);
        ((h ^ (h >> 15)) >> 8) as f32 / (1 << 24) as f32
    }
    fn pick(&mut self, of: &[u32]) -> u32 {
        of[(self.roll() * of.len() as f32) as usize % of.len()]
    }
    fn between(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.roll()
    }

    /// A box with its foot at `[u, y, v]`, turned and tilted, and the surface of a facade if it has one.
    fn piece(&mut self, [u, y, v]: [f32; 3], size: [f32; 3], [yaw, pitch]: [f32; 2], colour: u32, flags: u8, skin: Option<&'static str>) {
        let [x, z] = self.lot.at(u, v);
        // Quarter turns change the sides, as in the export.
        let straight = yaw == 0.0 && pitch == 0.0;
        let [w, h, d] = size;
        let (size, yaw) = match straight {
            true if self.lot.turn % 2 == 1 => ([d, h, w], 0.0),
            true => (size, 0.0),
            false => (size, self.lot.yaw() + yaw),
        };
        self.boxes.push((BoxRow { centre: [x, y + h / 2.0, z], size, yaw, pitch, colour, flags, facade: -1 }, skin));
    }
    /// Something solid that stands at `[u, y, v]`.
    fn block(&mut self, at: [f32; 3], size: [f32; 3], colour: u32) {
        self.piece(at, size, [0.0; 2], colour, SOLID, None);
    }
    fn skinned(&mut self, at: [f32; 3], size: [f32; 3], colour: u32, skin: &'static str) {
        self.piece(at, size, [0.0; 2], colour, SOLID, Some(skin));
    }
    /// Something on a wall, too thin to run into.
    fn thin(&mut self, at: [f32; 3], size: [f32; 3], colour: u32) {
        self.piece(at, size, [0.0; 2], colour, 0, None);
    }
    /// Ground from corner to corner.
    fn floor(&mut self, [u0, v0, u1, v1]: [f32; 4], y: f32, colour: u32, kind: u8) {
        let ([x0, z0], [x1, z1]) = (self.lot.at(u0, v0), self.lot.at(u1, v1));
        let (width, depth) = ((x1 - x0).abs(), (z1 - z0).abs());
        self.flats.push(Flat { x: (x0 + x1) / 2.0, y, z: (z0 + z1) / 2.0, width, depth, colour, kind });
    }
    /// The whole lot and its drive.
    fn surface(&mut self, colour: u32, kind: u8) {
        let (u, v, drive) = (self.lot.wide / 2.0, self.lot.deep / 2.0, self.lot.drive);
        self.floor([-u, -v, u, v], GROUND, colour, kind);
        if drive > 0.0 {
            self.floor([-GATE / 2.0, -v - drive, GATE / 2.0, -v], GROUND, if kind == 2 { colour } else { WORN }, 2);
        }
    }
    fn paint(&mut self, [u0, v0, u1, v1]: [f32; 4], colour: u32) {
        self.floor([u0, v0, u1, v1], GROUND, colour, 0);
    }
    /// The four lines round a field.
    fn frame(&mut self, [u0, v0, u1, v1]: [f32; 4], wide: f32, colour: u32) {
        let h = wide / 2.0;
        self.paint([u0 - h, v0 - h, u1 + h, v0 + h], colour);
        self.paint([u0 - h, v1 - h, u1 + h, v1 + h], colour);
        self.paint([u0 - h, v0 + h, u0 + h, v1 - h], colour);
        self.paint([u1 - h, v0 + h, u1 + h, v1 - h], colour);
    }
    fn tree(&mut self, u: f32, v: f32) {
        let ([x, z], scale, yaw) = (self.lot.at(u, v), self.between(2.0, 2.6), self.between(0.0, TAU));
        let (crown, species) = (self.pick(&CROWNS), (self.roll() < 0.08) as u8);
        self.trees.push(Tree { x, z, scale, yaw, species, crown });
    }
    /// `yaw` 0 looks to the front.
    fn prop(&mut self, kind: &str, u: f32, v: f32, yaw: f32) {
        let [x, z] = self.lot.at(u, v);
        self.props.push(Prop { kind: kind.into(), x, y: CURB, z, yaw: self.lot.yaw() + PI + yaw });
    }
    /// A lamp whose arm reaches towards the front (`-1`) or the back (`1`).
    fn lamp(&mut self, u: f32, v: f32, way: f32) {
        // A yard is lit now and then, a place for everybody always.
        if matches!(self.lot.kind, Yard | Works | Site | Lorries) && self.roll() > 0.4 {
            return;
        }
        let ([x, z], [bx, bz]) = (self.lot.at(u, v), self.lot.at(u, v + way));
        self.lamps.push(Lamp { x, z, bulb: [bx, 5.34, bz] });
    }

    /// Something long and thin from one place to another, along `u` or `v`, in pieces, with gaps `(middle, width)`.
    fn run(&mut self, [u0, v0, u1, v1]: [f32; 4], gaps: &[(f32, f32)], mut each: impl FnMut(&mut Pen, f32, f32, bool)) {
        let along = (u1 - u0).abs() > (v1 - v0).abs();
        let (from, to) = if along { (u0.min(u1), u0.max(u1)) } else { (v0.min(v1), v0.max(v1)) };
        let mut at = from;
        let mut gaps: Vec<_> = gaps.iter().map(|(m, w)| (m - w / 2.0, m + w / 2.0)).filter(|g| g.1 > from && g.0 < to).collect();
        gaps.sort_by(|a, b| a.0.total_cmp(&b.0));
        gaps.push((to, to));
        for (start, end) in gaps {
            if start - at > 0.3 {
                let n = ((start - at) / 8.0).ceil();
                for i in 0..n as usize {
                    let long = (start - at) / n;
                    each(self, at + (i as f32 + 0.5) * long, long, along);
                }
            }
            at = at.max(end);
        }
    }
    fn hedge(&mut self, line: [f32; 4], gaps: &[(f32, f32)]) {
        let (high, across) = (0.75 + 0.35 * self.roll(), if line[0] == line[2] { line[0] } else { line[1] });
        // In beds with room between them: whoever is on foot is never shut in.
        self.run(line, gaps, |p, at, long, along| {
            let long = if long > 3.0 { long - 1.4 } else { long };
            let (at, size) = if along { ([at, 0.1, across], [long, high, 0.7]) } else { ([across, 0.1, at], [0.7, high, long]) };
            p.skinned(at, size, HEDGE, "leaf");
        });
    }
    /// A fence of boards or sheets, with posts.
    fn fence(&mut self, line: [f32; 4], gaps: &[(f32, f32)], high: f32, colour: u32) {
        let across = if line[0] == line[2] { line[0] } else { line[1] };
        self.run(line, gaps, |p, at, long, along| {
            let place = |s: f32| if along { [s, 0.1, across] } else { [across, 0.1, s] };
            let size = |long: f32, thick: f32, high: f32| if along { [long, high, thick] } else { [thick, high, long] };
            p.skinned(place(at), size(long, 0.08, high), colour, "boards");
            p.block(place(at - long / 2.0 + 0.06), size(0.12, 0.14, high + 0.12), STEEL);
        });
    }
    /// Round a lot: front, back, left and right, each with its gaps.
    fn round(&mut self, inset: f32, gaps: [&[(f32, f32)]; 4], mut line: impl FnMut(&mut Pen, [f32; 4], &[(f32, f32)])) {
        let (u, v) = (self.lot.wide / 2.0 - inset, self.lot.deep / 2.0 - inset);
        line(self, [-u, -v, u, -v], gaps[0]);
        line(self, [-u, v, u, v], gaps[1]);
        line(self, [-u, -v, -u, v], gaps[2]);
        line(self, [u, -v, u, v], gaps[3]);
    }

    /// Four walls and a flat roof, `u0..u1` by `v0..v1`.
    fn house(&mut self, [u0, v0, u1, v1]: [f32; 4], high: f32, wall: u32, roof: u32, skin: &'static str) {
        const THICK: f32 = 0.3;
        let (u, v, w, d) = ((u0 + u1) / 2.0, (v0 + v1) / 2.0, u1 - u0, v1 - v0);
        for v in [v0 + THICK / 2.0, v1 - THICK / 2.0] {
            self.skinned([u, 0.1, v], [w, high - 0.1, THICK], wall, skin);
        }
        for u in [u0 + THICK / 2.0, u1 - THICK / 2.0] {
            self.skinned([u, 0.1, v], [THICK, high - 0.1, d - 2.0 * THICK], wall, skin);
        }
        self.skinned([u, high, v], [w + 0.4, 0.35, d + 0.4], roof, skin);
    }
    /// A steel box as ships carry them, its long side along `u` or `v`.
    fn container(&mut self, u: f32, y: f32, v: f32, along: bool) {
        let colour = self.pick(&[0x8c4a38, 0x3f6078, 0x5a6b4a, 0xa08a4c, 0x77787a, 0x7a4350]);
        let dark = (colour >> 1) & 0x7f7f7f;
        let place = |s: f32, c: f32| if along { [u + s, y, v + c] } else { [u + c, y, v + s] };
        let size = |long: f32, high: f32, thick: f32| if along { [long, high, thick] } else { [thick, high, long] };
        self.block(place(0.0, 0.0), size(6.06, 2.59, 2.44), colour);
        for side in [-1.0, 1.0] {
            // Corner posts, and the rails under the roof.
            self.thin(place(side * 3.0, 0.0), size(0.12, 2.62, 2.5), dark);
        }
        for c in [-0.62, 0.62] {
            let [u, y, v] = place(3.05, c);
            self.thin([u, y + 0.15, v], size(0.06, 2.25, 1.1), colour);
        }
    }
    fn pallets(&mut self, u: f32, v: f32) {
        let (high, colour) = (self.between(0.45, 1.5), self.pick(&[WOOD, 0x9c7a55, 0xa65f45, 0xbab4a5]));
        self.skinned([u, 0.17, v], [1.2, 0.15, 1.0], WOOD, "boards");
        self.block([u, 0.32, v], [1.1, high, 0.92], colour);
    }
    /// An open steel trough for rubble.
    fn skip(&mut self, u: f32, v: f32) {
        let colour = self.pick(&[YELLOW, 0x4a6a80, 0x8a4a38]);
        self.block([u, 0.17, v], [3.6, 1.2, 0.08], colour);
        self.block([u, 0.17, v + 1.7], [3.6, 1.2, 0.08], colour);
        self.block([u - 1.8, 0.17, v + 0.85], [0.08, 1.2, 1.78], colour);
        self.block([u + 1.8, 0.17, v + 0.85], [0.08, 1.2, 1.78], colour);
        self.block([u, 0.17, v + 0.85], [3.5, 0.75, 1.6], 0x7d756a);
    }
    /// A hoop on its post at `u`, looking along `-way`.
    fn hoop(&mut self, u: f32, v: f32, way: f32) {
        self.block([u + way * 0.9, 0.1, v], [0.18, 3.5, 0.18], STEEL);
        self.block([u + way * 0.45, 3.1, v], [0.9, 0.12, 0.12], STEEL);
        self.block([u, 2.95, v], [0.06, 1.05, 1.8], WHITE);
        let red = 0xc2552c;
        self.thin([u - way * 0.38, 3.05, v - 0.23], [0.46, 0.03, 0.03], red);
        self.thin([u - way * 0.38, 3.05, v + 0.23], [0.46, 0.03, 0.03], red);
        self.thin([u - way * 0.61, 3.05, v], [0.03, 0.03, 0.46], red);
    }
    /// High posts with rails and low boards, as round a court.
    fn cage(&mut self, inset: f32, gaps: [&[(f32, f32)]; 4]) {
        let colour = self.pick(&[0x3f5f55, 0x45566a, 0x5a5f55]);
        self.round(inset, gaps, |p, line, gaps| {
            let across = if line[0] == line[2] { line[0] } else { line[1] };
            p.run(line, gaps, |p, at, long, along| {
                let place = |s: f32, y: f32| if along { [s, y, across] } else { [across, y, s] };
                let size = |long: f32, high: f32| if along { [long, high, 0.06] } else { [0.06, high, long] };
                p.skinned(place(at, 0.1), size(long, 1.1), colour, "boards");
                p.block(place(at, 2.9), size(long, 0.07), STEEL);
                for s in [-long / 2.0 + 0.04, long / 2.0 - 0.04] {
                    p.block(place(at + s, 0.1), size(0.08, 2.87), STEEL);
                }
            });
        });
    }
    /// Trees all over, `apart` metres from each other, but for places that are not `free`.
    fn wood(&mut self, apart: f32, share: f32, inset: f32, free: impl Fn(f32, f32) -> bool) {
        let (u, v) = (self.lot.wide / 2.0 - inset, self.lot.deep / 2.0 - inset);
        let (nu, nv) = ((2.0 * u / apart).max(2.0) as usize, (2.0 * v / apart).max(2.0) as usize);
        for i in 0..nu * nv {
            let (a, b) = (2.0 * u / nu as f32, 2.0 * v / nv as f32);
            let (du, dv, keep) = (self.between(-0.3, 0.3), self.between(-0.3, 0.3), self.roll() < share);
            let (tu, tv) = (-u + ((i % nu) as f32 + 0.5 + du) * a, -v + ((i / nu) as f32 + 0.5 + dv) * b);
            if keep && free(tu, tv) {
                self.tree(tu, tv);
            }
        }
    }
    fn bed(&mut self, u: f32, v: f32, w: f32, d: f32) {
        let flowers = self.pick(&[0xb4586a, 0xc99a3e, 0x8a6aa0, 0xc9c3b0]);
        self.block([u, 0.1, v], [w, 0.38, d], STONE);
        self.skinned([u, 0.48, v], [w - 0.3, 0.16, d - 0.3], HEDGE, "leaf");
        for s in [-0.28, 0.28] {
            self.thin([u + s * w, 0.62, v], [w * 0.22, 0.1, d * 0.5], flowers);
        }
    }

    // ---- the lots

    fn cars(&mut self) {
        let v = self.lot.deep / 2.0;
        let colour = self.pick(&[TAR, WORN, 0x5f6365]);
        self.surface(colour, 2);
        let rows = rows(&self.lot);
        let two = rows.len() > 2;
        for r in &rows {
            let ends = (r.v - BAY_LONG / 2.0, r.v + BAY_LONG / 2.0);
            for i in 0..=r.count() {
                let u = r.from + i as f32 * BAY;
                if r.free(u - BAY / 2.0) && i > 0 || r.free(u + BAY / 2.0) && i < r.count() {
                    self.paint([u - 0.05, ends.0, u + 0.05, ends.1], WHITE);
                }
            }
        }
        // Both ends of each lane are open.
        let lanes = if two { vec![(-8.0, 5.0), (8.0, 5.0)] } else { vec![(0.0, 6.0)] };
        // On foot one gets in and out at every corner too.
        let u = self.lot.wide / 2.0;
        let ends = [(-u + 1.0, 2.0), (0.0, GATE), (u - 1.0, 2.0)];
        self.round(0.4, [&ends, &[ends[0], ends[2]], &lanes, &lanes], |p, line, gaps| p.hedge(line, gaps));
        if two {
            self.paint([rows[2].from, -0.05, rows[2].to, 0.05], WHITE);
            for i in 0..(rows[2].count() / 4).max(1) {
                self.tree(rows[2].from + (i as f32 * 4.0 + 2.0) * BAY, 0.0);
            }
            self.lamp(rows[2].from - 0.4, 0.0, -1.0);
            self.lamp(rows[2].to + 0.4, 0.0, 1.0);
        } else {
            self.lamp(0.0, v - 0.4, -1.0);
        }
        // The arrow of the way in, and the machine for tickets.
        self.paint([-1.6, -v + 1.0, -1.45, -v + 3.4], WHITE);
        self.paint([1.45, -v + 1.0, 1.6, -v + 3.4], WHITE);
        self.block([GATE / 2.0 + 0.4, 0.1, -v + 1.2], [0.4, 1.5, 0.35], 0x3b5a78);
    }

    fn park(&mut self) {
        let (u, v) = (self.lot.wide / 2.0, self.lot.deep / 2.0);
        self.surface(GRASS, 1);
        let cross = self.cross();
        let half = 1.2;
        self.floor([-u, -half, u, half], UPON, PATH, 1);
        self.floor([cross - half, -v, cross + half, -half], UPON, PATH, 1);
        self.floor([cross - half, half, cross + half, v], UPON, PATH, 1);
        let place = self.lot.place();
        for (v0, v1) in [(-place, -half), (half, place)] {
            self.floor([cross - place, v0, cross - half, v1], UPON, PATH, 1);
            self.floor([cross + half, v0, cross + place, v1], UPON, PATH, 1);
        }
        // What stands in the middle.
        match (self.roll() * 4.0) as u32 {
            0 => {
                // A basin with a jet of stone.
                for (du, dv, w, d) in [(0.0, -1.3, 2.9, 0.3), (0.0, 1.3, 2.9, 0.3), (-1.3, 0.0, 0.3, 2.3), (1.3, 0.0, 0.3, 2.3)] {
                    self.block([cross + du, 0.1, dv], [w, 0.5, d], STONE);
                }
                self.thin([cross, 0.1, 0.0], [2.3, 0.36, 2.3], 0x5a8494);
                self.block([cross, 0.1, 0.0], [0.5, 1.5, 0.5], STONE);
                self.block([cross, 1.6, 0.0], [1.1, 0.14, 1.1], STONE);
            }
            1 => {
                // Three stones that lean on each other.
                let c = self.pick(&[0x8c4a38, 0x3f6078, 0x6a6458]);
                self.block([cross, 0.1, 0.0], [1.6, 0.35, 1.6], STONE);
                self.piece([cross - 0.3, 0.4, 0.0], [0.35, 2.6, 0.7], [0.5, 0.0], c, SOLID, None);
                self.piece([cross + 0.35, 0.4, 0.1], [0.3, 1.9, 0.6], [-0.4, 0.0], c, SOLID, None);
            }
            2 => self.bed(cross, 0.0, 3.0, 3.0),
            _ => {
                // A roof on four posts.
                for (a, b) in [(-1.5, -1.5), (1.5, -1.5), (-1.5, 1.5), (1.5, 1.5)] {
                    self.block([cross + a, 0.1, b], [0.14, 2.5, 0.14], WOOD);
                }
                self.skinned([cross, 2.6, 0.0], [3.6, 0.14, 3.6], 0x6d5238, "boards");
            }
        }
        for side in [-1.0f32, 1.0] {
            let s = cross + side * (place + 3.0);
            if s.abs() < u - 1.5 {
                self.prop("bench", s, -side * 1.75, if side < 0.0 { 0.0 } else { PI });
            }
        }
        self.prop("bin", cross + place + 1.2, 1.7, 0.0);
        self.lamp(cross - half - 0.5, -place - 0.6, 1.0);
        if u > 14.0 {
            self.bed(-u * 0.62, -2.2, 4.0, 1.3);
            self.bed(u * 0.62, 2.2, 4.0, 1.3);
        }
        let ends = [(-u + 1.2, 2.4), (u - 1.2, 2.4)];
        self.round(
            0.6,
            [&[ends[0], (cross, 4.0), ends[1]], &[ends[0], (cross, 4.0), ends[1]], &[(0.0, 4.0)], &[(0.0, 4.0)]],
            |p, line, gaps| p.hedge(line, gaps),
        );
        self.wood(8.5, 0.8, 1.8, |a, b| {
            b.abs() > 3.4 && (a - cross).abs() > 2.2 && ((a - cross).abs() > place + 1.0 || b.abs() > place + 1.0)
        });
    }

    fn grove(&mut self) {
        let (u, v) = (self.lot.wide / 2.0, self.lot.deep / 2.0);
        self.surface(GRASS, 1);
        let way = self.cross();
        self.floor([-u, way - 0.8, u, way + 0.8], UPON, 0x94896f, 1);
        self.wood(4.8, 0.8, 1.2, |_, b| (b - way).abs() > 1.6);
        for _ in 0..((u * v / 45.0) as usize).clamp(2, 7) {
            let (a, b, w) = (self.between(-0.85, 0.85) * u, self.between(-0.85, 0.85) * v, self.between(1.0, 2.0));
            if (b - way).abs() > 2.2 {
                let (high, turn, stone) = (self.between(0.5, 1.1), self.between(0.0, 1.5), self.roll() < 0.3);
                let (colour, skin) = if stone { (0x8a867b, None) } else { (HEDGE, Some("leaf")) };
                self.piece([a, 0.1, b], [w, high, w * 0.7], [turn, 0.0], colour, SOLID, skin);
            }
        }
    }

    fn hoops(&mut self) {
        let (u, v) = (14.0, 7.5);
        let ground = self.pick(&[0x7b5a4a, 0x4c6b78, 0x5b7058]);
        self.surface(ground, 1);
        self.frame([-u, -v, u, v], 0.08, WHITE);
        self.paint([-0.04, -v, 0.04, v], WHITE);
        for side in [-1.0f32, 1.0] {
            self.frame([(side * u).min(side * (u - 5.8)), -2.45, (side * u).max(side * (u - 5.8)), 2.45], 0.08, WHITE);
            self.hoop(side * (u - 1.2), 0.0, side);
        }
        self.cage(0.3, [&[(0.0, 3.0)], &[(-9.0, 3.0)], &[], &[]]);
        self.prop("bench", -5.0, self.lot.deep / 2.0 - 1.0, 0.0);
        self.lamp(8.0, self.lot.deep / 2.0 - 0.8, -1.0);
    }

    fn half_court(&mut self) {
        let (u, v) = (self.lot.wide / 2.0, self.lot.deep / 2.0);
        let ground = self.pick(&[0x7b5a4a, 0x4c6b78, 0x5b7058]);
        self.surface(GRASS, 1);
        let [half, from, to] = self.lot.half_court();
        self.floor([-half, from, half, to], UPON, ground, 1);
        let line = |p: &mut Pen, r: [f32; 4]| p.floor(r, UPON, WHITE, 0);
        for s in [-2.45, 2.37] {
            line(self, [s, to - 6.0, s + 0.08, to - 0.2]);
        }
        line(self, [-2.45, to - 6.0, 2.45, to - 5.92]);
        // The hoop looks to the street; its parts are made for one that looks along `u`.
        self.block([0.0, 0.1, to + 0.3], [0.18, 3.5, 0.18], STEEL);
        self.block([0.0, 3.1, to - 0.2], [0.12, 0.12, 0.95], STEEL);
        self.block([0.0, 2.95, to - 0.7], [1.8, 1.05, 0.06], WHITE);
        self.thin([0.0, 3.05, to - 1.3], [0.46, 0.03, 0.03], 0xc2552c);
        for s in [-0.23, 0.23] {
            self.thin([s, 3.05, to - 1.05], [0.03, 0.03, 0.5], 0xc2552c);
        }
        for s in [-u + 0.4, u - 0.4] {
            self.hedge([s, -v + 0.4, s, v - 0.4], &[(from + 2.0, 2.0), (v - 1.2, 2.4)]);
        }
        self.prop("bench", -half + 1.0, from - 1.6, PI);
        for s in [-u + 2.0, u - 2.0] {
            if v - to > 2.4 {
                self.tree(s, v - 1.6);
            }
        }
    }

    fn tennis(&mut self) {
        let (u, v, single) = (11.89, 5.49, 4.12);
        let (field, ground) = [(0x47704f, 0x7b4c3c), (0x3f5f83, 0x4d7053), (0x9a5b3f, 0x9a5b3f)][(self.roll() * 2.99) as usize];
        self.surface(ground, 1);
        self.floor([-u, -v, u, v], UPON, field, 1);
        let y = |p: &mut Pen, r: [f32; 4]| p.floor(r, UPON, WHITE, 0);
        for s in [-v, -single, single, v] {
            y(self, [-u, s - 0.04, u, s + 0.04]);
        }
        for s in [-u, -6.4, 6.4, u] {
            let reach = if s.abs() > 7.0 { v } else { single };
            y(self, [s - 0.04, -reach, s + 0.04, reach]);
        }
        y(self, [-6.4, -0.04, 6.4, 0.04]);
        self.block([0.0, 0.17, 0.0], [0.05, 0.9, 2.0 * v + 1.6], 0x5a6266);
        self.thin([0.0, 1.05, 0.0], [0.07, 0.07, 2.0 * v + 1.6], WHITE);
        for s in [-v - 0.85, v + 0.85] {
            self.block([0.0, 0.1, s], [0.1, 1.05, 0.1], STEEL);
        }
        self.cage(0.3, [&[(-4.0, 2.4)], &[(4.0, 2.4)], &[], &[]]);
        self.prop("bench", -2.6, v + 2.3, 0.0);
        self.lamp(2.2, -v - 2.4, 1.0);
    }

    fn five(&mut self) {
        let (u, v) = (18.0, 9.5);
        self.surface(GRASS, 1);
        self.frame([-u, -v, u, v], 0.1, WHITE);
        self.paint([-0.05, -v, 0.05, v], WHITE);
        self.frame([-1.6, -1.6, 1.6, 1.6], 0.08, WHITE);
        for side in [-1.0f32, 1.0] {
            self.frame([(side * u).min(side * (u - 4.0)), -4.0, (side * u).max(side * (u - 4.0)), 4.0], 0.08, WHITE);
            for s in [-1.5, 1.5] {
                self.block([side * u, 0.1, s], [0.1, 2.0, 0.1], WHITE);
                self.block([side * (u + 0.45), 0.1, s], [0.9, 0.9, 0.06], 0x8a8f90);
            }
            self.block([side * u, 2.1, 0.0], [0.1, 0.1, 3.1], WHITE);
            self.block([side * (u + 0.9), 0.1, 0.0], [0.06, 0.9, 3.0], 0x8a8f90);
        }
        self.cage(0.4, [&[(-6.0, 3.0)], &[(6.0, 3.0)], &[], &[]]);
        self.lamp(-9.0, self.lot.deep / 2.0 - 1.0, -1.0);
        self.lamp(9.0, -self.lot.deep / 2.0 + 1.0, 1.0);
        self.prop("bench", 0.0, self.lot.deep / 2.0 - 1.1, 0.0);
    }

    fn lockups(&mut self) {
        const DEEP: f32 = 5.5;
        let (u, v) = (self.lot.wide / 2.0, self.lot.deep / 2.0);
        self.surface(WORN, 2);
        let wall = self.pick(&[0x9a7f6a, 0xa39c8c, 0x8d8a80, 0xa58a62]);
        let skin = if self.roll() < 0.5 { "block" } else { "stucco" };
        for (front, way) in [(true, 1.0f32), (false, -1.0)] {
            // In front there is the way in, between two halves of the row.
            let parts: &[(f32, f32)] = if front { &[(-u, -GATE / 2.0), (GATE / 2.0, u)] } else { &[(-u, u)] };
            for (from, to) in parts {
                let n = ((to - from) / 3.0 + 0.01) as usize;
                let from = if *from < 0.0 && front { to - n as f32 * 3.0 } else { *from };
                let middle = if front { -v + DEEP / 2.0 } else { v - DEEP / 2.0 };
                for (first, count) in (0..n).step_by(4).map(|i| (i, (n - i).min(4))) {
                    let long = count as f32 * 3.0;
                    let at = from + first as f32 * 3.0 + long / 2.0;
                    let high = 2.6 + 0.12 * (first / 4 % 2) as f32;
                    self.skinned([at, 0.1, middle], [long, high, DEEP], wall, skin);
                    self.skinned([at, high + 0.1, middle], [long + 0.1, 0.14, DEEP + 0.4], 0x5f6264, "membrane");
                    if front {
                        // The street sees their backs: a small barred window in each, and a pipe.
                        for i in 0..count {
                            let s = at - long / 2.0 + (i as f32 + 0.5) * 3.0;
                            self.thin([s, 1.7, -v - 0.02], [0.9, 0.45, 0.06], 0x26343b);
                            self.thin([s - 1.45, 0.1, -v - 0.06], [0.09, high, 0.09], 0x7d7a72);
                        }
                    }
                }
                for i in 0..n {
                    let s = from + (i as f32 + 0.5) * 3.0;
                    let door = self.pick(&[0x5a6f80, 0x7a4a3c, 0x4f6650, 0x9a9484, 0x8c7a4a, 0x606468]);
                    let face = middle + way * (DEEP / 2.0 + 0.03);
                    self.piece([s, 0.17, face], [2.4, 2.1, 0.07], [0.0; 2], door, 0, Some("boards"));
                    self.thin([s, 1.0, face + way * 0.05], [0.3, 0.06, 0.05], STEEL);
                }
            }
        }
        if self.roll() < 0.6 {
            self.pallets(u - 1.0, 0.8);
        }
        self.block([-u + 0.9, 0.1, v - DEEP - 0.7], [1.1, 1.25, 0.8], 0x46604c);
    }

    fn yard(&mut self) {
        let (u, v) = (self.lot.wide / 2.0, self.lot.deep / 2.0);
        let ground = self.pick(&[WORN, 0x7a766c, TAR]);
        self.surface(ground, 2);
        let sheet = self.pick(&[0x7b8488, 0x5d7568, 0x8a6a4c, 0x68707c]);
        self.round(0.2, [&[(0.0, GATE)], &[(u * 0.6, 1.6)], &[(-v + 3.0, 2.0)], &[(-v + 3.0, 2.0)]], |p, line, gaps| {
            p.fence(line, gaps, 2.1, sheet)
        });
        // The gate stands open.
        for side in [-1.0f32, 1.0] {
            self.skinned([side * (GATE / 2.0 + 0.1), 0.1, -v + 1.7], [0.08, 2.0, 2.8], sheet, "boards");
        }
        // Steel boxes along the back and down one side, two high here and there; the way out at the back stays free.
        let n = ((2.0 * u - 3.0) / 6.8) as usize;
        for i in 0..n {
            let s = -u + 4.4 + i as f32 * 6.8;
            if (s - u * 0.6).abs() < 4.2 || self.roll() < 0.2 {
                continue;
            }
            self.container(s, 0.17, v - 2.2, true);
            if self.roll() < 0.4 {
                self.container(s + 0.05, 2.77, v - 2.2, true);
            }
        }
        for i in 0..((2.0 * v - 11.0) / 6.8) as usize {
            if self.roll() < 0.75 {
                self.container(-u + 2.2, 0.17, v - 8.6 - i as f32 * 6.8, false);
            }
        }
        // Loose goods on the other side.
        for i in 0..5 {
            let b = -v + 5.0 + i as f32 * (2.0 * v - 10.0) / 5.0;
            match (self.roll() * 4.0) as u32 {
                0 => {}
                1 => {
                    for k in 0..3 {
                        self.piece([u - 2.4, 0.17 + k as f32 * 0.3, b], [3.2, 0.28, 0.3], [0.05 * k as f32, 0.0], 0x8f8a80, SOLID, None);
                    }
                }
                _ => {
                    self.pallets(u - 1.6, b);
                    self.pallets(u - 3.1, b + 0.2);
                }
            }
        }
        // An island of them in a wide yard, with lanes all round.
        if u > 15.0 {
            for s in [-3.1, 3.1] {
                if self.roll() < 0.8 {
                    self.container(s, 0.17, v - 10.6, true);
                }
            }
        }
        if v > 14.0 {
            self.skip(u * 0.35, -1.0);
        }
        // The keeper's hut beside the gate.
        self.hut(GATE / 2.0 + 3.6, -v + 2.2);
        self.lamp(-GATE / 2.0 - 0.8, -v + 0.8, 1.0);
    }
    fn hut(&mut self, u: f32, v: f32) {
        let colour = self.pick(&[0xb9b4a4, 0x8fa0a6, 0xa8a07a]);
        self.block([u, 0.1, v], [4.6, 2.5, 2.4], colour);
        self.block([u, 2.6, v], [4.8, 0.12, 2.6], 0x5f6264);
        self.thin([u - 1.3, 1.1, v + 1.22], [1.2, 0.9, 0.06], PANE);
        self.thin([u + 1.3, 0.17, v + 1.22], [0.9, 2.0, 0.06], 0x4c5a62);
    }

    fn lorries(&mut self) {
        let (u, v) = (self.lot.wide / 2.0, self.lot.deep / 2.0);
        self.surface(WORN, 2);
        let n = (2.0 * u / 4.0 + 0.01) as usize;
        let from = -(n as f32) * 2.0;
        for i in 0..=n {
            self.paint([from + i as f32 * 4.0 - 0.07, -v + 7.5, from + i as f32 * 4.0 + 0.07, v - 0.6], YELLOW);
        }
        for i in 0..n {
            let s = from + (i as f32 + 0.5) * 4.0;
            self.block([s, 0.1, v - 0.35], [2.6, 0.5, 0.4], STONE);
            let what = self.roll();
            if what < 0.42 {
                self.trailer(s, v - 7.8);
            } else if what < 0.52 {
                self.container(s, 0.17, v - 4.2, false);
            }
        }
        for s in [-u + 0.4, u - 0.4] {
            self.lamp(s, -v + 6.6, 1.0);
        }
    }
    /// A trailer without its lorry, its back at the back.
    fn trailer(&mut self, u: f32, v: f32) {
        let colour = self.pick(&[0xd2cfc4, 0x7f8f98, 0x9a5a48, 0x5f7a68, 0xb79a58]);
        self.block([u, 1.25, v], [2.55, 2.7, 13.6], colour);
        self.block([u, 0.95, v], [2.4, 0.3, 13.4], 0x3c4043);
        for (a, b) in [(-1.05, 2.6), (1.05, 2.6), (-1.05, 3.9), (1.05, 3.9), (-1.05, 5.2), (1.05, 5.2)] {
            self.block([u + a, 0.17, v + b], [0.36, 0.96, 0.96], 0x24262a);
        }
        for a in [-0.9, 0.9] {
            self.block([u + a, 0.17, v - 4.2], [0.14, 0.8, 0.14], STEEL);
        }
        self.thin([u, 1.4, v + 6.82], [0.05, 2.4, 0.04], 0x3c4043);
        self.thin([u, 0.75, v + 6.75], [2.4, 0.14, 0.1], 0xb8483a);
    }

    fn shop(&mut self) {
        let v = self.lot.deep / 2.0;
        self.surface(0xa9a293, 1);
        let wall = self.pick(&[0xc7a987, 0xb7bfb4, 0xc9b8a2, 0xa9b4bd]);
        let trim = self.pick(&[0x9a3f38, 0x2f6f73, 0x3b5a8c, 0x5d7a3f]);
        let (high, front) = (4.1, -v + 6.0);
        self.house([-7.0, front, 7.0, v - 1.0], high, wall, ROOF, "stucco");
        for s in [-4.4, 4.4] {
            self.thin([s, 0.55, front - 0.03], [4.0, 2.2, 0.1], PANE);
            self.thin([s, 0.35, front - 0.06], [4.2, 0.2, 0.16], trim);
        }
        self.thin([0.0, 0.17, front - 0.03], [2.0, 2.4, 0.1], 0x3d5568);
        self.thin([0.0, 0.17, front - 0.1], [0.08, 2.4, 0.08], trim);
        // The band over the windows, and the edge of the roof.
        self.thin([0.0, 3.35, front - 0.08], [13.6, 0.55, 0.12], trim);
        self.block([0.0, high + 0.35, front + 0.1], [14.4, 0.4, 0.25], trim);
        // The yard door behind, bins and the cold machine.
        self.thin([3.5, 0.17, v - 0.97], [1.0, 2.1, 0.08], 0x5a6066);
        for s in [-3.0, -1.6] {
            self.block([s, 0.1, v - 0.5], [1.1, 1.2, 0.7], 0x46604c);
        }
        self.block([5.8, 0.17, front - 0.6], [1.4, 0.95, 0.7], 0xd5d8d4);
        self.bed(-6.5, -v + 1.6, 2.6, 1.1);
        self.bed(6.5, -v + 1.6, 2.6, 1.1);
        // Hoops for bicycles.
        for i in 0..3 {
            self.block([-2.4 + i as f32 * 0.9, 0.1, -v + 1.4], [0.07, 0.85, 0.9], STEEL);
        }
        self.prop("bin", 2.2, front - 0.7, 0.0);
        self.prop("bench", 3.6, -v + 1.8, 0.0);
    }

    fn works(&mut self) {
        let (u, v) = (self.lot.wide / 2.0, self.lot.deep / 2.0);
        self.surface(WORN, 2);
        let wall = self.pick(&[0xa7b0b2, 0xb0a58d, 0x8f9d94, 0xa88f7c]);
        let skin = if self.roll() < 0.5 { "block" } else { "concrete" };
        let (front, back, high) = (v - 11.0, v - 0.6, 6.4);
        let (left, right) = (-u + 1.0, u - 1.0);
        self.house([left, front, right, back], high, wall, ROOF, skin);
        let doors = ((right - left - 6.0) / 5.5) as usize;
        for i in 0..doors {
            let s = left + 3.4 + i as f32 * 5.5;
            let colour = self.pick(&[0x4f6b7f, 0x8a4a3a, 0x6b7466, 0x9a8a52]);
            self.piece([s, 0.17, front - 0.04], [3.8, 4.0, 0.1], [0.0; 2], colour, 0, Some("boards"));
            self.thin([s, 4.2, front - 0.08], [4.2, 0.22, 0.2], STEEL);
            for e in [-2.1, 2.1] {
                self.block([s + e, 0.1, front - 0.45], [0.16, 0.95, 0.16], YELLOW);
            }
        }
        let office = right - 2.4;
        self.thin([office + 0.9, 0.17, front - 0.04], [1.0, 2.1, 0.08], 0x4c5a62);
        self.thin([office - 0.8, 1.2, front - 0.04], [1.6, 1.1, 0.08], PANE);
        self.thin([office, 3.8, front - 0.04], [3.2, 1.1, 0.08], PANE);
        // Panes under the roof, at the sides.
        for s in [left - 0.02, right + 0.02] {
            for k in 0..3 {
                self.thin([s, 4.4, front + 2.2 + k as f32 * 3.0], [0.08, 0.9, 2.0], PANE);
            }
        }
        for i in 0..3 {
            let s = left + 1.2 + i as f32 * 1.5;
            self.pallets(s, -v + 1.6);
        }
        self.block([right - 1.0, 0.1, -v + 2.0], [1.6, 1.3, 1.1], 0x46604c);
        self.lamp(GATE / 2.0 + 1.0, -v + 0.8, 1.0);
    }

    fn site(&mut self) {
        let (u, v) = (self.lot.wide / 2.0, self.lot.deep / 2.0);
        self.surface(0x8a7d68, 1);
        let board = self.pick(&[0x4f7086, 0x9a8a5a, 0x6f8068]);
        self.round(0.2, [&[(0.0, GATE)], &[(-u * 0.5, 1.6)], &[], &[]], |p, line, gaps| p.fence(line, gaps, 2.2, board));
        // The frame of a house: posts, two floors, the upper one half poured, and a way up.
        let (nu, nv) = (((2.0 * u - 13.0) / 5.0) as usize, 2);
        let (from, back) = (-u + 2.2, v - 2.0);
        let (long, deep) = (nu as f32 * 5.0, nv as f32 * 5.0);
        for (level, share) in [(0.17, 1.0), (3.37, 0.6)] {
            for i in 0..=nu {
                for j in 0..=nv {
                    if (i as f32) <= nu as f32 * share {
                        self.skinned([from + i as f32 * 5.0, level, back - j as f32 * 5.0], [0.4, 2.95, 0.4], STONE, "concrete");
                    }
                }
            }
            let w = long * share + 0.8;
            self.skinned([from - 0.4 + w / 2.0, level + 2.95, back - deep / 2.0], [w, 0.25, deep + 0.8], STONE, "concrete");
        }
        // Stairs as one ramp, up to the first floor beside the frame.
        let (rise, run) = (3.2f32, 6.4f32);
        let pitch = (rise / run).atan();
        let slope = (rise * rise + run * run).sqrt();
        let at = [from + long + 1.35, 0.17 + rise / 2.0 - 0.16, back - deep / 2.0];
        self.piece(at, [1.3, 0.16, slope], [0.0, -pitch], 0x8f8b80, SOLID, None);
        // Iron, bricks, sand, a mixer, a skip and the men's hut.
        for i in 0..3 {
            self.pallets(u - 1.8, -v + 6.0 + i as f32 * 2.0);
        }
        for (k, (w, high)) in [(3.6, 0.5), (2.4, 0.45), (1.2, 0.35)].into_iter().enumerate() {
            let y = 0.1 + [0.0, 0.5, 0.95][k];
            self.piece([u - 3.0, y, v - 3.2], [w, high, w * 0.8], [0.4 * k as f32, 0.0], 0xc2a878, SOLID, None);
        }
        self.block([-GATE / 2.0 - 1.6, 0.1, -v + 5.6], [0.9, 0.7, 0.9], YELLOW);
        self.piece([-GATE / 2.0 - 1.6, 0.8, -v + 5.6], [0.8, 0.8, 0.8], [0.6, 0.0], 0x77746c, SOLID, None);
        self.hut(-u + 3.4, -v + 2.0);
        self.skip(GATE / 2.0 + 3.4, -v + 1.6);
        self.lamp(GATE / 2.0 + 0.8, -v + 0.8, 1.0);
    }

    fn play(&mut self) {
        let (u, v) = (self.lot.wide / 2.0, self.lot.deep / 2.0);
        self.surface(GRASS, 1);
        let ground = self.pick(&[0xa4664a, 0x4f7f8a, 0x7a8a52]);
        self.floor([-u + 1.6, -v + 1.6, u - 1.6, v - 1.6], UPON, ground, 1);
        let rail = self.pick(&[0xc9a43c, 0x4a7a9a, 0xa8503c]);
        self.round(0.4, [&[(0.0, 2.6)], &[(0.0, 2.6)], &[], &[]], |p, line, gaps| p.fence(line, gaps, 0.8, rail));
        // Swings.
        let (a, b) = (-u + 5.0, v - 4.0);
        for s in [-2.2, 2.2] {
            self.block([a + s, 0.1, b], [0.12, 2.4, 0.12], rail);
            self.block([a + s, 0.1, b], [0.1, 0.12, 1.4], rail);
        }
        self.block([a, 2.38, b], [4.6, 0.1, 0.1], rail);
        for s in [-1.0, 1.0] {
            for e in [-0.22, 0.22] {
                self.thin([a + s + e, 0.65, b], [0.025, 1.75, 0.025], STEEL);
            }
            self.thin([a + s, 0.6, b], [0.5, 0.05, 0.22], 0x2c2e31);
        }
        // A tower with a slide.
        let (a, b) = (u - 4.0, v - 4.2);
        for (x, z) in [(-0.7, -0.7), (0.7, -0.7), (-0.7, 0.7), (0.7, 0.7)] {
            self.block([a + x, 0.1, b + z], [0.12, 2.9, 0.12], WOOD);
        }
        self.skinned([a, 1.4, b], [1.5, 0.12, 1.5], WOOD, "boards");
        self.skinned([a, 3.0, b], [1.8, 0.12, 1.8], rail, "boards");
        let (rise, run) = (1.3f32, 2.4f32);
        self.piece(
            [a, 0.78, b - 0.8 - run / 2.0],
            [0.6, 0.08, (rise * rise + run * run).sqrt()],
            [0.0, -(rise / run).atan()],
            0xc9ccc8,
            SOLID,
            None,
        );
        // Sand between four boards.
        let (a, b) = (-u + 4.4, -v + 4.2);
        for (x, z, w, d) in [(0.0, -1.5, 3.2, 0.2), (0.0, 1.5, 3.2, 0.2), (-1.5, 0.0, 0.2, 2.8), (1.5, 0.0, 0.2, 2.8)] {
            self.block([a + x, 0.1, b + z], [w, 0.34, d], WOOD);
        }
        self.thin([a, 0.1, b], [2.8, 0.2, 2.8], 0xd0b98a);
        // Things to climb and to rock on.
        let b = -v + 4.0;
        self.block([u - 4.6, 0.1, b], [0.9, 0.5, 0.9], rail);
        self.block([u - 3.6, 0.1, b + 0.4], [0.9, 0.95, 0.9], 0xc9c3b0);
        self.block([u - 4.6, 0.1, b + 1.2], [0.7, 0.7, 0.7], 0x4a7a9a);
        self.prop("bench", 0.6 - u * 0.3, 0.0, 0.0);
        self.tree(-u + 1.2, -v + 1.3);
        self.tree(u - 1.2, -v + 1.3);
        self.tree(u - 1.2, v - 1.3);
    }

    fn plots(&mut self) {
        let (u, v) = (self.lot.wide / 2.0, self.lot.deep / 2.0);
        self.surface(0xa89a7e, 1);
        self.round(0.4, [&[(0.0, 3.0)], &[(0.0, 3.0)], &[(0.0, 2.0)], &[(0.0, 2.0)]], |p, line, gaps| p.hedge(line, gaps));
        // Beds in rows on both sides of the middle path; a shed in every fourth place.
        let (nu, nv) = (((u - 2.6) / 4.2).max(1.0) as usize, ((2.0 * v - 2.4) / 3.0) as usize);
        for j in 0..nv {
            let b = -v + 2.7 + j as f32 * (2.0 * v - 2.4) / nv as f32;
            for i in 0..2 * nu {
                let side = if i % 2 == 0 { -1.0 } else { 1.0 };
                let a = side * (1.6 + 1.6 + (i / 2) as f32 * 4.2);
                let what = self.roll();
                if what < 0.12 {
                    let colour = self.pick(&[WOOD, 0x5f7466, 0x7a5a48]);
                    self.skinned([a, 0.1, b], [2.2, 2.1, 1.7], colour, "boards");
                    self.block([a, 2.2, b], [2.5, 0.1, 2.0], 0x4d5154);
                    self.thin([a, 0.17, b - 0.87], [0.8, 1.8, 0.05], 0x4c4238);
                } else if what < 0.9 {
                    self.skinned([a, 0.1, b], [3.0, 0.4, 1.3], WOOD, "boards");
                    let (green, high) = (self.pick(&[0x5b7f4a, 0x7a9a4e, 0x8a7a3e, 0x4d724d]), self.between(0.08, 0.6));
                    self.piece([a, 0.5, b], [2.8, high, 0.95], [0.0; 2], green, 0, Some("leaf"));
                    if what < 0.3 {
                        self.thin([a, 0.5 + high, b], [2.4, 0.08, 0.5], 0xb4483a);
                    }
                }
            }
        }
        self.prop("bench", 0.0, 0.2, 0.0);
        self.block([1.0, 0.1, -v + 1.4], [0.6, 0.9, 0.6], 0x3f6078);
    }

    fn garden(&mut self) {
        let (u, v) = (self.lot.wide / 2.0, self.lot.deep / 2.0);
        self.surface(GRASS, 1);
        self.floor([-1.1, -v, 1.1, v], UPON, PATH, 1);
        for s in [-u + 0.4, u - 0.4] {
            self.hedge([s, -v + 0.4, s, v - 0.4], &[(0.0, 2.4)]);
        }
        let n = (v / 4.5) as usize;
        for i in 0..2 * n {
            let side = if i % 2 == 0 { -1.0 } else { 1.0 };
            let b = -v + (i as f32 + 0.5) * v / n as f32;
            match (self.roll() * 5.0) as u32 {
                0 => self.bed(side * u * 0.55, b, 2.6, 1.2),
                1 => self.prop("bench", side * 1.7, b, side * FRAC_PI_2),
                _ => self.tree(side * u * 0.58, b),
            }
        }
    }

    /// Into the tile that holds each part, or all into the one that holds `whole`.
    fn into_tiles(self, tiles: &mut [Tile], whole: Option<[f32; 2]>) {
        let find = |x: f32, z: f32| {
            let [x, z] = whole.unwrap_or([x, z]);
            tiles.iter().position(|t| (t.bounds.min_x..t.bounds.max_x).contains(&x) && (t.bounds.min_z..t.bounds.max_z).contains(&z))
        };
        let boxes: Vec<_> = self.boxes.into_iter().filter_map(|b| Some((find(b.0.centre[0], b.0.centre[2])?, b))).collect();
        let flats: Vec<_> = self.flats.into_iter().filter_map(|f| Some((find(f.x, f.z)?, f))).collect();
        let trees: Vec<_> = self.trees.into_iter().filter_map(|t| Some((find(t.x, t.z)?, t))).collect();
        let props: Vec<_> = self.props.into_iter().filter_map(|p| Some((find(p.x, p.z)?, p))).collect();
        let lamps: Vec<_> = self.lamps.into_iter().filter_map(|l| Some((find(l.x, l.z)?, l))).collect();
        for (t, (mut b, skin)) in boxes {
            let facades = &mut tiles[t].facades;
            if let Some(skin) = skin {
                let known = facades.iter().position(|f| f.layer == skin && f.roof.as_deref() == Some("membrane"));
                b.facade = known.unwrap_or_else(|| {
                    facades.push(Facade { layer: skin.into(), roof: Some("membrane".into()) });
                    facades.len() - 1
                }) as i32;
            }
            tiles[t].boxes.push(b);
        }
        flats.into_iter().for_each(|(t, f)| tiles[t].flats.push(f));
        trees.into_iter().for_each(|(t, f)| tiles[t].trees.push(f));
        props.into_iter().for_each(|(t, f)| tiles[t].props.push(f));
        lamps.into_iter().for_each(|(t, f)| tiles[t].lamps.push(f));
    }
}

fn build(lot: &Lot) -> Pen {
    let mut p = Pen::new(lot);
    match lot.kind {
        Cars => p.cars(),
        Park => p.park(),
        Grove => p.grove(),
        Hoops => p.hoops(),
        HalfCourt => p.half_court(),
        Tennis => p.tennis(),
        Five => p.five(),
        Lockups => p.lockups(),
        Yard => p.yard(),
        Lorries => p.lorries(),
        Shop => p.shop(),
        Works => p.works(),
        Site => p.site(),
        Play => p.play(),
        Plots => p.plots(),
        Garden => p.garden(),
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::export::Bounds;
    use glam::Vec2;

    fn gap(a: &Lot, b: &Lot) -> f32 {
        let ([ax0, az0, ax1, az1], [bx0, bz0, bx1, bz1]) = (a.rect(), b.rect());
        Vec2::new((ax0 - bx1).max(bx0 - ax1).max(0.0), (az0 - bz1).max(bz0 - az1).max(0.0)).length()
    }

    #[test]
    fn every_line_is_a_lot_and_no_two_of_a_kind_are_neighbours() {
        let lots = lots();
        assert_eq!(lots.len(), include_str!("lots.txt").lines().filter(|l| !l.starts_with('#') && !l.is_empty()).count());
        assert!(lots.len() > 150);
        for (i, a) in lots.iter().enumerate() {
            for b in &lots[..i] {
                let far = gap(a, b);
                assert!(far > 2.9 && (a.kind != b.kind || far > 29.0), "{a:?} and {b:?}: {far}");
            }
        }
        for (_, kind) in NAMES {
            assert!(lots.iter().any(|l| l.kind == kind), "nowhere: {kind:?}");
        }
    }

    #[test]
    fn a_lot_is_always_the_same_and_keeps_to_its_ground() {
        for lot in lots() {
            let (p, again) = (build(&lot), build(&lot));
            let centres = |p: &Pen| p.boxes.iter().map(|b| (b.0.centre, b.0.size, b.0.colour)).collect::<Vec<_>>();
            assert_eq!(centres(&p), centres(&again));
            let [x0, z0, x1, z1] = lot.rect();
            let inside = |[x, z]: [f32; 2], what: &str| {
                let over = (x0 - x).max(x - x1).max(z0 - z).max(z - z1);
                assert!(over < 0.1, "{lot:?}: {what} at {x} {z}, {over} m outside");
            };
            for (b, _) in &p.boxes {
                assert!(b.size.iter().all(|s| *s > 0.0) && b.centre[1] - b.size[1] / 2.0 > -0.6 && b.centre[1] < 9.0, "{lot:?}: {b:?}");
                inside([b.centre[0], b.centre[2]], "a box");
                if b.flags & SOLID != 0 && b.yaw == 0.0 {
                    inside([b.centre[0] - b.size[0] / 2.0 + 0.3, b.centre[2] - b.size[2] / 2.0 + 0.3], "the edge of a box");
                    inside([b.centre[0] + b.size[0] / 2.0 - 0.3, b.centre[2] + b.size[2] / 2.0 - 0.3], "the edge of a box");
                }
            }
            p.trees.iter().for_each(|t| inside([t.x, t.z], "a tree"));
            p.props.iter().for_each(|t| inside([t.x, t.z], "a bench or bin"));
            p.lamps.iter().for_each(|t| inside([t.x, t.z], "a lamp"));
        }
    }

    /// The longest and widest car that parks, 1.95 by 5.6 m, 0.12 m aside and 0.05 askew as `oc_economy::parking::plan` may put it,
    /// stands in every bay and touches nothing.
    #[test]
    fn one_knows_what_lies_before_a_gate() {
        for turn in 0..4 {
            let lot = Lot { kind: Cars, x: 241.0, z: 219.0, wide: 38.0, deep: 33.0, turn, drive: 0.8 };
            let [aside, out] = lot.before(lot.at(2.5, -16.5 - 5.0));
            assert!((aside - 2.5).abs() < 1e-3 && (out - 5.0).abs() < 1e-3, "{turn}: {aside} {out}");
        }
    }

    #[test]
    fn what_stands_in_a_gate_moves_beside_it() {
        for turn in 0..4 {
            let lot = Lot { kind: Cars, x: 30.0, z: 30.0, wide: 20.0, deep: 18.0, turn, drive: 0.8 };
            let on = |u: f32, out: f32| lot.at(u, -9.0 - out);
            let tree = |[x, z]: [f32; 2]| Tree { x, z, scale: 2.0, yaw: 0.0, species: 0, crown: 0 };
            let prop = |kind: &str, [x, z]: [f32; 2]| Prop { kind: kind.into(), x, y: 0.0, z, yaw: 0.0 };
            let [x, z] = on(0.4, 4.0);
            let mut tiles = [Tile {
                key: "t".into(),
                bounds: Bounds { min_x: 0.0, min_z: 0.0, max_x: 60.0, max_z: 60.0 },
                roads: Vec::new(),
                slabs: Vec::new(),
                flats: Vec::new(),
                boxes: Vec::new(),
                houses: Vec::new(),
                known: Vec::new(),
                // One in the way, one well beside it, one on the lot itself.
                trees: vec![tree(on(1.0, 4.2)), tree(on(9.0, 4.2)), tree(on(0.0, -3.0))],
                facades: Vec::new(),
                sites: 0,
                props: vec![prop("lamp", [x, z]), prop("bench", on(-2.0, 3.5))],
                lamps: vec![Lamp { x, z, bulb: [x + 1.0, 5.3, z] }],
                signal_poles: Vec::new(),
            }];
            clear_gates(&mut tiles, &[lot]);
            let t = &tiles[0];
            let moved: Vec<[f32; 2]> = [&t.trees[0]].map(|t| [t.x, t.z]).into_iter().chain(t.props.iter().map(|p| [p.x, p.z])).collect();
            for (i, p) in moved.iter().enumerate() {
                let [aside, out] = lot.before(*p);
                assert!((GATE_CLEAR..7.5).contains(&aside.abs()) && (3.0..4.5).contains(&out), "{turn}: {i} at {aside} {out}");
                let near = |q: &[f32; 2]| (p[0] - q[0]).hypot(p[1] - q[1]) < 1.4;
                assert_eq!(moved.iter().filter(|q| near(q)).count(), 1, "{turn}: {moved:?}");
            }
            // What was not in the way stays, and a lamp takes its light along.
            assert_eq!([[t.trees[1].x, t.trees[1].z], [t.trees[2].x, t.trees[2].z]], [on(9.0, 4.2), on(0.0, -3.0)]);
            let l = &t.lamps[0];
            assert_eq!([l.x, l.z], [t.props[0].x, t.props[0].z]);
            assert!((l.bulb[0] - l.x - 1.0).abs() < 1e-3 && (l.bulb[2] - l.z).abs() < 1e-3);
        }
    }

    #[test]
    fn cars_fit_their_bays() {
        for lot in lots().into_iter().filter(|l| l.kind == Cars) {
            let (p, bays) = (build(&lot), lot.bays());
            assert!(bays.len() >= 8, "{lot:?}: {}", bays.len());
            for (i, (at, yaw)) in bays.iter().enumerate() {
                let along = Vec2::new(yaw.sin(), yaw.cos());
                assert!(along.x.abs().min(along.y.abs()) < 1e-3);
                let half = along.abs() * 2.846 + Vec2::new(along.y, along.x).abs() * 1.235;
                let off = |x: f32, z: f32| (Vec2::new(x, z) - Vec2::from(*at)).abs();
                for (b, _) in p.boxes.iter().filter(|b| b.0.flags & SOLID != 0) {
                    let over = off(b.centre[0], b.centre[2]) - half - Vec2::new(b.size[0], b.size[2]) / 2.0;
                    assert!(over.max_element() > 0.0, "{lot:?}: {b:?} stands in bay {at:?}");
                }
                let posts = p.trees.iter().map(|t| (t.x, t.z)).chain(p.lamps.iter().map(|t| (t.x, t.z)));
                for (x, z) in posts {
                    assert!((off(x, z) - half - 0.24).max_element() > 0.0, "{lot:?}: a post at {x} {z} stands in bay {at:?}");
                }
                for (other, _) in &bays[..i] {
                    assert!((off(other[0], other[1]) - 2.0 * half).max_element() > 0.0, "{lot:?}: {at:?} and {other:?}");
                }
            }
        }
    }

    /// Whoever keeps to the middle of a path meets nothing, but for the trees and stones of a wood.
    #[test]
    fn the_ways_on_foot_are_free() {
        let mut kinds = Vec::new();
        for lot in lots() {
            let Some(walk) = walk(&lot) else { continue };
            kinds.push(lot.kind);
            let ([x0, z0, x1, z1], p) = (lot.rect(), build(&lot));
            assert!(walk.places.iter().all(|[x, z]| (x0 - 0.01..x1 + 0.01).contains(x) && (z0 - 0.01..z1 + 0.01).contains(z)), "{lot:?}");
            for (mouth, out) in &walk.mouths {
                let [x, z] = [0, 1].map(|i| walk.places[*mouth][i] + out[i]);
                assert!(x < x0 || x > x1 || z < z0 || z > z1, "{lot:?}: the way out leads in");
                assert!(walk.ways.iter().any(|w| w.0 == *mouth || w.1 == *mouth), "{lot:?}");
            }
            for &(a, b) in walk.ways.iter().filter(|_| lot.kind != Grove) {
                let (a, b) = (Vec2::from(walk.places[a]), Vec2::from(walk.places[b]));
                for at in (0..=40).map(|i| a.lerp(b, i as f32 / 40.0)) {
                    let boxes = p.boxes.iter().filter(|b| b.0.flags & SOLID != 0 && b.0.centre[1] - b.0.size[1] / 2.0 < 1.8);
                    let boxes = boxes.map(|(b, _)| (Vec2::new(b.centre[0], b.centre[2]), Vec2::new(b.size[0], b.size[2]) / 2.0, b.yaw));
                    let posts = p.trees.iter().map(|t| (t.x, t.z)).chain(p.lamps.iter().map(|t| (t.x, t.z)));
                    for (middle, half, yaw) in boxes.chain(posts.map(|(x, z)| (Vec2::new(x, z), Vec2::splat(0.17), 0.0))) {
                        let to = Vec2::from_angle(yaw).rotate(at - middle).abs() - half;
                        assert!(to.max(Vec2::ZERO).length() > 0.3, "{lot:?}: at {at} one stands in what is at {middle}");
                    }
                }
            }
        }
        for kind in [Park, Grove, Garden, Cars] {
            assert!(kinds.iter().filter(|k| **k == kind).count() > 5, "{kind:?}");
        }
    }

    /// The Amiga and whoever else is short of memory may leave it out with `City::read_bare`; this is what it costs the others.
    #[test]
    fn it_all_takes_less_than_three_megabytes() {
        let all: Vec<Pen> = lots().iter().map(build).collect();
        let sum = |f: fn(&Pen) -> usize| all.iter().map(f).sum::<usize>();
        let solids = sum(|p| p.boxes.iter().filter(|b| b.0.flags & SOLID != 0).count() + p.trees.len() + p.props.len() + p.lamps.len());
        let city = sum(|p| p.boxes.len()) * size_of::<BoxRow>()
            + sum(|p| p.flats.len()) * size_of::<Flat>()
            + sum(|p| p.trees.len()) * size_of::<Tree>()
            + sum(|p| p.props.len()) * (size_of::<Prop>() + 8)
            + sum(|p| p.lamps.len()) * size_of::<Lamp>();
        // Each solid is in a list, and in about two squares of the grid.
        let world = solids * (size_of::<crate::collide::Obb>() + 8);
        println!("{} lots, {city} bytes in the city, {world} in the solids", all.len());
        assert!(city + world < 3_000_000, "{city} and {world}");
    }

    #[test]
    fn a_bought_lot_left_bare_gets_nothing_and_nothing_else_changes() {
        let dir = crate::export::folder();
        if !dir.join("layout.json").exists() {
            println!("no city export at {}; skipping", dir.display());
            return;
        }
        let read = || crate::export::City::read_bare(&dir).expect("the city reads");
        let boxes = |city: &crate::export::City| city.tiles.iter().map(|t| t.boxes.len()).sum::<usize>();
        let is_plot = |l: &Lot| matches!(l.kind, Site) && l.x == 36.0 && l.z == 221.0;
        assert!(lots().iter().any(is_plot), "the cellar street plot is a lot");

        let mut all = read();
        fill(&mut all);
        let mut same = read();
        fill_except(&mut same, |_| false);
        assert_eq!(boxes(&same), boxes(&all), "with no lot empty, fill_except is fill");

        let mut bare = read();
        fill_except(&mut bare, is_plot);
        assert!(boxes(&bare) < boxes(&all), "the bare plot has fewer boxes than a built one");

        let mut none = read();
        fill_except(&mut none, |_| true);
        assert!(boxes(&none) <= boxes(&bare), "more bare lots, no more boxes");
    }
}
