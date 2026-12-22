//! Driving along a line of points with the pedals that a player has.

use crate::{heading, turn, ways};
use glam::Vec2;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Feet {
    pub drive: f32,
    /// 1 is left.
    pub steer: f32,
    pub handbrake: bool,
}
/// How a car stands on the road.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pose {
    pub at: Vec2,
    pub yaw: f32,
    /// Along the car, negative backwards.
    pub speed: f32,
}

/// Full lock of our cars at walking pace, a little less than the smallest.
const LOCK: f32 = 0.6;
/// Sideways, m/s², that a bend is taken with.
const BEND: f32 = 3.6;
const BRAKE: f32 = 4.5;

#[derive(Clone, Debug, Default)]
pub struct Driver {
    pub line: Vec<Vec2>,
    /// Metres done.
    done: f32,
    length: f32,
    /// How long it has wanted to go and stood still.
    stuck: f32,
    /// Backing out of something, for this long.
    back: f32,
}
impl Driver {
    pub fn new(line: Vec<Vec2>) -> Driver {
        Driver { length: ways::length(&line), line, ..Driver::default() }
    }
    /// Metres still to go.
    pub fn left(&self) -> f32 {
        (self.length - self.done).max(0.0)
    }
    pub fn arrived(&self, pose: Pose) -> bool {
        self.line.len() < 2 || self.left() < 5.0 && pose.speed.abs() < 0.8
    }
    /// So long against something that another way would be better.
    pub fn is_stuck(&self) -> bool {
        self.stuck > 12.0
    }

    /// The pedals for this frame. `pace` is the wanted speed, `gap` the free metres before the bumper. With `stop` it halts at
    /// the end of the line.
    pub fn step(&mut self, pose: Pose, pace: f32, gap: f32, stop: bool, dt: f32) -> Feet {
        if self.line.len() < 2 {
            return halt(pose);
        }
        self.advance(pose.at);
        let look = 4.0 + pose.speed.abs() * 0.55;
        let mut want = pace.min(self.bend_speed(pose.speed)).min((2.0 * BRAKE * (gap - 2.5).max(0.0)).sqrt());
        if stop {
            want = want.min((2.0 * BRAKE * 0.7 * (self.left() - 2.4).max(0.0)).sqrt());
        }
        let aim = self.ahead(look);
        self.pedals(pose, aim, want, dt)
    }

    /// Looks for its place a little way ahead only, so that a line that crosses itself does no harm.
    fn advance(&mut self, at: Vec2) {
        let mut best = (at.distance_squared(self.ahead(0.0)), 0.0);
        for i in 1..=12 {
            let s = i as f32 * 1.5;
            let off = at.distance_squared(self.ahead(s));
            if off < best.0 {
                best = (off, s);
            }
        }
        self.done = (self.done + best.1).min(self.length);
    }

    /// The point `metres` farther on. Past the end it goes on in the last direction.
    fn ahead(&self, metres: f32) -> Vec2 {
        let s = self.done + metres;
        if s <= self.length {
            return ways::along(&self.line, s);
        }
        let n = self.line.len();
        self.line[n - 1] + (self.line[n - 1] - self.line[n - 2]).normalize_or_zero() * (s - self.length)
    }

    /// The speed now that still lets the car take the bends within sight.
    fn bend_speed(&self, speed: f32) -> f32 {
        let sight = 12.0 + speed * speed / (2.0 * BRAKE);
        let (mut best, mut metres) = (f32::INFINITY, 0.0);
        while metres < sight {
            let (a, b, c) = (self.ahead(metres), self.ahead(metres + 4.0), self.ahead(metres + 8.0));
            let (p, q) = (b - a, c - b);
            if p.length() > 0.5 && q.length() > 0.5 {
                let bend = p.angle_to(q).abs() / 4.0;
                let through = (BEND / bend.max(1e-4)).sqrt().max(3.2);
                best = best.min((through * through + 2.0 * BRAKE * 0.7 * metres).sqrt());
            }
            metres += 4.0;
        }
        best
    }

    fn pedals(&mut self, pose: Pose, aim: Vec2, want: f32, dt: f32) -> Feet {
        self.stuck = if want > 1.5 && pose.speed.abs() < 0.6 { self.stuck + dt } else { (self.stuck - dt * 0.5).max(0.0) };
        let to = aim - pose.at;
        let off = turn(pose.yaw, heading(to));
        if self.back > 0.0 {
            self.back -= dt;
            return Feet { drive: -0.7, steer: if off > 0.0 { -1.0 } else { 1.0 }, handbrake: false };
        }
        // Stood still although it wants to go: back out with the wheel the other way.
        if self.stuck > 2.5 && self.stuck % 5.0 < dt * 1.5 {
            self.back = 1.6;
        }
        // The arc through the aim, for a wheelbase of 2.6 m.
        let bend = 2.0 * off.sin() / to.length().max(2.0);
        let angle = if off.abs() > 1.4 { LOCK * off.signum() } else { (bend * 2.6).atan() };
        let lock = LOCK / (1.0 + (pose.speed.abs() / 15.0).powf(1.5));
        let want = if off.abs() > 1.0 { want.min(5.0) } else { want };
        let short = want - pose.speed;
        let drive = if want < 0.2 {
            if pose.speed > 0.2 { -0.8 } else { 0.0 }
        } else if short > 0.0 {
            (short * 0.5).clamp(0.12, 1.0)
        } else if short > -1.0 {
            0.0
        } else {
            (short * 0.3).max(-1.0)
        };
        Feet { drive, steer: (angle / lock).clamp(-1.0, 1.0), handbrake: want < 0.2 && pose.speed.abs() < 0.3 }
    }
}

/// To a stop, and stays there.
pub fn halt(pose: Pose) -> Feet {
    Feet { drive: if pose.speed > 0.5 { -1.0 } else { 0.0 }, steer: 0.0, handbrake: true }
}

/// Somebody pushes from behind: walking pace, wheels straight.
pub fn pushed(pose: Pose) -> Feet {
    Feet { drive: ((1.5 - pose.speed) * 0.4).clamp(0.0, 0.35), steer: 0.0, handbrake: false }
}
