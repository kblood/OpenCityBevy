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
    fn full_arms_put_in_and_empty_ones_take_out() {
        assert_eq!(hand(true, true, 1), Hand::PutIn);
        assert_eq!(hand(true, false, ROOM), Hand::Shut);
        assert_eq!(hand(false, true, 2), Hand::Find);
        assert_eq!(hand(false, false, 2), Hand::TakeOut);
        assert_eq!(hand(false, false, 0), Hand::Shut);
    }
}
