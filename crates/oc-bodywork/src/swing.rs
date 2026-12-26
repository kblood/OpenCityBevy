//! How a panel moves on its hinge: opened by a hand, held shut by its lock, flapping when the lock is broken, gone when it tore off.
//!
//! A sound latch can miss when somebody drives off in a hurry. A broken one stays loose until repaired.

use crate::{BONNET, BOOT, SLOTS, chance};

/// Seconds for a hand to open or shut one.
const HAND: f32 = 0.32;
/// Wear of a side from which its locks may break, and from which a hinge may, each a bit further for the lucky ones.
const LOOSE: (f32, f32) = (0.4, 0.25);
const TORN: (f32, f32) = (0.72, 0.4);
/// A hit this hard, m/s, takes an open door with it.
const RIPS: f32 = 6.0;
/// The wind gets under a loose bonnet from this speed on, m/s.
const LIFTS: f32 = 13.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Hold {
    #[default]
    Shut,
    /// The lock is broken.
    Loose,
    Torn,
}

/// How the car moves, as its panels feel it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ride {
    /// Along the car, m/s.
    pub speed: f32,
    /// How fast it gains speed along itself and to its left, m/s².
    pub along: f32,
    pub left: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Swing {
    /// 0 shut to 1 wide open.
    pub angle: f32,
    rate: f32,
    /// Somebody holds it open for so many seconds more.
    pub held: f32,
    pub hold: Hold,
    /// Pulled away while closing. The driver can pull it shut again at a stop.
    pub ajar: bool,
    stopped: f32,
}

/// What wear of the sides (front, rear, left, right, top) does to a panel.
pub fn hold(slot: usize, sides: &[f32; 5], seed: u64) -> Hold {
    let side = match slot {
        BONNET => sides[0],
        s if s >= BOOT => sides[1],
        s => sides[2 + s % 2],
    };
    // A car that lay on its roof has bent hinges.
    let wear = side + sides[4] * 0.3;
    let (loose, torn) = (chance(seed, 40 + slot as u64), chance(seed, 60 + slot as u64));
    if wear > TORN.0 + TORN.1 * torn {
        Hold::Torn
    } else if wear > LOOSE.0 + LOOSE.1 * loose {
        Hold::Loose
    } else {
        Hold::Shut
    }
}

impl Swing {
    /// It does not lie in its frame. One with a broken lock always counts: it flaps, and would else be cut out again and again.
    pub fn shows(&self) -> bool {
        self.angle > 0.015 || self.ajar || self.hold != Hold::Shut
    }

    /// Whether anything about it differs from a new car's.
    pub fn whole(&self) -> bool {
        *self == Swing::default()
    }

    /// The driver pulled away before the lock caught.
    pub fn hurry(&mut self) -> bool {
        if self.hold != Hold::Shut || self.ajar || self.angle < 0.1 {
            return false;
        }
        self.held = 0.0;
        self.ajar = true;
        true
    }

    /// The projecting part of this door itself caught something. A slow brush pushes it closed.
    pub fn struck(&mut self, speed: f32) -> bool {
        if self.hold == Hold::Torn || self.angle < 0.1 {
            return false;
        }
        if speed >= RIPS {
            self.hold = Hold::Torn;
            return true;
        }
        self.held = 0.0;
        self.ajar = false;
        self.stopped = 0.0;
        self.angle = 0.0;
        self.rate = 0.0;
        false
    }

    /// Moves it for `dt` seconds; `seconds` is the game's time. True at the moment it falls into its lock.
    pub fn step(&mut self, slot: usize, ride: Ride, seconds: f64, dt: f32) -> bool {
        if self.hold == Hold::Torn || dt <= 0.0 {
            return false;
        }
        let was = self.angle;
        self.held = (self.held - dt).max(0.0);
        if self.ajar {
            self.stopped = if ride.speed.abs() < 0.5 { self.stopped + dt } else { 0.0 };
            if self.stopped >= 1.0 || self.held > 0.0 {
                self.ajar = false;
                self.stopped = 0.0;
            }
        }
        if self.held > 0.0 || self.hold == Hold::Shut && !self.ajar {
            let to = if self.held > 0.0 { 1.0 } else { 0.0 };
            self.angle += (to - self.angle).clamp(-dt / HAND, dt / HAND);
            self.rate = 0.0;
            return was > 0.0 && self.angle == 0.0;
        }
        let wobble = ((seconds * 7.3 + slot as f64 * 2.1) % std::f64::consts::TAU).sin() as f32 * (ride.speed.abs() / 12.0).min(1.0);
        let rest = match slot {
            BONNET if ride.speed > LIFTS => 1.0,
            BONNET => 0.07 + 0.05 * wobble,
            s if s >= BOOT => 0.24 + 0.14 * wobble + 0.02 * ride.along,
            // Hinged in front: braking and the pull of a bend swing it out, the wind presses it shut.
            s => {
                let side = if s % 2 == 0 { 1.0 } else { -1.0 };
                0.35 + 0.05 * wobble - 0.02 * ride.along - 0.045 * ride.left * side - 0.005 * ride.speed
            }
        };
        self.rate += ((rest.clamp(0.03, 1.0) - self.angle) * 45.0 - self.rate * 6.0) * dt;
        self.angle = (self.angle + self.rate * dt).clamp(0.0, 1.0);
        if self.angle == 0.0 || self.angle == 1.0 {
            self.rate = 0.0;
        }
        false
    }
}

