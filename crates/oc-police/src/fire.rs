//! Who stands in the line of fire, and where to step for a clear one. Soldiers go by the same rule, with widths of their own.

use crate::{Plan, ahead, flat, yaw_of};
use glam::{Vec2, Vec3};

/// Everybody stays this far off the line at the gun; it widens as the shots scatter, but no further than the second.
const WIDE: (f32, f32) = (0.6, 3.5);
/// A shot that misses may still hit somebody this far behind the target.
const BEHIND: f32 = 22.0;
/// Whoever is this near to the target has hold of it, or is about to.
const HOLD: f32 = 2.5;
/// An order to shoot stands for half a second, and people walk on meanwhile.
const SOON: [f32; 3] = [0.0, 0.25, 0.5];
/// Of somebody on a roof or a bridge the line stays clear.
const STOREY: f32 = 2.5;
/// A step to the side, and how many of them at most.
const STEP: f32 = 1.4;
const STEPS: i32 = 7;
const NEAREST: f32 = 5.0;

/// Whether nobody of these is, or walks, in or near the line of fire from `a` to `b` or behind it. Each is a place and a velocity;
/// `cone` is how far a shot goes off in one metre.
pub fn clear(a: Vec3, b: Vec3, mut others: impl Iterator<Item = (Vec3, Vec2)>, cone: f32) -> bool {
    let way = flat(b) - flat(a);
    let far = way.length().max(0.01);
    let dir = way / far;
    others.all(|(at, velocity)| {
        SOON.iter().all(|t| {
            let p = flat(at) + velocity * *t;
            let d = p - flat(a);
            let along = d.dot(dir);
            let off = (at.y - a.y - (b.y - a.y) * along / far).abs() > STOREY;
            let wide = (WIDE.0 + along * cone).min(WIDE.1);
            off || along < 0.2 || along > far + BEHIND || (d - dir * along).length() > wide && p.distance(flat(b)) > HOLD
        })
    })
}

/// Whether a car whose roof is `high` metres over the ground at `ground` stops a shot from `a` to `b`: its metal does, and so do its
/// windows and roof, but not the air over the bonnet.
pub fn stops(car: &Plan, ground: f32, high: f32, a: Vec3, b: Vec3) -> bool {
    let (from, to) = (flat(a), flat(b));
    let t = ((car.at - from).dot(to - from) / from.distance_squared(to).max(0.01)).clamp(0.0, 1.0);
    let h = a.y + (b.y - a.y) * t - ground;
    let half = if h < high * 0.6 { car.half } else { car.half * Vec2::new(0.85, 0.55) };
    (0.2..high).contains(&h) && Plan { half, ..*car }.cuts(from, to, 0.0)
}

/// The nearest place to the side that is `good`, on a circle of `far` metres round the target. Half of the officers look on the
/// other side first.
pub fn aside(at: Vec2, target: Vec2, far: f32, other_side: bool, good: impl Fn(Vec2) -> bool) -> Option<Vec2> {
    let far = far.max(NEAREST);
    let step = STEP / far * if other_side { -1.0 } else { 1.0 };
    let from = yaw_of((at - target).normalize_or(Vec2::Y));
    (1..=STEPS).flat_map(|i| [i, -i]).map(|i| target + ahead(from + step * i as f32) * far).find(|q| good(*q))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nobody_fires_past_somebody_who_is_in_the_line_or_will_be() {
        let (gun, target) = (Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 0.0, 20.0));
        let free = |x: f32, y: f32, z: f32, going: Vec2| clear(gun, target, [(Vec3::new(x, y, z), going)].into_iter(), 0.06);
        let still = Vec2::ZERO;
        assert!(!free(0.0, 0.0, 10.0, still) && !free(1.0, 0.0, 10.0, still), "in it, and beside it as far as a shot goes off");
        assert!(free(1.6, 0.0, 10.0, still) && free(0.7, 0.0, 1.0, still) && free(0.0, 0.0, -2.0, still));
        assert!(!free(1.0, 0.0, 32.0, still) && free(4.0, 0.0, 32.0, still), "behind the target");
        assert!(!free(2.3, 0.0, 20.5, still), "has hold of the target");
        assert!(!free(2.5, 0.0, 10.0, Vec2::new(-4.3, 0.0)) && free(2.5, 0.0, 10.0, Vec2::new(4.3, 0.0)), "runs into it, or away");
        assert!(free(0.0, 4.0, 10.0, still), "on a roof");
    }

    #[test]
    fn a_shot_goes_over_the_bonnet_but_not_through_the_cabin_or_a_lorry() {
        let car = Plan { at: Vec2::new(0.0, 5.0), yaw: std::f32::consts::FRAC_PI_2, half: Vec2::new(1.1, 2.4) };
        let shot = |x: f32, high: f32| stops(&car, 0.0, high, Vec3::new(x, 1.4, 0.0), Vec3::new(x, 1.2, 20.0));
        assert!(shot(0.0, 1.7) && !shot(1.8, 1.7) && shot(1.8, 2.8) && !shot(3.0, 2.8));
    }

    #[test]
    fn whoever_steps_aside_goes_to_the_nearest_good_place() {
        let at = Vec2::new(0.0, 20.0);
        let near = aside(at, Vec2::ZERO, 20.0, false, |q| q.x.abs() > 2.0).unwrap();
        assert!((2.0..3.0).contains(&near.x.abs()) && (near.length() - 20.0).abs() < 0.01);
        let other = aside(at, Vec2::ZERO, 20.0, true, |q| q.x.abs() > 2.0).unwrap();
        assert!(other.x * near.x < 0.0, "they do not all go the same way");
        assert_eq!(aside(at, Vec2::ZERO, 20.0, false, |_| false), None);
    }
}
