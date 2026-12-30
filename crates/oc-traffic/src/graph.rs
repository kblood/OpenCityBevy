//! The lanes of the city and the ways through its junctions, read from `graph.json`.
//!
//! Points are (x, z). `right` of a direction is where the kerb is: people drive on the right.
//!
//! A *way* is a stretch a car may not stop on: a connector through a junction, or an *inner* lane that is shorter than a car
//! between two junctions close together. Junctions joined by inner lanes work as one *cluster*. The other lanes are where
//! cars queue; each ends at a line.

use crate::{
    cells::Cells,
    wants::{Approach, Axis},
};
use glam::Vec2;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Lanes shorter than this hold no car: whoever enters must also leave.
pub const INNER: f32 = 12.0;
/// Two ways closer than this cannot be driven at the same time.
const REACH: f32 = 2.9;

pub fn right_of(forward: Vec2) -> Vec2 {
    Vec2::new(-forward.y, forward.x)
}

// ---- the file -----------------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(untagged)]
pub enum RawPoint {
    /// `y` is the height of the point, 0 when the file does not give one.
    Named {
        x: f32,
        z: f32,
        #[serde(default)]
        y: f32,
    },
    Pair([f32; 2]),
}
impl RawPoint {
    pub fn height(self) -> f32 {
        match self {
            RawPoint::Named { y, .. } => y,
            RawPoint::Pair(_) => 0.0,
        }
    }
}
impl From<RawPoint> for Vec2 {
    fn from(p: RawPoint) -> Vec2 {
        match p {
            RawPoint::Named { x, z, .. } => Vec2::new(x, z),
            RawPoint::Pair([x, z]) => Vec2::new(x, z),
        }
    }
}
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RawLane {
    pub id: String,
    pub kind: String,
    pub from: String,
    pub to: String,
    pub path: Vec<RawPoint>,
    pub speed_limit: f32,
    pub class: String,
    pub link: String,
    pub lane_index: i32,
    pub district: String,
    pub turn: String,
    pub u_turn: bool,
    pub lane_shift: i32,
    pub control: Option<[f32; 2]>,
}
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct RawJunction {
    pub id: String,
    pub x: f32,
    pub z: f32,
    pub incoming: Vec<String>,
    pub mode: String,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct RawSpot {
    pub id: String,
    pub x: f32,
    pub z: f32,
}
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct RawWalk {
    pub kind: String,
    pub junction: Option<String>,
    pub controlled: bool,
    pub a: String,
    pub b: String,
}
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct RawWalks {
    pub nodes: Vec<RawSpot>,
    pub edges: Vec<RawWalk>,
}
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Raw {
    pub lanes: Vec<RawLane>,
    pub intersections: Vec<RawJunction>,
    pub walk: RawWalks,
}

// ---- a line to drive along ----------------------------------------------------------------------------------------------

#[derive(Clone, Debug, Default)]
pub struct Path {
    points: Vec<Vec2>,
    /// Distance from the start to each point.
    upto: Vec<f32>,
    /// The least and the greatest corner of the line.
    bounds: (Vec2, Vec2),
    /// The height of each point. Empty when the whole line lies on the ground, as all of a flat town does.
    heights: Vec<f32>,
}
impl Path {
    pub fn new(points: Vec<Vec2>) -> Path {
        Path::raised(points.into_iter().map(|p| (p, 0.0)).collect())
    }
    /// A line whose points have heights. Points that are the same place are merged.
    pub fn raised(mut points: Vec<(Vec2, f32)>) -> Path {
        points.dedup_by(|a, b| a.0.distance_squared(b.0) < 1e-6);
        let mut upto = vec![0.0; points.len()];
        for i in 1..points.len() {
            upto[i] = upto[i - 1] + points[i].0.distance(points[i - 1].0);
        }
        let none = (Vec2::INFINITY, Vec2::NEG_INFINITY);
        let bounds = points.iter().fold(none, |(low, high), p| (low.min(p.0), high.max(p.0)));
        let heights = if points.iter().all(|p| p.1 == 0.0) { vec![] } else { points.iter().map(|p| p.1).collect() };
        let points = points.into_iter().map(|p| p.0).collect();
        Path { points, upto, bounds, heights }
    }
    /// A bend from `a` to `b`, pulled towards `control`, that rises or falls from the height of `a` to that of `b`.
    pub fn bend(a: Vec2, control: Vec2, b: Vec2) -> Path {
        Path::bend_raised((a, 0.0), control, (b, 0.0))
    }
    pub fn bend_raised(a: (Vec2, f32), control: Vec2, b: (Vec2, f32)) -> Path {
        const N: usize = 16;
        Path::raised(
            (0..=N)
                .map(|i| {
                    let t = i as f32 / N as f32;
                    (a.0.lerp(control, t).lerp(control.lerp(b.0, t), t), a.1 + (b.1 - a.1) * t)
                })
                .collect(),
        )
    }
    /// The height `s` metres from the start, between the points of the line.
    pub fn height(&self, s: f32) -> f32 {
        match self.segment(s) {
            Some((i, t)) if !self.heights.is_empty() => self.heights[i - 1] + (self.heights[i] - self.heights[i - 1]) * t,
            _ => 0.0,
        }
    }
    /// How steep the line is `s` metres from the start: rise over run, positive uphill.
    pub fn grade(&self, s: f32) -> f32 {
        match self.segment(s) {
            Some((i, _)) if !self.heights.is_empty() => {
                let run = self.upto[i] - self.upto[i - 1];
                if run > 0.0 { (self.heights[i] - self.heights[i - 1]) / run } else { 0.0 }
            }
            _ => 0.0,
        }
    }
    /// The piece `s` metres from the start lies on, as the index of its end and how far along it that is (0 to 1).
    fn segment(&self, s: f32) -> Option<(usize, f32)> {
        if self.points.len() < 2 {
            return None;
        }
        let i = self.upto.partition_point(|&u| u <= s).clamp(1, self.points.len() - 1);
        let run = self.upto[i] - self.upto[i - 1];
        Some((i, if run > 0.0 { ((s - self.upto[i - 1]) / run).clamp(0.0, 1.0) } else { 0.0 }))
    }
    pub fn length(&self) -> f32 {
        self.upto.last().copied().unwrap_or(0.0)
    }
    /// Place and direction `s` metres from the start. Goes straight on past both ends.
    pub fn sample(&self, s: f32) -> (Vec2, Vec2) {
        let i = self.upto.partition_point(|&u| u <= s).clamp(1, self.points.len() - 1);
        let (a, b) = (self.points[i - 1], self.points[i]);
        let way = (b - a).normalize_or(Vec2::Y);
        (a + way * (s - self.upto[i - 1]), way)
    }
    /// Whether `p` is surely farther from the line than this. Cheap, for asking many lines before [`Path::project`].
    pub fn beyond(&self, p: Vec2, reach: f32) -> bool {
        // The centimetre is for rounding.
        p.distance_squared(p.max(self.bounds.0).min(self.bounds.1)) > (reach.max(0.0) + 0.01).powi(2)
    }
    /// The nearest place on the line: distance from the start, and how far `p` is to the right of it.
    pub fn project(&self, p: Vec2) -> (f32, f32) {
        let (mut best, mut out) = (f32::INFINITY, (0.0, 0.0));
        for i in 1..self.points.len() {
            let (a, b) = (self.points[i - 1], self.points[i]);
            let length = self.upto[i] - self.upto[i - 1];
            let way = (b - a) / length;
            let along = (p - a).dot(way).clamp(0.0, length);
            let off = p - (a + way * along);
            let far = off.length_squared();
            if far < best {
                best = far;
                let side = off.dot(right_of(way));
                out = (self.upto[i - 1] + along, far.sqrt().copysign(side));
            }
        }
        out
    }
}

// ---- the graph ----------------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Turn {
    #[default]
    Straight,
    Left,
    Right,
}

