//! Street races: a grid, a countdown, four gates and two rivals who drive the same street.

use crate::{
    drive::Pose,
    map::{Map, forward, left},
};
use glam::Vec2;
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Course {
    pub id: String,
    pub name: String,
    /// The lane it runs along.
    pub lane: String,
    pub fee: i64,
    pub prize: i64,
    pub rivals: Vec<Rival>,
}
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rival {
    pub name: String,
    pub model: String,
    pub paint: String,
    pub seed: u32,
    /// Times the speed limit of the lane.
    pub pace: f32,
    /// Metres behind the line.
    pub behind: f32,
}

pub const GATES: [f32; 4] = [31.0, 76.0, 122.0, 164.0];
const LIMIT: f32 = 120.0;
const COUNT: f32 = 3.0;
const SIDE: f32 = 4.65;
const RIVAL_SIDE: f32 = 6.2;
/// So far past a gate without driving through it, it is missed.
const MISSED: f32 = 48.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sight {
    pub dt: f32,
    pub car: Pose,
    pub driving: bool,
    pub wrecked: bool,
    pub rivals: [Option<Vec2>; 2],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// The player stands on the grid and pays the fee.
    Lined,
    Count(u32),
    Go,
    Gate(usize),
    Finished(usize),
    Over(&'static str),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stage {
    ToGrid,
    Count(f32),
    Racing,
    Over,
}

pub struct Race {
    pub course: Course,
    pub stage: Stage,
    pub start: Vec2,
    pub way: Vec2,
    pub grid: Vec2,
    pub gate: usize,
    pub spent: f32,
    rival_gate: [usize; 2],
    finished: usize,
}

impl Race {
    /// `None` when the city has no such lane.
    pub fn new(course: Course, map: &Map) -> Option<Race> {
        let lane = &map.lanes[map.lane(&course.lane)?];
        let (start, way) = lane.point(4.0);
        Some(Race {
            course,
            stage: Stage::ToGrid,
            start,
            way,
            // Beside the rivals, on the other half of the closed street.
            grid: start + left(way) * 3.5,
            gate: 0,
            spent: 0.0,
            rival_gate: [0; 2],
            finished: 0,
        })
    }

    pub fn gate_at(&self, n: usize) -> Vec2 {
        self.start + self.way * GATES[n.min(GATES.len() - 1)] + left(self.way) * 1.7
    }
    /// The street that is closed for it.
    pub fn street(&self) -> (Vec2, Vec2) {
        (self.start - self.way * 12.0, self.start + self.way * (GATES[3] + 60.0))
    }
    /// Where a rival stands before the start.
    pub fn stand(&self, n: usize) -> Vec2 {
        self.start - self.way * self.course.rivals[n].behind
    }
    /// The line a rival drives: down the street and well past the last gate.
    pub fn line(&self, n: usize) -> Vec<Vec2> {
        vec![self.stand(n), self.start + self.way * 60.0, self.start + self.way * (GATES[3] + 60.0)]
    }

    pub fn place(&self, car: Vec2, rivals: [Option<Vec2>; 2]) -> usize {
        let along = |p: Vec2| (p - self.start).dot(self.way);
        1 + (0..2)
            .filter(|&n| {
                self.rival_gate[n] > self.gate || (self.rival_gate[n] == self.gate && rivals[n].is_some_and(|r| along(r) > along(car)))
            })
            .count()
    }

    pub fn text(&self) -> String {
        match self.stage {
            Stage::ToGrid => format!("{}: line up on the grid", self.course.name),
            Stage::Count(rest) => format!("{:.0}", rest.ceil().max(1.0)),
            _ => format!("Race through the gates to the end of {}", self.course.name),
        }
    }

    pub fn step(&mut self, s: Sight) -> Option<Event> {
        if self.stage == Stage::Over {
            return None;
        }
        if s.wrecked {
            return self.over("Your car is wrecked.");
        }
        if !s.driving && self.stage != Stage::ToGrid {
            return self.over("You left the car.");
        }
        let off = s.car.at - self.start;
        let from_grid = s.car.at - self.grid;
        let on_grid = s.driving
            && from_grid.dot(self.way).abs() < 3.3
            && from_grid.dot(left(self.way)).abs() < 1.6
            && s.car.speed.abs() < 0.6
            && forward(s.car.yaw).dot(self.way) >= 0.91;
        match self.stage {
            Stage::ToGrid if on_grid => {
                self.stage = Stage::Count(COUNT);
                return Some(Event::Lined);
            }
            Stage::ToGrid => {}
            Stage::Count(rest) => {
                if from_grid.dot(self.way) > 5.0 {
                    return self.over("False start.");
                }
                let next = rest - s.dt;
                if next <= 0.0 {
                    self.stage = Stage::Racing;
                    return Some(Event::Go);
                }
                self.stage = Stage::Count(next);
                if next.ceil() < rest.ceil() || rest == COUNT {
                    return Some(Event::Count(next.ceil() as u32));
                }
            }
            Stage::Racing => {
                self.spent += s.dt;
                for n in 0..2 {
                    if let (Some(r), Some(gate)) = (s.rivals[n], GATES.get(self.rival_gate[n])) {
                        let r = r - self.start;
                        if r.dot(self.way) >= *gate && r.dot(left(self.way)).abs() <= RIVAL_SIDE {
                            self.rival_gate[n] += 1;
                            self.finished += usize::from(self.rival_gate[n] == GATES.len());
                        }
                    }
                }
                // The gates stand across the whole street, whose middle is half a lane to the left of the lane's.
                let (along, side) = (off.dot(self.way), off.dot(left(self.way)) - 1.7);
                if along >= GATES[self.gate] {
                    if along > GATES[self.gate] + MISSED {
                        return self.over("You missed a gate.");
                    }
                    if side.abs() < SIDE {
                        self.gate += 1;
                        if self.gate == GATES.len() {
                            self.stage = Stage::Over;
                            return Some(Event::Finished(1 + self.finished));
                        }
                        return Some(Event::Gate(self.gate));
                    }
                }
                if self.spent > LIMIT {
                    return self.over("The race is over without you.");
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
}

#[cfg(test)]
mod tests {
    use super::*;

    fn race() -> Race {
        let rival = |behind| Rival { name: "R".into(), model: "mote_hatch".into(), paint: "#112233".into(), seed: 1, pace: 1.2, behind };
        let course =
            Course { id: "t".into(), name: "T".into(), lane: "n:out".into(), fee: 35, prize: 185, rivals: vec![rival(0.0), rival(5.5)] };
        Race::new(course, &crate::map::small()).unwrap()
    }

    fn drive(rival_speed: f32) -> (Vec<Event>, Race) {
        let mut race = race();
        let mut s = Sight { dt: 0.05, driving: true, ..Sight::default() };
        s.car.at = race.grid;
        let mut events = Vec::new();
        for _ in 0..800 {
            events.extend(race.step(s));
            if race.stage == Stage::Racing {
                s.car.speed = 14.0;
                s.car.at += race.way * 14.0 * s.dt;
                s.rivals = [0, 1].map(|n| Some(race.stand(n) + race.way * rival_speed * race.spent));
            }
        }
        (events, race)
    }

    #[test]
    fn the_first_through_the_last_gate_wins() {
        let (events, _) = drive(10.0);
        assert_eq!(events[..4], [Event::Lined, Event::Count(3), Event::Count(2), Event::Count(1)]);
        assert_eq!(events.last(), Some(&Event::Finished(1)));
        assert_eq!(drive(20.0).0.last(), Some(&Event::Finished(3)));
    }

    #[test]
    fn a_race_is_lost_by_a_false_start_or_a_missed_gate() {
        let mut race = race();
        let mut s = Sight { dt: 0.05, driving: true, ..Sight::default() };
        s.car.at = race.grid;
        assert_eq!(race.step(s), Some(Event::Lined));
        s.car.at += race.way * 6.0;
        assert_eq!(race.step(s), Some(Event::Over("False start.")));
        let mut race = self::race();
        race.stage = Stage::Racing;
        s.car.at = race.start + race.way * 60.0 + left(race.way) * 12.0;
        assert_eq!(race.step(s), None);
        s.car.at += race.way * 40.0;
        assert_eq!(race.step(s), Some(Event::Over("You missed a gate.")));
    }
}
