//! How the laundry's own cars and people get about: the road from one place to another over the traffic's lanes, how a car keeps to
//! that road, and how a person walks to a mark. The courier runs and the raid use these; nothing here knows about money.

use bevy::prelude::*;
use oc_city::{collide::World, graph::read_anchors};
use oc_contract::{Pedals, Walk};
use oc_people::streets::Streets;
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
/// A walker has reached a point of the way within this.
const REACHED: f32 = 0.8;
/// Without getting nearer for this long, a walker is stuck: a new way is planned.
const STUCK: f64 = 5.0;
/// Tries at a way on foot before the courier goes back to the car.
pub const TRIES: u8 = 3;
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

/// The nearest point on a carriageway to `at`, which is where a car stops for a front: the kerb.
pub fn kerb(streets: &Streets, at: Vec2) -> Option<Vec2> {
    (0..=160).map(|k| k as f32 * 0.25).find_map(|r| {
        (0..48).map(|a| at + Vec2::new(0.0, r).rotate(Vec2::from_angle(a as f32 * std::f32::consts::TAU / 48.0))).find(|p| streets.on_road(*p, 0.0))
    })
}

/// Where people go in at a front: its door on the pavement side, from the city's anchors (`shop-<id>-door`). Its counter is inside, so
/// the walk on foot ends here, and the counter is reached from the door. `fallback` when the city has no such anchor.
pub fn door_of(folder: &std::path::Path, shop: &str, fallback: Vec2) -> Vec2 {
    read_anchors(folder)
        .ok()
        .and_then(|a| a.into_iter().find(|a| a.name == format!("shop-{shop}-door")))
        .map_or(fallback, |a| Vec2::new(a.position[0], a.position[2]))
}

/// Whether the straight way from `a` to `b` is free of solid things on the ground.
pub fn clear(solids: &World, a: Vec2, b: Vec2) -> bool {
    let steps = (a.distance(b) / 0.25).ceil().max(1.0) as i32;
    (0..=steps).all(|i| !oc_people::streets::in_solid(solids, a.lerp(b, i as f32 / steps as f32), 0.0))
}

/// On foot from `from` to `to` over the pavements: from `from` to the pavement node nearest `from`, along the pavement network to a
/// pavement node near `to` that has free ground straight to `to`, then straight to `to`. The nearest such node is taken. None when no
/// pavement way links them.
pub fn foot_route(streets: &Streets, solids: &World, from: Vec2, to: Vec2) -> Option<Vec<Vec2>> {
    let (start, _) = streets.nearest_node(from)?;
    let mut ends: Vec<(u32, f32)> = streets
        .nodes
        .iter()
        .enumerate()
        .filter(|(n, _)| !streets.out[*n].is_empty())
        .map(|(n, p)| (n as u32, p.distance(to)))
        .collect();
    ends.sort_by(|a, b| a.1.total_cmp(&b.1));
    for (end, _) in ends {
        let node = streets.nodes[end as usize];
        if !clear(solids, node, to) {
            continue;
        }
        let Some(links) = streets.route(start, end) else { continue };
        let mut path = vec![from, streets.nodes[start as usize]];
        path.extend(links.iter().map(|&l| streets.nodes[streets.link(l).to as usize]));
        path.push(to);
        path.dedup_by(|a, b| a.distance(*b) < 0.01);
        return (path.len() >= 2).then_some(path);
    }
    None
}

/// What a walker on foot is doing this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Walked {
    Walking,
    Arrived,
    /// No progress for [`STUCK`] seconds, or no way at all: a new way is planned, or after [`TRIES`] the walker gives up.
    Stuck,
}

/// A way on foot, walked point by point.
#[derive(Clone, Debug)]
pub struct Foot {
    path: Vec<Vec2>,
    leg: usize,
    best: f32,
    since: f64,
    /// How many ways have been planned to this goal, the first included.
    pub tries: u8,
}

impl Foot {
    pub fn new(path: Vec<Vec2>, now: f64, tries: u8) -> Foot {
        Foot { path, leg: 0, best: f32::INFINITY, since: now, tries }
    }

