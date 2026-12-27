//! Fishing: throw the line, wait, strike when the float goes under, and reel the fish in without breaking the line.

use crate::{Chance, Charge, Keys, ahead, flat};
use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Waters {
    /// From a pier or a pontoon.
    Harbour,
    /// Out of a boat on the bay.
    Bay,
    Lake,
}

/// Where the line goes in: the water, and from which of [`crate::places::PIERS`], if from one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spot {
    pub waters: Waters,
    pub pier: Option<usize>,
}

/// What a rod can do.
#[derive(Debug, PartialEq)]
pub struct Rod {
    pub name: &'static str,
    pub price: i64,
    /// The longest throw, and the line on its reel, in metres.
    pub reach: f32,
    pub line: f32,
    /// How much harder than the plain one it may be pulled.
    pub strong: f32,
}
/// From the plain one, which is lent as well, to the best.
pub const RODS: [Rod; 3] = [
    Rod { name: "A rod of your own, for boats too", price: 25, reach: 30.0, line: 45.0, strong: 1.0 },
    Rod { name: "Strong rod", price: 140, reach: 36.0, line: 65.0, strong: 1.35 },
    Rod { name: "Sea rod", price: 420, reach: 44.0, line: 100.0, strong: 1.8 },
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Bait {
    /// It costs nothing and never runs out.
    #[default]
    Bread,
    /// They bite sooner.
    Worms,
    /// The big and the rare ones like it.
    Squid,
}
impl Bait {
    pub fn name(self) -> &'static str {
        ["bread", "worms", "squid"][self as usize]
    }
}

pub struct Species {
    pub name: &'static str,
    /// How often it bites in the harbour, on the bay and in the lake.
    pub common: [f32; 3],
    /// It bites from this hour until that one, and hardly ever at others.
    pub hours: (f32, f32),
    pub kg: (f32, f32),
    /// Dollars a kilogram.
    pub price: f32,
    /// How hard one of middle weight pulls, 0 to 1.
    pub pull: f32,
    /// Never at other hours, and seldom without squid.
    pub rare: bool,
    /// Only from this one of the piers.
    pub pier: Option<usize>,
}
const fn fish(name: &'static str, common: [f32; 3], hours: (f32, f32), kg: (f32, f32), price: f32, pull: f32) -> Species {
    Species { name, common, hours, kg, price, pull, rare: false, pier: None }
}
const fn rare(pier: Option<usize>, s: Species) -> Species {
    Species { rare: true, pier, ..s }
}
/// Saved games keep the number of a fish: new ones go to the end.
pub const SPECIES: [Species; 21] = [
    fish("Herring", [5.0, 2.0, 0.0], (6.0, 20.0), (0.2, 0.7), 6.0, 0.12),
    fish("Mackerel", [4.0, 4.0, 0.0], (8.0, 19.0), (0.3, 1.6), 8.0, 0.30),
    fish("Flounder", [3.0, 1.0, 0.0], (10.0, 23.0), (0.4, 2.2), 9.0, 0.25),
    fish("Garfish", [2.0, 2.0, 0.0], (4.0, 9.0), (0.4, 1.3), 11.0, 0.38),
    fish("Cod", [1.0, 4.0, 0.0], (17.0, 7.0), (1.5, 11.0), 7.0, 0.55),
    fish("Sea bass", [1.2, 2.0, 0.0], (18.0, 23.0), (0.8, 6.0), 14.0, 0.60),
    fish("Eel", [1.5, 0.0, 1.2], (21.0, 5.0), (0.3, 2.8), 13.0, 0.42),
    fish("Tuna", [0.0, 0.9, 0.0], (11.0, 18.0), (18.0, 70.0), 5.0, 0.90),
    fish("Perch", [0.0, 0.0, 5.0], (7.0, 20.0), (0.2, 1.8), 9.0, 0.22),
    fish("Roach", [0.0, 0.0, 4.0], (9.0, 21.0), (0.1, 0.9), 5.0, 0.10),
    fish("Pike", [0.0, 0.0, 1.6], (5.0, 11.0), (1.5, 13.0), 6.0, 0.66),
    fish("Carp", [0.0, 0.0, 1.4], (17.0, 1.0), (2.0, 15.0), 5.0, 0.58),
    rare(Some(1), fish("Sturgeon", [0.6, 0.0, 0.0], (22.0, 4.0), (18.0, 75.0), 9.0, 0.86)),
    rare(Some(2), fish("Sea trout", [0.6, 0.0, 0.0], (4.0, 8.0), (1.0, 7.0), 24.0, 0.52)),
    rare(Some(3), fish("Turbot", [0.6, 0.0, 0.0], (19.0, 23.0), (2.0, 12.0), 20.0, 0.55)),
    rare(None, fish("Catfish", [0.0, 0.0, 0.5], (21.0, 4.0), (10.0, 60.0), 5.0, 0.84)),
    rare(None, fish("Golden trout", [0.0, 0.0, 0.5], (5.0, 8.0), (0.5, 2.5), 70.0, 0.46)),
    rare(None, fish("Halibut", [0.0, 0.4, 0.0], (4.0, 10.0), (15.0, 90.0), 8.0, 0.86)),
    rare(None, fish("Swordfish", [0.0, 0.3, 0.0], (12.0, 17.0), (40.0, 160.0), 7.0, 1.0)),
    // These two never bite: they creep into a pot.
    fish("Lobster", [0.0; 3], (0.0, 24.0), (0.5, 4.5), 22.0, 0.1),
    fish("Crab", [0.0; 3], (0.0, 24.0), (0.4, 2.6), 13.0, 0.1),
];
impl Species {
    /// How often it bites there, at that hour and on that bait.
    pub fn weight(&self, spot: Spot, hour: f32, bait: Bait) -> f32 {
        let now = within(hour, self.hours);
        let common = self.common[spot.waters as usize];
        match (self.rare, now) {
            (true, false) => 0.0,
            (true, true) if self.pier.is_some() && self.pier != spot.pier => 0.0,
            (true, true) => common * if bait == Bait::Squid { 5.0 } else { 1.0 },
            (false, true) => common,
            (false, false) => common * 0.08,
        }
    }
    /// Where and when, for the book.
    pub fn haunt(&self) -> String {
        if self.common == [0.0; 3] {
            return "the bottom of the sea: set a pot, at any hour".into();
        }
        let place = match self.pier {
            Some(pier) => crate::places::PIERS[pier].name,
            None => match self.common.map(|c| c > 0.0) {
                [true, true, _] => "the harbour and the bay",
                [true, _, true] => "the harbour and the lake",
                [true, ..] => "the harbour",
                [_, true, _] => "a boat on the bay",
                _ => "the lake",
            },
        };
        format!("{place}, {:.0} to {:.0} o'clock", self.hours.0, self.hours.1)
    }
}

