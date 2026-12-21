//! Drives a car that was knocked out of its lane back to it, with pedals: forwards, and in reverse where it must turn.

use crate::graph::{Graph, right_of};
use glam::Vec2;

const PACE: f32 = 3.0;
const REVERSE: f32 = 1.8;

#[derive(Clone, Copy, Debug, Default)]
pub struct Pilot {
    /// Seconds on the way.
    pub time: f32,
    /// Seconds left in reverse.
    reverse: f32,
    blocked: f32,
}
/// Like the contract's `Pedals`: `steer` 1 is left, `drive` below 0 brakes and then reverses.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Controls {
    pub drive: f32,
    pub steer: f32,
    pub handbrake: bool,
}
#[derive(Clone, Copy, Debug)]
pub struct Pose {
    pub at: Vec2,
    pub forward: Vec2,
    /// Along `forward`.
    pub speed: f32,
    pub half_length: f32,
    pub wheelbase: f32,
}

impl Pilot {
    /// `free(p)`: could the car stand with its middle at `p`, turned as it is now?
    pub fn step(&mut self, graph: &Graph, car: Pose, dt: f32, free: &dyn Fn(Vec2) -> bool) -> Controls {
        self.time += dt;
        let stop = Controls { handbrake: true, ..Controls::default() };
        let Some(aim) = aim(graph, car) else { return stop };
        let to = aim - car.at;
        // Positive to the left.
        let side = -to.dot(right_of(car.forward));
        let angle = side.atan2(to.dot(car.forward));
        let most = 0.5;
        self.reverse -= dt;
        if self.reverse <= 0.0 && (angle.abs() > 1.7 || self.blocked > 1.2) {
            self.reverse = 1.6;
            self.blocked = 0.0;
        }
        let back = self.reverse > 0.0;
        let way = if back { -car.forward } else { car.forward };
        if ![0.8, 1.8].iter().all(|&d| free(car.at + way * d)) {
            // Wait for a moment, then try the other way.
            self.blocked += dt;
            if back {
                self.reverse = 0.0;
            }
            return stop;
        }
        if back {
            let drive = if car.speed > -REVERSE { -0.45 } else { 0.0 };
            return Controls { drive, steer: -angle.signum(), handbrake: false };
        }
        self.blocked = 0.0;
        let steer = (2.0 * car.wheelbase * angle.sin() / to.length().max(2.0)).atan() / most;
        let drive = if car.speed > PACE + 1.0 {
            -0.4
        } else if car.speed > PACE {
            0.0
        } else {
            0.4
        };
        Controls { drive, steer: steer.clamp(-1.0, 1.0), handbrake: false }
    }
}

/// A place on the best lane to come back to, a little ahead of the car: near, and running its way.
fn aim(graph: &Graph, car: Pose) -> Option<Vec2> {
    let mut best: Option<(f32, Vec2)> = None;
    for e in graph.edges.iter().filter(|e| e.lane && !e.way) {
        let (s, side) = e.path.project(car.at);
        let left = e.length() - s;
        if side.abs() > 40.0 || left < car.half_length + 8.0 {
            continue;
        }
        let way = e.path.sample(s).1;
        let turn = way.dot(car.forward).clamp(-1.0, 1.0).acos();
        let cost = side.abs() + turn * 6.0;
        if best.is_none_or(|b| cost < b.0) {
            best = Some((cost, e.path.sample(s + 5.0 + side.abs().min(4.0)).0));
        }
    }
    best.map(|b| b.1)
}
