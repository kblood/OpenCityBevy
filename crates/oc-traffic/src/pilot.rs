//! Drives a car that was knocked out of its lane back to it, with pedals: forwards, and in reverse where it must turn.

use crate::graph::{Graph, right_of};
use glam::Vec2;

const PACE: f32 = 3.0;
const REVERSE: f32 = 1.8;
/// The lock of the wheels, in radians, and how far a turned wheel is looked along, in bits of so much.
const MOST: f32 = 0.5;
const REACH: f32 = 3.0;
const BIT: f32 = 0.15;
/// With less room than this it goes the other way, if there is twice as much, once it has stood so long.
const LITTLE: f32 = 0.15;
const PATIENCE: f32 = 0.4;
/// It keeps so clear of everything, and less where it stands nearer to something already, or in it.
const CLEAR: [f32; 3] = [0.1, 0.02, -0.15];
/// So far beside its lane a car that stands along it turns the wheels right over to get out of a row.
const BESIDE: f32 = 1.0;

/// Could the car stand with its middle there, looking that way, with so much room round it?
pub type Free<'a> = &'a dyn Fn(Vec2, Vec2, f32) -> bool;

#[derive(Clone, Copy, Debug, Default)]
pub struct Pilot {
    /// Seconds on the way.
    pub time: f32,
    /// So much faster than usual, in m/s.
    pub haste: f32,
    /// How far it could go the way it wants to go now, and whether that is backwards: for the log.
    pub room: f32,
    /// Seconds left in reverse.
    reverse: f32,
    /// It only backs to get out of a row.
    squeezed: bool,
    /// So long it does not back only to turn: it has just met something behind it.
    onward: f32,
    blocked: f32,
}
impl std::fmt::Display for Pilot {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let way = if self.reverse > 0.0 { "behind" } else { "ahead" };
        write!(f, "{:.1} m free {way}, for {:.0} s, blocked for {:.1} s", self.room, self.time, self.blocked)
    }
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
impl Pose {
    /// How far the car gets with the wheels turned like that, forward (1) or back (-1).
    fn room(&self, steer: f32, way: f32, free: Free) -> f32 {
        let clear = CLEAR.into_iter().find(|c| free(self.at, self.forward, *c)).unwrap_or(CLEAR[2]);
        // It turns round its rear axle.
        let bend = -(steer * MOST).tan() / self.wheelbase * way * BIT;
        let (mut rear, mut forward) = (self.at - self.forward * self.wheelbase / 2.0, self.forward);
        let bits = (REACH / BIT).round() as usize;
        for bit in 0..bits {
            rear += (forward + right_of(forward) * bend / 2.0).normalize_or(forward) * way * BIT;
            forward = (forward + right_of(forward) * bend).normalize_or(forward);
            if !free(rear + forward * self.wheelbase / 2.0, forward, clear) {
                return bit as f32 * BIT;
            }
        }
        REACH
    }
}

impl Pilot {
    /// Somebody who must get away.
    pub fn hasty() -> Pilot {
        Pilot { haste: 2.5, ..Pilot::default() }
    }

    /// Something stands right before it, as in a queue: it cannot roll on by itself.
    pub fn waits(&self) -> bool {
        self.reverse <= 0.0 && self.room < LITTLE
    }

