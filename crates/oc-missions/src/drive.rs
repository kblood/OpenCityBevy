//! Driving for story cars, race rivals, cabs and the fire truck: follow a line of points with the pedals a player has.

use crate::map::{forward, heading, left, turn};
use glam::Vec2;

/// What a driver does with the pedals. `steer` 1 is left.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Feet {
    pub drive: f32,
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

#[derive(Clone, Debug, Default)]
pub struct Driver {
    pub line: Vec<Vec2>,
    /// The segment of `line` the car is on.
    part: usize,
    /// How long it has wanted to go and stood still.
    stuck: f32,
    /// Backing out of something, for this long.
    back: f32,
}

/// Full lock of our cars at walking pace, a little less than the smallest.
const LOCK: f32 = 0.6;
/// Sideways acceleration a calm driver takes a bend with, m/s².
const BEND: f32 = 3.4;
const BRAKE: f32 = 4.5;
pub const ARRIVED: f32 = 4.0;

/// How a boat is steered straight for a place over open water. `turning` is how fast it turns now, radians a second.
pub fn sail(pose: Pose, turning: f32, to: Vec2, pace: f32) -> Feet {
    let off = turn(pose.yaw, heading(to - pose.at));
    let steer = (off * 1.6 - turning * 0.8).clamp(-1.0, 1.0);
    Feet { drive: pace * (1.0 - 0.45 * off.abs().min(1.0)), steer, handbrake: false }
}

impl Driver {
    pub fn new(line: Vec<Vec2>) -> Driver {
        Driver { line, ..Driver::default() }
    }

    /// Metres of line in front of the car.
    pub fn left(&self, at: Vec2) -> f32 {
        match self.line.get(self.part + 1..) {
            Some(rest) if !rest.is_empty() => crate::map::length(rest) + at.distance(rest[0]),
            _ => 0.0,
        }
    }
    pub fn end(&self) -> Option<Vec2> {
        self.line.last().copied()
    }
    pub fn arrived(&self, pose: Pose) -> bool {
        self.end().is_none_or(|e| e.distance(pose.at) < ARRIVED + 1.0) && pose.speed.abs() < 0.5
    }
    /// Long enough against something that the caller should think of another way.
    pub fn is_stuck(&self) -> bool {
        self.stuck > 15.0
    }

    /// The pedals for this frame. `pace` is the wanted speed; `gap` the free metres in front of the bumper. With `stop` the car
    /// halts at the end of its line, without it runs over the end at full pace.
    pub fn step(&mut self, pose: Pose, pace: f32, gap: f32, stop: bool, dt: f32) -> Feet {
        if self.line.len() < 2 {
            return Feet { drive: if pose.speed > 0.3 { -1.0 } else { 0.0 }, steer: 0.0, handbrake: true };
        }
        self.advance(pose.at);
        let look = 4.0 + pose.speed.abs() * 0.55;
        let aim = self.ahead(pose.at, look);
        let bend = self.bend_speed(pose.at, pose.speed);
        let mut want = pace.min(bend).min((2.0 * BRAKE * (gap - 2.5).max(0.0)).sqrt());
        if stop {
            let rest = self.left(pose.at);
            want = want.min((2.0 * BRAKE * 0.7 * (rest - ARRIVED * 0.6).max(0.0)).sqrt());
        }
        self.pedals(pose, aim, want, dt)
    }

    /// Straight at a point, for the last metres of a hunt.
    pub fn at(&mut self, pose: Pose, aim: Vec2, pace: f32, dt: f32) -> Feet {
        self.pedals(pose, aim, pace, dt)
    }

