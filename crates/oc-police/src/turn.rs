//! Turning round in the road: forward and back at full lock until the car faces the other way. It looks before every bit of the way
//! with the whole car, so the tail does not swing into a parked car or into somebody on foot either.

use crate::{
    Plan, ahead,
    drive::{Order, TURN_RADIUS, stopping},
    park::reach,
    roads::Path,
    wrap,
};
use glam::Vec2;
use std::f32::consts::TAU;

/// It keeps this clear of everything, and less where it stands nearer to something already.
const CLEAR: f32 = 0.15;
const TIGHT: f32 = 0.05;
/// Half of somebody on foot.
const PERSON: f32 = 0.3;
/// No corner of the car gets further from the middle of the nearest lane: beyond that is the pavement.
const ROAD: f32 = 3.2;
const STEP: f32 = 0.25;
/// It looks this far ahead, and is content with this much free way.
const LOOK: f32 = 4.0;
const ENOUGH: f32 = 1.0;
/// With less it goes the other way.
const LITTLE: f32 = 0.3;
const FORWARD: f32 = 5.0;
const BACK: f32 = 3.5;
const GRIP: f32 = 6.5;
/// It faces the right way when no more than this is missing.
const DONE: f32 = 0.3;
/// After so many changes between forward and back, or seconds, it is no use here.
const LEGS: u32 = 8;
const SECONDS: f32 = 12.0;

/// What is around the car. `wall` tells whether a plan touches anything that never moves, or water.
pub struct Around<'a, W: Fn(&Plan) -> bool> {
    pub cars: Vec<Plan>,
    pub folk: Vec<Vec2>,
    /// All lanes near by, and the ways through a junction.
    pub lanes: Vec<&'a Path>,
    pub wall: W,
}
impl<W: Fn(&Plan) -> bool> Around<'_, W> {
    /// Whether `car` comes nearer than `clear` to anything.
    pub fn touches(&self, car: &Plan, clear: f32) -> bool {
        let grown = Plan { half: car.half + clear, ..*car };
        let person = |p: &Vec2| (grown.local(*p).abs() - grown.half).max(Vec2::ZERO).length() < PERSON + clear;
        self.cars.iter().any(|c| overlap(&grown, c)) || self.folk.iter().any(person) || (self.wall)(&grown)
    }
    /// How far the corner that is furthest out is beside the nearest lane.
    fn beside(&self, car: &Plan) -> f32 {
        if self.lanes.is_empty() {
            return 0.0;
        }
        let (long, wide) = (ahead(car.yaw) * car.half.y, crate::right(car.yaw) * car.half.x);
        let corners = [long + wide, long - wide, wide - long, -long - wide].map(|d| car.at + d);
        let nearer = |p: Vec2, best: f32, l: &Path| if l.may_reach(p, best) { best.min(l.nearest(p).1) } else { best };
        let off = |p: Vec2| self.lanes.iter().fold(f32::INFINITY, |best, l| nearer(p, best, l));
        corners.into_iter().map(off).fold(0.0, f32::max)
    }
    /// How far the car gets forward (1) or back (-1) on that curve, up to `reach` metres.
    fn free(&self, car: &Plan, curve: f32, way: f32, reach: f32) -> f32 {
        let clear = if self.touches(car, CLEAR) { TIGHT } else { CLEAR };
        // A car that stands on the pavement may come down from it.
        let edge = ROAD.max(self.beside(car) + 0.05);
        let (mut there, mut gone) = (*car, 0.0);
        while gone < reach {
            let turned = there.yaw + curve * way * STEP;
            there.at += ahead((there.yaw + turned) * 0.5) * way * STEP;
            there.yaw = turned;
            if self.touches(&there, clear) || self.beside(&there) > edge {
                return gone;
            }
            gone += STEP;
        }
        reach
    }
    /// The first of these curves that is free for `enough` metres, or else the freest: how far, and which.
    fn freest(&self, car: &Plan, curves: &[f32], way: f32, reach: f32, enough: f32) -> (f32, f32) {
        let mut best = (-1.0, 0.0);
        for curve in curves {
            let free = self.free(car, *curve, way, reach);
            if free > best.0 + 0.3 {
                best = (free, *curve);
            }
            if best.0 >= enough {
                break;
            }
        }
        best
    }
}

