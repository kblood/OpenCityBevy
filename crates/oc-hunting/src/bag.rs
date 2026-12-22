//! Dead game, until it is sold: it lies there, hangs on the belt, is dragged, or rides in a car.

use crate::{
    kinds::{Game, game},
    wants::{Car, Hero, Hold, News, See, Told},
    way::{ahead, flat, left, lift, yaw_of},
};
use glam::{Vec2, Vec3};

/// So near one can take hold of it; so far from the loading edge it can be put in.
const REACH: f32 = 1.7;
const LOADS: f32 = 1.7;
/// How far behind it comes, and at what distance one has lost it.
const ROPE: f32 = 1.05;
const TORN: f32 = 4.0;
/// What lies so near somebody who is arrested was theirs a moment ago.
const AT_FEET: f32 = 3.0;
/// Small ones on the belt.
pub const BELT: usize = 3;
/// How fast one walks with it, by its weight: 1.2 m/s with a deer, never less than the other.
const PULLS: (f32, f32) = (1.55, 0.75);
/// A hit is remembered for so many seconds; all fall long before.
const WOUND: f64 = 180.0;
/// Someone else finds what lies about this far away, in a while.
const LEFT: (f32, f32) = (260.0, 90.0);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Lies {
    Ground,
    Dragged,
    Belt,
    /// In a vehicle, by its number.
    Car(u64),
}

/// Everybody numbers their own animals: only the kind and the number together are one of them.
pub type Tag = (&'static str, u32);

/// How well it was shot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shot {
    /// It fell at once.
    Clean,
    /// It ran, or there was a second one.
    Second,
    Many,
}
impl Shot {
    pub fn share(self) -> f32 {
        match self {
            Shot::Clean => 1.0,
            Shot::Second => 0.7,
            Shot::Many => 0.5,
        }
    }
    pub fn says(self) -> &'static str {
        match self {
            Shot::Clean => "one clean shot",
            Shot::Second => "not the cleanest shot",
            Shot::Many => "more lead than meat",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Carcass {
    pub game: &'static Game,
    pub id: u32,
    pub kilos: f32,
    pub at: Vec3,
    pub yaw: f32,
    pub shot: Shot,
    /// Shot with something that was not made for it.
    pub torn: bool,
    /// One more than the day allows: it is worth nothing.
    pub over: bool,
    pub lies: Lies,
    /// Since the player was last near, in seconds.
    alone: f32,
}
impl Carcass {
    pub fn tag(&self) -> Tag {
        (self.game.name, self.id)
    }
    pub fn worth(&self) -> i64 {
        if self.over {
            return 0;
        }
        let share = self.shot.share() * if self.torn { 0.5 } else { 1.0 };
        ((self.game.worth(self.kilos) as f32 * share).round() as i64).max(1)
    }
}

/// What was hit and is not dead yet.
#[derive(Clone, Copy, Debug)]
struct Wound {
    tag: Tag,
    hits: u32,
    torn: bool,
    at: f64,
}

impl Wound {
    fn fresh(&self, seconds: f64) -> bool {
        (0.0..WOUND).contains(&(seconds - self.at))
    }
}

#[derive(Clone, Debug, Default)]
pub struct Bag {
    pub all: Vec<Carcass>,
    wounds: Vec<Wound>,
}

/// What the player can do with it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Handle {
    PickUp(Tag),
    /// A small one, and no place for it.
    Full,
    Drag(Tag),
    LetGo,
    Load(u64),
}

/// Words in the names of boats with a deck.
const BOATS: [&str; 6] = ["boat", "harbour_rib", "trawler", "sloop", "heron_cruiser", "harbour_patrol"];

/// How much goes into a vehicle, by the name of its model, and by its size if nobody knows it.
pub fn hold(model: &str, half: Vec3) -> Hold {
    let shut = |room| Hold { room, open: None };
    let is = |words: &[&str]| words.iter().any(|w| model.contains(w));
    // One lays it on the deck; a water bike has none.
    if is(&["jetski"]) {
        return shut(0);
    }
    if is(&BOATS) {
        return Hold { room: 3, open: Some(0.35) };
    }
    if is(&["pickup", "flatbed", "tow_truck"]) {
        return Hold { room: 4, open: Some(0.95) };
    }
    if is(&["bike", "scooter", "moto", "cycle", "fire_engine", "skarv", "tank"]) || half.x < 0.6 {
        return shut(0);
    }
    if is(&["box", "van", "truck", "bus"]) {
        return shut(8);
    }
    if is(&["suv", "wagon", "jeep"]) {
        return shut(4);
    }
    if is(&["coupe", "roadster", "sport"]) {
        return shut(1);
    }
    // A boot takes two, if one folds the legs in.
    shut(if half.z > 2.7 { 6 } else { 2 })
}

/// Where one stands to load it.
fn edge(car: &Car) -> Vec2 {
    flat(car.at) - ahead(car.yaw) * (car.half.z + 0.35)
}

impl Bag {
    pub fn get(&self, tag: Tag) -> Option<&Carcass> {
        self.all.iter().find(|c| c.tag() == tag)
    }
    pub fn dragged(&self) -> Option<&Carcass> {
        self.all.iter().find(|c| c.lies == Lies::Dragged)
    }
    fn on_belt(&self) -> usize {
        self.all.iter().filter(|c| c.lies == Lies::Belt).count()
    }
    fn in_car(&self, car: u64) -> usize {
        self.all.iter().filter(|c| c.lies == Lies::Car(car)).count()
    }

