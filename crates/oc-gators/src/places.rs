//! Where they live: every one of them has a bank to lie on and a piece of water in front of it.
//!
//! None of these is in or beside the ordinary sea: only the wetland, the park lake, and the three islands' own shores.

use crate::wants::Senses;
use glam::{Vec2, Vec3};
use oc_beasts::luck::{ahead, flat, left, lift};
use oc_city::{
    collide::{Kind as Solid, Obb, World},
    outland::{DECK, SEA, marsh},
};
use std::f32::consts::{FRAC_PI_2, PI};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Alligator,
    Crocodile,
}
impl Kind {
    /// The word that the hunt and the scripts use as well.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Alligator => "alligator",
            Kind::Crocodile => "crocodile",
        }
    }
}

/// Whether there is something special about one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Plain,
    /// The old giant.
    Landlord,
    /// Has a nest with young ones.
    Mother,
    /// Lost its way into the city: the trapper's work.
    Stray,
}

#[derive(Clone, Copy, Debug)]
pub struct Den {
    pub kind: Kind,
    pub part: Part,
    pub length: f32,
    /// A place on land and one in the water; it lies where the bank is between them.
    pub land: Vec2,
    pub water: Vec2,
}

const fn den(kind: Kind, part: Part, length: f32, land: (f32, f32), water: (f32, f32)) -> Den {
    Den { kind, part, length, land: Vec2::new(land.0, land.1), water: Vec2::new(water.0, water.1) }
}
const fn gator(length: f32, land: (f32, f32), water: (f32, f32)) -> Den {
    den(Kind::Alligator, Part::Plain, length, land, water)
}
const fn croc(length: f32, land: (f32, f32), water: (f32, f32)) -> Den {
    den(Kind::Crocodile, Part::Plain, length, land, water)
}

/// The number of the first of [`DENS`]; the hunt knows each animal by its number.
pub const FIRST: u32 = 1000;

pub const DENS: [Den; 23] = [
    // The park lake, east and west bank.
    gator(2.6, (-67.0, 606.8), (-101.5, 604.9)),
    gator(2.1, (-313.0, 606.8), (-278.5, 604.9)),
    // Ditches along the road and the track.
    gator(1.4, (128.0, -746.0), (128.0, -770.0)),
    gator(1.5, (176.0, -757.0), (170.0, -776.0)),
    gator(2.4, (108.0, -830.0), (128.0, -838.0)),
    // The old camp's creek.
    gator(2.8, (176.0, -935.0), (196.0, -934.0)),
    gator(1.6, (150.0, -950.0), (172.0, -958.0)),
    gator(2.5, (152.0, -850.0), (152.0, -872.0)),
    // The mother's knoll, and a neighbour she puts up with.
    den(Kind::Alligator, Part::Mother, 2.7, (350.0, -928.0), (336.0, -912.0)),
    gator(2.3, (356.0, -930.0), (372.0, -944.0)),
    // The hummock belongs to one alone.
    den(Kind::Alligator, Part::Landlord, 4.6, (434.0, -838.0), (410.0, -836.0)),
    gator(1.5, (470.0, -738.0), (462.0, -760.0)),
    gator(2.6, (474.0, -740.0), (492.0, -752.0)),
    gator(2.4, (320.0, -1000.0), (311.0, -986.0)),
    gator(1.7, (330.0, -700.0), (330.0, -730.0)),
    // The mangroves toward the sea are too salty for alligators.
    croc(3.0, (610.0, -800.0), (590.0, -810.0)),
    croc(2.2, (612.0, -798.0), (636.0, -802.0)),
    croc(2.7, (562.0, -752.0), (546.0, -766.0)),
    croc(3.2, (580.0, -972.0), (576.0, -950.0)),
    croc(2.0, (520.0, -965.0), (520.0, -945.0)),
    // One at each island.
    croc(3.1, (830.0, -800.0), (800.0, -770.0)),
    croc(2.6, (1060.0, 760.0), (1120.0, 820.0)),
    croc(2.9, (1090.0, -640.0), (1130.0, -600.0)),
];

