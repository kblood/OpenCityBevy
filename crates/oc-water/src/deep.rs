//! The sea floor: what lies there, what of it is solid, the fish, and the few things worth a dive.
//!
//! Nothing here is stored: what is strewn on the bed comes from the number of its cell, so that the drawing and the solids agree
//! everywhere and only what is near is ever worked out.

use crate::{
    boat::{ahead, left},
    swim::Hull,
    water::*,
};
use glam::{IVec2, Quat, Vec2, Vec3};
use serde::{Deserialize, Serialize};
use std::f32::consts::TAU;

/// A number from 0 to 1 that belongs to a cell.
pub fn any(cell: IVec2, k: u32) -> f32 {
    let mut h = (cell.x as u32).wrapping_mul(0x9E37_79B1) ^ (cell.y as u32).wrapping_mul(0x85EB_CA77) ^ k.wrapping_mul(0xC2B2_AE3D);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    ((h ^ (h >> 15)) >> 8) as f32 / 16_777_216.0
}

// ---- the wrecks ---------------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wreck {
    /// A small cargo boat with an open hold and a hole in its right side.
    Coaster,
    Plane,
    Car,
    /// Three containers, one of them open towards z.
    Containers,
    /// An old wooden ship: a hold with a hole in the right side and an open hatch, and a dark cabin behind it.
    Galleon,
}

/// Least and greatest corner in the wreck's own frame: x to the left, y from the bed, z ahead.
type Box3 = ([f32; 3], [f32; 3]);

