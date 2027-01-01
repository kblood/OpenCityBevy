//! All places: where, when, who does what there. The map: x grows to the east, where the sea is, z to the south. Every place was
//! looked up in the city's own data to be clear of roads, trees, lamps, missions and hideouts; the tests hold the distances.

use crate::{
    fireworks,
    games::{self, Court, Game},
    hours,
    hours::{
        Days::{Every, Fireworks, Only, Work},
        FRIDAY, SATURDAY, When,
    },
    volley, wheel,
};
use glam::{Vec2, Vec3};
use std::f32::consts::{FRAC_PI_2, PI};

/// What somebody does at a spot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Does {
    Stand,
    Talk,
    Film,
    Guitar,
    /// On a bench, whose seat is 0.45 high; `Eat` with something in the hand.
    Bench,
    Eat,
    /// Low on the sand or on a log.
    Low {
        seat: f32,
    },
    Lie,
    Dance,
    Cheer,
    Guard,
    Dj,
    Drum,
    Sing,
    Strum,
    Paint,
    Knead,
    Hammer,
    Hoe,
    /// One of the four of the volleyball game.
    Volley(u8),
    /// One of those who play on a court.
    Play {
        who: u8,
        on: Court,
    },
    /// Round and round near the spot, out in the water.
    Swim,
    /// To and fro between the spot and another place.
    Wade {
        to: Vec2,
    },
    Jog {
        to: Vec2,
    },
    Skate {
        to: Vec2,
    },
    Sweep {
        to: Vec2,
    },
    Carry {
        to: Vec2,
    },
    /// In a cabin of the wheel.
    Cabin(u8),
}
impl Does {
    /// The other end of the way.
    pub fn to(self) -> Option<Vec2> {
        match self {
            Does::Wade { to } | Does::Jog { to } | Does::Skate { to } | Does::Sweep { to } | Does::Carry { to } => Some(to),
            _ => None,
        }
    }
    /// They keep exactly to their spot, whatever stands there: a bench, a stage.
    pub fn fixed(self) -> bool {
        use Does::*;
        matches!(
            self,
            Bench | Eat | Low { .. } | Lie | Dance | Cheer | Guard | Dj | Drum | Sing | Strum | Paint | Knead | Hammer | Hoe | Cabin(_)
        )
    }
    /// They can be spoken to.
    pub fn listens(self) -> bool {
        !matches!(
            self,
            Does::Cabin(_)
                | Does::Swim
                | Does::Jog { .. }
                | Does::Skate { .. }
                | Does::Volley(_)
                | Does::Play { .. }
                | Does::Sing
                | Does::Drum
        )
    }
}

/// What somebody wears for it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Wear {
    #[default]
    Own,
    /// Shorts and a light shirt.
    Light,
    /// `0xrrggbb` for the top, the legs and a cap.
    Work(u32, u32, u32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub at: Vec2,
    /// So far over the ground there.
    pub up: f32,
    pub yaw: f32,
    pub does: Does,
    pub wear: Wear,
    /// Part of the place: they do not come and go before everybody's eyes, because they could not walk there.
    pub stays: bool,
    /// From the gate they go by these places, and back by them too: round a counter, or through the only door.
    pub by: [Option<Vec2>; 3],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lit {
    /// While it is open.
    Open,
    /// Every night.
    Night,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bulb {
    pub at: Vec2,
    pub up: f32,
    pub reach: f32,
    /// `0xrrggbb`
    pub colour: u32,
}

/// What an event is called on the map, and what the radio says when it begins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Event {
    pub name: &'static str,
    pub news: &'static str,
}

#[derive(Clone, Debug)]
pub struct Venue {
    pub id: &'static str,
    pub middle: Vec2,
    /// Everything of it is within this distance of `middle`.
    pub reach: f32,
    pub when: When,
    /// A roof: rain does not matter.
    pub roof: bool,
    /// Those who walk past in the street join in, and walk on afterwards.
    pub town: bool,
    /// Where people come from and go to.
    pub gate: Vec2,
    /// In the order in which they are filled.
    pub spots: Vec<Spot>,
    pub lit: Lit,
    pub bulbs: Vec<Bulb>,
    /// Sound, volume and place.
    pub music: Option<(&'static str, f32, Vec2)>,
    /// The things that stand here only while it is open: a key of [`shapes::sets`](crate::shapes::sets).
    pub set: Option<&'static str>,
    pub event: Option<Event>,
    /// The economy's shops here, by their id.
    pub stalls: &'static [&'static str],
}

impl Venue {
    /// The court they play on here, if it is one.
    pub fn court(&self) -> Option<Court> {
        self.spots.first().and_then(|s| if let Does::Play { on, .. } = s.does { Some(on) } else { None })
    }
}

/// A stall: whoever buys stands at `counter`, whoever sells at `keeper`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stall {
    pub id: &'static str,
    pub counter: Vec2,
    pub keeper: Vec2,
    pub cloth: u32,
}
const fn stall(id: &'static str, counter: [f32; 2], keeper: [f32; 2], cloth: u32) -> Stall {
    Stall { id, counter: Vec2::from_array(counter), keeper: Vec2::from_array(keeper), cloth }
}
/// The stalls that sell. Their places are those of the shops with the same id in the economy, whose keepers stand in them.
pub const STALLS: [Stall; 8] = [
    stall("stall-beach", [617.9, -203.0], [616.0, -203.0], 0x3aa6b8),
    stall("stall-grill", [608.1, 148.0], [610.0, 148.0], 0xc8503a),
    stall("stall-ices", [608.1, 172.0], [610.0, 172.0], 0xe89ab0),
    stall("stall-bakery", [40.0, 71.9], [40.0, 70.0], 0xd8a24a),
    stall("stall-greens", [80.0, 45.9], [80.0, 44.0], 0x5a9a4a),
    stall("stall-market", [90.0, 45.9], [90.0, 44.0], 0xc8503a),
    stall("stall-fair", [566.0, -111.1], [566.0, -113.0], 0xd860a0),
    stall("stall-club", [566.1, -31.0], [568.0, -31.0], 0x30303a),
];
/// Stalls where there is only something to look at, by the middle of whoever stands in them; all face south. The market has the
/// Plaza between the mini golf and the basketball court, and north of the arcade.
pub const MARKET: [(Vec2, u32); 4] = [
    (Vec2::new(75.0, 44.0), 0x4a78b8),
    (Vec2::new(85.0, 44.0), 0xe0c050),
    (Vec2::new(95.0, 44.0), 0x9a5ab0),
    (Vec2::new(100.0, 44.0), 0x4aa890),
];
pub const BOOTHS: [(Vec2, u32); 2] = [(Vec2::new(560.0, -113.0), 0x4a78b8), (Vec2::new(572.0, -113.0), 0xe0c050)];