/// All panels of a car.
pub type Swings = [Swing; SLOTS];

#[cfg(test)]
mod tests {
    use super::*;

    fn run(s: &mut Swing, slot: usize, ride: Ride, seconds: f32) -> usize {
        (0..(seconds * 60.0) as usize).filter(|i| s.step(slot, ride, *i as f64 / 60.0, 1.0 / 60.0)).count()
    }

    #[test]
    fn a_door_opens_waits_and_falls_shut_once() {
        let mut s = Swing { held: 1.0, ..Swing::default() };
        assert!(!s.shows());
        assert_eq!(run(&mut s, 0, Ride::default(), 0.5), 0);
        assert!(s.angle == 1.0 && s.shows());
        assert_eq!(run(&mut s, 0, Ride::default(), 2.0), 1, "one slam");
        assert!(s.whole());
    }

    #[test]
    fn wear_breaks_locks_then_hinges_and_a_repair_undoes_it() {
        for seed in 0..200 {
            for slot in 0..SLOTS {
                let at = |wear: f32| hold(slot, &[wear, wear, wear, wear, 0.0], seed);
                assert_eq!((at(0.0), at(0.39)), (Hold::Shut, Hold::Shut));
                assert!(at(0.66) >= Hold::Loose);
                assert!((0..20).map(|i| at(i as f32 * 0.05)).is_sorted(), "it only gets worse");
            }
        }
        let torn = (0..1000).filter(|s| hold(0, &[0.0, 0.0, 0.92, 0.0, 0.0], *s) == Hold::Torn).count();
        assert!((400..600).contains(&torn), "{torn}");
        // Only the side that was hit.
        assert_eq!(hold(1, &[0.0, 0.0, 1.0, 0.0, 0.0], 3), Hold::Shut);
        assert_eq!(hold(BONNET, &[0.0, 1.0, 1.0, 1.0, 0.0], 3), Hold::Shut);
    }

    #[test]
    fn a_loose_bonnet_flies_up_at_speed_and_a_loose_door_swings_out_under_braking() {
        let loose = Swing { hold: Hold::Loose, ..Swing::default() };
        let mut bonnet = loose;
        run(&mut bonnet, BONNET, Ride { speed: 8.0, ..Ride::default() }, 3.0);
        assert!(bonnet.angle < 0.25 && bonnet.shows(), "{}", bonnet.angle);
        run(&mut bonnet, BONNET, Ride { speed: 20.0, ..Ride::default() }, 2.0);
        assert!(bonnet.angle > 0.9, "{}", bonnet.angle);
        let (mut calm, mut brakes) = (loose, loose);
        run(&mut calm, 0, Ride { speed: 10.0, ..Ride::default() }, 3.0);
        run(&mut brakes, 0, Ride { speed: 10.0, along: -8.0, ..Ride::default() }, 3.0);
        assert!(brakes.angle > calm.angle + 0.1, "{} {}", brakes.angle, calm.angle);
    }

    #[test]
    fn a_hit_takes_an_open_door_along() {
        let mut shut = Swing::default();
        assert!(!shut.struck(20.0));
        let mut open = Swing { angle: 0.8, ..Swing::default() };
        assert!(!open.struck(3.0) && open.whole());
        open.angle = 0.21;
        assert!(open.struck(9.0) && !open.struck(9.0));
        assert!(open.shows() && open.hold == Hold::Torn);
    }

    #[test]
    fn a_missed_latch_swings_in_a_bend_then_closes_at_a_stop() {
        let mut door = Swing { angle: 0.7, held: 0.2, ..Swing::default() };
        assert!(door.hurry() && !door.hurry());
        let mut right = door;
        let turn = Ride { speed: 9.0, left: 4.0, along: 0.0 };
        run(&mut door, 0, turn, 4.0);
        run(&mut right, 1, turn, 4.0);
        assert!(right.angle > door.angle + 0.2 && door.ajar);
        assert_eq!(run(&mut door, 0, Ride::default(), 2.0), 1);
        assert!(door.whole());
    }
}
