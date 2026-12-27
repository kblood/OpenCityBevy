//! At the wheel of a car. A key turns the front wheels at once towards full lock, and as soon as it is up they go back twice as fast:
//! short presses for half of the lock hold nearly none of it. So a key goes down whenever the wheels are not yet where the driver
//! wants them. And what stands in the way of a car is what its corners meet on the way it is about to drive: along its nose, a car
//! that comes back into its lane at a slant is barred by everybody in the other lane.

use super::reach;
use bevy::math::{Vec2, Vec3};
use oc_city::collide::rects;
use oc_missions::{
    drive::{Driver, Feet, Pose, lock},
    map::{forward, heading, left, turn},
};

/// How fast a key turns the wheels, and how fast they go back without one, radians a second: see `Car::drive`.
const TURNS: f32 = 2.6;
const BACK: f32 = 5.5;

/// Most of what the wheels may be behind, radians: it is made good later.
const OWED: f32 = 0.2;

/// The key that keeps the front wheels where they should be: 1 the left one, -1 the right one, 0 none. `steer` is what the driver
/// asks for, a share of the lock, and `has` the angle they have now, + to the left. What they had too little of so far is `owed`, so
/// that they are right on average, for a bend too small to hold a key and in a car that pulls to one side as well.
pub(super) fn key(owed: &mut f32, steer: f32, speed: f32, has: f32, dt: f32) -> f32 {
    let want = steer.clamp(-1.0, 1.0) * lock(speed);
    *owed = (*owed + want - has).clamp(-OWED, OWED);
    let off = |side: f32| {
        let rate = if side == 0.0 || has * side < 0.0 { BACK } else { TURNS };
        (has + (side * lock(speed) - has).clamp(-rate * dt, rate * dt) - want - *owed).abs()
    };
    [0.0, 1.0, -1.0].into_iter().min_by(|a, b| off(*a).total_cmp(&off(*b))).unwrap_or(0.0)
}

/// Metres between two places of the way it looks along, and how many there are.
pub(super) const STEP: f32 = 0.5;
pub(super) const STEPS: usize = 48;
/// Room it wants on both sides.
const BESIDE: f32 = 0.1;

/// Somebody or a car, as a driver sees them: where, which way they face, half their size.
#[derive(Clone, Copy)]
pub(super) struct Body {
    pub at: Vec2,
    pub yaw: f32,
    pub half: Vec3,
    pub walks: bool,
    /// It stands, and not in the traffic: parked, left by somebody, or pushed there.
    pub stands: bool,
}
impl Body {
    /// Half as wide as it is, and as deep as the driver takes it to be, for a car that goes `ahead`.
    pub fn reach(&self, ahead: Vec2) -> (f32, f32) {
        if self.walks { (self.half.x, self.half.x) } else { reach(self.half, self.yaw, ahead) }
    }
    /// Half as wide as it stands across a way: one that was pushed askew takes more of the lane than its width.
    pub fn across(&self, way: Vec2) -> f32 {
        let nose = forward(self.yaw);
        if self.stands { self.half.x * nose.dot(way).abs() + self.half.z * nose.perp_dot(way).abs() } else { self.half.x }
    }
    /// The same across the lane of the driver, or of who goes `ahead` without one.
    pub fn takes(&self, driver: &Driver, ahead: Vec2) -> f32 {
        self.across(driver.beside(self.at).map_or(ahead, |(_, way)| way))
    }
}

