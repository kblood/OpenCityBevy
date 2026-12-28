//! Where everything is in the city: the leisure park on the empty square south of the hospital road, the air-gun range behind the
//! High Street, and the fishing spots on the mole, the pontoons and the lake's jetty.

use crate::{build::Side, fish::Waters, golf, hoops, range, toss};
use glam::{Vec2, Vec3};
use oc_city::collide::World;
use std::f32::consts::{FRAC_PI_2, PI};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fun {
    Hoops,
    /// By turns against somebody.
    HoopsDuel,
    /// Balls into crates.
    Toss,
    /// One of the [`CABINETS`].
    Arcade(usize),
    Range,
    /// The boards of the range in the order of their lamps.
    Lights,
    Golf,
    /// All six holes against somebody.
    GolfDuel,
    /// A place among [`PIERS`].
    Pier(usize),
    /// The fish buyer.
    Stall,
    /// A court of the city, by its number there.
    Tennis(usize),
    /// The pool table.
    Pool,
    Darts,
    /// One of the [`TABLES`].
    Table(usize),
    /// A mug along the long table.
    Mugs,
}
impl Fun {
    /// The same as a game for two, if there is one.
    pub fn for_two(self) -> Option<Fun> {
        match self {
            Fun::Hoops | Fun::HoopsDuel => Some(Fun::HoopsDuel),
            Fun::Golf | Fun::GolfDuel => Some(Fun::GolfDuel),
            Fun::Tennis(_) | Fun::Pool | Fun::Darts | Fun::Table(_) | Fun::Mugs => Some(self),
            Fun::Toss | Fun::Arcade(_) | Fun::Range | Fun::Lights | Fun::Pier(_) | Fun::Stall => None,
        }
    }
}

/// A place to fish from: where one stands, about how high, and which way the water is.
pub struct Pier {
    pub name: &'static str,
    pub at: Vec3,
    pub yaw: f32,
    pub waters: Waters,
    /// Where the sign with the rods stands, and which way it is read from: from where people come, or beside whoever fishes.
    pub sign: Vec2,
    pub side: Side,
}
const fn pier(name: &'static str, at: (f32, f32, f32), yaw: f32, waters: Waters, sign: (f32, f32), side: Side) -> Pier {
    Pier { name, at: Vec3::new(at.0, at.1, at.2), yaw, waters, sign: Vec2::new(sign.0, sign.1), side }
}
/// On the mole one looks south over the harbour, or out to sea past its lamp: on the other side is the beach.
pub const PIERS: [Pier; 5] = [
    pier("the mole", (619.0, 0.62, -147.8), 0.0, Waters::Harbour, (621.4, -147.5), Side::North),
    pier("the end of the mole", (643.9, 0.62, -148.0), 1.3, Waters::Harbour, (642.2, -150.0), Side::West),
    pier("the north pontoon", (650.9, -1.45, 54.5), FRAC_PI_2, Waters::Harbour, (650.6, 55.6), Side::South),
    pier("the south pontoon", (650.9, -1.45, 414.5), FRAC_PI_2, Waters::Harbour, (650.6, 415.6), Side::South),
    pier("the lake jetty", (-190.0, 0.14, 581.7), 0.0, Waters::Lake, (-191.0, 582.5), Side::North),
];

/// The arcade's middle, and its four cabinets. Whoever plays looks north.
pub const ARCADE: Vec2 = Vec2::new(84.0, 60.0);
pub const CABINETS: [Vec2; 4] = [Vec2::new(81.0, 58.4), Vec2::new(83.0, 58.4), Vec2::new(85.0, 58.4), Vec2::new(87.0, 58.4)];
/// Metres from a cabinet's middle to whoever plays it.
pub const PLAYS: f32 = 0.76;
/// Where to talk to the keepers, who stand behind counters.
pub const GOLF_DESK: Vec2 = Vec2::new(51.0, 66.6);
pub const RANGE_DESK: Vec2 = Vec2::new(70.0, 215.6);
/// Where the lights of the range begin.
pub const LIGHTS_DESK: Vec2 = Vec2::new(crate::lights::STAND.x, RANGE_DESK.y);
pub const STALL: Vec2 = Vec2::new(606.9, 76.0);
pub const COURT: Vec2 = Vec2::new(112.0, 44.0);

/// The middle of the pool table, which is long from west to east, and how near to it one can begin.
pub const POOL: Vec2 = Vec2::new(96.5, 60.0);
const ROUND: f32 = 2.9;
/// The middle of the dartboard on the hall's west wall, over its floor, and the line one throws from, seen from the table.
pub const BOARD: Vec3 = Vec3::new(POOL.x - 4.08, 1.73, POOL.y + 2.15);
pub const OCHE: Vec2 = Vec2::new(-1.7, 2.15);
/// The tables for four in a row, pairs and the highest card, their middle one's place, and how high they are.
pub const TABLES_AT: Vec2 = Vec2::new(90.2, 67.6);
pub const TABLES: [Vec2; 3] = [Vec2::new(87.6, 67.6), TABLES_AT, Vec2::new(92.8, 67.6)];
pub const TOP: f32 = 1.02;
/// Where the player and whoever plays against them stand, seen from a table.
pub const PLAYER: Vec2 = Vec2::new(0.0, 0.74);
pub const THEY: Vec2 = Vec2::new(0.0, -0.74);
/// The long table for the mugs, and how far from its middle both stand, the player to the south.
pub const MUGS: Vec2 = Vec2::new(96.6, 67.7);
pub const MUGS_END: f32 = 1.5;
/// Who plays there, among [`KEEPERS`].
pub const HOST: usize = 4;
/// Who plays pool against the player, among [`KEEPERS`].
pub const RIVAL: usize = 3;

