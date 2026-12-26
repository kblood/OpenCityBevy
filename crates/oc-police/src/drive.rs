//! How a police car follows a path: how fast, how to steer, and how to get off whatever it is stuck on.

use crate::{
    Plan, ahead, right,
    roads::Path,
    turn::{Around, Turn},
    wrap, yaw_of,
};
use glam::Vec2;

/// The tightest circle a car drives.
pub const TURN_RADIUS: f32 = 5.5;
const BRAKE: f32 = 7.0;
const ACCEL: f32 = 6.0;
/// Sideways grip used in corners.
const GRIP: f32 = 6.5;
/// It keeps this clear of whatever is ahead.
const GAP: f32 = 2.5;
/// Seconds of wanting to go and standing before it backs off, and for how long it does.
const STUCK: f32 = 1.8;
const BACK_OFF: f32 = 2.6;
/// It goes on backing off for so long after there was no room beside it in its own lane, and not longer than that in all.
const GOES_ON: f32 = 0.6;
const LONGEST: f32 = 13.0;
/// How far beside the path it passes things.
pub const PASS: f32 = 3.2;
pub const PASS_LENGTH: f32 = 22.0;
/// So far to the left of its path the car is in the lane of those who come.
const WRONG_LANE: f32 = 1.2;
/// A path may begin with a step to the side, from where the car is into the lane. After so many metres that is done.
const STEP: f32 = 4.0;
/// Backed off this far behind the beginning of its path it needs a new one.
const BEHIND: f32 = 3.0;
/// Over this distance it gets from where it is to its path, or beside it.
pub const OUT: f32 = 9.0;
/// Where on the path it looks whether that goes back the way it came from, and how much it must still have to go to turn for it.
const AFTER: [f32; 2] = [4.0, 10.0];
const WORTH: f32 = 8.0;
/// Seconds until it tries to turn again where it did not work.
const NOT_HERE: f32 = 8.0;
/// Faster than this it does not throw the wheel round for what lies behind it. It slows down to that speed first.
const THROWS: f32 = 6.5;
const SLOWS: f32 = 5.0;
/// It pulls in to the kerb over this distance.
const PULL_IN: f32 = 12.0;

/// What to do this frame. `curve` is 1/radius, positive to the left (growing yaw).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Order {
    pub speed: f32,
    pub curve: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Follower {
    pub path: Path,
    /// Metres along the path.
    pub s: f32,
    /// Metres to the right of the path, to pass something or not to drive in file.
    pub side: f32,
    /// Where it stops at the side of the road: metres along the path, and to the right of it.
    pub kerb: Option<(f32, f32)>,
    /// Metres still to drive beside the path.
    beside: f32,
    waiting: f32,
    /// How long it waits behind something before it backs off, where that is longer than usual. Without end at a red light.
    pub patience: f32,
    /// It stands in a queue with no room to get past: it waits there, and does not back out of it.
    pub in_line: bool,
    backing: f32,
    /// How long it has been backing off without a break.
    backed: f32,
    passes: u32,
    /// It has just begun to back off, and has not looked yet on which side there is room.
    looks: bool,
    turn: Option<Turn>,
    /// Seconds until it may begin to turn round again.
    rest: f32,
}

/// The speed from which a car still stops within `room`.
pub fn stopping(room: f32) -> f32 {
    (2.0 * BRAKE * 0.7 * room.max(0.0)).sqrt()
}

impl Follower {
    pub fn set(&mut self, path: Path) {
        (self.path, self.s, self.kerb) = (path, 0.0, None);
    }
    pub fn left(&self) -> f32 {
        self.path.length() - self.s
    }
    pub fn backing(&self) -> bool {
        self.backing > 0.0
    }
    /// Metres to the right of the path at `s` on the way in to the kerb.
    pub fn pull(&self, s: f32) -> f32 {
        self.kerb.map_or(0.0, |(at, side)| side * (1.0 - (at - s) / PULL_IN).clamp(0.0, 1.0))
    }
    /// Has been stuck a moment ago.
    pub fn tried(&self) -> bool {
        self.passes > 0
    }
    /// Has been stuck several times on the way.
    pub fn hopeless(&self) -> bool {
        self.passes >= 6
    }

