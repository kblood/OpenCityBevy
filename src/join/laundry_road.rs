//! How the laundry's own cars and people get about: the road from one place to another over the traffic's lanes, how a car keeps to
//! that road, and how a person walks to a mark. The courier runs and the raid use these; nothing here knows about money.

use bevy::prelude::*;
use oc_contract::{Pedals, Walk};
use oc_traffic::graph::Graph;
use std::{
    cmp::Reverse,
    collections::{BinaryHeap, HashMap},
};

/// Metres between the points of a road.
const STEP: f32 = 4.0;
/// A road starts from the nearest lane within this.
const REACH: f32 = 60.0;
/// Walking pace, m/s.
pub const WALK: f32 = 1.6;
/// How far ahead of the car it looks, and how far to see a bend coming.
const LOOKS: (f32, f32) = (4.0, 10.0);
/// Within this of the parking spot, and nearly still, a car has parked.
pub const STOP: f32 = 3.0;

pub fn flat(v: Vec3) -> Vec2 {
    Vec2::new(v.x, v.z)
}

/// The heading of a direction on the ground, as a car's yaw: `x` by `sin`, `z` by `cos`.
pub fn heading(dir: Vec2) -> f32 {
    dir.x.atan2(dir.y)
}

/// The way a car with this yaw points, on the ground.
pub fn ahead(yaw: f32) -> Vec2 {
    Vec2::new(yaw.sin(), yaw.cos())
}