/// Its own piece of the shore, looked up in the game's ground.
#[derive(Clone, Copy, Debug)]
pub struct Home {
    /// Where it lies in the sun.
    pub bank: Vec3,
    pub water: Vec2,
    /// The height of the still water.
    pub level: f32,
    /// How far from [`Home::water`] it goes at most.
    pub leash: f32,
}

/// The ground under water or beside it, below piers and boardwalks.
pub fn bed(solids: &World, p: Vec2, level: f32) -> f32 {
    solids.ground(p, level + 0.55, 0.0)
}

/// Room for something this wide that lies or stands at this height.
pub fn free(solids: &World, p: Vec2, y: f32, radius: f32) -> bool {
    solids.slide(p, radius, y + 0.2, y + 1.5).0.distance_squared(p) < 1e-6
}

impl Den {
    /// `None` where the ground is not as it should be: in a world without a wetland nobody lives there.
    pub fn home(&self, s: &Senses) -> Option<Home> {
        let level = (s.water)(self.water);
        if level < -50.0 || bed(s.solids, self.water, level) > level - 0.25 {
            return None;
        }
        let way = self.land - self.water;
        let steps = (way.length() / 0.25) as usize;
        let mut on = (0..=steps).map(|i| self.water + way * (i as f32 / steps as f32));
        let shore = on.find(|p| bed(s.solids, *p, level) >= level + 0.14)?;
        // Trunks and posts: beside them.
        let side = left(way.normalize_or_zero());
        let spots = [0.0, 1.2, -1.2, 2.4, -2.4, 3.6, -3.6].map(|x| shore + side * x);
        let room = 0.35 + 0.1 * self.length;
        let spot = spots.into_iter().find(|p| {
            let y = bed(s.solids, *p, level);
            y > level + 0.03 && y < level + 0.8 && free(s.solids, *p, y, room)
        })?;
        let leash = match (self.part, self.kind) {
            (Part::Mother, _) => 14.0,
            (_, Kind::Crocodile) => 18.0,
            _ => 26.0,
        };
        Some(Home { bank: lift(spot, bed(s.solids, spot, level)), water: self.water, level, leash })
    }
}

/// The nest, up the bank from where the mother lies.
pub fn nest(home: &Home, solids: &World) -> Vec3 {
    let up = (flat(home.bank) - home.water).normalize_or_zero();
    let p = flat(home.bank) + up * 2.9 + left(up) * 1.2;
    lift(p, solids.ground(p, home.bank.y + 1.2, 0.0))
}

// ---- boards -------------------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
pub struct Board {
    pub at: Vec3,
    /// Its front looks this way.
    pub yaw: f32,
    pub words: &'static str,
}

const ALLIGATORS: &str = "ALLIGATORS · WHERE IT BUBBLES, STAY OUT OF THE WATER";
const CROCODILES: &str = "CROCODILES · PROTECTED, SHY, AND RIGHT BEHIND YOU";

/// Where somebody comes to the water on foot, or steps out of a boat. The park lake's boards belong to `oc-animals`.
const BOARDS: [((f32, f32), f32, &str); 7] = [
    ((97.0, -750.0), -FRAC_PI_2, ALLIGATORS),
    ((214.0, -759.5), PI, ALLIGATORS),
    ((158.0, -953.0), 0.0, ALLIGATORS),
    ((219.0, -823.0), 0.0, ALLIGATORS),
    ((426.0, -838.0), -FRAC_PI_2, "THE LANDLORD LIVES HERE · HE COLLECTS IN PERSON"),
    ((604.0, -802.0), -FRAC_PI_2, CROCODILES),
    ((1050.0, -640.0), -FRAC_PI_2, CROCODILES),
];

impl Board {
    pub fn solid(&self) -> Obb {
        Obb::new(self.at + Vec3::Y * 0.9, Vec3::new(0.95, 1.8, 0.12), self.yaw, 0.0, Solid::Solid)
    }
    pub fn is_read_from(&self, at: Vec3) -> bool {
        let d = flat(at) - flat(self.at);
        d.length() < 2.6 && (at.y - self.at.y).abs() < 1.2 && d.dot(ahead(self.yaw)) > 0.0
    }
}