/// The free metres before a body that stands in the way; `None` when the car gets past it. `track` is where the car will be from now
/// on, every [`STEP`] metres, and straight on after the last of them. Of one place alone it is all that stands before the nose.
pub(super) fn free_before(track: &[Pose], own: Vec3, body: &Body) -> Option<f32> {
    let wide = |h: Vec3| Vec2::new(if body.walks { h.x } else { h.x.max(0.9) }, h.z);
    let theirs = (body.at, left(forward(body.yaw)), forward(body.yaw), wide(body.half));
    let on = track.iter().enumerate().find_map(|(n, pose)| {
        let (ahead, d) = (forward(pose.yaw), body.at - pose.at);
        let (half, deep) = body.reach(ahead);
        let along = d.dot(ahead);
        // The corners of one that drives by on a bend are gone in time, but not those of one that stands.
        let beside = d.perp_dot(ahead).abs() >= own.x + half + BESIDE;
        if along <= 0.0 || beside && !body.stands {
            return None;
        }
        let free = along - own.z - deep;
        if n + 1 == track.len() && !beside {
            return Some(n as f32 * STEP + free);
        }
        let ours = (pose.at, left(ahead), ahead, Vec2::new(own.x + BESIDE, own.z));
        rects(ours, theirs).map(|_| n as f32 * STEP + free.max(0.0))
    });
    // Somebody on foot takes a step at any moment: for them the way the nose points counts as well.
    let nose = if body.walks && track.len() > 1 { free_before(&track[..1], own, body) } else { None };
    on.into_iter().chain(nose).min_by(f32::total_cmp)
}

/// How far a car has to turn to stand along its lane, + to the left.
pub(super) fn astray(driver: &Driver, pose: Pose) -> Option<f32> {
    driver.beside(pose.at).map(|(_, way)| turn(pose.yaw, heading(way)))
}

/// The same when it is in its lane but its nose stands out of that before somebody who is in another one: there is nobody to wait
/// for, and nothing to go round.
pub(super) fn askew(driver: &Driver, pose: Pose, own: Vec3, body: &Body) -> Option<f32> {
    let turned = astray(driver, pose)?;
    let (off, way) = driver.beside(body.at)?;
    (driver.beside(pose.at)?.0 < 1.5 && (0.1..1.2).contains(&turned.abs()) && off > own.x + body.reach(way).0 + BESIDE).then_some(turned)
}

/// Whether it stands beyond the end of its line, and that is not yet where it wants to get to: it came too fast for the last bend.
/// By its line it has arrived, and it would stand there for good.
pub(super) fn rolled_past(driver: &Driver, pose: Pose, to: Vec2) -> bool {
    let ends = driver.line.last().is_some_and(|end| end.distance(to) < 1.0);
    ends && pose.speed.abs() < 0.6 && driver.left(pose.at) < 2.4 && pose.at.distance(to) > THERE
}

/// So many metres of the way it came by it remembers.
const CAME: usize = 30;
/// The share of the lock that every car is sure to have: a heavy one turns far less than a small one.
const TURNS_AT_LEAST: f32 = 0.62;
/// So near a place it is there.
const THERE: f32 = 3.4;
/// It comes to stand this far before the end of a line.
const SHORT: f32 = 2.4;
/// How fast it drives out of there at most: that place was found for a car that drives gently.
pub(super) const OUT: f32 = 4.0;
/// The room it would like to have on its way out of somewhere, where there is any.
const SPARE: f32 = 0.4;

/// How far a ball as thick as this gets from a place in a direction, at most so far.
pub(super) trait Free: Fn(Vec2, Vec2, f32, f32) -> f32 {}
impl<F: Fn(Vec2, Vec2, f32, f32) -> f32> Free for F {}

/// Keeps where it came by, a place for every metre, the newest last. Whoever was set down somewhere else begins anew.
pub(super) fn came_by(came: &mut Vec<Pose>, now: Pose) {
    let far = came.last().map_or(f32::INFINITY, |last| last.at.distance(now.at));
    if far > 6.0 {
        came.clear();
    }
    if far > 1.0 {
        if came.len() == CAME {
            came.remove(0);
        }
        came.push(now);
    }
}

/// Whether a car that stands like this gets to a place forwards and touches nothing solid on the way, with so much to
/// `spare`.
pub(super) fn gets_there(pose: Pose, to: Vec2, own: Vec3, spare: f32, free: &impl Free) -> bool {
    let nose = own.z - own.x;
    let track = Driver::new(vec![pose.at, to]).track_of(Pose { speed: 0.0, ..pose }, 1.0, 40, TURNS_AT_LEAST);
    let there = track.iter().position(|p| p.at.distance(to) < THERE);
    there.is_some_and(|n| track[..n].iter().all(|p| free(p.at, forward(p.yaw), nose, own.x + spare) > nose - 0.05))
}