    fn pedals(&mut self, pose: Pose, aim: Vec2, want: f32, dt: f32) -> Feet {
        // Stood still although it wants to go: back out with the wheel the other way.
        self.stuck = if want > 1.5 && pose.speed.abs() < 0.6 { self.stuck + dt } else { (self.stuck - dt * 0.5).max(0.0) };
        let to = aim - pose.at;
        let off = turn(pose.yaw, crate::map::heading(to));
        if self.back > 0.0 {
            self.back -= dt;
            return Feet { drive: -0.7, steer: if off > 0.0 { -1.0 } else { 1.0 }, handbrake: false };
        }
        if self.stuck > 2.5 && self.stuck % 5.0 < dt * 1.5 {
            self.back = 1.6;
        }
        // The arc through the aim, for a wheelbase of 2.6 m.
        let bend = 2.0 * off.sin() / to.length().max(2.0);
        let angle = if off.abs() > 1.4 { LOCK * off.signum() } else { (bend * 2.6).atan() };
        let lock = LOCK / (1.0 + (pose.speed.abs() / 15.0).powf(1.5));
        let steer = (angle / lock).clamp(-1.0, 1.0);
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
        Feet { drive, steer, handbrake: want < 0.2 && pose.speed.abs() < 0.3 }
    }

    /// Moves on along the line, never back.
    fn advance(&mut self, at: Vec2) {
        while self.part + 2 < self.line.len() {
            let (a, b, c) = (self.line[self.part], self.line[self.part + 1], self.line[self.part + 2]);
            let along = (at - a).dot((b - a).normalize_or_zero());
            if along >= a.distance(b) - 0.5 || near(at, b, c) < near(at, a, b) - 0.5 {
                self.part += 1;
            } else {
                break;
            }
        }
    }

    /// The point `metres` farther along the line than the car.
    fn ahead(&self, at: Vec2, metres: f32) -> Vec2 {
        let (a, b) = (self.line[self.part], self.line[self.part + 1]);
        let way = (b - a).normalize_or_zero();
        let mut rest = metres;
        let mut from = a + way * (at - a).dot(way).clamp(0.0, a.distance(b));
        for &next in &self.line[self.part + 1..] {
            let length = from.distance(next);
            if rest <= length {
                return from + (next - from) * (rest / length.max(1e-3));
            }
            rest -= length;
            from = next;
        }
        // Past the end: keep the last direction.
        let n = self.line.len();
        from + (self.line[n - 1] - self.line[n - 2]).normalize_or_zero() * rest
    }

