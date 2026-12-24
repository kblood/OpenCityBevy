//! The way along the roads to a goal: a search over the export's lanes that keeps to one-way lanes, and following the player
//! along the line it gives.

use glam::Vec2;
use oc_platform::fs;
use serde::Deserialize;
use std::{
    cmp::Reverse,
    collections::{BinaryHeap, HashMap},
    path::Path,
};

/// Lanes looked at round each end, how far out (metres), and how much further than the nearest one may be.
const CANDIDATES: usize = 6;
const NEAR: f32 = 60.0;
const FAR: f32 = 480.0;
const SLACK: f32 = 12.0;
/// What a start against the player's heading costs, and a lane change, in seconds.
const TURN_ROUND: f32 = 25.0;
const LANE_CHANGE: f32 = 1.5;
/// Off the line by this much the route is planned again; within the other the player is there.
const OFF: f32 = 25.0;
const THERE: f32 = 12.0;
const AGAIN: f64 = 1.0;
const RETRY: f64 = 2.0;
/// Whoever has been there and goes this far away again is shown the way back.
const GONE: f32 = 60.0;

#[derive(Clone, Debug)]
struct Edge {
    path: Vec<Vec2>,
    /// Metres along the edge at each point.
    along: Vec<f32>,
    speed: f32,
    shift: f32,
    lane: bool,
    next: Vec<u32>,
}
impl Edge {
    fn length(&self) -> f32 {
        self.along[self.along.len() - 1]
    }
    fn end(&self) -> Vec2 {
        self.path[self.path.len() - 1]
    }
}

#[derive(Clone, Copy, Debug)]
struct Snap {
    edge: u32,
    s: f32,
    gap: f32,
    way: Vec2,
}

#[derive(Clone, Debug, Default)]
pub struct Roads {
    edges: Vec<Edge>,
    fastest: f32,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Point {
    Pair([f32; 2]),
    Named { x: f32, z: f32 },
}

#[derive(Deserialize)]
struct LaneRow {
    kind: String,
    from: String,
    to: String,
    path: Vec<Point>,
    #[serde(rename = "speedLimit")]
    speed: f32,
    #[serde(default, rename = "laneShift")]
    shift: f32,
}
#[derive(Deserialize)]
struct Graph {
    lanes: Vec<LaneRow>,
}

/// The nearest place on a line: how far along, how far off, and the piece it is on.
fn project(path: &[Vec2], along: &[f32], p: Vec2, pieces: std::ops::Range<usize>) -> Option<(f32, f32, usize)> {
    let mut best: Option<(f32, f32, usize)> = None;
    for i in pieces {
        let (a, d) = (path[i], path[i + 1] - path[i]);
        let t = ((p - a).dot(d) / d.length_squared().max(1e-6)).clamp(0.0, 1.0);
        let gap = p.distance(a + d * t);
        if best.is_none_or(|b| gap < b.1) {
            best = Some((along[i] + (along[i + 1] - along[i]) * t, gap, i));
        }
    }
    best
}

fn measure(path: &[Vec2]) -> Vec<f32> {
    let mut sum = 0.0;
    let mut along = vec![0.0];
    for w in path.windows(2) {
        sum += w[0].distance(w[1]);
        along.push(sum);
    }
    along
}

impl Roads {
    pub fn read(folder: &Path) -> Result<Roads, String> {
        let path = folder.join("graph.json");
        let data = fs::read(&path).map_err(|e| format!("graph.json: {e}"))?;
        Roads::parse(&data)
    }

    pub fn parse(data: &[u8]) -> Result<Roads, String> {
        let graph: Graph = serde_json::from_slice(data).map_err(|e| format!("graph.json: {e}"))?;
        let mut starts: HashMap<&str, Vec<u32>> = HashMap::new();
        let rows: Vec<&LaneRow> = graph.lanes.iter().filter(|l| l.path.len() > 1).collect();
        for (i, row) in rows.iter().enumerate() {
            starts.entry(&row.from).or_default().push(i as u32);
        }
        let edges: Vec<Edge> = rows
            .iter()
            .map(|row| {
                let path: Vec<Vec2> = row
                    .path
                    .iter()
                    .map(|p| match *p {
                        Point::Pair([x, z]) | Point::Named { x, z } => Vec2::new(x, z),
                    })
                    .collect();
                Edge {
                    along: measure(&path),
                    path,
                    speed: row.speed.max(1.0),
                    shift: row.shift.abs(),
                    lane: row.kind == "lane",
                    next: starts.get(row.to.as_str()).cloned().unwrap_or_default(),
                }
            })
            .collect();
        let fastest = edges.iter().map(|e| e.speed).fold(1.0, f32::max);
        Ok(Roads { edges, fastest })
    }

