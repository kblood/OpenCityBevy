//! A parcel for a shop somewhere in the city, to be there before the time is up.

use crate::Chance;
use glam::Vec2;

/// For a parcel in time, and for one that is late.
pub const PAY: i64 = 25;
pub const LATE: i64 = 5;
/// The shops that one is sent to are so far away.
const FAR: (f32, f32) = (220.0, 750.0);
/// Hours that a shop must still be open when one sets out.
pub const OPEN: f32 = 4.0;
/// How near one must be to hand it over.
pub const REACH: f32 = 1.9;

/// A shop that takes a parcel: where a customer stands in it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Door {
    pub name: String,
    pub at: Vec2,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    pub to: Door,
    pub time: f32,
    /// Seconds left; less than none when it is late.
    pub left: f32,
}
impl Run {
    pub fn new(to: Door, from: Vec2) -> Run {
        // The way to a car and into the shop on foot with full arms, and a drive round some corners.
        let time = ((75.0 + to.at.distance(from) / 8.0) / 5.0).round() * 5.0;
        Run { to, time, left: time }
    }
    pub fn late(&self) -> bool {
        self.left <= 0.0
    }
    pub fn pays(&self) -> i64 {
        if self.late() { LATE } else { PAY }
    }
    pub fn clock(&self) -> String {
        let t = self.left.max(0.0).ceil() as u32;
        format!("{}:{:02}", t / 60, t % 60)
    }
}

/// One of the shops, not the last one again if there are others.
pub fn choose<'a>(doors: &'a [Door], from: Vec2, last: &str, chance: &mut Chance) -> Option<&'a Door> {
    let fits = |d: &&Door| (FAR.0..FAR.1).contains(&d.at.distance(from));
    let all: Vec<&Door> = doors.iter().filter(fits).collect();
    let new: Vec<&Door> = all.iter().copied().filter(|d| d.name != last).collect();
    let from = if new.is_empty() { all } else { new };
    from.get((chance.unit() * from.len() as f32) as usize).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_goes_to_another_shop_that_is_neither_near_nor_far() {
        let door = |name: &str, x: f32| Door { name: name.into(), at: Vec2::new(x, 0.0) };
        let doors = [door("near", 50.0), door("one", 300.0), door("two", -500.0), door("far", 900.0)];
        let mut chance = Chance(1);
        let names: Vec<String> = (0..40).map(|_| choose(&doors, Vec2::ZERO, "", &mut chance).unwrap().name.clone()).collect();
        assert!(names.iter().all(|n| n == "one" || n == "two") && names.contains(&"one".into()) && names.contains(&"two".into()));
        assert!((0..20).all(|_| choose(&doors, Vec2::ZERO, "one", &mut chance).unwrap().name == "two"));
        assert_eq!(choose(&doors[..2], Vec2::ZERO, "one", &mut chance).unwrap().name, "one", "there is no other");
        assert_eq!(choose(&doors[..1], Vec2::ZERO, "", &mut chance), None);
    }

    #[test]
    fn a_late_parcel_pays_less() {
        let mut run = Run::new(Door { name: "there".into(), at: Vec2::X * 400.0 }, Vec2::ZERO);
        assert_eq!((run.time, run.clock().as_str(), run.pays()), (125.0, "2:05", PAY));
        run.left = -3.0;
        assert_eq!((run.clock().as_str(), run.pays()), ("0:00", LATE));
    }
}
