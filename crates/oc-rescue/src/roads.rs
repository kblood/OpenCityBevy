//! The road graph from graph.json, ways through it for a car with a siren, and the drawn-out path a car follows.

use crate::{ahead, flat, wrap, yaw_of};
use glam::{Vec2, Vec3};
use serde::Deserialize;
use std::{cmp::Reverse, collections::BinaryHeap, collections::HashMap};

/// Driving against the traffic costs this much more.
const WRONG_WAY: f32 = 1.35;
const TURN: f32 = 18.0;
/// Turning the car round in the road.
const ABOUT: f32 = 120.0;
/// To get past a place where it has found no way through before.
const SHUT: f32 = 1000.0;
/// What stands so near to a lane shuts it.
const BLOCKS: f32 = 5.0;
const SPACING: f32 = 2.5;

#[derive(Clone, Debug)]
pub struct Edge {
    pub id: String,
    pub from: u32,
    pub to: u32,
    pub path: Path,
    /// A lane between junctions, not a way through one.
    pub lane: bool,
    pub turns: bool,
    pub speed: f32,
}

/// A line of points with the distance along it.
#[derive(Clone, Debug, Default)]
pub struct Path {
    pts: Vec<Vec2>,
    at: Vec<f32>,
}
impl Path {
    pub fn new(points: impl IntoIterator<Item = Vec2>) -> Path {
        let mut p = Path::default();
        points.into_iter().for_each(|q| p.push(q));
        p
    }
    fn push(&mut self, q: Vec2) {
        match self.pts.last() {
            Some(last) if last.distance(q) < 0.05 => {}
            Some(last) => {
                self.at.push(self.at[self.at.len() - 1] + last.distance(q));
                self.pts.push(q);
            }
            None => {
                self.pts.push(q);
                self.at.push(0.0);
            }
        }
    }
    pub fn length(&self) -> f32 {
        self.at.last().copied().unwrap_or(0.0)
    }
    pub fn points(&self) -> &[Vec2] {
        &self.pts
    }
    pub fn end(&self) -> Option<Vec2> {
        self.pts.last().copied()
    }
    /// The point `s` metres along, and the heading there.
    pub fn sample(&self, s: f32) -> (Vec2, f32) {
        if self.pts.len() < 2 {
            return (self.pts.first().copied().unwrap_or_default(), 0.0);
        }
        let i = self.at.partition_point(|a| *a <= s).clamp(1, self.pts.len() - 1);
        let (a, b) = (self.pts[i - 1], self.pts[i]);
        let t = ((s - self.at[i - 1]) / (self.at[i] - self.at[i - 1])).clamp(0.0, 1.0);
        (a.lerp(b, t), yaw_of(b - a))
    }
    /// The nearest place on the path between `from` and `to` metres: how far along, and how far off.
    pub fn project(&self, p: Vec2, from: f32, to: f32) -> (f32, f32) {
        let mut best = (from.clamp(0.0, self.length()), f32::INFINITY);
        for i in 1..self.pts.len() {
            if self.at[i] < from || self.at[i - 1] > to {
                continue;
            }
            let (a, d) = (self.pts[i - 1], self.pts[i] - self.pts[i - 1]);
            let t = ((p - a).dot(d) / d.length_squared()).clamp(0.0, 1.0);
            let off = p.distance(a + d * t);
            if off < best.1 {
                best = (self.at[i - 1] + (self.at[i] - self.at[i - 1]) * t, off);
            }
        }
        best
    }
    pub fn nearest(&self, p: Vec2) -> (f32, f32) {
        self.project(p, 0.0, f32::INFINITY)
    }
    fn append(&mut self, edge: &Path, from: f32, to: f32) {
        let steps = ((to - from).abs() / SPACING).ceil().max(1.0) as u32;
        (0..=steps).for_each(|i| self.push(edge.sample(from + (to - from) * i as f32 / steps as f32).0));
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Point {
    Named { x: f32, z: f32 },
    Pair([f32; 2]),
}
impl Point {
    fn flat(&self) -> Vec2 {
        match *self {
            Point::Named { x, z } => Vec2::new(x, z),
            Point::Pair(p) => Vec2::from(p),
        }
    }
}
#[derive(Deserialize)]
struct Row {
    id: String,
    kind: String,
    from: String,
    to: String,
    path: Vec<Point>,
    #[serde(default)]
    turn: Option<String>,
    #[serde(default, rename = "uTurn")]
    u_turn: bool,
    #[serde(default, rename = "speedLimit")]
    speed: Option<f32>,
}
#[derive(Deserialize)]
struct File {
    lanes: Vec<Row>,
}

/// A place on an edge: which, how far along, how far beside it.
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub edge: usize,
    pub s: f32,
    pub off: f32,
}

#[derive(Default)]
pub struct Roads {
    pub edges: Vec<Edge>,
    nodes: Vec<Vec2>,
    /// The edges that leave and reach each node.
    out: Vec<Vec<usize>>,
    into: Vec<Vec<usize>>,
}

#[derive(PartialEq)]
struct Cost(f32);
impl Eq for Cost {}
impl PartialOrd for Cost {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Cost {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.0.total_cmp(&other.0)
    }
}

impl Roads {
    pub fn parse(text: &str) -> Result<Roads, String> {
        let file: File = serde_json::from_str(text).map_err(|e| format!("graph.json: {e}"))?;
        let (mut names, mut roads) = (HashMap::<String, u32>::new(), Roads::default());
        for row in file.lanes {
            let pts: Vec<Vec2> = row.path.iter().map(Point::flat).collect();
            let (lane, turns) = (row.kind == "lane", row.u_turn || row.turn.is_some_and(|t| t != "straight"));
            let path = match pts[..] {
                // Three points of a way through a junction are a curve with its handle in the middle.
                [a, m, b] if !lane => Path::new((0..=10).map(|i| {
                    let t = i as f32 / 10.0;
                    a.lerp(m, t).lerp(m.lerp(b, t), t)
                })),
                _ => Path::new(pts.iter().copied()),
            };
            if path.points().len() < 2 {
                continue;
            }
            let (first, last) = (path.points()[0], path.end().unwrap_or_default());
            let mut node = |name: String, p: Vec2| {
                *names.entry(name).or_insert_with(|| {
                    roads.nodes.push(p);
                    roads.out.push(vec![]);
                    roads.into.push(vec![]);
                    roads.nodes.len() as u32 - 1
                })
            };
            let (from, to) = (node(row.from, first), node(row.to, last));
            let i = roads.edges.len();
            roads.out[from as usize].push(i);
            roads.into[to as usize].push(i);
            roads.edges.push(Edge { id: row.id, from, to, path, lane, turns, speed: row.speed.unwrap_or(11.2) });
        }
        Ok(roads)
    }

