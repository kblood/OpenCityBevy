//! Where animals are found, looked up once when the city is there: trunks, garden walls, bins, alleys, walls under lamps, flowers
//! on the verges, the lake's bank; and by the kind of ground, the open country and the wetland.

use crate::creature::{Kind, ahead, flat, free, left, lift, luck_of};
use glam::{Vec2, Vec3};
use oc_city::{
    collide::{LAKE, LAND, World},
    export::{City, SOLID},
    graph::Anchor,
};
use std::{collections::BTreeMap, f32::consts::PI};

const ALLEY: u8 = 4;
/// Flat pieces of this kind and colour are grass along the pavements.
const VERGE: (u8, u32) = (1, 0x6f8a52);
/// The edge of the city, where the open country begins.
pub const CITY: f32 = 620.0;
/// Ground of others in the open country: the airfield, the farm, the horses and the zoo, with room to spare.
const TAKEN: [[f32; 4]; 4] =
    [[-995.0, -280.0, -710.0, 280.0], [-1030.0, 300.0, -670.0, 650.0], [-1030.0, 640.0, -670.0, 930.0], [-450.0, -990.0, -90.0, -620.0]];
/// The wetland, least and greatest corner, and a place in its lagoon by which one knows that it is there.
pub const MARSH: (Vec2, Vec2) = (Vec2::new(84.0, -1000.0), Vec2::new(659.0, -700.0));
const LAGOON: Vec2 = Vec2::new(262.0, -845.0);
/// The ways from the north avenue into the wetland and to its camp: nobody lives on them, but some cross.
const ROAD: [Vec2; 8] = [
    Vec2::new(0.0, -611.0),
    Vec2::new(0.0, -672.0),
    Vec2::new(14.0, -706.0),
    Vec2::new(44.0, -730.0),
    Vec2::new(90.0, -742.0),
    Vec2::new(150.0, -748.0),
    Vec2::new(205.0, -768.0),
    Vec2::new(205.0, -815.0),
];
const TRACK: [Vec2; 5] =
    [Vec2::new(90.0, -742.0), Vec2::new(104.0, -800.0), Vec2::new(110.0, -860.0), Vec2::new(128.0, -915.0), Vec2::new(150.0, -935.0)];
/// Where in the park lake the otters play, from its middle: near the northern bank, where the ranger's camera reaches them.
const PLAY: Vec2 = Vec2::new(-52.0, -19.0);
/// The middle of the outer streets.
const RING: f32 = 600.0;
/// One piece of open country, with room for one kind of animal.
const LOT: f32 = 90.0;

