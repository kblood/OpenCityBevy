//! The police dog: the trail somebody leaves on foot, how the dog follows it, and how it holds them. It never hurts anybody badly,
//! and a car, water or rain rob it of the trail.

use glam::Vec2;
use std::collections::VecDeque;

pub const FROM_STARS: u8 = 2;
/// Unseen for this long before the dog is let out.
pub const AFTER: f64 = 5.0;
/// Metres a second: on the trail with the handler behind, let go, and back to the handler.
pub const TRACKS: f32 = 3.4;
pub const SPRINTS: f32 = 6.4;
pub const RETURNS: f32 = 3.2;
/// The handler keeps up this near, or the dog waits.
pub const LEASH: f32 = 8.0;
/// The handler warns when the suspect is this near and in sight, and lets go this much later.
pub const LETS_GO: f32 = 13.0;
pub const WARNING: f64 = 1.6;
/// It runs after somebody only so long: whoever has a good start gets away.
pub const TIRES: f64 = 6.0;
pub const REACHES: f32 = 0.95;
/// After it was shaken off, or lost the trail.
pub const RESTS: f64 = 14.0;
/// Whoever gives up to it is guarded for so long without an officer who sees them, and may move this far.
pub const GUARDS: f64 = 20.0;
pub const MOVES: f32 = 3.0;
/// It finds a trail that passes this near.
pub const NOSE: f32 = 9.0;

/// A point of the trail this often, only so many, and gone after so long when it is dry.
const STEP: f32 = 1.5;
const MOST: usize = 160;
const LASTS: f64 = 140.0;

/// Where somebody walked, and when.
#[derive(Clone, Debug, Default)]
pub struct Trail(VecDeque<(Vec2, f64)>);
impl Trail {
    /// They are at `p` on foot. A leap means that they did not walk there.
    pub fn walk(&mut self, p: Vec2, now: f64, rain: f32) {
        let lasts = LASTS * f64::from(1.0 - 0.6 * rain.clamp(0.0, 1.0));
        while self.0.front().is_some_and(|f| now - f.1 > lasts) {
            self.0.pop_front();
        }
        match self.0.back() {
            Some(last) if last.0.distance(p) < STEP => return,
            Some(last) if last.0.distance(p) > 6.0 => self.0.clear(),
            _ => {}
        }
        if self.0.len() == MOST {
            self.0.pop_front();
        }
        self.0.push_back((p, now));
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    /// The freshest scent within `reach` of the dog.
    pub fn scent(&self, dog: Vec2, reach: f32) -> Option<(Vec2, f64)> {
        self.0.iter().rev().copied().find(|q| q.0.distance(dog) < reach)
    }
    /// The next point after the one from `when`.
    pub fn after(&self, when: f64) -> Option<(Vec2, f64)> {
        self.0.get(self.0.partition_point(|q| q.1 <= when)).copied()
    }
    /// They got into a car, or into the water: what lies behind leads nowhere.
    pub fn clear(&mut self) {
        self.0.clear();
    }
}

/// How hard it bites, how often, and how often at most. Whoever is hurt already is only held.
const BITE: f32 = 3.0;
const EVERY: f32 = 2.4;
const BITES: u32 = 3;
const SPARES: f32 = 30.0;
/// One press loosens it so much, it takes hold again so fast, and it lets go by itself after so long.
const SHAKE: f32 = 0.13;
const GRIPS: f32 = 0.16;
const HOLDS: f32 = 7.0;

#[derive(Clone, Copy, Debug, Default)]
pub struct Grip {
    since: f32,
    bites: u32,
    /// 0 to 1: how loose it is.
    pub loose: f32,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Held {
    Holds,
    /// Hurts by so much, and holds.
    Bites(f32),
    LetsGo,
}
impl Grip {
    pub fn step(&mut self, dt: f32, presses: u32, health: f32) -> Held {
        self.loose = (self.loose + presses as f32 * SHAKE - GRIPS * dt).max(0.0);
        let bites = self.bites < BITES && self.since >= self.bites as f32 * EVERY;
        self.since += dt;
        if self.loose >= 1.0 || self.since > HOLDS {
            return Held::LetsGo;
        }
        if bites {
            self.bites += 1;
            if health > SPARES {
                return Held::Bites(BITE);
            }
        }
        Held::Holds
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dog_follows_every_step_until_the_trail_ends() {
        let mut trail = Trail::default();
        for i in 0..40 {
            trail.walk(Vec2::new(0.0, i as f32 * 0.5), f64::from(i), 0.0);
        }
        let (at, mut when) = trail.scent(Vec2::new(3.0, 4.0), NOSE).unwrap();
        assert!(at.y > 10.0 && at.distance(Vec2::new(3.0, 4.0)) < NOSE, "the freshest one it can smell, {at}");
        let mut last = at;
        while let Some((next, then)) = trail.after(when) {
            assert!(next.distance(last) < 1.6 && then > when);
            (last, when) = (next, then);
        }
        assert_eq!(last, Vec2::new(0.0, 19.5));
        // A lift in a car: the old trail does not lead on.
        trail.walk(Vec2::new(80.0, 0.0), 50.0, 0.0);
        assert_eq!(trail.scent(Vec2::ZERO, 30.0), None);
        assert!(trail.scent(Vec2::new(80.0, 1.0), NOSE).is_some());
    }

    #[test]
    fn rain_washes_the_trail_away_sooner() {
        for (rain, left) in [(0.0, true), (1.0, false)] {
            let mut trail = Trail::default();
            trail.walk(Vec2::ZERO, 0.0, rain);
            trail.walk(Vec2::new(2.0, 0.0), 90.0, rain);
            assert_eq!(trail.scent(Vec2::ZERO, 0.5).is_some(), left);
        }
    }

    #[test]
    fn it_holds_without_hurting_much_and_can_be_shaken_off() {
        let hold = |presses: u32, health: f32| {
            let (mut grip, mut hurt, mut seconds) = (Grip::default(), 0.0, 0.0);
            loop {
                // So many presses a second, in frames of a tenth.
                let press = u32::from(presses > 0 && ((seconds * 10.0f32).round() as u32).is_multiple_of(10 / presses.max(1)));
                match grip.step(0.1, press, health - hurt) {
                    Held::Bites(n) => hurt += n,
                    Held::LetsGo => return (hurt, seconds),
                    Held::Holds => {}
                }
                seconds += 0.1;
            }
        };
        let (hurt, seconds) = hold(0, 100.0);
        assert!(hurt == 9.0 && (6.8..7.4).contains(&seconds), "{hurt} in {seconds} s");
        let (hurt, seconds) = hold(5, 100.0);
        assert!(hurt <= 3.0 && (1.0..2.4).contains(&seconds), "{hurt} in {seconds} s");
        assert_eq!(hold(0, 25.0).0, 0.0, "somebody who is hurt is only held");
    }
}
