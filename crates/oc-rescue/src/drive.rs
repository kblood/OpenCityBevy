//! How a rescue vehicle follows a path: how fast, how to steer, and how to get off whatever it is stuck on.

use crate::{ahead, right, roads::Path, wrap, yaw_of};
use glam::Vec2;

/// The tightest circle an ambulance drives; longer ones need more, see [`Follower::wide`].
pub const TURN_RADIUS: f32 = 5.5;
const BRAKE: f32 = 7.0;
const ACCEL: f32 = 6.0;
/// Sideways grip used in corners.
const GRIP: f32 = 6.5;
/// It keeps this clear of whatever is ahead.
const GAP: f32 = 2.5;
/// And this clear of a car that stands across the road and needs the room to turn. Nearer than the second it backs off.
const ROOM_TO_TURN: f32 = 8.0;
const TOO_NEAR: f32 = 5.0;
/// Seconds of wanting to go and standing before it backs off, and for how long it does.
const STUCK: f32 = 1.8;
const BACK_OFF: f32 = 3.2;
/// The same to get back to the kerb of its own side, which takes a longer run-up.
const TO_THE_KERB: f32 = 5.0;
/// m/s when it backs off or turns round on the spot: people beside it are touched at most, not run over.
const WALKING: f32 = 2.4;
/// How far beside the path it passes things.
pub const PASS: f32 = 3.2;
const PASS_LENGTH: f32 = 22.0;
/// Between two that have both pulled over it drives in the middle: this part of [`PASS`].
pub const MIDDLE: f32 = 0.62;
/// It pulls in to the kerb over this distance.
const PULL_IN: f32 = 12.0;
/// It has got past whatever it was when it is so far from there.
const PAST: f32 = 35.0;
/// More seconds in a queue than this are not counted.
const QUEUED: f32 = 20.0;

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
    /// Its tightest circle is this much more than [`TURN_RADIUS`].
    pub wide: f32,
    waiting: f32,
    backing: f32,
    /// How often it has tried to get past something, and where it did so first.
    passes: u32,
    stuck_at: Vec2,
    at: Vec2,
    /// It stands behind others who drive on in a while, with no room beside them: it waits like them.
    pub queue: bool,
    /// What it stands behind is a car across the road: that one gets the room it needs to turn.
    pub gives: bool,
    /// Seconds it has stood like that, less those it rolled on a little.
    pub queued: f32,
    /// Where there is room to get past what stands ahead: 1 on the right, -1 on the left, -[`MIDDLE`] between the rows, 0 if nobody knows.
    pub open: f32,
    /// There is more room in its own lane than on either side of it: after it has backed off it tries that again.
    pub own: bool,
}

/// The speed from which a car still stops within `room`.
pub fn stopping(room: f32) -> f32 {
    (2.0 * BRAKE * 0.7 * room.max(0.0)).sqrt()
}

impl Follower {
    /// `wide`: its tightest circle is this much more than [`TURN_RADIUS`].
    pub fn new(wide: f32) -> Follower {
        Follower { wide, ..Follower::default() }
    }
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
    /// Has tried it on both sides, or as often where there is room.
    pub fn better_on_foot(&self) -> bool {
        self.passes >= 3
    }
    /// Has been stuck several times on the way.
    pub fn hopeless(&self) -> bool {
        self.passes >= 5
    }