    /// Walks on from `at` along the way, and says how it goes. `reach` is how near the goal counts as arrived.
    pub fn walk(&mut self, at: Vec2, now: f64, reach: f32, walk: &mut Walk) -> Walked {
        let last = self.path.len() - 1;
        if self.leg < last && self.path[self.leg].distance(at) < REACHED {
            self.leg += 1;
            self.best = f32::INFINITY;
            self.since = now;
        }
        if self.leg == last && self.path[last].distance(at) < reach {
            *walk = Walk::default();
            return Walked::Arrived;
        }
        let dist = walk_to(at, self.path[self.leg], walk);
        if dist < self.best - 0.5 {
            self.best = dist;
            self.since = now;
        }
        if now - self.since > STUCK { Walked::Stuck } else { Walked::Walking }
    }
}

/// A walk to one goal on foot: its way, and the goal it is for.
#[derive(Clone, Debug)]
pub struct Way {
    goal: Vec2,
    foot: Foot,
}

/// Walks a person on foot to `goal` (over the pavements, see [`foot_route`]). A way is planned when there is none to this goal yet. When
/// the walker is stuck a new way is planned, up to [`TRIES`]; after that the walk is stuck for good and the caller goes back.
pub fn walk_on_foot(way: &mut Option<Way>, streets: &Streets, solids: &World, at: Vec2, goal: Vec2, reach: f32, now: f64, walk: &mut Walk) -> Walked {
    if way.as_ref().is_none_or(|w| w.goal.distance(goal) > 0.01) {
        let Some(path) = foot_route(streets, solids, at, goal) else {
            *walk = Walk::default();
            return Walked::Stuck;
        };
        *way = Some(Way { goal, foot: Foot::new(path, now, 1) });
    }
    let w = way.as_mut().expect("a way is planned above");
    match w.foot.walk(at, now, reach, walk) {
        Walked::Stuck if w.foot.tries < TRIES => match foot_route(streets, solids, at, goal) {
            Some(path) => {
                let tries = w.foot.tries + 1;
                w.foot = Foot::new(path, now, tries);
                Walked::Walking
            }
            None => Walked::Stuck,
        },
        Walked::Stuck => Walked::Stuck,
        other => other,
    }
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


#[cfg(test)]
mod city_tests {
    use super::*;
    use oc_city::{collide::World, export::City};
    use oc_economy::shops::SHOPS;
    use oc_hideouts::layout::LAYOUTS;
    use oc_people::streets::Streets;

    /// The fronts that no pavement reaches from any hideout: they stand on a pavement island of their own, about 1.5 km from the
    /// rest of the walks. Until the city has a walk to them, a run to one of them comes back undelivered.
    const ISLANDS: [&str; 10] =
        ["pizza-2", "breech", "pawn-2", "liquor-2", "bank-2", "diner-2", "burger-2", "saltmarsh", "egret-gas", "tidewater-fuel"];

    #[test]
    fn every_hideout_has_a_way_on_foot_to_every_front_but_the_islands() {
        let folder = oc_city::export::folder();
        if !folder.join("graph.json").is_file() {
            return;
        }
        let city = City::read(&folder).unwrap();
        let solids = World::from_city(&city);
        let streets = Streets::read(&folder, &city, &solids).unwrap();
        let mut cut_off = vec![];
        for shop in SHOPS.iter() {
            let island = ISLANDS.contains(&shop.id);
            // From the kerb, where a car stops for the front, to its door.
            let door = door_of(&folder, shop.id, shop.counter);
            let stop = kerb(&streets, door);
            let from_kerb = stop.and_then(|k| foot_route(&streets, &solids, k, door));
            match from_kerb {
                Some(path) => {
                    let last = path[path.len() - 2];
                    if !clear(&solids, last, door) {
                        cut_off.push(format!("{}: the yard from the pavement to the door is blocked", shop.id));
                    }
                    if island {
                        cut_off.push(format!("{} is listed as an island but has a way from its kerb", shop.id));
                    }
                }
                None if !island => cut_off.push(format!("{}: no way on foot from its kerb to the door", shop.id)),
                None => {}
            }
            for hideout in LAYOUTS.iter() {
                let out = flat(hideout.open.first().map_or(hideout.at, |b| (b.0 + b.1) / 2.0));
                let reached = foot_route(&streets, &solids, out, door).is_some();
                if reached == island {
                    cut_off.push(format!("{} -> {} (reached: {reached})", hideout.id, shop.id));
                }
            }
        }
        assert!(cut_off.is_empty(), "walks that do not match the known islands: {cut_off:?}");
    }
}