/// The way back on its own tracks, to the first place from where it gets to where it wants to.
pub(super) fn back_to(came: &[Pose], now: Pose, to: Vec2, own: Vec3, free: &impl Free) -> Option<Driver> {
    let was: Vec<_> = came.iter().rev().skip_while(|p| p.at.distance(now.at) < 1.0).collect();
    let first = |spare: f32| (1..was.len()).find(|n| gets_there(*was[*n], to, own, spare, free));
    let last = first(SPARE).or_else(|| first(0.0))?;
    let mut line = vec![now.at];
    line.extend(was[..=last].iter().map(|p| p.at));
    // It stops at that place, not before it.
    let end = was[last].at;
    line.push(end + (end - was[last - 1].at).normalize_or_zero() * SHORT);
    Some(Driver::new(line))
}

/// Whether it stands at the end of its way back.
pub(super) fn is_back(way: &Driver, pose: Pose) -> bool {
    way.left(pose.at) < SHORT + 1.0 && pose.speed.abs() < 0.5
}

/// How a car stands for somebody who goes backwards.
pub(super) fn rear(pose: Pose) -> Pose {
    Pose { yaw: pose.yaw + std::f32::consts::PI, speed: -pose.speed, ..pose }
}

/// The pedals that take a car backwards along a line. `gap` is what is free behind it.
pub(super) fn backwards(way: &mut Driver, pose: Pose, gap: f32, dt: f32) -> Feet {
    let feet = way.step(rear(pose), 2.2, gap, true, dt);
    Feet { drive: -feet.drive, steer: -feet.steer, ..feet }
}

/// From a place to the nearest one on a way.
pub(super) fn to_way(line: &[Vec2], at: Vec2) -> Vec2 {
    let legs = line.windows(2).map(|p| {
        let way = p[1] - p[0];
        let along = ((at - p[0]).dot(way) / way.length_squared().max(0.01)).clamp(0.0, 1.0);
        p[0] + way * along - at
    });
    legs.min_by(|a, b| a.length_squared().total_cmp(&b.length_squared())).unwrap_or(Vec2::ZERO)
}

/// On which side to get past a lamp or a tree that the nose is against, when there is room on both: where its way is, seen from
/// there, and only when that is straight on where it wants to get to. 1 is left.
pub(super) fn way_past(line: &[Vec2], nose: Vec2, ahead: Vec2, to: Vec2) -> f32 {
    let aside = to_way(line, nose).dot(left(ahead));
    let aside = if aside.abs() < 0.5 { (to - nose).dot(left(ahead)) } else { aside };
    if aside < 0.0 { -1.0 } else { 1.0 }
}