/// Whether an hour lies between two others, also over midnight.
fn within(hour: f32, (from, to): (f32, f32)) -> bool {
    if from <= to { (from..to).contains(&hour) } else { hour >= from || hour < to }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Catch {
    /// Its place in [`SPECIES`].
    pub kind: usize,
    pub kg: f32,
}
impl Catch {
    pub fn species(&self) -> &'static Species {
        &SPECIES[self.kind.min(SPECIES.len() - 1)]
    }
    pub fn worth(&self) -> i64 {
        ((self.kg * self.species().price).round() as i64).max(1)
    }
    /// How many meals it makes at home.
    pub fn meals(&self) -> u32 {
        (self.kg.ceil() as u32).clamp(1, 4)
    }
    /// How hard it pulls, 0 to 1.
    pub fn pull(&self) -> f32 {
        let s = self.species();
        let part = ((self.kg - s.kg.0) / (s.kg.1 - s.kg.0)).clamp(0.0, 1.0);
        (s.pull * (0.75 + 0.5 * part)).min(1.0)
    }
    /// Its length in metres.
    pub fn length(&self) -> f32 {
        let slim = match self.species().name {
            "Eel" => 1.9,
            "Garfish" => 1.6,
            "Pike" | "Swordfish" | "Sturgeon" | "Catfish" => 1.2,
            "Crab" => 0.5,
            _ => 1.0,
        };
        0.45 * self.kg.max(0.1).cbrt() * slim
    }

    /// What bites here at this hour. A long throw reaches the bigger ones.
    pub fn draw(spot: Spot, hour: f32, throw: f32, bait: Bait, chance: &mut Chance) -> Catch {
        let weight = |s: &Species| s.weight(spot, hour, bait);
        let mut left = chance.unit() * SPECIES.iter().map(weight).sum::<f32>();
        let mut kind = 0;
        for (i, w) in SPECIES.iter().map(weight).enumerate().filter(|w| w.1 > 0.0) {
            kind = i;
            left -= w;
            if left < 0.0 {
                break;
            }
        }
        let (low, high) = SPECIES[kind].kg;
        let bigger = (throw / 30.0).clamp(0.0, 1.0) + if bait == Bait::Squid { 0.5 } else { 0.0 };
        let size = chance.unit().powf(2.6 - bigger);
        Catch { kind, kg: ((low + (high - low) * size) * 10.0).round() / 10.0 }
    }
}

