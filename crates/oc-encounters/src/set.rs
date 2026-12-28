//! Who and what stands ready when a scene begins.

use crate::{
    dice::Dice,
    heading,
    memory::Known,
    place::{QUAYS, Spot},
    tale::Tale::{self, *},
    ways::{Ways, along},
};
use glam::Vec2;

pub const PEOPLE: usize = 4;
pub const CARS: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Look {
    /// 0xRRGGBB
    pub top: u32,
    pub legs: u32,
    pub hat: Option<u32>,
}
#[derive(Clone, Debug)]
pub struct Part {
    pub name: &'static str,
    pub seed: u32,
    pub at: Vec2,
    pub yaw: f32,
    pub look: Option<Look>,
    pub weapon: Option<&'static str>,
    /// Lives by it: the police may take them, and they do not run from a scream.
    pub crook: bool,
    /// Has done nothing: when the player hurts them the scene is over.
    pub mild: bool,
    /// Sits here from the start.
    pub sits: Option<(usize, u8)>,
    /// Goes back there when it is over.
    pub home: Option<(usize, u8)>,
}
#[derive(Clone, Debug)]
pub struct CarPart {
    pub model: &'static str,
    pub paint: u32,
    pub at: Vec2,
    pub yaw: f32,
    /// Half its length.
    pub half: f32,
    /// Lent to the player: getting in is no theft.
    pub lent: bool,
}
/// A box that is built. Heights are over the ground at its place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Brick {
    pub at: Vec2,
    /// Of its underside.
    pub up: f32,
    /// Across, up, along.
    pub size: [f32; 3],
    pub yaw: f32,
    pub colour: u32,
    pub solid: bool,
}
#[derive(Clone, Debug, Default)]
pub struct Set {
    pub people: Vec<Part>,
    pub cars: Vec<CarPart>,
    /// What stands there until everybody has gone.
    pub built: Vec<Brick>,
    /// What can be picked up.
    pub loose: Vec<Brick>,
    pub goal: Option<Vec2>,
}

/// They fit anybody, whatever the figure looks like.
const NAMES: [&str; 23] = [
    "Robin", "Kit", "Marlow", "Sunny", "Ash", "Jude", "Perry", "Indigo", "Blair", "Quill", "Sandy", "Frankie", "Lou", "Nico", "Wynn",
    "Ellis", "Billie", "Hollis", "Sage", "Rowan", "Emery", "Merle", "Ollie",
];
const PAINTS: [u32; 8] = [0xc8402f, 0x3d6fb0, 0xe0ddd0, 0x3a3f46, 0xd9a02c, 0x4c7a58, 0x7a2f4a, 0x2f8f8a];
const ORDINARY: [&str; 4] = ["mote_hatch", "linden_saloon", "halden_suv", "vireo_coupe"];
const FAST: [&str; 2] = ["skarv_gt", "vireo_coupe"];
/// Everybody keeps their car: it follows from who they are, so it is the same one when they come back.
pub fn own_car(tale: Tale, looks: u32) -> (&'static str, u32) {
    let models: &[&str] = if matches!(tale, Racer | Rematch) { &FAST } else { &ORDINARY };
    (models[looks as usize % models.len()], PAINTS[(looks >> 5) as usize % PAINTS.len()])
}
/// Of the longest of them.
const HALF: f32 = 2.5;
pub const VAN_HALF: f32 = 3.85;

pub fn name(seed: u32) -> &'static str {
    NAMES[seed as usize % NAMES.len()]
}
/// The seed that gives this name.
pub fn name_seed(name: &str) -> u32 {
    NAMES.iter().position(|n| *n == name).unwrap_or(0) as u32
}

const DARK: Look = Look { top: 0x2d3038, legs: 0x23262b, hat: Some(0x1f2226) };
const GREY: Look = Look { top: 0x6b6f75, legs: 0x2c2f36, hat: None };
const GUARD: Look = Look { top: 0x35506b, legs: 0x22303f, hat: Some(0x22303f) };
const COURIER: Look = Look { top: 0x8a5a2b, legs: 0x4a3a2c, hat: Some(0x5f8a3c) };
const APRON: Look = Look { top: 0xe8e2d2, legs: 0x4b4f57, hat: None };
const STAGE: Look = Look { top: 0x7a1f3d, legs: 0x1c1c24, hat: Some(0x1c1c24) };

