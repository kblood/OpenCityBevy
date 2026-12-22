//! What lies in the boots of cars, and what fits in.

use crate::chance;

/// Boxes in one boot.
pub const ROOM: usize = 4;
/// Metres from the end of the car behind it from which a hand reaches the lock, and at which the lid falls shut again.
pub const REACH: f32 = 1.15;
pub const LEAVES: f32 = 3.2;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Find {
    /// Dollars in the toolbox.
    Cash(i64),
    /// A box somebody buys: its name and its worth.
    Goods(&'static str, i64),
    FirstAid,
    /// A shotgun and shells, in police cars.
    Shotgun(u32),
}

impl Find {
    /// What the prompt calls it.
    pub fn name(&self) -> &'static str {
        match self {
            Find::Cash(_) => "CASH",
            Find::Goods(name, _) => name,
            Find::FirstAid => "FIRST-AID KIT",
            Find::Shotgun(_) => "SHOTGUN",
        }
    }
}

/// Names of the boxes that are found in cars.
pub const GOODS: [&str; 4] = ["toolbox", "box of car radios", "box of spare parts", "crate of wine"];

/// The same car always holds the same: about every second one something.
pub fn find(seed: u64, police: bool) -> Option<Find> {
    if police {
        return Some(if chance(seed, 10) < 0.6 { Find::Shotgun(8) } else { Find::FirstAid });
    }
    let more = chance(seed, 12);
    match chance(seed, 11) {
        x if x < 0.12 => Some(Find::FirstAid),
        x if x < 0.24 => Some(Find::Cash(20 + (more * 13.0) as i64 * 10)),
        x if x < 0.48 => {
            let i = (more * GOODS.len() as f32) as usize;
            Some(Find::Goods(GOODS[i], [60, 180, 120, 240][i]))
        }
        _ => None,
    }
}

/// How near to a boot that was opened another one is the same, metres. Cars in the next bay are further off.
const SAME: f32 = 1.5;
/// So many places are remembered.
const PLACES: usize = 64;

/// Where strangers' boots were opened on this day. Parked cars are made anew in the same place whenever the player comes back
/// or a game is loaded, and their boots would be full again.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Opened {
    pub day: u32,
    pub at: Vec<[f32; 2]>,
}
impl Opened {
    /// Opens the one there. False when that was done before.
    pub fn first(&mut self, day: u32, at: glam::Vec2) -> bool {
        if self.day != day {
            *self = Opened { day, at: vec![] };
        }
        if self.at.iter().any(|p| at.distance(glam::Vec2::from(*p)) < SAME) {
            return false;
        }
        if self.at.len() >= PLACES {
            self.at.remove(0);
        }
        // To the decimetre, for a small save.
        self.at.push([at.x, at.y].map(|v| (v * 10.0).round() / 10.0));
        true
    }
}

/// What E does at an open boot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hand {
    PutIn,
    /// Take what a stranger left there.
    Find,
    TakeOut,
    Shut,
}

pub fn hand(carries: bool, found: bool, boxes: usize) -> Hand {
    match (carries, found) {
        (true, _) if boxes < ROOM => Hand::PutIn,
        (false, true) => Hand::Find,
        (false, false) if boxes > 0 => Hand::TakeOut,
        _ => Hand::Shut,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn about_every_second_boot_holds_something_and_nothing_is_worth_a_fortune() {
        let all: Vec<_> = (0..2000).filter_map(|s| find(s, false)).collect();
        assert!((840..1080).contains(&all.len()), "{}", all.len());
        assert!(all.iter().all(|f| match f {
            Find::Cash(c) => (20..=150).contains(c),
            Find::Goods(name, worth) => GOODS.contains(name) && (50..300).contains(worth),
            Find::FirstAid => true,
            Find::Shotgun(_) => false,
        }));
        assert_eq!(find(7, true), find(7, true));
        assert!((0..50).all(|s| find(s, true).is_some()));
    }

    #[test]
    fn a_boot_is_full_once_a_day_in_each_place() {
        let (mut opened, at) = (Opened::default(), glam::Vec2::new(88.97, 93.04));
        assert!(opened.first(3, at) && !opened.first(3, at) && opened.first(3, at + glam::Vec2::X * 2.5));
        assert!(opened.first(4, at));
        for i in 0..500 {
            assert!(opened.first(4, glam::Vec2::new(i as f32 * 3.0, 500.0)));
        }
        assert_eq!(opened.at.len(), PLACES);
    }

    #[test]
    fn full_arms_put_in_and_empty_ones_take_out() {
        assert_eq!(hand(true, true, 1), Hand::PutIn);
        assert_eq!(hand(true, false, ROOM), Hand::Shut);
        assert_eq!(hand(false, true, 2), Hand::Find);
        assert_eq!(hand(false, false, 2), Hand::TakeOut);
        assert_eq!(hand(false, false, 0), Hand::Shut);
    }
}