    fn near(&self, p: Vec2) -> Vec<Snap> {
        let mut found: Vec<Snap> = Vec::new();
        for (i, e) in self.edges.iter().enumerate().filter(|(_, e)| e.lane) {
            if let Some((s, gap, piece)) = project(&e.path, &e.along, p, 0..e.path.len() - 1).filter(|x| x.1 <= FAR) {
                found.push(Snap { edge: i as u32, s, gap, way: (e.path[piece + 1] - e.path[piece]).normalize_or_zero() });
            }
        }
        found.sort_by(|a, b| a.gap.total_cmp(&b.gap));
        let limit = found.first().map_or(0.0, |f| if f.gap <= NEAR { f.gap + SLACK } else { f.gap + 1.0 });
        found.retain(|f| f.gap <= limit);
        found.truncate(CANDIDATES);
        found
    }

    /// The quickest line from one point to another; `facing` is the way a driver looks, `None` on foot.
    pub fn plan(&self, from: Vec2, facing: Option<Vec2>, to: Vec2) -> Option<Route> {
        let (starts, goals) = (self.near(from), self.near(to));
        let n = self.edges.len();
        // Node `e` is the end of edge `e`; node `n + g` is goal `g`.
        let mut cost = vec![f32::INFINITY; n + goals.len()];
        let mut parent: Vec<Option<u32>> = vec![None; n + goals.len()];
        let mut start_of: Vec<Option<usize>> = vec![None; n + goals.len()];
        let mut open: BinaryHeap<Reverse<(u32, u32)>> = BinaryHeap::new();
        // Thousandths of a second, as whole numbers so that the heap can order them.
        let key = |c: f32| (c * 1000.0) as u32;
        let guess = |e: usize| self.edges[e].end().distance(to) / self.fastest;

        for (k, s) in starts.iter().enumerate() {
            let e = &self.edges[s.edge as usize];
            let against = facing.is_some_and(|f| f.dot(s.way) < -0.3);
            let base = s.gap + if against { TURN_ROUND } else { 0.0 };
            for (g, goal) in goals.iter().enumerate().filter(|(_, g)| g.edge == s.edge && g.s >= s.s) {
                let c = base + (goal.s - s.s) / e.speed + goal.gap;
                if c < cost[n + g] {
                    (cost[n + g], start_of[n + g]) = (c, Some(k));
                    open.push(Reverse((key(c), (n + g) as u32)));
                }
            }
            let (c, i) = (base + (e.length() - s.s) / e.speed, s.edge as usize);
            if c < cost[i] {
                (cost[i], start_of[i]) = (c, Some(k));
                open.push(Reverse((key(c + guess(i)), i as u32)));
            }
        }
        let mut closed = vec![false; n + goals.len()];
        let done = loop {
            let Reverse((_, node)) = open.pop()?;
            let node = node as usize;
            if std::mem::replace(&mut closed[node], true) {
                continue;
            }
            if node >= n {
                break node;
            }
            for &next in &self.edges[node].next {
                let e = &self.edges[next as usize];
                let entry = cost[node] + e.shift * LANE_CHANGE;
                let mut reach = |to: usize, c: f32, rank: f32| {
                    if c < cost[to] && !closed[to] {
                        (cost[to], parent[to], start_of[to]) = (c, Some(node as u32), None);
                        open.push(Reverse((key(rank), to as u32)));
                    }
                };
                for (g, goal) in goals.iter().enumerate().filter(|(_, g)| g.edge == next) {
                    let c = entry + goal.s / e.speed + goal.gap;
                    reach(n + g, c, c);
                }
                let c = entry + e.length() / e.speed;
                reach(next as usize, c, c + guess(next as usize));
            }
        };

        let goal = &goals[done - n];
        let mut chain = Vec::new();
        let mut at = done;
        while let Some(before) = parent[at] {
            at = before as usize;
            chain.push(at);
        }
        let start = &starts[start_of[at]?];
        let mut path: Vec<Vec2> = Vec::new();
        let mut add = |edge: usize, from: f32, to: f32| {
            let e = &self.edges[edge];
            let inner = e.path.iter().zip(&e.along).filter(|(_, s)| **s > from && **s < to).map(|(p, _)| *p);
            for p in std::iter::once(sample(&e.path, &e.along, from)).chain(inner).chain([sample(&e.path, &e.along, to)]) {
                if path.last().is_none_or(|l| l.distance(p) > 0.05) {
                    path.push(p);
                }
            }
        };
        if chain.is_empty() {
            add(goal.edge as usize, start.s, goal.s);
        } else {
            for (i, &edge) in chain.iter().rev().enumerate() {
                add(edge, if i == 0 { start.s } else { 0.0 }, self.edges[edge].length());
            }
            add(goal.edge as usize, 0.0, goal.s);
        }
        if path.len() == 1 {
            path.push(path[0]);
        }
        let along = measure(&path);
        Some(Route { path, along, to, at: 0.0, piece: 0, leave: OFF.max(start.gap + 10.0) })
    }
}

fn sample(path: &[Vec2], along: &[f32], s: f32) -> Vec2 {
    let i = along.partition_point(|a| *a <= s).clamp(1, path.len() - 1) - 1;
    let span = along[i + 1] - along[i];
    path[i].lerp(path[i + 1], if span > 0.0 { ((s - along[i]) / span).clamp(0.0, 1.0) } else { 0.0 })
}

#[derive(Clone, Debug, PartialEq)]
pub struct Route {
    pub path: Vec<Vec2>,
    along: Vec<f32>,
    to: Vec2,
    at: f32,
    piece: usize,
    leave: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Follow {
    On,
    Left,
    There,
}

impl Route {
    pub fn length(&self) -> f32 {
        self.along[self.along.len() - 1]
    }
    pub fn left(&self) -> f32 {
        (self.length() - self.at).max(0.0)
    }