/// Things by place.
#[derive(Clone, Debug)]
pub struct Field<T> {
    cells: BTreeMap<(i32, i32), Vec<(Vec2, T)>>,
}
impl<T> Default for Field<T> {
    fn default() -> Field<T> {
        Field { cells: BTreeMap::new() }
    }
}
impl<T: Copy> Field<T> {
    const CELL: f32 = 40.0;
    pub fn put(&mut self, at: Vec2, thing: T) {
        let key = (at / Self::CELL).floor().as_ivec2();
        self.cells.entry((key.x, key.y)).or_default().push((at, thing));
    }
    /// All within a distance, always in the same order.
    pub fn around(&self, at: Vec2, reach: f32) -> impl Iterator<Item = (Vec2, T)> {
        let (low, high) = (((at - reach) / Self::CELL).floor().as_ivec2(), ((at + reach) / Self::CELL).floor().as_ivec2());
        let cells = (low.x..=high.x).flat_map(move |x| (low.y..=high.y).map(move |y| (x, y)));
        cells
            .filter_map(|c| self.cells.get(&c))
            .flatten()
            .filter(move |(p, _)| p.distance_squared(at) < reach * reach)
            .map(|(p, t)| (*p, *t))
    }
    pub fn nearest(&self, at: Vec2, reach: f32) -> Option<(Vec2, T)> {
        self.around(at, reach).min_by(|a, b| a.0.distance_squared(at).total_cmp(&b.0.distance_squared(at)))
    }
    pub fn len(&self) -> usize {
        self.cells.values().map(Vec::len).sum()
    }
    pub fn is_empty(&self) -> bool {
        self.cells.is_empty()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tree {
    pub foot: Vec3,
    /// Of its trunk, half way up to the leaves.
    pub radius: f32,
    /// So high up somebody small is hidden by the leaves.
    pub crown: f32,
}
impl Tree {
    /// A place on the bark, on the side this angle looks to.
    pub fn bark(&self, angle: f32, high: f32) -> Vec3 {
        // It is drawn thicker at the foot, and with five flat sides.
        let thick = 1.15 - 0.4 * (high / self.crown).clamp(0.0, 1.0);
        self.foot + lift(ahead(angle) * self.radius * thick, high)
    }
}

/// A line to run along: the top of a garden wall, or the foot of a house in an alley.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    pub a: Vec3,
    pub b: Vec3,
}
impl Line {
    pub fn long(&self) -> f32 {
        self.a.distance(self.b)
    }
    pub fn at(&self, t: f32) -> Vec3 {
        self.a.lerp(self.b, t)
    }
    /// The share of the way where it is nearest to a place.
    pub fn nearest(&self, p: Vec2) -> f32 {
        let way = flat(self.b - self.a);
        ((p - flat(self.a)).dot(way) / way.length_squared().max(1e-6)).clamp(0.0, 1.0)
    }
}

/// A home in the open country or the wetland.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Site {
    pub id: u32,
    pub kind: Kind,
    pub at: Vec2,
    /// They stay so near to it.
    pub range: f32,
    /// The place on a road they now and then cross.
    pub road: Option<Vec2>,
}

/// A room one can go into from the street, for the snake that did so.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shop {
    pub door: Vec3,
    /// Out of the door.
    pub out: Vec2,
    /// Before the house, where somebody can wait.
    pub stand: Vec3,
    /// Three places on the floor.
    pub floor: [Vec3; 3],
}

#[derive(Clone, Debug, Default)]
pub struct Places {
    pub trees: Field<Tree>,
    pub walls: Field<Line>,
    pub alleys: Field<Line>,
    /// The lids of the bins.
    pub bins: Field<Vec3>,
    /// Places on house walls near a lamp, with the yaw that looks at the wall.
    pub lit: Field<(Vec3, f32)>,
    /// Grass with flowers, wet after rain.
    pub flowers: Field<Vec3>,
    /// The bank of the lake and of the wetland's channels.
    pub banks: Field<Vec3>,
    pub sites: Field<Site>,
    /// High grass to hide in.
    pub tufts: Field<Vec3>,
    pub shops: Vec<Shop>,
    /// The streets: the lowest and the highest corner of each.
    pub roads: Vec<(Vec2, Vec2)>,
    /// Whether the wetland is there.
    pub marsh: bool,
}

pub fn inside(p: Vec2, (low, high): (Vec2, Vec2), room: f32) -> bool {
    p.cmpgt(low - room).all() && p.cmplt(high + room).all()
}

/// The nearest place on some lines of points.
fn nearest_on(lines: &[&[Vec2]], p: Vec2) -> Vec2 {
    let pieces = lines.iter().flat_map(|l| l.windows(2)).map(|w| {
        let way = w[1] - w[0];
        w[0] + way * ((p - w[0]).dot(way) / way.length_squared().max(1e-6)).clamp(0.0, 1.0)
    });
    pieces.min_by(|a, b| a.distance_squared(p).total_cmp(&b.distance_squared(p))).unwrap_or(p)
}
/// How far a place is from a line of points.
pub fn off(points: &[Vec2], p: Vec2) -> f32 {
    nearest_on(&[points], p).distance(p)
}

/// Level, dry ground under the open sky with nothing on it.
fn meadow(solids: &World, p: Vec2, room: f32) -> bool {
    let points = [Vec2::ZERO, Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y].map(|d| p + d * room);
    points.iter().all(|q| {
        let y = solids.ground(*q, 0.6, 0.0);
        y.abs() < 0.2 && solids.walks(*q, 1.0) && free(solids, *q, y, 0.8) && solids.ceiling(*q, y + 0.5).is_infinite()
    })
}

