//! Whether somebody on foot can get from one place to another: the walker's own limits on the city's solids. For tests, and for
//! anybody who wants to put something where it can be found.

use glam::{Vec2, Vec3};
use oc_city::collide::World;
use std::{
    cmp::Ordering,
    collections::{BinaryHeap, HashSet},
};

/// As core's walker: how wide and tall it is, and how high it steps.
const RADIUS: f32 = 0.34;
const HEIGHT: f32 = 1.76;
const STEP_UP: f32 = 0.35;
/// How far one may drop without getting hurt.
const DROP: f32 = 2.0;
/// One look at the ground for each half metre.
const FINE: f32 = 0.5;
/// So many places are looked at before giving up.
const MOST: usize = 120_000;

/// The ground there, from somebody whose feet are at `y`.
pub fn ground(world: &World, p: Vec2, y: f32) -> f32 {
    world.ground(p, y + STEP_UP, 0.14)
}
/// Nothing solid is where a person would stand.
pub fn free(world: &World, p: Vec2, y: f32) -> bool {
    world.slide(p, RADIUS, y + STEP_UP, y + HEIGHT).1.is_none()
}

struct Open {
    guess: f32,
    cell: (i32, i32),
    y: f32,
}
impl PartialEq for Open {
    fn eq(&self, other: &Open) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}
impl Eq for Open {}
impl PartialOrd for Open {
    fn partial_cmp(&self, other: &Open) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Open {
    /// The smallest guess comes out first.
    fn cmp(&self, other: &Open) -> Ordering {
        other.guess.total_cmp(&self.guess).then_with(|| other.cell.cmp(&self.cell))
    }
}

/// Walks from `from` towards `goal`, always on from the place that looks nearest, on a grid of `step` metres (a multiple of a half).
/// Says how many places it looked at, or `None` when there is no way.
pub fn walk(world: &World, from: Vec3, goal: Vec3, step: f32) -> Option<usize> {
    let subs = (step / FINE).round().max(1.0) as i32;
    let place = |cell: (i32, i32)| crate::flat(goal) + Vec2::new(cell.0 as f32, cell.1 as f32) * step;
    let guess = |cell, y: f32| place(cell).distance(crate::flat(goal)) + 2.0 * (y - goal.y).abs();
    let start = ((crate::flat(from) - crate::flat(goal)) / step).round().as_ivec2();
    let start = (start.x, start.y);
    let (mut open, mut seen) = (BinaryHeap::new(), HashSet::new());
    let mut add = |open: &mut BinaryHeap<Open>, cell: (i32, i32), y: f32| {
        if seen.insert((cell, (y * 2.0).round() as i32)) {
            open.push(Open { guess: guess(cell, y), cell, y });
        }
    };
    let y = world.ground(place(start), from.y + 0.4, 0.14);
    add(&mut open, start, y);
    for looked in 1..=MOST {
        let here = open.pop()?;
        if here.guess < step * 1.1 + 0.05 {
            return Some(looked);
        }
        for way in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let (from, by) = (place(here.cell), Vec2::new(way.0 as f32, way.1 as f32) * FINE);
            let mut y = here.y;
            let clear = (1..=subs).all(|i| {
                let p = from + by * i as f32;
                let next = ground(world, p, y);
                let ok = next > here.y - DROP && free(world, p, next);
                y = next;
                ok
            });
            if clear {
                add(&mut open, (here.cell.0 + way.0, here.cell.1 + way.1), y);
            }
        }
    }
    None
}