    pub fn step(&mut self, graph: &Graph, car: Pose, dt: f32, free: Free) -> Controls {
        self.time += dt;
        self.reverse -= dt;
        self.onward -= dt;
        let Some(aim) = aim(graph, car) else { return Controls { handbrake: true, ..Controls::default() } };
        let to = aim.at - car.at;
        // Positive to the left.
        let side = -to.dot(right_of(car.forward));
        let angle = side.atan2(to.dot(car.forward));
        let row = aim.side.abs() > BESIDE && aim.way.dot(car.forward) > 0.62;
        let mut steer = ((2.0 * car.wheelbase * angle.sin() / to.length().max(2.0)).atan() / MOST).clamp(-1.0, 1.0);
        let mut ahead = car.room(steer, 1.0, free);
        if row && ahead < REACH {
            let over = car.room(aim.side.signum(), 1.0, free);
            if over > ahead - 0.3 {
                (steer, ahead) = (aim.side.signum(), over);
            }
        }
        if self.squeezed && ahead >= REACH {
            self.reverse = 0.0;
        }
        if self.reverse <= 0.0 && self.onward <= 0.0 && angle.abs() > 1.7 {
            (self.reverse, self.squeezed) = (1.6, false);
        }
        let back = self.reverse > 0.0;
        // Backwards the nose swings to the other side.
        let swing = if row { -aim.side.signum() } else { -angle.signum() };
        (steer, self.room) = if back { (swing, car.room(swing, -1.0, free)) } else { (steer, ahead) };
        if self.room < LITTLE {
            // Wait for a moment, with the wheels turned already, then try the other way.
            self.blocked += dt;
            let stands = car.speed.abs() < 0.3;
            if back && stands {
                (self.reverse, self.onward, self.blocked) = (0.0, 1.2, 0.0);
            } else if !back && stands && self.blocked > PATIENCE && car.room(swing, -1.0, free) >= 2.0 * LITTLE {
                (self.reverse, self.squeezed, self.blocked) = (2.5, true, 0.0);
            }
            return Controls { drive: 0.0, steer, handbrake: true };
        }
        self.blocked = 0.0;
        // It can stop before whatever is in the way.
        let tight = if self.room < REACH { (6.0 * (self.room - 0.1)).max(0.1).sqrt() } else { f32::INFINITY };
        let speed = if back { -car.speed } else { car.speed };
        if speed > tight + 0.5 {
            return Controls { drive: 0.0, steer, handbrake: true };
        }
        if back {
            let drive = if speed < REVERSE.min(tight) { -0.45 } else { 0.0 };
            return Controls { drive, steer, handbrake: false };
        }
        let pace = PACE + self.haste;
        let drive = if speed > pace + 1.0 {
            -0.4
        } else if speed > pace.min(tight) {
            0.0
        } else {
            0.4 + self.haste * 0.1
        };
        Controls { drive, steer, handbrake: false }
    }
}