/// The parasols of the beach, each with two towels: the pole, and which way the feet point.
pub const PARASOLS: [(Vec2, f32); 6] = [
    (Vec2::new(627.0, -268.0), 1.45),
    (Vec2::new(635.0, -262.0), 1.7),
    (Vec2::new(626.0, -255.0), 1.6),
    (Vec2::new(637.5, -252.0), 1.3),
    (Vec2::new(628.0, -188.0), 1.55),
    (Vec2::new(636.0, -194.0), 1.75),
];
/// The two towels under a parasol: the hips of whoever lies there.
pub fn towels((pole, yaw): (Vec2, f32)) -> [Vec2; 2] {
    let left = Vec2::new(yaw.cos(), -yaw.sin());
    [pole + left * 0.95, pole - left * 0.95]
}
/// The middle of the volleyball court; its long side runs along z.
pub const COURT: Vec2 = Vec2::new(630.0, -235.0);
/// The lifeguard's tower and the height of its floor.
pub const TOWER: Vec2 = Vec2::new(641.0, -212.0);
pub const TOWER_UP: f32 = 1.6;
pub const FIRE: Vec2 = Vec2::new(629.0, -284.0);
/// The logs round the fire: how far from it, and their directions.
pub const LOGS: (f32, [f32; 5]) = (2.7, [0.3, 1.5, 2.7, 3.9, 5.1]);
/// The top of a log.
pub const LOG: f32 = 0.34;
/// Benches of the boardwalk and the fair: the middle, and which way one looks from them.
pub const BENCHES: [(Vec2, f32); 5] = [
    (Vec2::new(610.0, 155.0), FRAC_PI_2),
    (Vec2::new(610.0, 178.5), FRAC_PI_2),
    (Vec2::new(610.0, 206.0), FRAC_PI_2),
    (Vec2::new(566.0, -121.0), FRAC_PI_2),
    (Vec2::new(566.0, -125.0), FRAC_PI_2),
];
pub const EASELS: [Vec2; 2] = [Vec2::new(610.35, 184.0), Vec2::new(610.35, 189.0)];
/// The low walls the skaters use, along z: middles.
pub const LEDGES: [Vec2; 3] = [Vec2::new(609.6, 300.0), Vec2::new(609.6, 325.0), Vec2::new(609.6, 350.0)];
/// The club's floor: the smallest and the largest corner, and its height.
pub const CLUB: (Vec2, Vec2) = (Vec2::new(549.0, -38.0), Vec2::new(569.0, -24.0));
pub const CLUB_UP: f32 = 0.1;
/// Under the club's roof, the only one there is. The queue before the door is not.
pub fn roofed(p: Vec2) -> bool {
    p.cmpge(CLUB.0 - 0.6).all() && p.cmple(CLUB.1 + 0.6).all()
}
/// The stage of the concert. The listeners stand where the market is on another day.
pub const STAGE: (Vec2, Vec2) = (Vec2::new(78.0, 22.0), Vec2::new(98.0, 32.0));
pub const STAGE_UP: f32 = 0.9;
/// Boxes on the way: the stack, and where they are put down.
pub const DELIVERY: (Vec2, Vec2) = (Vec2::new(80.0, 95.5), Vec2::new(75.5, 98.0));
pub const CARGO: (Vec2, Vec2) = (Vec2::new(609.0, 441.6), Vec2::new(609.0, 456.2));
/// The building site and the garden: their middles.
pub const SITE: Vec2 = Vec2::new(270.0, 60.0);
pub const GARDEN: Vec2 = Vec2::new(89.5, -231.0);
/// The beds of the garden, rows along x: their z and their half length.
pub const BEDS: ([f32; 5], f32) = ([-243.0, -237.0, -231.0, -225.0, -219.0], 6.5);

