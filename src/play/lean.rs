//! The keys on two wheels. There they ask for a lean and not for a turn of the front wheels, and what they ask for sinks back to
//! upright as soon as they are up: the short presses that steer a car do nothing at first, and too much later.

use crate::play::Wagon;
use oc_missions::drive::Pose;
use oc_vehicles::G;

/// Below this speed the keys turn the bars, as in a car.
const LEANS: f32 = 3.0;
/// Seconds between a key and the turn that comes of it.
const LATE: f32 = 0.3;
/// What the driver takes its car to be, see `oc_missions::drive`.
const WHEELBASE: f32 = 2.6;

/// How a two-wheeler rides: the lean its rider asks for now, + to the left, and the one it has.
#[derive(Clone, Copy)]
pub(super) struct Leans {
    pub asked: f32,
    pub has: f32,
}

/// The lean with which it turns as a car does with so much of its full lock.
fn lean_for(steer: f32, speed: f32) -> f32 {
    let lock = 0.6 / (1.0 + (speed.abs() / 15.0).powf(1.5));
    let bend = (steer.clamp(-1.0, 1.0) * lock).tan() / WHEELBASE;
    (bend * speed * speed / G).atan().clamp(-0.5, 0.5)
}

/// Which key is down to come to that lean: 1 the left one, -1 the right one, 0 none.
fn key(want: f32, asked: f32) -> f32 {
    if want.abs() < 0.01 || asked * want.signum() >= want.abs() { 0.0 } else { want.signum() }
}

/// The key for what the driver wants of the wheel; `None` when it is no two-wheeler, or too slow to lean.
pub(super) fn steers(car: &Wagon, speed: f32, steer: f32) -> Option<f32> {
    let leans = car.leans.filter(|_| speed > LEANS)?;
    Some(key(lean_for(steer, speed), leans.asked))
}

/// Where its rider sees it point: as far round as it will be when a key does something. By its lean, as before each turn the front
/// wheel goes the other way for a moment, and whoever answers to that weaves from side to side.
pub(super) fn points(car: &Wagon, pose: Pose) -> Pose {
    car.leans.filter(|_| pose.speed > LEANS).map_or(pose, |l| turned(pose, l.has))
}
fn turned(pose: Pose, lean: f32) -> Pose {
    Pose { yaw: pose.yaw + lean.tan() * G / pose.speed.max(LEANS) * LATE, ..pose }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::prelude::*;
    use oc_city::collide::World;
    use oc_missions::drive::Driver;
    use oc_vehicles::{
        STEP,
        bike::{Bike, Ride},
        bikes::{BICYCLES, BIKES},
    };

    #[test]
    fn a_key_is_down_until_the_lean_is_asked_for() {
        assert_eq!(key(0.2, 0.0), 1.0);
        assert_eq!(key(0.2, 0.21), 0.0, "it sinks back by itself");
        assert_eq!(key(-0.2, 0.1), -1.0, "from one side to the other");
        assert_eq!(key(0.0, 0.3), 0.0);
        assert!(lean_for(0.5, 12.0) > lean_for(0.2, 12.0) && lean_for(-0.5, 12.0) < 0.0);
    }

    #[test]
    fn two_wheels_keep_to_the_middle_of_their_lane() {
        let world = World::default();
        // Along a street from two metres beside its lane, with what a frame knows and the keys it presses.
        for (spec, pace) in BIKES.iter().map(|b| (b, 12.0)).chain(BICYCLES.iter().map(|b| (b, 6.0))) {
            let mut bike = Bike::rolling(Vec3::new(2.0, 0.0, 0.0), 0.0, 5.0);
            let mut driver = Driver::new(vec![Vec2::ZERO, Vec2::new(0.0, 600.0)]);
            let mut worst = 0.0f32;
            for frame in 0..25 * 60 {
                let pose = Pose { at: Vec2::new(bike.at.x, bike.at.z), yaw: bike.yaw, speed: bike.speed() };
                let feet = driver.step(turned(pose, bike.lean), pace, 99.0, false, 1.0 / 60.0);
                let steer = key(lean_for(feet.steer, bike.speed()), bike.asked());
                for _ in 0..(1.0 / 60.0 / STEP).round() as usize {
                    bike.step(spec, Ride::from_pedals(feet.drive, steer, false, bike.speed()), 1.0, &world, STEP);
                }
                if frame > 10 * 60 {
                    worst = worst.max(bike.at.x.abs());
                }
            }
            assert!(bike.fall.is_none() && bike.at.z > 60.0, "{}: {} {:?}", spec.id, bike.at, bike.fall);
            assert!(worst < 0.4, "{}: {worst} m beside the lane", spec.id);
        }
    }
}