/// Each on the free dry ground nearest to its wish.
pub fn boards(solids: &World) -> Vec<Board> {
    let one = |((x, z), yaw, words): &((f32, f32), f32, &'static str)| {
        let p = dry_spot(solids, Vec2::new(*x, *z), 0.6, 9.0)?;
        Some(Board { at: p, yaw: *yaw, words })
    };
    BOARDS.iter().filter_map(one).collect()
}

/// The free level ground nearest to a wish, above all water.
pub fn dry_spot(solids: &World, wish: Vec2, radius: f32, reach: f32) -> Option<Vec3> {
    let good = |p: Vec2| {
        let y = solids.ground(p, 1.0, 0.0);
        let dry = y > if marsh(p) || p.x > 700.0 { SEA + 0.3 } else { -0.05 };
        let level = [Vec2::X, Vec2::Y].iter().all(|d| (solids.ground(p + *d * radius, 1.0, 0.0) - y).abs() < 0.45);
        (dry && level && y < 3.5 && free(solids, p, y, radius)).then_some(lift(p, y))
    };
    (0..(reach / 0.9) as usize)
        .flat_map(|ring| {
            let n = if ring == 0 { 1 } else { 4 + 4 * ring };
            (0..n).map(move |i| ahead(i as f32 * std::f32::consts::TAU / n as f32) * ring as f32 * 0.9)
        })
        .find_map(|off| good(wish + off))
}

/// Dry ground for something laid down by somebody who stands here: in front of them, beside them, or at their feet. `None` in the
/// water, and where nothing but a long way down is.
pub fn put_down(s: &Senses, feet: Vec3, yaw: f32) -> Option<Vec3> {
    let round = [0.0, 0.8, -0.8, 1.6, -1.6, 2.4, -2.4, PI].map(|a| flat(feet) + ahead(yaw + a) * 0.9);
    round.into_iter().chain([flat(feet)]).find_map(|p| {
        let y = s.solids.ground(p, feet.y + 0.5, 0.0);
        let good = (y - feet.y).abs() < 0.6 && (s.water)(p) < y + 0.05 && (p == flat(feet) || free(s.solids, p, y, 0.35));
        good.then_some(lift(p, y))
    })
}

// ---- the trapper --------------------------------------------------------------------------------------------------------

/// On the village's deck, by the rail on the water side.
pub const MAUD: Vec3 = Vec3::new(289.0, DECK, -816.6);
pub const MAUD_YAW: f32 = 0.0;
pub const BERTH: Vec2 = Vec2::new(281.4, -833.0);

/// Where a stray turns up, and what the trapper says about it.
pub struct Site {
    pub at: Vec2,
    pub reach: f32,
    pub says: &'static str,
    pub map: &'static str,
}
pub const SITES: [Site; 3] = [
    Site {
        at: Vec2::new(78.0, -733.0),
        reach: 9.0,
        says: "One has walked up onto the marsh road. Drivers are being polite about it. That won't last.",
        map: "THE STRAY ON THE MARSH ROAD IS ON YOUR MAP",
    },
    Site {
        at: Vec2::new(-80.8, -179.2),
        reach: 3.0,
        says: "The Ledger Motor Inn rang. Somebody is in the pool after hours, and it isn't a guest.",
        map: "THE MOTEL WITH THE POOL IS ON YOUR MAP",
    },
    Site {
        at: Vec2::new(-150.0, 552.0),
        reach: 14.0,
        says: "The park wants its lawn back. There's one lying on it like it paid for a ticket.",
        map: "THE LAWN BY THE PARK LAKE IS ON YOUR MAP",
    },
];

/// Whether an alligator let go here finds water by itself: out in the marsh, and wet within a few steps.
pub fn lets_go(solids: &World, at: Vec3) -> bool {
    let p = flat(at);
    marsh(p)
        && (0..24).any(|i| {
            let q = p + ahead(i as f32 * std::f32::consts::TAU / 8.0) * (2.0 + 3.0 * (i / 8) as f32);
            marsh(q) && bed(solids, q, SEA) < SEA - 0.2
        })
}