const VEST: Wear = Wear::Work(0xe07b28, 0x3b4654, 0xe6c243);
const WHITES: Wear = Wear::Work(0xe8e6de, 0x5a6470, 0xf0ede4);
const GREEN: Wear = Wear::Work(0x4f7f4a, 0x5a4f3c, 0xc8b060);
const BLUE: Wear = Wear::Work(0x35618c, 0x2c3644, 0xd07030);
const RED: Wear = Wear::Work(0xd0402e, 0x343a44, 0xe8d8b8);

/// Facing from one place to another.
fn towards(from: Vec2, to: Vec2) -> f32 {
    let d = to - from;
    d.x.atan2(d.y)
}
const fn spot(x: f32, z: f32, yaw: f32, does: Does) -> Spot {
    Spot { at: Vec2::new(x, z), up: 0.0, yaw, does, wear: Wear::Own, stays: false, by: [None; 3] }
}
impl Spot {
    const fn wears(self, wear: Wear) -> Spot {
        Spot { wear, ..self }
    }
    const fn stays(self, up: f32) -> Spot {
        Spot { up, stays: true, ..self }
    }
    const fn on(self, up: f32) -> Spot {
        Spot { up, ..self }
    }
    const fn by(self, x: f32, z: f32) -> Spot {
        Spot { by: [Some(Vec2::new(x, z)), None, None], ..self }
    }
    /// Behind a counter that is sold over to the south: past its eastern end.
    const fn behind(self) -> Spot {
        self.by(self.at.x + 1.95, self.at.y + 0.6)
    }
    /// How many places they go by.
    pub fn legs(&self) -> usize {
        self.by.iter().flatten().count()
    }
}
/// Into the club: round the ropes of the queue and in at the gap of the rail. The third place is for whoever goes behind the desk.
const DOOR: [Option<Vec2>; 3] = [Some(Vec2::new(552.5, -20.6)), Some(Vec2::new(552.15, -25.2)), None];
const DESK: [Option<Vec2>; 3] = [DOOR[0], DOOR[1], Some(Vec2::new(561.1, -36.0))];
const fn bulb(x: f32, z: f32, up: f32, reach: f32, colour: u32) -> Bulb {
    Bulb { at: Vec2::new(x, z), up, reach, colour }
}

const EAST: f32 = FRAC_PI_2;
const WEST: f32 = -FRAC_PI_2;
const SOUTH: f32 = 0.0;
const NORTH: f32 = PI;
const WARM: u32 = 0xffd9a0;

/// Where people reach the beach, and where the promenade meets the street.
const BEACH_GATE: Vec2 = Vec2::new(604.0, -205.0);

/// The beach's season, as the places see it (`oc_sky::season`): the share of the usual towels, parasols, games and bathers, the share
/// of the usual walkers, and whether the walkers wear their own clothes. The usual beach is all 1 and light clothes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shore {
    pub towels: f32,
    pub walkers: f32,
    pub plain: bool,
}
impl Default for Shore {
    fn default() -> Shore {
        Shore { towels: 1.0, walkers: 1.0, plain: false }
    }
}

/// From these shares on: the towels and the parasols are out from spring to summer only, the lifeguard and the volleyball game
/// are on, and bathers go into the water in summer only.
pub const TOWELS_FROM: f32 = 0.5;
pub const GAME_FROM: f32 = 0.5;
pub const WATER_FROM: f32 = 1.0;
/// The key of the beach's stable choices, so they are not those of another place.
const BEACH_KEY: u64 = 0x6265_6163;

/// The spots of a place that the season lets be used, in order. The beach thins its towels and walkers by a stable choice per spot
/// and day, and takes its game and lifeguard all or none; every other place keeps all of its spots at any share.
pub fn slots(venue: &Venue, day: u32, shore: Shore) -> Vec<usize> {
    let beach = venue.id == "beach";
    let walking = if beach { walkers_used(venue, day, shore) } else { Vec::new() };
    venue.spots.iter().enumerate().filter(|(s, spot)| !beach || used_on_beach(*s, spot, day, shore, &walking)).map(|(s, _)| s).collect()
}

/// The beach's walking spots that the season keeps: the share of them, rounded up so that a cold season still has somebody, and of
/// those the ones with the lowest stable choice for the day. The share sets how many walk; the day sets which spots.
fn walkers_used(venue: &Venue, day: u32, shore: Shore) -> Vec<usize> {
    let mut walking: Vec<usize> =
        venue.spots.iter().enumerate().filter(|(_, s)| matches!(s.does, Does::Jog { .. } | Does::Talk)).map(|(s, _)| s).collect();
    let keep = ((shore.walkers * walking.len() as f32).ceil() as usize).min(walking.len());
    let choice = |s: usize| hours::share(&[day as u64, BEACH_KEY, s as u64]);
    walking.sort_by(|a, b| choice(*a).total_cmp(&choice(*b)));
    walking.truncate(keep);
    walking
}

fn used_on_beach(s: usize, spot: &Spot, day: u32, shore: Shore, walking: &[usize]) -> bool {
    let pick = || hours::share(&[day as u64, BEACH_KEY, s as u64]);
    match spot.does {
        Does::Lie | Does::Low { .. } => shore.towels >= TOWELS_FROM && pick() < shore.towels,
        Does::Jog { .. } | Does::Talk => walking.contains(&s),
        Does::Swim | Does::Wade { .. } => shore.towels >= WATER_FROM && pick() < shore.towels,
        Does::Volley(_) | Does::Guard => shore.towels >= GAME_FROM,
        _ => true,
    }
}

