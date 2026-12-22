//! The tactical team from four stars: one car like any other of the hunt, whose crew walks in line, lines up beside a way in before
//! it goes through, and uses smoke.

use crate::{ahead, right, yaw_of};
use glam::{Vec2, Vec3};
use std::collections::VecDeque;

pub const FROM_STARS: u8 = 4;
/// From one to the next in the line.
const SPACING: f32 = 1.4;
const TRAIL: usize = 16;
/// Smoke for one team, between two of them, and from the shout to the cloud.
pub const SMOKES: u8 = 2;
const SMOKE_AGAIN: f64 = 18.0;
pub const FUSE: f64 = 1.3;
pub const LASTS: f64 = 13.0;
pub const SIZE: f32 = 4.2;
/// Seconds between two puffs of a cloud, and how many of them it begins with.
pub const PUFFS: f64 = 0.06;
pub const AT_ONCE: u32 = 24;
/// Only against somebody armed, and at such a distance.
const RANGE: std::ops::RangeInclusive<f32> = 13.0..=34.0;

/// The way the first one went, for the others to follow.
#[derive(Clone, Debug, Default)]
pub struct File(VecDeque<Vec2>);
impl File {
    pub fn leads(&mut self, at: Vec2) {
        match self.0.back() {
            Some(last) if last.distance(at) < 0.5 => return,
            Some(last) if last.distance(at) > 5.0 => self.0.clear(),
            _ => {}
        }
        if self.0.len() == TRAIL {
            self.0.pop_front();
        }
        self.0.push_back(at);
    }
    /// The place of the `k`th behind the first one, who is at `at`.
    pub fn place(&self, at: Vec2, k: usize) -> Vec2 {
        let mut left = SPACING * k as f32;
        let mut from = at;
        for q in self.0.iter().rev() {
            let step = from.distance(*q);
            if step >= left && step > 0.0 {
                return from.lerp(*q, left / step);
            }
            left -= step;
            from = *q;
        }
        from
    }
}