/// The least width of pavement it needs.
pub fn width(tale: Tale) -> f32 {
    match tale {
        Shakedown | Cups => 2.9,
        _ => 1.4,
    }
}

struct Build<'a> {
    spot: Spot,
    dice: &'a mut Dice,
    set: Set,
}
impl Build<'_> {
    /// `ahead` along the street, `out` towards the road, from the middle of the pavement.
    fn at(&self, ahead: f32, out: f32) -> Vec2 {
        self.spot.walk + self.spot.way * ahead + self.spot.road * out
    }
    /// One who looks towards `to`.
    fn person(&mut self, at: Vec2, to: Vec2) -> &mut Part {
        let seed = self.dice.roll() >> 1;
        // Two of one name would be a riddle.
        let mut k = seed;
        while self.set.people.iter().any(|p| p.name == name(k)) {
            k += 1;
        }
        self.set.people.push(Part {
            name: name(k),
            seed,
            at,
            yaw: heading(to - at),
            look: None,
            weapon: None,
            crook: false,
            mild: true,
            sits: None,
            home: None,
        });
        self.set.people.last_mut().expect("just added")
    }
    fn crook(&mut self, at: Vec2, to: Vec2, look: Look) -> &mut Part {
        let p = self.person(at, to);
        (p.look, p.crook, p.mild) = (Some(look), true, false);
        p
    }
    fn car(&mut self, model: &'static str, behind: f32) -> &mut CarPart {
        let paint = PAINTS[self.dice.below(PAINTS.len())];
        let (at, yaw) = (self.spot.at - self.spot.way * behind, heading(self.spot.way));
        self.set.cars.push(CarPart { model, paint, at, yaw, half: HALF, lent: false });
        self.set.cars.last_mut().expect("just added")
    }
    fn any_car(&mut self) -> &'static str {
        ORDINARY[self.dice.below(ORDINARY.len())]
    }
    fn place(&mut self, ways: &Ways, off: (f32, f32)) -> Option<Vec2> {
        somewhere(ways, self.spot.at, off, self.dice)
    }
}

/// A place on the pavement so far off as the crow flies.
pub fn somewhere(ways: &Ways, from: Vec2, off: (f32, f32), dice: &mut Dice) -> Option<Vec2> {
    let (mut found, mut many) = (None, 0.0);
    for side in ways.sides.iter().filter(|s| !s.crossing) {
        let (a, b) = ways.ends(side);
        let at = a.lerp(b, dice.between(0.25, 0.75));
        if a.distance(b) > 16.0 && (off.0..off.1).contains(&at.distance(from)) {
            many += 1.0;
            if dice.unit() * many < 1.0 {
                found = Some(at);
            }
        }
    }
    found
}

