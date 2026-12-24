//! A car on the cable of the tow truck: how it is dragged round the truck, and how it follows on the road.

use crate::{Plan, ahead, right, wrap, yaw_of};
use glam::Vec2;

/// Between the truck and what hangs on it.
pub const GAP: f32 = 0.9;
/// The winch pulls slower than what knocks somebody over.
pub const WINCH: f32 = 1.45;
/// Beside the truck it keeps this clear.
const CLEAR: f32 = 0.45;

/// Moves a car whose one end hangs at `hook`: the rest follows. `nose` says whether it is the front that hangs there.
pub fn follow(car: &Plan, hook: Vec2, nose: bool) -> Plan {
    let way = (hook - car.at).normalize_or(ahead(car.yaw));
    Plan { at: hook - way * car.half.y, yaw: if nose { yaw_of(way) } else { yaw_of(-way) }, half: car.half }
}

/// The end of a car.
pub fn end(car: &Plan, nose: bool) -> Vec2 {
    car.at + ahead(car.yaw) * if nose { car.half.y } else { -car.half.y }
}
/// Whether the front is nearer to `p` than the rear.
pub fn nose_first(car: &Plan, p: Vec2) -> bool {
    end(car, true).distance(p) <= end(car, false).distance(p)
}

/// Where the hanging end is behind the truck.
pub fn hook(truck: &Plan) -> Vec2 {
    truck.at - ahead(truck.yaw) * (truck.half.y + GAP)
}

/// Whether two cars are in each other's place, by more than a hand's breadth.
fn overlaps(a: &Plan, b: &Plan) -> bool {
    let corners = |p: &Plan, q: &Plan| {
        [(-1.0, -1.0), (-1.0, 1.0), (1.0, 1.0), (1.0, -1.0), (1.0, 0.0), (-1.0, 0.0)]
            .iter()
            .any(|(x, y)| q.holds(p.at + right(p.yaw) * p.half.x * *x + ahead(p.yaw) * p.half.y * *y, -0.05))
    };
    corners(a, b) || corners(b, a)
}

/// How a car gets from where it lies to a place behind the truck, on one `side` (1 right, -1 left): the points for the end that is
/// pulled. At the last one it lies behind the truck with its other end at the hook. `out`: first straight out to that side, from between
/// trees or parked cars, if it lies further ahead than the truck reaches.
fn way_round(truck: &Plan, car: &Plan, side: f32, out: bool) -> Vec<Vec2> {
    let world = |x: f32, y: f32| truck.at + right(truck.yaw) * x + ahead(truck.yaw) * y;
    let there = truck.local(car.at);
    let beside = (truck.half.x + car.half.x + CLEAR) * side;
    let length = car.half.y * 2.0;
    let (front, rear) = (truck.half.y + 1.0, -truck.half.y - GAP);
    let last = world(0.0, rear - length);
    // Out to the side before the bumper, not through it; then past the rear with its whole length before it swings in.
    let first = if there.y > front - 1.0 { front } else { there.y };
    let mut way = vec![world(beside, first), world(beside, rear - length - 0.8), last];
    if out && there.y > front {
        way.insert(0, world(beside, there.y));
    }
    way
}

/// A car on its way behind the truck.
#[derive(Clone, Debug, Default)]
pub struct Winch {
    pub way: Vec<Vec2>,
    /// The end that is pulled.
    pub nose: bool,
}
impl Winch {
    /// Which side to take: `free` says whether a car could be at a place.
    pub fn plan(truck: &Plan, car: &Plan, free: impl Fn(&Plan) -> bool) -> Option<Winch> {
        let there = truck.local(car.at);
        if there.y < -truck.half.y - GAP - car.half.y {
            // It lies behind the truck already: straight to the hook, or first straight out from between trees or parked cars.
            let out = truck.at + ahead(truck.yaw) * there.y;
            let ways = [Winch { way: vec![], nose: !nose_first(car, hook(truck)) }, Winch { way: vec![out], nose: nose_first(car, out) }];
            return ways.into_iter().find(|w| w.is_free(truck, car, &free));
        }
        let own = truck.local(car.at).x;
        let first = if own < 0.0 { -1.0 } else { 1.0 };
        [(first, false), (-first, false), (first, true), (-first, true)].into_iter().find_map(|(side, out)| {
            let way = way_round(truck, car, side, out);
            let nose = nose_first(car, way[0]);
            // Along the whole way, in steps of a metre.
            let (mut at, mut ghost, mut left) = (end(car, nose), *car, Winch { way: way.clone(), nose });
            for _ in 0..60 {
                if left.way.is_empty() {
                    return Some(Winch { way, nose });
                }
                at = left.step(at, 1.0);
                ghost = follow(&ghost, at, nose);
                if overlaps(&ghost, truck) || ghost.at.distance(car.at) > 1.0 && !free(&ghost) {
                    return None;
                }
            }
            None
        })
    }
    /// Whether nothing is in the way of a car that lies behind the truck, until it hangs there.
    fn is_free(&self, truck: &Plan, car: &Plan, free: impl Fn(&Plan) -> bool) -> bool {
        let fits = |p: &Plan| p.at.distance(car.at) <= 1.0 || free(p);
        let (mut at, mut ghost, mut left) = (end(car, self.nose), *car, self.clone());
        while !left.way.is_empty() {
            at = left.step(at, 1.0);
            ghost = follow(&ghost, at, self.nose);
            if !fits(&ghost) {
                return false;
            }
        }
        // Half a metre at a time, for no longer than any cable is.
        for _ in 0..90 {
            let (next, there) = settle(&ghost, truck, !self.nose, 0.5 / WINCH);
            ghost = next;
            if !fits(&ghost) {
                return false;
            }
            if there {
                return true;
            }
        }
        false
    }
    /// Pulls the end that is at `at` by `far` metres. Returns where it is then.
    pub fn step(&mut self, mut at: Vec2, mut far: f32) -> Vec2 {
        while let Some(to) = self.way.first() {
            let d = at.distance(*to);
            if d > far {
                return at + (*to - at) / d * far;
            }
            (at, far) = (*to, far - d);
            self.way.remove(0);
        }
        at
    }
}

