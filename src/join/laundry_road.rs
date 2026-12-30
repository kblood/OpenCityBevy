//! How the laundry's own cars and people get about: the road from one place to another over the traffic's lanes, how a car keeps to
//! that road, and how a person walks to a mark. The courier runs and the raid use these; nothing here knows about money.

use bevy::prelude::*;
use oc_city::{collide::World, graph::read_anchors};
use oc_contract::{Pedals, Walk};
use oc_economy::shops::Shop;
use oc_people::streets::{Streets, in_solid};
use oc_traffic::graph::Graph;
use std::{
    cmp::Reverse,
    collections::{BinaryHeap, HashMap},
    path::Path,
    sync::{Mutex, OnceLock},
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

/// The kerb is looked for out to this far from a front's door, in this many directions.
pub const KERB_REACH: f32 = 80.0;
const KERB_STEP: f32 = 0.5;
const KERB_DIRECTIONS: usize = 16;
/// The kerb must have a lane of the road within this, so a car can be driven to it.
const LANE_NEAR: f32 = 6.0;
/// The way on foot is worked out on a grid of this cell size, with this much room around the kerb and the door.
const CELL: f32 = 0.75;
const MARGIN: f32 = 25.0;
/// A way ends within this of the door, where the ground is free and the line to the door is clear.
const NEAR_DOOR: f32 = 1.5;
/// A step on a carriageway costs this many times a step on the ground (not a ban: the way starts on the kerb).
const ROAD_COST: f32 = 3.0;
/// How many points ahead the way is straightened.
const PULL: usize = 8;
const NEIGHBOURS: [(i32, i32); 8] = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)];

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

/// Where people go in at a front: its door on the pavement side, from the city's anchors (`shop-<id>-door`). Its counter is inside, so
/// the walk on foot ends here, and the counter is reached from the door. `fallback` when the city has no such anchor. The anchors are
/// read from the folder once, the first time; the game has one city per run.
pub fn door_of(folder: &Path, shop: &str, fallback: Vec2) -> Vec2 {
    static DOORS: OnceLock<HashMap<String, Vec2>> = OnceLock::new();
    DOORS
        .get_or_init(|| {
            read_anchors(folder)
                .map(|anchors| {
                    anchors
                        .into_iter()
                        .filter_map(|a| {
                            let id = a.name.strip_prefix("shop-")?.strip_suffix("-door")?.to_string();
                            Some((id, Vec2::new(a.position[0], a.position[2])))
                        })
                        .collect()
                })
                .unwrap_or_default()
        })
        .get(shop)
        .copied()
        .unwrap_or(fallback)
}

/// The length of a way over points.
pub fn length(path: &[Vec2]) -> f32 {
    path.windows(2).map(|w| w[0].distance(w[1])).sum()
}

/// Whether the straight way from `a` to `b` is free of solid things on the ground, for a walker with the real radius.
pub fn clear(solids: &World, a: Vec2, b: Vec2) -> bool {
    let steps = (a.distance(b) / 0.25).ceil().max(1.0) as i32;
    (0..=steps).all(|i| !in_solid(solids, a.lerp(b, i as f32 / steps as f32), 0.0))
}

/// The points on the ground where a car may stop for a front: where a line out from the door meets a carriageway, one for each of
/// the directions, nearest first, out to [`KERB_REACH`].
pub fn kerb_candidates(streets: &Streets, door: Vec2) -> Vec<Vec2> {
    let steps = (KERB_REACH / KERB_STEP) as i32;
    let mut found: Vec<(f32, Vec2)> = (0..KERB_DIRECTIONS)
        .filter_map(|k| {
            let dir = Vec2::from_angle(k as f32 * std::f32::consts::TAU / KERB_DIRECTIONS as f32);
            (0..=steps)
                .map(|i| door + dir * (i as f32 * KERB_STEP))
                .find(|p| streets.on_road(*p, 0.0))
                .map(|p| (p.distance(door), p))
        })
        .collect();
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found.into_iter().map(|(_, p)| p).collect()
}

/// Pulls a way straight where the ground allows: from each point, the farthest point within [`PULL`] steps that is clear of it.
fn straighten(solids: &World, points: Vec<Vec2>) -> Vec<Vec2> {
    let last = points.len() - 1;
    let mut out = vec![points[0]];
    let mut i = 0;
    while i < last {
        let far = (i + PULL).min(last);
        let j = (i + 1..=far).rev().find(|&j| clear(solids, points[i], points[j])).unwrap_or(i + 1);
        out.push(points[j]);
        i = j;
    }
    out
}

/// The cell of the grid that a point is in, on one grid for the whole city so that the ground looked at is shared.
fn cell_of(p: Vec2) -> (i32, i32) {
    ((p.x / CELL).round() as i32, (p.y / CELL).round() as i32)
}