/// What a spot's people wear: on the beach in autumn and winter the walkers wear their own clothes, not the light ones.
/// The cold-beach clothes of a walker: a dark jacket, dark trousers and a cap.
const PLAIN_TOP: u32 = 0x46505c;
const PLAIN_LEGS: u32 = 0x2c323c;
const PLAIN_CAP: u32 = 0x46505c;

pub fn dressed(venue: &Venue, spot: &Spot, shore: Shore) -> Wear {
    match spot.does {
        // A cold beach: the walkers and talkers keep their jackets on (a hoodie and a beanie, the nearest the outfit allows).
        Does::Jog { .. } | Does::Talk if venue.id == "beach" && shore.plain => Wear::Work(PLAIN_TOP, PLAIN_LEGS, PLAIN_CAP),
        _ => spot.wear,
    }
}

fn beach() -> Venue {
    let mut spots = vec![spot(TOWER.x + 0.5, TOWER.y, EAST, Does::Guard).wears(RED).stays(TOWER_UP).by(637.2, TOWER.y)];
    for i in 0..4u8 {
        let home = COURT + volley::HOMES[i as usize];
        let plays = spot(home.x, home.y, if i < 2 { SOUTH } else { NORTH }, Does::Volley(i)).wears(Wear::Light);
        // Those beyond the net go round it.
        spots.push(if i < 2 { plays.by(COURT.x - 6.0, COURT.y - 1.0) } else { plays });
    }
    let lying = PARASOLS.iter().flat_map(|p| towels(*p).map(|at| (at, p.1)));
    let lying: Vec<Spot> = lying
        .enumerate()
        .map(|(i, (at, yaw))| spot(at.x, at.y, yaw, if i % 3 == 1 { Does::Low { seat: 0.02 } } else { Does::Lie }).wears(Wear::Light))
        .collect();
    // One towel of each parasol first, and between them those who move.
    spots.extend(lying.iter().step_by(2));
    spots.extend([
        spot(672.0, -240.0, EAST, Does::Swim).wears(Wear::Light),
        spot(645.5, -170.0, NORTH, Does::Jog { to: Vec2::new(645.5, -300.0) }).wears(Wear::Light),
        spot(674.0, -262.0, EAST, Does::Swim).wears(Wear::Light),
        spot(655.0, -284.0, SOUTH, Does::Wade { to: Vec2::new(656.5, -250.0) }).wears(Wear::Light),
        spot(647.5, -296.0, SOUTH, Does::Jog { to: Vec2::new(647.5, -174.0) }).wears(Wear::Light),
        spot(671.0, -190.0, EAST, Does::Swim).wears(Wear::Light),
        spot(620.6, -201.0, WEST, Does::Talk).wears(Wear::Light),
        spot(619.6, -200.6, EAST, Does::Talk).wears(Wear::Light),
    ]);
    spots.extend(lying.iter().skip(1).step_by(2));
    Venue {
        id: "beach",
        middle: Vec2::new(636.0, -230.0),
        reach: 78.0,
        when: When::new(Every, 9.0, 19.0),
        roof: false,
        town: false,
        gate: BEACH_GATE,
        spots,
        lit: Lit::Night,
        bulbs: vec![bulb(616.8, -203.0, 2.3, 11.0, WARM)],
        music: None,
        set: Some("parasols"),
        event: None,
        stalls: &["stall-beach"],
    }
}

fn bonfire() -> Venue {
    let round = |a: f32, r: f32| FIRE + Vec2::new(a.sin(), a.cos()) * r;
    let mut spots = Vec::new();
    // Beside the fire and not between the logs, so that he can walk there.
    let player = round(0.9, 3.0);
    spots.push(spot(player.x, player.y, towards(player, FIRE), Does::Guitar).wears(Wear::Light));
    for (i, a) in LOGS.1.into_iter().enumerate() {
        let left = Vec2::new(a.cos(), -a.sin()) * if i % 2 == 0 { 0.42 } else { -0.38 };
        for side in [left, -left] {
            let at = round(a, LOGS.0) + side;
            spots.push(spot(at.x, at.y, towards(at, FIRE), Does::Low { seat: LOG }).wears(if i % 2 == 0 {
                Wear::Light
            } else {
                Wear::Own
            }));
        }
    }
    let (a, b) = (round(3.3, 4.6), round(3.55, 4.6));
    spots.insert(4, spot(a.x, a.y, towards(a, b), Does::Talk));
    spots.insert(5, spot(b.x, b.y, towards(b, a), Does::Talk));
    let d = round(2.1, 4.3);
    spots.insert(7, spot(d.x, d.y, towards(d, FIRE), Does::Dance).wears(Wear::Light));
    Venue {
        id: "bonfire",
        middle: FIRE,
        reach: 8.0,
        when: When::new(Every, 19.5, 1.0),
        roof: false,
        town: false,
        gate: BEACH_GATE,
        spots,
        lit: Lit::Open,
        bulbs: vec![bulb(FIRE.x, FIRE.y, 1.3, 13.0, 0xff9a4a)],
        music: Some(("fire", 0.7, FIRE)),
        set: None,
        event: Some(Event { name: "Bonfire on the beach", news: "They have lit the bonfire on the beach. Bring a song." }),
        stalls: &[],
    }
}