/// Everything for one scene. `None` when the town has no place for a part of it.
pub fn build(tale: Tale, spot: Spot, ways: &Ways, old: Option<&Known>, dice: &mut Dice) -> Option<Set> {
    let mut b = Build { spot, dice, set: Set::default() };
    let (here, road) = (spot.walk, spot.road);
    match tale {
        Purse => {
            b.person(here, here + spot.way);
            let behind = b.at(-6.0, 0.0);
            b.crook(behind, here, DARK);
        }
        Stranded => {
            let at = b.at(-1.0, 0.0);
            let p = b.person(at, spot.at);
            p.home = Some((0, 0));
            let (model, paint) = own_car(tale, p.seed);
            b.car(model, 0.0).paint = paint;
        }
        Thief => {
            let model = b.any_car();
            b.car(model, 0.0);
            // At the door on the side of the pavement.
            b.crook(spot.at - road * 1.35, spot.at, DARK);
            let owner = b.at(-13.0, 0.0);
            b.person(owner, owner - spot.way).home = Some((0, 0));
        }
        Quarrel => {
            let (one, two) = (b.any_car(), b.any_car());
            b.car(one, 0.0);
            b.car(two, 5.4);
            let (p, q) = (b.at(-1.7, 0.0), b.at(-3.3, 0.0));
            b.person(p, q).home = Some((0, 0));
            b.person(q, p).home = Some((1, 0));
        }
        Hitcher => {
            let at = b.at(0.0, 0.7);
            b.person(at, at + road);
            b.set.goal = Some(b.place(ways, (330.0, 800.0))?);
        }
        Late => {
            let at = b.at(0.0, 0.7);
            b.person(at, at + road).look = Some(STAGE);
            b.set.goal = Some(b.place(ways, (380.0, 750.0))?);
        }
        Drunk => {
            b.person(here, here + road);
            b.set.goal = Some(b.place(ways, (110.0, 260.0))?);
        }
        Shoplifter => {
            let clerk = b.at(1.2, -0.9);
            b.person(clerk, clerk + road).look = Some(APRON);
            let thief = b.at(-1.0, 0.0);
            b.crook(thief, thief + road, GREY);
        }
        Parcel => {
            b.person(here, here + road).look = Some(COURIER);
            let lies = b.place(ways, (45.0, 120.0))?;
            (b.set.goal, b.set.loose) = (Some(lies), vec![parcel(lies)]);
        }
        Racer | Again | Rematch => {
            let p = b.person(spot.at, spot.at + spot.way);
            (p.sits, p.home) = (Some((0, 0)), Some((0, 0)));
            if tale != Racer {
                let known = old?;
                (p.name, p.seed) = (name(known.seed), known.looks);
            }
            let (model, paint) = own_car(tale, p.seed);
            b.car(model, 0.0).paint = paint;
        }
        Ferry => {
            let at = b.at(0.0, -0.4);
            b.person(at, at + road).look = Some(STAGE);
            let far = |q: &Vec2| (260.0..1300.0).contains(&q.distance(spot.at));
            let quay = QUAYS.into_iter().filter(far).min_by(|p, q| p.distance(spot.at).total_cmp(&q.distance(spot.at)))?;
            b.set.goal = Some(ways.lane(quay, None)?.at);
        }
        Bag => {
            let known = old?;
            let p = b.person(here, here + road);
            (p.name, p.seed) = (name(known.seed), known.looks);
        }
        Adrift => {
            let (boat, home) = spot.water?;
            b.person(here, boat);
            let model = if b.dice.chance(0.5) { "skerry_speedboat" } else { "harbour_rib" };
            b.set.cars.push(CarPart { model, paint: 0xd8662b, at: boat, yaw: 0.7, half: 4.0, lent: true });
            b.set.goal = Some(home);
        }
        Shakedown => {
            // The seller stands at the end of the stall, the two in front of it.
            let (seller, one, two) = (b.at(1.75, -0.5), b.at(0.5, 0.85), b.at(-0.8, 0.95));
            b.person(seller, one).look = Some(APRON);
            b.crook(one, seller, GREY);
            b.crook(two, seller, GREY).weapon = Some("bat");
            b.set.built = stall(b.at(0.0, -0.55), spot);
        }
        Van => {
            let van = b.car("tolvan_box", 0.0);
            (van.paint, van.half) = (0x3b5a78, VAN_HALF);
            let driver = b.person(spot.at, spot.at + spot.way);
            (driver.sits, driver.home) = (Some((0, 0)), Some((0, 0)));
            let walks = b.at(2.0, 0.0);
            b.person(walks, walks + spot.way).home = Some((0, 1));
            for p in &mut b.set.people {
                (p.look, p.weapon, p.mild) = (Some(GUARD), Some("pistol"), false);
            }
        }
        Busker => {
            let at = b.at(0.0, -0.4);
            b.person(at, at + road);
            let hat = Brick { at: at + road * 1.0, up: 0.0, size: [0.34, 0.12, 0.34], yaw: 0.4, colour: 0x3a2c22, solid: false };
            b.set.loose = vec![hat];
        }
        Cups => {
            let (at, table) = (b.at(0.0, -1.15), b.at(0.0, -0.35));
            b.crook(at, table, Look { top: 0xb8863c, legs: 0x3a3328, hat: Some(0x5a2f2a) });
            let friend = b.at(1.8, 0.5);
            b.crook(friend, table, GREY);
            let yaw = heading(road);
            b.set.built = vec![Brick { at: table, up: 0.0, size: [1.5, 0.78, 0.6], yaw, colour: 0x6b4a2f, solid: true }];
            b.set.loose = cups(table, spot, [0, 1, 2], 1, true);
            b.set.goal = Some(table);
        }
        Wallet => {
            let lies = b.at(0.0, 0.3);
            let owner = b.place(ways, (40.0, 110.0))?;
            b.person(owner, owner + spot.way);
            b.set.goal = Some(lies);
            b.set.loose = vec![Brick { at: lies, up: 0.0, size: [0.26, 0.08, 0.18], yaw: 0.8, colour: 0x8a4a22, solid: false }];
        }
        Cashpoint => {
            b.person(here, here - road);
            let waits = b.at(6.0, 2.4);
            b.crook(waits, here, DARK);
        }
        Photo => {
            b.person(here, here + road).look = Some(Look { top: 0xa8763e, legs: 0x5b5648, hat: Some(0x7b6a45) });
        }
        Thanks => {
            let known = old?;
            let p = b.person(here, here + road);
            (p.name, p.seed) = (name(known.seed), known.looks);
        }
        Grudge => {
            let known = old?;
            let p = b.crook(here, here + road, DARK);
            (p.name, p.seed, p.look) = (name(known.seed), known.looks, None);
            let friend = b.at(1.6, 0.3);
            b.crook(friend, here, DARK).weapon = Some("bat");
        }
    }
    debug_assert!(b.set.people.len() <= PEOPLE && b.set.cars.len() <= CARS);
    Some(b.set)
}

