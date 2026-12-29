//! Ambulance and fire runs: call after call from a depot vehicle, each a little tighter and better paid.

use crate::map::{Map, Spot};
use glam::Vec2;
use serde::Deserialize;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Service {
    Medic,
    Fire,
}

/// Where a service's vehicle stands ready, and what it looks like.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Depot {
    pub service: Service,
    pub name: String,
    pub model: String,
    pub paint: String,
    /// An anchor; the vehicle stands at the nearest kerb.
    pub at: String,
    /// The same in Larkhaven, which has no anchors: a point on its land, and the vehicle stands at the nearest kerb to it.
    #[serde(default)]
    pub larkhaven: Option<[f32; 2]>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stage {
    Between(f32),
    /// On the way to the call.
    Approach,
    /// Beside the patient, or with the hose out; seconds done.
    Work(f32),
    Hospital,
    Over,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Sight {
    pub dt: f32,
    pub at: Vec2,
    pub speed: f32,
    pub driving: bool,
    pub wrecked: bool,
    /// The patient lives, or the burning car has not blown up.
    pub well: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// A new call at [`Run::site`].
    Call,
    Ignite,
    /// Water on the fire this frame.
    Spray,
    /// The patient is on board.
    Loaded,
    Done(i64),
    Over(&'static str),
}

pub struct Run {
    pub service: Service,
    pub stage: Stage,
    pub level: u32,
    pub site: Vec2,
    pub hospital: Vec2,
    pub earned: i64,
    /// Places a call can come from, near the depot first.
    sites: Vec<Vec2>,
    left: f32,
    burning: bool,
}

const BETWEEN: f32 = 2.4;
const PICKUP_REACH: f32 = 6.7;
const PICKUP_SECONDS: f32 = 1.65;
const HOSE_REACH: f32 = 12.0;
const HOSE_SECONDS: f32 = 2.1;
const IGNITE_REACH: f32 = 30.0;
pub const FIRE_SECONDS: f32 = 26.0;
const HOSPITAL_REACH: f32 = 5.2;
/// What the first call pays, and how much more each further one, so many times. A fire is out in half the time of a ride to the hospital,
/// so it goes up more slowly: both runs bring about the same in a minute.
const MEDIC_PAYS: (i64, i64) = (135, 32);
const FIRE_PAYS: (i64, i64) = (115, 8);
const RAISES: u32 = 8;

/// Kerb places on streets around `depot` where calls come from, nearest first.
pub fn sites(map: &Map, depot: Vec2) -> Vec<Vec2> {
    let mut all: Vec<Vec2> = map
        .lanes
        .iter()
        .filter(|l| !l.turn && l.length > 50.0 && l.class != "arterial")
        .map(|l| {
            let (at, way) = l.point(l.length * 0.5);
            crate::drive::kerb(at, way)
        })
        .filter(|p| (60.0..420.0).contains(&p.distance(depot)))
        .collect();
    all.sort_by(|a, b| a.distance(depot).total_cmp(&b.distance(depot)));
    all
}

/// The kerb beside a lane place.
pub fn beside(spot: &Spot) -> Vec2 {
    crate::drive::kerb(spot.at, spot.way)
}

impl Run {
    pub fn new(service: Service, sites: Vec<Vec2>, hospital: Vec2) -> Run {
        Run { service, stage: Stage::Between(0.0), level: 0, site: hospital, hospital, earned: 0, sites, left: 0.0, burning: false }
    }

    pub fn seconds_left(&self) -> Option<f32> {
        matches!(self.stage, Stage::Approach | Stage::Work(_) | Stage::Hospital).then_some(self.left.max(0.0))
    }

    pub fn is_burning(&self) -> bool {
        self.burning && matches!(self.stage, Stage::Approach | Stage::Work(_))
    }
    pub fn goal(&self) -> Option<Vec2> {
        match self.stage {
            Stage::Approach | Stage::Work(_) => Some(self.site),
            Stage::Hospital => Some(self.hospital),
            _ => None,
        }
    }

    pub fn text(&self) -> String {
        match (self.service, self.stage) {
            (Service::Medic, Stage::Approach) => format!("Call {}: reach the patient", self.level),
            (Service::Medic, Stage::Work(_)) => "Stand still while the patient is loaded".into(),
            (Service::Medic, Stage::Hospital) => "Bring the patient to the hospital".into(),
            (Service::Fire, Stage::Approach) => format!("Call {}: reach the burning car", self.level),
            (Service::Fire, Stage::Work(_)) => "Stop close to the fire and hose it down".into(),
            _ => "Wait for the next call".into(),
        }
    }

    pub fn step(&mut self, s: Sight) -> Option<Event> {
        if self.stage == Stage::Over {
            return None;
        }
        if s.wrecked {
            return self.over("The vehicle is wrecked.");
        }
        if !s.driving {
            return self.over("You left the vehicle.");
        }
        let stopped = s.speed.abs() < 0.8;
        if !matches!(self.stage, Stage::Between(_)) {
            self.left -= s.dt;
            if !s.well {
                return self.over(if self.service == Service::Medic { "The patient died." } else { "The car blew up." });
            }
            if self.left <= 0.0 {
                return self.over(if self.service == Service::Medic { "The patient waited too long." } else { "The car burned out." });
            }
        }
        match self.stage {
            Stage::Between(rest) if rest > 0.0 => self.stage = Stage::Between(rest - s.dt),
            Stage::Between(_) => {
                // Farther and farther out, but never where the vehicle already stands.
                let first = (self.level * 2) as usize;
                let count = self.sites.len().max(1);
                let next = (0..count)
                    .filter_map(|n| self.sites.get((first + n) % count))
                    .find(|p| p.distance(s.at) > 24.0 && p.distance(self.site) > 24.0);
                let Some(&site) = next else { return self.over("No more calls.") };
                self.level += 1;
                self.site = site;
                self.stage = Stage::Approach;
                self.burning = false;
                self.left = match self.service {
                    Service::Medic => (68.0 - 4.0 * self.level as f32).max(39.0) + self.site.distance(s.at) / 12.0,
                    Service::Fire => 40.0 + self.site.distance(s.at) / 7.0,
                };
                return Some(Event::Call);
            }
            Stage::Approach => {
                let off = self.site.distance(s.at);
                if self.service == Service::Fire && !self.burning && off < IGNITE_REACH {
                    self.burning = true;
                    self.left = FIRE_SECONDS;
                    return Some(Event::Ignite);
                }
                let reach = if self.service == Service::Medic { PICKUP_REACH } else { HOSE_REACH };
                if stopped && off < reach {
                    self.stage = Stage::Work(0.0);
                }
            }
            Stage::Work(done) => {
                let (reach, seconds) =
                    if self.service == Service::Medic { (PICKUP_REACH, PICKUP_SECONDS) } else { (HOSE_REACH, HOSE_SECONDS) };
                if !stopped || self.site.distance(s.at) > reach {
                    self.stage = Stage::Approach;
                    return None;
                }
                self.stage = Stage::Work(done + s.dt);
                if done + s.dt < seconds {
                    return (self.service == Service::Fire).then_some(Event::Spray);
                }
                if self.service == Service::Fire {
                    return Some(self.done());
                }
                self.stage = Stage::Hospital;
                self.left = (80.0 - 4.0 * self.level as f32).max(45.0) + self.hospital.distance(s.at) / 12.0;
                return Some(Event::Loaded);
            }
            Stage::Hospital => {
                if stopped && self.hospital.distance(s.at) < HOSPITAL_REACH {
                    return Some(self.done());
                }
            }
            Stage::Over => {}
        }
        None
    }

    fn done(&mut self) -> Event {
        let (first, more) = if self.service == Service::Medic { MEDIC_PAYS } else { FIRE_PAYS };
        let pay = first + i64::from((self.level - 1).min(RAISES)) * more;
        self.earned += pay;
        self.stage = Stage::Between(BETWEEN);
        Event::Done(pay)
    }

    fn over(&mut self, why: &'static str) -> Option<Event> {
        self.stage = Stage::Over;
        Some(Event::Over(why))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn go(run: &mut Run, s: Sight, seconds: f32) -> Vec<Event> {
        (0..(seconds / s.dt) as usize).filter_map(|_| run.step(s)).collect()
    }

    #[test]
    fn a_patient_is_fetched_and_brought_in_and_the_next_call_pays_more() {
        let sites = vec![Vec2::new(100.0, 0.0), Vec2::new(150.0, 0.0), Vec2::new(200.0, 0.0)];
        let mut run = Run::new(Service::Medic, sites, Vec2::ZERO);
        let mut s = Sight { dt: 0.05, driving: true, well: true, ..Sight::default() };
        for level in 0..3 {
            assert_eq!(go(&mut run, s, 3.0), [Event::Call]);
            s.at = run.site + Vec2::new(3.0, 0.0);
            assert_eq!(go(&mut run, s, 2.0), [Event::Loaded]);
            s.at = Vec2::new(2.0, 1.0);
            assert_eq!(run.step(s), Some(Event::Done(135 + 32 * level)));
        }
        go(&mut run, s, 3.0);
        assert_eq!(go(&mut run, s, 200.0), [Event::Over("The patient waited too long.")]);
    }

    #[test]
    fn a_fire_is_out_after_water_and_burns_out_without() {
        let mut run = Run::new(Service::Fire, vec![Vec2::new(100.0, 0.0)], Vec2::ZERO);
        let mut s = Sight { dt: 0.05, driving: true, well: true, ..Sight::default() };
        assert_eq!(run.step(s), Some(Event::Call));
        s.at = Vec2::new(90.0, 0.0);
        let events = go(&mut run, s, 2.4);
        assert_eq!((events[0], events[1], events.last()), (Event::Ignite, Event::Spray, Some(&Event::Done(115))));

        let mut run = Run::new(Service::Fire, vec![Vec2::new(100.0, 0.0)], Vec2::ZERO);
        s.at = Vec2::ZERO;
        run.step(s);
        s.at = Vec2::new(80.0, 0.0);
        assert_eq!(go(&mut run, s, 30.0), [Event::Ignite, Event::Over("The car burned out.")]);
        s.driving = false;
        assert_eq!(run.step(s), None);
    }

    #[test]
    fn fires_pay_a_little_more_each_up_to_the_ninth_and_then_the_same() {
        let mut run = Run::new(Service::Fire, vec![Vec2::new(100.0, 0.0), Vec2::new(200.0, 0.0)], Vec2::ZERO);
        let mut s = Sight { dt: 0.05, driving: true, well: true, ..Sight::default() };
        let mut paid = Vec::new();
        for _ in 0..11 {
            assert_eq!(go(&mut run, s, 3.0), [Event::Call]);
            s.at = run.site - Vec2::new(10.0, 0.0);
            let Some(Event::Done(pay)) = go(&mut run, s, 2.4).pop() else { panic!("the fire still burns") };
            paid.push(pay);
        }
        assert_eq!(paid, [115, 123, 131, 139, 147, 155, 163, 171, 179, 179, 179]);
        assert_eq!(run.earned, paid.iter().sum::<i64>());
    }
}
