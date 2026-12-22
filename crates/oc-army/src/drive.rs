//! How an army vehicle follows a path: heavier and slower than a police car, by its own measures.

use crate::{ahead, right, roads::Path, wrap, yaw_of};
use glam::Vec2;

/// What a vehicle can do on the road.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drive {
    /// The tightest circle it drives.
    pub radius: f32,
    pub accel: f32,
    /// Sideways grip used in corners.
    pub grip: f32,
}
impl Default for Drive {
    fn default() -> Drive {
        Drive { radius: 7.0, accel: 3.2, grip: 4.5 }
    }
}
const BRAKE: f32 = 5.5;
/// It keeps this clear of whatever is ahead.
const GAP: f32 = 3.0;
/// Seconds of wanting to go and standing before it backs off, and for how long it does.
const STUCK: f32 = 1.8;
const BACK_OFF: f32 = 2.6;
/// How far beside the path it passes things.
const PASS: f32 = 3.4;
const PASS_LENGTH: f32 = 22.0;

/// What to do this frame. `curve` is 1/radius, positive to the left (growing yaw).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Order {
    pub speed: f32,
    pub curve: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Follower {
    pub drive: Drive,
    pub path: Path,
    /// Metres along the path.
    pub s: f32,
    /// Metres to the right of the path, to pass something or not to drive in file.
    pub side: f32,
    /// Metres still to drive beside the path.
    beside: f32,
    waiting: f32,
    backing: f32,
    passes: u32,
    /// Metres driven since it went round something.
    driven: f32,
    /// Where it last got on, and for how long it has not since.
    rest: Vec2,
    pub jammed: f32,
}

/// The speed from which a car still stops within `room`.
pub fn stopping(room: f32) -> f32 {
    (2.0 * BRAKE * 0.7 * room.max(0.0)).sqrt()
}

impl Follower {
    pub fn new(drive: Drive) -> Self {
        Self { drive, ..Self::default() }
    }
    pub fn set(&mut self, path: Path) {
        // Without a path nothing would end the backing.
        (self.path, self.s, self.backing) = (path, 0.0, 0.0);
    }
    pub fn left(&self) -> f32 {
        self.path.length() - self.s
    }
    pub fn backing(&self) -> bool {
        self.backing > 0.0
    }
    /// Has been stuck several times on the way.
    pub fn hopeless(&self) -> bool {
        self.passes >= 6
    }

    /// `room` is the free road ahead of the bumper. The car stops `short` metres before the end of the path.
    pub fn steer(&mut self, at: Vec2, yaw: f32, speed: f32, cruise: f32, short: f32, room: f32, dt: f32) -> Order {
        if self.path.points().len() < 2 {
            return Order::default();
        }
        let Drive { radius, grip, .. } = self.drive;
        (self.s, _) = self.path.project(at, self.s - 4.0, self.s + 14.0);
        if self.backing > 0.0 {
            self.backing -= dt;
            self.jammed += dt;
            // Straight back along the path: turning on the way back would swing the tail to the wrong side.
            // Backwards with the wheel to the left turns the nose to the right.
            let askew = wrap(yaw - self.path.sample(self.s).1);
            return Order { speed: -3.0, curve: (askew * 0.2).clamp(-1.0 / radius, 1.0 / radius) };
        }
        let left = self.left() - short;
        // Going round something it turns out sooner.
        let look = if self.side == 0.0 { 3.5 + speed.abs() * 0.55 } else { 2.5 + speed.abs() * 0.4 }.clamp(4.0, 16.0);
        let (point, along) = self.path.sample((self.s + look).min(self.path.length()));
        // The offset fades out at the end, where the car stops.
        let aim = point + right(along) * self.side * (left / 12.0).clamp(0.0, 1.0);
        let turn = wrap(yaw_of(aim - at) - yaw);
        let reach = at.distance(aim).max(1.0);
        let curve = if turn.abs() > 1.5 { turn.signum() / radius } else { 2.0 * turn.sin() / reach };
        let curve = curve.clamp(-1.0 / radius, 1.0 / radius);

        let mut want = cruise.min(stopping(left)).min((grip / curve.abs().max(1e-3)).sqrt());
        let mut d = 0.0;
        while d < 45.0 && self.s + d + 6.0 < self.path.length() {
            let bend = wrap(self.path.sample(self.s + d + 6.0).1 - self.path.sample(self.s + d).1).abs() / 6.0;
            let corner = (grip / bend.max(1e-3)).sqrt().max(4.0);
            want = want.min((corner * corner + 2.0 * BRAKE * 0.6 * d).sqrt());
            d += 5.0;
        }
        let open = want;
        if at.distance(self.rest) > 10.0 || open <= 1.0 {
            (self.rest, self.jammed) = (at, 0.0);
        } else {
            self.jammed += dt;
        }
        want = want.min(stopping(room - GAP));
        if open > 1.0 && want < 0.6 && speed.abs() < 0.6 {
            self.waiting += dt;
            if self.waiting > STUCK {
                self.pass();
            }
        } else if speed.abs() > 2.0 {
            self.waiting = 0.0;
        }
        // It gets on, if slowly.
        self.driven += speed.max(0.0) * dt;
        if self.driven > PASS_LENGTH {
            (self.passes, self.driven) = (0, 0.0);
        }
        if self.side != 0.0 {
            self.beside -= speed.max(0.0) * dt;
            if self.beside <= 0.0 {
                self.side = 0.0;
            }
        }
        Order { speed: if want < 0.3 { 0.0 } else { want }, curve }
    }