    /// The speed now that still lets the car take the bends within sight.
    fn bend_speed(&self, at: Vec2, speed: f32) -> f32 {
        let sight = 12.0 + speed * speed / (2.0 * BRAKE);
        let mut best = f32::INFINITY;
        let mut metres = 0.0;
        while metres < sight {
            let (a, b, c) = (self.ahead(at, metres), self.ahead(at, metres + 4.0), self.ahead(at, metres + 8.0));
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
}

/// Distance from a point to a segment.
pub fn near(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let part = b - a;
    let along = ((p - a).dot(part) / part.length_squared().max(1e-6)).clamp(0.0, 1.0);
    p.distance(a + part * along)
}

/// A rival car that hunts the player: by road from afar, straight at them close by.
#[derive(Clone, Debug, Default)]
pub struct Hunt {
    /// Until the way is planned again.
    pub think: f32,
    pub close: bool,
}
pub const HUNT_REPLAN: f32 = 1.2;
pub const HUNT_PACE: f32 = 1.35;
pub const HUNT_GONE: f32 = 260.0;

impl Hunt {
    /// Whether it drives straight at the player now. Changes over at 40 m and back at 90 m.
    pub fn is_close(&mut self, off: f32) -> bool {
        self.close = if self.close { off < 90.0 } else { off < 40.0 };
        self.close
    }

    /// Where it aims and how fast: ahead of a player who drives, at them when they are near or slow.
    pub fn aim(pose: Pose, player: Pose) -> (Vec2, f32) {
        let off = pose.at.distance(player.at);
        let aim = if player.speed.abs() >= 2.0 && off > 25.0 {
            player.at + forward(player.yaw) * 14.0 * player.speed.signum()
        } else {
            player.at
        };
        let bend = turn(pose.yaw, crate::map::heading(aim - pose.at)).abs();
        (aim, if bend > 0.3 { (14.0 - 9.0 * bend).max(4.5) } else { 16.0 })
    }
}

/// The kerb side of a lane, where a car can stop out of the way.
pub fn kerb(at: Vec2, way: Vec2) -> Vec2 {
    at - left(way) * 2.6
}

/// A flat toy car for the tests of this crate: turns by its wheels, brakes and speeds up as ours do on a dry road.
#[cfg(test)]
pub fn roll(pose: &mut Pose, feet: Feet, dt: f32) {
    let push = if feet.drive * pose.speed < -0.1 { 9.0 } else { 4.0 };
    pose.speed += feet.drive * push * dt - pose.speed * 0.01 * dt;
    if feet.handbrake {
        pose.speed *= 1.0 - (6.0 * dt).min(1.0);
    }
    pose.speed = pose.speed.max(-8.0);
    let angle = feet.steer * LOCK / (1.0 + (pose.speed.abs() / 15.0).powf(1.5));
    pose.yaw += pose.speed * angle.tan() / 2.6 * dt;
    pose.at += forward(pose.yaw) * pose.speed * dt;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::small;

    #[test]
    fn a_driver_takes_a_corner_and_stops_at_the_end() {
        let map = small();
        let from = map.nearest_lane(Vec2::new(1.7, 100.0), Some(std::f32::consts::PI)).unwrap();
        let to = map.nearest_lane(Vec2::new(-80.0, 1.7), Some(-std::f32::consts::FRAC_PI_2)).unwrap();
        let line = map.road(from, to).unwrap();
        let mut driver = Driver::new(line.clone());
        let mut pose = Pose { at: from.at, yaw: crate::map::heading(from.way), speed: 0.0 };
        let mut worst: f32 = 0.0;
        let mut seconds = 0.0;
        while !driver.arrived(pose) && seconds < 60.0 {
            let feet = driver.step(pose, 11.2, 99.0, true, 0.05);
            roll(&mut pose, feet, 0.05);
            worst = worst.max(line.windows(2).map(|p| near(pose.at, p[0], p[1])).fold(f32::INFINITY, f32::min));
            seconds += 0.05;
        }
        assert!(seconds < 35.0, "arrived after {seconds:.0} s at {}", pose.at);
        assert!(worst < 2.0, "{worst:.1} m off its lane");
        assert!(pose.at.distance(to.at) < 5.0);
    }

    #[test]
    fn a_driver_waits_behind_a_car_and_backs_out_of_a_wall() {
        let line = vec![Vec2::ZERO, Vec2::new(0.0, 100.0)];
        let mut driver = Driver::new(line);
        let mut pose = Pose { at: Vec2::ZERO, yaw: 0.0, speed: 8.0 };
        for _ in 0..200 {
            let feet = driver.step(pose, 11.0, 30.0 - pose.at.y, true, 0.05);
            roll(&mut pose, feet, 0.05);
        }
        assert!(pose.at.y > 15.0 && pose.at.y < 30.0, "stopped at {}", pose.at.y);
        // A wall nobody told it about: it goes back a little and tries again.
        let backwards = (0..200).filter(|_| driver.step(Pose { speed: 0.0, ..pose }, 11.0, 99.0, true, 0.05).drive < 0.0).count();
        assert!(backwards > 10, "{backwards}");
    }

    #[test]
    fn a_rival_aims_in_front_of_a_driving_player() {
        let rival = Pose { at: Vec2::new(0.0, -60.0), yaw: 0.0, speed: 10.0 };
        let (aim, pace) = Hunt::aim(rival, Pose { at: Vec2::ZERO, yaw: 0.0, speed: 9.0 });
        assert_eq!((aim, pace), (Vec2::new(0.0, 14.0), 16.0));
        let (aim, pace) = Hunt::aim(rival, Pose { at: Vec2::new(60.0, -60.0), yaw: 0.0, speed: 0.0 });
        assert!(aim == Vec2::new(60.0, -60.0) && pace < 5.0);
        let mut hunt = Hunt::default();
        assert!(!hunt.is_close(50.0) && hunt.is_close(39.0) && hunt.is_close(80.0) && !hunt.is_close(91.0));
    }
}
