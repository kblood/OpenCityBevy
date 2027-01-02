//! Even motion out of uneven arrivals: no Bevy systems here, only the sums.

use crate::protocol::Place;
use bevy::prelude::*;
use std::{
    collections::VecDeque,
    f32::consts::{PI, TAU},
};

/// Draw at least this far behind the keeper's clock, in seconds, and never farther than [`MOST_BEHIND`].
pub const LEAST_BEHIND: f64 = 0.1;
pub const MOST_BEHIND: f64 = 0.4;
/// So long a late thing carries on with its last velocity.
pub const CARRY: f64 = 0.25;
/// So long it takes to slide away the error a late place shows.
pub const SLIDE: f32 = 0.2;
/// An error or a step longer than this is taken at once.
pub const JUMP: f32 = 8.0;
/// Places farther apart in time than this are not blended over all of it, if it stood at the first: it stood still until the
/// second. A moving thing's gap this long is a place that got lost, and is blended over, up to [`LOST`].
const PAUSE: f64 = 0.4;
const LOST: f64 = 1.5;
/// Slower than this it stands, in metres a second.
const STANDS: f32 = 0.5;
/// So many of the latest gaps say how often it is heard of.
const LATEST: usize = 8;
const KEPT: usize = 32;

/// Faster than this no vehicle goes, in metres a second.
const FASTEST: f32 = 100.0;

/// A speed that came from another machine, as far as a vehicle can have it.
pub fn possible(velocity: Vec3) -> Vec3 {
    if velocity.is_finite() { velocity.clamp_length_max(FASTEST) } else { Vec3::ZERO }
}

