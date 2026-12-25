//! A stretcher in the hands of whoever pushes it: ahead of them where there is room, else along a car or behind them, and never through
//! a car that stands there.

use crate::{Plan, ahead, wrap, yaw_of};
use glam::Vec2;
use std::f32::consts::TAU;

/// Half its width and length.
pub const HALF: Vec2 = Vec2::new(0.31, 1.0);
/// It rolls this far ahead of whoever pushes it.
pub const PUSHED: f32 = 1.45;
/// It may lean on a car this much: whoever walks in a narrow gap has no more room than they need.
pub const LEANS: f32 = 0.03;
/// Angles are tried in steps of this, and finer ones where it has to get out of a car's way: a narrow gap is easily missed.
const STEP: f32 = 0.04;
const FINE: f32 = 0.02;
/// It swings no further than this at once, so that it goes round whoever pushes it and not through them.
const TURN: f32 = 0.9;
/// A car pushes it aside no further than this at once.
const PUSH: f32 = 0.4;
/// It is let go no further than this.
const REACH: f32 = 2.5;

/// Where it is and which way its foot end points.
pub type Bed = (Vec2, f32);

fn plan(bed: Bed) -> Plan {
    Plan { at: bed.0, yaw: bed.1, half: HALF }
}
/// Whether it can stand like that among these cars.
pub fn fits(bed: Bed, cars: &[Plan]) -> bool {
    cars.iter().all(|c| plan(bed).out_of(c).length() <= LEANS)
}
/// As it is held out in this direction by somebody at `p`.
fn held(p: Vec2, yaw: f32) -> Bed {
    (p + ahead(yaw) * PUSHED, yaw)
}

/// How far to turn from `from` towards `to` without passing an angle that is not `free`. Where `from` is not free itself, the nearest
/// one that is comes first.
fn swing(from: f32, to: f32, free: impl Fn(f32) -> bool) -> Option<f32> {
    let mut start = from;
    if !free(from) {
        let side = if wrap(to - from) < 0.0 { -FINE } else { FINE };
        start = (1..=158).flat_map(|i| [side, -side].map(|s| from + s * i as f32)).find(|y| free(*y))?;
    }
    // How far it gets that way round, and whether all of it.
    let go = |turn: f32| {
        let steps = (turn.abs() / STEP).ceil().max(1.0) as u32;
        let part = |i: u32| turn * i as f32 / steps as f32;
        (1..=steps).find(|i| !free(start + part(*i))).map_or((turn, true), |i| (part(i - 1), false))
    };
    let short = wrap(to - start);
    let (mut turn, all) = go(short);
    if !all {
        let (long, all) = go(short - TAU.copysign(short));
        if all {
            turn = long;
        }
    }
    Some(wrap(start + turn.clamp(-TURN, TURN) - from))
}

/// Pushed out of the cars, the shortest way out of each. `None` if there is no room for it.
fn pushed_out(bed: Bed, cars: &[Plan]) -> Option<Bed> {
    let mut b = bed;
    for _ in 0..4 {
        for c in cars {
            let out = plan(b).out_of(c);
            let deep = out.length();
            if deep > LEANS {
                b.0 += out * ((deep - LEANS + 0.002) / deep);
            }
        }
    }
    (b.0.distance(bed.0) < PUSH && fits(b, cars)).then_some(b)
}

/// It comes out beside whoever takes it at `p`, as nearly in this direction as there is room.
pub fn beside(p: Vec2, yaw: f32, cars: &[Plan]) -> Option<Bed> {
    swing(yaw, yaw, |y| fits(held(p, y), cars)).map(|turn| held(p, yaw + turn))
}

