//! Where somebody could hide, for officers who search: alleys, behind bins, behind parked cars, and doors.

use glam::{IVec2, Vec2};
use std::collections::HashMap;

/// Officers look into places this near to where the suspect was last.
pub const REACH: f32 = 26.0;
/// A place that was looked into is not worth another look for so long.
const AGAIN: f64 = 45.0;
const CELL: f32 = 32.0;
/// An alley is looked into every so many metres.
const STEP: f32 = 9.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Alley,
    Bin,
    Car,
    Door,
}

/// A place to stand and look into.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub at: Vec2,
    pub kind: Kind,
}

/// All places of the city that never move, so that only those close by are looked at.
#[derive(Clone, Debug, Default)]
pub struct Places(HashMap<IVec2, Vec<Place>>);
impl Places {
    pub fn add(&mut self, place: Place) {
        self.0.entry((place.at / CELL).floor().as_ivec2()).or_default().push(place);
    }
    /// Along the middle of an alley between two corners.
    pub fn alley(&mut self, a: Vec2, b: Vec2) {
        let (low, size) = (a.min(b), (a - b).abs());
        let (middle, along) = (low + size / 2.0, if size.x > size.y { Vec2::X } else { Vec2::Y });
        let long = size.max_element();
        let steps = (long / STEP).floor().max(1.0) as u32;
        for i in 0..steps {
            let off = ((i as f32 + 0.5) / steps as f32 - 0.5) * long;
            self.add(Place { at: middle + along * off, kind: Kind::Alley });
        }
    }
    pub fn near(&self, p: Vec2, reach: f32) -> impl Iterator<Item = Place> + '_ {
        let (from, to) = (((p - reach) / CELL).floor().as_ivec2(), ((p + reach) / CELL).floor().as_ivec2());
        let cells = (from.x..=to.x).flat_map(move |x| (from.y..=to.y).map(move |y| IVec2::new(x, y)));
        cells.filter_map(move |c| self.0.get(&c)).flatten().copied().filter(move |q| q.at.distance(p) < reach)
    }
}

/// Who looks where, and what was looked into already.
#[derive(Clone, Debug, Default)]
pub struct Beat {
    looked: Vec<(Vec2, f64)>,
    /// Each officer's place, and whether they have looked into it.
    going: Vec<(u32, Vec2, bool)>,
}
impl Beat {
    /// The next place for officer `number` at `from`: the nearest that nobody has looked into or is on the way to.
    pub fn next(&mut self, number: u32, from: Vec2, places: impl Iterator<Item = Place>, now: f64) -> Option<Place> {
        self.looked.retain(|l| now - l.1 < AGAIN);
        self.going.retain(|g| g.0 != number);
        let free = |q: &Place| self.looked.iter().all(|l| l.0.distance(q.at) > 2.5) && self.going.iter().all(|g| g.1.distance(q.at) > 4.0);
        let best = places.filter(free).min_by(|a, b| a.at.distance(from).total_cmp(&b.at.distance(from)))?;
        self.going.push((number, best.at, false));
        Some(best)
    }
    /// An officer stands there and looks. True the first time.
    pub fn looks(&mut self, number: u32, at: Vec2, now: f64) -> bool {
        let Some(going) = self.going.iter_mut().find(|g| g.0 == number && g.1.distance(at) < 0.1 && !g.2) else { return false };
        going.2 = true;
        self.looked.push((at, now));
        true
    }
    /// Whether this officer is on the way to such a place, or looks into it.
    pub fn has(&self, number: u32) -> bool {
        self.going.iter().any(|g| g.0 == number)
    }
    pub fn forget(&mut self) {
        self.looked.clear();
        self.going.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_officers_never_look_into_the_same_place_and_none_twice_in_a_row() {
        let mut places = Places::default();
        places.alley(Vec2::new(0.0, 0.0), Vec2::new(4.0, 27.0));
        places.add(Place { at: Vec2::new(-6.0, 0.0), kind: Kind::Bin });
        places.add(Place { at: Vec2::new(300.0, 0.0), kind: Kind::Bin });
        let here = Vec2::new(0.0, 0.0);
        assert_eq!(places.near(here, REACH).count(), 4, "three looks into the alley and one bin");
        let mut beat = Beat::default();
        let first = beat.next(1, here, places.near(here, REACH), 0.0).unwrap();
        assert!(first.at.distance(Vec2::new(2.0, 4.5)) < 0.01 && first.kind == Kind::Alley, "{first:?}");
        let second = beat.next(2, here, places.near(here, REACH), 0.0).unwrap();
        assert_eq!(second.kind, Kind::Bin);
        assert!(beat.looks(1, first.at, 5.0) && !beat.looks(1, first.at, 6.0), "only the first look counts");
        let third = beat.next(1, first.at, places.near(here, REACH), 6.0).unwrap();
        assert!(third.at.distance(Vec2::new(2.0, 13.5)) < 0.01, "{third:?}");
        beat.looks(1, third.at, 7.0);
        assert_eq!(beat.next(1, first.at, places.near(here, REACH), 51.0).unwrap().at, first.at, "after a while again");
    }
}
