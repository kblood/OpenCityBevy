//! The road graph from graph.json, ways through it for police cars, and the drawn-out path a car follows.

use crate::{Plan, ahead, park, right, wrap, yaw_of};
use glam::Vec2;
use serde::Deserialize;
use std::{cmp::Reverse, collections::BinaryHeap, collections::HashMap};

/// Driving against the traffic costs this much more.
const WRONG_WAY: f32 = 1.35;
const TURN: f32 = 18.0;
/// Room for a car that has just come out of a junction, before one that stands there.
const MOUTH: f32 = 7.0;
/// Half the width a car needs on its way through a junction.
const THROUGH: f32 = 1.2;
/// Turning the car round in the road.
const ABOUT: f32 = 25.0;
/// And where there is no room for that: only when there is no other way at all.
const NO_ROOM: f32 = 5000.0;
const SPACING: f32 = 2.5;
/// Bodies whose heights differ by more than this are on different levels: the same as traffic.
const LEVEL: f32 = 2.5;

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
    /// The height of each point. Empty when the whole path is flat.
    high: Vec<f32>,
}
impl Path {
    pub fn new(points: impl IntoIterator<Item = Vec2>) -> Path {
        Path::raised(points.into_iter().map(|q| (q, 0.0)))
    }
    /// A path whose points have heights, from `graph.json`; a point without one is at 0.
    pub fn raised(points: impl IntoIterator<Item = (Vec2, f32)>) -> Path {
        let mut p = Path::default();
        points.into_iter().for_each(|(q, y)| p.push(q, y));
        if p.high.iter().all(|y| *y == 0.0) {
            p.high.clear();
        }
        p
    }
    fn push(&mut self, q: Vec2, y: f32) {
        match self.pts.last() {
            Some(last) if last.distance(q) < 0.05 => {}
            Some(last) => {
                self.at.push(self.at[self.at.len() - 1] + last.distance(q));
                self.pts.push(q);
                self.high.push(y);
            }
            None => {
                self.pts.push(q);
                self.at.push(0.0);
                self.high.push(y);
            }
        }
    }
    /// The height `s` metres along, 0 on a flat path.
    pub fn height(&self, s: f32) -> f32 {
        if self.high.is_empty() {
            return 0.0;
        }
        let i = self.at.partition_point(|a| *a <= s).clamp(1, self.pts.len() - 1);
        let t = ((s - self.at[i - 1]) / (self.at[i] - self.at[i - 1])).clamp(0.0, 1.0);
        self.high[i - 1] + (self.high[i] - self.high[i - 1]) * t
    }
    /// Rise over run where the path is `s` metres along: positive uphill.
    pub fn grade(&self, s: f32) -> f32 {
        if self.high.is_empty() || self.pts.len() < 2 {
            return 0.0;
        }
        let i = self.at.partition_point(|a| *a <= s).clamp(1, self.pts.len() - 1);
        (self.high[i] - self.high[i - 1]) / (self.at[i] - self.at[i - 1]).max(0.01)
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
    /// The first `metres` of it.
    pub fn beginning(&self, metres: f32) -> Path {
        let mut path = Path::default();
        path.append(self, 0.0, metres.min(self.length()));
        path
    }
    fn append(&mut self, edge: &Path, from: f32, to: f32) {
        let steps = ((to - from).abs() / SPACING).ceil().max(1.0) as u32;
        (0..=steps).for_each(|i| {
            let s = from + (to - from) * i as f32 / steps as f32;
            self.push(edge.sample(s).0, edge.height(s));
        });
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Point {
    Named {
        x: f32,
        z: f32,
        #[serde(default)]
        y: f32,
    },
    Pair([f32; 2]),
}
impl Point {
    fn flat(&self) -> Vec2 {
        match *self {
            Point::Named { x, z, .. } => Vec2::new(x, z),
            Point::Pair(p) => Vec2::from(p),
        }
    }
    fn high(&self) -> f32 {
        match *self {
            Point::Named { y, .. } => y,
            Point::Pair(_) => 0.0,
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
            let pts: Vec<(Vec2, f32)> = row.path.iter().map(|p| (p.flat(), p.high())).collect();
            let (lane, turns) = (row.kind == "lane", row.u_turn || row.turn.is_some_and(|t| t != "straight"));
            let path = match pts[..] {
                // Three points of a way through a junction are a curve with its handle in the middle.
                [(a, ya), (m, ym), (b, yb)] if !lane => Path::raised((0..=10).map(|i| {
                    let t = i as f32 / 10.0;
                    let (y0, y1) = (ya + (ym - ya) * t, ym + (yb - ym) * t);
                    let y = y0 + (y1 - y0) * t;
                    (a.lerp(m, t).lerp(m.lerp(b, t), t), y)
                })),
                _ => Path::raised(pts.iter().copied()),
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

    /// The height and the grade of the lane under a car at `p` that stands at height `y`: the lane nearest in plan
    /// that is closest in height to `y`. Flat, (0, 0), when no lane is within `reach`.
    pub fn road_at(&self, p: Vec2, y: f32, reach: f32) -> (f32, f32) {
        // Lanes on the car's own level (within LEVEL of it) come first, then the nearest in plan: a bridge
        // and the road under it are both near, and a flat road beside a hill starts at the hill's height.
        let mut best: Option<(bool, f32, f32, f32)> = None;
        for e in self.edges.iter().filter(|e| e.lane) {
            let (s, off) = e.path.nearest(p);
            if off > reach {
                continue;
            }
            let (h, g) = (e.path.height(s), e.path.grade(s));
            let apart = (h - y).abs();
            let key = (apart > LEVEL, off);
            if best.is_none_or(|b| key < (b.0, b.1)) {
                best = Some((apart > LEVEL, off, h, g));
            }
        }
        best.map_or((0.0, 0.0), |(_, _, h, g)| (h, g))
    }

    /// All lanes that come within `reach` of `p`.
    pub fn around(&self, p: Vec2, reach: f32) -> Vec<&Path> {
        self.edges.iter().filter(|e| e.lane && e.path.nearest(p).1 < reach).map(|e| &e.path).collect()
    }

    /// All lanes and ways through junctions that come within `reach` of `p`.
    pub fn near(&self, p: Vec2, reach: f32) -> Vec<&Path> {
        let paths = self.edges.iter().map(|e| &e.path);
        paths.filter(|q| q.points()[0].distance(p) < reach + q.length() && q.nearest(p).1 < reach).collect()
    }

    /// Whether a car that stands like this is in the way of those who drive through a junction, or come out of it.
    pub fn junction(&self, car: &Plan) -> bool {
        let far = MOUTH + car.half.y;
        let ways = self.edges.iter().enumerate().filter(|(_, e)| !e.lane && e.path.points()[0].distance(car.at) < far + e.path.length());
        // Those that turn round end askew, and others go where they go.
        ways.filter(|(i, _)| !self.about(*i)).any(|(_, e)| {
            let w = &e.path;
            let (s, _) = w.nearest(car.at);
            let (on, yaw) = w.sample(s);
            let (d, reach) = (car.at - on, park::reach(car, yaw));
            // Before the way begins and after it ends, that is how far it still is.
            let along = d.dot(ahead(yaw));
            let long = if along > 0.0 { reach.y + MOUTH } else { reach.y - 0.5 };
            d.dot(right(yaw)).abs() < reach.x + THROUGH && along.abs() < long
        })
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

    /// The way for a police car from `from`, now heading along `yaw`, to the road nearest `to`. It may go against the traffic.
    pub fn way(&self, from: Vec2, yaw: f32, to: Vec2) -> Option<Path> {
        self.find(from, yaw, to, false)
    }
    /// The same for a car that has no room to turn round in the street: on to the next junction first.
    pub fn way_onward(&self, from: Vec2, yaw: f32, to: Vec2) -> Option<Path> {
        self.find(from, yaw, to, true)
    }
    fn find(&self, from: Vec2, yaw: f32, to: Vec2, onward: bool) -> Option<Path> {
        // Not against the traffic either, if a lane that goes its way is right there.
        let mine = if onward { self.nearest(from, Some(yaw), false).filter(|s| s.off < 8.0) } else { None };
        let start = mine.or_else(|| self.nearest(from, None, false))?;
        let goals = self.beside(to);
        let first = &self.edges[start.edge];
        let with = (first.path.sample(start.s).1 - yaw).cos() >= 0.0;
        let ahead_of_it = |g: &Spot| (g.s >= start.s) == with || (g.s - start.s).abs() < 8.0;
        if let Some(goal) = goals.iter().find(|g| g.edge == start.edge && (!onward || ahead_of_it(g))) {
            let mut path = Path::new([from]);
            path.append(&first.path, start.s, goal.s);
            return Some(path);
        }
        let about = |along: bool| match () {
            _ if along == with => 0.0,
            _ if onward => NO_ROOM,
            _ => ABOUT,
        };
        // Dijkstra from the car over junctions; `came` is the edge and whether it was driven along its direction.
        let mut cost = vec![f32::INFINITY; self.nodes.len()];
        let mut came: Vec<Option<(usize, bool)>> = vec![None; self.nodes.len()];
        let mut open = BinaryHeap::new();
        let left = first.path.length() - start.s;
        for (node, c, along) in [(first.to, left + about(true), true), (first.from, start.s * WRONG_WAY + about(false), false)] {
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
            // Straight back the way it came would be turning round in the street as well.
            let back = came[node as usize].filter(|_| onward).map(|(i, along)| (i, !along));
            for goal in &goals {
                let last = &self.edges[goal.edge];
                for (at, c, along) in [(last.from, goal.s, true), (last.to, (last.path.length() - goal.s) * WRONG_WAY, false)] {
                    if node == at && g + c < best && back != Some((goal.edge, along)) {
                        (best, end) = (g + c, Some((node, along, *goal)));
                    }
                }
            }
            let forward = self.out[node as usize].iter().map(|e| (*e, true));
            for (i, along) in forward.chain(self.into[node as usize].iter().map(|e| (*e, false))) {
                let e = &self.edges[i];
                let other = if along { e.to } else { e.from };
                if back == Some((i, along)) {
                    continue;
                }
                let c = g + e.path.length() * if along { 1.0 } else { WRONG_WAY } + if e.turns { TURN } else { 0.0 };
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

    /// A stretch of at least `metres` along the lanes from where a car is, for a patrol. `pick` chooses among the ways on.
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
    fn a_junction_reaches_a_little_into_the_streets_that_leave_it() {
        let roads = Roads::parse(&block()).unwrap();
        let east = std::f32::consts::FRAC_PI_2;
        // The lane at z = -98 runs east from x = -90 to 90.
        for (x, z, yaw, inside) in [
            (0.0, -98.0, east, false),
            (-89.0, -98.0, east, true),
            (-82.0, -98.0, east, true),
            (-78.0, -98.0, east, false),
            // At the kerb beside the lane.
            (-85.0, -95.1, east, false),
            // Waiting at the line, and past it.
            (86.0, -98.0, east, false),
            (92.0, -98.0, east, true),
            (98.0, -92.0, 0.0, true),
            (98.0, -76.0, 0.0, false),
        ] {
            let car = Plan { at: Vec2::new(x, z), yaw, half: Vec2::new(1.158, 2.383) };
            assert_eq!(roads.junction(&car), inside, "at {}", car.at);
        }
    }

    #[test]
    fn a_police_car_finds_a_short_way_on_the_road() {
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
        // Behind it on the same road: back at once, or on to the junction and round there.
        let (east, behind) = (std::f32::consts::FRAC_PI_2, Vec2::new(-60.0, -98.0));
        assert!(roads.way(from, east, behind).unwrap().length() < 80.0);
        let on = roads.way_onward(from, east, behind).unwrap();
        assert!((0..8).all(|i| on.sample(i as f32 * 10.0 + 1.0).1.sin() > 0.9) && on.end().unwrap().distance(behind) < 5.0);
        assert!(on.length() < 400.0, "{} m", on.length());
        let round = roads.wander(from, std::f32::consts::FRAC_PI_2, 900.0, |n| n / 2).unwrap();
        assert!(round.length() >= 900.0);
    }

    /// The made-up town of the tests, `tests/data/hill-town/graph.json`, which the traffic tests read too: a hill of
    /// 8 % (the lane `hill:0`, from x = -587 at 1 m to x = -413 at 15 m), a bridge 6 m up over the road at (-200, -100), and
    /// a bridge over water at x = 400 to 600.
    pub fn hill_and_bridge() -> String {
        include_str!("../../../tests/data/hill-town/graph.json").to_string()
    }

    #[test]
    fn a_hill_gives_its_height_and_grade_and_a_bridge_its_own_level() {
        let roads = Roads::parse(&hill_and_bridge()).unwrap();
        let hill = roads.edges.iter().find(|e| e.id == "hill:0").unwrap();
        let mid = hill.path.length() / 2.0;
        assert!((hill.path.height(mid) - 8.0).abs() < 0.05, "{}", hill.path.height(mid));
        assert!((hill.path.grade(mid) - 0.08).abs() < 1e-3, "{}", hill.path.grade(mid));
        // A car in the middle of the hill, at the height of the hill, is on the hill.
        let middle = Vec2::new(-500.0, -100.0);
        let (h, g) = roads.road_at(middle, 8.0, 9.0);
        assert!((h - 8.0).abs() < 0.05 && (g - 0.08).abs() < 1e-3, "{h} {g}");
        // Where the bridge crosses the road, a car on the deck is on the deck, and one on the road is on the road.
        let crossing = Vec2::new(-200.0, -100.0);
        assert!((roads.road_at(crossing, 6.0, 9.0).0 - 6.0).abs() < 0.05);
        assert!(roads.road_at(crossing, 0.0, 9.0).0.abs() < 0.05);
        // The bridge over water has nothing beneath it, and it is 6 m up.
        assert!((roads.road_at(Vec2::new(500.0, -100.0), 6.0, 9.0).0 - 6.0).abs() < 0.05);
        // Nothing near: flat, and no grade.
        assert_eq!(roads.road_at(Vec2::new(0.0, 900.0), 0.0, 9.0), (0.0, 0.0));
    }

    #[test]
    fn a_flat_road_has_no_heights_so_nothing_changes_on_the_flat() {
        let roads = Roads::parse(&block()).unwrap();
        assert!(roads.edges.iter().all(|e| e.path.height(10.0) == 0.0 && e.path.grade(10.0) == 0.0));
        assert_eq!(roads.road_at(Vec2::new(0.0, -98.0), 0.0, 9.0), (0.0, 0.0));
    }
}