fn boardwalk() -> Venue {
    let eat = |i: usize, off: f32| spot(BENCHES[i].0.x, BENCHES[i].0.y + off, BENCHES[i].1, Does::Eat);
    let paint = |i: usize| spot(EASELS[i].x - 0.85, EASELS[i].y, EAST, Does::Paint);
    let spots = vec![
        spot(609.8, 162.0, WEST, Does::Guitar),
        paint(0),
        eat(0, 0.45),
        spot(607.6, 161.2, EAST, Does::Stand),
        spot(607.5, 163.2, EAST, Does::Film),
        paint(1),
        eat(1, -0.4),
        eat(0, -0.45),
        spot(608.3, 185.4, towards(Vec2::new(608.3, 185.4), EASELS[0]), Does::Stand),
        spot(608.6, 200.0, SOUTH, Does::Talk),
        spot(608.6, 201.1, NORTH, Does::Talk),
        eat(1, 0.45),
        spot(BENCHES[2].0.x, BENCHES[2].0.y, EAST, Does::Bench),
        spot(607.6, 150.6, SOUTH, Does::Stand),
    ];
    Venue {
        id: "boardwalk",
        middle: Vec2::new(609.5, 176.0),
        reach: 40.0,
        when: When::new(Every, 10.0, 22.0),
        roof: false,
        town: true,
        gate: Vec2::new(605.0, 195.0),
        spots,
        lit: Lit::Night,
        bulbs: vec![bulb(609.0, 148.0, 2.3, 9.0, WARM), bulb(609.0, 172.0, 2.3, 9.0, 0xffc8d8), bulb(610.2, 186.5, 2.6, 8.0, WARM)],
        music: None,
        set: Some("easels"),
        event: None,
        stalls: &["stall-grill", "stall-ices"],
    }
}

fn skate() -> Venue {
    let line =
        |x: f32, a: f32, b: f32| spot(x, a, if b > a { SOUTH } else { NORTH }, Does::Skate { to: Vec2::new(x, b) }).wears(Wear::Light);
    let ledge = |i: usize, z: f32, yaw: f32| spot(LEDGES[i].x, LEDGES[i].y + z, yaw, Does::Low { seat: 0.42 });
    Venue {
        id: "skaters",
        middle: Vec2::new(609.5, 326.0),
        reach: 42.0,
        when: When::new(Every, 14.0, 21.0),
        roof: false,
        town: false,
        gate: Vec2::new(605.0, 322.0),
        spots: vec![
            line(608.2, 292.0, 362.0),
            ledge(1, 0.7, WEST),
            line(611.2, 360.0, 290.0),
            ledge(1, -0.6, WEST),
            line(607.4, 356.0, 296.0),
            spot(607.7, 337.0, SOUTH, Does::Film),
            ledge(2, 0.2, EAST),
        ],
        lit: Lit::Night,
        bulbs: vec![bulb(609.6, 313.0, 4.2, 14.0, 0xe8f0ff), bulb(609.6, 338.0, 4.2, 14.0, 0xe8f0ff)],
        music: None,
        set: None,
        event: None,
        stalls: &[],
    }
}

fn club() -> Venue {
    let mut spots = vec![
        Spot { by: DESK, ..spot(559.0, -36.7, SOUTH, Does::Dj).stays(CLUB_UP) },
        spot(553.9, -23.0, SOUTH, Does::Guard).wears(Wear::Work(0x16171c, 0x16171c, 0x101014)),
    ];
    let queue = |i: usize| spot(551.4 - i as f32 * 1.05, -22.4, EAST, if i % 3 == 1 { Does::Film } else { Does::Stand });
    let dancers =
        [(557.2, -31.0), (559.6, -29.8), (561.2, -32.2), (555.6, -28.8), (558.4, -33.2), (562.0, -28.4), (556.0, -33.0), (560.2, -27.6)];
    let dancer = |i: usize| {
        let (x, z) = dancers[i];
        // Two by two they face each other, the rest the one who plays.
        let yaw = if i < 6 { towards(Vec2::new(x, z), Vec2::from(dancers[i ^ 1])) } else { NORTH };
        Spot { by: DOOR, ..spot(x, z, yaw, Does::Dance).on(CLUB_UP) }
    };
    let guest = |x: f32, z: f32, yaw: f32| Spot { by: DOOR, ..spot(x, z, yaw, Does::Talk) };
    spots.extend([dancer(0), dancer(1), queue(0), queue(1), dancer(2), dancer(3), queue(2), dancer(4), dancer(5)]);
    spots.extend([guest(565.9, -28.6, EAST), guest(565.6, -29.7, SOUTH), queue(3), dancer(6), dancer(7), queue(4)]);
    Venue {
        id: "club",
        middle: Vec2::new(557.5, -29.0),
        reach: 17.0,
        when: When::new(Every, 21.0, 4.0),
        roof: true,
        town: false,
        gate: Vec2::new(545.0, -18.0),
        spots,
        lit: Lit::Open,
        bulbs: vec![
            bulb(556.5, -31.0, 3.2, 9.0, 0xff4a8a),
            bulb(561.5, -31.0, 3.2, 9.0, 0x4a8aff),
            bulb(567.0, -31.0, 3.0, 8.0, WARM),
            bulb(552.0, -22.8, 3.0, 9.0, 0xc070ff),
        ],
        music: Some(("dance", 0.9, Vec2::new(559.0, -36.0))),
        set: None,
        event: Some(Event {
            name: "The Tin Gull",
            news: "Doors are open at The Tin Gull, down on the club street. The queue is short, still.",
        }),
        stalls: &["stall-club"],
    }
}