/// Who shoots baskets and who putts against the player, among [`KEEPERS`].
pub const SHOOTER: usize = 5;
pub const PUTTER: usize = 6;
/// Who hands out parcels, among [`KEEPERS`], and where to talk to them.
pub const COURIER: usize = 7;
pub const COURIER_DESK: Vec2 = Vec2::new(124.0, 61.0);

/// Somebody who works here: where, looking which way, and the seed of their looks.
pub struct Keeper {
    pub at: Vec2,
    pub yaw: f32,
    pub seed: u32,
    pub name: &'static str,
    pub greets: &'static str,
}
pub const KEEPERS: [Keeper; 8] = [
    Keeper { at: Vec2::new(51.0, 64.2), yaw: 0.0, seed: 90_211, name: "Greenkeeper", greets: "Six holes, par fifteen. Mind the mill." },
    Keeper {
        at: Vec2::new(73.4, 214.6),
        yaw: -FRAC_PI_2,
        seed: 90_422,
        name: "Range master",
        greets: "Three rounds of eight, or follow the lights for nothing. Point it north.",
    },
    Keeper {
        at: Vec2::new(609.6, 76.0),
        yaw: -FRAC_PI_2,
        seed: 90_633,
        name: "Fish buyer",
        greets: "Fresh fish, fair price. I have rods as well.",
    },
    Keeper {
        at: Vec2::new(96.5, 57.95),
        yaw: 0.0,
        seed: 90_844,
        name: "Pool player",
        greets: "Pool for ten, darts for five. The winner takes it all.",
    },
    Keeper { at: Vec2::new(90.2, 66.86), yaw: 0.0, seed: 91_055, name: "Card player", greets: "Discs, cards or a mug? Pick a table." },
    Keeper {
        at: Vec2::new(117.4, 46.2),
        yaw: PI,
        seed: 91_266,
        name: "Court regular",
        greets: "Five spots, a ball each. You throw first.",
    },
    Keeper {
        at: Vec2::new(55.4, 66.8),
        yaw: 0.0,
        seed: 91_477,
        name: "Golf player",
        greets: "Six holes for five dollars each. The fewest strokes take it.",
    },
    Keeper { at: Vec2::new(124.0, 58.6), yaw: 0.0, seed: 91_688, name: "Dispatcher", greets: "Shops wait for parcels. Be quick." },
];

/// East of this the pontoons end at the ferry's stages, where the use key is for the ferry.
const STAGES: f32 = 651.85;

/// Whether a place on foot belongs to one of the games: which, and how far one is from it.
pub fn near(at: Vec3) -> Option<(Fun, f32)> {
    let p = Vec2::new(at.x, at.z);
    let mut best: Option<(Fun, f32)> = None;
    let mut offer = |fun: Fun, place: Vec2, reach: f32| {
        let d = p.distance(place);
        if d < reach && best.is_none_or(|b| d < b.1) {
            best = Some((fun, d));
        }
    };
    offer(Fun::Hoops, hoops::SPOTS[0], 3.2);
    offer(Fun::HoopsDuel, KEEPERS[SHOOTER].at, 2.0);
    offer(Fun::Toss, toss::STAND, 1.6);
    for (i, c) in CABINETS.into_iter().enumerate() {
        offer(Fun::Arcade(i), c + Vec2::Y * PLAYS, 1.0);
    }
    offer(Fun::Range, RANGE_DESK, 2.2);
    offer(Fun::Lights, LIGHTS_DESK, 1.7);
    offer(Fun::Golf, GOLF_DESK, 2.0);
    offer(Fun::GolfDuel, KEEPERS[PUTTER].at, 2.0);
    offer(Fun::Stall, STALL, 1.8);
    offer(Fun::Pool, POOL, ROUND);
    offer(Fun::Darts, POOL + OCHE, 1.1);
    for (i, t) in TABLES.into_iter().enumerate() {
        offer(Fun::Table(i), t + PLAYER, 0.95);
    }
    offer(Fun::Mugs, MUGS + Vec2::Y * MUGS_END, 0.95);
    for (i, pier) in PIERS.iter().enumerate().filter(|q| (q.1.at.y - at.y).abs() < 1.2 && at.x < STAGES) {
        offer(Fun::Pier(i), Vec2::new(pier.at.x, pier.at.z), 1.7);
    }
    best
}

