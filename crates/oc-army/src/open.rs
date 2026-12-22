//! Driving where no road goes: across the open country round the city, round whatever stands there and in through its gates.

use glam::{IVec2, Vec2};
use oc_city::collide::World;
use std::{
    cmp::Reverse,
    collections::{BinaryHeap, HashMap},
};

const CELL: f32 = 5.0;
/// Free on both sides of the middle, and at these heights.
const WIDE: f32 = 2.0;
const HEIGHTS: (f32, f32) = (0.4, 1.6);
/// How far round it looks for a way, and how many cells at most.
const ROUND: f32 = 90.0;
const CELLS: usize = 6000;

fn free(world: &World, p: Vec2) -> bool {
    world.keep_wheels(p, WIDE).distance_squared(p) < 1e-4 && world.slide(p, WIDE, HEIGHTS.0, HEIGHTS.1).1.is_none()
}

/// Whether a vehicle gets straight from `a` to `b`. Where it stands now counts as free.
fn clear(world: &World, a: Vec2, b: Vec2) -> bool {
    let steps = (a.distance(b) / 2.5).ceil().max(1.0) as u32;
    (1..=steps).all(|i| free(world, a.lerp(b, i as f32 / steps as f32)))
}

/// The corners of a way from `from` to `to`, without `from`. If it cannot get there, to the place nearest to it.
pub fn across(world: &World, from: Vec2, to: Vec2) -> Vec<Vec2> {
    if clear(world, from, to) {
        return vec![to];
    }
    let place = |c: IVec2| from + c.as_vec2() * CELL;
    let (low, high) = (from.min(to) - ROUND, from.max(to) + ROUND);
    let mut came: HashMap<IVec2, (f32, IVec2)> = HashMap::from([(IVec2::ZERO, (0.0, IVec2::ZERO))]);
    let mut open = BinaryHeap::new();
    // Costs as whole centimetres, which order cleanly.
    let cm = |m: f32| (m * 100.0) as u32;
    open.push(Reverse((cm(from.distance(to)), 0, 0)));
    let (mut best, mut looked) = ((from.distance(to), IVec2::ZERO), 0);
    while let Some(Reverse((_, x, y))) = open.pop() {
        let c = IVec2::new(x, y);
        let (at, so_far) = (place(c), came[&c].0);
        let left = at.distance(to);
        if left < best.0 {
            best = (left, c);
        }
        looked += 1;
        if left < CELL || looked > CELLS {
            break;
        }
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
            let next = c + IVec2::new(dx, dy);
            let (q, cost) = (place(next), so_far + IVec2::new(dx, dy).as_vec2().length() * CELL);
            let known = came.get(&next).is_some_and(|k| k.0 <= cost + 1e-3);
            if known || q.cmplt(low).any() || q.cmpgt(high).any() || !clear(world, at, q) {
                continue;
            }
            came.insert(next, (cost, c));
            open.push(Reverse((cm(cost + q.distance(to)), next.x, next.y)));
        }
    }
    let mut cells = vec![];
    let mut c = best.1;
    while c != IVec2::ZERO {
        cells.push(place(c));
        c = came[&c].1;
    }
    cells.reverse();
    // Keep only the corners.
    let (mut way, mut at, mut n) = (vec![], from, 0);
    while n < cells.len() {
        let far = (n + 1..cells.len()).take_while(|i| clear(world, at, cells[*i])).last().unwrap_or(n);
        at = cells[far];
        way.push(at);
        n = far + 1;
    }
    way
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;
    use oc_city::collide::{Kind, Obb};

    #[test]
    fn it_finds_the_gate_in_a_fence_and_stops_before_one_without() {
        let fence = |z: f32, long: f32| Obb::new(Vec3::new(-740.0, 1.2, z), Vec3::new(0.1, 2.4, long), 0.0, 0.0, Kind::Solid);
        // Open between -5 and 5.
        let world = World::from_boxes(vec![fence(-55.0, 100.0), fence(55.0, 100.0)]);
        let (from, to) = (Vec2::new(-600.0, 40.0), Vec2::new(-820.0, 60.0));
        let way = across(&world, from, to);
        let mut at = from;
        for q in &way {
            assert!(clear(&world, at, *q), "{at} {q}");
            at = *q;
        }
        assert!((2..8).contains(&way.len()) && at.distance(to) < CELL, "{way:?}");
        let shut = World::from_boxes(vec![fence(0.0, 1000.0)]);
        let end = *across(&shut, from, to).last().unwrap();
        assert!((-739.0..-730.0).contains(&end.x) && (end.y - 60.0).abs() < 6.0, "{end}");
    }
}