    /// Back off and go round: twice on the right, then twice on the left.
    pub fn pass(&mut self) {
        (self.waiting, self.backing) = (0.0, BACK_OFF);
        self.side = if self.passes % 4 < 2 { PASS } else { -PASS };
        self.beside = PASS_LENGTH;
        self.driven = 0.0;
        self.passes += 1;
    }
    pub fn fresh(&mut self) {
        (self.passes, self.waiting, self.side, self.jammed) = (0, 0.0, 0.0, 0.0);
    }
    /// Stays beside the path a while longer: what it goes round is not over yet.
    pub fn stay_out(&mut self) {
        self.beside = self.beside.max(6.0);
    }
}

/// Rolls a guided car one step. Returns the new place, heading and speed.
pub fn roll(at: Vec2, yaw: f32, speed: f32, order: Order, accel: f32, dt: f32) -> (Vec2, f32, f32) {
    let rate = if order.speed.abs() < speed.abs() || order.speed * speed < 0.0 { BRAKE } else { accel };
    let speed = speed + (order.speed - speed).clamp(-rate * dt, rate * dt);
    let turned = yaw + order.curve * speed * dt;
    (at + ahead(yaw + (turned - yaw) * 0.5) * speed * dt, wrap(turned), speed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::roads::{Roads, tests::block};

    #[test]
    fn a_truck_drives_round_the_block_and_stops_where_told() {
        let roads = Roads::parse(&block()).unwrap();
        let (mut at, mut yaw, mut speed) = (Vec2::new(0.0, -98.0), std::f32::consts::FRAC_PI_2, 0.0);
        let mut car = Follower::default();
        car.set(roads.way(at, yaw, Vec2::new(20.0, 98.0)).unwrap());
        let (mut off, mut seconds) = (0.0f32, 0.0);
        while seconds < 60.0 && !(car.left() < 10.0 && speed < 0.1) {
            let order = car.steer(at, yaw, speed, 20.0, 9.0, 100.0, 1.0 / 60.0);
            (at, yaw, speed) = roll(at, yaw, speed, order, 3.2, 1.0 / 60.0);
            off = off.max(car.path.nearest(at).1);
            seconds += 1.0 / 60.0;
        }
        assert!((15.0..45.0).contains(&seconds), "{seconds} s");
        assert!(off < 3.0, "{off} m beside the path");
        assert!((7.0..11.0).contains(&car.left()));
    }

    #[test]
    fn a_new_path_ends_the_backing() {
        let mut car = Follower::default();
        car.pass();
        assert!(car.backing());
        car.set(Path::default());
        assert!(!car.backing(), "or it waits for ever for the end of it");
    }

    #[test]
    fn it_stops_for_what_is_ahead_then_goes_round() {
        let mut car = Follower::default();
        car.set(Path::new([Vec2::ZERO, Vec2::new(0.0, 200.0)]));
        let wall = 60.0;
        let (mut at, mut yaw, mut speed, mut nearest, mut past) = (Vec2::ZERO, 0.0f32, 0.0, f32::INFINITY, false);
        for _ in 0..60 * 30 {
            let blocked = at.x.abs() < 2.1 && at.y < wall;
            let room = if blocked { wall - at.y - 2.4 } else { 100.0 };
            if blocked {
                nearest = nearest.min(room);
            }
            let order = car.steer(at, yaw, speed, 18.0, 5.0, room, 1.0 / 60.0);
            (at, yaw, speed) = roll(at, yaw, speed, order, 3.2, 1.0 / 60.0);
            past |= at.y > wall + 5.0;
        }
        assert!(nearest > 0.5, "touched it: {nearest}");
        assert!(past, "still at {at}");
        // In a jam it knows after a while that it does not get on.
        let mut car = Follower::default();
        car.set(Path::new([Vec2::ZERO, Vec2::new(0.0, 200.0)]));
        (0..60 * 12).for_each(|_| _ = car.steer(Vec2::new(0.0, 50.0), 0.0, 0.0, 18.0, 5.0, 1.0, 1.0 / 60.0));
        assert!((11.0..12.1).contains(&car.jammed), "{}", car.jammed);
    }
}