/// For the map: a name of its own, and the place.
pub fn marks() -> Vec<(String, Vec3)> {
    let ground = |p: Vec2| Vec3::new(p.x, 0.2, p.y);
    let mut out = vec![
        ("leisure/golf".to_owned(), ground(GOLF_DESK)),
        ("leisure/arcade".to_owned(), ground(ARCADE)),
        ("leisure/pool".to_owned(), ground(POOL)),
        ("leisure/tables".to_owned(), ground(TABLES_AT)),
        ("leisure/courier".to_owned(), ground(COURIER_DESK)),
        ("leisure/court".to_owned(), ground(COURT)),
        ("leisure/range".to_owned(), ground(RANGE_DESK)),
        ("leisure/toss".to_owned(), ground(toss::STAND)),
        ("leisure/stall".to_owned(), ground(STALL)),
    ];
    out.extend(PIERS.iter().enumerate().map(|(i, p)| (format!("leisure/pier-{i}"), p.at)));
    out
}

pub const SEA: f32 = -2.0;
const LAKE: (Vec2, f32) = (Vec2::new(-190.0, 600.0), 160.0);
const POND: f32 = -0.25;
pub fn in_lake(p: Vec2) -> bool {
    p.distance(LAKE.0) < LAKE.1
}
/// The level of open water at a place where a float can lie: deep enough, with nothing over it.
pub fn water(world: &World, p: Vec2) -> Option<f32> {
    let bed = (world.shore?.bed)(p);
    let level = if in_lake(p) { POND } else { SEA };
    let top = world.ground(p, 4.0, 0.2);
    (bed < level - 0.4 && top < level).then_some(level)
}

/// Where the lamps hang, over the pavement, and how far they light.
pub fn lamps() -> Vec<(Vec3, f32)> {
    let (c, r) = (golf::COURSE, range::STAND);
    let at = |x: f32, y: f32, z: f32, reach: f32| (Vec3::new(x, y, z), reach);
    vec![
        at(c.x + 13.0, 4.0, c.y + 18.0, 15.0),
        at(c.x + 27.0, 4.0, c.y + 18.0, 15.0),
        at(c.x + 41.0, 4.0, c.y + 18.0, 14.0),
        at(COURT.x - 8.2, 5.0, COURT.y, 13.0),
        at(COURT.x + 8.2, 5.0, COURT.y, 13.0),
        at(toss::STAND.x - 4.6, 4.0, toss::STAND.y - 3.0, 12.0),
        at(ARCADE.x, 2.9, ARCADE.y + 1.2, 9.0),
        at(POOL.x, 3.0, POOL.y, 9.0),
        at(TABLES_AT.x, 2.7, TABLES_AT.y, 8.0),
        at(r.x, 2.8, r.z + 1.0, 9.0),
        at(r.x - 9.5, 4.5, r.z - 16.0, 13.0),
        at(r.x + 9.5, 4.5, r.z - 16.0, 13.0),
        at(609.0, 2.5, 76.0, 7.0),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_place_answers_where_its_player_stands() {
        let feet = |p: Vec2| Vec3::new(p.x, 0.16, p.y);
        for (p, fun) in [
            (GOLF_DESK, Fun::Golf),
            (RANGE_DESK, Fun::Range),
            (LIGHTS_DESK, Fun::Lights),
            (STALL, Fun::Stall),
            (hoops::SPOTS[0], Fun::Hoops),
            (KEEPERS[SHOOTER].at + Vec2::Y, Fun::HoopsDuel),
            (KEEPERS[PUTTER].at + Vec2::Y, Fun::GolfDuel),
            (toss::STAND, Fun::Toss),
        ] {
            assert_eq!(near(feet(p)).map(|n| n.0), Some(fun));
        }
        assert_eq!(near(feet(CABINETS[2] + Vec2::Y * PLAYS)).map(|n| n.0), Some(Fun::Arcade(2)));
        for (i, p) in PIERS.iter().enumerate() {
            assert_eq!(near(p.at).map(|n| n.0), Some(Fun::Pier(i)));
        }
        assert_eq!(near(feet(POOL + Vec2::Y * 2.0)).map(|n| n.0), Some(Fun::Pool));
        assert_eq!(near(feet(POOL + OCHE)).map(|n| n.0), Some(Fun::Darts));
        assert_eq!(near(feet(TABLES[1] + PLAYER)).map(|n| n.0), Some(Fun::Table(1)));
        assert_eq!(near(feet(MUGS + Vec2::Y * MUGS_END)).map(|n| n.0), Some(Fun::Mugs));
        assert_eq!(near(Vec3::new(79.0, 0.16, 90.0)), None);
        assert_eq!(near(PIERS[0].at - Vec3::Y * 3.0), None, "not from the water below");
        // The hospital's door, the cash machines and the race over the square have their own ground.
        for (_, at) in marks().iter().filter(|m| m.1.x < 200.0 && m.1.z < 100.0 && m.1.x > 0.0) {
            assert!(at.z > 20.0 && at.z < 70.0, "{at}");
        }
    }
}