pub fn wrap(angle: f32) -> f32 {
    (angle + PI).rem_euclid(TAU) - PI
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pose {
    pub at: Vec3,
    pub yaw: f32,
    pub velocity: Vec3,
}

/// The last places of one thing, by its keeper's clock.
#[derive(Clone, Debug, Default)]
pub struct Track {
    places: VecDeque<Place>,
}

impl Track {
    /// Keeps a place if it is newer than all there are. A clock that went far back starts anew.
    pub fn push(&mut self, place: Place) {
        if let Some(last) = self.places.back() {
            if place.when <= last.when - 5.0 {
                self.places.clear();
            } else if place.when <= last.when {
                return;
            }
        }
        if self.places.len() == KEPT {
            self.places.pop_front();
        }
        self.places.push_back(place);
    }

    /// The time between two places while it moves, of late: the longer ones count, as what is drawn must wait for those.
    pub fn interval(&self) -> f64 {
        let mut gaps = [0.0; LATEST];
        let mut n = 0;
        for (b, a) in self.places.iter().rev().zip(self.places.iter().rev().skip(1)) {
            if n < LATEST && b.when - a.when < PAUSE {
                gaps[n] = b.when - a.when;
                n += 1;
            }
        }
        if n == 0 {
            return 0.05;
        }
        gaps[..n].sort_by(f64::total_cmp);
        gaps[n * 3 / 4].min(0.35)
    }

    /// How fast it was when last heard of.
    pub fn last_velocity(&self) -> Vec3 {
        self.places.back().map_or(Vec3::ZERO, |p| possible(p.velocity))
    }

    /// Where it was at `when` of the keeper's clock.
    pub fn at(&self, when: f64) -> Option<Pose> {
        let (first, last) = (self.places.front()?, self.places.back()?);
        if when >= last.when {
            let late = when - last.when;
            let at = last.at + last.velocity * late.min(CARRY) as f32;
            let velocity = if late > CARRY { Vec3::ZERO } else { last.velocity };
            return Some(Pose { at, yaw: last.yaw, velocity });
        }
        if when <= first.when {
            let early = (when - first.when).max(-CARRY) as f32;
            return Some(Pose { at: first.at + first.velocity * early, yaw: first.yaw, velocity: first.velocity });
        }
        let next = self.places.partition_point(|p| p.when <= when);
        let (mut a, b) = (self.places[next - 1], self.places[next]);
        if b.when - a.when > LOST || b.when - a.when > PAUSE && a.velocity.length() < STANDS {
            a.velocity = Vec3::ZERO;
            a.when = b.when - 0.1;
            if when <= a.when {
                return Some(Pose { at: a.at, yaw: a.yaw, velocity: Vec3::ZERO });
            }
        }
        let h = (b.when - a.when) as f32;
        let s = ((when - a.when) as f32 / h).clamp(0.0, 1.0);
        // The keeper put it somewhere else: no way between the two was ever gone.
        if a.at.distance(b.at) > JUMP + a.velocity.length().max(b.velocity.length()) * h {
            return Some(Pose { at: a.at, yaw: a.yaw, velocity: Vec3::ZERO });
        }
        let (s2, s3) = (s * s, s * s * s);
        let at = a.at * (2.0 * s3 - 3.0 * s2 + 1.0)
            + a.velocity * h * (s3 - 2.0 * s2 + s)
            + b.at * (-2.0 * s3 + 3.0 * s2)
            + b.velocity * h * (s3 - s2);
        Some(Pose { at, yaw: wrap(a.yaw + wrap(b.yaw - a.yaw) * s), velocity: a.velocity.lerp(b.velocity, s) })
    }
}

/// How one keeper's clock stands to ours, from when its places arrive.
#[derive(Clone, Debug, Default)]
pub struct Skew {
    /// (our clock at the arrival, that minus the keeper's clock in the place)
    seen: VecDeque<(f64, f64)>,
    /// Our clock minus the keeper's, the quickest way there included.
    pub offset: f64,
    /// How much later than the quickest nearly all of them come.
    pub spread: f64,
    stale: bool,
    /// The latest time stamp heard.
    latest: f64,
}

impl Skew {
    pub fn arrived(&mut self, now: f64, when: f64) {
        // A stamp older than one already heard is old news, a thing that has stood still and is sent again: it says nothing about how
        // the clocks stand, and after a quiet spell it would be all that does.
        if !self.seen.is_empty() && when < self.latest {
            return;
        }
        self.latest = when;
        let apart = now - when;
        if !self.seen.is_empty() && (apart - self.offset).abs() > 5.0 {
            self.seen.clear();
        }
        if self.seen.is_empty() {
            self.offset = apart;
        }
        if self.seen.len() == 512 {
            self.seen.pop_front();
        }
        self.seen.push_back((now, apart));
        self.stale = true;
    }

    /// Once a frame.
    pub fn settle(&mut self, now: f64) {
        while self.seen.len() > 1 && self.seen[0].0 < now - 4.0 {
            self.seen.pop_front();
            self.stale = true;
        }
        if !std::mem::take(&mut self.stale) || self.seen.is_empty() {
            return;
        }
        let mut all: Vec<f64> = self.seen.iter().map(|s| s.1).collect();
        all.sort_by(f64::total_cmp);
        self.offset = all[0];
        self.spread = all[(all.len() - 1) * 95 / 100] - all[0];
    }

    /// How far behind a thing is drawn whose places come every `interval` seconds.
    pub fn behind(&self, interval: f64) -> f64 {
        (interval + self.spread + 0.02).clamp(LEAST_BEHIND, MOST_BEHIND)
    }
}

/// The moment of the keeper's clock that is drawn. It follows its target by running a little faster or slower, so never backwards.
#[derive(Clone, Copy, Debug, Default)]
pub struct Play(pub Option<f64>);

impl Play {
    pub fn step(&mut self, target: f64, dt: f64) -> f64 {
        let next = match self.0 {
            Some(t) if (target - (t + dt)).abs() < 0.5 => t + dt * (1.0 + (2.0 * (target - (t + dt))).clamp(-0.1, 0.1)),
            _ => target,
        };
        self.0 = Some(next);
        next
    }
}

/// What a puppet is off its place by, sliding away.
#[derive(Clone, Copy, Debug, Default)]
pub struct Shift {
    pub at: Vec3,
    pub yaw: f32,
    left: f32,
}

impl Shift {
    pub fn add(&mut self, at: Vec3, yaw: f32) {
        // Not worth a new slide: the old one goes on.
        if at.length_squared() < 1e-8 && yaw.abs() < 1e-4 {
            return;
        }
        (self.at, self.yaw, self.left) = (self.at + at, wrap(self.yaw + yaw), SLIDE);
    }
    pub fn step(&mut self, dt: f32) {
        if self.left <= dt {
            *self = Self::default();
            return;
        }
        let keep = 1.0 - dt / self.left;
        (self.at, self.yaw, self.left) = (self.at * keep, self.yaw * keep, self.left - dt);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(when: f64, x: f32, speed: f32) -> Place {
        Place { at: Vec3::X * x, yaw: 0.0, velocity: Vec3::X * speed, when }
    }
    fn track(places: &[Place]) -> Track {
        let mut t = Track::default();
        places.iter().for_each(|p| t.push(*p));
        t
    }

    #[test]
    fn between_two_places_and_a_quarter_second_past_the_last() {
        let t = track(&[place(1.0, 0.0, 10.0), place(1.1, 1.0, 10.0)]);
        assert!(t.at(1.05).unwrap().at.distance(Vec3::X * 0.5) < 1e-4);
        assert!(t.at(1.2).unwrap().at.distance(Vec3::X * 2.0) < 1e-4);
        let stands = t.at(3.0).unwrap();
        assert!(stands.at.distance(Vec3::X * 3.5) < 1e-3 && stands.velocity == Vec3::ZERO);
    }

    #[test]
    fn old_places_are_left_out_and_a_long_stand_is_not_crept_through() {
        let t = track(&[place(1.0, 0.0, 0.0), place(11.0, 1.0, 10.0), place(7.0, 50.0, 0.0)]);
        assert_eq!(t.at(5.0).unwrap().at, Vec3::ZERO);
        assert!(t.at(10.99).unwrap().at.x > 0.5);
    }

    #[test]
    fn a_lost_place_of_a_moving_car_is_blended_over_and_not_dashed_through() {
        let t = track(&[place(1.0, 0.0, 14.0), place(1.6, 8.4, 14.0)]);
        for n in 0..36 {
            let when = 1.0 + f64::from(n) / 60.0;
            assert!((t.at(when).unwrap().at.x - 14.0 * (when - 1.0) as f32).abs() < 1e-3, "{when}");
        }
    }

    #[test]
    fn the_wait_follows_the_latest_rate() {
        let mut places: Vec<Place> = (0..20).map(|n| place(f64::from(n) * 0.05, 0.0, 10.0)).collect();
        places.extend((1..=8).map(|n| place(0.95 + f64::from(n) * 0.3, 0.0, 10.0)));
        assert!((track(&places).interval() - 0.3).abs() < 1e-6);
    }

    #[test]
    fn yaw_goes_the_short_way_round() {
        let mut a = place(1.0, 0.0, 0.0);
        let mut b = place(1.1, 0.0, 0.0);
        (a.yaw, b.yaw) = (3.0, -3.0);
        let mid = track(&[a, b]).at(1.05).unwrap().yaw;
        assert!(wrap(mid - PI).abs() < 1e-4, "{mid}");
    }

    #[test]
    fn the_slide_is_over_in_200_ms() {
        let mut s = Shift::default();
        s.add(Vec3::X, 0.0);
        let mut last = 1.0;
        for _ in 0..12 {
            s.step(1.0 / 60.0);
            assert!(s.at.x <= last && last - s.at.x < 0.1);
            last = s.at.x;
        }
        s.step(1.0 / 60.0);
        assert_eq!(s.at, Vec3::ZERO);
    }

    #[test]
    fn the_delay_follows_how_uneven_the_arrivals_are() {
        let skew = |jitter: f64| {
            let mut s = Skew::default();
            for n in 0..60 {
                let when = n as f64 * 0.05;
                s.arrived(1000.0 + when + 0.03 + jitter * f64::from(n % 5) / 4.0, when);
            }
            s.settle(1003.0);
            s
        };
        let even = skew(0.0);
        assert!((even.offset - 1000.03).abs() < 1e-6);
        assert!((even.behind(0.05) - 0.1).abs() < 1e-6);
        assert!((skew(0.08).behind(0.05) - 0.15).abs() < 1e-3);
    }

    #[test]
    fn a_thing_that_stood_and_is_sent_again_does_not_move_the_clock() {
        let mut s = Skew::default();
        s.arrived(100.0, 50.0);
        // A quiet spell, then only a car that was last moved long before.
        s.arrived(110.0, 52.0 - 6.0);
        s.settle(110.0);
        assert!((s.offset - 50.0).abs() < 1e-6, "{}", s.offset);
    }

    #[test]
    fn the_played_moment_never_goes_back() {
        let (mut play, mut last) = (Play::default(), 0.0);
        for n in 0..300 {
            // The target wobbles by 100 ms either way.
            let t = play.step(10.0 + f64::from(n) / 60.0 + if n % 40 < 20 { 0.1 } else { -0.1 }, 1.0 / 60.0);
            assert!(t > last);
            last = t;
        }
    }
}