fn fair() -> Venue {
    let booth = |i: usize| spot(BOOTHS[i].0.x, BOOTHS[i].0.y, SOUTH, Does::Stand).wears(RED).behind();
    let eat = |i: usize, off: f32| spot(BENCHES[i].0.x, BENCHES[i].0.y + off, BENCHES[i].1, Does::Eat);
    let wheel = |x: f32, z: f32, does: Does| spot(x, z, towards(Vec2::new(x, z), wheel::FOOT), does);
    Venue {
        id: "funfair",
        middle: Vec2::new(577.0, -125.0),
        reach: 26.0,
        when: When::new(Every, 15.0, 23.0),
        roof: false,
        town: false,
        gate: Vec2::new(562.0, -108.0),
        spots: vec![
            booth(0),
            booth(1),
            spot(wheel::FOOT.x, wheel::FOOT.y, EAST, Does::Cabin(2)).stays(0.0),
            wheel(578.5, -120.5, Does::Film),
            spot(560.0, -122.6, NORTH, Does::Hammer),
            spot(561.9, -122.0, WEST, Does::Cheer),
            spot(wheel::FOOT.x, wheel::FOOT.y, EAST, Does::Cabin(5)).stays(0.0),
            eat(3, 0.4),
            spot(572.4, -110.9, NORTH, Does::Stand),
            wheel(585.5, -120.0, Does::Talk),
            wheel(586.6, -120.4, Does::Talk),
            eat(3, -0.45),
            eat(4, 0.4),
            spot(wheel::FOOT.x, wheel::FOOT.y, EAST, Does::Cabin(7)).stays(0.0),
            spot(559.6, -110.8, NORTH, Does::Talk),
        ],
        lit: Lit::Open,
        bulbs: vec![
            bulb(566.0, -112.2, 2.3, 9.0, 0xffc0e0),
            bulb(582.0, -125.5, 3.4, 13.0, WARM),
            bulb(560.0, -121.0, 3.6, 10.0, 0xffe08a),
            bulb(577.0, -112.0, 4.0, 13.0, WARM),
        ],
        music: None,
        set: None,
        event: Some(Event { name: "Funfair", news: "The funfair by the beach is open, and the wheel is turning. Five dollars a ride." }),
        stalls: &["stall-fair"],
    }
}

fn market() -> Venue {
    let seller = |i: usize| spot(MARKET[i].0.x, MARKET[i].0.y, SOUTH, Does::Stand).wears(GREEN).behind();
    let buyer = |x: f32, does: Does| spot(x, 46.0, NORTH, does);
    Venue {
        id: "market",
        middle: Vec2::new(87.5, 48.0),
        reach: 22.0,
        when: When::new(Only(SATURDAY), 8.0, 15.0),
        roof: false,
        town: true,
        gate: Vec2::new(90.2, 61.0),
        spots: vec![
            seller(0),
            seller(1),
            seller(2),
            seller(3),
            buyer(75.3, Does::Stand),
            buyer(94.5, Does::Talk),
            buyer(85.4, Does::Stand),
            spot(92.0, 55.0, SOUTH, Does::Guitar),
            buyer(99.8, Does::Film),
            spot(80.0, 52.0, EAST, Does::Talk),
            spot(81.1, 52.0, WEST, Does::Talk),
            buyer(95.7, Does::Stand),
            spot(91.0, 57.2, NORTH, Does::Stand),
            spot(89.4, 58.4, NORTH, Does::Film),
            buyer(74.2, Does::Talk),
        ],
        lit: Lit::Open,
        bulbs: Vec::new(),
        music: None,
        set: Some("market"),
        event: Some(Event { name: "Saturday market", news: "It is Saturday, and the market is on at the Plaza until three." }),
        stalls: &["stall-greens", "stall-market"],
    }
}

fn concert() -> Venue {
    let band = |x: f32, z: f32, does: Does| spot(x, z, SOUTH, does).stays(STAGE_UP);
    let mut spots = vec![
        band(88.0, 30.4, Does::Sing),
        band(88.0, 25.6, Does::Drum).stays(STAGE_UP + 0.3),
        band(84.0, 29.2, Does::Strum),
        band(92.0, 29.0, Does::Strum),
    ];
    for i in 0..14 {
        let (row, seat) = (i / 5, i % 5);
        // The rows stand in the gaps of those before them.
        let at = Vec2::new(83.6 + seat as f32 * 2.1 + (row % 2) as f32 * 1.0, 35.6 + row as f32 * 1.9);
        let does = [Does::Cheer, Does::Dance, Does::Film, Does::Cheer][(i * 7 + row) % 4];
        spots.push(spot(at.x, at.y, towards(at, Vec2::new(88.0, 27.0)), does));
    }
    Venue {
        id: "concert",
        middle: Vec2::new(88.0, 32.0),
        reach: 20.0,
        when: When::new(Only(FRIDAY), 19.0, 23.0),
        roof: false,
        town: true,
        gate: Vec2::new(96.0, 50.0),
        spots,
        lit: Lit::Open,
        bulbs: vec![
            bulb(82.0, 30.0, 4.8, 12.0, 0xff7a4a),
            bulb(88.0, 28.0, 4.8, 12.0, 0xfff0d0),
            bulb(94.0, 30.0, 4.8, 12.0, 0x5a8aff),
            bulb(88.0, 37.0, 4.0, 12.0, 0xc080ff),
        ],
        music: Some(("band", 1.0, Vec2::new(88.0, 29.0))),
        set: Some("stage"),
        event: Some(Event {
            name: "Open-air concert",
            news: "Friday night, and there is a band on the Plaza. It costs nothing to listen.",
        }),
        stalls: &[],
    }
}