    /// It is turning round in the road.
    pub fn turning(&self) -> bool {
        self.turn.is_some()
    }
    /// Whether it is turning round, or has to because its path goes back the way it came from.
    pub fn has_to_turn(&self, yaw: f32) -> bool {
        let behind = |d: f32| wrap(self.path.sample((self.s + d).min(self.path.length())).1 - yaw).abs() > 2.0;
        self.turning() || !self.backing() && self.rest <= 0.0 && self.left() > WORTH && AFTER.into_iter().all(behind)
    }
    /// Whether the path is out of date, because `goal` went by: it is behind the car, and the path does not go back yet.
    pub fn passed(&self, at: Vec2, yaw: f32, goal: Vec2) -> bool {
        self.rest <= 0.0 && (goal - at).dot(ahead(yaw)) < 0.0 && !self.has_to_turn(yaw)
    }
    /// A point on the path near the car, and which way it goes on from there.
    fn lane(&self) -> (Vec2, f32) {
        self.path.sample(self.s.max(STEP).min(self.path.length()))
    }
    /// Whether the car stands to the left of its path, in the lane of those who come.
    pub fn astray(&self, at: Vec2) -> bool {
        let (on, along) = self.lane();
        (at - on).dot(right(along)) < -WRONG_LANE
    }
    /// Whether the car has backed off to before the beginning of its path. It would only drive straight at that from there, in whatever
    /// lane it stands.
    pub fn behind(&self, at: Vec2, yaw: f32) -> bool {
        let (from, along) = (self.path.sample(0.0).0, ahead(self.path.sample(STEP).1));
        self.path.points().len() > 1 && !self.backing() && self.s < 0.5 && along.dot(ahead(yaw)) > 0.5 && (from - at).dot(along) > BEHIND
    }
    /// Turns the car round, once `has_to_turn`. `None`: from here on it steers along its path as usual.
    pub fn turn_round<W: Fn(&Plan) -> bool>(&mut self, car: &Plan, speed: f32, around: &Around<W>, dt: f32) -> Option<Order> {
        (self.s, _) = self.path.project(car.at, self.s - 4.0, self.s + 14.0);
        let target = self.path.sample((self.s + 6.0).min(self.path.length())).1;
        let mut turn = self.turn.take().unwrap_or_else(|| Turn::new(car, target, around));
        // Whoever stopped near by is not worth it any more.
        let order = if self.left() > WORTH * 0.5 { turn.step(car, speed, target, around, dt) } else { None };
        if order.is_some() {
            self.turn = Some(turn);
        } else {
            (self.side, self.waiting) = (0.0, 0.0);
            if wrap(target - car.yaw).abs() > 1.0 {
                self.rest = NOT_HERE;
            }
        }
        order
    }
    /// The car ran into something.
    pub fn touched(&mut self) {
        if let Some(turn) = &mut self.turn {
            turn.touched();
        } else if !self.backing() {
            self.pass();
        }
    }