/// The entry of a table of shares into which a roll falls.
fn mine(table: &[(f32, Kind)], mut roll: f32) -> Option<Kind> {
    let found = table.iter().find(|(share, _)| {
        roll -= share;
        roll < 0.0
    });
    found.map(|t| t.1)
}

/// Who lives in a lot of the open country, by what is near.
fn dweller(at: Vec2) -> Option<Kind> {
    let mut luck = luck_of(at, 0x51DE);
    let edge = at.abs().max_element() - CITY;
    let wet = inside(at, MARSH, 260.0);
    let roll = luck.unit();
    if wet {
        mine(&[(0.2, Kind::Boar), (0.14, Kind::Armadillo), (0.12, Kind::Deer), (0.1, Kind::Snake), (0.1, Kind::Rabbit)], roll)
    } else if edge < 130.0 {
        // By the last houses.
        mine(&[(0.24, Kind::Rabbit), (0.16, Kind::Fox), (0.12, Kind::Armadillo), (0.1, Kind::Deer), (0.05, Kind::Snake)], roll)
    } else {
        mine(&[(0.24, Kind::Deer), (0.12, Kind::Pony), (0.12, Kind::Rabbit), (0.09, Kind::Fox), (0.08, Kind::Boar)], roll)
    }
}

/// The wetland's own: who, where and how far about.
const MARSH_SITES: [(Kind, f32, f32, f32); 16] = [
    (Kind::Bear, 143.0, -921.0, 13.0),
    (Kind::Boar, 152.0, -850.0, 14.0),
    (Kind::Boar, 520.0, -965.0, 14.0),
    (Kind::Deer, 350.0, -928.0, 14.0),
    (Kind::Deer, 552.0, -752.0, 14.0),
    (Kind::Deer, 470.0, -738.0, 15.0),
    (Kind::Rabbit, 222.0, -754.0, 7.0),
    (Kind::Armadillo, 112.0, -884.0, 9.0),
    (Kind::Armadillo, 610.0, -800.0, 12.0),
    (Kind::Fox, 205.0, -812.0, 14.0),
    (Kind::Otter, 330.0, -965.0, 9.0),
    (Kind::Otter, 250.0, -955.0, 9.0),
    (Kind::Otter, 262.0, -845.0, 15.0),
    // At the edge of the way.
    (Kind::Snake, 106.4, -800.2, 1.6),
    (Kind::Snake, 60.9, -730.7, 2.0),
    (Kind::Snake, 177.2, -754.1, 2.0),
];

/// Game round the hunters' lodge west of the wetland, within a walk of its high seats.
const HUNTING: [(Kind, f32, f32, f32); 5] = [
    (Kind::Rabbit, 6.0, -806.0, 9.0),
    (Kind::Deer, 8.0, -886.0, 16.0),
    (Kind::Boar, 44.0, -968.0, 14.0),
    (Kind::Deer, -52.0, -1010.0, 18.0),
    (Kind::Boar, -30.0, -1110.0, 16.0),
];

impl Places {
    pub fn on_road(&self, p: Vec2) -> bool {
        self.roads.iter().any(|r| inside(p, *r, 0.6))
    }
    /// Whether somebody who crouches here is hidden by high grass.
    pub fn cover(&self, p: Vec2) -> bool {
        self.tufts.around(p, 1.5).next().is_some()
    }

