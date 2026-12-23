//! Where a soldier hides, and where they lean out to shoot.

use crate::{Plan, ahead, nav, right, yaw_of};
use glam::{Vec2, Vec3};
use oc_city::collide::World;

/// The height that has to be behind something, and the one that has to see over it or past it.
const LOW: f32 = 0.7;
const HIGH: f32 = 1.35;
const LEAN: f32 = 1.0;
/// So near is right in front of somebody.
const FACE: f32 = 5.0;
/// From this height on nobody shoots over a vehicle.
pub const TALL: f32 = 1.8;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub hide: Vec2,
    pub peek: Vec2,
}

/// Whether a shot from `a` comes to the enemy: nothing solid is between, and none of `cars`.
fn open(world: &World, cars: &[Plan], a: Vec3, b: Vec3) -> bool {
    let way = b - a;
    let far = way.length();
    let (p, q) = (crate::flat(a), crate::flat(b));
    let car = cars.iter().any(|c| c.cuts(p, q, 0.0) && !c.holds(q, 0.4));
    !car && (far < 0.3 || world.sweep(a, way / far, far, 0.05) >= far - 0.4)
}

/// Whether one who stands at `at`, as high as `feet` says, can shoot at an enemy whose feet are at `enemy`: past walls and `cars`.
pub fn sees(world: &World, cars: &[Plan], feet: Vec3, at: Vec2, enemy: Vec3) -> bool {
    open(world, cars, Vec3::new(at.x, feet.y + HIGH, at.y), enemy + Vec3::Y * 1.2)
}

/// Whether a shot at an enemy would go into something right in front of the one who fires it: one of the `tall` vehicles, or with
/// `walls` also anything else that is solid.
pub fn in_face(world: &World, tall: &[Plan], feet: Vec3, enemy: Vec3, walls: bool) -> bool {
    let from = feet + Vec3::Y * HIGH;
    let way = enemy + Vec3::Y * 1.2 - from;
    let far = way.length().min(FACE);
    let way = way.normalize_or_zero();
    let (p, q) = (crate::flat(from), crate::flat(from + way * far));
    tall.iter().any(|c| c.cuts(p, q, 0.0) && !c.holds(crate::flat(enemy), 0.4))
        || walls && far > 0.3 && world.sweep(from, way, far, 0.05) < far - 0.01
}