impl Wreck {
    pub fn boxes(self) -> &'static [Box3] {
        match self {
            Wreck::Coaster => &[
                ([2.15, 0.0, -5.2], [2.85, 2.5, 6.5]),
                ([-2.85, 0.0, -5.2], [-2.15, 2.5, 0.0]),
                ([-2.85, 1.35, 0.0], [-2.15, 2.5, 5.2]),
                ([-2.85, 0.0, 5.2], [-2.15, 2.5, 6.5]),
                // The two strips of deck beside the hatch, the hold's floor and what is left of the cargo.
                ([1.6, 2.3, -5.2], [2.2, 2.5, 6.5]),
                ([-2.2, 2.3, -5.2], [-1.6, 2.5, 6.5]),
                ([-2.2, -0.5, -5.2], [2.2, 0.3, 6.5]),
                ([-2.1, 0.3, -5.0], [-0.9, 1.3, -3.8]),
                ([0.8, 0.3, 5.0], [2.1, 1.5, 6.3]),
                // Stern, bow, wheelhouse, funnel, mast.
                ([-2.7, 0.0, -11.0], [2.7, 2.5, -5.2]),
                ([-2.2, 0.0, 6.5], [2.2, 2.7, 9.0]),
                ([-1.1, 0.0, 9.0], [1.1, 3.0, 11.0]),
                ([-1.7, 2.5, -9.8], [1.7, 4.75, -6.8]),
                ([-0.35, 4.75, -9.5], [0.35, 5.9, -8.8]),
                ([-0.15, 2.7, 7.2], [0.15, 6.4, 7.5]),
            ],
            Wreck::Plane => &[
                ([-0.6, 0.0, -2.2], [0.6, 1.5, 2.75]),
                ([-0.3, 0.4, -5.0], [0.3, 1.2, -2.2]),
                ([-1.6, 0.95, -5.1], [1.6, 1.05, -4.2]),
                ([-0.08, 1.05, -5.2], [0.08, 2.2, -4.2]),
                ([0.6, 1.4, 0.0], [5.2, 1.52, 1.45]),
                ([-6.2, 0.0, -2.6], [-1.8, 0.3, -1.1]),
            ],
            Wreck::Car => &[([-0.85, 0.0, -2.1], [0.85, 0.85, 2.1]), ([-0.68, 0.85, -1.3], [0.68, 1.4, 0.7])],
            Wreck::Containers => &[
                ([-5.4, 0.0, -3.0], [-3.0, 2.6, 3.0]),
                ([-4.4, 0.0, 4.6], [1.6, 2.6, 7.0]),
                // The open one: floor, roof, sides, back.
                ([0.0, -0.4, -3.0], [2.4, 0.15, 3.0]),
                ([0.0, 2.45, -3.0], [2.4, 2.6, 3.0]),
                ([0.0, 0.0, -3.0], [0.15, 2.6, 3.0]),
                ([2.25, 0.0, -3.0], [2.4, 2.6, 3.0]),
                ([0.0, 0.0, -3.0], [2.4, 2.6, -2.85]),
                // Its doors stand open.
                ([2.42, 0.1, 3.0], [2.5, 2.5, 4.1]),
                ([-0.95, 0.1, 3.02], [0.0, 2.5, 3.1]),
            ],
            Wreck::Galleon => &[
                // The sides, with the hole, the bow and the stern.
                ([3.7, 0.0, -14.0], [4.0, 3.9, 10.0]),
                ([-4.0, 0.0, -14.0], [-3.7, 3.9, 1.0]),
                ([-4.0, 2.1, 1.0], [-3.7, 3.9, 5.0]),
                ([-4.0, 0.0, 5.0], [-3.7, 3.9, 10.0]),
                ([-2.4, 0.0, 10.0], [2.4, 4.3, 13.0]),
                ([-3.7, 0.0, -14.0], [3.7, 2.6, -13.7]),
                // The hold's floor, and the deck round its hatch.
                ([-3.7, -0.5, -14.0], [3.7, 0.3, 10.0]),
                ([-3.7, 2.6, -6.0], [3.7, 2.8, 3.4]),
                ([-3.7, 2.6, 6.6], [3.7, 2.8, 10.0]),
                ([1.2, 2.6, 3.4], [3.7, 2.8, 6.6]),
                ([-3.7, 2.6, 3.4], [-1.2, 2.8, 6.6]),
                // Over the cabin, and the wall before it with a doorway.
                ([-3.7, 2.6, -14.0], [3.7, 5.2, -6.0]),
                ([0.6, 0.0, -6.1], [3.7, 2.6, -5.9]),
                ([-3.7, 0.0, -6.1], [-0.6, 2.6, -5.9]),
                ([-0.6, 2.35, -6.1], [0.6, 2.6, -5.9]),
                // The stump of a mast and the one that fell, casks, crates and the captain's table.
                ([-0.25, 0.0, -1.25], [0.25, 7.0, -0.75]),
                ([-6.2, 0.0, -8.0], [-5.8, 0.4, 6.0]),
                ([2.4, 0.3, -4.5], [3.6, 1.3, -2.0]),
                ([-3.5, 0.3, 7.0], [-2.0, 1.6, 9.5]),
                ([-2.9, 0.3, -11.4], [-1.5, 1.05, -9.2]),
            ],
        }
    }
    /// Nothing is strewn nearer than this.
    pub fn room(self) -> f32 {
        match self {
            Wreck::Coaster => 13.0,
            Wreck::Plane => 8.0,
            Wreck::Car => 3.6,
            Wreck::Containers => 10.0,
            Wreck::Galleon => 16.0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Lies {
    pub what: Wreck,
    pub at: Vec2,
    pub yaw: f32,
}
const fn lies(what: Wreck, x: f32, z: f32, yaw: f32) -> Lies {
    Lies { what, at: Vec2::new(x, z), yaw }
}
/// Clear of what the missions put into the bay, and deep enough under every keel.
pub const WRECKS: [Lies; 6] = [
    lies(Wreck::Coaster, 930.0, 400.0, 0.7),
    lies(Wreck::Plane, 738.0, -390.0, 2.2),
    // Off the quay's edge, and off the southern headland.
    lies(Wreck::Car, 618.5, 140.0, 1.2),
    lies(Wreck::Car, 672.0, 655.0, -2.4),
    lies(Wreck::Containers, HOLLOW.x, HOLLOW.y, 0.4),
    lies(Wreck::Galleon, 1085.0, -140.0, -0.8),
];
impl Lies {
    /// A little sunk into the sand.
    pub fn floor(&self) -> f32 {
        bottom(self.at) - 0.12
    }
    pub fn place(&self, local: Vec3) -> Vec3 {
        Vec3::new(self.at.x, self.floor(), self.at.y) + Quat::from_rotation_y(self.yaw) * local
    }
    /// The other way round.
    pub fn local(&self, p: Vec3) -> Vec3 {
        Quat::from_rotation_y(-self.yaw) * (p - Vec3::new(self.at.x, self.floor(), self.at.y))
    }
    pub fn solids(&self) -> impl Iterator<Item = Hull> {
        let (lies, floor) = (*self, self.floor());
        lies.what.boxes().iter().map(move |(low, high)| {
            let (low, high) = (Vec3::from(*low), Vec3::from(*high));
            let (at, half) = (lies.place((low + high) / 2.0), (high - low) / 2.0);
            standing(flat(at), lies.yaw, flat(half), floor + low.y, floor + high.y)
        })
    }
}
fn standing(at: Vec2, yaw: f32, half: Vec2, low: f32, high: f32) -> Hull {
    Hull { at, side: left(yaw), ahead: ahead(yaw), half, low, high, velocity: Vec2::ZERO }
}

// ---- what is strewn on the bed ------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Rock,
    Boulder,
    Weed,
    Kelp,
    Grass,
    Star,
    Tyre,
    Crate,
    Bollard,
    Drum,
}

#[derive(Clone, Copy, Debug)]
pub struct Piece {
    pub kind: Kind,
    /// On the bed.
    pub at: Vec3,
    pub yaw: f32,
    /// About 1.
    pub size: f32,
    pub cell: IVec2,
}

/// There is at most one piece in each cell of this many metres.
pub const CELL: f32 = 3.0;
/// The divers' reef, and how far round its middle no kelp grows: it would hide who lives there.
const REEF: (Vec2, f32) = (Vec2::new(790.0, 150.0), 34.0);
/// The drawers of the mission "Breathing Room" lie here.
const KEPT_FREE: [Vec2; 3] = [Vec2::new(684.0, -205.0), Vec2::new(700.0, -235.0), Vec2::new(716.0, -190.0)];

pub fn cell_of(p: Vec2) -> IVec2 {
    (p / CELL).floor().as_ivec2()
}

pub fn piece(cell: IVec2) -> Option<Piece> {
    // It grows in patches, with bare sand between them.
    let patch = any(cell.div_euclid(IVec2::splat(5)), 1);
    if any(cell, 2) > 0.12 + 0.75 * patch {
        return None;
    }
    let p = (cell.as_vec2() + 0.15 + 0.7 * Vec2::new(any(cell, 3), any(cell, 4))) * CELL;
    let (level, bed) = (still(p)?, bottom(p));
    let (deep, roll) = (level - bed, any(cell, 5));
    let harbour = level == SEA && p.x < EDGE + 6.0 && (MOLE..SOUTH).contains(&p.y);
    let list: &[(f32, Kind)] = if harbour {
        &[(0.12, Kind::Tyre), (0.19, Kind::Crate), (0.24, Kind::Bollard), (0.31, Kind::Drum), (0.52, Kind::Rock), (0.78, Kind::Weed)]
    } else if level == POND {
        &[(0.05, Kind::Tyre), (0.30, Kind::Rock), (0.65, Kind::Weed)]
    } else {
        &[(0.13, Kind::Boulder), (0.32, Kind::Rock), (0.52, Kind::Kelp), (0.72, Kind::Weed), (0.79, Kind::Star)]
    };
    let kind = list.iter().find(|(most, _)| roll < *most).map_or(Kind::Grass, |l| l.1);
    let kind = if kind == Kind::Kelp && p.distance(REEF.0) < REEF.1 { Kind::Grass } else { kind };
    let needs = match kind {
        Kind::Weed | Kind::Grass | Kind::Star => 1.0,
        Kind::Kelp => 4.5,
        _ if level == POND => 1.6,
        // Under the keel of a boat in a trough.
        Kind::Boulder => 4.8,
        _ => 3.4,
    };
    let taken = WRECKS.iter().any(|w| w.at.distance(p) < w.what.room())
        || FINDS.iter().any(|f| matches!(f.spot, Spot::Bed(x, z) if p.distance(Vec2::new(x, z)) < 2.2))
        || KEPT_FREE.iter().any(|k| k.distance(p) < 5.0)
        || walls(p, 1.4, bed, bed + 1.5).next().is_some();
    let new = Piece { kind, at: Vec3::new(p.x, bed, p.y), yaw: any(cell, 6) * TAU, size: 0.7 + 0.6 * any(cell, 7), cell };
    (deep > needs && !taken).then_some(new)
}

impl Piece {
    /// Half its width and its height, for what is hard and high enough to be in somebody's way.
    fn bulk(&self) -> Option<Vec2> {
        let size = match self.kind {
            Kind::Rock => Vec2::new(0.42, 0.45),
            Kind::Boulder => Vec2::new(0.95, 1.2),
            Kind::Crate => Vec2::new(0.42, 0.6),
            Kind::Bollard => Vec2::new(0.3, 0.4),
            Kind::Drum => Vec2::new(0.4, 0.5),
            Kind::Weed | Kind::Kelp | Kind::Grass | Kind::Star | Kind::Tyre => return None,
        };
        Some(size * self.size)
    }
    pub fn solid(&self) -> Option<Hull> {
        let b = self.bulk()?;
        Some(standing(flat(self.at), self.yaw, Vec2::splat(b.x), self.at.y - 0.3, self.at.y + b.y))
    }
}

/// The pieces of the cells round a place.
pub fn pieces(p: Vec2, reach: f32) -> impl Iterator<Item = Piece> {
    let (low, high) = (cell_of(p - reach), cell_of(p + reach));
    (low.y..=high.y).flat_map(move |j| (low.x..=high.x).map(move |i| IVec2::new(i, j))).filter_map(piece)
}

/// What a swimmer at a place can run into on the bed.
pub fn solids_near(p: Vec2) -> impl Iterator<Item = Hull> {
    let wrecks = WRECKS.iter().filter(move |w| w.at.distance(p) < w.what.room() + 3.0).flat_map(|w| w.solids());
    wrecks.chain(pieces(p, 2.5).filter_map(|q| q.solid()))
}

// ---- what is worth a dive -----------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Thing {
    Bag,
    Case,
    Crate,
    Strongbox,
}
#[derive(Clone, Copy, Debug)]
pub enum Spot {
    /// On the bed at x and z.
    Bed(f32, f32),
    /// In or beside one of the [`WRECKS`], in its frame.
    Wreck(usize, [f32; 3]),
}
#[derive(Clone, Copy, Debug)]
pub struct Find {
    pub what: Thing,
    /// As the prompt and the payment name it.
    pub name: &'static str,
    pub spot: Spot,
    pub pays: i64,
    /// Another one lies there after so many days.
    pub days: u32,
}
const fn find(what: Thing, name: &'static str, spot: Spot, pays: i64, days: u32) -> Find {
    Find { what, name, spot, pays, days }
}
/// So many are lifted on one breath, from the easiest on; then comes the one that nobody reaches without a tank and a suit, and then
/// what lies in the rooms of wrecks. Saves know them by their number.
pub const PLAIN_FINDS: usize = 11;
pub const FINDS: [Find; 14] = [
    find(Thing::Case, "Tackle box", Spot::Bed(-150.0, 606.0), 25, 2),
    find(Thing::Bag, "Dropped bag", Spot::Bed(648.0, 235.0), 40, 2),
    find(Thing::Crate, "Lost crate", Spot::Bed(652.0, -128.0), 45, 2),
    find(Thing::Case, "Camera case", Spot::Bed(690.0, -520.0), 55, 3),
    find(Thing::Case, "Briefcase", Spot::Wreck(2, [0.3, 0.0, -2.9]), 60, 3),
    find(Thing::Crate, "Lost crate", Spot::Bed(775.0, 300.0), 70, 3),
    find(Thing::Case, "Pilot's case", Spot::Wreck(1, [1.35, 0.1, -0.7]), 90, 4),
    find(Thing::Crate, "Machine parts", Spot::Bed(905.0, 384.0), 110, 4),
    find(Thing::Crate, "Sealed crate", Spot::Bed(1040.0, -230.0), 140, 5),
    find(Thing::Bag, "Weighted bag", Spot::Bed(1215.0, -560.0), 190, 5),
    find(Thing::Strongbox, "Strongbox", Spot::Wreck(0, [1.1, 0.3, -3.7]), 250, 6),
    find(Thing::Strongbox, "Ship's safe", Spot::Wreck(4, [1.2, 0.15, -0.6]), 480, 7),
    find(Thing::Crate, "Rum of 1790", Spot::Wreck(5, [1.9, 0.3, 8.2]), 160, 5),
    find(Thing::Strongbox, "Captain's chest", Spot::Wreck(5, [2.5, 0.3, -12.6]), 650, 9),
];
impl Find {
    pub fn at(&self) -> Vec3 {
        match self.spot {
            Spot::Bed(x, z) => Vec3::new(x, bottom(Vec2::new(x, z)), z),
            Spot::Wreck(k, local) => WRECKS[k].place(Vec3::from(local)),
        }
    }
}