    /// `room` is the free road ahead of the bumper. The car stops `short` metres before the end of the path.
    pub fn steer(&mut self, at: Vec2, yaw: f32, speed: f32, cruise: f32, short: f32, room: f32, dt: f32) -> Order {
        if self.path.points().len() < 2 {
            // Nobody finds a new way while it still backs off, so that has to end without one too.
            self.backing -= dt;
            return Order::default();
        }
        (self.s, _) = self.path.project(at, self.s - 4.0, self.s + 14.0);
        self.rest -= dt;
        if self.backing > 0.0 {
            self.backing -= dt;
            self.backed += dt;
            // Straight back along the path: turning on the way back would swing the tail to the wrong side.
            // Backwards with the wheel to the left turns the nose to the right.
            let askew = wrap(yaw - self.lane().1);
            return Order { speed: -3.0, curve: (askew * 0.2).clamp(-1.0 / TURN_RADIUS, 1.0 / TURN_RADIUS) };
        }
        let left = self.left() - short;
        // Going round something it turns out sooner.
        let look = if self.side == 0.0 { 3.5 + speed.abs() * 0.55 } else { 2.5 + speed.abs() * 0.4 }.clamp(4.0, 16.0);
        let (point, along) = self.path.sample((self.s + look).min(self.path.length()));
        // The offset fades out at the end, where the car stops.
        let aim = point + right(along) * (self.side * (left / 12.0).clamp(0.0, 1.0) + self.pull(self.s + look));
        let turn = wrap(yaw_of(aim - at) - yaw);
        let reach = at.distance(aim).max(1.0);
        let curve = if turn.abs() > 1.5 { turn.signum() / TURN_RADIUS } else { 2.0 * turn.sin() / reach };
        let curve = curve.clamp(-1.0 / TURN_RADIUS, 1.0 / TURN_RADIUS);
        // Straight on until it is slow, and far enough past to turn round with a look at what stands there.
        let past = turn.abs() > 1.5 && (speed > THROWS || self.left() <= WORTH);
        let (cruise, curve) = if past { (cruise.min(SLOWS), 0.0) } else { (cruise, curve) };

        let mut want = cruise.min(stopping(left)).min((GRIP / curve.abs().max(1e-3)).sqrt());
        let mut d = 0.0;
        while d < 45.0 && self.s + d + 6.0 < self.path.length() {
            let bend = wrap(self.path.sample(self.s + d + 6.0).1 - self.path.sample(self.s + d).1).abs() / 6.0;
            let corner = (GRIP / bend.max(1e-3)).sqrt().max(4.0);
            want = want.min((corner * corner + 2.0 * BRAKE * 0.6 * d).sqrt());
            d += 5.0;
        }
        let open = want;
        want = want.min(stopping(room - GAP));
        if open > 1.0 && want < 0.6 && speed.abs() < 0.6 {
            self.waiting = if self.patience.is_finite() { self.waiting + dt } else { 0.0 };
            if self.waiting > STUCK.max(self.patience) {
                if self.in_line {
                    (self.waiting, self.passes) = (0.0, self.passes + 1);
                } else {
                    self.pass();
                }
            }
        } else if speed.abs() > 2.0 {
            self.waiting = 0.0;
            if speed > 7.0 {
                self.passes = 0;
            }
        }
        if self.side != 0.0 {
            self.beside -= speed.max(0.0) * dt;
            if self.beside <= 0.0 {
                self.side = 0.0;
            }
        }
        Order { speed: if want < 0.3 { 0.0 } else { want }, curve }
    }