/// The nearest cover from an enemy (feet at `enemy`) within `reach` of a soldier whose feet are at `feet`. `taken` are the places of the others.
/// One can shoot over a bonnet, but not over those of the `cars` that are `tall`: there they lean out at the corner.
pub fn find(world: &World, cars: &[Plan], tall: &[Plan], feet: Vec3, enemy: Vec3, reach: f32, taken: &[Vec2]) -> Option<Spot> {
    let me = crate::flat(feet);
    let foe = crate::flat(enemy);
    let near: Vec<Plan> = cars.iter().copied().filter(|c| c.at.distance(me) < reach + 5.0).collect();
    let beside = near.iter().flat_map(|c| {
        let (side, front) = (right(c.yaw) * (c.half.x + 0.6), ahead(c.yaw) * c.half.y);
        [side + front * 0.6, side - front * 0.6, -side + front * 0.6, -side - front * 0.6].map(|q| c.at + q)
    });
    let tall: Vec<Plan> = tall.iter().copied().filter(|c| c.at.distance(me) < reach + 5.0).collect();
    let corners = tall.iter().flat_map(|c| {
        let along = (right(c.yaw) * (c.half.x + 0.6), ahead(c.yaw) * (c.half.y - 0.1));
        let behind = (right(c.yaw) * (c.half.x - 0.1), ahead(c.yaw) * (c.half.y + 0.6));
        [along, behind].into_iter().flat_map(|(a, b)| [a + b, a - b, b - a, -a - b]).map(|q| c.at + q)
    });
    let ring = (0..48).map(|i| me + ahead(i as f32 * std::f32::consts::TAU / 16.0) * reach * [0.3, 0.6, 0.9][i / 16]);
    let mut spots: Vec<Vec2> =
        beside.chain(corners).chain(ring).chain([me]).filter(|q| q.distance(me) <= reach && q.distance(foe) > 8.0).collect();
    // The nearest first, and rather towards the enemy than away.
    let cost = |q: &Vec2| q.distance(me) + 0.4 * q.distance(foe);
    spots.sort_by(|a, b| cost(a).total_cmp(&cost(b)));
    let up = |q: Vec2, h: f32| Vec3::new(q.x, feet.y + h, q.y);
    let chest = enemy + Vec3::Y * 1.2;
    spots.into_iter().filter(|q| taken.iter().all(|t| t.distance(*q) > 1.1)).find_map(|hide| {
        if open(world, &near, up(hide, LOW), chest) || !nav::stands(world, feet.y, hide, &near) {
            return None;
        }
        let r = right(yaw_of(foe - hide)) * LEAN;
        if open(world, &tall, up(hide, HIGH), chest) {
            return Some(Spot { hide, peek: hide });
        }
        let peek =
            [hide + r, hide - r].into_iter().find(|q| nav::stands(world, feet.y, *q, &near) && open(world, &near, up(*q, HIGH), chest))?;
        Some(Spot { hide, peek })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use oc_city::collide::{Kind, Obb};

    #[test]
    fn they_hide_behind_a_low_wall_a_corner_or_a_car_and_can_shoot_from_there() {
        let solid = |at: Vec3, size: Vec3| World::from_boxes(vec![Obb::new(at, size, 0.0, 0.0, Kind::Solid)]);
        let bags = solid(Vec3::new(0.0, 0.5, 6.0), Vec3::new(6.0, 1.0, 0.8));
        let house = solid(Vec3::new(6.0, 3.0, 6.0), Vec3::new(8.0, 6.0, 4.0));
        let car = Plan { at: Vec2::new(-5.0, 4.0), yaw: 1.57, half: Vec2::new(1.0, 2.3) };
        let enemy = Vec3::new(0.0, 0.0, 40.0);
        for (world, cars, low) in [(bags, vec![], true), (house, vec![], false), (World::from_boxes(vec![]), vec![car], true)] {
            let s = find(&world, &cars, &[], Vec3::ZERO, enemy, 12.0, &[]).expect("some cover");
            assert_eq!(s.hide == s.peek, low, "{s:?}");
            assert!(s.hide.distance(s.peek) < 1.1 && s.hide.length() <= 12.0);
            // The next one takes another place.
            assert!(find(&world, &cars, &[], Vec3::ZERO, enemy, 12.0, &[s.hide]).is_none_or(|t| t.hide.distance(s.hide) > 1.0));
        }
        assert_eq!(find(&World::from_boxes(vec![]), &[], &[], Vec3::ZERO, enemy, 12.0, &[]), None);
    }

    #[test]
    fn behind_a_truck_they_lean_out_at_its_corner_and_do_not_shoot_over_it() {
        let world = World::from_boxes(vec![]);
        let enemy = Vec3::new(0.0, 0.0, 40.0);
        for yaw in [0.0, 1.57] {
            let truck = [Plan { at: Vec2::new(0.0, 6.0), yaw, half: Vec2::new(1.25, 3.65) }];
            let s = find(&world, &truck, &truck, Vec3::ZERO, enemy, 12.0, &[]).expect("a corner");
            assert!(s.hide != s.peek && sees(&world, &truck, Vec3::ZERO, s.peek, enemy), "{s:?}");
            assert!(!sees(&world, &truck, Vec3::ZERO, s.hide, enemy), "{s:?}");
        }
        let truck = [Plan { at: Vec2::new(0.0, 3.0), yaw: 1.57, half: Vec2::new(1.25, 3.65) }];
        assert!(in_face(&world, &truck, Vec3::ZERO, enemy, false) && !in_face(&world, &truck, Vec3::Z * -9.0, enemy, false));
        assert!(!in_face(&world, &truck, Vec3::ZERO, Vec3::Z * 3.0, false), "somebody at its wheel");
        let house = World::from_boxes(vec![Obb::new(Vec3::new(0.0, 3.0, 5.0), Vec3::new(8.0, 6.0, 4.0), 0.0, 0.0, Kind::Solid)]);
        assert!(in_face(&house, &[], Vec3::ZERO, enemy, true) && !in_face(&house, &[], Vec3::Z * -9.0, enemy, true));
    }
}