/// The place of the `k`th beside a way in: along the wall, out of sight from inside. They line up on the side they come from.
pub fn stack(door: Vec2, middle: Vec2, from: Vec2, k: usize) -> Vec2 {
    let yaw = yaw_of(middle - door);
    let r = right(yaw);
    let side = if (from - door).dot(r) < 0.0 { -1.0 } else { 1.0 };
    door + r * side * (2.6 + k as f32 * 1.1) - ahead(yaw) * 1.2
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum Drill {
    /// As any other crew, but in line.
    #[default]
    Line,
    /// Beside the way in number `door`, since then.
    Stack { door: usize, since: f64 },
    /// Smoke is in; they go through when it stands.
    Ready { door: usize, at: f64 },
    /// Through the way in, one after the other.
    Enter { door: usize, since: f64 },
    /// Inside.
    Inside,
}
/// They wait for each other at most this long, and are through after this.
const WAITS: f64 = 12.0;
const THROUGH: f64 = 9.0;

impl Drill {
    /// One step. `door` is the nearest way into the place where the suspect was last known to be, `None` when that is no such place;
    /// `there` says that all who are left stand at their places; `through` that the first one is in.
    pub fn step(self, door: Option<usize>, there: bool, through: bool, now: f64) -> Drill {
        let Some(nearest) = door else { return Drill::Line };
        match self {
            Drill::Line => Drill::Stack { door: nearest, since: now },
            Drill::Stack { door, since } if there || now - since > WAITS => Drill::Ready { door, at: now },
            Drill::Ready { door, at } if now - at > FUSE + 0.5 => Drill::Enter { door, since: now },
            Drill::Enter { since, .. } if through || now - since > THROUGH => Drill::Inside,
            same => same,
        }
    }
}

/// Where the puff with this number comes out of a cloud of this size: evenly over the ground, and up to above a head.
pub fn puff(n: u32, size: f32) -> Vec3 {
    let off = ahead(n as f32 * 2.4) * size * 0.8 * ((n * 11 % 30) as f32 / 30.0).sqrt();
    Vec3::new(off.x, 0.3 + (n * 3 % 10) as f32 / 10.0 * size * 0.35, off.y)
}

/// Whether the team throws smoke before it crosses open ground.
pub fn smokes(left: u8, last: Option<f64>, now: f64, distance: f32, armed: bool, sees: bool) -> bool {
    left > 0 && armed && sees && RANGE.contains(&distance) && last.is_none_or(|t| now - t > SMOKE_AGAIN)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_walk_in_the_steps_of_the_first_one() {
        let mut file = File::default();
        (0..=10).for_each(|i| file.leads(Vec2::new(i as f32, 0.0)));
        (1..=2).for_each(|i| file.leads(Vec2::new(10.0, i as f32)));
        let at = Vec2::new(10.0, 2.0);
        assert!(file.place(at, 1).distance(Vec2::new(10.0, 0.6)) < 1e-4);
        assert!(file.place(at, 2).distance(Vec2::new(9.2, 0.0)) < 1e-4, "round the corner behind the others");
        assert_eq!(File::default().place(at, 2), at);
    }

    #[test]
    fn nobody_stands_in_the_way_in_before_all_are_there() {
        let (door, middle) = (Vec2::ZERO, Vec2::new(0.0, 12.0));
        for from in [Vec2::new(-9.0, -9.0), Vec2::new(9.0, -9.0)] {
            let places = [0, 1, 2].map(|k| stack(door, middle, from, k));
            assert!(places.iter().all(|q| q.y < -1.0 && q.x.abs() > 2.0 && q.x.signum() == from.x.signum()), "{places:?}");
            assert!(places[0].distance(places[1]) > 1.0 && places[1].distance(places[2]) > 1.0);
        }
        let stack = Drill::Line.step(Some(1), false, false, 10.0);
        assert_eq!(stack, Drill::Stack { door: 1, since: 10.0 });
        assert_eq!(stack.step(Some(0), false, false, 15.0), stack, "they stay at the door they chose, and wait");
        let ready = stack.step(Some(0), true, false, 16.0);
        assert_eq!(ready, Drill::Ready { door: 1, at: 16.0 });
        assert_eq!(ready.step(Some(1), true, false, 17.0), ready, "until the smoke stands");
        let enter = ready.step(Some(1), true, false, 18.0);
        assert_eq!(enter, Drill::Enter { door: 1, since: 18.0 });
        assert_eq!(enter.step(Some(1), true, true, 19.0), Drill::Inside);
        assert_eq!(Drill::Inside.step(None, false, false, 20.0), Drill::Line, "the suspect was seen elsewhere");
        assert!(matches!(stack.step(Some(1), false, false, 23.0), Drill::Ready { .. }), "not for ever");
    }

    #[test]
    fn no_line_through_the_smoke_misses_all_its_puffs() {
        // Two seconds of it are always in the air. A puff is a good metre wide when it is grown, and has risen a little by then.
        for first in [0, 17, 100, 133] {
            let puffs: Vec<Vec3> = (first..first + 30).map(|n| puff(n, SIZE) + Vec3::Y * 0.4).collect();
            for i in 0..300 {
                let (way, high) = (ahead((i / 25) as f32 * 0.262), if i % 2 == 0 { 1.2 } else { 1.6 });
                let off = ((i % 25) as f32 - 12.0) / 12.0 * SIZE * 0.7;
                let near = puffs.iter().map(|p| (Vec2::new(p.x, p.z).dot(way) - off).hypot(p.y - high)).fold(f32::INFINITY, f32::min);
                assert!(near < 1.2, "{near} beside a line {off} from the middle");
            }
        }
    }

    #[test]
    fn smoke_is_only_for_somebody_armed_across_open_ground() {
        assert!(smokes(2, None, 0.0, 20.0, true, true));
        assert!(
            !smokes(2, None, 0.0, 20.0, false, true) && !smokes(2, None, 0.0, 8.0, true, true) && !smokes(0, None, 0.0, 20.0, true, true)
        );
        assert!(!smokes(1, Some(0.0), 10.0, 20.0, true, true) && smokes(1, Some(0.0), 19.0, 20.0, true, true));
    }
}
