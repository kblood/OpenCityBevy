//! The taxi shift: somebody waves at the kerb, wants to go somewhere, and pays by the way, the time and how clean the ride was.

use crate::{
    drive::Pose,
    map::{Map, forward, left},
};
use glam::Vec2;

#[derive(Clone, Debug, PartialEq)]
pub struct Fare {
    /// Where the car stops for them, and which way it points.
    pub pickup: Vec2,
    pub way: Vec2,
    /// Where they stand and wave.
    pub hailer: Vec2,
    pub drop: Vec2,
    pub to: String,
    pub metres: f32,
}

const FIRST: [&str; 8] = ["Cinder", "Alder", "Mason", "Fletch", "Rook", "Hearth", "Ledger", "Wren"];
const LAST: [&str; 6] = ["Walk", "Steps", "Row", "Court", "Terrace", "End"];

pub const PICKUP_SECONDS: f32 = 115.0;
pub const DROP_SECONDS: f32 = 130.0;
const BETWEEN: f32 = 1.8;
/// Half a lane to the kerb, and a step onto the pavement.
const HAILER_OUT: f32 = 5.7;

/// All fares of the downtown streets: picked up on one block, set down on a later one of the same or a crossing street.
pub fn fares(map: &Map) -> Vec<Fare> {
    let lanes: Vec<usize> =
        (0..map.lanes.len()).filter(|&i| !map.lanes[i].turn && map.lanes[i].class == "downtown" && map.lanes[i].length > 60.0).collect();
    let mut out: Vec<Fare> = Vec::new();
    for (n, &i) in lanes.iter().enumerate() {
        let (pickup, way) = map.lanes[i].point(map.lanes[i].length * 0.6);
        // A steady spread of trips, two to seven blocks long.
        let Some(&j) = lanes.iter().cycle().skip(n + 7 + n % 5 * 6).take(lanes.len()).find(|&&j| {
            let off = map.lanes[j].point(map.lanes[j].length * 0.5).0.distance(pickup);
            (160.0..520.0).contains(&off)
        }) else {
            continue;
        };
        let (drop, drop_way) = map.lanes[j].point(map.lanes[j].length * 0.5);
        let spot = |lane: usize, along: f32, at: Vec2, way: Vec2| crate::map::Spot { lane, along, at, way, off: 0.0 };
        let from = spot(i, map.lanes[i].length * 0.6, pickup, way);
        let Some(road) = map.road(from, spot(j, map.lanes[j].length * 0.5, drop, drop_way)) else { continue };
        out.push(Fare {
            pickup,
            way,
            hailer: pickup - left(way) * HAILER_OUT,
            drop,
            to: format!("{} {}", FIRST[n % 8], LAST[n / 8 % 6]),
            metres: crate::map::length(&road),
        });
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Price {
    pub base: i64,
    pub tip: i64,
    pub bonus: i64,
}
impl Price {
    pub fn all(self) -> i64 {
        self.base + self.tip + self.bonus
    }
}

/// What a ride pays. `streak` counts this ride too.
pub fn price(metres: f32, seconds: f32, clean: bool, streak: u32) -> Price {
    let target = 9.0 + metres / 7.0;
    let base = 10 + (metres * 0.025 + seconds.min(2.0 * target) * 0.05).round() as i64;
    let tip = if clean && seconds <= target { (base as f32 * 0.3).round() as i64 } else { 0 };
    Price { base, tip, bonus: i64::from(streak.saturating_sub(1).min(5)) * 2 }
}

/// What the shift sees each frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct Sight {
    pub dt: f32,
    pub car: Pose,
    /// The player still drives the car they began with.
    pub driving: bool,
    pub wrecked: bool,
    pub rider_well: bool,
    /// The rider has sat down.
    pub rider_in: bool,
    /// The car hit something hard.
    pub bumped: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// A new fare waits; make the hailer.
    Fare(usize),
    /// The car stands right: the hailer gets in.
    Board,
    Ride,
    Paid(Price),
    Over(&'static str),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stage {
    Between(f32),
    Pickup,
    Boarding(f32),
    Ride,
    Over,
}

pub struct Shift {
    pub fares: Vec<Fare>,
    pub stage: Stage,
    pub fare: usize,
    pub streak: u32,
    pub earned: i64,
    spent: f32,
    clean: bool,
}

impl Shift {
    pub fn new(fares: Vec<Fare>) -> Shift {
        Shift { fares, stage: Stage::Between(0.0), fare: usize::MAX, streak: 0, earned: 0, spent: 0.0, clean: true }
    }

    pub fn now(&self) -> Option<&Fare> {
        self.fares.get(self.fare)
    }

    pub fn seconds_left(&self) -> Option<f32> {
        match self.stage {
            Stage::Pickup => Some((PICKUP_SECONDS - self.spent).max(0.0)),
            Stage::Ride => Some((DROP_SECONDS - self.spent).max(0.0)),
            _ => None,
        }
    }

    pub fn text(&self) -> String {
        match (self.stage, self.now()) {
            (Stage::Pickup, _) => "Stop beside the fare who waves".into(),
            (Stage::Boarding(_), _) => "Wait for the passenger".into(),
            (Stage::Ride, Some(fare)) => format!("Take the passenger to {}", fare.to),
            _ => "Look for a fare".into(),
        }
    }

    pub fn step(&mut self, s: Sight) -> Option<Event> {
        if self.stage == Stage::Over {
            return None;
        }
        if !s.driving {
            return self.over(if s.wrecked { "The cab is wrecked." } else { "You left the cab." });
        }
        if s.wrecked {
            return self.over("The cab is wrecked.");
        }
        self.spent += s.dt;
        self.clean &= !s.bumped;
        let stopped = s.car.speed.abs() < 0.6;
        let has_rider = !matches!(self.stage, Stage::Between(_));
        if has_rider && !s.rider_well {
            return self.over("The passenger is unavailable.");
        }
        match self.stage {
            Stage::Between(rest) if rest > 0.0 => self.stage = Stage::Between(rest - s.dt),
            Stage::Between(_) => {
                let Some(next) = self.nearest(s.car) else { return self.over("Nobody needs a cab.") };
                (self.fare, self.stage, self.spent) = (next, Stage::Pickup, 0.0);
                return Some(Event::Fare(next));
            }
            Stage::Pickup => {
                let fare = &self.fares[self.fare];
                let near = fare.pickup.distance(s.car.at) < 5.2 && fare.hailer.distance(s.car.at) < 8.5;
                if near && stopped && forward(s.car.yaw).dot(fare.way) >= 0.75 {
                    self.stage = Stage::Boarding(0.0);
                    return Some(Event::Board);
                }
                if self.spent > PICKUP_SECONDS {
                    return self.over("The passenger took another cab.");
                }
            }
            Stage::Boarding(waited) => {
                if s.rider_in || waited > 6.0 {
                    (self.stage, self.spent, self.clean) = (Stage::Ride, 0.0, true);
                    return Some(Event::Ride);
                }
                self.stage = Stage::Boarding(waited + s.dt);
            }
            Stage::Ride => {
                if self.fares[self.fare].drop.distance(s.car.at) < 5.0 && stopped {
                    self.streak += 1;
                    let price = price(self.fares[self.fare].metres, self.spent, self.clean, self.streak);
                    self.earned += price.all();
                    self.stage = Stage::Between(BETWEEN);
                    return Some(Event::Paid(price));
                }
                if self.spent > DROP_SECONDS {
                    return self.over("The passenger ran out of time.");
                }
            }
            Stage::Over => {}
        }
        None
    }

    fn over(&mut self, why: &'static str) -> Option<Event> {
        self.stage = Stage::Over;
        Some(Event::Over(why))
    }

    /// The nearest fare that is not the last one; one that faces the other way counts as farther.
    fn nearest(&self, car: Pose) -> Option<usize> {
        let cost = |f: &Fare| f.pickup.distance(car.at) + 10.0 * (1.0 - f.way.dot(forward(car.yaw)));
        let all = self.fares.iter().enumerate().filter(|(i, f)| *i != self.fare && f.pickup.distance(car.at) > 12.0);
        all.min_by(|a, b| cost(a.1).total_cmp(&cost(b.1))).map(|(i, _)| i)
    }
}

/// The price of a ride in a cab that somebody else drives, agreed before it starts.
pub fn cab_price(metres: f32) -> i64 {
    8 + (metres * 0.05).round() as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fare(x: f32) -> Fare {
        Fare {
            pickup: Vec2::new(x, 0.0),
            way: Vec2::Y,
            hailer: Vec2::new(x - 5.7, 0.0),
            drop: Vec2::new(x, 300.0),
            to: "Rook Row".into(),
            metres: 300.0,
        }
    }

    #[test]
    fn a_ride_pays_by_way_time_and_care() {
        assert_eq!(price(300.0, 45.0, true, 1), Price { base: 20, tip: 6, bonus: 0 });
        assert_eq!(price(300.0, 45.0, false, 3), Price { base: 20, tip: 0, bonus: 4 });
        assert_eq!(price(300.0, 70.0, true, 99).bonus, 10);
        // The first mission pays 115: even a long and clean ride at the end of a good shift stays below it.
        assert!(price(2200.0, DROP_SECONDS, true, 99).all() < 115);
        // Waiting does not pay without end.
        assert_eq!(price(300.0, 1000.0, true, 1), price(300.0, 5000.0, true, 1));
    }

    #[test]
    fn a_shift_goes_from_fare_to_fare_until_the_car_is_left() {
        let mut shift = Shift::new(vec![fare(0.0), fare(40.0)]);
        let mut s = Sight { dt: 0.1, driving: true, rider_well: true, ..default() };
        s.car.at = Vec2::new(0.0, -50.0);
        assert_eq!(shift.step(s), Some(Event::Fare(0)));
        s.car = Pose { at: Vec2::new(0.0, 1.0), yaw: std::f32::consts::PI, speed: 0.0 };
        assert_eq!(shift.step(s), None, "faces the wrong way");
        s.car.yaw = 0.1;
        assert_eq!(shift.step(s), Some(Event::Board));
        s.rider_in = true;
        assert_eq!(shift.step(s), Some(Event::Ride));
        s.car.at = Vec2::new(0.0, 298.0);
        s.car.speed = 9.0;
        assert_eq!(shift.step(s), None, "still rolling");
        s.car.speed = 0.0;
        assert!(matches!(shift.step(s), Some(Event::Paid(p)) if p.tip > 0));
        let next = (0..30).find_map(|_| shift.step(s));
        assert_eq!(next, Some(Event::Fare(1)), "never the same one twice in a row");
        s.driving = false;
        assert!(matches!(shift.step(s), Some(Event::Over(_))) && shift.step(s).is_none());
    }

    fn default<T: Default>() -> T {
        T::default()
    }
}