fn centre(c: (i32, i32)) -> Vec2 {
    Vec2::new(c.0 as f32, c.1 as f32) * CELL
}

/// Which cells of the grid are free for a walker with the real radius. Kept across the ways worked out for one front, since they
/// share their ground.
#[derive(Default)]
pub struct Ground {
    free: HashMap<(i32, i32), bool>,
}

impl Ground {
    fn free(&mut self, solids: &World, c: (i32, i32)) -> bool {
        *self.free.entry(c).or_insert_with(|| !in_solid(solids, centre(c), 0.0))
    }
}

/// A way on foot over the ground from `from` to `to`, with the real walker's radius: straight if the line is clear, else over the grid of
/// [`CELL`] squares with [`MARGIN`] of room round both points, with a cost on carriageways, and straightened afterwards. None when the
/// ground between them is closed off.
pub fn grid_way(streets: &Streets, solids: &World, ground: &mut Ground, from: Vec2, to: Vec2) -> Option<Vec<Vec2>> {
    if clear(solids, from, to) {
        return Some(vec![from, to]);
    }
    let (lo, hi) = (cell_of(from.min(to) - Vec2::splat(MARGIN)), cell_of(from.max(to) + Vec2::splat(MARGIN)));
    let inside = |c: (i32, i32)| c.0 >= lo.0 && c.0 <= hi.0 && c.1 >= lo.1 && c.1 <= hi.1;
    let start = cell_of(from);
    let goal = |c: (i32, i32)| centre(c).distance(to) < NEAR_DOOR && clear(solids, centre(c), to);
    let guess = |c: (i32, i32)| (centre(c).distance(to) - NEAR_DOOR).max(0.0);
    let mut best: HashMap<(i32, i32), f32> = HashMap::from([(start, 0.0)]);
    let mut came: HashMap<(i32, i32), (i32, i32)> = HashMap::new();
    let mut open = BinaryHeap::from([Reverse((guess(start).to_bits(), start))]);
    let mut end = None;
    while let Some(Reverse((_, c))) = open.pop() {
        if goal(c) {
            end = Some(c);
            break;
        }
        let g = best[&c];
        for (dx, dz) in NEIGHBOURS {
            let n = (c.0 + dx, c.1 + dz);
            if !inside(n) || !ground.free(solids, n) {
                continue;
            }
            let diagonal = dx != 0 && dz != 0;
            // No cutting a corner: both squares beside a diagonal step are free too.
            if diagonal && !(ground.free(solids, (c.0 + dx, c.1)) && ground.free(solids, (c.0, c.1 + dz))) {
                continue;
            }
            let step = CELL * if diagonal { std::f32::consts::SQRT_2 } else { 1.0 };
            let road = if centre(n).distance(from) > 3.0 && streets.on_road(centre(n), 0.0) { ROAD_COST } else { 1.0 };
            let ng = g + step * road;
            if best.get(&n).is_none_or(|&b| ng < b) {
                best.insert(n, ng);
                came.insert(n, c);
                open.push(Reverse(((ng + guess(n)).to_bits(), n)));
            }
        }
    }
    let mut cells = vec![end?];
    while let Some(&prev) = came.get(cells.last()?) {
        cells.push(prev);
    }
    let mut points = vec![from];
    points.extend(cells.iter().rev().map(|&c| centre(c)));
    points.push(to);
    points.dedup_by(|a, b| a.distance(*b) < 0.01);
    (points.len() >= 2).then(|| straighten(solids, points))
}

/// A front's place for the car and its way on foot, worked out once: the kerb where the car stops, and the way from there to the door.
#[derive(Clone, Debug)]
pub struct Front {
    pub stop: Vec2,
    pub path: Vec<Vec2>,
}

/// The front's kerb and way, worked out the first time it is asked for and kept after that. The kerb is the candidate with the
/// shortest way on foot to the door among those a car can drive to (a lane within [`LANE_NEAR`]). None when no candidate has a way.
pub fn front_of(streets: &Streets, solids: &World, graph: &Graph, folder: &Path, shop: &Shop) -> Option<Front> {
    static FRONTS: Mutex<Option<HashMap<&'static str, Option<Front>>>> = Mutex::new(None);
    let mut all = FRONTS.lock().unwrap_or_else(|e| e.into_inner());
    all.get_or_insert_with(HashMap::new)
        .entry(shop.id)
        .or_insert_with(|| {
            let door = door_of(folder, shop.id, shop.counter);
            let mut ground = Ground::default();
            kerb_candidates(streets, door)
                .into_iter()
                .filter(|k| graph.nearest(*k, None, LANE_NEAR).is_some())
                .filter_map(|stop| grid_way(streets, solids, &mut ground, stop, door).map(|path| (length(&path), Front { stop, path })))
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, front)| front)
        })
        .clone()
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

