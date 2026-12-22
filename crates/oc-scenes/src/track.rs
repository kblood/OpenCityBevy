//! Ways through the city, measured in metres.

use glam::{Vec2, Vec3, Vec3Swizzles};

/// A line that is walked, driven or flown along.
#[derive(Clone, Debug, Default)]
pub struct Track {
    points: Vec<Vec3>,
    /// Metres from the start to each point.
    along: Vec<f32>,
}

/// A smooth line has a point about every so many metres.
const GRAIN: f32 = 0.5;

impl Track {
    pub fn straight(points: &[Vec3]) -> Track {
        let mut track = Track::default();
        for p in points {
            track.push(*p);
        }
        track
    }

    /// Through all the corners without an edge (Catmull and Rom, centripetal, so that it neither overshoots nor makes loops).
    pub fn smooth(corners: &[Vec3]) -> Track {
        if corners.len() < 3 {
            return Track::straight(corners);
        }
        let mut track = Track::default();
        let last = corners.len() - 1;
        track.push(corners[0]);
        for i in 0..last {
            let (b, c) = (corners[i], corners[i + 1]);
            let a = if i > 0 { corners[i - 1] } else { b * 2.0 - c };
            let d = if i + 1 < last { corners[i + 2] } else { c * 2.0 - b };
            let gap = |p: Vec3, q: Vec3| p.distance(q).sqrt().max(1e-3);
            let t1 = gap(a, b);
            let t2 = t1 + gap(b, c);
            let t3 = t2 + gap(c, d);
            let steps = (b.distance(c) / GRAIN).ceil().clamp(1.0, 400.0) as usize;
            for k in 1..=steps {
                let t = t1 + (t2 - t1) * k as f32 / steps as f32;
                let mix = |p: Vec3, q: Vec3, from: f32, to: f32| p + (q - p) * ((t - from) / (to - from));
                let (ab, bc, cd) = (mix(a, b, 0.0, t1), mix(b, c, t1, t2), mix(c, d, t2, t3));
                track.push(mix(mix(ab, bc, 0.0, t2), mix(bc, cd, t1, t3), t1, t2));
            }
        }
        track
    }

    fn push(&mut self, p: Vec3) {
        let far = self.points.last().map_or(0.0, |q| q.distance(p));
        self.along.push(self.along.last().unwrap_or(&0.0) + far);
        self.points.push(p);
    }

    pub fn length(&self) -> f32 {
        self.along.last().copied().unwrap_or(0.0)
    }

    /// The place so many metres from the start; before it and past the end it goes on straight.
    pub fn at(&self, s: f32) -> Vec3 {
        let n = self.points.len();
        if n < 2 {
            return self.points.first().copied().unwrap_or_default();
        }
        let i = self.along.partition_point(|a| *a < s).clamp(1, n - 1);
        let (from, to) = (self.along[i - 1], self.along[i]);
        let part = if to > from { (s - from) / (to - from) } else { 1.0 };
        self.points[i - 1] + (self.points[i] - self.points[i - 1]) * part
    }

    /// Which way it goes there, as seen by something `reach` metres long to both sides.
    pub fn way(&self, s: f32, reach: f32) -> Vec3 {
        (self.at(s + reach) - self.at(s - reach)).normalize_or_zero()
    }

    pub fn yaw(&self, s: f32, reach: f32) -> f32 {
        yaw(self.way(s, reach).xz())
    }
}

pub fn yaw(way: Vec2) -> f32 {
    if way == Vec2::ZERO { 0.0 } else { way.x.atan2(way.y) }
}

/// The short way from one angle to another.
pub fn turn(from: f32, to: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    (to - from + PI).rem_euclid(TAU) - PI
}

/// How somebody goes along a line: from standing or already on the move, and to a halt or not.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pace {
    pub speed: f32,
    pub starts: bool,
    pub stops: bool,
}

/// How hard a car pulls away and brakes in a picture, m/s².
const PULL: f32 = 2.2;
const BRAKE: f32 = 2.8;

impl Pace {
    /// Metres done and the speed, `t` seconds after setting off on a line of this length.
    pub fn after(&self, t: f32, length: f32) -> (f32, f32) {
        let mut v = self.speed.max(0.01);
        let (pull, brake) = (if self.starts { 0.5 / PULL } else { 0.0 }, if self.stops { 0.5 / BRAKE } else { 0.0 });
        // Not long enough to get so fast.
        if v * v * (pull + brake) > length {
            v = (length / (pull + brake)).sqrt();
        }
        if t <= 0.0 {
            return (0.0, 0.0);
        }
        let (starting, braking) = (v * pull * 2.0, v * v * brake);
        if t < starting {
            return (0.5 * PULL * t * t, PULL * t);
        }
        let s = v * v * pull + v * (t - starting);
        if s < length - braking {
            return (s, v);
        }
        if !self.stops {
            return (length, 0.0);
        }
        let since = (s - (length - braking)) / v;
        if since >= v / BRAKE {
            return (length, 0.0);
        }
        (length - braking + v * since - 0.5 * BRAKE * since * since, v - BRAKE * since)
    }

    /// When the end is reached.
    pub fn seconds(&self, length: f32) -> f32 {
        let mut t = length / self.speed.max(0.01);
        while self.after(t, length).0 < length - 1e-3 && t < 600.0 {
            t += 0.05;
        }
        t
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_smooth_line_passes_every_corner_and_has_no_edge() {
        let corners = [Vec3::ZERO, Vec3::new(20.0, 0.0, 0.0), Vec3::new(20.0, 4.0, 20.0), Vec3::new(50.0, 4.0, 25.0)];
        let track = Track::smooth(&corners);
        let steps = (track.length() / 0.1) as usize;
        for c in corners {
            let near = (0..=steps).map(|i| track.at(i as f32 * 0.1).distance(c)).fold(f32::MAX, f32::min);
            assert!(near < 0.1, "{c} is missed by {near}");
        }
        for i in 1..steps {
            let bend = track.way(i as f32 * 0.1, 0.5).angle_between(track.way(i as f32 * 0.1 + 0.1, 0.5));
            assert!(bend < 0.2, "an edge of {bend} at {i}");
        }
        assert!(track.at(-3.0).distance(Vec3::new(-3.0, 0.0, 0.0)) < 0.05, "straight on before the start");
    }

    #[test]
    fn a_car_pulls_away_and_brakes_without_a_jump() {
        for (length, speed) in [(80.0, 12.0), (9.0, 14.0)] {
            let pace = Pace { speed, starts: true, stops: true };
            let mut last = (0.0, 0.0);
            for i in 1..1200 {
                let now = pace.after(i as f32 * 0.02, length);
                assert!(now.0 >= last.0 - 1e-4 && now.0 <= length + 1e-3, "{length} m at step {i}: {now:?} after {last:?}");
                assert!((now.1 - last.1).abs() < 0.09, "speed jumps from {} to {}", last.1, now.1);
                assert!((now.0 - last.0) < 0.02 * speed + 0.01);
                last = now;
            }
            assert!((last.0 - length).abs() < 0.01 && last.1 == 0.0, "it stands at the end: {last:?}");
        }
        let walk = Pace { speed: 1.4, starts: false, stops: false };
        assert_eq!(walk.after(5.0, 100.0), (7.0, 1.4));
        assert!((walk.seconds(14.0) - 10.0).abs() < 0.11);
    }
}
