//! The three vehicles, how many there are, and how long they try.

use crate::calls::Need;
use glam::Vec2;

/// What one needs to know about a vehicle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kind {
    pub need: Need,
    pub model: &'static str,
    pub paint: u32,
    pub crew: u8,
    /// Half its width and length.
    pub half: Vec2,
    /// The front doors are this far before its middle.
    pub door: f32,
    /// It stops this far from where it is needed, middle to middle.
    pub short: f32,
    /// Its tightest circle is this much more than that of an ambulance.
    pub wide: f32,
    /// m/s on the way there.
    pub pace: f32,
}

pub const KINDS: [Kind; 3] = [
    Kind {
        need: Need::Medic,
        model: "ambulance_van",
        paint: 0xE6E8EA,
        crew: 2,
        half: Vec2::new(1.1, 3.15),
        door: 1.75,
        short: 8.0,
        wide: 0.0,
        pace: 17.0,
    },
    Kind {
        need: Need::Fire,
        model: "fire_engine",
        paint: 0xB3261E,
        crew: 2,
        half: Vec2::new(1.25, 4.2),
        door: 2.9,
        short: 14.0,
        wide: 1.5,
        pace: 15.0,
    },
    Kind {
        need: Need::Tow,
        model: "tow_truck",
        paint: 0xD9A21B,
        crew: 1,
        half: Vec2::new(1.18, 3.35),
        door: 1.8,
        short: 10.5,
        wide: 1.0,
        pace: 13.0,
    },
];
pub fn kind(need: Need) -> &'static Kind {
    KINDS.iter().find(|k| k.need == need).unwrap_or(&KINDS[0])
}

/// At most one of each on an errand. It is sent before the last one is out of sight, but not while more than one still drives home.
const EACH: usize = 1;
const HOME: usize = 1;
/// Seconds between two of the same: after one that did its work, and after one that was lost.
const PAUSE: f64 = 15.0;
const LOST: f64 = 90.0;

/// When the next of each may be sent.
#[derive(Clone, Debug, Default)]
pub struct Service {
    next: [f64; 3],
}
impl Service {
    fn slot(need: Need) -> usize {
        Need::ALL.iter().position(|n| *n == need).unwrap_or(0)
    }
    /// `out` is how many of this kind are on an errand, `home` how many only drive away.
    pub fn may(&self, need: Need, out: usize, home: usize, now: f64) -> bool {
        out < EACH && home <= HOME && now >= self.next[Service::slot(need)]
    }
    /// One is done, or lost.
    pub fn back(&mut self, need: Need, lost: bool, now: f64) {
        self.next[Service::slot(need)] = now + if lost { LOST } else { PAUSE };
    }
    /// There was no place to come from.
    pub fn later(&mut self, need: Need, now: f64) {
        self.next[Service::slot(need)] = now + 1.0;
    }
}

/// How long one errand may take: under way, waiting outside, at work, and altogether.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Watch {
    pub driven: f32,
    pub waited: f32,
    pub worked: f32,
}
const DRIVES: f32 = 100.0;
const WAITS: f32 = 75.0;
const WORKS: f32 = 130.0;
/// A crew that is gone from its vehicle for so long does not come back.
pub const BOARDS: f64 = 22.0;
/// Whoever drives away is gone after this, as soon as the camera looks elsewhere.
pub const LEAVES: f64 = 120.0;
impl Watch {
    pub fn over(&self) -> bool {
        self.driven > DRIVES || self.waited > WAITS || self.worked > WORKS
    }
    /// The crew has a long way back. True while that is no reason to leave without them.
    pub fn walks(&mut self, dt: f32) -> bool {
        self.worked += dt;
        self.worked < 2.0 * WORKS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_is_one_of_each_and_a_pause_between_two() {
        let mut s = Service::default();
        assert!(s.may(Need::Medic, 0, 0, 0.0) && !s.may(Need::Medic, 1, 0, 0.0));
        assert!(s.may(Need::Medic, 0, 1, 0.0) && !s.may(Need::Medic, 0, 2, 0.0));
        s.back(Need::Medic, false, 100.0);
        assert!(!s.may(Need::Medic, 0, 0, 110.0) && s.may(Need::Medic, 0, 0, 116.0) && s.may(Need::Fire, 0, 0, 100.0));
        s.back(Need::Tow, true, 100.0);
        assert!(!s.may(Need::Tow, 0, 0, 180.0) && s.may(Need::Tow, 0, 0, 191.0));
    }

    #[test]
    fn no_errand_lasts_longer_than_five_minutes() {
        let mut w = Watch::default();
        assert!(!w.over());
        w.driven = DRIVES + 0.1;
        assert!(w.over());
        const { assert!(DRIVES + WAITS + WORKS < 310.0) };
        assert!(KINDS.iter().all(|k| kind(k.need) == k));
    }
}