impl Way {
    pub fn new(goal: Vec2, path: Vec<Vec2>, now: f64, tries: u8) -> Way {
        Way { goal, foot: Foot::new(path, now, tries) }
    }
}

/// Walks a person on foot to `goal` (see [`grid_way`]). A way is planned from where they stand when there is none to this goal yet.
/// When the walker is stuck a new way is planned, up to [`TRIES`]; after that the walk is stuck for good and the caller goes back.
pub fn walk_on_foot(way: &mut Option<Way>, streets: &Streets, solids: &World, at: Vec2, goal: Vec2, reach: f32, now: f64, walk: &mut Walk) -> Walked {
    if way.as_ref().is_none_or(|w| w.goal.distance(goal) > 0.01) {
        let Some(path) = grid_way(streets, solids, &mut Ground::default(), at, goal) else {
            *walk = Walk::default();
            return Walked::Stuck;
        };
        *way = Some(Way::new(goal, path, now, 1));
    }
    let w = way.as_mut().expect("a way is planned above");
    match w.foot.walk(at, now, reach, walk) {
        Walked::Stuck if w.foot.tries < TRIES => match grid_way(streets, solids, &mut Ground::default(), at, goal) {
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
    use oc_hideouts::layout::{LAYOUTS, Layout};
    use oc_people::streets::Streets;
    use std::time::Instant;

    /// Fronts no road leads to, checked exactly. `stall-beach` has no door anchor (its door falls back to the counter) and no carriageway
    /// within the kerb reach. The other ten have a kerb with a way to their door, but no lane of the traffic's road net reaches that kerb
    /// from any hideout, so a run to them cannot be driven. These are reported for the lead, not hidden.
    const ISLANDS: [&str; 11] = [
        "stall-beach", "pizza-2", "breech", "pawn-2", "liquor-2", "bank-2", "diner-2", "burger-2", "saltmarsh", "egret-gas", "tidewater-fuel",
    ];

    fn out_of(hideout: &Layout) -> Vec2 {
        flat(hideout.open.first().map_or(hideout.at, |b| (b.0 + b.1) / 2.0))
    }

    #[test]
    fn every_front_has_a_way_from_its_kerb_to_its_door_and_a_road_leads_to_it() {
        let folder = oc_city::export::folder();
        if !folder.join("graph.json").is_file() {
            return;
        }
        let city = City::read(&folder).unwrap();
        let solids = World::from_city(&city);
        let streets = Streets::read(&folder, &city, &solids).unwrap();
        let graph = Graph::read(&std::fs::read_to_string(folder.join("graph.json")).unwrap()).unwrap();
        let (mut failures, mut islands) = (vec![], vec![]);
        let (mut worst_ms, mut longest, mut longest_car) = (0f32, 0f32, 0f32);
        for shop in SHOPS.iter() {
            let started = Instant::now();
            let front = front_of(&streets, &solids, &graph, &folder, shop);
            worst_ms = worst_ms.max(started.elapsed().as_secs_f32() * 1000.0);
            let Some(front) = front else {
                islands.push(shop.id);
                continue;
            };
            let door = door_of(&folder, shop.id, shop.counter);
            if front.path.windows(2).any(|w| !clear(&solids, w[0], w[1])) {
                failures.push(format!("{}: a step of the way from the kerb is blocked", shop.id));
            }
            if front.path.last().is_none_or(|p| p.distance(door) > 0.01) {
                failures.push(format!("{}: the way does not end at the door", shop.id));
            }
            longest = longest.max(length(&front.path));
            if !LAYOUTS.iter().any(|h| line(&graph, out_of(h), front.stop).is_some()) {
                islands.push(shop.id);
            }
            for hideout in LAYOUTS.iter() {
                let Some(road) = line(&graph, out_of(hideout), front.stop) else { continue };
                // The courier walks from the hideout to the car, where the road starts.
                match grid_way(&streets, &solids, &mut Ground::default(), out_of(hideout), road[0]) {
                    Some(walk) => longest_car = longest_car.max(length(&walk)),
                    None => failures.push(format!("{}: no way on foot from {} to the car", shop.id, hideout.id)),
                }
            }
        }
        println!(
            "fronts {}: worst per-front time {worst_ms:.2} ms; longest way from kerb {longest:.1} m; longest walk hideout to car {longest_car:.1} m",
            SHOPS.len()
        );
        println!("failures ({}): {failures:?}", failures.len());
        assert_eq!(islands, ISLANDS, "the fronts no road leads to must be exactly the islands");
        assert!(failures.is_empty(), "fronts with a broken way: {failures:?}");
    }
}