    pub fn find(city: &City, solids: &World, anchors: &[Anchor]) -> Places {
        let mut out = Places { marsh: solids.ground(LAGOON, 1.0, 0.0) < -1.0, ..Places::default() };
        for t in &city.tiles {
            out.roads.extend(t.roads.iter().filter(|r| r.kind != ALLEY).map(|r| (Vec2::new(r.x0, r.z0), Vec2::new(r.x1, r.z1))));
        }
        for t in &city.tiles {
            for tree in &t.trees {
                let p = Vec2::new(tree.x, tree.z);
                let foot = lift(p, solids.ground(p + Vec2::X * 0.4, 0.5, 0.0));
                out.trees.put(p, Tree { foot, radius: 0.09 + 0.05 * tree.scale, crown: 2.2 * tree.scale });
            }
            for b in t.props.iter().filter(|p| p.kind == "bin") {
                out.bins.put(Vec2::new(b.x, b.z), Vec3::new(b.x, b.y + 0.95, b.z));
            }
            for f in t.flats.iter().filter(|f| (f.kind, f.colour) == VERGE) {
                let (middle, size) = (Vec2::new(f.x, f.z), Vec2::new(f.width, f.depth));
                let way = if size.x > size.y { Vec2::X } else { Vec2::Y };
                let long = size.dot(way);
                for i in 0..(long / 16.0).ceil() as i32 {
                    let at = middle + way * (16.0 * (i as f32 + 0.5) - long / 2.0).clamp(1.0 - long / 2.0, long / 2.0 - 1.0);
                    out.flowers.put(at, lift(at, f.y));
                }
            }
            for l in &t.lamps {
                out.light(solids, Vec2::new(l.x, l.z));
            }
            for r in t.roads.iter().filter(|r| r.kind == ALLEY) {
                out.alley(solids, Vec2::new(r.x0, r.z0), Vec2::new(r.x1, r.z1));
            }
            for b in t.boxes.iter().filter(|b| b.flags & SOLID != 0 && b.pitch == 0.0) {
                let (size, middle) = (Vec3::from(b.size), Vec3::from(b.centre));
                let top = middle + Vec3::Y * (size.y / 2.0);
                let (thin, long) = (size.x.min(size.z), size.x.max(size.z));
                let low = (0.8..2.7).contains(&top.y) && middle.y - size.y / 2.0 < 0.5;
                if low && (0.1..0.7).contains(&thin) && long > 2.6 {
                    let way = if size.x > size.z { left(ahead(b.yaw)) } else { ahead(b.yaw) };
                    let end = lift(way * (long / 2.0 - 0.3), 0.0);
                    let open = |p: &Vec3| solids.ceiling(flat(*p), top.y - 0.05).is_infinite();
                    if [top, top - end, top + end].iter().all(open) {
                        out.walls.put(flat(top), Line { a: top - end, b: top + end });
                    }
                }
            }
        }
        out.bank(solids);
        out.country(solids);
        out.shops = anchors.iter().filter_map(|a| out.shop(solids, anchors, a)).collect();
        out
    }

    /// Looks from a lamp to all four sides for a wall that is wide enough.
    fn light(&mut self, solids: &World, p: Vec2) {
        let high = 2.1 + luck_of(p, 7).between(0.0, 1.0);
        let from = lift(p, high);
        for way in [Vec2::X, Vec2::Y, Vec2::NEG_X, Vec2::NEG_Y] {
            let far = |side: f32| solids.sweep(from + lift(left(way) * side + way * 0.4, 0.0), lift(way, 0.0), 8.0, 0.02);
            let d = far(0.0);
            if d < 7.9 && [-0.6, 0.6].iter().all(|s| (far(*s) - d).abs() < 0.01) {
                let at = p + way * (d + 0.4);
                self.lit.put(at, (lift(at, high), way.x.atan2(way.y)));
                return;
            }
        }
    }

    fn alley(&mut self, solids: &World, low: Vec2, high: Vec2) {
        let size = high - low;
        let way = if size.x > size.y { Vec2::X } else { Vec2::Y };
        let (long, wide) = (size.dot(way), size.dot(Vec2::ONE - way));
        for side in [-1.0, 1.0] {
            let beside = (Vec2::ONE - way) * side * (wide / 2.0 - 0.45).max(0.0);
            for i in 0..(long / 20.0) as i32 {
                let middle = (low + high) / 2.0 + way * (20.0 * (i as f32 + 0.5) - long / 2.0) + beside;
                let points = [-9.0, -4.5, 0.0, 4.5, 9.0].map(|d| middle + way * d);
                let y = solids.ground(middle, 0.5, 0.0);
                if points.iter().all(|p| free(solids, *p, y, 0.15) && (solids.ground(*p, 0.5, 0.0) - y).abs() < 0.05) {
                    self.alleys.put(middle, Line { a: lift(points[0], y), b: lift(points[4], y) });
                }
            }
        }
    }