/// The next place of a stretcher that somebody at `p` pushes along `way`. It gets there by the share `quick` of the way and turn that is
/// left, but no more than `most` metres.
pub fn roll(bed: Bed, p: Vec2, way: Vec2, quick: f32, most: f32, cars: &[Plan]) -> Bed {
    let arm = bed.0 - p;
    let far = arm.length();
    let from = yaw_of(arm.normalize_or(ahead(bed.1)));
    let turn = swing(from, yaw_of(way), |y| fits(held(p, y), cars));
    let goal = held(p, turn.map_or(yaw_of(way), |t| from + t));
    let towards = |to: Bed, share: f32| {
        let step = ((to.0 - bed.0) * share).clamp_length_max(most);
        pushed_out((bed.0 + step, bed.1 + wrap(to.1 - bed.1) * share), cars)
    };
    if turn.is_some_and(|t| t.abs() < TURN + 0.1)
        && let Some(next) = towards(goal, quick)
    {
        return next;
    }
    // No room to swing it: they pull it after them as it is.
    let pulled = (p + arm.clamp_length_max(PUSHED), bed.1);
    if let Some(next) = towards(pulled, 1.0).filter(|b| b.0.distance(p) < REACH) {
        return next;
    }
    // It waits there for a moment.
    if far < REACH && fits(bed, cars) { bed } else { goal }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nav::Walker;
    use glam::Vec3;
    use oc_city::collide::World;

    fn car(x: f32, z: f32, yaw: f32) -> Plan {
        Plan { at: Vec2::new(x, z), yaw, half: Vec2::new(1.0, 2.3) }
    }

    /// Somebody walks from one place to another with it. How deep it was in a car, how far it moved in one frame, how far it got from
    /// them, and the angle at the end between it and their way.
    fn pushes(cars: &[Plan], from: Vec2, to: Vec2, speed: f32) -> [f32; 4] {
        let world = World::from_boxes(vec![]);
        let dt = 1.0 / 30.0;
        let (mut p, mut velocity, mut me, mut seconds) = (from, Vec2::ZERO, Walker::default(), 0.0);
        let mut bed = held(p, yaw_of(to - p));
        let mut most = [0.0f32; 4];
        while p.distance(to) > 0.35 {
            seconds += dt;
            assert!(seconds < 30.0, "still at {p} on the way to {to}");
            let way = velocity.normalize_or((to - p).normalize());
            let quick = if speed > 2.0 { 14.0 } else { 6.0 } * dt;
            let next = roll(bed, p, way, quick, 6.0 * dt, cars);
            let deep = cars.iter().map(|c| plan(next).out_of(c).length()).fold(0.0, f32::max);
            for (m, now) in most.iter_mut().zip([deep, next.0.distance(bed.0), next.0.distance(p)]) {
                *m = m.max(now);
            }
            most[3] = wrap(next.1 - yaw_of(way)).abs();
            bed = next;
            velocity = me.way(&world, cars, Vec3::new(p.x, 0.0, p.y), to, 10.0 + f64::from(seconds), dt, &mut 1) * speed;
            p += velocity * dt;
        }
        most
    }

    #[test]
    fn it_goes_round_the_corners_of_a_car_and_not_through_them() {
        for speed in [1.55, 3.6] {
            for (from, to) in [(Vec2::new(-3.0, -0.5), Vec2::new(5.0, 0.3)), (Vec2::new(1.4, -6.0), Vec2::new(-6.0, 1.0))] {
                let [deep, leap, away, askew] = pushes(&[car(0.0, 0.0, 0.0)], from, to, speed);
                assert!(deep < 0.035 && leap < 0.6 && away < 2.0 && askew < 0.1, "{from} at {speed}: {deep} {leap} {away} {askew}");
            }
        }
    }

    /// Between parked cars there is hardly more room than it needs, and it is pulled through where it cannot be turned.
    #[test]
    fn it_gets_through_the_gap_between_two_parked_cars_with_whoever_has_it() {
        for speed in [1.55, 3.6] {
            for gap in [0.8, 1.0, 1.4] {
                let row = [-2.0, -1.0, 0.0, 1.0, 2.0].map(|i| car(0.0, i * (4.6 + gap), 0.0));
                let [deep, leap, away, _] = pushes(&row, Vec2::new(-4.0, 1.2), Vec2::new(6.0, 1.0), speed);
                assert!(deep < 0.035 && leap < 0.6 && away < 2.5, "{gap} m at {speed}: {deep} {leap} {away}");
            }
        }
    }

    #[test]
    fn it_comes_out_where_there_is_room_and_as_wanted_where_nothing_is_in_the_way() {
        let p = Vec2::new(1.6, 0.0);
        assert_eq!(beside(p, 0.5, &[]), Some(held(p, 0.5)));
        let cars = [car(0.0, 0.0, 0.0)];
        // Into the side of the car.
        let bed = beside(p, -1.4, &cars).unwrap();
        assert!(fits(bed, &cars) && !fits(held(p, -1.4), &cars) && bed.0.x > 1.2, "{bed:?}");
    }
}
