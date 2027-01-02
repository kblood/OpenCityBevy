//! A switchback stair tower for the crew's scaffold: per storey two flights side by side, with a landing at each end.
//!
//! Plan, looking down, x along the tower and z across it (the flights run in opposite ways):
//!
//! ```text
//!   z -0.85..-0.05  flight A  x 0.9 -> 3.0 rising from the floor to the half landing
//!   z  0.05..0.85   flight B  x 3.0 -> 0.9 rising from the half landing to the next floor
//!   x 3.0..3.9      half landing, at the top of flight A
//!   x 0.0..0.9      floor landings at the two ends of a storey
//! ```
//!
//! Every tread is a solid box from its own storey floor up to its top, so the storey above does not fill the space below it.

use crate::collide::{Kind, Obb};
use bevy::prelude::*;

/// One storey from floor to floor.
pub const STOREY: f32 = 2.9;
/// The rise of one tread: fifteen treads make a storey.
pub const RISE: f32 = STOREY / 15.0;
/// The first flight has seven treads and ends at the half landing.
pub const FLIGHT_A: usize = 7;
/// The second flight has the other eight, and ends at the next floor.
pub const FLIGHT_B: usize = 8;
/// A landing at either end, along the tower.
pub const LANDING: f32 = 0.9;
/// Width of one flight.
pub const FLIGHT_W: f32 = 0.8;
/// Gap between the two flights.
pub const GAP: f32 = 0.05;

/// The run of a tread in the first flight.
const RUN_A: f32 = 0.3;
/// The run of a tread in the second flight.
const RUN_B: f32 = 0.2625;

/// Thickness of a tread or landing slab.
const SLAB: f32 = 0.2;
/// Width of an edge post that carries a slab, out at the outside of a flight.
const POST: f32 = 0.04;

fn solid(min: Vec3, max: Vec3) -> Obb {
    Obb::new((min + max) * 0.5, max - min, 0.0, 0.0, Kind::Solid)
}

/// A walking surface: a thin slab whose top is `top`, so that the storey above has its headroom over it.
fn slab(x0: f32, x1: f32, z0: f32, z1: f32, top: f32) -> Obb {
    solid(Vec3::new(x0, top - SLAB, z0), Vec3::new(x1, top, z1))
}

/// An edge post under a slab, from `base` up to the slab's underside. Posts stand at the outside of a flight, where a walker does not go.
fn post(x0: f32, x1: f32, z0: f32, base: f32, top: f32) -> Obb {
    solid(Vec3::new(x0, base, z0), Vec3::new(x1, top - SLAB, z0 + POST))
}