    /// It has just found out that it cannot turn round here.
    pub fn gave_up(&self) -> bool {
        self.turn.is_none() && self.rest >= NOT_HERE
    }
    /// Whether it could go round what stands before it on one side, and come back to its path after that. `taken` as for `choose_side`.
    pub fn may_pass(&self, taken: impl Fn(Vec2) -> bool) -> bool {
        let free = |d: f32, side: f32| {
            let (on, yaw) = self.path.sample((self.s + d).min(self.path.length()));
            !taken(on + right(yaw) * side)
        };
        let beside = |side: f32| (1..=12).all(|n| free(n as f32 * 1.8, side));
        (0..=2).all(|n| free(PASS_LENGTH + n as f32 * 3.0, 0.0)) && (beside(PASS) || beside(-PASS))
    }
    /// Back off and go round: twice on the right, then twice on the left.
    pub fn pass(&mut self) {
        (self.waiting, self.backing, self.backed) = (0.0, BACK_OFF, 0.0);
        self.side = if self.passes % 4 < 2 { PASS } else { -PASS };
        self.beside = PASS_LENGTH;
        self.passes += 1;
        self.looks = true;
    }
    /// Once after each time it began to back off: takes the other side where the road beside the path is free for longer there, so
    /// not into the cars at the kerb. With both sides alike it goes away from what stands before the car, which is at `at` and heads
    /// along `yaw`. In the lane of those who come it goes back to its own when there is room. `taken` tells whether something stands at
    /// a place. In its own lane the last tries are without a look. Whether it was that time.
    pub fn choose_side(&mut self, at: Vec2, yaw: f32, taken: impl Fn(Vec2) -> bool) -> bool {
        let begins = std::mem::take(&mut self.looks);
        if !begins {
            return false;
        }
        let place = |d: f32, side: f32| {
            let (on, yaw) = self.path.sample((self.s + d).min(self.path.length()));
            on + right(yaw) * side
        };
        let free = |side: f32| (1..=10).position(|n| taken(place(n as f32 * 1.8, side))).unwrap_or(10);
        if self.astray(at) && free(0.0) >= 5 {
            self.side = 0.0;
            return true;
        } else if self.passes > 4 {
            return true;
        }
        // On the way out from where the car is now.
        let out = |d: f32, side: f32| (at + ahead(yaw) * d).lerp(place(d, side), d / OUT);
        let full = |side: f32| (1..=5).filter(|n| taken(out(*n as f32 * 1.8, side))).count();
        let (here, other) = (free(self.side), free(-self.side));
        if other > here || other == here && full(-self.side) < full(self.side) {
            self.side = -self.side;
        }
        begins
    }
    /// While it backs off in the lane of those who come: goes on until there is room in its own lane, so behind the queue in that.
    /// Whoever stands before it only comes after it, and a few metres further back it would be nose to nose with them again.
    /// `taken` as for `choose_side`.
    pub fn back_to_its_lane(&mut self, at: Vec2, taken: impl Fn(Vec2) -> bool) {
        if self.backing > -99.0 || self.backed > LONGEST || !self.astray(at) {
            return;
        }
        // Beside the car, also where that has backed off to before the beginning of its path.
        let (on, along) = (self.lane().0, ahead(self.lane().1));
        let beside = on + along * (at - on).dot(along);
        // With so much room that it stands straight there in the end, and not with its tail in the other lane.
        if (-1..=7).any(|n| taken(beside + along * (n as f32 * 1.8))) {
            self.backing = self.backing.max(GOES_ON);
        } else {
            self.side = 0.0;
        }
    }
    /// It has a new path, and looks again on which side of that there is room.
    pub fn look_again(&mut self) {
        self.looks = self.side != 0.0;
    }
    /// Beside its path on the side of the kerb, where others are parked, it comes back as soon as the path is free from a bit behind
    /// it to far enough ahead. `taken` as for `choose_side`.
    pub fn come_back(&mut self, taken: impl Fn(Vec2) -> bool) {
        let place = |n: i32| self.path.sample((self.s + n as f32 * 1.8).clamp(0.0, self.path.length())).0;
        if self.side > 0.0 && self.backing <= 0.0 && !(-2..=10).any(|n| taken(place(n))) {
            self.side = 0.0;
        }
    }
    /// Goes round a car that has pulled over `far` metres ahead, without stopping first.
    pub fn overtake(&mut self, far: f32) {
        (self.side, self.beside) = (-PASS * 0.85, far + 12.0);
    }
    pub fn fresh(&mut self) {
        (self.passes, self.waiting, self.backing, self.side, self.turn) = (0, 0.0, 0.0, 0.0, None);
    }
}

/// Rolls a guided car one step. Returns the new place, heading and speed.
pub fn roll(at: Vec2, yaw: f32, speed: f32, order: Order, dt: f32) -> (Vec2, f32, f32) {
    let rate = if order.speed.abs() < speed.abs() || order.speed * speed < 0.0 { BRAKE } else { ACCEL };
    let speed = speed + (order.speed - speed).clamp(-rate * dt, rate * dt);
    let turned = yaw + order.curve * speed * dt;
    (at + ahead(yaw + (turned - yaw) * 0.5) * speed * dt, wrap(turned), speed)
}

