//! How the laundry's own cars and people get about: the road from one place to another over the traffic's lanes, how a car keeps to
//! that road, and how a person walks to a mark. The courier runs and the raid use these; nothing here knows about money.

use bevy::prelude::*;
use oc_city::{
    collide::{Kind, Obb, World},
    graph::read_anchors,
};
use oc_contract::{Pedals, Walk};
use oc_people::streets::{HIGH, LOW, RADIUS as WALKER, Streets};
use oc_traffic::graph::Graph;
use std::{
    cmp::Reverse,
    collections::{BinaryHeap, HashMap},
    path::Path,
    sync::OnceLock,
};

/// Metres between the points of a road.
const STEP: f32 = 4.0;
/// A road starts from the nearest lane within this.
const REACH: f32 = 60.0;
/// Walking pace, m/s.
pub const WALK: f32 = 1.6;
/// A walker has reached a point of the way within this, and turns to the next one: so he may cut a corner by this much.
const REACHED: f32 = 0.8;
/// A standing car is kept this far off the walker's way, on top of the walker's radius: a walker turns up to [`REACHED`] short of a point,
/// so the car must be at least the radius off the line he really walks.
const CAR_MARGIN: f32 = REACHED + 0.2;
/// Beside a standing car a walker turns this close to a point, not [`REACHED`]: the way there is kept off the car by less margin.
const CORNER_NEAR: f32 = 0.3;
/// Without getting nearer for this long, a walker is stuck: a new way is planned.
const STUCK: f64 = 5.0;
/// Tries at a way on foot before the courier goes back to the car.
pub const TRIES: u8 = 3;
/// A search for a way that found none is not made again for this long.
const RETRY: f64 = 1.0;
/// A step within a standing car's margin costs this many times a step on the ground: a way may pass there, but keeps off it when it can.
const CAR_COST: f32 = 3.0;
/// How near a walker stands to a car to get in.
pub const ENTER: f32 = 0.6;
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
/// When no kerb can be driven to, the nearest reached lane within this of the door is the stop.
const FALLBACK_REACH: f32 = 150.0;
/// The lane points tried for a fallback stop, and their spacing along a lane.
const FALLBACK_STOPS: usize = 8;
const LANE_STEP: f32 = 4.0;
/// Where a car starts when no hideout's road reaches the stop: 150 to 300 m from it, and how many points are tried.
const SPAWN_NEAR: f32 = 150.0;
const SPAWN_FAR: f32 = 300.0;
const SPAWN_TRIES: usize = 12;
/// The longest way on foot from a stop to the door, and the longest when the front has no door anchor.
pub const FOOT_MAX: f32 = 120.0;
pub const FOOT_MAX_NO_DOOR: f32 = 150.0;
/// The way on foot is worked out on a grid of this cell size, with this much room around the kerb and the door.
const CELL: f32 = 0.75;
/// How many squares out a walker looks for free ground when the square they stand in is not free.
const SQUEEZE: i32 = 4;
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
    drive_pedals_held(line, leg, at, yaw, speed, None)
}

/// How near a car may come to whatever stands in its way before it brakes, in metres.
pub const BRAKE_GAP: f32 = 6.0;

/// The pedals for one frame of driving the line, held back by what stands ahead (`held`, from [`held_by`]): it slows to a stop
/// `BRAKE_GAP` short of it, and goes on once the way is clear again.
pub fn drive_pedals_held(line: &[Vec2], leg: &mut usize, at: Vec2, yaw: f32, speed: f32, held: Option<f32>) -> Pedals {
    let (turn, may) = keep_to(line, leg, at, yaw);
    let may = held.map_or(may, |d| may.min((d - BRAKE_GAP).max(0.0)));
    Pedals { drive: ((may - speed) * 0.45).clamp(-1.0, 1.0), steer: (turn * 1.6).clamp(-1.0, 1.0), handbrake: false }
}

