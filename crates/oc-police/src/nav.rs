//! Walking: straight there when nothing is in the way, else round it on a small grid.

use crate::Plan;
use glam::{Vec2, Vec3};
use oc_city::collide::World;
use std::{cmp::Reverse, collections::BinaryHeap};

const RADIUS: f32 = 0.38;
/// Whoever leans on a car is nearer to it than that. They may walk along it this near, but not through it.
const LEANS: f32 = 0.2;
/// The heights a person needs free above their feet.
const LOW: f32 = 0.5;
const HIGH: f32 = 1.5;
const CELL: f32 = 0.75;
const HALF: i32 = 40;
const SIDE: i32 = HALF * 2 + 1;
const REPLAN: f64 = 1.5;

pub fn stands(world: &World, feet: f32, p: Vec2, cars: &[Plan]) -> bool {
    world.walks(p, RADIUS) && cars.iter().all(|c| !c.holds(p, RADIUS)) && world.slide(p, RADIUS, feet + LOW, feet + HIGH).1.is_none()
}

/// Whether somebody can walk straight from `from` (feet) to `to`.
pub fn clear(world: &World, from: Vec3, to: Vec2, cars: &[Plan]) -> bool {
    let a = Vec2::new(from.x, from.z);
    let way = to - a;
    let far = way.length();
    if far < 0.05 {
        return true;
    }
    let dir = Vec3::new(way.x / far, 0.0, way.y / far);
    let through = |c: &Plan| {
        let grow = if c.holds(a, RADIUS) { LEANS } else { RADIUS };
        !c.holds(a, grow) && c.cuts(a, to, grow)
    };
    !cars.iter().any(through)
        // A sweep does not see a wall that is nearer than its radius at the start, so a thin one goes along.
        && [(0.65, 0.8), (1.4, 0.8), (1.0, 0.1)]
            .iter()
            .all(|(h, wide)| world.sweep(from + Vec3::Y * *h, dir, far, RADIUS * wide) >= far - 0.01)
        && (1..=(far / 4.0) as i32).all(|i| {
            let p = a + way / far * (i as f32 * 4.0);
            world.walks(p, 0.0)
        })
}

/// How far the free square nearest to `to` is from it. 0 if there is none for some metres around.
fn nearest(origin: Vec2, to: Vec2, mut free: impl FnMut(i32) -> bool) -> f32 {
    const REACH: i32 = 8;
    let most = HALF as f32 * CELL;
    let on = (to - origin).clamp(Vec2::splat(-most), Vec2::splat(most));
    let beyond = (origin + on).distance_squared(to);
    let middle = (on / CELL).round().as_ivec2();
    let mut best = f32::INFINITY;
    for ring in 0..=REACH {
        // No square of this ring or of those outside it is nearer than this.
        let least = (ring as f32 - 0.5).max(0.0) * CELL;
        if best * best <= least * least + beyond {
            break;
        }
        for z in -ring..=ring {
            let step = if z.abs() == ring || ring == 0 { 1 } else { ring * 2 };
            for x in (-ring..=ring).step_by(step as usize) {
                let c = middle + glam::IVec2::new(x, z);
                let far = (origin + c.as_vec2() * CELL).distance(to);
                if c.abs().max_element() <= HALF && far < best && free((c.y + HALF) * SIDE + c.x + HALF) {
                    best = far;
                }
            }
        }
    }
    if best.is_finite() { best } else { 0.0 }
}

/// A way round what is between. If `to` cannot be reached, it leads to the reachable place nearest to it.
pub fn find(world: &World, from: Vec3, to: Vec2, cars: &[Plan]) -> Vec<Vec2> {
    let origin = Vec2::new(from.x, from.z);
    let place = |i: i32| origin + Vec2::new((i % SIDE - HALF) as f32, (i / SIDE - HALF) as f32) * CELL;
    let near: Vec<Plan> = cars.iter().copied().filter(|c| c.at.distance(origin) < HALF as f32 * CELL + 6.0).collect();
    let start = HALF * SIDE + HALF;
    let count = (SIDE * SIDE) as usize;
    let mut free: Vec<Option<bool>> = vec![None; count];
    let mut cost = vec![f32::INFINITY; count];
    let mut came = vec![-1i32; count];
    let mut open = BinaryHeap::new();
    // Costs as whole centimetres, which order cleanly.
    let cm = |m: f32| (m * 100.0) as u32;
    cost[start as usize] = 0.0;
    free[start as usize] = Some(true);
    open.push(Reverse((cm(origin.distance(to)), start)));
    let mut best = (origin.distance(to), start);
    // Nobody can stand in the square nearest to `to` if that lies in a car, a wall or outside the grid. The free one nearest to it
    // is then the end of the search, which would else go through the whole grid.
    let enough = nearest(origin, to, |i| *free[i as usize].get_or_insert_with(|| stands(world, from.y, place(i), &near)));
    while let Some(Reverse((_, i))) = open.pop() {
        let left = place(i).distance(to);
        if left < best.0 {
            best = (left, i);
        }
        if left < CELL || left <= enough {
            break;
        }
        let (x, z) = (i % SIDE, i / SIDE);
        let mut can = |x: i32, z: i32| {
            let inside = (0..SIDE).contains(&x) && (0..SIDE).contains(&z);
            inside && *free[(z * SIDE + x) as usize].get_or_insert_with(|| stands(world, from.y, place(z * SIDE + x), &near))
        };
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
            // No cutting of corners.
            if !can(x + dx, z + dz) || (dx != 0 && dz != 0 && !(can(x + dx, z) && can(x, z + dz))) {
                continue;
            }
            let j = (z + dz) * SIDE + x + dx;
            let c = cost[i as usize] + if dx != 0 && dz != 0 { 1.414 } else { 1.0 } * CELL;
            if c + 1e-4 < cost[j as usize] {
                (cost[j as usize], came[j as usize]) = (c, i);
                open.push(Reverse((cm(c + place(j).distance(to)), j)));
            }
        }
    }
    let mut cells = vec![];
    let mut i = best.1;
    while i != start {
        cells.push(place(i));
        i = came[i as usize];
    }
    cells.reverse();
    if best.0 < CELL {
        cells.push(to);
    }
    // Keep only the corners.
    let (mut way, mut at, mut n) = (vec![], origin, 0);
    while n < cells.len() {
        let mut far = n;
        let mut step = 1;
        while n + step < cells.len() && clear(world, Vec3::new(at.x, from.y, at.y), cells[n + step], &near) {
            far = n + step;
            step += 3;
        }
        at = cells[far];
        way.push(at);
        n = far + 1;
    }
    way
}