    pub fn next(&self, edge: usize) -> &[usize] {
        &self.out[self.edges[edge].to as usize]
    }

    /// The nearest lane or crossing. With `yaw`, only those that run that way.
    pub fn nearest(&self, p: Vec2, yaw: Option<f32>, lanes_only: bool) -> Option<Spot> {
        let mut best: Option<Spot> = None;
        for (i, e) in self.edges.iter().enumerate().filter(|(_, e)| e.lane || !lanes_only) {
            let reach = best.map_or(f32::INFINITY, |b| b.off) + e.path.length();
            if e.path.points()[0].distance_squared(p) > reach * reach {
                continue;
            }
            let (s, off) = e.path.nearest(p);
            if best.is_none_or(|b| off < b.off) && yaw.is_none_or(|y| wrap(e.path.sample(s).1 - y).cos() > 0.5) {
                best = Some(Spot { edge: i, s, off });
            }
        }
        best
    }

    /// All lanes that come within `reach` of `p`.
    pub fn around(&self, p: Vec2, reach: f32) -> Vec<&Path> {
        self.edges.iter().filter(|e| e.lane && e.path.nearest(p).1 < reach).map(|e| &e.path).collect()
    }

    /// The lanes of the road nearest to `p`, on both sides.
    fn beside(&self, p: Vec2) -> Vec<Spot> {
        let Some(near) = self.nearest(p, None, true) else { return vec![] };
        let spot = |(i, e): (usize, &Edge)| {
            let (s, off) = e.path.nearest(p);
            (e.lane && off <= near.off + 8.0).then_some(Spot { edge: i, s, off })
        };
        self.edges.iter().enumerate().filter_map(spot).collect()
    }