/// The nearest of `others` standing in the way ahead of a car at `at` facing `yaw`: within `reach` metres in front and `half` metres
/// to either side of its nose. Returns how far ahead it is, with what was given.
pub fn held_by<T: Copy>(at: Vec2, yaw: f32, others: impl Iterator<Item = (T, Vec2)>, reach: f32, half: f32) -> Option<(f32, T)> {
    let nose = ahead(yaw);
    let side = Vec2::new(-nose.y, nose.x);
    others
        .filter_map(|(what, o)| {
            let d = o - at;
            let (fwd, lat) = (d.dot(nose), d.dot(side));
            (fwd > 0.0 && fwd <= reach && lat.abs() <= half).then_some((fwd, what))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
}

/// The doors of the fronts, from the city's anchors (`shop-<id>-door`), read from the folder once; the game has one city per run.
fn doors(folder: &Path) -> &'static HashMap<String, Vec2> {
    static DOORS: OnceLock<HashMap<String, Vec2>> = OnceLock::new();
    DOORS.get_or_init(|| {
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
}

/// Where people go in at a front: its door on the pavement side (see [`doors`]). Its counter is inside, so the walk on foot ends here,
/// and the counter is reached from the door. `fallback` when the city has no such anchor.
pub fn door_of(folder: &Path, shop: &str, fallback: Vec2) -> Vec2 {
    doors(folder).get(shop).copied().unwrap_or(fallback)
}

/// Whether the city has a door anchor for the front.
pub fn has_door(folder: &Path, shop: &str) -> bool {
    doors(folder).contains_key(shop)
}

/// The length of a way over points.
pub fn length(path: &[Vec2]) -> f32 {
    path.windows(2).map(|w| w[0].distance(w[1])).sum()
}

/// A standing car as a box on the ground's road: its middle at road height (`at`), its bottom on the ground, its size `half` (half width,
/// half height, half length) turned by `yaw`.
pub fn car_box(at: Vec3, yaw: f32, half: Vec3) -> Obb {
    Obb::new(at + Vec3::Y * half.y, half * 2.0, yaw, 0.0, Kind::Solid)
}

/// Whether a walker with the real radius cannot stand at `p`: a solid thing on the ground, or a standing car (its box grown by the radius).
/// A door that opens (`gives`) is passed through, so a shut door is no wall.
pub fn blocked(solids: &World, cars: &[Obb], p: Vec2) -> bool {
    solids.slide_past(p, WALKER, LOW, HIGH, |b| b.gives).0.distance(p) > 0.01 || cars.iter().any(|c| c.touches(p, WALKER))
}

/// Whether a point is inside a car's box, or touching it (within a centimetre). `touches` with no radius is never true, so this is the test.
pub fn in_car(car: &Obb, p: Vec2) -> bool {
    car.touches(p, 0.01)
}

/// Whether a point is within a standing car's margin: a walker may stand there, but a way keeps off it when it can.
fn near_car(cars: &[Obb], p: Vec2) -> bool {
    cars.iter().any(|c| c.touches(p, WALKER + CAR_MARGIN))
}

/// Whether the straight way from `a` to `b` is free for a walker with the real radius.
pub fn clear(solids: &World, cars: &[Obb], a: Vec2, b: Vec2) -> bool {
    let steps = (a.distance(b) / 0.25).ceil().max(1.0) as i32;
    (0..=steps).all(|i| {
        let p = a.lerp(b, i as f32 / steps as f32);
        !blocked(solids, cars, p) && !shut_room(p, a, b)
    })
}

/// The rooms of the city's shops and offices, built once.
fn rooms() -> &'static [oc_interiors::Room] {
    static ROOMS: OnceLock<Vec<oc_interiors::Room>> = OnceLock::new();
    ROOMS.get_or_init(oc_interiors::rooms)
}

/// Whether `p` lies inside a room that neither end of the way is in. A walker goes through the room he stands in, or the one he is
/// going to (his counter), and through no other: the way out of one shop does not lead through the next one's counter and shelves,
/// which the solids of the ground do not all know.
pub fn shut_room(p: Vec2, a: Vec2, b: Vec2) -> bool {
    rooms().iter().any(|r| r.holds(p) && !r.holds(a) && !r.holds(b))
}

/// Whether the straight way from `a` to `b` keeps off the standing cars' margins too: what a straightened way must keep to.
fn clear_of_cars(solids: &World, cars: &[Obb], a: Vec2, b: Vec2) -> bool {
    let steps = (a.distance(b) / 0.25).ceil().max(1.0) as i32;
    (0..=steps).all(|i| {
        let p = a.lerp(b, i as f32 / steps as f32);
        !blocked(solids, cars, p) && !near_car(cars, p) && !shut_room(p, a, b)
    })
}

/// The place for a walker to get in a standing car from: the middle of the car's side, out from the car by the walker's radius and the
/// margin. The side facing `toward` (a fixed point, such as the door, so that the place does not change as the walker goes), unless it is
/// blocked and the other side is not.
pub fn beside_car(solids: &World, cars: &[Obb], car: Vec2, yaw: f32, half_width: f32, toward: Vec2) -> Vec2 {
    let right = Vec2::new(yaw.cos(), -yaw.sin());
    let out = half_width + WALKER + CAR_MARGIN + 0.2;
    let near = if (toward - car).dot(right) >= 0.0 { right } else { -right };
    let spot = |side: Vec2| car + side * out;
    if blocked(solids, cars, spot(near)) && !blocked(solids, cars, spot(-near)) { spot(-near) } else { spot(near) }
}

/// The point on the way from `p` to `toward` nearest `p` that a walker with the real radius can stand at: `p` itself when it is free.
/// Used for a mark inside a front, which may stand at a counter.
pub fn free_point(solids: &World, cars: &[Obb], p: Vec2, toward: Vec2) -> Vec2 {
    let steps = (p.distance(toward) / 0.1).ceil().max(1.0) as i32;
    (0..=steps).map(|i| p.lerp(toward, i as f32 / steps as f32)).find(|q| !blocked(solids, cars, *q)).unwrap_or(p)
}

/// The points on the ground where a car may stop for a front: where a line out from the door meets a carriageway, one for each of
/// the directions, nearest first, out to [`KERB_REACH`].
pub fn kerb_candidates(streets: &Streets, door: Vec2) -> Vec<Vec2> {
    let steps = (KERB_REACH / KERB_STEP) as i32;
    let mut found: Vec<(f32, Vec2)> = (0..KERB_DIRECTIONS)
        .filter_map(|k| {
            let dir = Vec2::from_angle(k as f32 * std::f32::consts::TAU / KERB_DIRECTIONS as f32);
            (0..=steps).map(|i| door + dir * (i as f32 * KERB_STEP)).find(|p| streets.on_road(*p, 0.0)).map(|p| (p.distance(door), p))
        })
        .collect();
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found.into_iter().map(|(_, p)| p).collect()
}

/// Pulls a way straight where the ground allows: from each point, the farthest point within [`PULL`] steps that is clear of it.
fn straighten(solids: &World, cars: &[Obb], points: Vec<Vec2>) -> Vec<Vec2> {
    let last = points.len() - 1;
    let mut out = vec![points[0]];
    let mut i = 0;
    while i < last {
        let far = (i + PULL).min(last);
        let j = (i + 1..=far).rev().find(|&j| clear_of_cars(solids, cars, points[i], points[j])).unwrap_or(i + 1);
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

/// The square itself when it is free, else the nearest free square within [`SQUEEZE`] squares (rings out from it). None when there is none.
fn nearest_free(solids: &World, cars: &[Obb], ground: &mut Ground, c: (i32, i32)) -> Option<(i32, i32)> {
    for r in 0..=SQUEEZE {
        for dz in -r..=r {
            for dx in -r..=r {
                if dx.abs().max(dz.abs()) != r {
                    continue;
                }
                let n = (c.0 + dx, c.1 + dz);
                if ground.free(solids, cars, n) {
                    return Some(n);
                }
            }
        }
    }
    None
}

/// Which cells of the grid are free for a walker with the real radius. Kept across the ways worked out for one front, since they
/// share their ground.
#[derive(Default)]
pub struct Ground {
    free: HashMap<(i32, i32), bool>,
}

impl Ground {
    fn free(&mut self, solids: &World, cars: &[Obb], c: (i32, i32)) -> bool {
        *self.free.entry(c).or_insert_with(|| !blocked(solids, cars, centre(c)))
    }
}

/// Why there is no way on foot: the walker stands in no free ground near, or no way leads from the free ground to the goal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoWay {
    NoFreeGround,
    NoRoute,
}

/// A way on foot over the ground from `from` to `to`, with the real walker's radius: straight if the line is clear, else over the grid of
/// [`CELL`] squares with [`MARGIN`] of room round both points, with a cost on carriageways and within the cars' margins, and straightened
/// afterwards. An error says why there is none.
pub fn grid_way(streets: &Streets, solids: &World, cars: &[Obb], ground: &mut Ground, from: Vec2, to: Vec2) -> Result<Vec<Vec2>, NoWay> {
    if clear(solids, cars, from, to) {
        return Ok(vec![from, to]);
    }
    let (lo, hi) = (cell_of(from.min(to) - Vec2::splat(MARGIN)), cell_of(from.max(to) + Vec2::splat(MARGIN)));
    let inside = |c: (i32, i32)| c.0 >= lo.0 && c.0 <= hi.0 && c.1 >= lo.1 && c.1 <= hi.1;
    // A walker who stands in a squeeze (beside a car, a kerb or a wall) starts from the nearest free square, a few squares off.
    let start = nearest_free(solids, cars, ground, cell_of(from)).ok_or(NoWay::NoFreeGround)?;
    let goal = |c: (i32, i32)| centre(c).distance(to) < NEAR_DOOR && clear(solids, cars, centre(c), to);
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
            if !inside(n) || !ground.free(solids, cars, n) || shut_room(centre(n), from, to) {
                continue;
            }
            let diagonal = dx != 0 && dz != 0;
            // No cutting a corner: both squares beside a diagonal step are free too.
            if diagonal && !(ground.free(solids, cars, (c.0 + dx, c.1)) && ground.free(solids, cars, (c.0, c.1 + dz))) {
                continue;
            }
            let step = CELL * if diagonal { std::f32::consts::SQRT_2 } else { 1.0 };
            let road = if centre(n).distance(from) > 3.0 && streets.on_road(centre(n), 0.0) { ROAD_COST } else { 1.0 };
            let beside = if near_car(cars, centre(n)) { CAR_COST } else { 1.0 };
            let ng = g + step * road * beside;
            if best.get(&n).is_none_or(|&b| ng < b) {
                best.insert(n, ng);
                came.insert(n, c);
                open.push(Reverse(((ng + guess(n)).to_bits(), n)));
            }
        }
    }
    let mut cells = vec![end.ok_or(NoWay::NoRoute)?];
    while let Some(&prev) = came.get(cells.last().ok_or(NoWay::NoRoute)?) {
        cells.push(prev);
    }
    let mut points = vec![from];
    points.extend(cells.iter().rev().map(|&c| centre(c)));
    points.push(to);
    points.dedup_by(|a, b| a.distance(*b) < 0.01);
    Ok(straighten(solids, cars, points))
}

/// The lanes a car can drive from the nearest lane to each of these points, as a mark per lane.
pub fn reached_lanes(graph: &Graph, from: &[Vec2]) -> Vec<bool> {
    let starts: Vec<usize> = from.iter().filter_map(|h| graph.nearest(*h, None, REACH).map(|(e, _, _)| e)).collect();
    reached_from(graph, starts)
}

/// The lanes a car can drive from these lanes on, as a mark per lane.
fn reached_from(graph: &Graph, starts: Vec<usize>) -> Vec<bool> {
    let mut reached = vec![false; graph.edges.len()];
    let mut stack = starts;
    for &e in &stack {
        reached[e] = true;
    }
    while let Some(e) = stack.pop() {
        for &n in &graph.edges[e].next {
            if !reached[n] {
                reached[n] = true;
                stack.push(n);
            }
        }
    }
    reached
}

/// Whether a car can be driven to this point: the lane nearest to it is one the hideouts reach, and it is within [`LANE_NEAR`].
fn driveable(graph: &Graph, reached: &[bool], at: Vec2) -> bool {
    graph.nearest(at, None, LANE_NEAR).is_some_and(|(e, _, _)| reached[e])
}

/// The direction of the lane nearest to a point, as a car's yaw.
fn lane_heading(graph: &Graph, at: Vec2) -> f32 {
    graph.nearest(at, None, REACH).map_or(0.0, |(e, along, _)| {
        let path = &graph.edges[e].path;
        let len = path.length();
        let (a, b) = (path.sample((along - 0.5).max(0.0)).0, path.sample((along + 0.5).min(len)).0);
        heading(b - a)
    })
}

/// The points along the reached lanes within `reach` of the door, every few metres: the nearest [`FALLBACK_STOPS`].
fn lane_points(graph: &Graph, reached: &[bool], door: Vec2, reach: f32) -> Vec<Vec2> {
    let mut found: Vec<(f32, Vec2)> = vec![];
    for (e, edge) in graph.edges.iter().enumerate() {
        if !reached[e] {
            continue;
        }
        let len = edge.path.length();
        let mut along = 0.0;
        while along <= len {
            let p = edge.path.sample(along).0;
            let d = p.distance(door);
            if d <= reach {
                found.push((d, p));
            }
            along += LANE_STEP;
        }
    }
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found.into_iter().take(FALLBACK_STOPS).map(|(_, p)| p).collect()
}

/// A front's place for the car and its way on foot, worked out once: the kerb where the car stops, the direction of the lane there, and
/// the way from there to the door.
#[derive(Clone, Debug)]
pub struct Front {
    pub stop: Vec2,
    pub heading: f32,
    pub path: Vec<Vec2>,
    /// Where the car starts, when no road from a hideout reaches the stop: a lane point on the front's own road net, out of sight, 150 to
    /// 300 m away. None when a car drives from a hideout.
    pub spawn: Option<Vec2>,
}

/// Works a front out from the city. First the stops a car can drive to from a hideout (the kerb, or else the nearest reached lane within
/// [`FALLBACK_REACH`]), and the way on foot to the door with the shortest walk, at most [`FOOT_MAX`] (or [`FOOT_MAX_NO_DOOR`] when the
/// front has no door anchor). When none of them has such a way, the front's own road net is used, and the car starts on it, out of sight
/// ([`spawn_point`]). None when no stop has a way. Done once per front, when the table is written; a run reads it.
pub fn work_out(
    streets: &Streets,
    solids: &World,
    graph: &Graph,
    reached: &[bool],
    folder: &Path,
    shop: &str,
    counter: Vec2,
) -> Option<Front> {
    let door = door_of(folder, shop, counter);
    let limit = if has_door(folder, shop) { FOOT_MAX } else { FOOT_MAX_NO_DOOR };
    if let Some(front) = best_stop(streets, solids, graph, reached, door, limit) {
        return Some(front);
    }
    // The lane nearest the door, and the lanes a car can drive from it: the road net the front stands on.
    let (lane, _, _) = graph.nearest(door, None, FALLBACK_REACH)?;
    let net = reached_from(graph, vec![lane]);
    let mut front = best_stop(streets, solids, graph, &net, door, limit)?;
    front.spawn = Some(spawn_point(graph, &net, front.stop)?);
    Some(front)
}

/// The stop with the shortest way on foot to the door, among the stops a car can drive to on these lanes.
fn best_stop(streets: &Streets, solids: &World, graph: &Graph, reached: &[bool], door: Vec2, limit: f32) -> Option<Front> {
    let mut ground = Ground::default();
    let kerbs: Vec<Vec2> = kerb_candidates(streets, door).into_iter().filter(|k| driveable(graph, reached, *k)).collect();
    let stops = if kerbs.is_empty() { lane_points(graph, reached, door, FALLBACK_REACH) } else { kerbs };
    stops
        .into_iter()
        .filter_map(|stop| grid_way(streets, solids, &[], &mut ground, stop, door).ok().map(|path| (length(&path), stop, path)))
        .filter(|(len, _, _)| *len <= limit)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, stop, path)| Front { stop, heading: lane_heading(graph, stop), path, spawn: None })
}