/// Road classes in order of importance at a junction without lights.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Class {
    #[default]
    Local,
    Collector,
    Downtown,
    Arterial,
}

/// Where a way comes close to another way of its cluster.
#[derive(Clone, Copy, Debug)]
pub struct Zone {
    pub with: usize,
    /// From here to here, in metres along the way that has this zone.
    pub from: f32,
    pub to: f32,
}

#[derive(Clone, Debug)]
pub struct Edge {
    pub id: String,
    pub path: Path,
    pub limit: f32,
    /// A lane of a street; otherwise a connector through a junction.
    pub lane: bool,
    /// Nobody may stop here.
    pub way: bool,
    /// Lanes: the junction at the end. Connectors: the one they cross.
    pub junction: usize,
    pub turn: Turn,
    pub u_turn: bool,
    pub shifts: bool,
    pub class: Class,
    pub district: String,
    /// A lane's own; a connector has that of the lane it comes from.
    pub approach: Approach,
    pub next: Vec<usize>,
    pub prev: Vec<usize>,
    /// The lanes beside it that run the same way.
    pub left: Option<usize>,
    pub right: Option<usize>,
    /// How far to the left the nearest lane against us runs, if there is no median between.
    pub oncoming: Option<f32>,
    /// That lane, however far off, and how far.
    pub against: Option<(usize, f32)>,
    /// It only leads to a place to turn round.
    pub dead_end: bool,
    /// Gives way at a junction without lights.
    pub yields: bool,
    /// Ways only.
    pub zones: Vec<Zone>,
}
impl Edge {
    pub fn length(&self) -> f32 {
        self.path.length()
    }
    /// Metres of road from the middle of this lane to the kerb on the left and on the right, as the city's streets are built.
    pub fn kerbs(&self) -> (f32, f32) {
        match self.class {
            // The median is on the left, and beside the kerb runs a strip for bicycles.
            Class::Arterial => (if self.left.is_some() { 4.9 } else { 1.6 }, if self.right.is_some() { 6.4 } else { 3.1 }),
            // With room for parked cars on both sides; the collector has a turning lane in the middle too.
            Class::Downtown => (7.4, 4.0),
            Class::Collector => (10.4, 4.0),
            Class::Local => (4.5, 1.5),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rule {
    Signal,
    /// Everybody stops, then goes in turn.
    Stop,
    Yield,
}

#[derive(Clone, Debug)]
pub struct Crossroads {
    pub id: String,
    pub at: Vec2,
    pub rule: Rule,
    pub cluster: usize,
    pub incoming: Vec<usize>,
}

/// A place where people cross the street.
#[derive(Clone, Copy, Debug)]
pub struct Crossing {
    /// The signalled junction it belongs to.
    pub junction: Option<usize>,
    pub a: Vec2,
    pub b: Vec2,
    pub along: Axis,
}

#[derive(Clone, Debug, Default)]
pub struct Graph {
    pub edges: Vec<Edge>,
    pub junctions: Vec<Crossroads>,
    /// The ways of each cluster.
    pub clusters: Vec<Vec<usize>>,
    pub crossings: Vec<Crossing>,
    /// Where the lanes are that cars queue in.
    cells: Cells,
}

impl Graph {
    pub fn read(text: &str) -> Result<Graph, String> {
        let raw: Raw = serde_json::from_str(text).map_err(|e| format!("graph.json: {e}"))?;
        Graph::new(&raw)
    }

    pub fn new(raw: &Raw) -> Result<Graph, String> {
        let mut graph = Graph::default();
        let mut junction_at = HashMap::new();
        let mut ends_at = HashMap::new();
        for (i, j) in raw.intersections.iter().enumerate() {
            junction_at.insert(j.id.as_str(), i);
            for lane in &j.incoming {
                ends_at.insert(lane.as_str(), i);
            }
            let rule = match (j.mode.as_str(), j.incoming.len()) {
                ("signal", _) => Rule::Signal,
                ("stop", _) => Rule::Stop,
                ("yield", _) => Rule::Yield,
                (_, 4..) => Rule::Signal,
                (_, 3) => Rule::Stop,
                _ => Rule::Yield,
            };
            graph.junctions.push(Crossroads { id: j.id.clone(), at: Vec2::new(j.x, j.z), rule, cluster: i, incoming: vec![] });
        }

        // Lanes first, then connectors: they join the end of one lane to the start of another.
        let (lanes, connectors): (Vec<_>, Vec<_>) = raw.lanes.iter().partition(|l| l.kind == "lane");
        let (mut starts, mut ends) = (HashMap::new(), HashMap::new());
        for l in lanes {
            let path = Path::raised(l.path.iter().map(|&p| (p.into(), p.height())).collect());
            if path.length() <= 0.0 {
                return Err(format!("lane {} has no length", l.id));
            }
            let Some(&junction) = ends_at.get(l.id.as_str()) else { return Err(format!("lane {} ends nowhere", l.id)) };
            let i = graph.edges.len();
            starts.insert(l.from.as_str(), i);
            ends.insert(l.to.as_str(), i);
            graph.junctions[junction].incoming.push(i);
            graph.edges.push(Edge {
                id: l.id.clone(),
                approach: Approach::of(path.sample(path.length()).1),
                way: path.length() < INNER,
                path,
                limit: l.speed_limit,
                lane: true,
                junction,
                turn: Turn::Straight,
                u_turn: false,
                shifts: false,
                class: match l.class.as_str() {
                    "arterial" => Class::Arterial,
                    "downtown" => Class::Downtown,
                    "collector" => Class::Collector,
                    _ => Class::Local,
                },
                district: l.district.clone(),
                next: vec![],
                prev: vec![],
                left: None,
                right: None,
                oncoming: None,
                against: None,
                dead_end: false,
                yields: false,
                zones: vec![],
            });
        }
        for c in connectors {
            let (Some(&from), Some(&to)) = (ends.get(c.from.as_str()), starts.get(c.to.as_str())) else {
                return Err(format!("connector {} joins nothing", c.id));
            };
            let (end, start) = (graph.edges[from].length(), 0.0);
            let a = graph.edges[from].path.sample(end);
            let b = graph.edges[to].path.sample(start);
            let (ya, yb) = (graph.edges[from].path.height(end), graph.edges[to].path.height(start));
            let turn = match c.turn.as_str() {
                "left" => Turn::Left,
                "right" => Turn::Right,
                _ => Turn::Straight,
            };
            let path = match c.control {
                Some(k) if turn != Turn::Straight => Path::bend_raised((a.0, ya), k.into(), (b.0, yb)),
                _ => Path::raised(vec![(a.0, ya), (b.0, yb)]),
            };
            if path.length() <= 0.0 {
                return Err(format!("connector {} has no length", c.id));
            }
            let i = graph.edges.len();
            let entry = graph.edges[from].clone();
            graph.edges[from].next.push(i);
            graph.edges[to].prev.push(i);
            graph.edges.push(Edge {
                id: c.id.clone(),
                path,
                limit: c.speed_limit,
                lane: false,
                way: true,
                turn,
                u_turn: c.u_turn,
                shifts: c.lane_shift != 0,
                next: vec![to],
                prev: vec![from],
                left: None,
                right: None,
                against: None,
                ..entry
            });
        }
        if let Some(stuck) = graph.edges.iter().find(|e| e.next.is_empty()) {
            return Err(format!("there is no way on from {}", stuck.id));
        }

        graph.neighbours(raw);
        graph.cluster();
        graph.priorities();
        for _ in 0..3 {
            for i in 0..graph.edges.len() {
                let dead = |n: &usize| graph.edges[*n].u_turn || graph.edges[*n].dead_end;
                graph.edges[i].dead_end = graph.edges[i].next.iter().all(dead);
            }
        }
        let spots: HashMap<&str, Vec2> = raw.walk.nodes.iter().map(|n| (n.id.as_str(), Vec2::new(n.x, n.z))).collect();
        for w in raw.walk.edges.iter().filter(|w| w.kind == "crossing") {
            if let (Some(&a), Some(&b)) = (spots.get(w.a.as_str()), spots.get(w.b.as_str())) {
                let junction = w.junction.as_deref().and_then(|j| junction_at.get(j)).copied();
                let junction = junction.filter(|&j| w.controlled && graph.junctions[j].rule == Rule::Signal);
                graph.crossings.push(Crossing { junction, a, b, along: Approach::of(b - a).axis });
            }
        }
        let lanes = graph.edges.iter().enumerate().filter(|(_, e)| e.lane && !e.way);
        graph.cells = Cells::new(lanes.map(|(i, e)| (i, e.path.points.as_slice())));
        Ok(graph)
    }

    pub fn is_empty(&self) -> bool {
        self.edges.is_empty()
    }

    /// Lanes of the same piece of street that run the same way, and the nearest one that runs against it.
    fn neighbours(&mut self, raw: &Raw) {
        let mut streets: HashMap<&str, Vec<usize>> = HashMap::new();
        for (i, l) in raw.lanes.iter().filter(|l| l.kind == "lane").enumerate() {
            streets.entry(l.link.as_str()).or_default().push(i);
        }
        for (link, lanes) in streets {
            for &i in &lanes {
                if link.is_empty() {
                    continue;
                }
                let (at, way) = self.edges[i].path.sample(self.edges[i].length() / 2.0);
                let (mut left, mut right, mut against) = (None::<(f32, usize)>, None::<(f32, usize)>, None::<(usize, f32)>);
                for &j in lanes.iter().filter(|&&j| j != i) {
                    let (s, _) = self.edges[j].path.project(at);
                    let (there, other) = self.edges[j].path.sample(s);
                    let side = (there - at).dot(right_of(way));
                    if other.dot(way) > 0.9 {
                        let slot = if side < 0.0 { &mut left } else { &mut right };
                        if side.abs() < 5.0 && slot.is_none_or(|(d, _)| side.abs() < d) {
                            *slot = Some((side.abs(), j));
                        }
                    } else if other.dot(way) < -0.9 && side < 0.0 && against.is_none_or(|(_, d)| -side < d) {
                        against = Some((j, -side));
                    }
                }
                let edge = &mut self.edges[i];
                edge.left = left.map(|l| l.1);
                edge.right = right.map(|r| r.1);
                edge.oncoming = against.map(|a| a.1).filter(|&d| d < 5.0);
                edge.against = against;
            }
        }
    }

    /// Junctions joined by inner lanes become one, and every pair of ways in it learns where the two meet.
    fn cluster(&mut self) {
        let mut group: Vec<usize> = (0..self.junctions.len()).collect();
        for e in self.edges.iter().filter(|e| e.lane && e.way) {
            if let Some(&before) = e.prev.first() {
                let (a, b) = (group[self.edges[before].junction], group[e.junction]);
                group.iter_mut().filter(|g| **g == b).for_each(|g| *g = a);
            }
        }
        let mut names = group.clone();
        names.sort_unstable();
        names.dedup();
        self.clusters = vec![vec![]; names.len()];
        for (j, g) in self.junctions.iter_mut().zip(&group) {
            j.cluster = names.binary_search(g).unwrap_or(0);
        }
        for (i, e) in self.edges.iter().enumerate().filter(|(_, e)| e.way) {
            self.clusters[self.junctions[e.junction].cluster].push(i);
        }
        for ways in &self.clusters {
            for &a in ways {
                let mut zones = vec![];
                for &b in ways {
                    // Two ways out of one lane share their start: there the cars follow each other.
                    if a == b || self.edges[a].prev == self.edges[b].prev || self.follows(a, b) || self.follows(b, a) {
                        continue;
                    }
                    let (pa, pb) = (&self.edges[a].path, &self.edges[b].path);
                    let steps = (pa.length() / 0.5).ceil() as usize;
                    let mut met: Option<(f32, f32)> = None;
                    for k in 0..=steps {
                        let s = pa.length() * k as f32 / steps as f32;
                        if pb.project(pa.sample(s).0).1.abs() < REACH {
                            met = Some((met.map_or(s, |m| m.0), s));
                        }
                    }
                    if let Some((from, to)) = met {
                        zones.push(Zone { with: b, from, to });
                    }
                }
                self.edges[a].zones = zones;
            }
        }
    }
    fn follows(&self, a: usize, b: usize) -> bool {
        self.edges[a].next.contains(&b)
    }

    /// Who gives way where there are no lights: the lesser road, and the road that ends at a T.
    fn priorities(&mut self) {
        for j in 0..self.junctions.len() {
            let lanes = &self.junctions[j].incoming;
            let best = lanes.iter().map(|&l| self.edges[l].class).max().unwrap_or_default();
            let straight = |l: usize| self.edges[l].next.iter().any(|&n| self.edges[n].turn == Turn::Straight);
            let through = lanes.iter().any(|&l| self.edges[l].class == best && straight(l));
            let yields: Vec<usize> = lanes.iter().copied().filter(|&l| self.edges[l].class < best || (through && !straight(l))).collect();
            for l in yields {
                self.edges[l].yields = true;
                for n in self.edges[l].next.clone() {
                    self.edges[n].yields = true;
                }
            }
        }
    }

    /// The nearest lane to a place that runs `way`, within `reach` metres: the lane, the distance along it and to its right.
    /// The height of the road a body at `y` stands on: of the lane nearest to `at` that lies at about that height, 0 when
    /// there is none within `reach`. A bridge over a road is therefore its own road, not the one below it.
    pub fn road_height(&self, at: Vec2, y: f32, reach: f32) -> f32 {
        let mut best: Option<(f32, f32)> = None;
        self.cells.outward(at, reach, |i| {
            let e = &self.edges[i];
            let (s, side) = e.path.project(at);
            if side.abs() <= reach {
                let h = e.path.height(s);
                if best.is_none_or(|b| (h - y).abs() < b.0) {
                    best = Some(((h - y).abs(), h));
                }
            }
            reach
        });
        best.map_or(0.0, |b| b.1)
    }

    pub fn nearest(&self, at: Vec2, way: Option<Vec2>, reach: f32) -> Option<(usize, f32, f32)> {
        let mut best: Option<(usize, f32, f32)> = None;
        self.cells.outward(at, reach, |i| {
            let e = &self.edges[i];
            let far = best.map_or(reach, |b| b.2.abs());
            if e.path.beyond(at, far) {
                return far;
            }
            let (s, side) = e.path.project(at);
            // Of two that are just as near it is the one with the lower number, whichever comes first here.
            let nearer = side.abs() <= reach && best.is_none_or(|b| (side.abs(), i) < (b.2.abs(), b.0));
            if nearer && way.is_none_or(|w| e.path.sample(s).1.dot(w) > 0.3) {
                best = Some((i, s, side));
                return side.abs();
            }
            far
        });
        best
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_town;

    #[test]
    fn a_path_knows_its_right_side() {
        let p = Path::new(vec![Vec2::ZERO, Vec2::new(0.0, 10.0), Vec2::new(10.0, 10.0)]);
        assert_eq!(p.length(), 20.0);
        assert_eq!(p.sample(15.0), (Vec2::new(5.0, 10.0), Vec2::X));
        // Driving along +z the kerb is at -x, as in the city's export.
        assert_eq!(p.project(Vec2::new(-2.0, 4.0)), (4.0, 2.0));
        assert_eq!(p.project(Vec2::new(3.0, 4.0)), (4.0, -3.0));
    }

    /// Asks for places within `size` of the middle, and compares with measuring every lane. How many lanes it found.
    fn compare(g: &Graph, size: f32, asks: usize) -> usize {
        let mut dice = 11u32;
        let mut random = |size: f32| {
            dice = dice.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            ((dice >> 8) as f32 / (1u32 << 24) as f32 - 0.5) * 2.0 * size
        };
        let lanes: Vec<usize> = (0..g.edges.len()).filter(|&i| g.edges[i].lane && !g.edges[i].way).collect();
        let mut found = 0;
        for i in 0..asks {
            // Anywhere, on a lane, right between two lanes, and at the end of one, where others end too.
            let e = &g.edges[lanes[i * 7 % lanes.len()]];
            let other = &g.edges[lanes[(i * 7 + 1) % lanes.len()]];
            let along = (random(0.5) + 0.5) * e.length();
            let at = match i / 8 % 4 {
                0 => Vec2::new(random(size), random(size)),
                1 => e.path.sample(along).0 + Vec2::new(random(4.0), random(4.0)),
                2 => (e.path.sample(along).0 + other.path.sample(along).0) / 2.0,
                _ => e.path.sample(if i % 3 == 0 { 0.0 } else { e.length() }).0,
            };
            let way = (i % 2 == 0).then(|| Vec2::new(random(1.0), random(1.0)).normalize_or(Vec2::X));
            let reach = [2.8, 3.0, 12.0, 60.0, 60.0, 400.0, 1e4, 1e4][i % 8];
            let mut best: Option<(usize, f32, f32)> = None;
            for &i in &lanes {
                let e = &g.edges[i];
                let (s, side) = e.path.project(at);
                assert!(!e.path.beyond(at, side.abs()), "{at} is {side} from {}", e.id);
                if side.abs() <= reach && best.is_none_or(|b| side.abs() < b.2.abs()) && way.is_none_or(|w| e.path.sample(s).1.dot(w) > 0.3)
                {
                    best = Some((i, s, side));
                }
            }
            assert_eq!(g.nearest(at, way, reach), best, "{at} {way:?} {reach}");
            found += best.is_some() as usize;
        }
        found
    }

    #[test]
    fn the_nearest_lane_is_the_same_as_when_all_are_measured() {
        let found = compare(&test_town::grid(), 260.0, 800);
        assert!(found > 400, "{found}");
        assert!(Path::new(vec![Vec2::ZERO, Vec2::X]).beyond(Vec2::new(5.0, 0.0), 3.9));
        assert_eq!(Graph::default().nearest(Vec2::ZERO, None, 1e4), None);
    }

    #[test]
    fn the_nearest_lane_is_the_same_in_the_real_city() {
        let file = oc_city::export::folder().join("graph.json");
        let Ok(text) = std::fs::read_to_string(&file) else {
            assert!(std::env::var_os("REQUIRE_ASSETS").is_none(), "the city export is missing");
            eprintln!("SKIPPED: run `node tools/fetch-assets.mjs` first");
            return;
        };
        let g = Graph::read(&text).unwrap();
        // Far outside the city too.
        assert!(compare(&g, 1500.0, 1600) > 800);
    }

    #[test]
    fn ways_that_cross_or_merge_know_each_other_and_parallel_ones_do_not() {
        let g = test_town::grid();
        let find = |a: &str, b: &str| {
            let id = format!("turn:lane:{a}:lane:{b}");
            g.edges.iter().position(|e| e.id == id).unwrap_or_else(|| panic!("no {id}"))
        };
        let meets = |a: usize, b: usize| g.edges[a].zones.iter().any(|z| z.with == b);
        let north = find("1,0>1,1:0", "1,1>1,2:0");
        let north_kerb = find("1,0>1,1:1", "1,1>1,2:1");
        let south = find("1,2>1,1:0", "1,1>1,0:0");
        let east = find("0,1>1,1:0", "1,1>2,1:0");
        let left = find("1,2>1,1:0", "1,1>0,1:0");
        assert!(!meets(north, north_kerb) && !meets(north, south));
        assert!(meets(north, east) && meets(east, north));
        assert!(meets(left, north) && meets(left, east) && !meets(left, south));
        // Where the side street ends at the main road it gives way.
        let lane = |id: &str| g.edges.iter().find(|e| e.id == format!("lane:{id}")).unwrap();
        assert!(lane("0,2>1,2:0").yields && !lane("1,1>1,2:0").yields);
        assert!(lane("0,1>0,2:0").oncoming.is_some() && lane("1,0>1,1:0").oncoming.is_none());
    }

    #[test]
    fn junctions_close_together_are_one_cluster() {
        let mut raw = test_town::raw();
        let before = Graph::new(&raw).unwrap().clusters.len();
        // Pull one street in to a stub too short for a car.
        for l in raw.lanes.iter_mut().filter(|l| l.link == "0,0-0,1" && l.kind == "lane") {
            let (a, b): (Vec2, Vec2) = (l.path[0].into(), l.path[1].into());
            let m = (a + b) / 2.0;
            l.path = [a, b].map(|p| RawPoint::Pair((m + (p - m).clamp_length_max(2.0)).into())).to_vec();
        }
        let g = Graph::new(&raw).unwrap();
        assert_eq!(g.clusters.len(), before - 1);
        assert_eq!(g.edges.iter().filter(|e| e.lane && e.way).count(), 2);
    }
}