pub fn parcel(at: Vec2) -> Brick {
    Brick { at, up: 0.0, size: [0.44, 0.3, 0.34], yaw: 0.5, colour: 0xb08a55, solid: false }
}

/// A counter with fruit on it, and a roof on two posts.
fn stall(at: Vec2, spot: Spot) -> Vec<Brick> {
    let yaw = heading(spot.road);
    let brick = |along: f32, out: f32, up: f32, size: [f32; 3], colour: u32, solid: bool| Brick {
        at: at + spot.way * along + spot.road * out,
        up,
        size,
        yaw,
        colour,
        solid,
    };
    let mut all = vec![
        brick(0.0, 0.0, 0.0, [2.2, 0.85, 0.8], 0x7a5a3a, true),
        brick(-1.0, 0.0, 0.85, [0.08, 1.35, 0.08], 0x5a4632, true),
        brick(1.0, 0.0, 0.85, [0.08, 1.35, 0.08], 0x5a4632, true),
        brick(0.0, 0.1, 2.2, [2.5, 0.08, 1.2], 0xc8553d, true),
    ];
    for (i, colour) in [0xd8392b, 0xe39a2d, 0x7fa83a, 0xd9c23c].into_iter().enumerate() {
        all.push(brick(i as f32 * 0.5 - 0.75, 0.0, 0.85, [0.4, 0.16, 0.5], colour, false));
    }
    all
}

/// Which side of the table is a cup's place, seen from the street: 0 left, 1 middle, 2 right.
pub fn cup_place(table: Vec2, spot: Spot, place: f32) -> Vec2 {
    // Who stands on the road side and looks at the houses has their left at...
    let left = crate::left(-spot.road);
    table + left * (1.0 - place) * 0.46 + spot.road * 0.05
}
/// `places` says where each cup stands. With `shown` the cup with the pea is tipped over it.
pub fn cups(table: Vec2, spot: Spot, places: [usize; 3], pea: usize, shown: bool) -> Vec<Brick> {
    moving_cups(table, spot, places.map(|p| p as f32), shown.then_some(pea))
}
/// The same while they slide.
pub fn moving_cups(table: Vec2, spot: Spot, places: [f32; 3], shown: Option<usize>) -> Vec<Brick> {
    let yaw = heading(spot.road);
    let mut all = Vec::with_capacity(4);
    for (i, place) in places.into_iter().enumerate() {
        let at = cup_place(table, spot, place);
        let up = if shown == Some(i) { 0.98 } else { 0.78 };
        all.push(Brick { at, up, size: [0.16, 0.18, 0.16], yaw, colour: 0xc9b48a, solid: false });
        if shown == Some(i) {
            all.push(Brick { at, up: 0.78, size: [0.07, 0.07, 0.07], yaw, colour: 0xd8392b, solid: false });
        }
    }
    all
}

/// Where the guard of the van takes the bag, so many metres along the pavement from the van.
pub fn errand(ways: &Ways, van: Vec2, way: Vec2, metres: f32) -> Vec2 {
    let Some((side, at)) = ways.pavement(van) else { return van + way * metres };
    let (a, b) = ways.ends(&ways.sides[side]);
    let line = if (b - a).dot(way) > 0.0 { [a, b] } else { [b, a] };
    let done = line[0].distance(at);
    along(&line, (done + metres).min(line[0].distance(line[1]) - 1.0))
}