    /// The way for a car with a siren from `from`, now heading along `yaw`, to the road nearest `to`. It may go against the traffic.
    pub fn way(&self, from: Vec2, yaw: f32, to: Vec2) -> Option<Path> {
        self.find_way(from, yaw, to, &[])
    }
    /// The same, but by another street, where there is one not too far round, than those that are `shut` at these places.
    pub fn way_past(&self, from: Vec2, yaw: f32, to: Vec2, shut: &[Vec2]) -> Option<Path> {
        let round = self.find_way(from, yaw, to, shut);
        round.filter(|way| shut.iter().all(|p| way.nearest(*p).1 > BLOCKS)).or_else(|| self.way(from, yaw, to))
    }
    /// The same, and up to so many `metres` on beyond that place, as far as the lane goes: to its other side.
    pub fn way_beyond(&self, from: Vec2, yaw: f32, to: Vec2, shut: &[Vec2], metres: f32) -> Option<Path> {
        let mut path = self.way_past(from, yaw, to, shut)?;
        let goal = self.nearest(path.end()?, None, true)?;
        let lane = &self.edges[goal.edge].path;
        // Whoever is there already drives on as they stand.
        let near = path.length() < metres;
        let heading = if near { yaw } else { path.sample(path.length()).1 };
        let on = if (heading - lane.sample(goal.s).1).cos() >= 0.0 { metres } else { -metres };
        let mut start = goal.s;
        if near && lane.nearest(from).1 < BLOCKS {
            (path, start) = (Path::new([from]), lane.nearest(from).0);
        }
        path.append(lane, start, (goal.s + on).clamp(0.0, lane.length()));
        Some(path)
    }
    fn find_way(&self, from: Vec2, yaw: f32, to: Vec2, shut: &[Vec2]) -> Option<Path> {
        // On both sides of the street: whoever turns back for it does not come by on the other one.
        let places = |i: usize, e: &Edge| {
            let near = shut.iter().map(|p| e.path.nearest(*p)).filter(|(_, off)| *off < BLOCKS);
            near.map(|(s, _)| (i, s)).collect::<Vec<_>>()
        };
        let shut: Vec<(usize, f32)> =
            if shut.is_empty() { vec![] } else { self.edges.iter().enumerate().flat_map(|(i, e)| places(i, e)).collect() };
        let closed = |edge: usize, a: f32, b: f32| {
            let there = shut.iter().any(|(e, s)| *e == edge && (a.min(b)..=a.max(b)).contains(s));
            if there { SHUT } else { 0.0 }
        };
        let start = self.nearest(from, None, false)?;
        let goals = self.beside(to);
        let first = &self.edges[start.edge];
        if let Some(goal) = goals.iter().find(|g| g.edge == start.edge && closed(start.edge, start.s, g.s) == 0.0) {
            let mut path = Path::new([from]);
            path.append(&first.path, start.s, goal.s);
            return Some(path);
        }
        let with = (first.path.sample(start.s).1 - yaw).cos() >= 0.0;
        let about = |along: bool| if along == with { 0.0 } else { ABOUT };
        // Dijkstra from the car over junctions; `came` is the edge and whether it was driven along its direction.
        let mut cost = vec![f32::INFINITY; self.nodes.len()];
        let mut came: Vec<Option<(usize, bool)>> = vec![None; self.nodes.len()];
        let mut open = BinaryHeap::new();
        let left = first.path.length() - start.s;
        let on = left + about(true) + closed(start.edge, start.s, first.path.length());
        let back = start.s * WRONG_WAY + about(false) + closed(start.edge, 0.0, start.s);
        for (node, c, along) in [(first.to, on, true), (first.from, back, false)] {
            if c < cost[node as usize] {
                (cost[node as usize], came[node as usize]) = (c, Some((start.edge, along)));
                open.push(Reverse((Cost(c), node)));
            }
        }
        let guess = |n: u32| self.nodes[n as usize].distance(to);
        let (mut best, mut end) = (f32::INFINITY, None);
        while let Some(Reverse((Cost(f), node))) = open.pop() {
            if f >= best {
                break;
            }
            let g = cost[node as usize];
            for goal in &goals {
                let last = &self.edges[goal.edge];
                let long = last.path.length();
                let (with, against) = (closed(goal.edge, 0.0, goal.s), closed(goal.edge, goal.s, long));
                for (at, c, along) in [(last.from, goal.s + with, true), (last.to, (long - goal.s) * WRONG_WAY + against, false)] {
                    if node == at && g + c < best {
                        (best, end) = (g + c, Some((node, along, *goal)));
                    }
                }
            }
            let forward = self.out[node as usize].iter().map(|e| (*e, true));
            for (i, along) in forward.chain(self.into[node as usize].iter().map(|e| (*e, false))) {
                let e = &self.edges[i];
                let other = if along { e.to } else { e.from };
                let c = g + e.path.length() * if along { 1.0 } else { WRONG_WAY } + if e.turns { TURN } else { 0.0 };
                let c = c + closed(i, 0.0, e.path.length());
                if c < cost[other as usize] {
                    (cost[other as usize], came[other as usize]) = (c, Some((i, along)));
                    open.push(Reverse((Cost(c + guess(other)), other)));
                }
            }
        }
        let (mut node, along, goal) = end?;
        let mut legs = vec![(goal.edge, if along { 0.0 } else { self.edges[goal.edge].path.length() }, goal.s)];
        for _ in 0..self.nodes.len() {
            let (i, along) = came[node as usize]?;
            let e = &self.edges[i];
            let (near, far) = if along { (0.0, e.path.length()) } else { (e.path.length(), 0.0) };
            let back = if along { e.from } else { e.to };
            // The first leg starts at the car, not at a junction.
            let is_first = i == start.edge && node == if along { first.to } else { first.from };
            legs.push((i, if is_first { start.s } else { near }, far));
            if is_first {
                break;
            }
            node = back;
        }
        let mut path = Path::new([from]);
        legs.iter().rev().for_each(|(i, a, b)| path.append(&self.edges[*i].path, *a, *b));
        Some(path)
    }