struct Aim {
    at: Vec2,
    /// Where the lane goes beside the car, and how far the car is to the right of it.
    way: Vec2,
    side: f32,
}
/// A place on the best lane to come back to, a little ahead of the car: near, and running its way.
fn aim(graph: &Graph, car: Pose) -> Option<Aim> {
    let mut best: Option<(f32, Aim)> = None;
    for e in graph.edges.iter().filter(|e| e.lane && !e.way) {
        let (s, side) = e.path.project(car.at);
        let left = e.length() - s;
        if side.abs() > 40.0 || left < car.half_length + 8.0 {
            continue;
        }
        let way = e.path.sample(s).1;
        let turn = way.dot(car.forward).clamp(-1.0, 1.0).acos();
        let cost = side.abs() + turn * 6.0;
        if best.as_ref().is_none_or(|b| cost < b.0) {
            best = Some((cost, Aim { at: e.path.sample(s + 5.0 + side.abs().min(4.0)).0, way, side }));
        }
    }
    best.map(|b| b.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{fleet::MODELS, street::Street, test_town};

    #[test]
    fn a_car_knocked_across_the_road_gets_back_into_a_lane() {
        for (turn, side) in [(0.5f32, 1.0), (1.6, -2.0), (-1.2, 3.0), (3.0, 0.0)] {
            let mut street = Street::new(test_town::grid(), &[], 1);
            let lane = street.graph.edges.iter().find(|e| e.id == "lane:0,1>0,2:0").unwrap();
            let (p, way) = lane.path.sample(40.0);
            let mut at = p + right_of(way) * side;
            let mut yaw = way.x.atan2(way.y) + turn;
            let (mut speed, mut pilot) = (0.0f32, Pilot::default());
            let m = &MODELS[0];
            let back = (0..600).any(|_| {
                let forward = Vec2::new(yaw.sin(), yaw.cos());
                let pose = Pose { at, forward, speed, half_length: m.half.1, wheelbase: m.wheelbase };
                let c = pilot.step(&street.graph, pose, 0.05, &|_, _, _| true);
                speed = if c.handbrake { 0.0 } else { (speed + c.drive * 4.0 * 0.05).clamp(-3.0, 5.0) };
                // Steering to the left adds to the yaw.
                yaw += speed * (c.steer * 0.5).tan() / m.wheelbase * 0.05;
                at += Vec2::new(yaw.sin(), yaw.cos()) * speed * 0.05;
                speed > 0.5 && street.put(0, at, Vec2::new(yaw.sin(), yaw.cos()), speed).is_some()
            });
            assert!(back, "turned by {turn}: at {at} after {:.0} s", pilot.time);
        }
    }

    /// Seconds until a car with so much room before and behind it in a row at the kerb is in the lane beside it.
    fn leaves_row(model: usize, before: f32, behind: f32) -> Option<f32> {
        const DT: f32 = 0.05;
        let m = &MODELS[model];
        let mut street = Street::new(test_town::grid(), &[], 1);
        let lane = street.graph.edges.iter().find(|e| e.id == "lane:0,1>0,2:0").unwrap();
        let (on, way) = lane.path.sample(40.0);
        let start = on + right_of(way) * 3.0;
        let (half, theirs) = (Vec2::new(m.half.0, m.half.1), Vec2::new(1.0, 2.5));
        let plan = |at: Vec2, forward: Vec2, half: Vec2| (at, right_of(forward), forward, half);
        let row = [half.y + before + theirs.y, -(half.y + behind + theirs.y)].map(|along| plan(start + way * along, way, theirs));
        let free = |at: Vec2, forward: Vec2, clear: f32| {
            row.iter().all(|other| oc_city::collide::rects(plan(at, forward, half + clear), *other).is_none())
        };
        let (mut at, mut yaw) = (start, way.x.atan2(way.y));
        let (mut speed, mut wheels, mut pilot) = (0.0f32, 0.0f32, Pilot::hasty());
        while pilot.time < 15.0 {
            let forward = Vec2::new(yaw.sin(), yaw.cos());
            let c = pilot.step(&street.graph, Pose { at, forward, speed, half_length: half.y, wheelbase: m.wheelbase }, DT, &free);
            // The wheels need a moment to turn.
            wheels += (c.steer * 0.5 - wheels).clamp(-2.6 * DT, 2.6 * DT);
            speed = if c.handbrake { speed - speed.clamp(-4.0 * DT, 4.0 * DT) } else { speed + c.drive * 5.0 * DT };
            let turned = yaw + speed * wheels.tan() / m.wheelbase * DT;
            let next = Vec2::new(turned.sin(), turned.cos());
            let there = at + (next - forward) * m.wheelbase / 2.0 + forward * speed * DT;
            // Metal stops it.
            if free(there, next, 0.0) {
                (at, yaw) = (there, turned);
            } else {
                speed = 0.0;
            }
            if speed > 0.5 && street.put(model, at, Vec2::new(yaw.sin(), yaw.cos()), speed).is_some() {
                return Some(pilot.time);
            }
        }
        None
    }

    #[test]
    fn a_car_gets_out_of_a_row_at_the_kerb() {
        // The places in the city are 5.9 m long, and the cars 4 to 5.6 m.
        for (before, behind) in [(1.8, 1.8), (0.8, 0.8), (0.3, 1.2), (1.2, 0.3), (6.0, 0.3)] {
            let seconds = leaves_row(0, before, behind);
            assert!(seconds.is_some_and(|s| s < 12.0), "with {before} m before and {behind} m behind: {seconds:?}");
        }
        assert_eq!(leaves_row(0, 0.1, 0.1), None, "but not without any room");
    }
}
