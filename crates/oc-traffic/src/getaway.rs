//! A thief at the wheel of somebody else's car: how long they flee, when they give the car up, and what its owner says afterwards.

use glam::Vec2;

/// Police with a siren this near are after them.
const CHASED: f32 = 90.0;
/// They are right behind.
const CAUGHT_UP: f32 = 40.0;
/// Blocked for so long with the police right behind, or for so long at any time, they run.
const CORNERED: f32 = 3.0;
const BLOCKED: f32 = 15.0;
/// Nobody holds out longer than this against the police.
const LONGEST: f32 = 140.0;
/// They flee at least so long, and after that until nobody has followed them for so long.
const FIRST: f32 = 20.0;
const CALM: f32 = 28.0;
/// How often they look for a way on.
const LOOKS: f32 = 2.0;
/// The player has stopped them if they lose the car so soon after something the player did.
const CREDIT: f32 = 12.0;
/// A car in a worse state than this is no joy to get back.
const RUIN: f32 = 0.35;

/// What the thief sees.
#[derive(Clone, Copy, Debug, Default)]
pub struct Sight {
    /// The nearest siren, and how far off it is.
    pub siren: Option<(Vec2, f32)>,
    /// How fast the car is, either way.
    pub speed: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Way {
    /// On as before.
    On,
    /// Away from there, fast.
    From(Vec2),
    /// Stops, gets out and runs.
    GivesUp,
}

#[derive(Clone, Copy, Debug)]
pub struct Getaway {
    /// Where the car was taken.
    taken: Vec2,
    time: f32,
    chased: f32,
    calm: f32,
    stands: f32,
    looks: f32,
    gone: bool,
    done: bool,
    /// Seconds since the player last got in their way.
    helped: f32,
}

impl Getaway {
    pub fn new(taken: Vec2) -> Getaway {
        Getaway { taken, time: 0.0, chased: 0.0, calm: 0.0, stands: 0.0, looks: 0.0, gone: false, done: false, helped: f32::INFINITY }
    }

    /// Nobody follows any more: from here on they drive like anybody.
    pub fn away(&self) -> bool {
        self.gone
    }

    /// The player rammed them, held a gun on them or got at the door.
    pub fn hinder(&mut self) {
        self.helped = 0.0;
    }

    /// Has only just set off.
    pub fn fresh(&self) -> bool {
        self.time < 4.5
    }

    /// They have a street before them now.
    pub fn look_again(&mut self) {
        self.looks = 0.0;
    }

    /// Whether it was the player who stopped them, if they lose the car now.
    pub fn stopped_by_player(&self) -> bool {
        self.helped < CREDIT
    }

    pub fn step(&mut self, dt: f32, sight: Sight) -> Way {
        self.time += dt;
        self.helped += dt;
        if self.done {
            return Way::GivesUp;
        }
        if self.gone {
            return Way::On;
        }
        let siren = sight.siren.filter(|s| s.1 < CHASED);
        if siren.is_some() {
            (self.chased, self.calm) = (self.chased + dt, 0.0);
        } else {
            self.calm += dt;
        }
        self.stands = if sight.speed < 0.5 { self.stands + dt } else { 0.0 };
        let patience = if siren.is_some_and(|s| s.1 < CAUGHT_UP) { CORNERED } else { BLOCKED };
        if self.stands > patience || self.chased > LONGEST {
            self.done = true;
            return Way::GivesUp;
        }
        if self.time > FIRST && self.calm > CALM {
            self.gone = true;
            return Way::On;
        }
        self.looks -= dt;
        if self.looks > 0.0 {
            return Way::On;
        }
        self.looks = LOOKS;
        Way::From(siren.map_or(self.taken, |s| s.0))
    }
}

/// What the owner says, and pays, when the player has stopped the thief of a car in that shape: 1 is as new.
pub fn thanks(shape: f32) -> (&'static str, i64) {
    if shape < RUIN {
        return ("You stopped the thief. But look at my poor car...", 0);
    }
    ("That's my car! You stopped the thief. Here, you earned this.", 40 + (110.0 * shape.clamp(0.0, 1.0)) as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 0.1;
    fn sight(siren: Option<f32>, speed: f32) -> Sight {
        Sight { siren: siren.map(|far| (Vec2::X * far, far)), speed }
    }
    /// Seconds until they give up or are away, and which.
    fn ends(siren: Option<f32>, speed: f32) -> (f32, Way) {
        let mut g = Getaway::new(Vec2::ZERO);
        for i in 0..4000 {
            let way = g.step(DT, sight(siren, speed));
            if way == Way::GivesUp || g.away() {
                return (i as f32 * DT, way);
            }
        }
        panic!("no end");
    }

    #[test]
    fn a_thief_flees_until_nobody_follows() {
        let (seconds, way) = ends(None, 12.0);
        assert!(way == Way::On && (25.0..32.0).contains(&seconds), "{way:?} after {seconds}");
        let mut g = Getaway::new(Vec2::Y);
        assert_eq!(g.step(DT, sight(None, 12.0)), Way::From(Vec2::Y), "away from where it was taken");
        assert_eq!(g.step(DT, sight(Some(50.0), 12.0)), Way::On, "and not a new way each moment");
        let next = (0..25).map(|_| g.step(DT, sight(Some(50.0), 12.0))).find(|w| *w != Way::On);
        assert_eq!(next, Some(Way::From(Vec2::X * 50.0)), "then away from the siren");
    }

    #[test]
    fn a_thief_who_is_cornered_or_tired_gives_up_for_good() {
        let close = ends(Some(20.0), 0.0);
        assert!(close.1 == Way::GivesUp && close.0 < 4.0, "{close:?}");
        let alone = ends(None, 0.0);
        assert!(alone.1 == Way::GivesUp && (14.0..16.0).contains(&alone.0), "{alone:?}");
        let long = ends(Some(60.0), 15.0);
        assert!(long.1 == Way::GivesUp && (139.0..142.0).contains(&long.0), "{long:?}");
        let mut g = Getaway::new(Vec2::ZERO);
        while g.step(DT, sight(Some(20.0), 0.0)) != Way::GivesUp {}
        assert_eq!(g.step(DT, sight(None, 15.0)), Way::GivesUp);
    }

    #[test]
    fn only_who_hindered_them_just_now_is_thanked_and_a_ruin_earns_nothing() {
        let mut g = Getaway::new(Vec2::ZERO);
        assert!(!g.stopped_by_player());
        g.hinder();
        (0..100).for_each(|_| _ = g.step(DT, sight(None, 9.0)));
        assert!(g.stopped_by_player());
        (0..30).for_each(|_| _ = g.step(DT, sight(None, 9.0)));
        assert!(!g.stopped_by_player());
        assert_eq!(thanks(1.0).1, 150);
        assert_eq!(thanks(0.2).1, 0);
    }
}