/// From the nearest part of a swimmer, between feet and shoulders: who floats upright beside a thing on the bed can take it.
const REACH: f32 = 1.5;

/// The tank lies here until the player takes it: on the pontoon where their boat is, a few steps from its end, where people fish.
pub const TANK: Vec3 = Vec3::new(647.4, SEA + 0.55, PONTOONS[0] - 0.7);
/// So many times as long the breath lasts with it.
pub const TANK_AIR: f32 = 4.0;

fn unset<T: Default + PartialEq>(of: &T) -> bool {
    *of == T::default()
}

/// What the player has from the bed; all of it that is saved.
#[cfg_attr(feature = "game", derive(bevy::prelude::Resource))]
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Dive {
    pub tank: bool,
    /// What they have bought of the [`Gear`](crate::gear::Gear), a bit for each.
    #[serde(skip_serializing_if = "unset")]
    pub(crate) gear: u8,
    /// It is packed away, not on them.
    #[serde(skip_serializing_if = "unset")]
    pub off: bool,
    /// Which of the [`FINDS`] are gone, and since which day.
    taken: Vec<(u8, u32)>,
}
impl Dive {
    pub fn lies(&self, k: usize, day: u32) -> bool {
        !self.taken.iter().any(|t| t.0 as usize == k && day < t.1.saturating_add(FINDS[k].days))
    }
    pub fn take(&mut self, k: usize, day: u32) {
        self.taken.retain(|t| t.0 as usize != k && FINDS.get(t.0 as usize).is_some_and(|f| day < t.1.saturating_add(f.days)));
        self.taken.push((k as u8, day));
    }
    /// The find within reach of somebody in the water whose feet are at `at`.
    pub fn near(&self, at: Vec3, day: u32) -> Option<usize> {
        let within = |k: &usize| {
            let find = FINDS[*k].at();
            find.distance(at.with_y(find.y.clamp(at.y, at.y + 1.2))) < REACH
        };
        (0..FINDS.len()).find(|k| within(k) && self.lies(*k, day))
    }
}