/// The fish on the line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fight {
    pub catch: Catch,
    rod: &'static Rod,
    /// 0 slack to 1 breaking, and a little more.
    pub tension: f32,
    /// Metres of line out.
    pub far: f32,
    /// It runs away from the angler just now.
    pub runs: bool,
    turn_in: f32,
    /// 0 fresh to 1 worn out.
    tired: f32,
    over: f32,
    slack: f32,
}

/// Over this the bar is red.
pub const HIGH: f32 = 0.8;
pub const SLACK: f32 = 0.18;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Landed,
    Snapped,
    Escaped,
}

impl Fight {
    pub fn new(catch: Catch, far: f32, rod: &'static Rod) -> Fight {
        Fight { catch, rod, tension: 0.4, far, runs: false, turn_in: 1.2, tired: 0.0, over: 0.0, slack: 0.0 }
    }
    fn step(&mut self, reel: bool, dt: f32, chance: &mut Chance) -> Option<Outcome> {
        let pull = self.catch.pull() * (1.0 - 0.55 * self.tired) / self.rod.strong;
        let line = self.rod.line;
        self.turn_in -= dt;
        if self.turn_in <= 0.0 {
            self.runs = !self.runs;
            self.turn_in = if self.runs { chance.between(0.9, 1.4 + pull) } else { chance.between(1.4, 2.8) };
        }
        self.tired = (self.tired + dt * if self.runs { 0.06 } else { 0.025 }).min(1.0);
        let mut to = if reel { 0.42 + 0.3 * pull } else { 0.1 };
        if self.runs {
            to += 0.2 + 0.5 * pull;
        }
        // The reel is empty: it can only hold now.
        if self.far >= line && self.runs {
            to = 1.2;
        }
        self.tension += (to - self.tension) * (1.0 - (-3.2 * dt).exp());
        let speed = match (reel, self.runs) {
            (true, false) => -3.2 + 1.5 * pull,
            (true, true) => -0.5 + 0.7 * pull,
            (false, true) => 1.0 + 2.6 * pull,
            (false, false) => 0.15,
        };
        self.far = (self.far + speed * dt).min(line);
        self.over = if self.tension > 1.0 { self.over + dt } else { (self.over - dt).max(0.0) };
        self.slack = if self.tension < SLACK { self.slack + dt } else { 0.0 };
        if self.over > 0.45 {
            Some(Outcome::Snapped)
        } else if self.slack > 1.6 {
            Some(Outcome::Escaped)
        } else {
            (self.far < 2.0).then_some(Outcome::Landed)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stage {
    /// The rod is ready; the main key swings it.
    Ready,
    /// The float is on its way; seconds so far.
    Flying(f32),
    /// Seconds until the bite, and until the next twitch of the float.
    Waiting(f32, f32),
    /// Seconds left to strike.
    Bite(f32),
    Fight(Fight),
    /// It lies on the planks: seconds to look at it.
    Landed(Catch, f32),
    /// Seconds until the next throw.
    Lost(&'static str, f32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum News {
    Thrown,
    /// The float met the water.
    Splash(Vec3),
    Twitch(Vec3),
    Bite(Vec3),
    Hooked,
    Runs,
    Landed(Catch),
    /// The player let the last one go.
    LetGo(Catch),
    Lost(&'static str),
}

pub const RISE: f32 = 1.1;
const FLIGHT: f32 = 1.0;
/// So many metres a throw may fall short to end in water.
const SHORT: usize = 12;
/// Time to strike.
pub const STRIKE: f32 = 0.9;

/// How many times its size the float is drawn, so far from the rod: or it would be less than a dot of the picture.
pub fn grown(far: f32) -> f32 {
    1.0 + far.min(45.0) / 6.0
}

#[derive(Clone, Debug)]
pub struct Fishing {
    pub spot: Spot,
    pub rod: &'static Rod,
    pub bait: Bait,
    pub stage: Stage,
    pub charge: Charge,
    /// Where the float lies or will land.
    pub float: Vec3,
    pub throw: f32,
}
impl Fishing {
    pub fn new(spot: Spot, rod: &'static Rod) -> Fishing {
        Fishing { spot, rod, bait: Bait::Bread, stage: Stage::Ready, charge: Charge::default(), float: Vec3::ZERO, throw: 0.0 }
    }

    /// The line is in the water.
    pub fn is_out(&self) -> bool {
        matches!(self.stage, Stage::Flying(_) | Stage::Waiting(..) | Stage::Bite(_) | Stage::Fight(_))
    }

    /// Where the float is seen, with the rod's tip at `tip`. It dips as much deeper as it is [`grown`].
    pub fn float_at(&self, tip: Vec3) -> Vec3 {
        let sunk = |by: f32| self.float - Vec3::Y * by * grown(tip.distance(self.float));
        match self.stage {
            Stage::Flying(t) => {
                let k = (t / FLIGHT).min(1.0);
                tip.lerp(self.float, k) + Vec3::Y * (4.0 * k * (1.0 - k)) * (0.6 + self.throw * 0.12)
            }
            Stage::Waiting(_, twitch) => sunk(if twitch < 0.12 { 0.05 } else { 0.0 }),
            Stage::Bite(left) => sunk(0.2 + 0.05 * (left * 25.0).sin()),
            Stage::Fight(f) => {
                let way = flat(self.float - tip).normalize_or(Vec2::Y);
                let side = Vec2::new(way.y, -way.x) * (f.far * 0.7).sin() * f.far.min(8.0) * 0.12;
                let at = flat(tip) + way * f.far + side;
                Vec3::new(at.x, self.float.y - 0.1, at.y)
            }
            Stage::Ready | Stage::Landed(..) | Stage::Lost(..) => tip - Vec3::Y * 0.5,
        }
    }

    /// `me` are the angler's feet; `water` gives the height of open water at a place.
    pub fn step(
        &mut self,
        keys: &Keys,
        me: Vec3,
        hour: f32,
        water: impl Fn(Vec2) -> Option<f32>,
        dt: f32,
        chance: &mut Chance,
    ) -> Option<News> {
        match &mut self.stage {
            Stage::Ready => {
                let power = self.charge.step(keys, RISE, dt)?;
                self.throw = 5.0 + (self.rod.reach - 5.0) * power;
                // A throw that would end just behind the far shore falls short of it.
                let way = ahead(keys.aim);
                let far = (0..=SHORT).map(|i| self.throw - i as f32).filter(|far| *far >= 4.0);
                let Some((throw, at, level)) = far.map(|far| (far, flat(me) + way * far)).find_map(|(far, at)| Some((far, at, water(at)?)))
                else {
                    return self.lose("There is no open water. Turn and throw again.");
                };
                self.throw = throw;
                self.float = Vec3::new(at.x, level, at.y);
                self.stage = Stage::Flying(0.0);
                Some(News::Thrown)
            }
            Stage::Flying(t) => {
                *t += dt;
                if *t < FLIGHT {
                    return None;
                }
                self.stage =
                    Stage::Waiting(chance.between(3.0, 11.0) * if self.bait == Bait::Worms { 0.5 } else { 1.0 }, chance.between(1.0, 3.0));
                Some(News::Splash(self.float))
            }
            Stage::Waiting(bite, twitch) => {
                *bite -= dt;
                *twitch -= dt;
                if keys.main_now {
                    return self.lose("Too early. Wait until the float goes under.");
                }
                if *bite <= 0.0 {
                    self.stage = Stage::Bite(STRIKE);
                    return Some(News::Bite(self.float));
                }
                if *twitch <= 0.0 {
                    *twitch = chance.between(1.2, 3.5);
                    return Some(News::Twitch(self.float));
                }
                None
            }
            Stage::Bite(left) => {
                *left -= dt;
                if keys.main_now {
                    let catch = Catch::draw(self.spot, hour, self.throw, self.bait, chance);
                    self.stage = Stage::Fight(Fight::new(catch, self.throw, self.rod));
                    return Some(News::Hooked);
                }
                if *left <= 0.0 { self.lose("Too late. It took the bait.") } else { None }
            }
            Stage::Fight(f) => {
                let ran = f.runs;
                let catch = f.catch;
                match f.step(keys.main, dt, chance) {
                    None => (f.runs && !ran).then_some(News::Runs),
                    Some(Outcome::Landed) => {
                        self.stage = Stage::Landed(catch, 6.0);
                        Some(News::Landed(catch))
                    }
                    Some(Outcome::Snapped) => self.lose("The line broke. Do not reel while it runs."),
                    Some(Outcome::Escaped) => self.lose("The line was slack, and it got off the hook."),
                }
            }
            Stage::Landed(catch, left) => {
                let catch = *catch;
                *left -= dt;
                if keys.other_now {
                    self.stage = Stage::Ready;
                    return Some(News::LetGo(catch));
                }
                if *left <= 0.0 || keys.main_now {
                    self.stage = Stage::Ready;
                    // The same press swings the rod again.
                    self.charge.step(keys, RISE, dt);
                }
                None
            }
            Stage::Lost(_, left) => {
                *left -= dt;
                if *left <= 0.0 {
                    self.stage = Stage::Ready;
                }
                None
            }
        }
    }

    fn lose(&mut self, why: &'static str) -> Option<News> {
        self.stage = Stage::Lost(why, 1.6);
        Some(News::Lost(why))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::places::PIERS;

    const DT: f32 = 1.0 / 30.0;
    const BAY: Spot = Spot { waters: Waters::Bay, pier: None };
    const SEA: fn(Vec2) -> Option<f32> = |_| Some(-2.0);

    /// Plays until something is landed or lost. `reel` decides during the fight.
    fn play(seed: u64, reel: impl Fn(&Fight) -> bool) -> (News, f32) {
        let mut chance = Chance(seed);
        let mut game = Fishing::new(BAY, &RODS[0]);
        let mut before = Keys::default();
        for i in 0..6000 {
            let main = match game.stage {
                Stage::Ready => !game.charge.on() || game.charge.power() < 0.6,
                Stage::Bite(left) => left < STRIKE - 0.3,
                Stage::Fight(f) => reel(&f),
                _ => false,
            };
            let keys = Keys { main, main_now: main && !before.main, ..Default::default() };
            before = keys;
            let news = game.step(&keys, Vec3::ZERO, 13.0, SEA, DT, &mut chance);
            if let Some(n @ (News::Landed(_) | News::Lost(_))) = news {
                return (n, i as f32 * DT);
            }
        }
        panic!("nothing happened in 200 seconds");
    }

    #[test]
    fn who_gives_line_when_it_runs_lands_nearly_everything() {
        let landed = (0..40).filter(|s| matches!(play(*s, |f| !f.runs && f.tension < 0.85).0, News::Landed(_))).count();
        assert!(landed >= 36, "{landed} of 40");
    }

    #[test]
    fn the_float_lies_on_the_water_from_the_splash_to_the_bite() {
        let tip = Vec3::new(0.0, 2.2, 1.5);
        let float = Vec3::new(3.0, -2.0, 20.0);
        let mut game = Fishing { float, ..Fishing::new(BAY, &RODS[0]) };
        assert!(game.float_at(tip).distance(tip) < 0.6);
        for twitch in [0.05, 0.12, 1.0, 3.5] {
            game.stage = Stage::Waiting(5.0, twitch);
            let seen = game.float_at(tip);
            assert!((seen - float).abs().max_element() < 0.3, "{twitch}: {seen}");
        }
        for left in 0..=9 {
            game.stage = Stage::Bite(left as f32 / 10.0);
            // It is 0.14 m high over the water.
            let deep = float.y - game.float_at(tip).y;
            assert!(deep > 0.14 * grown(tip.distance(float)), "{left}: {deep}");
        }
    }

    #[test]
    fn a_slack_line_or_dry_land_catches_nothing() {
        for seed in 0..10 {
            assert!(matches!(play(seed, |_| false).0, News::Lost(_)), "seed {seed}");
        }
    }

    #[test]
    fn pulling_a_strong_fish_breaks_the_line() {
        let mut fight = Fight::new(Catch { kind: 7, kg: 60.0 }, 25.0, &RODS[0]);
        let mut chance = Chance(3);
        let end = (0..2000).find_map(|_| fight.step(true, DT, &mut chance));
        assert_eq!(end, Some(Outcome::Snapped));
        // A herring comes in however it is pulled.
        let mut fight = Fight::new(Catch { kind: 0, kg: 0.4 }, 25.0, &RODS[0]);
        assert_eq!((0..2000).find_map(|_| fight.step(true, DT, &mut chance)), Some(Outcome::Landed));
    }

    #[test]
    fn a_better_rod_and_bait_are_worth_their_money() {
        // The same strong fish pulled without a pause: the sea rod holds longer than the plain one.
        let holds = |rod: &'static Rod| {
            let (mut fight, mut chance) = (Fight::new(Catch { kind: 7, kg: 40.0 }, 25.0, rod), Chance(3));
            (0..4000).position(|_| fight.step(true, DT, &mut chance) == Some(Outcome::Snapped)).unwrap_or(4000)
        };
        assert!(holds(&RODS[2]) > holds(&RODS[0]) + 30, "{} and {}", holds(&RODS[2]), holds(&RODS[0]));
        // Whoever plays it well gets the swordfish with the sea rod.
        let lands = |rod: &'static Rod| {
            let wins = |seed: &u64| {
                let (mut fight, mut chance) = (Fight::new(Catch { kind: 18, kg: 150.0 }, 40.0, rod), Chance(*seed));
                let end = (0..9000).find_map(|_| fight.step(!fight.runs && fight.tension < 0.8, DT, &mut chance));
                end == Some(Outcome::Landed)
            };
            (0..20).filter(wins).count()
        };
        assert!(lands(&RODS[2]) >= 17 && lands(&RODS[2]) > lands(&RODS[0]), "{} and {}", lands(&RODS[2]), lands(&RODS[0]));
        let rare = |bait: Bait| {
            let mut chance = Chance(5);
            (0..2000).filter(|_| Catch::draw(BAY, 14.0, 30.0, bait, &mut chance).species().rare).count()
        };
        assert!(rare(Bait::Squid) > 3 * rare(Bait::Bread) && rare(Bait::Bread) > 10, "{} {}", rare(Bait::Squid), rare(Bait::Bread));
    }

    #[test]
    fn every_fish_bites_at_its_place_and_hour_only() {
        let mut seen = [0u32; SPECIES.len()];
        let mut chance = Chance(11);
        let piers = PIERS.iter().enumerate().map(|(i, p)| Spot { waters: p.waters, pier: Some(i) });
        for spot in piers.chain([BAY, Spot { waters: Waters::Lake, pier: None }]) {
            let w = spot.waters as usize;
            for hour in [2.0, 6.0, 12.0, 19.0, 22.0] {
                for _ in 0..900 {
                    let c = Catch::draw(spot, hour, 20.0, Bait::Bread, &mut chance);
                    let s = c.species();
                    assert!(s.common[w] > 0.0, "{} at {spot:?}", s.name);
                    assert!(
                        !s.rare || within(hour, s.hours) && (s.pier.is_none() || s.pier == spot.pier),
                        "{} at {spot:?}, {hour}",
                        s.name
                    );
                    assert!(c.kg >= s.kg.0 - 0.06 && c.kg <= s.kg.1 + 0.06 && c.worth() > 0);
                    seen[c.kind] += 1;
                }
            }
        }
        let bite = SPECIES.iter().position(|s| s.name == "Lobster").unwrap();
        assert!(seen[..bite].iter().all(|n| *n > 10) && seen[bite..] == [0, 0], "{seen:?}");
        assert!(within(23.0, (21.0, 5.0)) && within(3.0, (21.0, 5.0)) && !within(12.0, (21.0, 5.0)));
        let mut game = Fishing::new(Spot { waters: Waters::Harbour, pier: None }, &RODS[0]);
        let press = Keys { main: true, main_now: true, ..Default::default() };
        let land = |_: Vec2| None;
        game.step(&press, Vec3::ZERO, 12.0, land, DT, &mut Chance(1));
        let news = game.step(&Keys::default(), Vec3::ZERO, 12.0, land, DT, &mut Chance(1));
        assert!(matches!(news, Some(News::Lost(_))) && !game.is_out());
        // The far shore of the lake is nearer than the best rod throws.
        let lake = |p: Vec2| (p.y < 38.0).then_some(-0.25);
        let mut game = Fishing::new(Spot { waters: Waters::Lake, pier: None }, &RODS[2]);
        let mut chance = Chance(1);
        for i in 0..40 {
            let main = i < 33;
            game.step(&Keys { main, main_now: i == 0, ..Default::default() }, Vec3::ZERO, 12.0, lake, DT, &mut chance);
        }
        assert!(game.is_out() && (34.0..38.0).contains(&game.float.z), "{}", game.float);
    }
}