/// One person's way to a goal that may move.
#[derive(Clone, Debug, Default)]
pub struct Walker {
    way: Vec<Vec2>,
    goal: Vec2,
    looked_at: f64,
    planned_at: f64,
    straight: bool,
    last: Vec2,
    stuck: f32,
}
impl Walker {
    /// The direction to walk now, of length 1, or zero when there. `plans` is how many searches may still be made this frame.
    pub fn way(&mut self, world: &World, cars: &[Plan], at: Vec3, to: Vec2, now: f64, dt: f32, plans: &mut u32) -> Vec2 {
        let p = Vec2::new(at.x, at.z);
        let to = world.way_on(p, to);
        if p.distance(to) < 0.25 {
            self.way.clear();
            return Vec2::ZERO;
        }
        self.stuck = if p.distance(self.last) < 0.5 * dt { self.stuck + dt } else { (self.stuck - dt).max(0.0) };
        self.last = p;
        let moved = self.goal.distance(to) > 1.5;
        if moved || now - self.looked_at > 0.3 {
            (self.straight, self.looked_at) = (clear(world, at, to, cars), now);
        }
        if self.straight && self.stuck < 0.6 {
            (self.goal, self.way) = (to, vec![]);
            return (to - p).normalize_or_zero();
        }
        let stale = now - self.planned_at > REPLAN;
        if (self.way.is_empty() || moved && stale || self.stuck > 0.6 || now - self.planned_at > 6.0) && stale && *plans > 0 {
            *plans -= 1;
            self.way = find(world, at, to, cars);
            (self.goal, self.planned_at, self.stuck) = (to, now, 0.0);
        }
        while self.way.first().is_some_and(|q| q.distance(p) < 0.15) {
            self.way.remove(0);
        }
        self.way.first().map_or(Vec2::ZERO, |q| (*q - p).normalize_or_zero())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oc_city::collide::{Kind, Obb};

    #[test]
    fn an_officer_walks_round_a_house_and_a_car() {
        let house = Obb::new(Vec3::new(0.0, 3.0, 10.0), Vec3::new(16.0, 6.0, 6.0), 0.0, 0.0, Kind::Solid);
        let world = World::from_boxes(vec![house]);
        let cars = [Plan { at: Vec2::new(10.0, 10.0), yaw: 0.0, half: Vec2::new(1.1, 2.4) }];
        let (mut at, to, dt) = (Vec3::ZERO, Vec2::new(1.0, 20.0), 1.0 / 30.0);
        assert!(!clear(&world, at, to, &cars));
        let mut me = Walker::default();
        let mut seconds = 0.0;
        while Vec2::new(at.x, at.z).distance(to) > 0.4 && seconds < 20.0 {
            seconds += dt as f64;
            let way = me.way(&world, &cars, at, to, 10.0 + seconds, dt, &mut 1);
            at += Vec3::new(way.x, 0.0, way.y) * 4.3 * dt;
            let p = Vec2::new(at.x, at.z);
            assert!(!cars[0].holds(p, 0.0), "in the car at {p}");
            assert!(world.slide(p, 0.2, 0.5, 1.5).1.is_none(), "in the wall at {p}");
        }
        assert!(seconds < 10.0, "took {seconds} s");
    }

    #[test]
    fn whoever_leans_on_a_car_walks_round_it_and_not_against_it_for_ever() {
        let world = World::from_boxes(vec![]);
        let car = Plan { at: Vec2::ZERO, yaw: 0.0, half: Vec2::new(1.158, 2.383) };
        let dt = 1.0 / 30.0;
        // As near to its side as anybody gets, and the goal is on the other side.
        let body = car.half + 0.34;
        for (along, to) in [(-1.5, Vec2::new(-6.0, 0.0)), (0.0, Vec2::new(-10.0, 3.0)), (1.0, Vec2::new(-3.0, 0.4))] {
            let (mut p, mut me, mut seconds) = (Vec2::new(body.x + 0.01, along), Walker::default(), 0.0);
            while p.distance(to) > 0.4 {
                seconds += dt;
                assert!(seconds < 8.0, "still at {p} on the way to {to}");
                let way = me.way(&world, &[car], Vec3::new(p.x, 0.0, p.y), to, 10.0 + f64::from(seconds), dt, &mut 1);
                p += way * 4.3 * dt;
                // The car does not give way.
                let deep = body - p.abs();
                if deep.min_element() > 0.0 {
                    p = if deep.x < deep.y { Vec2::new(body.x * p.x.signum(), p.y) } else { Vec2::new(p.x, body.y * p.y.signum()) };
                }
            }
        }
    }
}