/// Turns and moves `car` a little towards hanging straight behind the truck. Returns the new place and whether it is there.
pub fn settle(car: &Plan, truck: &Plan, nose: bool, dt: f32) -> (Plan, bool) {
    let yaw = if nose { truck.yaw } else { wrap(truck.yaw + std::f32::consts::PI) };
    let at = hook(truck) - ahead(truck.yaw) * car.half.y;
    let (way, turn) = (at - car.at, wrap(yaw - car.yaw));
    let (step, round) = (WINCH * dt, 0.6 * dt);
    let there = way.length() <= step && turn.abs() <= round;
    let at = car.at + way.clamp_length_max(step);
    (Plan { at, yaw: wrap(car.yaw + turn.clamp(-round, round)), half: car.half }, there)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TRUCK: Plan = Plan { at: Vec2::ZERO, yaw: 0.0, half: Vec2::new(1.18, 3.35) };

    #[test]
    fn a_wreck_is_pulled_round_the_truck_and_ends_behind_it() {
        for (x, y, yaw) in [(0.0, 9.0, 0.0), (-1.5, 8.0, 2.0), (2.0, 10.0, -1.6), (0.5, -9.0, 0.4), (3.5, 1.0, 0.0)] {
            let mut car = Plan { at: Vec2::new(-x, y), yaw, half: Vec2::new(0.95, 2.2) };
            let mut winch = Winch::plan(&TRUCK, &car, |_| true).unwrap();
            let (mut at, nose, mut seconds) = (end(&car, winch.nose), winch.nose, 0.0);
            while !winch.way.is_empty() {
                at = winch.step(at, WINCH * 0.1);
                car = follow(&car, at, nose);
                seconds += 0.1;
                assert!(!overlaps(&car, &TRUCK), "from ({x}, {y}): in the truck at {} after {seconds} s", car.at);
            }
            let mut there = false;
            while !there && seconds < 60.0 {
                (car, there) = settle(&car, &TRUCK, !nose, 0.1);
                seconds += 0.1;
            }
            assert!(there && seconds < 32.0, "{seconds} s");
            assert!(end(&car, !nose).distance(hook(&TRUCK)) < 0.05, "{car:?}");
        }
    }

    #[test]
    fn it_takes_the_side_that_is_free() {
        let car = Plan { at: Vec2::new(-0.5, 9.0), yaw: 0.0, half: Vec2::new(0.95, 2.2) };
        // To the right is where x falls.
        let round = |free: fn(&Plan) -> bool| Winch::plan(&TRUCK, &car, free).map(|w| w.way[0].x);
        assert!(round(|_| true).unwrap() < 0.0);
        assert!(round(|p| p.at.x > -1.8).unwrap() > 0.0);
        assert!(round(|p| p.at.x.abs() < 1.8).is_none());
    }

    /// The truck stood in the gap beside a wreck, and there was no room to pull that round it.
    #[test]
    fn a_car_between_two_trees_is_pulled_straight_out_but_not_through_the_truck() {
        let round = |y: f32| {
            let car = Plan { at: Vec2::new(-5.9, y), yaw: 0.0, half: Vec2::new(0.95, 2.2) };
            let trees = [y - 5.0, y + 5.0].map(|y| Vec2::new(-3.8, y));
            Winch::plan(&TRUCK, &car, |p| trees.iter().all(|t| !p.holds(*t, 0.35)))
        };
        let winch = round(8.5).unwrap();
        assert!(winch.way.len() == 4 && (winch.way[0].y - 8.5).abs() < 0.01, "{:?}", winch.way);
        assert!(round(0.0).is_none());
    }

    /// It was dragged through whatever stood between it and the hook.
    #[test]
    fn a_car_behind_the_truck_comes_out_between_the_trees_too_and_not_through_a_wall() {
        let car = Plan { at: Vec2::new(-9.0, -18.0), yaw: 1.4, half: Vec2::new(0.95, 2.2) };
        let ways = |free: &dyn Fn(&Plan) -> bool| Winch::plan(&TRUCK, &car, free).map(|w| w.way.len());
        assert_eq!(ways(&|_| true), Some(0));
        let trees = [-22.0, -14.0, -10.0].map(|y| Vec2::new(-4.5, y));
        assert_eq!(ways(&|p| trees.iter().all(|t| !p.holds(*t, 0.35))), Some(1));
        assert_eq!(ways(&|p| (p.at.x + 4.5).abs() > 1.0), None);
    }

    #[test]
    fn a_towed_car_follows_through_a_bend_with_its_wheels_behind_it() {
        let mut truck = TRUCK;
        let mut car = Plan { at: hook(&truck) - Vec2::Y * 2.2, yaw: 0.0, half: Vec2::new(0.95, 2.2) };
        for _ in 0..200 {
            truck.yaw += 0.1 / 8.0;
            truck.at += ahead(truck.yaw) * 0.1;
            car = follow(&car, hook(&truck), true);
            assert!(car.at.distance(hook(&truck)) < 2.21 && wrap(car.yaw - truck.yaw).abs() < 1.0);
            assert!(!overlaps(&car, &truck), "{car:?} {truck:?}");
        }
    }
}
