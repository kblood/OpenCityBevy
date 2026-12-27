//! What is caught without a rod: pots that lie on the sea bed for hours, and the net behind the trawler.

use crate::{
    Chance,
    fish::{Bait, Catch, SPECIES, Spot, Waters},
};
use glam::Vec2;
use serde::{Deserialize, Serialize};

/// So many pots one may have, in the hands and in the water together.
pub const POTS: usize = 4;
pub const POT_PRICE: i64 = 45;
/// Hours of the game until the next one has crept in, and how many find room.
pub const SOAK: f32 = 2.5;
pub const POT_ROOM: usize = 4;
/// From this far a pot can be hauled, and no other may be set nearer than `APART`.
pub const REACH: f32 = 9.0;
pub const APART: f32 = 3.0;
const LOBSTER: usize = 19;
const CRAB: usize = 20;

/// Hours since the first day, for what goes on while nobody looks.
pub fn hours(day: u32, hour: f32) -> f64 {
    f64::from(day) * 24.0 + f64::from(hour)
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pot {
    /// Where its buoy swims.
    pub at: Vec2,
    /// When it was set, in [`hours`].
    pub since: f64,
    /// Out on the bay, where the lobsters are; near the piers it is mostly crabs.
    pub bay: bool,
}
impl Pot {
    pub fn holds(&self, now: f64) -> usize {
        // Another clock, as after a sleep that was undone, never takes anything out again.
        ((now - self.since).max(0.0) / f64::from(SOAK)).min(POT_ROOM as f64) as usize
    }
    pub fn haul(&self, now: f64, chance: &mut Chance) -> Vec<Catch> {
        let lobsters = if self.bay { 0.65 } else { 0.25 };
        let one = |_| {
            let kind = if chance.unit() < lobsters { LOBSTER } else { CRAB };
            let (low, high) = SPECIES[kind].kg;
            Catch { kind, kg: tenth(low + (high - low) * chance.unit().powf(1.8)) }
        };
        (0..self.holds(now)).map(one).collect()
    }
}
fn tenth(kg: f32) -> f32 {
    (kg * 10.0).round() / 10.0
}

/// The boat that has a net.
pub const TRAWLER: &str = "cormorant_trawler";
/// So many fish fit into its hold.
pub const HOLD: usize = 30;
/// It fishes between these speeds, in metres a second: slower it sinks, faster it comes up.
pub const TRAWLS: (f32, f32) = (1.5, 7.0);
/// Metres for one fish, on average.
const EVERY: f32 = 28.0;
/// How far behind the stern it swims, and the seconds until it is out or in.
pub const TOW: f32 = 20.0;
const OUT: f32 = 4.0;
const IN: f32 = 6.0;

#[derive(Clone, Debug, Default)]
pub struct Net {
    /// 0 on deck to 1 all the way out.
    pub out: f32,
    pub hauls: bool,
    pub fish: Vec<Catch>,
    /// Metres until the next one.
    next: f32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Caught {
    One,
    /// No more go into the hold.
    Full,
    /// It is on deck again.
    In,
}
impl Net {
    pub fn is_out(&self) -> bool {
        self.out >= 1.0 && !self.hauls
    }
    /// `speed` is the boat's, `room` what the hold still takes.
    pub fn step(&mut self, speed: f32, room: usize, hour: f32, dt: f32, chance: &mut Chance) -> Option<Caught> {
        if self.hauls {
            self.out = (self.out - dt / IN).max(0.0);
            return (self.out <= 0.0).then_some(Caught::In);
        }
        if self.out < 1.0 {
            self.out = (self.out + dt / OUT).min(1.0);
            self.next = EVERY * chance.between(0.6, 1.4);
            return None;
        }
        if !(TRAWLS.0..=TRAWLS.1).contains(&speed) || self.fish.len() >= room {
            return None;
        }
        self.next -= speed * dt;
        if self.next > 0.0 {
            return None;
        }
        self.next = EVERY * chance.between(0.5, 1.5);
        self.fish.push(Self::draw(hour, chance));
        Some(if self.fish.len() >= room { Caught::Full } else { Caught::One })
    }
    /// The small ones of the bay. A tuna swims round a net, and the rare ones lie where none is towed.
    fn draw(hour: f32, chance: &mut Chance) -> Catch {
        const BASS: usize = 5;
        let bay = Spot { waters: Waters::Bay, pier: None };
        loop {
            let c = Catch::draw(bay, hour, 20.0, Bait::Bread, chance);
            if c.kind <= BASS {
                return c;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pot_fills_by_the_hour_until_it_is_full() {
        assert_eq!((SPECIES[LOBSTER].name, SPECIES[CRAB].name), ("Lobster", "Crab"));
        let set = hours(3, 22.0);
        let pot = Pot { at: Vec2::ZERO, since: set, bay: true };
        let after = |h: f64| pot.holds(set + h);
        assert_eq!([after(-5.0), after(0.0), after(2.0), after(2.6), after(7.6), after(500.0)], [0, 0, 0, 1, 3, POT_ROOM]);
        let lobsters = |bay: bool| {
            let mut chance = Chance(4);
            let all: Vec<_> = (0..100).flat_map(|_| Pot { bay, ..pot }.haul(set + 24.0, &mut chance)).collect();
            assert_eq!(all.len(), 400);
            assert!(all.iter().all(|c| c.kg >= c.species().kg.0 && c.kg <= c.species().kg.1));
            all.iter().filter(|c| c.kind == LOBSTER).count()
        };
        assert!(lobsters(true) > 2 * lobsters(false));
    }

    #[test]
    fn the_net_fills_by_the_way_it_is_towed() {
        let mut chance = Chance(9);
        let mut net = Net::default();
        let mut tow = |net: &mut Net, speed: f32, seconds: f32| {
            let steps = (seconds / 0.05) as usize;
            (0..steps).filter_map(|_| net.step(speed, 12, 13.0, 0.05, &mut chance)).collect::<Vec<_>>()
        };
        assert!(tow(&mut net, 4.0, 3.9).is_empty() && !net.is_out());
        tow(&mut net, 4.0, 0.3);
        assert!(net.is_out());
        // Lying still, or in a hurry, it catches nothing.
        assert!(tow(&mut net, 0.5, 60.0).is_empty() && tow(&mut net, 10.0, 60.0).is_empty());
        let news = tow(&mut net, 4.0, 35.0);
        assert!((3..=8).contains(&news.len()), "{} on 140 m", news.len());
        assert_eq!(tow(&mut net, 5.0, 300.0).last(), Some(&Caught::Full));
        assert!(net.fish.len() == 12 && net.fish.iter().all(|c| c.kind <= 5));
        net.hauls = true;
        assert_eq!(tow(&mut net, 0.0, 6.2)[0], Caught::In);
        // A full hold is worth the way, but no fortune.
        let worth: i64 = (0..HOLD).map(|_| Net::draw(13.0, &mut chance).worth()).sum();
        assert!((100..600).contains(&worth), "{worth}");
    }
}