    /// A stretch of at least `metres` along the lanes from where a car is, for a car on its way out. `pick` chooses among the ways on.
    pub fn wander(&self, from: Vec2, yaw: f32, metres: f32, mut pick: impl FnMut(usize) -> usize) -> Option<Path> {
        let start = self.nearest(from, Some(yaw), true).or_else(|| self.nearest(from, None, true))?;
        let mut path = Path::new([from]);
        let (mut edge, mut s) = (start.edge, start.s);
        while path.length() < metres {
            path.append(&self.edges[edge].path, s, self.edges[edge].path.length());
            let ways: Vec<usize> = self.next(edge).iter().copied().filter(|e| !self.next(*e).is_empty()).collect();
            let gentle: Vec<usize> = ways.iter().copied().filter(|e| self.edges[*e].lane || !self.about(*e)).collect();
            let ways = if gentle.is_empty() { ways } else { gentle };
            if ways.is_empty() {
                break;
            }
            (edge, s) = (ways[pick(ways.len()).min(ways.len() - 1)], 0.0);
        }
        (path.length() > 1.0).then_some(path)
    }

    /// A way through a junction that turns the car round.
    fn about(&self, edge: usize) -> bool {
        let p = &self.edges[edge].path;
        ahead(p.sample(0.0).1).dot(ahead(p.sample(p.length()).1)) < -0.5
    }
}

/// How far from its errand a vehicle comes into the game, and the best distance.
const RING: (f32, f32) = (45.0, 200.0);
const BEST: f32 = 110.0;

/// Whether the camera could see something at `p` come or go.
pub fn in_picture(eye: Vec3, forward: Vec3, p: Vec2, reach: f32) -> bool {
    let to = p - flat(eye);
    let far = to.length();
    far < 12.0 || (far < reach && to.dot(flat(forward).normalize_or_zero()) > far * 0.55)
}

/// A place on a lane for a new vehicle at a good distance from `goal`: the point and the heading there.
pub fn entry(roads: &Roads, goal: Vec2, usable: impl Fn(Vec2, f32) -> bool, mut chance: impl FnMut() -> f32) -> Option<(Vec2, f32)> {
    let mut best: Option<(f32, Vec2, f32)> = None;
    for e in roads.edges.iter().filter(|e| e.lane && e.path.length() > 18.0) {
        let mut s = 8.0;
        while s < e.path.length() - 8.0 {
            let (p, yaw) = e.path.sample(s);
            s += 15.0;
            let far = p.distance(goal);
            if !(RING.0..=RING.1).contains(&far) {
                continue;
            }
            // Rather heading there than away.
            let toward = ahead(yaw).dot(goal - p) / far;
            let score = (far - BEST).abs() - 25.0 * toward + 40.0 * chance();
            if best.is_none_or(|b| score < b.0) && usable(p, yaw) {
                best = Some((score, p, yaw));
            }
        }
    }
    best.map(|(_, p, yaw)| (p, yaw))
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A square block of 200 m: two lanes a side, with crossings at the corners. Traffic keeps right.
    pub fn block() -> String {
        let corners = [Vec2::new(-100.0, -100.0), Vec2::new(100.0, -100.0), Vec2::new(100.0, 100.0), Vec2::new(-100.0, 100.0)];
        let (mut rows, mut ends) = (vec![], vec![]);
        for i in 0..4 {
            for (a, b) in [(i, (i + 1) % 4), ((i + 1) % 4, i)] {
                let way = (corners[b] - corners[a]).normalize();
                let side = crate::right(yaw_of(way)) * 2.0;
                let (p, q) = (corners[a] + way * 10.0 + side, corners[b] - way * 10.0 + side);
                rows.push(format!(
                    r#"{{"id":"l{a}{b}","kind":"lane","from":"l{a}{b}s","to":"l{a}{b}e","path":[{{"x":{},"z":{}}},{{"x":{},"z":{}}}],"speedLimit":11.2}}"#,
                    p.x, p.y, q.x, q.y
                ));
                ends.push((a, b, p, q, way));
            }
        }
        for (a, b, _, q, way) in &ends {
            for (c, d, p, _, on) in ends.iter().filter(|e| e.0 == *b) {
                let (u, m) = (a == d, if a == d { *q + *way * 5.0 } else { *q + *way * way.dot(*p - *q) });
                rows.push(format!(
                    r#"{{"id":"t{a}{b}{d}","kind":"connector","from":"l{a}{b}e","to":"l{c}{d}s","turn":"{}","uTurn":{u},"path":[[{},{}],[{},{}],[{},{}]]}}"#,
                    if way.perp_dot(*on) > 0.0 { "right" } else { "left" }, q.x, q.y, m.x, m.y, p.x, p.y
                ));
            }
        }
        format!(r#"{{"lanes":[{}]}}"#, rows.join(","))
    }

    #[test]
    fn the_way_to_the_other_side_goes_on_as_the_car_is_heading() {
        let roads = Roads::parse(&block()).unwrap();
        let east = std::f32::consts::FRAC_PI_2;
        for x in [-80.0, -12.0, 4.0] {
            let way = roads.way_beyond(Vec2::new(x, -98.0), east, Vec2::new(0.0, -90.0), &[], 22.0).unwrap();
            let end = way.end().unwrap();
            assert!(end.distance(Vec2::new(22.0, -98.0)) < 0.2, "from {x}: to {end}");
            assert!((way.length() - 22.0 + x).abs() < 0.5, "from {x}: {} m", way.length());
        }
        // No further than the lane goes.
        let way = roads.way_beyond(Vec2::new(0.0, -98.0), east, Vec2::new(80.0, -90.0), &[], 22.0).unwrap();
        assert!(way.end().unwrap().x < 90.1);
    }

    #[test]
    fn there_is_a_short_way_on_the_road() {
        let roads = Roads::parse(&block()).unwrap();
        assert_eq!(roads.edges.len(), 8 + 16);
        let (from, to) = (Vec2::new(0.0, -98.0), Vec2::new(102.0, 40.0));
        let path = roads.way(from, std::f32::consts::FRAC_PI_2, to).unwrap();
        assert!((200.0..270.0).contains(&path.length()), "{}", path.length());
        assert!(path.end().unwrap().distance(to) < 5.0);
        for p in path.points() {
            assert!((p.x.abs().max(p.y.abs()) - 100.0).abs() < 8.0, "off the road at {p}");
        }
        for w in path.points().windows(2) {
            assert!(w[0].distance(w[1]) < 6.0, "a jump from {} to {}", w[0], w[1]);
        }
        // Nearby on the same road: straight there.
        assert!(roads.way(from, 0.0, Vec2::new(30.0, -98.0)).unwrap().length() < 40.0);
        let round = roads.wander(from, std::f32::consts::FRAC_PI_2, 900.0, |n| n / 2).unwrap();
        assert!(round.length() >= 900.0);
    }

    #[test]
    fn where_a_street_is_shut_it_takes_another_one() {
        let roads = Roads::parse(&block()).unwrap();
        let (from, yaw, to) = (Vec2::new(0.0, -98.0), std::f32::consts::FRAC_PI_2, Vec2::new(102.0, 40.0));
        let shut = Vec2::new(98.0, 0.0);
        let past = |path: &Path| path.nearest(shut).1 > 20.0;
        assert!(!past(&roads.way(from, yaw, to).unwrap()));
        let round = roads.way_past(from, yaw, to, &[shut]).unwrap();
        assert!(past(&round) && round.end().unwrap().distance(to) < 5.0, "{} m", round.length());
        // Shut on every side it goes the shortest way all the same.
        let all = [shut, Vec2::new(-98.0, 0.0), Vec2::new(0.0, 98.0)];
        let near = Vec2::new(60.0, -98.0);
        assert!(roads.way_past(from, yaw, near, &[Vec2::new(30.0, -98.0), all[1]]).unwrap().length() < 70.0);
        assert!(roads.way_past(from, yaw, to, &all).unwrap().length() < 270.0);
    }

    #[test]
    fn a_new_vehicle_comes_from_a_good_distance_and_never_in_the_picture() {
        let roads = Roads::parse(&block()).unwrap();
        let goal = Vec2::new(0.0, -98.0);
        let (eye, forward) = (Vec3::new(0.0, 2.0, -98.0), Vec3::X);
        let hidden = |p: Vec2, _: f32| !in_picture(eye, forward, p, 240.0);
        let (p, _) = entry(&roads, goal, hidden, || 0.5).unwrap();
        assert!((45.0..=200.0).contains(&p.distance(goal)) && p.x < 60.0, "{p}");
        assert!(in_picture(eye, forward, Vec2::new(60.0, -98.0), 240.0) && in_picture(eye, forward, Vec2::new(-5.0, -98.0), 240.0));
        assert!(entry(&roads, goal, |_, _| false, || 0.5).is_none());
    }
}
