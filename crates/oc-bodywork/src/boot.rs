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
    /// Its id and rounds.
    Weapon(&'static str, u32),
}

impl Find {
    /// What the prompt calls it.
    pub fn name(&self) -> &'static str {
        match self {
            Find::Cash(_) => "CASH",
            Find::Goods(name, _) => name,
            Find::FirstAid => "FIRST-AID KIT",
            Find::Weapon("shotgun", _) => "SHOTGUN",
            Find::Weapon("pistol", _) => "PISTOL",
            Find::Weapon("bat", _) => "BASEBALL BAT",
            Find::Weapon("knife", _) => "KNIFE",
            Find::Weapon(id, _) => id,
        }
    }
}

/// Who drives such a car, as far as its boot tells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    Police,
    /// Small cars, saloons: families and people on their way home.
    Private,
    /// Cars that cost much.
    Rich,
    /// Pickups and off-roaders.
    Outdoor,
    /// Vans, lorries and whoever works out of one.
    Trade,
    Taxi,
}
impl Sort {
    pub fn by(model: &str) -> Sort {
        match model {
            "skarv_gt" | "sirel_sport" | "marlow_cabrio" | "brannock_muscle" => Sort::Rich,
            "halden_suv" | "harrow_pickup" | "tarn_offroad" => Sort::Outdoor,
            "tolvan_box" | "dray_box" | "carter_van" | "tow_truck" | "burdock_tractor" => Sort::Trade,
            "city_taxi" => Sort::Taxi,
            _ => Sort::Private,
        }
    }
    /// The boxes that lie in such cars, and what somebody gives for them.
    pub fn goods(self) -> &'static [(&'static str, i64)] {
        match self {
            Sort::Police => &[],
            Sort::Private => &[
                ("bag of groceries", 25),
                ("bag of clothes", 55),
                ("sports bag", 45),
                ("suitcase", 90),
                ("laptop", 210),
                ("tennis racket", 50),
                ("toolbox", 60),
            ],
            Sort::Rich => {
                &[("set of golf clubs", 260), ("crate of wine", 240), ("camera bag", 280), ("suitcase", 90), ("bag of clothes", 55)]
            }
            Sort::Outdoor => {
                &[("tent", 110), ("case of fishing gear", 95), ("toolbox", 60), ("sports bag", 45), ("box of spare parts", 120)]
            }
            Sort::Trade => {
                &[("set of drills", 160), ("toolbox", 60), ("box of parcels", 130), ("box of spare parts", 120), ("box of car radios", 180)]
            }
            Sort::Taxi => &[("suitcase", 90), ("bag of clothes", 55), ("laptop", 210)],
        }
    }
}

/// The same car always holds the same: about every second one something.
pub fn find(seed: u64, sort: Sort) -> Option<Find> {
    if sort == Sort::Police {
        return Some(if chance(seed, 10) < 0.6 { Find::Weapon("shotgun", 8) } else { Find::FirstAid });
    }
    let more = chance(seed, 12);
    match chance(seed, 11) {
        x if x < 0.08 => Some(Find::FirstAid),
        x if x < 0.16 => Some(Find::Cash(20 + (more * 13.0) as i64 * 10)),
        x if x < 0.19 => Some(match more {
            m if m < 0.5 => Find::Weapon("bat", 0),
            m if m < 0.75 => Find::Weapon("knife", 0),
            _ => Find::Weapon("pistol", 12),
        }),
        x if x < 0.52 => {
            let all = sort.goods();
            let (name, worth) = all[((more * all.len() as f32) as usize).min(all.len() - 1)];
            Some(Find::Goods(name, worth))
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
        for sort in [Sort::Private, Sort::Rich, Sort::Outdoor, Sort::Trade, Sort::Taxi] {
            let all: Vec<_> = (0..4000).filter_map(|s| find(s, sort)).collect();
            assert!((1900..2260).contains(&all.len()), "{}", all.len());
            assert!(all.iter().all(|f| match f {
                Find::Cash(c) => (20..=150).contains(c),
                Find::Goods(name, worth) => sort.goods().contains(&(*name, *worth)) && (20..300).contains(worth),
                Find::FirstAid => true,
                Find::Weapon(id, _) => *id != "shotgun",
            }));
            let arms = all.iter().filter(|f| matches!(f, Find::Weapon(..))).count();
            assert!((60..190).contains(&arms), "seldom: {arms}");
            assert!(sort.goods().iter().all(|g| all.contains(&Find::Goods(g.0, g.1))));
        }
        assert_eq!(find(7, Sort::Police), find(7, Sort::Police));
        assert!((0..50).all(|s| find(s, Sort::Police).is_some()));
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
