//! Somebody who hides, under water or in a house, and whether the police know where.
//!
//! Whoever goes there unseen is simply gone, and the police go on searching round the last lead. If somebody saw them go, two
//! officers go to that very place and look round there.

use crate::flat;
use glam::{Vec2, Vec3};

/// From so near somebody under water is still seen, in metres.
pub const UNDER: f32 = 6.0;
/// So long after the last look at them officers search the very place.
pub const LOOKS: f64 = 20.0;
/// A lead further than this from the place is about somewhere else.
const SAME: f32 = 1.0;
/// As near as an officer gets to the place itself.
pub const THERE: f32 = 1.5;
/// This far from the walls somebody is out of the doorway.
const CLEAR: f32 = 0.8;
/// Seconds at each corner of a room.
const CORNER: f64 = 4.0;

/// A house one can go into: its room, and the nearest of its doors from both sides.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct House {
    pub low: Vec2,
    pub high: Vec2,
    /// A step before the door, in the street and in the room.
    pub outside: Vec2,
    pub inside: Vec2,
}
impl House {
    pub fn holds(&self, p: Vec2) -> bool {
        p.cmpge(self.low).all() && p.cmple(self.high).all()
    }
    /// Where officer `number` looks round now: from corner to corner, each on a round of their own.
    pub fn corner(&self, number: u32, now: f64) -> Vec2 {
        let share = match (number as u64 * 2 + (now / CORNER) as u64) % 4 {
            0 => Vec2::new(0.25, 0.25),
            1 => Vec2::new(0.75, 0.25),
            2 => Vec2::new(0.75, 0.75),
            _ => Vec2::new(0.25, 0.75),
        };
        self.low + (self.high - self.low) * share
    }
}

/// Where somebody saw the suspect hide.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub at: Vec3,
    pub house: Option<House>,
    since: f64,
}

#[derive(Clone, Debug, Default)]
pub struct Hiding {
    hides: bool,
    spot: Option<Spot>,
    /// The numbers of the officers who go there; 0 is nobody.
    pub seekers: [u32; 2],
    /// One of them was there: now they look round in the room.
    pub reached: bool,
}
impl Hiding {
    /// Tells it whether the suspect hides now. True when that begins: nobody knows of it yet, unless `seen` follows.
    pub fn goes(&mut self, hides: bool) -> bool {
        let begins = hides && !self.hides;
        self.hides = hides;
        if begins {
            (self.spot, self.reached) = (None, false);
        }
        begins
    }
    /// Somebody of the police sees them in their hiding place.
    pub fn seen(&mut self, at: Vec3, house: Option<House>, now: f64) {
        self.spot = Some(Spot { at, house, since: now });
        self.reached = false;
    }
    /// The place to search, as long as that look is fresh and `lead`, the last the police heard, is still about it.
    pub fn spot(&self, lead: Option<Vec3>, now: f64) -> Option<Spot> {
        self.spot.filter(|s| now - s.since < LOOKS && lead.is_some_and(|l| l.distance(s.at) < SAME))
    }
    pub fn after(&self, number: u32) -> bool {
        number > 0 && self.seekers.contains(&number)
    }
}

/// The next step of somebody at `at` on the way to the spot: straight there, or first to the door and through it. `clear` tells
/// whether the way to a point is free.
pub fn way_in(at: Vec2, spot: &Spot, clear: impl Fn(Vec2) -> bool) -> Vec2 {
    let to = flat(spot.at);
    let Some(house) = spot.house else { return to };
    let within = at.cmpge(house.low + CLEAR).all() && at.cmple(house.high - CLEAR).all();
    match () {
        _ if within || clear(to) => to,
        _ if clear(house.inside) => house.inside,
        _ if house.holds(at) => to,
        _ => house.outside,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHOP: House =
        House { low: Vec2::new(-5.0, 0.0), high: Vec2::new(5.0, 10.0), outside: Vec2::new(0.0, -1.2), inside: Vec2::new(0.0, 1.2) };

    #[test]
    fn who_goes_unseen_leaves_no_spot_and_who_is_seen_leaves_one_for_a_while() {
        let (at, mut h) = (Vec3::new(3.0, 0.0, 8.0), Hiding::default());
        assert!(!h.goes(false) && h.goes(true) && !h.goes(true));
        assert_eq!(h.spot(Some(at), 0.0), None);
        h.seen(at, Some(SHOP), 0.0);
        assert_eq!(h.spot(Some(at), LOOKS - 0.1).map(|s| (s.at, s.house)), Some((at, Some(SHOP))));
        assert_eq!(h.spot(Some(at), LOOKS), None, "they do not stand there for ever");
        assert_eq!(h.spot(Some(at + Vec3::X * 5.0), 1.0), None, "the police heard something newer");
        assert_eq!(h.spot(None, 1.0), None);
        // Out of there and into the next place, unseen this time.
        assert!(!h.goes(false) && h.goes(true));
        assert_eq!(h.spot(Some(at), 1.0), None);
    }

    #[test]
    fn nobody_is_a_seeker_by_the_number_nobody_has() {
        let mut h = Hiding::default();
        assert!(!h.after(0) && !h.after(3));
        h.seekers = [3, 0];
        assert!(h.after(3) && !h.after(0));
    }

    #[test]
    fn the_way_in_leads_through_the_door() {
        let spot = |house| Spot { at: Vec3::new(3.0, 0.0, 8.0), house, since: 0.0 };
        let (shop, water, there) = (spot(Some(SHOP)), spot(None), Vec2::new(3.0, 8.0));
        // Round the corner, before the door, in the doorway, in the room, along its wall, and with an open wall.
        assert_eq!(way_in(Vec2::new(20.0, -5.0), &shop, |_| false), SHOP.outside);
        assert_eq!(way_in(SHOP.outside, &shop, |q| q == SHOP.inside), SHOP.inside);
        assert_eq!(way_in(Vec2::new(0.0, 0.1), &shop, |q| q == SHOP.inside), SHOP.inside);
        assert_eq!(way_in(SHOP.inside, &shop, |_| false), there);
        assert_eq!(way_in(Vec2::new(-4.6, 9.0), &shop, |_| false), there);
        assert_eq!(way_in(Vec2::new(3.0, -5.0), &shop, |_| true), there);
        assert_eq!(way_in(Vec2::new(20.0, -5.0), &water, |_| false), there);
    }

    #[test]
    fn two_who_look_round_a_room_are_in_different_corners_of_it() {
        for i in 0..8 {
            let now = i as f64 * CORNER + 0.1;
            let (a, b) = (SHOP.corner(1, now), SHOP.corner(2, now));
            assert!(SHOP.holds(a) && SHOP.holds(b) && a != b && a != SHOP.corner(1, now + CORNER));
        }
    }
}