fn shells() -> Venue {
    let watcher = |i: usize| {
        let at = Vec2::new(636.0 + (i % 4) as f32 * 2.4, -176.0 - (i / 4) as f32 * 2.0);
        spot(at.x, at.y, towards(at, fireworks::RACK), [Does::Film, Does::Cheer, Does::Stand, Does::Cheer][i % 4]).wears(Wear::Light)
    };
    Venue {
        id: "fireworks",
        middle: Vec2::new(638.0, -168.0),
        reach: 22.0,
        when: When::new(Fireworks, 21.0, 22.0),
        roof: false,
        town: false,
        gate: BEACH_GATE,
        spots: (0..8).map(watcher).collect(),
        lit: Lit::Open,
        bulbs: Vec::new(),
        music: None,
        set: Some("rack"),
        event: Some(Event { name: "Fireworks", news: "Fireworks over the mole tonight, from now until ten. Look towards the sea." }),
        stalls: &[],
    }
}

fn work() -> Vec<Venue> {
    let plain = |id, middle, reach, when, gate, spots| Venue {
        id,
        middle,
        reach,
        when,
        roof: false,
        town: false,
        gate,
        spots,
        lit: Lit::Night,
        bulbs: Vec::new(),
        music: None,
        set: None,
        event: None,
        stalls: &[],
    };
    let sweep = |x: f32, z: f32, to: Vec2| spot(x, z, towards(Vec2::new(x, z), to), Does::Sweep { to }).wears(VEST);
    let carry = |(from, to): (Vec2, Vec2), side: f32, wear| {
        let left = (to - from).normalize().perp() * side;
        let (from, to) = (from + left, to + left);
        spot(from.x, from.y, towards(from, to), Does::Carry { to }).wears(wear)
    };
    let (bed, _) = BEDS;
    let hoe = |i: usize, x: f32| spot(GARDEN.x + x, bed[i] + 1.35, NORTH, Does::Hoe).wears(GREEN);
    vec![
        plain(
            "sweepers",
            Vec2::new(609.0, 251.0),
            14.0,
            When::new(Every, 5.0, 7.5),
            Vec2::new(605.0, 250.0),
            vec![sweep(608.6, 240.0, Vec2::new(608.6, 254.0)), sweep(610.4, 260.0, Vec2::new(610.4, 241.0))],
        ),
        plain(
            "plaza-sweepers",
            Vec2::new(87.5, 51.0),
            15.0,
            When::new(Every, 5.0, 7.5),
            Vec2::new(90.2, 61.0),
            vec![sweep(75.0, 49.0, Vec2::new(100.0, 49.0)), sweep(99.0, 54.0, Vec2::new(76.0, 54.0))],
        ),
        Venue {
            bulbs: vec![bulb(40.0, 71.0, 2.3, 10.0, WARM)],
            set: None,
            stalls: &["stall-bakery"],
            ..plain(
                "bakers",
                Vec2::new(41.5, 70.5),
                8.0,
                When::new(Every, 5.0, 11.0),
                Vec2::new(35.0, 76.0),
                vec![
                    spot(43.6, 69.6, SOUTH, Does::Knead).wears(WHITES).by(42.1, 70.6),
                    spot(45.6, 71.0, WEST, Does::Carry { to: Vec2::new(42.4, 71.6) }).wears(WHITES),
                    spot(39.0, 73.6, NORTH, Does::Stand),
                ],
            )
        },
        Venue {
            bulbs: vec![bulb(79.0, 94.3, 2.6, 9.0, WARM)],
            set: Some("parcels"),
            ..plain(
                "deliveries",
                Vec2::new(77.0, 96.8),
                7.0,
                When::new(Every, 5.0, 7.5),
                Vec2::new(70.0, 96.0),
                vec![carry(DELIVERY, 0.0, BLUE), carry(DELIVERY, 0.9, BLUE)],
            )
        },
        Venue {
            bulbs: vec![bulb(609.8, 449.0, 4.2, 15.0, 0xffc070)],
            ..plain(
                "dock",
                Vec2::new(609.3, 449.0),
                11.0,
                When::new(Every, 7.0, 17.0),
                Vec2::new(605.0, 449.0),
                vec![
                    carry(CARGO, 0.0, BLUE),
                    carry((CARGO.1, CARGO.0), 1.1, BLUE),
                    spot(608.0, 447.0, EAST, Does::Talk).wears(VEST),
                    carry(CARGO, 0.55, BLUE),
                ],
            )
        },
        Venue {
            bulbs: vec![bulb(SITE.x - 9.0, SITE.y - 8.0, 5.0, 16.0, 0xe8f0ff)],
            ..plain(
                "building site",
                SITE,
                23.0,
                When::new(Work, 7.0, 17.0),
                Vec2::new(255.0, 80.0),
                vec![
                    spot(262.0, 53.9, NORTH, Does::Hammer).wears(VEST),
                    carry((Vec2::new(280.0, 70.0), Vec2::new(266.0, 55.5)), 0.0, VEST),
                    spot(273.5, 66.0, WEST, Does::Talk).wears(Wear::Work(0xe8e6de, 0x3b4654, 0xf0f0ea)),
                    spot(272.4, 66.0, EAST, Does::Talk).wears(VEST),
                    spot(276.0, 50.6, NORTH, Does::Hammer).wears(VEST),
                    carry((Vec2::new(267.5, 56.5), Vec2::new(279.5, 72.0)), 0.0, VEST),
                ],
            )
        },
        plain(
            "garden",
            GARDEN,
            20.0,
            When::new(Every, 8.0, 16.0),
            Vec2::new(83.0, -214.5),
            vec![
                hoe(1, -3.0),
                hoe(3, 2.5),
                carry((Vec2::new(GARDEN.x - 7.4, -216.5), Vec2::new(GARDEN.x - 7.4, -240.0)), 0.0, GREEN),
                hoe(2, 4.0),
            ],
        ),
    ]
}