/// Whether two cars stand in each other.
pub(crate) fn overlap(a: &Plan, b: &Plan) -> bool {
    let apart = |a: &Plan, b: &Plan| a.local(b.at).abs().cmpge(a.half + reach(b, a.yaw)).any();
    !apart(a, b) && !apart(b, a)
}

/// A turn that has begun.
#[derive(Clone, Copy, Debug)]
pub struct Turn {
    /// 1 to the left, -1 to the right.
    side: f32,
    back: bool,
    legs: u32,
    seconds: f32,
}
impl Turn {
    /// Begins to turn towards `target`, on the side where there is more room.
    pub fn new<W: Fn(&Plan) -> bool>(car: &Plan, target: f32, around: &Around<W>) -> Turn {
        let worth = |side: f32| around.free(car, side / TURN_RADIUS, 1.0, 12.0) - 3.0 * missing(car.yaw, target, side);
        Turn { side: if worth(1.0) >= worth(-1.0) { 1.0 } else { -1.0 }, back: false, legs: 0, seconds: 0.0 }
    }
    /// The other way: something was in the way after all.
    pub fn touched(&mut self) {
        (self.back, self.legs) = (!self.back, self.legs + 1);
    }
    /// What to do this frame. `None`: it faces the right way, or it does not work here.
    pub fn step<W: Fn(&Plan) -> bool>(&mut self, car: &Plan, speed: f32, target: f32, around: &Around<W>, dt: f32) -> Option<Order> {
        self.seconds += dt;
        if wrap(target - car.yaw).abs() < DONE || self.legs > LEGS || self.seconds > SECONDS {
            // While it still rolls backwards, nobody but this looks behind it.
            return (speed < -LITTLE).then(Order::default);
        }
        if speed > FORWARD + 0.3 {
            // It brakes first, and leans to that side if it can.
            let lean = self.side * (GRIP / (speed * speed)).min(1.0 / TURN_RADIUS);
            let needs = speed * speed / 14.0 + 1.0;
            return Some(Order { speed: FORWARD, curve: around.freest(car, &[lean, 0.0, -lean], 1.0, needs, needs).1 });
        }
        let way = if self.back { -1.0 } else { 1.0 };
        let lock = self.side * way / TURN_RADIUS;
        let (free, curve) = around.freest(car, &[lock, lock * 0.5, lock * 0.2, 0.0], way, LOOK, ENOUGH);
        if free < LITTLE && speed.abs() < 0.4 {
            self.touched();
            return Some(Order { speed: 0.0, curve });
        }
        let pace = if self.back { BACK } else { FORWARD };
        Some(Order { speed: way * pace.min(stopping(free - 0.15 - 0.1 * speed.abs())), curve })
    }
}