/// A lane point on these lanes 150 to 300 m from the stop, from which a car can drive to it: the nearest one to 150 m.
fn spawn_point(graph: &Graph, net: &[bool], stop: Vec2) -> Option<Vec2> {
    let mut found: Vec<(f32, Vec2)> = vec![];
    for (e, edge) in graph.edges.iter().enumerate() {
        if !net[e] {
            continue;
        }
        let len = edge.path.length();
        let mut along = 0.0;
        while along <= len {
            let p = edge.path.sample(along).0;
            let d = p.distance(stop);
            if (SPAWN_NEAR..=SPAWN_FAR).contains(&d) {
                found.push((d, p));
            }
            along += LANE_STEP;
        }
    }
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found.into_iter().take(SPAWN_TRIES).find(|(_, p)| line(graph, *p, stop).is_some()).map(|(_, p)| p)
}

/// What a walker on foot is doing this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Walked {
    Walking,
    Arrived,
    /// No progress for [`STUCK`] seconds, or no way at all: a new way is planned, or after [`TRIES`] the walker gives up.
    Stuck,
}

/// A way on foot, walked point by point. `tries` are the searches made for its goal. A search that found no way leaves an empty path,
/// and `since` is when it failed.
#[derive(Clone, Debug)]
pub struct Foot {
    path: Vec<Vec2>,
    leg: usize,
    best: f32,
    since: f64,
    /// How many searches have been made for the goal, the first included.
    pub tries: u8,
}

