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
}
const fn fish(name: &'static str, common: [f32; 3], hours: (f32, f32), kg: (f32, f32), price: f32, pull: f32) -> Species {
    Species { name, common, hours, kg, price, pull }
}
pub const SPECIES: [Species; 12] = [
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
];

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
    /// How hard it pulls, 0 to 1.
    pub fn pull(&self) -> f32 {
        let s = self.species();
        let part = ((self.kg - s.kg.0) / (s.kg.1 - s.kg.0)).clamp(0.0, 1.0);
        (s.pull * (0.75 + 0.5 * part)).min(1.0)
    }

    /// What bites here at this hour. A long throw reaches the bigger ones.
    pub fn draw(waters: Waters, hour: f32, throw: f32, chance: &mut Chance) -> Catch {
        let weight = |s: &Species| s.common[waters as usize] * if within(hour, s.hours) { 1.0 } else { 0.08 };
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
        let size = chance.unit().powf(2.6 - (throw / 30.0).clamp(0.0, 1.0));
        Catch { kind, kg: ((low + (high - low) * size) * 10.0).round() / 10.0 }
    }
}

/// The fish on the line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fight {
    pub catch: Catch,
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

pub const LINE: f32 = 45.0;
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
    pub fn new(catch: Catch, far: f32) -> Fight {
        Fight { catch, tension: 0.4, far, runs: false, turn_in: 1.2, tired: 0.0, over: 0.0, slack: 0.0 }
    }
    fn step(&mut self, reel: bool, dt: f32, chance: &mut Chance) -> Option<Outcome> {
        let pull = self.catch.pull() * (1.0 - 0.55 * self.tired);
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
        if self.far >= LINE && self.runs {
            to = 1.2;
        }
        self.tension += (to - self.tension) * (1.0 - (-3.2 * dt).exp());
        let speed = match (reel, self.runs) {
            (true, false) => -3.2 + 1.5 * pull,
            (true, true) => -0.5 + 0.7 * pull,
            (false, true) => 1.0 + 2.6 * pull,
            (false, false) => 0.15,
        };
        self.far = (self.far + speed * dt).min(LINE);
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
/// Time to strike.
pub const STRIKE: f32 = 0.9;

/// How many times its size the float is drawn, and the line, so far from the rod: or they would be less than a dot of the picture.
pub fn grown(far: f32) -> f32 {
    1.0 + far.min(LINE) / 10.0
}

#[derive(Clone, Debug)]
pub struct Fishing {
    pub waters: Waters,
    pub stage: Stage,
    pub charge: Charge,
    /// Where the float lies or will land.
    pub float: Vec3,
    pub throw: f32,
}
impl Fishing {
    pub fn new(waters: Waters) -> Fishing {
        Fishing { waters, stage: Stage::Ready, charge: Charge::default(), float: Vec3::ZERO, throw: 0.0 }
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
                self.throw = 5.0 + 25.0 * power;
                let at = flat(me) + ahead(keys.aim) * self.throw;
                let Some(level) = water(at) else { return self.lose("There is no open water. Turn and throw again.") };
                self.float = Vec3::new(at.x, level, at.y);
                self.stage = Stage::Flying(0.0);
                Some(News::Thrown)
            }
            Stage::Flying(t) => {
                *t += dt;
                if *t < FLIGHT {
                    return None;
                }
                self.stage = Stage::Waiting(chance.between(3.0, 11.0), chance.between(1.0, 3.0));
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
                    let catch = Catch::draw(self.waters, hour, self.throw, chance);
                    self.stage = Stage::Fight(Fight::new(catch, self.throw));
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

    const DT: f32 = 1.0 / 30.0;
    const SEA: fn(Vec2) -> Option<f32> = |_| Some(-2.0);

    /// Plays until something is landed or lost. `reel` decides during the fight.
    fn play(seed: u64, reel: impl Fn(&Fight) -> bool) -> (News, f32) {
        let mut chance = Chance(seed);
        let mut game = Fishing::new(Waters::Bay);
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
        let mut game = Fishing { float, ..Fishing::new(Waters::Bay) };
        assert!(game.float_at(tip).distance(tip) < 0.6);
        for twitch in [0.05, 0.12, 1.0, 3.5] {
            game.stage = Stage::Waiting(5.0, twitch);
            let seen = game.float_at(tip);
            assert!((seen - float).abs().max_element() < 0.2, "{twitch}: {seen}");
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
        let mut fight = Fight::new(Catch { kind: 7, kg: 60.0 }, 25.0);
        let mut chance = Chance(3);
        let end = (0..2000).find_map(|_| fight.step(true, DT, &mut chance));
        assert_eq!(end, Some(Outcome::Snapped));
        // A herring comes in however it is pulled.
        let mut fight = Fight::new(Catch { kind: 0, kg: 0.4 }, 25.0);
        assert_eq!((0..2000).find_map(|_| fight.step(true, DT, &mut chance)), Some(Outcome::Landed));
    }

    #[test]
    fn every_fish_bites_at_its_place_and_hour_only() {
        let mut seen = [0u32; SPECIES.len()];
        let mut chance = Chance(11);
        for (waters, w) in [(Waters::Harbour, 0), (Waters::Bay, 1), (Waters::Lake, 2)] {
            for hour in [2.0, 6.0, 12.0, 19.0, 22.0] {
                for _ in 0..400 {
                    let c = Catch::draw(waters, hour, 20.0, &mut chance);
                    let s = c.species();
                    assert!(s.common[w] > 0.0, "{} in {waters:?}", s.name);
                    assert!(c.kg >= s.kg.0 - 0.06 && c.kg <= s.kg.1 + 0.06 && c.worth() > 0);
                    seen[c.kind] += 1;
                }
            }
        }
        assert!(seen.iter().all(|n| *n > 10), "{seen:?}");
        assert!(within(23.0, (21.0, 5.0)) && within(3.0, (21.0, 5.0)) && !within(12.0, (21.0, 5.0)));
        let mut game = Fishing::new(Waters::Harbour);
        let press = Keys { main: true, main_now: true, ..Default::default() };
        let land = |_: Vec2| None;
        game.step(&press, Vec3::ZERO, 12.0, land, DT, &mut Chance(1));
        let news = game.step(&Keys::default(), Vec3::ZERO, 12.0, land, DT, &mut Chance(1));
        assert!(matches!(news, Some(News::Lost(_))) && !game.is_out());
    }
}