// ---- fish ---------------------------------------------------------------------------------------------------------------

/// There is at most one shoal in each cell of this many metres.
pub const SHOAL_CELL: f32 = 20.0;
pub const FISH: usize = 14;

/// A shoal that goes about its place and flees from who comes too near.
#[derive(Clone, Copy, Debug)]
pub struct Shoal {
    pub cell: IVec2,
    home: Vec3,
    pub at: Vec3,
    velocity: Vec3,
    /// 1 when frightened, then less and less.
    pub fright: f32,
}
impl Shoal {
    pub fn of(cell: IVec2) -> Option<Shoal> {
        if any(cell, 20) > 0.6 {
            return None;
        }
        let p = (cell.as_vec2() + 0.2 + 0.6 * Vec2::new(any(cell, 21), any(cell, 22))) * SHOAL_CELL;
        let (level, bed) = (still(p)?, bottom(p));
        let room = level - bed - 1.6;
        let home = Vec3::new(p.x, bed + 0.7 + room.min(6.0) * any(cell, 23), p.y);
        (room > 0.4).then_some(Shoal { cell, home, at: home, velocity: Vec3::X * 0.1, fright: 0.0 })
    }

    /// `from` is the chest of the nearest diver.
    pub fn swim(&mut self, now: f64, dt: f32, from: Option<Vec3>) {
        let away = from.map(|f| self.at - f).filter(|d| d.length() < 4.0);
        self.fright = if away.is_some() { 1.0 } else { self.fright * (-0.7 * dt).exp() };
        let round = (now * 0.22 % TAU as f64) as f32 + any(self.cell, 24) * TAU;
        let goal = self.home + Vec3::new(round.sin() * 4.0, (round * 2.0).sin() * 0.3, round.cos() * 4.0);
        let mut want = ((goal - self.at) * 0.4).clamp_length_max(0.9);
        if let Some(d) = away {
            want = (d * Vec3::new(1.0, 0.3, 1.0)).normalize_or(Vec3::X) * 4.2;
        }
        self.velocity += (want - self.velocity) * (1.0 - (-dt * if away.is_some() { 9.0 } else { 1.5 }).exp());
        self.at += self.velocity * dt;
        let p = flat(self.at);
        let level = still(p).unwrap_or(SEA);
        self.at.y = self.at.y.clamp((bottom(p) + 0.5).min(level - 0.8), level - 0.8);
    }

    /// Where one of its [`FISH`] is and which way it looks. A frightened shoal bursts apart.
    pub fn fish(&self, k: usize, now: f64) -> (Vec3, Vec3) {
        let own = any(self.cell + IVec2::new(k as i32, 0), 25);
        let turn = k as f32 * 2.4 + (now * (0.25 + 0.2 * own as f64) % TAU as f64) as f32;
        let out = Vec3::new(turn.sin(), (k as f32 * 1.7).sin() * 0.45, turn.cos());
        let far = (0.45 + 0.75 * own) * (1.0 + 2.4 * self.fright);
        let round = Vec3::new(turn.cos(), 0.0, -turn.sin()) * 0.25;
        (self.at + out * far, (self.velocity + round + out * 3.0 * self.fright).normalize_or(Vec3::X))
    }
}