/// The boxes of one storey whose floor is at `base`, at the tower's own origin (x from 0, z centred on 0).
pub fn storey(base: f32) -> Vec<Obb> {
    let zb = -(FLIGHT_W * 2.0 + GAP) * 0.5;
    let za = zb + FLIGHT_W;
    let zc = za + GAP;
    let zd = zc + FLIGHT_W;
    let mut out = Vec::new();
    // Floor landing at the start of the storey.
    out.push(slab(0.0, LANDING, zb, zd, base));
    out.push(post(0.0, POST, zb, base - STOREY, base));
    out.push(post(LANDING - POST, LANDING, zd - POST, base - STOREY, base));
    // Flight A: treads from the floor up to the half landing, on the outer edge.
    for k in 0..FLIGHT_A {
        let x0 = LANDING + k as f32 * RUN_A;
        let top = base + (k + 1) as f32 * RISE;
        out.push(slab(x0, x0 + RUN_A, zb, za, top));
        out.push(post(x0, x0 + RUN_A, zb, base, top));
    }
    let a_end = LANDING + FLIGHT_A as f32 * RUN_A;
    let mid = base + FLIGHT_A as f32 * RISE;
    // Half landing at the far end.
    out.push(slab(a_end, a_end + LANDING, zb, zd, mid));
    out.push(post(a_end, a_end + LANDING, zb, base, mid));
    out.push(post(a_end, a_end + LANDING, zd - POST, base, mid));
    // Flight B: treads from the half landing back towards the start, up to the next floor.
    for k in 0..FLIGHT_B {
        let x1 = a_end - k as f32 * RUN_B;
        let top = mid + (k + 1) as f32 * RISE;
        out.push(slab(x1 - RUN_B, x1, zc, zd, top));
        out.push(post(x1 - RUN_B, x1, zd - POST, base, top));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::collide::World;
    use crate::join::water::Land;
    use crate::player::{WALK, Walker};

    /// The ground under a tower of `storeys`, with the floors and the tower's own boxes.
    fn tower(storeys: usize) -> World {
        let mut boxes = vec![solid(Vec3::new(-50.0, -1.0, -50.0), Vec3::new(50.0, 0.0, 50.0))];
        for s in 0..storeys {
            boxes.extend(storey(s as f32 * STOREY));
        }
        // The top floor, where the last flight arrives.
        let zb = -(FLIGHT_W * 2.0 + GAP) * 0.5;
        boxes.push(slab(0.0, LANDING, zb, -zb, storeys as f32 * STOREY));
        World::from_boxes(boxes)
    }

    /// Walks from where the walker stands to each point in turn, on the ground the way the real walker finds it.
    fn walk_list(w: &mut Walker, world: &World, points: &[Vec2], seconds_each: f32) -> Vec<(Vec2, f32, bool, f32)> {
        let mut seen = Vec::new();
        for &p in points {
            let mut t = 0.0;
            while t < seconds_each {
                let here = Vec2::new(w.position.x, w.position.z);
                if here.distance(p) < 0.15 {
                    break;
                }
                let step = (p - here).normalize_or_zero();
                w.go(step * WALK, None, false, Land::from(world), 1.0 / 60.0);
                t += 1.0 / 60.0;
            }
            let reached = Vec2::new(w.position.x, w.position.z).distance(p);
            seen.push((p, w.position.y, w.grounded, reached));
        }
        seen
    }

    #[test]
    fn a_person_walks_up_two_storeys_of_switchbacks_and_back_down() {
        let world = tower(2);
        let mut w = Walker::new(Vec3::new(-1.5, 0.0, -0.45), 0.0);
        let up = [
            Vec2::new(0.45, -0.45), // floor landing, ground
            Vec2::new(2.9, -0.45),  // top of flight A
            Vec2::new(3.45, -0.45), // half landing
            Vec2::new(3.45, 0.45),  // half landing, the other side
            Vec2::new(1.5, 0.45),   // flight B
            Vec2::new(0.45, 0.45),  // floor of storey 2
            Vec2::new(0.45, -0.45), // floor of storey 2, other side
            Vec2::new(2.9, -0.45),  // storey 2, flight A
            Vec2::new(3.45, -0.45), // storey 2, half landing
            Vec2::new(3.45, 0.45),
            Vec2::new(1.5, 0.45),  // storey 2, flight B
            Vec2::new(0.45, 0.45), // top floor
        ];
        let down: Vec<Vec2> = up.iter().rev().skip(1).copied().collect();
        let mut all = walk_list(&mut w, &world, &up, 12.0);
        all.extend(walk_list(&mut w, &world, &down, 12.0));
        for (p, y, grounded, reached) in &all {
            assert!(*reached < 0.2, "never got to {p}: {reached} m short, at height {y}");
            assert!(*grounded, "not on the ground at {p}: y {y}");
            assert!(*y > -0.01 && *y < 2.0 * STOREY + 0.05, "height out of range at {p}: {y}");
        }
        // Reached the top floor, and back at the bottom.
        let top = all[up.len() - 1];
        assert!((top.1 - 2.0 * STOREY).abs() < 0.05, "top floor is at {} not {}", top.1, 2.0 * STOREY);
        assert!(all.last().unwrap().1.abs() < 0.05, "back on the ground at {}", all.last().unwrap().1);
    }
}