/// How far it still is round to `target` on that side.
fn missing(yaw: f32, target: f32, side: f32) -> f32 {
    (side * (target - yaw)).rem_euclid(TAU)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drive::{Follower, roll};
    use std::f32::consts::FRAC_PI_2;

    const HALF: Vec2 = Vec2::new(1.158, 2.383);
    /// The two lanes, as far apart as in the city's long straight road. Traffic goes west in the first and east in the other.
    const WEST: f32 = -102.0;
    const EAST: f32 = -95.6;
    const DT: f32 = 1.0 / 30.0;

    fn parked(x: f32, z: f32) -> Plan {
        Plan { at: Vec2::new(x, z), yaw: FRAC_PI_2, half: HALF }
    }
    fn lane(z: f32) -> Path {
        Path::new([Vec2::new(-200.0, z), Vec2::new(100.0, z)])
    }
    /// Moves the car one step as ordered.
    fn moves(car: &mut Plan, speed: &mut f32, order: Order) {
        (car.at, car.yaw, *speed) = roll(car.at, car.yaw, *speed, order, DT);
    }

    #[test]
    fn it_turns_round_between_parked_cars_and_beside_somebody_on_foot_and_touches_nobody() {
        let lanes = [lane(WEST), lane(EAST)];
        for (i, speed) in (0..4).flat_map(|i| [3.0, 10.0, 17.0].map(|speed| (i, speed))) {
            // Both sides full of parked cars, so that it comes to be beside another part of the row each time.
            let from = Vec2::new(-60.0 - 1.5 * i as f32, WEST);
            let row = |z: f32| (0..14).map(move |k| parked(-30.0 - 6.0 * k as f32, z));
            for folk in [vec![], vec![Vec2::new(from.x - 14.0, EAST + 1.3)]] {
                let cars = row(WEST - 3.2).chain(row(EAST + 3.2)).collect();
                let around = Around { cars, folk, lanes: lanes.iter().collect(), wall: |_: &Plan| false };
                let (mut car, mut speed) = (Plan { at: from, yaw: -FRAC_PI_2, half: HALF }, speed);
                // Whom it is after has passed it.
                let mut go = Follower::default();
                go.set(Path::new([from, Vec2::new(60.0, WEST)]));
                let mut seconds = 0.0;
                while go.has_to_turn(car.yaw) {
                    let order = go.turn_round(&car, speed, &around, DT).unwrap_or_default();
                    moves(&mut car, &mut speed, order);
                    seconds += DT;
                    assert!(!around.touches(&car, 0.0), "touches something at {car:?} after {seconds} s");
                }
                assert!(seconds < 8.0 && wrap(car.yaw - FRAC_PI_2).abs() < 0.5, "{seconds} s, {car:?}");
                // And off it goes, along the lane it is in now. Whoever stands in that lane is for the look ahead, which is not here.
                let around = Around { folk: vec![], ..around };
                let z = if car.at.y > (WEST + EAST) * 0.5 { EAST } else { WEST };
                go.set(Path::new([car.at, Vec2::new(car.at.x + 1.0, z), Vec2::new(60.0, z)]));
                let start = car.at.x;
                for _ in 0..90 {
                    let order = go.steer(car.at, car.yaw, speed, 24.0, 0.0, 100.0, DT);
                    moves(&mut car, &mut speed, order);
                    assert!(!around.touches(&car, 0.0), "touches something at {car:?} on its way");
                }
                assert!(car.at.x > start + 15.0 && !go.has_to_turn(car.yaw), "from {start} to {car:?}");
            }
        }
    }

    #[test]
    fn where_it_is_too_narrow_it_soon_gives_up_and_touches_nothing_there_either() {
        // An alley with walls on both sides, half a metre wider than the car is long.
        let wall = |c: &Plan| (c.at.y - WEST).abs() + reach(c, FRAC_PI_2).x > 2.6;
        let around = Around { cars: vec![], folk: vec![], lanes: vec![], wall };
        let (mut car, mut speed) = (Plan { at: Vec2::new(0.0, WEST), yaw: -FRAC_PI_2, half: HALF }, 0.0);
        let mut go = Follower::default();
        go.set(Path::new([car.at, Vec2::new(60.0, WEST)]));
        let mut seconds = 0.0;
        while let Some(order) = go.turn_round(&car, speed, &around, DT) {
            moves(&mut car, &mut speed, order);
            seconds += DT;
            assert!(!around.touches(&car, 0.0), "in the wall at {car:?}");
        }
        assert!(seconds < SECONDS + 0.1 && !go.has_to_turn(car.yaw), "{seconds} s, and at once again");
    }
}