    /// `room` is the free road ahead of the bumper. The car stops `short` metres before the end of the path.
    pub fn steer(&mut self, at: Vec2, yaw: f32, speed: f32, cruise: f32, short: f32, room: f32, dt: f32) -> Order {
        if self.path.points().len() < 2 {
            // Nobody finds it a new path before it has done with this.
            self.backing = (self.backing - dt).max(0.0);
            return Order::default();
        }
        self.at = at;
        // Not as soon as it is fast again: between two tries it is, too.
        if self.passes > 0 && at.distance(self.stuck_at) > PAST {
            self.passes = 0;
        }
        let tightest = 1.0 / (TURN_RADIUS + self.wide);
        (self.s, _) = self.path.project(at, self.s - 4.0, self.s + 14.0);
        if self.backing > 0.0 {
            self.backing -= dt;
            // Straight back along the path: turning on the way back would swing the tail to the wrong side.
            // Backwards with the wheel to the left turns the nose to the right.
            let askew = wrap(yaw - self.path.sample(self.s).1);
            return Order { speed: -WALKING, curve: (askew * 0.2).clamp(-tightest, tightest) };
        }
        let left = self.left() - short;
        // Going round something it turns out sooner.
        let look = if self.side == 0.0 { 3.5 + speed.abs() * 0.55 } else { 2.5 + speed.abs() * 0.4 }.clamp(4.0, 16.0);
        let (point, along) = self.path.sample((self.s + look).min(self.path.length()));
        // The offset fades out at the end, where the car stops.
        let aim = point + right(along) * (self.side * (left / 12.0).clamp(0.0, 1.0) + self.pull(self.s + look));
        let turn = wrap(yaw_of(aim - at) - yaw);
        let reach = at.distance(aim).max(1.0);
        let curve = if turn.abs() > 1.5 { turn.signum() * tightest } else { 2.0 * turn.sin() / reach };
        let curve = curve.clamp(-tightest, tightest);

        let mut want = cruise.min(stopping(left)).min((GRIP / curve.abs().max(1e-3)).sqrt());
        if turn.abs() > 1.2 {
            want = want.min(WALKING);
        }
        let mut d = 0.0;
        while d < 45.0 && self.s + d + 6.0 < self.path.length() {
            let bend = wrap(self.path.sample(self.s + d + 6.0).1 - self.path.sample(self.s + d).1).abs() / 6.0;
            let corner = (GRIP / bend.max(1e-3)).sqrt().max(4.0);
            want = want.min((corner * corner + 2.0 * BRAKE * 0.6 * d).sqrt());
            d += 5.0;
        }
        let open = want;
        want = want.min(stopping(room - if self.gives { ROOM_TO_TURN } else { GAP }));
        if open > 1.0 && want < 0.6 && speed.abs() < 0.6 {
            self.waiting += dt;
            if self.queue {
                self.queued = (self.queued + dt).min(QUEUED);
                if self.gives && room < TOO_NEAR && self.waiting > STUCK {
                    (self.waiting, self.backing) = (0.0, BACK_OFF);
                }
            } else if self.waiting > STUCK {
                self.pass();
            }
        } else if speed.abs() > 2.0 {
            // A queue that moves up a few metres now and then is still one.
            (self.waiting, self.queued) = (0.0, (self.queued - dt).max(0.0));
            if speed > 7.0 {
                self.queued = 0.0;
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

    /// Back off and go round: where there is room, also in its own lane, else twice on the right, then twice on the left.
    pub fn pass(&mut self) {
        (self.waiting, self.backing) = (0.0, BACK_OFF);
        if self.passes == 0 {
            self.stuck_at = self.at;
        }
        let turns = if self.passes % 4 < 2 { 1.0 } else { -1.0 };
        let side = if self.open == 0.0 { turns } else { self.open };
        (self.side, self.beside) = if self.own { (0.0, 0.0) } else { (PASS * side, PASS_LENGTH) };
        self.passes += 1;
    }
    /// Goes round a car that has pulled over `far` metres ahead, without stopping first; `side` as part of [`PASS`].
    pub fn overtake(&mut self, far: f32, side: f32) {
        (self.side, self.beside) = (PASS * side, far + 12.0);
    }
    /// It gets no further: back, and from there to the kerb.
    pub fn give_up(&mut self) {
        self.fresh();
        self.backing = TO_THE_KERB;
    }
    /// There is no more room behind it.
    pub fn backed(&mut self) {
        self.backing = 0.0;
    }
    /// It goes on beside its lane as long as others stand in there.
    pub fn stay_beside(&mut self) {
        self.beside = self.beside.max(8.0);
    }
    pub fn fresh(&mut self) {
        (self.passes, self.waiting, self.queued, self.side) = (0, 0.0, 0.0, 0.0);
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
    let drive = ((order.speed - speed) * 0.45).clamp(-1.0, 1.0);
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
    fn a_queue_that_creeps_on_is_still_a_queue_and_a_free_road_ends_it() {
        let mut car = Follower::default();
        car.set(Path::new([Vec2::ZERO, Vec2::new(0.0, 400.0)]));
        car.queue = true;
        let drive = |car: &mut Follower, speed: f32, room: f32, seconds: f32| {
            (0..(seconds * 60.0) as u32).for_each(|_| _ = car.steer(Vec2::ZERO, 0.0, speed, 17.0, 8.0, room, 1.0 / 60.0));
            car.queued
        };
        // Five seconds of standing, then one of rolling, three times.
        let queued = [(); 3].map(|()| {
            drive(&mut car, 0.0, 1.0, 5.0);
            drive(&mut car, 3.0, 9.0, 1.0)
        });
        assert!(queued.iter().zip([4.0, 8.0, 12.0]).all(|(q, want)| (q - want).abs() < 0.2), "{queued:?}");
        assert!(drive(&mut car, 0.0, 1.0, 60.0) <= QUEUED);
        assert!(!car.tried() && drive(&mut car, 8.0, 100.0, 0.1) == 0.0);
    }

    #[test]
    fn it_backs_off_from_a_car_across_the_road_and_waits_there() {
        for gives in [false, true] {
            let mut car = Follower::default();
            car.set(Path::new([Vec2::ZERO, Vec2::new(0.0, 200.0)]));
            let (mut at, mut yaw, mut speed) = (Vec2::new(0.0, 50.0), 0.0f32, 0.0f32);
            for step in 0..60 * 20 {
                let room = 53.0 - at.y;
                // As the plugin does: it begins to mind it when it stands, and sees further when it rolls.
                if !car.backing() {
                    (car.queue, car.gives) = if speed.abs() < 0.8 || car.gives { (true, gives) } else { (false, false) };
                }
                let order = car.steer(at, yaw, speed, 15.0, 5.0, room.min(8.0 + speed.abs() * 2.2), 1.0 / 60.0);
                (at, yaw, speed) = roll(at, yaw, speed, order, 1.0 / 60.0);
                // From then on it stands still.
                assert!(step < 60 * 8 || speed.abs() < 0.05, "{gives}: {speed} m/s at {at}");
            }
            let room = 53.0 - at.y;
            assert!(if gives { room > 7.0 && room < 13.0 } else { room < 3.5 }, "{gives}: {room} m left");
            assert!(!car.tried() && car.queued > 10.0);
        }
    }

    /// A tow truck went back and forth before the same cars for 100 s, each time fast enough to begin counting anew.
    #[test]
    fn it_does_not_try_the_same_place_for_ever() {
        let mut car = Follower::default();
        car.set(Path::new([Vec2::ZERO, Vec2::new(0.0, 200.0)]));
        let (mut at, mut yaw, mut speed, mut fastest, mut seconds) = (Vec2::ZERO, 0.0f32, 0.0f32, 0.0f32, 0.0);
        while !car.hopeless() && seconds < 90.0 {
            // A wall across the whole street.
            let order = car.steer(at, yaw, speed, 15.0, 5.0, 60.0 - at.y, 1.0 / 60.0);
            (at, yaw, speed) = roll(at, yaw, speed, order, 1.0 / 60.0);
            if car.tried() {
                // Every time it comes back as if from far.
                at.y = at.y.min(if car.backing() { 35.0 } else { 60.0 });
                fastest = fastest.max(speed);
            }
            seconds += 1.0 / 60.0;
        }
        assert!(car.hopeless() && seconds < 55.0 && fastest > 7.0, "{seconds} s, {fastest} m/s");
        // Far from there it is another matter.
        car.steer(at + Vec2::new(0.0, 80.0), yaw, speed, 15.0, 5.0, 100.0, 1.0 / 60.0);
        assert!(!car.tried());
        // Without a path it is ready for a new one soon.
        car.pass();
        car.set(Path::default());
        (0..240).for_each(|_| _ = car.steer(at, yaw, 0.0, 15.0, 5.0, 100.0, 1.0 / 60.0));
        assert!(!car.backing());
    }

    /// Three people lay at a corner where an ambulance had turned round and backed off.
    #[test]
    fn it_backs_off_and_turns_round_no_faster_than_people_walk() {
        let mut car = Follower::default();
        car.set(Path::new([Vec2::ZERO, Vec2::new(0.0, 500.0)]));
        let (mut at, mut yaw, mut speed, mut turned) = (Vec2::new(0.0, 50.0), std::f32::consts::PI, 0.0f32, 0.0);
        for _ in 0..60 * 20 {
            let askew = wrap(yaw).abs();
            let order = car.steer(at, yaw, speed, 17.0, 5.0, 100.0, 1.0 / 60.0);
            (at, yaw, speed) = roll(at, yaw, speed, order, 1.0 / 60.0);
            assert!(askew < 1.5 || speed <= WALKING + 0.01, "{speed} m/s, {askew} from its way");
            turned += if askew > 1.5 { 1.0 / 60.0 } else { 0.0 };
        }
        assert!(wrap(yaw).abs() < 0.2 && speed > 10.0 && turned < 8.0, "{turned} s");
        let from = at;
        (speed, car.open) = (0.0, -1.0);
        car.pass();
        while car.backing() {
            let order = car.steer(at, yaw, speed, 17.0, 5.0, 0.0, 1.0 / 60.0);
            (at, yaw, speed) = roll(at, yaw, speed, order, 1.0 / 60.0);
            assert!(speed >= -WALKING - 0.01);
        }
        assert!((6.5..9.0).contains(&at.distance(from)), "{} m", at.distance(from));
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