impl Foot {
    pub fn new(path: Vec<Vec2>, now: f64, tries: u8) -> Foot {
        Foot { path, leg: 0, best: f32::INFINITY, since: now, tries }
    }

    fn has_path(&self) -> bool {
        !self.path.is_empty()
    }

    /// Walks on from `at` along the way, and says how it goes. `reach` is how near the goal counts as arrived, and `turn` how near a point
    /// the walker turns to the next. Needs a path.
    pub fn walk(&mut self, at: Vec2, now: f64, reach: f32, turn: f32, walk: &mut Walk) -> Walked {
        let last = self.path.len() - 1;
        if self.leg < last && self.path[self.leg].distance(at) < turn {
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

/// A walk to one goal on foot: its way, or the searches so far when there is none.
#[derive(Clone, Debug)]
pub struct Way {
    goal: Vec2,
    foot: Foot,
    /// Whether the walker's body centre has been said to be inside a standing car: said once for this walk.
    inside_said: bool,
}

impl Way {
    pub fn new(goal: Vec2, path: Vec<Vec2>, now: f64, tries: u8) -> Way {
        Way { goal, foot: Foot::new(path, now, tries), inside_said: false }
    }

    /// A goal not searched for yet.
    fn unsearched(goal: Vec2) -> Way {
        Way::new(goal, vec![], f64::NEG_INFINITY, 0)
    }
}

#[cfg(test)]
thread_local! {
    static SEARCHES: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// Counts a search, for the tests: the number of searches a walk makes.
fn counted() {
    #[cfg(test)]
    SEARCHES.with(|n| n.set(n.get() + 1));
}

/// One search for the way on foot to the goal of `w`, from `at`: its way, or the failure, which counts as a try.
fn search(w: &mut Way, streets: &Streets, solids: &World, cars: &[Obb], at: Vec2, now: f64) {
    counted();
    let tries = w.foot.tries.saturating_add(1);
    w.foot = match grid_way(streets, solids, cars, &mut Ground::default(), at, w.goal) {
        Ok(path) => {
            info!("walk: planned from {at:?} to {:?}: {} points, try {tries} of {TRIES}", w.goal, path.len());
            Foot::new(path, now, tries)
        }
        Err(why) => {
            info!("walk: no way on foot from {at:?} to {:?}: {why:?}, try {tries} of {TRIES}", w.goal);
            Foot::new(vec![], now, tries)
        }
    };
}

/// Walks a person on foot to `goal` (see [`grid_way`]). A search is made from where they stand, at most one a frame (`may_plan`). A
/// search that finds no way is remembered: the next is at least [`RETRY`] s later, and after [`TRIES`] searches the walk is stuck for
/// good, and the caller goes back. A walker stuck on a way is given a new search after a short wait, up to the same tries.
pub fn walk_on_foot(
    way: &mut Option<Way>,
    streets: &Streets,
    solids: &World,
    cars: &[Obb],
    may_plan: &mut bool,
    at: Vec2,
    goal: Vec2,
    reach: f32,
    now: f64,
    walk: &mut Walk,
) -> Walked {
    if way.as_ref().is_none_or(|w| w.goal.distance(goal) > 0.01) {
        *way = Some(Way::unsearched(goal));
    }
    // Already there: an officer who stands beside his car, where he is to get in, needs no way. Planning one from a spot inside the
    // car's margin finds none, and three such searches would take him off for good.
    if at.distance(goal) < reach {
        *walk = Walk::default();
        return Walked::Arrived;
    }
    let w = way.as_mut().expect("a way is kept above");
    if !w.foot.has_path() {
        if w.foot.tries >= TRIES {
            *walk = Walk::default();
            return Walked::Stuck;
        }
        if *may_plan && now - w.foot.since >= RETRY {
            *may_plan = false;
            search(w, streets, solids, cars, at, now);
        }
        if !w.foot.has_path() {
            *walk = Walk::default();
            return Walked::Walking;
        }
    }
    // A walker whose body centre is in a standing car's box has walked into it: said once per walk, so a play shows it. Brushing a
    // car's side (within the radius, but the centre outside) is not said.
    if !w.inside_said && cars.iter().any(|c| in_car(c, at)) {
        w.inside_said = true;
        info!("walk: walker at {at:?} is inside a standing car's box");
    }
    // Beside a standing car the walker turns near the point, so that he does not cut the car's corner.
    let turn = if w.foot.has_path() && near_car(cars, w.foot.path[w.foot.leg]) { CORNER_NEAR } else { REACHED };
    match w.foot.walk(at, now, reach, turn, walk) {
        Walked::Stuck if w.foot.tries >= TRIES => {
            info!("walk: stuck at {at:?} for good (tries {})", w.foot.tries);
            Walked::Stuck
        }
        Walked::Stuck => {
            info!("walk: stuck at {at:?} for {STUCK} s, try {} of {TRIES}: searching again", w.foot.tries);
            w.foot = Foot::new(vec![], now, w.foot.tries);
            *walk = Walk::default();
            Walked::Walking
        }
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

    #[test]
    fn a_walker_whose_way_is_blocked_gets_a_new_way() {
        // A walker who never moves: every way is stuck. Each frame may plan once, as the game's frame does.
        let solids = World::from_boxes(vec![]);
        let streets = Streets::default();
        let (goal, at) = (Vec2::new(10.0, 0.0), Vec2::ZERO);
        let (mut way, mut walk) = (None, Walk::default());
        let mut outcomes = vec![];
        for frame in 0..200 {
            let now = frame as f64 * 0.1;
            let mut may_plan = true;
            let got = walk_on_foot(&mut way, &streets, &solids, &[], &mut may_plan, at, goal, 1.5, now, &mut walk);
            outcomes.push(got);
            if got == Walked::Stuck {
                break;
            }
        }
        let tries = way.as_ref().map(|w| w.foot.tries);
        assert_eq!(tries, Some(TRIES), "a blocked way is planned again until the tries are spent");
        assert_eq!(outcomes.last(), Some(&Walked::Stuck), "and then the walk is stuck for good");
        assert!(outcomes.iter().filter(|o| **o == Walked::Walking).count() > 1, "the walker walks on between the tries");
    }
    #[test]
    fn a_walker_goes_round_a_standing_car_and_arrives() {
        // A car across the line from the walker to the door (its length is across the line), and no other solid thing.
        let solids = World::from_boxes(vec![]);
        let streets = Streets::default();
        let car = car_box(Vec3::new(5.0, 0.0, 0.0), 0.0, Vec3::new(1.0, 0.7, 2.5));
        let cars = [car];
        let (from, to) = (Vec2::ZERO, Vec2::new(10.0, 0.0));
        assert!(!clear(&solids, &cars, from, to), "the straight line runs into the car");
        let path = grid_way(&streets, &solids, &cars, &mut Ground::default(), from, to).expect("a way round the car");
        assert!(path.iter().any(|p| p.y.abs() > 2.5), "the way goes round the car: {path:?}");
        assert!(path.windows(2).all(|w| clear(&solids, &cars, w[0], w[1])), "no step of the way runs into the car: {path:?}");
        // Walked with the game's own movement: the walker moves along `walk.way` at `walk.speed`, and never stands in the car.
        let (mut at, mut walk, mut now) = (from, Walk::default(), 0.0f64);
        let mut foot = Foot::new(path, now, 1);
        let mut outcome = Walked::Walking;
        for _ in 0..3000 {
            outcome = foot.walk(at, now, 1.5, REACHED, &mut walk);
            if outcome != Walked::Walking {
                break;
            }
            at += walk.way * walk.speed * 0.1;
            now += 0.1;
            assert!(!blocked(&solids, &cars, at), "the walker stood in the car at {at:?}");
        }
        assert_eq!(outcome, Walked::Arrived, "the walker arrives at the door, at {at:?}");
    }

    #[test]
    fn a_closed_goal_is_searched_for_a_few_times_only() {
        // The goal is inside a solid box, so no way leads to it. Every frame may search, for a minute.
        let solids = World::from_boxes(vec![Obb::new(Vec3::new(10.0, 1.0, 0.0), Vec3::new(4.0, 2.0, 4.0), 0.0, 0.0, Kind::Solid)]);
        let streets = Streets::default();
        let (goal, at) = (Vec2::new(10.0, 0.0), Vec2::ZERO);
        let (mut way, mut walk) = (None, Walk::default());
        SEARCHES.with(|n| n.set(0));
        let mut last = Walked::Walking;
        for frame in 0..600 {
            let mut may_plan = true;
            last = walk_on_foot(&mut way, &streets, &solids, &[], &mut may_plan, at, goal, 1.5, frame as f64 * 0.1, &mut walk);
        }
        let searches = SEARCHES.with(|n| n.get());
        assert!(searches <= TRIES as u32, "a closed goal is searched for {searches} times in 60 s");
        assert_eq!(last, Walked::Stuck, "and then the walk is given up");
    }

    #[test]
    fn a_point_inside_a_car_is_in_it_and_one_outside_is_not() {
        let car = car_box(Vec3::ZERO, 0.0, Vec3::new(1.0, 0.7, 2.5));
        assert!(in_car(&car, Vec2::ZERO), "the middle of the car");
        assert!(in_car(&car, Vec2::new(0.9, 2.0)), "inside, near a corner");
        assert!(!in_car(&car, Vec2::new(1.5, 0.0)), "half a metre outside the side");
    }

    #[test]
    fn a_shut_door_is_no_wall_and_a_way_goes_through_it() {
        let wall = || Obb::new(Vec3::new(5.0, 1.0, 0.0), Vec3::new(0.2, 2.0, 6.0), 0.0, 0.0, Kind::Solid);
        let mut door = wall();
        door.gives = true;
        let open = World::from_boxes(vec![door]);
        let shut = World::from_boxes(vec![wall()]);
        assert!(!blocked(&open, &[], Vec2::new(5.0, 0.0)), "a door that opens is passed through");
        assert!(blocked(&shut, &[], Vec2::new(5.0, 0.0)), "a wall is not");
        let way = grid_way(&Streets::default(), &open, &[], &mut Ground::default(), Vec2::ZERO, Vec2::new(10.0, 0.0));
        assert!(way.is_ok(), "the way goes through the door: {way:?}");
    }

    #[test]
    fn a_walker_gets_in_a_car_from_the_side_nearest_him() {
        let solids = World::from_boxes(vec![]);
        let cars = [car_box(Vec3::new(5.0, 0.0, 0.0), 0.0, Vec3::new(1.0, 0.7, 2.5))];
        let west = beside_car(&solids, &cars, Vec2::new(5.0, 0.0), 0.0, 1.0, Vec2::ZERO);
        assert!((5.0 - west.x - 2.48).abs() < 0.01 && west.y.abs() < 0.01, "the west side, out of the car: {west:?}");
        assert!(!blocked(&solids, &cars, west), "the spot is free");
        let east = beside_car(&solids, &cars, Vec2::new(5.0, 0.0), 0.0, 1.0, Vec2::new(10.0, 0.0));
        assert!((east.x - 5.0 - 2.48).abs() < 0.01, "the east side for a walker there: {east:?}");
    }

    #[test]
    fn a_walker_gets_in_from_the_far_side_when_the_near_one_is_walled_off() {
        // The door faces west, where a wall stands across the side; the east side is free.
        let wall = Obb::new(Vec3::new(2.5, 1.0, 0.0), Vec3::new(0.6, 2.0, 6.0), 0.0, 0.0, Kind::Solid);
        let solids = World::from_boxes(vec![wall]);
        let cars = [car_box(Vec3::new(5.0, 0.0, 0.0), 0.0, Vec3::new(1.0, 0.7, 2.5))];
        let spot = beside_car(&solids, &cars, Vec2::new(5.0, 0.0), 0.0, 1.0, Vec2::ZERO);
        assert!((spot.x - 7.48).abs() < 0.01, "the walled side is not taken, the east one is: {spot:?}");
        assert!(!blocked(&solids, &cars, spot), "the spot is free");
    }

    #[test]
    fn a_walker_starting_in_his_own_car_gets_out_between_two_parked_cars() {
        // His own car, a parked car 1 m in front and one 1 m behind, and a house wall on the east side.
        let solids = World::from_boxes(vec![Obb::new(Vec3::new(3.5, 1.0, 0.0), Vec3::new(1.0, 2.0, 20.0), 0.0, 0.0, Kind::Solid)]);
        let half = Vec3::new(1.0, 0.7, 2.5);
        let cars =
            [car_box(Vec3::ZERO, 0.0, half), car_box(Vec3::new(0.0, 0.0, 6.0), 0.0, half), car_box(Vec3::new(0.0, 0.0, -6.0), 0.0, half)];
        let (from, to) = (Vec2::ZERO, Vec2::new(-6.0, 0.0));
        let path = grid_way(&Streets::default(), &solids, &cars, &mut Ground::default(), from, to).expect("a way out of the car");
        assert_eq!(path.last().copied(), Some(to));
        assert!(path.iter().skip(1).all(|p| !blocked(&solids, &cars, *p)), "every point after the start is free: {path:?}");
    }
}

#[cfg(test)]
mod city_tests {
    use super::*;
    use oc_city::{collide::World, export::City};
    use oc_economy::shops::SHOPS;
    use oc_hideouts::layout::{LAYOUTS, Layout};
    use oc_laundry::ways::{self, FrontWay};
    use oc_people::streets::Streets;
    use std::{fmt::Write as _, time::Instant};

    /// The fronts with no way (no road leads to them, or no way on foot within the limits). They are not offered: the phone does not
    /// list them. At most one, by name.
    const NO_WAY: [&str; 1] = ["stall-beach"];

    fn out_of(hideout: &Layout) -> Vec2 {
        flat(hideout.open.first().map_or(hideout.at, |b| (b.0 + b.1) / 2.0))
    }

    struct City3 {
        folder: std::path::PathBuf,
        solids: World,
        streets: Streets,
        graph: Graph,
    }

    fn the_city() -> Option<City3> {
        let folder = oc_city::export::folder();
        if !folder.join("graph.json").is_file() {
            return None;
        }
        let city = City::read(&folder).unwrap();
        let solids = World::from_city(&city);
        let streets = Streets::read(&folder, &city, &solids).unwrap();
        let graph = Graph::read(&std::fs::read_to_string(folder.join("graph.json")).unwrap()).unwrap();
        Some(City3 { folder, solids, streets, graph })
    }

    /// Works every front out from the city: the stop, the heading and the way, for each front that has one.
    fn all_fronts(c: &City3) -> Vec<(&'static str, Option<Front>)> {
        let hideouts: Vec<Vec2> = LAYOUTS.iter().map(out_of).collect();
        let reached = reached_lanes(&c.graph, &hideouts);
        SHOPS.iter().map(|shop| (shop.id, work_out(&c.streets, &c.solids, &c.graph, &reached, &c.folder, shop.id, shop.counter))).collect()
    }

    /// Writes the table of the fronts' ways (`crates/oc-laundry/src/ways_table.rs`) from the city. Run by hand once the city changes:
    /// `cargo test -p opencity-bevy --lib write_the_fronts_table -- --ignored`.
    #[test]
    #[ignore = "writes the generated table from the city, by hand"]
    fn write_the_fronts_table() {
        let Some(c) = the_city() else { return };
        let mut out = String::from(
            "//! The fronts' ways, generated from the city by `cargo test -p opencity-bevy --lib write_the_fronts_table -- --ignored`.\n\
             //! Do not edit by hand. A front that is not here has no way, and is not offered. See `ways.rs`.\n\n\
             pub const TABLE: &[(&str, [f32; 2], f32, Option<[f32; 2]>, &[[f32; 2]])] = &[\n",
        );
        let mut written = 0;
        for (id, front) in all_fronts(&c) {
            let Some(front) = front else { continue };
            written += 1;
            let path: Vec<String> = front.path.iter().map(|p| format!("[{:?}, {:?}]", p.x, p.y)).collect();
            let spawn = front.spawn.map_or("None".to_string(), |p| format!("Some([{:?}, {:?}])", p.x, p.y));
            let _ = writeln!(
                out,
                "    ({id:?}, [{:?}, {:?}], {:?}, {spawn}, &[{}]),",
                front.stop.x,
                front.stop.y,
                front.heading,
                path.join(", ")
            );
        }
        out.push_str("];\n");
        let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("crates/oc-laundry/src/ways_table.rs");
        std::fs::write(&file, out).unwrap();
        println!("wrote {written} fronts to {}", file.display());
    }

    /// Looks for the raid's camera on the real city. For every front: a spot on foot 8 to 16 m out from its door, up to 60 degrees to
    /// either side of the door's outward normal, with the eye 2 to 4 m up, out in the open (no room and no roof over it), and a clear
    /// line from the eye to the door and to the car's stop. Prints the best five, with the yaw that faces the door.
    /// Run by hand: `cargo test -p opencity-bevy --lib find_the_raid_camera -- --ignored --nocapture`.
    #[test]
    #[ignore = "looks for the raid camera on the real city, by hand"]
    fn find_the_raid_camera() {
        let Some(c) = the_city() else { return };
        let mut best: Vec<(f32, String)> = Vec::new();
        for (id, front) in all_fronts(&c) {
            let Some(front) = front else { continue };
            let Some(shop) = SHOPS.iter().find(|s| s.id == id) else { continue };
            let door = *front.path.last().expect("a way ends at the door");
            let Some(normal) = (door - shop.counter).try_normalize() else { continue };
            let door3 = Vec3::new(door.x, c.solids.ground(door, 4.0, 0.3) + 1.2, door.y);
            let stop3 = Vec3::new(front.stop.x, c.solids.ground(front.stop, 4.0, 0.3) + 1.2, front.stop.y);
            for d in 8..=16 {
                let d = d as f32;
                for k in -12..=12 {
                    let turn = k as f32 * 5.0_f32.to_radians();
                    let p = door + Vec2::from_angle(normal.to_angle() + turn) * d;
                    if rooms().iter().any(|r| r.holds(p)) || !c.solids.walks(p, 0.3) {
                        continue;
                    }
                    let ground = c.solids.ground(p, 4.0, 0.3);
                    for h in [2.0_f32, 3.0, 4.0] {
                        let eye = Vec3::new(p.x, ground + h, p.y);
                        // Open sky over it: no room, no roof, no awning.
                        if c.solids.ceiling(p, ground + 0.5) < eye.y + 0.5 {
                            continue;
                        }
                        let clear = |to: Vec3| {
                            let v = to - eye;
                            let len = v.length();
                            len < 0.1 || c.solids.sweep(eye, v / len, len, 0.1) > len - 0.1
                        };
                        if !clear(door3) || !clear(stop3) {
                            continue;
                        }
                        let yaw = (door.x - p.x).atan2(door.y - p.y).to_degrees();
                        let score = (d - 12.0).abs() + turn.to_degrees().abs() / 10.0 + (h - 2.0);
                        best.push((
                            score,
                            format!(
                                "{id}: at ({:.1}, {:.1}) d {d:.0} m turn {:.0} deg eye {h:.0} m up, yaw {yaw:.0}",
                                p.x,
                                p.y,
                                turn.to_degrees()
                            ),
                        ));
                    }
                }
            }
        }
        best.sort_by(|a, b| a.0.total_cmp(&b.0));
        println!("{} spots in all; the best five:", best.len());
        for (score, line) in best.iter().take(5) {
            println!("score {score:.2}: {line}");
        }
        println!("the barber's best five:");
        for (score, line) in best.iter().filter(|(_, l)| l.starts_with("barber:")).take(5) {
            println!("score {score:.2}: {line}");
        }
    }

    /// Walks from each front's counter to its car and back: no point of the way lies in another shop's room, for every front on the
    /// real city. The walker goes out of his own shop by its door, and does not cut through the next one.
    #[test]
    fn the_walk_to_a_car_goes_through_no_other_shop_on_the_real_city() {
        let Some(c) = the_city() else { return };
        let mut walked = 0;
        let fronts = all_fronts(&c);
        for shop in SHOPS {
            let Some(front) = fronts.iter().find(|(id, _)| *id == shop.id).and_then(|(_, f)| f.as_ref()) else { continue };
            for (from, to) in [(shop.counter, front.stop), (front.stop, shop.counter)] {
                let path = grid_way(&c.streets, &c.solids, &[], &mut Ground::default(), from, to)
                    .unwrap_or_else(|why| panic!("{}: no way from {from:?} to {to:?}: {why:?}", shop.id));
                walked += 1;
                for pair in path.windows(2) {
                    let steps = (pair[0].distance(pair[1]) / 0.25).ceil().max(1.0) as i32;
                    for i in 0..=steps {
                        let p = pair[0].lerp(pair[1], i as f32 / steps as f32);
                        assert!(!shut_room(p, from, to), "{}: the way from {from:?} to {to:?} goes through another shop at {p:?}", shop.id);
                    }
                }
            }
        }
        assert!(walked > 0, "some front on the real city has a car and a way");
    }

    /// The table fits the city: every front the city gives a way has the same stop, heading and way in the table, every front without one
    /// is not in it, and the way is free at every step with the real walker's radius.
    #[test]
    fn the_fronts_table_fits_the_city() {
        let Some(c) = the_city() else { return };
        let started = Instant::now();
        let fronts = all_fronts(&c);
        let worst_ms = started.elapsed().as_secs_f32() * 1000.0 / SHOPS.len() as f32;
        let mut problems = vec![];
        let mut missing = vec![];
        let mut longest = 0f32;
        for (id, front) in &fronts {
            let entry: Option<FrontWay> = ways::way(id);
            match (front, entry) {
                (None, None) => missing.push(*id),
                (Some(_), None) => problems.push(format!("{id}: the city gives a way but the table has none")),
                (None, Some(_)) => problems.push(format!("{id}: the table has a way the city does not give")),
                (Some(f), Some(e)) => {
                    let table: Vec<Vec2> = e.path.iter().map(|p| Vec2::new(p[0], p[1])).collect();
                    if f.stop.distance(Vec2::from_array(e.stop)) > 0.05
                        || (f.heading - e.heading).abs() > 0.01
                        || f.spawn.map(|p| p.to_array()) != e.spawn
                    {
                        problems.push(format!("{id}: stop or heading moved"));
                    }
                    if table.len() != f.path.len() || table.iter().zip(&f.path).any(|(a, b)| a.distance(*b) > 0.05) {
                        problems.push(format!("{id}: the way moved"));
                    }
                    if f.path.windows(2).any(|w| !clear(&c.solids, &[], w[0], w[1])) {
                        problems.push(format!("{id}: a step of the way is blocked"));
                    }
                    longest = longest.max(length(&f.path));
                }
            }
        }
        // Every served front can be driven to: from every hideout, or, where no hideout's road reaches it, from its spawn point.
        let mut no_drive = vec![];
        for (id, _) in fronts.iter().filter(|(id, _)| ways::way(id).is_some()) {
            let entry = ways::way(id).unwrap();
            let stop = Vec2::from_array(entry.stop);
            let from_hideouts = LAYOUTS.iter().all(|h| line(&c.graph, out_of(h), stop).is_some());
            let from_spawn = entry.spawn.is_some_and(|p| line(&c.graph, Vec2::from_array(p), stop).is_some());
            if !from_hideouts && !from_spawn {
                no_drive.push(format!("{id}: no drive from any hideout or from its spawn point"));
            }
        }
        println!(
            "fronts {}: served {}, missing {missing:?}; worst front {worst_ms:.2} ms; longest way {longest:.1} m",
            SHOPS.len(),
            ways::all().count()
        );
        println!("problems ({}): {problems:?}", problems.len());
        println!("no drive ({}): {no_drive:?}", no_drive.len());
        assert!(problems.is_empty(), "the table does not fit the city: {problems:?}");
        assert!(no_drive.is_empty(), "a served front has no drive from a hideout: {no_drive:?}");
        assert!(missing.len() <= NO_WAY.len() && missing.iter().all(|m| NO_WAY.contains(m)), "fronts with no way, not named: {missing:?}");
    }

    /// Every front with a way has its door joined to its counter: a way on foot from the door in to the counter's free point, and back out.
    /// Shut doors open for a walker, so they are no wall.
    #[test]
    fn every_front_goes_in_at_the_door_and_back_out() {
        let Some(c) = the_city() else { return };
        let mut not_joined = vec![];
        for shop in SHOPS.iter().filter(|s| ways::way(s.id).is_some()) {
            let door = door_of(&c.folder, shop.id, shop.counter);
            let inside = free_point(&c.solids, &[], shop.counter, door);
            let there = grid_way(&c.streets, &c.solids, &[], &mut Ground::default(), door, inside);
            let back = grid_way(&c.streets, &c.solids, &[], &mut Ground::default(), inside, door);
            if there.is_err() || back.is_err() {
                not_joined.push(format!("{}: in {:?}, out {:?}", shop.id, there.err(), back.err()));
            }
        }
        assert!(not_joined.is_empty(), "fronts whose door and counter are not joined: {not_joined:?}");
    }

    /// The courier's walk from the real stop of the barber's front to its door, on the joined city.
    #[test]
    fn the_courier_walks_from_the_real_stop_to_the_barbers_door() {
        let Some(c) = the_city() else { return };
        let entry = ways::way("barber").expect("the barber has a way");
        let stop = Vec2::from_array(entry.stop);
        let door = door_of(&c.folder, "barber", stop);
        let path = grid_way(&c.streets, &c.solids, &[], &mut Ground::default(), stop, door);
        assert!(path.is_ok(), "from the stop {stop:?} to the door {door:?}: {path:?}");
    }

    #[test]
    fn a_car_that_is_held_brakes_and_goes_on_when_the_way_is_clear() {
        let nose = ahead(0.0);
        let line = vec![Vec2::ZERO, nose * 100.0];
        let at = Vec2::ZERO;
        let (mut leg, speed) = (1, 5.0);
        // Something stands 4 m ahead: the car brakes.
        let held = held_by(at, 0.0, [(1u8, nose * 4.0)].into_iter(), 8.0, 1.8).map(|(d, _)| d);
        assert_eq!(held, Some(4.0));
        assert!(drive_pedals_held(&line, &mut leg, at, 0.0, speed, held).drive < 0.0, "held: brakes");
        // The way is clear again: it goes on.
        assert!(drive_pedals_held(&line, &mut leg, at, 0.0, speed, None).drive > 0.0, "clear: goes on");
    }

    #[test]
    fn what_is_in_the_way_holds_a_car_only_in_front_and_within_reach_and_lane() {
        let nose = ahead(0.0);
        let side = Vec2::new(-nose.y, nose.x);
        let at = Vec2::ZERO;
        let one = |p: Vec2| held_by(at, 0.0, [((), p)].into_iter(), 8.0, 1.8).is_some();
        assert!(one(nose * 5.0), "in front, in reach, in the lane: kept");
        assert!(!one(-nose * 5.0), "behind: not in the way");
        assert!(!one(nose * 20.0), "in front but beyond reach: not yet");
        assert!(!one(nose * 5.0 + side * 4.0), "in front but in the next lane");
    }
}