    /// Whether something in this vehicle is ours.
    pub fn rides(&self, car: u64) -> bool {
        self.all.iter().any(|c| c.lies == Lies::Car(car))
    }
    /// Whether the player has hit this one before, and it is not dead yet.
    pub fn wounded(&self, kind: &str, id: u32, seconds: f64) -> bool {
        self.wounds.iter().any(|w| w.tag.0 == kind && w.tag.1 == id && w.fresh(seconds))
    }

    /// `good`: with a weapon made for hunting.
    pub fn hit(&mut self, kind: &str, id: u32, good: bool, seconds: f64) {
        let Some(tag) = game(kind).map(|g| (g.name, id)) else { return };
        self.wounds.retain(|w| w.fresh(seconds));
        if let Some(w) = self.wounds.iter_mut().find(|w| w.tag == tag) {
            (w.hits, w.torn, w.at) = (w.hits + 1, w.torn || !good, seconds);
        } else {
            self.wounds.push(Wound { tag, hits: 1, torn: !good, at: seconds });
        }
    }

    /// It is dead; `None` if that is known, or it is no game. The hit that killed it has been told before.
    pub fn fell(&mut self, kind: &str, id: u32, long: f32, at: Vec3, over: bool, seconds: f64) -> Option<&Carcass> {
        let game = game(kind)?;
        let tag = (game.name, id);
        if self.get(tag).is_some() {
            return None;
        }
        let wound = self.wounds.iter().position(|w| w.tag == tag).map(|i| self.wounds.swap_remove(i));
        let shot = match wound {
            Some(w) if w.hits == 1 && seconds - w.at < 0.15 => Shot::Clean,
            Some(w) if w.hits > 2 => Shot::Many,
            _ => Shot::Second,
        };
        let torn = wound.is_some_and(|w| w.torn);
        self.all.push(Carcass { game, id, kilos: game.weighs(long), at, yaw: 0.0, shot, torn, over, lies: Lies::Ground, alone: 0.0 });
        self.all.last()
    }

    /// What can be done here, and the words for it.
    pub fn offers(&self, hero: &Hero, cars: &[Car]) -> Option<(Handle, String)> {
        let here = flat(hero.at);
        if self.dragged().is_some() {
            if let Some(car) = self.loads_at(here, hero.at.y, cars) {
                return Some((Handle::Load(car.id), "LET GO OF {interact}  LOAD IT".into()));
            }
            return Some((Handle::LetGo, "HOLD E  DRAG".into()));
        }
        let near = |c: &&Carcass| flat(c.at).distance(here) < REACH && (c.at.y - hero.at.y).abs() < 1.5;
        let lying = self.all.iter().filter(|c| c.lies == Lies::Ground).filter(near);
        // What can be taken comes before what does not fit any more.
        let full = self.on_belt() >= BELT;
        let far = |c: &Carcass| (full && c.game.small, flat(c.at).distance(here));
        let c = lying.min_by(|a, b| far(a).0.cmp(&far(b).0).then(far(a).1.total_cmp(&far(b).1)))?;
        if !c.game.small {
            return Some((Handle::Drag(c.tag()), format!("HOLD E  DRAG THE {}", c.game.name.to_uppercase())));
        }
        let what = if full { Handle::Full } else { Handle::PickUp(c.tag()) };
        Some((what, format!("E  TAKE THE {}", c.game.name.to_uppercase())))
    }