    fn bank(&mut self, solids: &World) {
        for i in 0..24 {
            let a = 0.13 + i as f32 * PI / 12.0;
            let p = LAKE.0 + LAKE.1 * ahead(a) * 0.93;
            let y = solids.ground(p, 0.5, 0.0);
            if (-0.3..0.05).contains(&y) && solids.walks(p, 0.2) {
                self.banks.put(p, lift(p, y));
            }
        }
        if self.marsh {
            // Dry mud everywhere there, as far as it goes.
            let size = MARSH.1 - MARSH.0;
            for i in 0..(size.x / 30.0) as i32 {
                for k in 0..(size.y / 30.0) as i32 {
                    let cell = MARSH.0 + Vec2::new(i as f32 + 0.5, k as f32 + 0.5) * 30.0;
                    let p = luck_of(cell, 3).round(cell, 0.0, 14.0);
                    let y = solids.ground(p, 0.5, 0.0);
                    if y > -2.4 && solids.walks(p, 0.3) {
                        self.banks.put(p, lift(p, y));
                    }
                }
            }
        }
    }

    fn settle(&mut self, solids: &World, kind: Kind, at: Vec2, range: f32, road: Option<Vec2>) {
        let id = luck_of(at, 0x1D).roll();
        self.sites.put(at, Site { id, kind, at, range, road });
        if kind == Kind::Otter {
            return;
        }
        // High grass in a loose ring round it: whoever wants to come near has something to hide in.
        let mut luck = luck_of(at, 0x9A55);
        for _ in 0..11 {
            let p = luck.round(at, range * 0.45, range + 16.0);
            let y = solids.ground(p, 0.6, 0.0);
            if solids.walks(p, 0.5) && free(solids, p, y, 0.5) && !self.on_road(p) && off(&ROAD, p) > 6.0 && off(&TRACK, p) > 4.5 {
                self.tufts.put(p, lift(p, y));
            }
        }
    }

    fn country(&mut self, solids: &World) {
        let size = ((LAND.1 - LAND.0) / LOT).as_ivec2();
        for i in 0..size.x {
            for k in 0..size.y {
                let lot = LAND.0 + (Vec2::new(i as f32, k as f32) + 0.5) * LOT;
                let Some(kind) = dweller(lot) else { continue };
                let at = luck_of(lot, 1).round(lot, 0.0, 22.0);
                let range = if matches!(kind, Kind::Rabbit | Kind::Snake | Kind::Armadillo) { 10.0 } else { 20.0 };
                let edge = at.abs().max_element() > CITY + 30.0 && inside(at, LAND, -40.0) && at.x < 590.0;
                let others = TAKEN.iter().any(|t| inside(at, (Vec2::new(t[0], t[1]), Vec2::new(t[2], t[3])), range + 5.0));
                let horses = kind == Kind::Pony && inside(at, (Vec2::new(-1030.0, 640.0), Vec2::new(-670.0, 930.0)), 150.0);
                if edge && !others && !horses && !inside(at, MARSH, 30.0) && off(&ROAD, at) > 26.0 && meadow(solids, at, range * 0.6) {
                    self.settle(solids, kind, at, range, None);
                }
            }
        }
        // Deer that come to the outer streets at dusk and at dawn, where nothing stands between the fields and the road.
        for i in -3i32..=3 {
            for (side, along) in [(Vec2::NEG_X, Vec2::Y), (Vec2::NEG_Y, Vec2::X), (Vec2::Y, Vec2::X)] {
                let t = i as f32 * 165.0 + 40.0;
                let road = side * RING + along * t;
                let at = side * (RING + 34.0) + along * t;
                let others = TAKEN.iter().any(|t| inside(at, (Vec2::new(t[0], t[1]), Vec2::new(t[2], t[3])), 12.0));
                let clear = |d: f32| solids.walks(road + side * d, 0.4) && free(solids, road + side * d, 0.1, 0.4);
                let street = self.roads.iter().any(|r| inside(road, *r, -1.0));
                if street && !others && off(&ROAD, at) > 40.0 && (0..17).all(|d| clear(d as f32 * 2.0)) && meadow(solids, at, 7.0) {
                    self.settle(solids, Kind::Deer, at, 10.0, Some(road));
                }
            }
        }
        for (kind, x, z, range) in HUNTING {
            let at = Vec2::new(x, z);
            if meadow(solids, at, range * 0.6) {
                self.settle(solids, kind, at, range, None);
            }
        }
        if self.marsh {
            for (kind, x, z, range) in MARSH_SITES {
                let at = Vec2::new(x, z);
                // The nearest place in the middle of a way.
                let road = (kind == Kind::Snake).then(|| nearest_on(&[ROAD.as_slice(), TRACK.as_slice()], at));
                self.settle(solids, kind, at, range, road);
            }
        }
        // The family in the park lake.
        self.settle(solids, Kind::Otter, LAKE.0 + PLAY, 8.0, None);
    }