/// Whether there is an end to going round somebody: they have walked off from where they stood. Who still aims beside them follows
/// them into the other lane.
pub(super) fn walked_off(stood: Vec2, at: Vec2) -> bool {
    stood.distance(at) > 1.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        car::{Car, Model, Pedals, STEP as TICK},
        collide::World,
    };
    use std::path::Path;

    /// A frame of the plays.
    const FRAME: f32 = 1.0 / 30.0;
    const SUV: Vec3 = Vec3::new(1.16, 0.9, 2.38);
    const OTHER: Vec3 = Vec3::new(0.95, 0.7, 2.43);

    /// A real car that is driven by the keys.
    struct Rides {
        car: Car,
        model: Model,
        owed: f32,
        gas: f32,
    }
    impl Rides {
        fn new(id: &str, at: Vec2, way: Vec2, speed: f32) -> Rides {
            let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
            let model = Model::read(&crate::game::car_file(&assets, id, "json")).unwrap();
            let mut car = Car::new(Vec3::new(at.x, 0.0, at.y), heading(way));
            car.velocity = way.normalize() * speed;
            Rides { car, model, owed: 0.0, gas: 0.0 }
        }
        fn pose(&self) -> Pose {
            Pose { at: Vec2::new(self.car.position.x, self.car.position.z), yaw: self.car.yaw, speed: self.car.speed() }
        }
        fn frame(&mut self, drive: f32, steer: f32) {
            let speed = self.car.speed();
            let side = key(&mut self.owed, steer, speed, self.car.steer, FRAME);
            self.gas = (self.gas + drive).clamp(-1.0, 1.0);
            let drive = if self.gas.abs() >= 0.5 { self.gas.signum() } else { 0.0 };
            self.gas -= drive;
            let world = World::default();
            for _ in 0..(FRAME / TICK).round() as usize {
                self.car.drive(&self.model, Pedals { drive, steer: -side, handbrake: false }, TICK);
                self.car.collide(&self.model, &world);
                self.car.settle(&self.model, &world, TICK);
            }
        }
    }

    #[test]
    fn a_car_beside_its_lane_is_back_in_it_after_a_few_metres_and_stays_there() {
        for (id, pull) in [("halden_suv", 0.0), ("mote_hatch", 0.0), ("tolvan_box", 0.0), ("halden_suv", 0.15), ("vireo_coupe", -0.15)] {
            let mut driver = Driver::new(vec![Vec2::ZERO, Vec2::new(0.0, 400.0)]);
            let mut car = Rides::new(id, Vec2::new(4.6, 0.0), Vec2::Y, 3.0);
            car.car.worn.pull = pull;
            let (mut soon, mut late) = (f32::INFINITY, 0.0f32);
            for _ in 0..12 * 30 {
                let pose = car.pose();
                let feet = driver.step(pose, 12.0, 99.0, false, FRAME);
                car.frame(feet.drive, feet.steer);
                if pose.at.y < 17.0 {
                    soon = pose.at.x;
                } else if pose.at.y > 60.0 {
                    late = late.max(pose.at.x.abs());
                }
            }
            assert!(car.pose().at.y > 80.0 && soon < 1.6, "{id}, {pull}: still {soon} m beside its lane after 17 m");
            assert!(late < 0.5, "{id}, {pull}: {late} m beside its lane later");
        }
    }

    /// South to north along the lane of the play `end-keys` where it was held up, x 275.1, and the other lane at x 272.1.
    fn street() -> Driver {
        Driver::new(vec![Vec2::new(275.1, -211.0), Vec2::new(275.1, -296.0)])
    }
    fn at(x: f32, z: f32, way: Vec2, speed: f32) -> Pose {
        Pose { at: Vec2::new(x, z), yaw: heading(way), speed }
    }
    fn car(x: f32, z: f32, way: Vec2) -> Body {
        Body { at: Vec2::new(x, z), yaw: heading(way), half: OTHER, walks: false, stands: false }
    }
    fn on_foot(at: Vec2) -> Body {
        Body { at, yaw: 0.0, half: Vec3::splat(0.3), walks: true, stands: false }
    }
    fn free(pose: Pose, body: &Body) -> Option<f32> {
        free_before(&street().track(pose, STEP, STEPS), SUV, body)
    }

    #[test]
    fn a_car_in_its_own_lane_beside_a_slanted_nose_is_not_in_the_way() {
        let slants = at(275.4, -219.0, Vec2::new(-0.3, -0.95), 0.0);
        let comes = car(272.1, -225.5, Vec2::Y);
        assert!(free_before(&[slants], SUV, &comes).is_some(), "along the nose it is");
        assert_eq!(free(slants, &comes), None);
        assert_eq!(free(at(275.1, -215.0, Vec2::NEG_Y, 7.0), &comes), None, "nor for one that stands straight");
    }

    #[test]
    fn a_car_that_really_stands_in_the_way_still_counts() {
        let near = |a: Option<f32>, b: f32| a.is_some_and(|a| (a - b).abs() < 0.6);
        // Straight ahead it is the same as ever, however far.
        for far in [5.0, 9.0, 22.0, 60.0] {
            let pose = at(275.1, -215.0, Vec2::NEG_Y, 7.0);
            let before = car(275.6, -215.0 - far, Vec2::NEG_Y);
            assert!(near(free(pose, &before), far - SUV.z - OTHER.x), "{far}: {:?}", free(pose, &before));
        }
        // In its lane, though the nose points beside it.
        let slants = at(275.4, -219.0, Vec2::new(-0.37, -0.93), 0.0);
        assert!(near(free(slants, &car(275.1, -229.0, Vec2::NEG_Y)), 6.7));
        // In the other lane, but so near that the corner of the nose does not get past.
        assert!(free(at(274.3, -219.0, Vec2::new(-0.5, -0.87), 4.0), &car(272.1, -225.5, Vec2::Y)).is_some());
        // Across the street, half in either lane.
        assert!(free(at(275.1, -215.0, Vec2::NEG_Y, 7.0), &car(273.8, -227.0, Vec2::X)).is_some());
    }

    #[test]
    fn for_somebody_on_foot_one_brakes_as_ever() {
        let walker = |x: f32, z: f32| on_foot(Vec2::new(x, z));
        let slants = at(275.4, -219.0, Vec2::new(-0.37, -0.93), 0.0);
        assert!(free(slants, &walker(275.6, -227.0)).is_some(), "in the lane");
        assert!(free(slants, &walker(272.8, -225.5)).is_some(), "before the nose");
        assert!(free(at(275.1, -215.0, Vec2::NEG_Y, 7.0), &walker(276.5, -222.0)).is_some(), "at its edge");
        assert_eq!(free(at(275.1, -215.0, Vec2::NEG_Y, 7.0), &walker(277.4, -222.0)), None, "on the pavement");
    }

    #[test]
    fn a_nose_that_stands_out_of_its_lane_goes_back_into_it() {
        let mut ours = Rides::new("halden_suv", Vec2::new(274.5, -214.6), Vec2::new(-0.35, -0.94), 0.0);
        let stands = car(272.1, -219.7, Vec2::Y);
        assert!(free(ours.pose(), &stands).is_some_and(|f| f < 3.0), "{:?}", free(ours.pose(), &stands));
        let street = street();
        let turned = askew(&street, ours.pose(), SUV, &stands).expect("that one is in the other lane");
        for _ in 0..48 {
            ours.frame(-0.7, -turned.signum());
        }
        assert!(free(ours.pose(), &stands).is_none(), "{:?}", ours.pose());
        // A queue in its own lane is one, however it stands itself.
        let slants = at(274.5, -214.6, Vec2::new(-0.35, -0.94), 0.0);
        assert_eq!(askew(&street, slants, SUV, &car(275.1, -221.0, Vec2::NEG_Y)), None);
        assert_eq!(askew(&street, at(275.1, -214.6, Vec2::NEG_Y, 0.0), SUV, &stands), None, "it stands straight");
        let far = at(269.0, -214.6, Vec2::new(0.35, -0.94), 0.0);
        assert_eq!(askew(&street, far, SUV, &stands), None, "the queue is between it and its lane");
    }

    #[test]
    fn a_car_that_was_pushed_askew_is_in_the_way_with_its_corner() {
        // As in the play `end-the-milk-round-record`: its middle is beside the lane, and one after the other hits its back.
        let east = Driver::new(vec![Vec2::new(250.0, -301.7), Vec2::new(400.0, -301.7)]);
        let pose = at(275.0, -301.7, Vec2::X, 9.0);
        let mut sedan = car(294.2, -298.9, Vec2::new(-0.93, -0.37));
        let free = |body: &Body| free_before(&east.track(pose, STEP, STEPS), SUV, body);
        assert_eq!(free(&sedan), None, "one that drives by is gone in time");
        sedan.stands = true;
        assert!(free(&sedan).is_some_and(|f| (12.0..17.0).contains(&f)), "{:?}", free(&sedan));
        assert!((1.6..2.0).contains(&sedan.across(Vec2::X)) && (sedan.across(forward(sedan.yaw)) - OTHER.x).abs() < 0.01);
        let kerb = Body { stands: true, ..car(294.2, -298.9, Vec2::X) };
        assert_eq!(free(&kerb), None, "at the kerb it is in nobody's way");
    }

    #[test]
    fn who_comes_too_fast_for_the_last_bend_still_gets_there() {
        // As in the play `main-10-quiet-exit`: along the street, and into the yard on the right.
        let to = Vec2::new(221.0, 119.0);
        let mut driver = Driver::new(vec![Vec2::new(256.0, 128.1), Vec2::new(221.0, 128.1), to]);
        let mut ours = Rides::new("halden_suv", Vec2::new(208.9, 118.3), Vec2::new(0.3, -0.95), 0.0);
        let feet = driver.step(ours.pose(), 14.0, 99.0, true, FRAME);
        assert!(feet.drive <= 0.0 && rolled_past(&driver, ours.pose(), to));
        driver = Driver::new(vec![ours.pose().at, to]);
        assert!(!rolled_past(&driver, ours.pose(), to), "and now it is on its way");
        for _ in 0..20 * 30 {
            if ours.pose().at.distance(to) < 3.4 {
                return;
            }
            let feet = driver.step(ours.pose(), 5.0, 99.0, true, FRAME);
            ours.frame(feet.drive, feet.steer);
        }
        panic!("it is still at {}", ours.pose().at);
    }

    #[test]
    fn who_ends_up_behind_a_wall_goes_back_on_their_own_tracks() {
        // The same play, as it was with 16 m/s twelve metres before the place: these are the places in its log.
        let (low, high) = (Vec2::new(213.6, 113.3), Vec2::new(230.0, 116.5));
        let free = |from: Vec2, way: Vec2, far: f32, thick: f32| {
            let hits = |far: &f32| {
                let at = from + way * *far;
                at.distance(at.clamp(low, high)) < thick
            };
            (0..=(far / 0.1).ceil() as usize).map(|n| (n as f32 * 0.1).min(far)).find(hits).unwrap_or(far)
        };
        let clear = |pose: Pose| free(pose.at, forward(pose.yaw), SUV.z - SUV.x, SUV.x) > SUV.z - SUV.x - 0.05;
        let to = Vec2::new(221.0, 119.0);
        // Between them the bends that a car makes, not corners.
        let places = [(232.0, 128.0), (216.0, 128.0), (210.5, 127.0), (208.8, 125.5), (208.0, 122.0), (208.2, 118.5)].map(Vec2::from);
        let on = |n: usize, t: f32| {
            let [a, b, c, d] = [n.max(1) - 1, n, n + 1, (n + 2).min(places.len() - 1)].map(|i| places[i]);
            b + ((c - a) + ((2.0 * a - 5.0 * b + 4.0 * c - d) + (3.0 * b - a - 3.0 * c + d) * t) * t) * t * 0.5
        };
        let mut came = Vec::new();
        for (n, t) in (0..places.len() - 1).flat_map(|n| (0..100).map(move |t| (n, t as f32 * 0.01))) {
            let p = on(n, t);
            came_by(&mut came, at(p.x, p.y, on(n, t + 0.01) - p, 5.0));
        }
        let mut ours = Rides::new("halden_suv", Vec2::new(208.2, 118.5), Vec2::new(0.3, -0.95), 0.0);
        let stood = ours.pose();
        assert!(clear(stood) && !gets_there(stood, to, SUV, 0.0, &free), "from {stood:?} the house is in the way");
        let mut back = back_to(&came, stood, to, SUV, &free).expect("there is a place on its way from where it gets there");
        let mut frames = 0;
        while !is_back(&back, ours.pose()) {
            let feet = backwards(&mut back, ours.pose(), 99.0, FRAME);
            ours.frame(feet.drive, feet.steer);
            let off = to_way(&back.line, ours.pose().at).length();
            // It slid round that bend, which is tighter than it turns at a walk.
            assert!(clear(ours.pose()) && off < 1.8, "{off} m beside its tracks at {:?}", ours.pose());
            frames += 1;
            assert!(frames < 15 * 30, "it is still on its way back at {:?}", ours.pose());
        }
        let mut driver = Driver::new(vec![ours.pose().at, to]);
        for _ in 0..15 * 30 {
            if ours.pose().at.distance(to) < THERE {
                return;
            }
            let feet = driver.step(ours.pose(), OUT, 99.0, true, FRAME);
            ours.frame(feet.drive, feet.steer);
            assert!(clear(ours.pose()), "against the house at {:?}", ours.pose());
        }
        panic!("it is still at {:?}", ours.pose());
    }

    #[test]
    fn who_goes_back_stops_for_whoever_is_behind_them() {
        let mut ours = Rides::new("halden_suv", Vec2::ZERO, Vec2::Y, 0.0);
        let mut back = Driver::new((0..20).map(|n| Vec2::new(0.0, -(n as f32))).collect());
        let behind = on_foot(Vec2::new(0.3, -9.0));
        for _ in 0..8 * 30 {
            let gap = free_before(&back.track(rear(ours.pose()), STEP, STEPS), SUV, &behind).unwrap_or(99.0);
            let feet = backwards(&mut back, ours.pose(), gap, FRAME);
            ours.frame(feet.drive, feet.steer);
        }
        let z = ours.pose().at.y;
        assert!((-9.0 + SUV.z + 1.0..-2.0).contains(&z), "it stands at {z}");
    }

    #[test]
    fn it_forgets_its_tracks_when_it_is_set_down_somewhere_else() {
        let mut came = Vec::new();
        for n in 0..200 {
            came_by(&mut came, at(0.0, n as f32 * 0.4, Vec2::Y, 5.0));
        }
        assert!(came.len() == CAME && came[0].at.y > 40.0, "{} places", came.len());
        came_by(&mut came, at(90.0, 0.0, Vec2::Y, 5.0));
        assert_eq!(came.len(), 1);
    }

    #[test]
    fn past_a_lamp_it_goes_on_the_side_its_lane_is_on() {
        let line = [Vec2::new(275.1, -211.0), Vec2::new(275.1, -301.7), Vec2::new(392.0, -301.7)];
        let ahead = Vec2::new(-0.24, -0.97);
        assert_eq!(way_past(&line, Vec2::new(276.3, -224.9), ahead, line[2]), 1.0, "from the pavement on the right");
        assert_eq!(way_past(&line, Vec2::new(271.5, -224.9), Vec2::NEG_Y, line[2]), -1.0, "from the one on the left");
        assert_eq!(way_past(&line, Vec2::new(275.2, -224.9), Vec2::NEG_Y, line[2]), -1.0, "and in its lane where it wants to get to");
    }

    #[test]
    fn nobody_follows_a_walker_into_the_other_lane() {
        // They stand before the car, and walk off to its left, the side on which it goes round them.
        let line = vec![Vec2::ZERO, Vec2::new(0.0, 200.0)];
        let (mut driver, mut ours) = (Driver::new(line), Rides::new("halden_suv", Vec2::ZERO, Vec2::Y, 0.0));
        let stood = Vec2::new(-0.2, 6.0);
        let (mut walker, mut round, mut most) = (stood, true, 0.0f32);
        for n in 0..8 * 30 {
            if n > 15 {
                walker.x += 1.4 * FRAME;
            }
            let pose = ours.pose();
            round &= !walked_off(stood, walker);
            let feet = if round {
                let ahead = forward(pose.yaw);
                driver.at(pose, walker + left(ahead) * (0.3 + SUV.x + 0.9) + ahead * 1.5, 4.0, FRAME)
            } else {
                let gap = free_before(&driver.track(pose, STEP, STEPS), SUV, &on_foot(walker)).unwrap_or(99.0);
                driver.step(pose, 9.0, gap, false, FRAME)
            };
            ours.frame(feet.drive, feet.steer);
            most = most.max(ours.pose().at.x);
        }
        assert!(!walked_off(stood, stood + Vec2::new(0.5, 0.0)), "who only shifts their feet is still there");
        assert!(most < 1.9 && ours.pose().at.y > 15.0, "{most} m out of its lane, and at {}", ours.pose().at);
    }
}