fn wrap(angle: f32) -> f32 {
    (angle + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

/// Whether a point is out of the player's sight: far off the way they look, or too near to be looked at as a picture. Without a view
/// (in tests, or before the game has one) nothing is in sight.
pub fn unseen(view: Option<(Vec3, Vec3)>, at: Vec2) -> bool {
    view.is_none_or(|(eye, forward)| {
        let d = at - flat(eye);
        d.length() > 12.0 && d.normalize_or_zero().dot(flat(forward).normalize_or_zero()) < 0.2
    })
}

/// Walks towards `to`, and says how far that is. Stops within a few steps of it.
pub fn walk_to(from: Vec2, to: Vec2, walk: &mut Walk) -> f32 {
    let d = to - from;
    let dist = d.length();
    *walk = if dist < 0.3 { Walk::default() } else { Walk { way: d / dist, speed: WALK, face: None, jump: false } };
    dist
}

/// The shortest road from one place to another, as points, or nothing when there is no way between them.
pub fn line(graph: &Graph, from: Vec2, to: Vec2) -> Option<Vec<Vec2>> {
    let (a, along_a, _) = graph.nearest(from, None, REACH)?;
    let (b, along_b, _) = graph.nearest(to, None, REACH)?;
    let lanes = cheapest(a, b, |e| graph.edges[e].next.clone(), |e| graph.edges[e].length())?;
    let mut out: Vec<Vec2> = vec![];
    for (k, &e) in lanes.iter().enumerate() {
        let path = &graph.edges[e].path;
        let from_s = if k == 0 { along_a } else { 0.0 };
        let to_s = if k + 1 == lanes.len() { along_b } else { path.length() };
        let steps = ((to_s - from_s).abs() / STEP).ceil().max(1.0) as usize;
        for i in 0..=steps {
            let p = path.sample(from_s + (to_s - from_s) * i as f32 / steps as f32).0;
            if out.last() != Some(&p) {
                out.push(p);
            }
        }
    }
    (out.len() >= 2).then_some(out)
}

/// The lane nearest to a point on the ground, as a place on the road, and whether one is there at all.
pub fn lane_point(graph: &Graph, at: Vec2) -> Option<Vec2> {
    let (lane, along, _) = graph.nearest(at, None, REACH)?;
    Some(graph.edges[lane].path.sample(along).0)
}

/// The cheapest way from `start` to `goal` through `next`, each step costing `len` of the node it enters: the nodes in order.
pub fn cheapest(start: usize, goal: usize, next: impl Fn(usize) -> Vec<usize>, len: impl Fn(usize) -> f32) -> Option<Vec<usize>> {
    let mut best: HashMap<usize, f32> = HashMap::from([(start, 0.0)]);
    let mut came: HashMap<usize, usize> = HashMap::new();
    // Non-negative floats order the same as their bits, so the heap can hold the bits.
    let mut heap = BinaryHeap::from([Reverse((0u32, start))]);
    while let Some(Reverse((bits, n))) = heap.pop() {
        if n == goal {
            let mut path = vec![goal];
            while let Some(&prev) = came.get(path.last()?) {
                path.push(prev);
            }
            path.reverse();
            return Some(path);
        }
        let here = f32::from_bits(bits);
        if here > best[&n] {
            continue;
        }
        for m in next(n) {
            let d = here + len(m);
            if best.get(&m).is_none_or(|&b| d < b) {
                best.insert(m, d);
                came.insert(m, n);
                heap.push(Reverse((d.to_bits(), m)));
            }
        }
    }
    None
}

/// How the car keeps to its line: the turn to where it should look (positive to the left), and how fast it may go. Moves `leg` on.
/// The line has at least two points, and `leg` is at least 1.
pub fn keep_to(line: &[Vec2], leg: &mut usize, at: Vec2, yaw: f32) -> (f32, f32) {
    let last = line.len() - 1;
    let along = |leg: usize| {
        let (a, b) = (line[leg - 1], line[leg]);
        let long = a.distance(b).max(1e-3);
        ((at - a).dot((b - a) / long).max(0.0), long)
    };
    while *leg < last && along(*leg).0 > along(*leg).1 - 0.3 {
        *leg += 1;
    }
    let point = |far: f32| {
        let (mut k, mut far) = (*leg, along(*leg).0 + far);
        while k < last && far > line[k - 1].distance(line[k]) {
            far -= line[k - 1].distance(line[k]);
            k += 1;
        }
        let (a, b) = (line[k - 1], line[k]);
        a + (b - a) * (far / a.distance(b).max(1e-3)).min(1.0)
    };
    let turn = |to: Vec2| if to.distance(at) < 0.5 { 0.0 } else { wrap((to - at).x.atan2((to - at).y) - yaw) };
    let (near, far) = (turn(point(LOOKS.0)), turn(point(LOOKS.1)));
    let room = if *leg == last { (at.distance(line[last]) - 2.0).clamp(0.0, 12.0) } else { 12.0 };
    (near, room.min(12.0 / (1.0 + near.abs().max(far.abs()) * 4.0)))
}

/// The pedals for one frame of driving the line. Steer 1 is left.
pub fn drive_pedals(line: &[Vec2], leg: &mut usize, at: Vec2, yaw: f32, speed: f32) -> Pedals {
    let (turn, may) = keep_to(line, leg, at, yaw);
    Pedals { drive: ((may - speed) * 0.45).clamp(-1.0, 1.0), steer: (turn * 1.6).clamp(-1.0, 1.0), handbrake: false }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cheapest_way_takes_the_shorter_road() {
        // 0 leads to 3 through 1 (10 long) or through 2 (2 long).
        let next = |n: usize| match n {
            0 => vec![1, 2],
            1 | 2 => vec![3],
            _ => vec![],
        };
        let len = |n: usize| [0.0, 10.0, 2.0, 2.0][n];
        assert_eq!(cheapest(0, 3, next, len), Some(vec![0, 2, 3]));
        assert_eq!(cheapest(0, 9, next, len), None, "no way to nowhere");
        assert_eq!(cheapest(3, 3, next, len), Some(vec![3]), "already there");
    }

    #[test]
    fn a_car_on_a_straight_road_drives_on_and_brakes_at_the_end() {
        let line = vec![Vec2::ZERO, Vec2::new(0.0, 100.0)];
        let mut leg = 1;
        let start = drive_pedals(&line, &mut leg, Vec2::ZERO, 0.0, 0.0);
        assert!(start.drive > 0.0 && start.steer.abs() < 0.01, "{start:?}");
        let near_end = drive_pedals(&line, &mut leg, Vec2::new(0.0, 99.0), 0.0, 3.0);
        assert!(near_end.drive < 0.0, "it brakes at the end: {near_end:?}");
    }

    #[test]
    fn it_steers_towards_a_bend() {
        // Heading +z, the road bends towards -x, which is to the right when facing +z: steer is negative.
        let line = vec![Vec2::ZERO, Vec2::new(0.0, 40.0), Vec2::new(-40.0, 40.0)];
        let mut leg = 1;
        // At 38 m the near look (4 m on) is already past the corner at 40 m, so the car turns.
        let pedals = drive_pedals(&line, &mut leg, Vec2::new(0.0, 38.0), 0.0, 3.0);
        assert!(pedals.steer < 0.0, "towards -x: {pedals:?}");
    }

    #[test]
    fn a_heading_and_its_way_agree() {
        for dir in [Vec2::Y, Vec2::X, Vec2::new(-1.0, 1.0).normalize()] {
            assert!((ahead(heading(dir)) - dir).length() < 1e-5, "{dir:?}");
        }
    }

    #[test]
    fn a_walker_walks_to_the_mark_and_stops_there() {
        let mut walk = Walk::default();
        let dist = walk_to(Vec2::ZERO, Vec2::new(3.0, 4.0), &mut walk);
        assert!((dist - 5.0).abs() < 1e-5);
        assert!((walk.way.length() - 1.0).abs() < 1e-5 && walk.speed == WALK);
        walk_to(Vec2::new(3.0, 4.0), Vec2::new(3.0, 4.0), &mut walk);
        assert_eq!(walk.speed, 0.0);
    }

    #[test]
    fn a_place_out_of_the_players_view_is_unseen() {
        let eye = Vec3::new(0.0, 1.7, 0.0);
        let forward = Vec3::Z;
        assert!(unseen(Some((eye, forward)), Vec2::new(0.0, -50.0)), "behind");
        assert!(!unseen(Some((eye, forward)), Vec2::new(0.0, 50.0)), "in front");
        assert!(!unseen(Some((eye, forward)), Vec2::new(1.0, 1.0)), "close enough to be seen");
        assert!(unseen(None, Vec2::ZERO), "without a view nothing is in sight");
    }
}