/// The same order as pedals and a wheel, for a car that rolls by itself: (drive, steer), steer 1 is left.
pub fn pedals(order: Order, speed: f32) -> (f32, f32) {
    press(order, speed, 0.45)
}
/// The same with a firm foot, to stop within centimetres while it turns round.
pub fn firm_pedals(order: Order, speed: f32) -> (f32, f32) {
    press(order, speed, 1.5)
}
fn press(order: Order, speed: f32, foot: f32) -> (f32, f32) {
    let drive = ((order.speed - speed) * foot).clamp(-1.0, 1.0);
    // Braking to a stand is not reversing.
    let drive = if order.speed >= 0.0 && speed < 0.4 { drive.max(0.0) } else { drive };
    (drive, (order.curve * TURN_RADIUS).clamp(-1.0, 1.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::roads::{Roads, tests::block};

    #[test]
    fn a_car_drives_round_the_block_and_stops_where_told() {
        let roads = Roads::parse(&block()).unwrap();
        let (mut at, mut yaw, mut speed) = (Vec2::new(0.0, -98.0), std::f32::consts::FRAC_PI_2, 0.0);
        let mut car = Follower::default();
        car.set(roads.way(at, yaw, Vec2::new(20.0, 98.0)).unwrap());
        let (mut off, mut seconds) = (0.0f32, 0.0);
        while seconds < 60.0 && !(car.left() < 10.0 && speed < 0.1) {
            let order = car.steer(at, yaw, speed, 20.0, 9.0, 100.0, 1.0 / 60.0);
            (at, yaw, speed) = roll(at, yaw, speed, order, 1.0 / 60.0);
            off = off.max(car.path.nearest(at).1);
            seconds += 1.0 / 60.0;
        }
        assert!((15.0..45.0).contains(&seconds), "{seconds} s");
        assert!(off < 2.2, "{off} m beside the path");
        assert!((7.0..11.0).contains(&car.left()));
    }

    #[test]
    fn it_does_not_throw_the_wheel_round_for_somebody_who_has_just_gone_by() {
        let mut car = Follower::default();
        car.set(Path::new([Vec2::ZERO, Vec2::new(0.0, 30.0)]));
        let goal = Vec2::new(4.0, 20.0);
        assert!(!car.passed(Vec2::ZERO, 0.0, goal) && car.passed(Vec2::new(0.0, 25.0), 0.0, goal));
        // Past the end of its path, fast and slowly.
        for speed in [12.0, 4.0] {
            let order = car.steer(Vec2::new(0.0, 32.0), 0.0, speed, 24.0, 0.0, 100.0, 0.05);
            assert!(order.curve == 0.0 && order.speed <= SLOWS, "{order:?} at {speed} m/s");
        }
        // Once the path goes back, there is nothing out of date about it.
        car.set(Path::new([Vec2::new(0.0, 32.0), Vec2::ZERO]));
        assert!(car.has_to_turn(0.0) && !car.passed(Vec2::new(0.0, 32.0), 0.0, goal));
    }

    #[test]
    fn it_goes_round_on_the_side_where_no_cars_are_parked() {
        let path = Path::new([Vec2::ZERO, Vec2::new(0.0, 60.0)]);
        // To the right is where x falls.
        let parked = |side: f32| move |q: Vec2| (q - Vec2::new(-side, 9.0)).abs().cmplt(Vec2::new(2.0, 3.4)).all();
        for (side, goes) in [(2.9, -PASS), (-2.9, PASS)] {
            let mut car = Follower::default();
            car.set(path.clone());
            for _ in 0..4 {
                car.pass();
                car.choose_side(Vec2::ZERO, 0.0, parked(side));
                assert_eq!(car.side, goes, "cars {side} m to the right");
            }
        }
        // With both sides alike it tries one after the other, and it looks only once each time.
        let mut car = Follower::default();
        car.set(path);
        car.pass();
        car.choose_side(Vec2::ZERO, 0.0, |_| false);
        car.choose_side(Vec2::ZERO, 0.0, parked(2.9));
        assert_eq!(car.side, PASS);
    }

    #[test]
    fn with_both_sides_free_it_goes_away_from_who_stands_before_it() {
        // To the right is where x falls.
        for (x, goes) in [(-1.0, -PASS), (1.0, PASS)] {
            let mut car = Follower::default();
            car.set(Path::new([Vec2::ZERO, Vec2::new(0.0, 60.0)]));
            for _ in 0..4 {
                car.pass();
                car.choose_side(Vec2::ZERO, 0.0, |q| (q - Vec2::new(x, 6.8)).abs().cmplt(Vec2::new(2.0, 3.0)).all());
                assert_eq!(car.side, goes, "somebody at {x}");
            }
        }
    }

    #[test]
    fn in_the_wrong_lane_it_goes_back_to_its_own_when_there_is_room() {
        // To the left is where x grows. Somebody comes towards it there, and cars are parked at the kerb.
        let others = |q: Vec2| q.x < -2.0 || q.x > 1.8 && q.y > 14.0;
        let goes = |own: f32| {
            let mut car = Follower::default();
            car.set(Path::new([Vec2::ZERO, Vec2::new(0.0, 60.0)]));
            car.steer(Vec2::new(2.2, 10.0), 0.0, 0.0, 9.0, 0.0, 2.0, 0.05);
            car.pass();
            car.choose_side(Vec2::new(2.2, 10.0), 0.0, |q| others(q) || q.x.abs() < 1.8 && q.y > own);
            car.side
        };
        assert_eq!((goes(100.0), goes(13.0)), (0.0, -PASS));
    }

    #[test]
    fn in_the_wrong_lane_it_backs_off_to_behind_the_queue_in_its_own() {
        // The path begins beside the car, and the queue in it is that long.
        for (queue, ends) in [(18.0, -34.0..-30.5), (300.0, -42.0..-36.0)] {
            let (mut at, mut yaw, mut speed) = (Vec2::new(4.0, 0.0), 0.0, 0.0);
            let mut car = Follower::default();
            car.set(Path::new([Vec2::ZERO, Vec2::new(0.0, 60.0)]));
            car.pass();
            while car.backing() {
                let order = car.steer(at, yaw, speed, 9.0, 0.0, 2.0, 0.05);
                (at, yaw, speed) = roll(at, yaw, speed, order, 0.05);
                car.back_to_its_lane(at, |q| q.x.abs() < 1.8 && q.y > -queue);
            }
            assert!(ends.contains(&at.y) && (at.x - 4.0).abs() < 0.3, "a queue of {queue} m, at {at}");
            assert_eq!(car.side == 0.0, queue < 100.0);
        }
    }

    #[test]
    fn a_step_into_its_lane_at_the_beginning_of_the_path_does_not_mislead_it() {
        // The path begins where the car stands, to the left of its lane.
        for (tries, own, side) in [(1, 100.0, 0.0), (5, 100.0, 0.0), (1, 4.0, -PASS)] {
            let mut at = Vec2::new(3.0, 0.0);
            let (mut yaw, mut speed) = (0.0, 0.0);
            let mut car = Follower::default();
            car.set(Path::new([at, Vec2::ZERO, Vec2::new(0.0, 60.0)]));
            (0..tries).for_each(|_| car.pass());
            car.choose_side(at, yaw, |q| q.x < -2.0 || q.x.abs() < 1.8 && q.y > own);
            assert_eq!(car.side, side, "try {tries}, free to {own}");
            // It backs off straight, not across the street.
            while car.backing() {
                let order = car.steer(at, yaw, speed, 9.0, 0.0, 2.0, 0.05);
                (at, yaw, speed) = roll(at, yaw, speed, order, 0.05);
                assert!(yaw.abs() < 0.05, "heading {yaw} at {at}");
            }
            assert!(at.y < -5.0, "at {at}");
        }
    }

    #[test]
    fn it_needs_a_new_path_once_it_has_backed_off_to_before_its_beginning() {
        let mut car = Follower::default();
        car.set(Path::new([Vec2::ZERO, Vec2::new(-2.0, 0.0), Vec2::new(-2.0, 60.0)]));
        assert!(!car.behind(Vec2::ZERO, 0.0) && car.behind(Vec2::new(0.0, -8.0), 0.0));
        // It drives away from a path that goes back the way it came from: it has to turn, not to go on.
        assert!(!car.behind(Vec2::new(0.0, -8.0), std::f32::consts::PI));
        car.pass();
        assert!(!car.behind(Vec2::new(0.0, -8.0), 0.0), "it still backs off");
    }

    #[test]
    fn it_pulls_in_to_the_kerb_and_stops_there() {
        let mut car = Follower::default();
        car.set(Path::new([Vec2::ZERO, Vec2::new(0.0, 100.0)]));
        // To the right is where x falls.
        for side in [0.6, 2.9] {
            car.kerb = Some((80.0, side));
            let (mut at, mut yaw, mut speed) = (Vec2::ZERO, 0.0f32, 0.0);
            for _ in 0..60 * 20 {
                let order = car.steer(at, yaw, speed, 18.0, 20.0, 100.0, 1.0 / 60.0);
                (at, yaw, speed) = roll(at, yaw, speed, order, 1.0 / 60.0);
            }
            assert!((at - Vec2::new(-side, 80.0)).length() < 0.7 && yaw.abs() < 0.2, "at {at}, heading {yaw}");
        }
    }

    #[test]
    fn it_does_not_push_past_a_queue() {
        // Seconds until it backs off behind something that stands right before it.
        let gives_up = |patience: f32| {
            let mut car = Follower { patience, ..Follower::default() };
            car.set(Path::new([Vec2::ZERO, Vec2::new(0.0, 200.0)]));
            let waits = (0..60 * 40).take_while(|_| {
                car.steer(Vec2::ZERO, 0.0, 0.0, 9.0, 0.0, 2.0, 1.0 / 60.0);
                !car.backing()
            });
            waits.count() as f32 / 60.0
        };
        assert!(gives_up(0.0) < 2.0 && (29.0..31.0).contains(&gives_up(30.0)) && gives_up(f32::INFINITY) > 39.0);
    }

    #[test]
    fn with_no_room_beside_the_queue_it_stays_in_line_and_loses_hope_after_a_while() {
        let mut car = Follower { patience: 8.0, in_line: true, ..Follower::default() };
        car.set(Path::new([Vec2::ZERO, Vec2::new(0.0, 200.0)]));
        let mut stands = |seconds: usize| {
            for _ in 0..60 * seconds {
                car.steer(Vec2::ZERO, 0.0, 0.0, 9.0, 0.0, 2.0, 1.0 / 60.0);
                assert!(!car.backing() && car.side == 0.0);
            }
            car.hopeless()
        };
        assert!(!stands(40) && stands(12));
        // To the right is where x falls. One side is enough, but it has to get back into its lane.
        let row = |x: f32, from: f32, to: f32| move |q: Vec2| (q.x - x).abs() < 1.5 && (from..to).contains(&q.y);
        let (left, right) = (row(PASS, 0.0, 40.0), row(-PASS, 0.0, 40.0));
        assert!(car.may_pass(left) && car.may_pass(right) && !car.may_pass(|q| left(q) || right(q)));
        assert!(car.may_pass(row(0.0, 4.0, 18.0)) && !car.may_pass(row(0.0, 4.0, 40.0)));
    }

    #[test]
    fn it_is_done_backing_off_also_when_its_path_is_gone() {
        for gets_out in [false, true] {
            let mut car = Follower::default();
            car.set(Path::new([Vec2::ZERO, Vec2::new(0.0, 60.0)]));
            car.pass();
            assert!(car.backing());
            if gets_out {
                car.fresh();
                assert!(!car.backing(), "whoever gets in again starts afresh");
            }
            // The crew gets in again, and no way is known yet.
            car.set(Path::default());
            (0..60 * 3).for_each(|_| _ = car.steer(Vec2::ZERO, 0.0, 0.0, 9.0, 0.0, 50.0, 1.0 / 60.0));
            assert!(!car.backing(), "or it never gets another way");
        }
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
            (at, yaw, speed) = roll(at, yaw, speed, order, 1.0 / 60.0);
            past |= at.y > wall + 5.0;
        }
        assert!(nearest > 0.5, "touched it: {nearest}");
        assert!(past, "still at {at}");
    }
}