    /// A car with room whose loading edge is here.
    fn loads_at<'a>(&self, here: Vec2, y: f32, cars: &'a [Car]) -> Option<&'a Car> {
        let fits = |c: &&Car| {
            c.velocity.length() < 0.6
                && edge(c).distance(here) < LOADS
                && (c.at.y - y).abs() < 1.5
                && self.in_car(c.id) < usize::from(c.hold.room)
        };
        cars.iter().filter(fits).min_by(|a, b| edge(a).distance(here).total_cmp(&edge(b).distance(here)))
    }

    /// Whether a full or useless car is here instead, to say so.
    pub fn no_room(&self, hero: &Hero, cars: &[Car]) -> bool {
        let here = flat(hero.at);
        self.loads_at(here, hero.at.y, cars).is_none() && cars.iter().any(|c| edge(c).distance(here) < LOADS)
    }

    pub fn handle(&mut self, what: Handle, told: &mut Told) {
        let mut set = |tag: Tag, lies: Lies| {
            if let Some(c) = self.all.iter_mut().find(|c| c.tag() == tag) {
                c.lies = lies;
            }
        };
        match what {
            Handle::PickUp(tag) => {
                set(tag, Lies::Belt);
                if let Some(c) = self.get(tag) {
                    told.sound("pickup", c.at, 0.6);
                }
            }
            Handle::Full => told.reply("Your belt is full. The lodge buys what hangs there."),
            Handle::Drag(tag) => set(tag, Lies::Dragged),
            Handle::LetGo | Handle::Load(_) => {
                let Some(c) = self.all.iter_mut().find(|c| c.lies == Lies::Dragged) else { return };
                if let Handle::Load(car) = what {
                    c.lies = Lies::Car(car);
                    told.sound("door", c.at, 0.7);
                    told.reply(format!("{} loaded. The lodge buys it.", title(c.game.name)));
                } else {
                    c.lies = Lies::Ground;
                }
            }
        }
    }

    /// How fast somebody walks who drags it.
    pub fn pace(&self) -> Option<f32> {
        self.dragged().map(|c| (PULLS.0 - c.kilos * 0.006).max(PULLS.1))
    }

    /// Moves what moves, after everybody has moved. Returns the kinds that went away with a car, or were left behind.
    pub fn follow(&mut self, s: &See, told: &mut Told) -> Vec<&'static str> {
        let mut lost = Vec::new();
        let (mut hung, mut stowed): (usize, Vec<u64>) = (0, Vec::new());
        self.all.retain_mut(|c| {
            let (was, was_yaw, mut hidden, mut told_of) = (c.at, c.yaw, false, false);
            let far = s.hero.map_or(f32::MAX, |h| flat(h.at).distance(flat(c.at)));
            match c.lies {
                Lies::Ground => {
                    c.alone = if far > LEFT.0 { c.alone + s.dt } else { 0.0 };
                    if c.alone > LEFT.1 {
                        lost.push(c.game.name);
                        told.add(News::Taken { kind: c.game.name, id: c.id, at: c.at });
                        return false;
                    }
                }
                Lies::Dragged => {
                    let hero = s.hero.filter(|h| h.on_foot && far < TORN);
                    if let Some(h) = hero {
                        let lead = flat(c.at - h.at);
                        if lead.length() > ROPE {
                            let p = flat(h.at) + lead.normalize_or_zero() * ROPE;
                            let p = s.solids.slide(p, 0.3, h.at.y + 0.3, h.at.y + 0.9).0;
                            c.at = lift(p, s.solids.ground(p, h.at.y + 0.5, 0.1));
                            c.yaw = yaw_of(flat(h.at) - p);
                        }
                    } else {
                        c.lies = Lies::Ground;
                    }
                }
                Lies::Belt => {
                    // Whoever died has lost it; at the hospital nobody gives it back.
                    let Some(h) = s.hero else {
                        // From the hip down into the grass.
                        let y = s.solids.ground(flat(c.at), c.at.y + 0.2, 0.1);
                        (c.lies, c.at.y) = (Lies::Ground, y.max(c.at.y - 2.0));
                        told.add(News::Haul { kind: c.game.name, id: c.id, at: c.at, yaw: c.yaw, hidden: false });
                        return true;
                    };
                    let (way, side) = (ahead(h.yaw), if hung % 2 == 0 { 1.0 } else { -1.0 });
                    let hip = left(way) * 0.27 * side - way * (0.08 + 0.12 * (hung / 2) as f32);
                    hung += 1;
                    (c.at, c.yaw) = (h.at + lift(hip, if h.low { 0.42 } else { 0.68 }), h.yaw);
                    hidden = !h.on_foot;
                }
                Lies::Car(id) => {
                    let Some(car) = s.cars.iter().find(|car| car.id == id) else {
                        // Not near: it stays in there until the car is gone for good, which the game tells.
                        return true;
                    };
                    let k = stowed.iter().filter(|other| **other == id).count();
                    stowed.push(id);
                    told_of = c.alone < 0.0;
                    if !told_of {
                        c.alone = -1.0;
                    }
                    let way = ahead(car.yaw);
                    let across = left(way) * if k % 2 == 0 { 0.32 } else { -0.32 };
                    let along = way * (0.5 * car.half.z + 0.5 * (k / 2) as f32);
                    let high = car.hold.open.unwrap_or(0.4) + 0.12 * (k / 2) as f32;
                    (c.at, c.yaw) = (car.at + lift(across - along, high), car.yaw + if k % 2 == 0 { 0.3 } else { 2.9 });
                    hidden = car.hold.open.is_none();
                    if hidden && told_of {
                        // The lid is shut: nobody sees where in the car it is.
                        return true;
                    }
                }
            }
            let moved = c.at.distance_squared(was) > 1e-6 || (c.yaw - was_yaw).abs() > 1e-3;
            if moved || matches!(c.lies, Lies::Car(_)) && !told_of {
                told.add(News::Haul { kind: c.game.name, id: c.id, at: c.at, yaw: c.yaw, hidden });
            }
            true
        });
        lost
    }

    /// The car is gone, and all that was in it.
    pub fn car_gone(&mut self, there: impl Fn(u64) -> bool, told: &mut Told) -> usize {
        let before = self.all.len();
        self.all.retain(|c| {
            let Lies::Car(id) = c.lies else { return true };
            let stays = there(id);
            if !stays {
                told.add(News::Taken { kind: c.game.name, id: c.id, at: c.at });
            }
            stays
        });
        before - self.all.len()
    }

    /// Everything that is at a place: carried, dragged, on the ground, or in a car that stands there.
    pub fn at(&self, place: Vec3, room: f32, cars: &[Car]) -> Vec<Carcass> {
        let near = |at: Vec3| flat(at).distance(flat(place)) < room;
        let there = |c: &&Carcass| match c.lies {
            Lies::Car(id) => cars.iter().any(|car| car.id == id && near(car.at) && car.velocity.length() < 0.6),
            _ => near(c.at),
        };
        self.all.iter().filter(there).copied().collect()
    }
    /// Sold, or taken away.
    pub fn hand_in(&mut self, tag: Tag, told: &mut Told) {
        if let Some(i) = self.all.iter().position(|c| c.tag() == tag) {
            let c = self.all.remove(i);
            told.add(News::Taken { kind: c.game.name, id: c.id, at: c.at });
        }
    }
    /// The player was arrested there: the police keep what was on them, and what they had to drop. A car is not searched. Says how
    /// many it was.
    pub fn seized(&mut self, place: Option<Vec3>, told: &mut Told) -> usize {
        let before = self.all.len();
        self.all.retain(|c| {
            let theirs = match c.lies {
                Lies::Belt | Lies::Dragged => true,
                Lies::Ground => place.is_some_and(|p| p.distance(c.at) < AT_FEET),
                Lies::Car(_) => false,
            };
            if theirs {
                told.add(News::Taken { kind: c.game.name, id: c.id, at: c.at });
            }
            !theirs
        });
        before - self.all.len()
    }
    /// Another game is loaded, or another city: none of it is there any more.
    pub fn clear(&mut self, told: &mut Told) {
        for c in self.all.drain(..) {
            told.add(News::Taken { kind: c.game.name, id: c.id, at: c.at });
        }
        self.wounds.clear();
    }
}

pub fn title(name: &str) -> String {
    let mut text = name.to_string();
    if let Some(first) = text.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    text
}