    /// Looks only round the last place, so that a line passing near itself does not jump ahead.
    pub fn follow(&mut self, p: Vec2) -> Follow {
        if p.distance(self.to) <= THERE {
            return Follow::There;
        }
        let from = self.along.partition_point(|a| *a < self.at - 40.0).saturating_sub(1);
        let upto = self.along.partition_point(|a| *a <= self.at + 250.0).min(self.path.len() - 1);
        match project(&self.path, &self.along, p, from..upto) {
            Some((s, gap, piece)) if gap <= self.leave => {
                if s > self.at {
                    (self.at, self.piece) = (s, piece);
                }
                if self.left() <= THERE / 2.0 { Follow::There } else { Follow::On }
            }
            _ => Follow::Left,
        }
    }

    /// The line still ahead, from the player's place on it.
    pub fn ahead(&self) -> impl Iterator<Item = Vec2> + '_ {
        std::iter::once(sample(&self.path, &self.along, self.at)).chain(self.path[self.piece + 1..].iter().copied())
    }
}

/// Keeps a route to the player's own marker, or without one to the mission's goal.
#[derive(Clone, Debug, Default)]
pub struct Gps {
    pub marker: Option<Vec2>,
    /// The big map is open: a marker right beside the player stays, and counts as reached when the map is closed.
    pub on_map: bool,
    pub route: Option<Route>,
    goal: Option<Vec2>,
    /// Where the player stood when the goal was reached.
    there: Option<Vec2>,
    planned: f64,
}

impl Gps {
    pub fn to_marker(&self) -> bool {
        self.marker.is_some()
    }

    /// One step; `now` in seconds of real time. Returns true when the player reached their own marker, which is then gone.
    pub fn step(&mut self, roads: &Roads, at: Vec2, facing: Option<Vec2>, mission: Option<Vec2>, now: f64) -> bool {
        let Some(goal) = self.marker.or(mission) else {
            (self.goal, self.route) = (None, None);
            return false;
        };
        if self.goal.is_none_or(|g| g.distance(goal) > 2.0) {
            // A goal that drives about is followed once a second.
            if self.goal.is_some_and(|g| g.distance(goal) < 60.0) && now - self.planned < AGAIN {
                return false;
            }
            (self.goal, self.there) = (Some(goal), None);
            self.plan(roads, at, facing, goal, now);
        }
        if let Some(place) = self.there {
            if place.distance(at) < GONE {
                return self.reached();
            }
            self.there = None;
        }
        match self.route.as_mut().map(|r| r.follow(at)) {
            None if now - self.planned >= RETRY => self.plan(roads, at, facing, goal, now),
            Some(Follow::Left) if now - self.planned >= AGAIN => self.plan(roads, at, facing, goal, now),
            Some(Follow::There) => {
                (self.there, self.route) = (Some(at), None);
                return self.reached();
            }
            _ => {}
        }
        false
    }

    /// The player is there. Their own marker is taken away, but not while they look at it.
    fn reached(&mut self) -> bool {
        if self.on_map || self.marker.take().is_none() {
            return false;
        }
        (self.goal, self.there) = (None, None);
        true
    }

    fn plan(&mut self, roads: &Roads, at: Vec2, facing: Option<Vec2>, goal: Vec2, now: f64) {
        self.planned = now;
        self.route = roads.plan(at, facing, goal);
    }

    /// `Marker, 640 m`, or nothing without a goal.
    pub fn describe(&self) -> String {
        let what = if self.to_marker() { "Marker" } else { "Goal" };
        match &self.route {
            Some(r) if r.left() >= 1000.0 => format!("{what}, {:.1} km", r.left() / 1000.0),
            Some(r) => format!("{what}, {} m", (r.left() / 10.0).round() as i32 * 10),
            None if self.goal.is_none() => String::new(),
            None if self.there.is_some() => format!("{what}, here"),
            None => format!("{what}, no road leads there"),
        }
    }
}