/// The courts on the blocks of the city, each with its players from the morning until the evening.
fn courts() -> Vec<Venue> {
    let court = |(i, c): (usize, oc_city::fill::Court)| {
        use oc_city::fill::Kind;
        let (id, game) = match c.lot.kind {
            Kind::Tennis => ("tennis court", Game::Tennis),
            Kind::Five => ("football pitch", Game::Football),
            _ => ("basketball court", Game::Hoops),
        };
        let (at, ahead, door) = (Vec2::from(c.at), Vec2::from(c.ahead), Vec2::from(c.door));
        let on = Court { game, at, yaw: ahead.x.atan2(ahead.y), own: i as u64 };
        let player = |who: usize| {
            let (home, yaw) = games::home(game, who);
            let at = on.place(home);
            // Half of them come as they are, out of those who walk by.
            let wear = if who == 0 || who == 2 || game == Game::Tennis { Wear::Light } else { Wear::Own };
            // The far side is reached round the end of the net.
            let round = (game == Game::Tennis && who == 1).then(|| Vec2::from(c.lot.at(0.0, -7.5)));
            Spot { by: [Some(door), round, None], ..spot(at.x, at.y, on.yaw + yaw, Does::Play { who: who as u8, on }) }.wears(wear)
        };
        let late = (i as f32 * 0.37).fract();
        Venue {
            id,
            middle: Vec2::new(c.lot.x, c.lot.z),
            reach: Vec2::new(c.lot.wide, c.lot.deep).length() / 2.0,
            when: When::new(Every, 8.5 + 2.0 * late, 17.0 + 2.5 * late),
            roof: false,
            town: true,
            gate: Vec2::from(c.gate),
            spots: (0..games::players(game)).map(player).collect(),
            lit: Lit::Open,
            bulbs: Vec::new(),
            music: None,
            set: None,
            event: None,
            stalls: &[],
        }
    };
    oc_city::fill::courts().into_iter().enumerate().map(court).collect()
}

pub fn venues() -> Vec<Venue> {
    let mut all = vec![beach(), bonfire(), boardwalk(), skate(), club(), fair(), market(), concert(), shells()];
    all.extend(work());
    all.extend(courts());
    all
}

/// What somebody in the street answers who is asked what goes on: the events of now, else the next one.
pub fn what_is_on(venues: &[Venue], day: u32, hour: f32, pick: usize) -> String {
    let events = || venues.iter().filter_map(|v| Some((v.event?, v.when, v.when.until(day, hour)?)));
    let now: Vec<_> = events().filter(|e| e.2 == 0.0).collect();
    let soon = events().filter(|e| e.2 > 0.0).min_by(|a, b| a.2.total_cmp(&b.2));
    let clock = |hour: f32| format!("{}:{:02}", hour as u32, (hour.fract() * 60.0) as u32);
    // Every other one tells what comes next.
    if !now.is_empty() && (pick.is_multiple_of(2) || soon.is_none()) {
        let (event, when, _) = now[pick / 2 % now.len()];
        return format!("{}? Go and see, it is on until {}.", event.name, clock(when.to));
    }
    let Some((event, when, wait)) = soon else { return "Nothing much is on this week.".into() };
    let days = ((hour + wait) / 24.0) as u32;
    let day = match days {
        0 => "today".into(),
        1 => "tomorrow".into(),
        _ => format!("on {}", hours::DAYS[hours::weekday(day + days) as usize]),
    };
    format!("{}: {day} at {}. You should come.", event.name, clock(when.from))
}

/// Where a spot is, once the height of the ground there is known.
pub fn stand(spot: &Spot, ground: f32) -> Vec3 {
    Vec3::new(spot.at.x, ground + spot.up, spot.at.y)
}