    /// The shop with this door, if a snake has room in it and somebody can wait outside.
    pub(crate) fn shop(&self, solids: &World, anchors: &[Anchor], door: &Anchor) -> Option<Shop> {
        let id = door.name.strip_prefix("shop-")?.strip_suffix("-door")?;
        let counter = anchors.iter().find(|a| a.name.strip_prefix("shop-").and_then(|n| n.strip_suffix("-counter")) == Some(id))?;
        let (at, desk) = (Vec3::from(door.position), Vec3::from(counter.position));
        let way = flat(at - desk);
        let out = if way.x.abs() > way.y.abs() { Vec2::X * way.x.signum() } else { Vec2::Y * way.y.signum() };
        let open = |p: Vec2| {
            let y = solids.ground(p, at.y + 0.4, 0.0);
            ((y - at.y).abs() < 0.4 && free(solids, p, y, 0.35)).then_some(lift(p, y))
        };
        // Beside the way out, under the open sky, and on the pavement: some streets pass right before the door.
        let outside = [(4.6, 1.4), (5.2, 1.4), (4.0, 1.4), (2.2, 1.9), (1.7, 1.9)];
        let outside = outside.iter().flat_map(|(d, s)| [*s, -*s].map(|s| flat(at) + out * *d + left(out) * s));
        let stand = outside.filter(|p| !self.on_road(*p)).filter_map(open).find(|p| solids.ceiling(flat(*p), p.y + 0.5) > 6.0)?;
        // Under a roof, and not where the key opens the shop's list.
        let floor: Vec<Vec3> = FLOOR
            .into_iter()
            .filter_map(|(d, s)| open(flat(at) - out * d + left(out) * s))
            .filter(|p| flat(*p).distance(flat(desk)) > COUNTER && solids.ceiling(flat(*p), p.y + 0.5) < 9.0)
            .take(3)
            .collect();
        Some(Shop { door: at, out, stand, floor: floor.try_into().ok()? })
    }
}

/// How far from a shop's counter the snake keeps: somebody who bends down to it must not buy something by mistake.
pub const COUNTER: f32 = 3.4;
/// Places on a shop's floor: so far in from the door and so far to its side, the best ones first. The deep ones are for the rows of
/// shops whose rooms begin two and a half metres behind the door.
const FLOOR: [(f32, f32); 22] = [
    (1.6, 1.3),
    (2.6, -1.2),
    (3.2, 1.0),
    (1.4, -1.5),
    (2.4, 2.2),
    (2.4, -2.3),
    (0.8, 0.9),
    (1.4, 2.4),
    (1.4, -2.5),
    (2.0, 0.0),
    (1.0, -0.6),
    (3.0, 0.0),
    (3.4, 2.8),
    (3.4, -2.8),
    (4.4, 1.2),
    (4.4, -1.2),
    (3.6, 3.8),
    (3.6, -3.8),
    (5.4, 1.6),
    (5.4, -1.6),
    (4.6, 3.4),
    (4.6, -3.4),
];
