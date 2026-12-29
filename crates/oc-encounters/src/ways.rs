//! The pavements and lanes of the city: how somebody walks or drives from here to there.

use crate::{forward, left, turn};
use glam::Vec2;
use oc_city::graph::{Lane, read_anchors, read_lanes};
use oc_platform::fs;
use serde::Deserialize;
use std::{
    cmp::Reverse,
    collections::{BinaryHeap, HashMap},
    path::Path,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum District {
    Downtown,
    Midrise,
    Corridor,
    Suburb,
    /// The avenues between the four, the quay and the beach.
    Edge,
}
impl District {
    fn named(id: &str) -> District {
        match id {
            "downtown" => District::Downtown,
            "midrise" => District::Midrise,
            "corridor" => District::Corridor,
            "suburb" => District::Suburb,
            _ => District::Edge,
        }
    }
    /// As people call it.
    pub fn name(self) -> &'static str {
        match self {
            District::Downtown => "Ledger Heights",
            District::Midrise => "Midrise",
            District::Corridor => "the Corridor",
            District::Suburb => "Alderbank",
            District::Edge => "the avenue",
        }
    }
}

/// A piece of pavement between two corners, or a crossing.
#[derive(Clone, Copy, Debug)]
pub struct Side {
    pub a: usize,
    pub b: usize,
    pub crossing: bool,
    pub width: f32,
}
/// A place on a lane.
#[derive(Clone, Copy, Debug)]
pub struct On {
    pub lane: usize,
    pub at: Vec2,
    pub way: Vec2,
    /// Metres from the lane's start.
    pub along: f32,
}
#[derive(Clone, Copy, Debug)]
pub struct Shop {
    pub door: Vec2,
    /// Out into the street, length 1.
    pub out: Vec2,
}

#[derive(Clone, Debug, Default)]
pub struct Ways {
    pub nodes: Vec<Vec2>,
    pub sides: Vec<Side>,
    links: Vec<Vec<(usize, f32)>>,
    pub lanes: Vec<Lane>,
    /// The lanes next to a kerb that are long enough to stop on.
    pub kerbs: Vec<usize>,
    /// Junctions with traffic lights.
    pub lights: Vec<Vec2>,
    pub shops: Vec<Shop>,
    /// Least and greatest corner.
    areas: Vec<(District, Vec2, Vec2)>,
}

#[derive(Deserialize)]
struct Graph {
    walk: Walk,
    intersections: Vec<Junction>,
}
#[derive(Deserialize)]
struct Walk {
    nodes: Vec<Node>,
    edges: Vec<Edge>,
}
#[derive(Deserialize)]
struct Node {
    id: String,
    x: f32,
    z: f32,
}
#[derive(Deserialize)]
struct Edge {
    kind: String,
    a: String,
    b: String,
    width: Option<f32>,
}
#[derive(Deserialize)]
struct Junction {
    x: f32,
    z: f32,
    mode: String,
}
#[derive(Deserialize)]
struct Layout {
    districts: Vec<Area>,
}
#[derive(Deserialize)]
struct Area {
    id: String,
    polygon: Vec<[f32; 2]>,
}

fn json<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}

pub fn length(path: &[Vec2]) -> f32 {
    path.windows(2).map(|w| w[0].distance(w[1])).sum()
}
/// How far along a path the point nearest to `p` is, that point, and the direction there.
pub fn onto(path: &[Vec2], p: Vec2) -> (f32, Vec2, Vec2) {
    let mut best = (0.0, path.first().copied().unwrap_or(p), Vec2::Y);
    let (mut least, mut before) = (f32::INFINITY, 0.0);
    for w in path.windows(2) {
        let (part, long) = (w[1] - w[0], w[0].distance(w[1]));
        let way = part / long.max(1e-4);
        let s = (p - w[0]).dot(way).clamp(0.0, long);
        let q = w[0] + way * s;
        if q.distance_squared(p) < least {
            least = q.distance_squared(p);
            best = (before + s, q, way);
        }
        before += long;
    }
    best
}
/// The point so many metres along a path.
pub fn along(path: &[Vec2], mut metres: f32) -> Vec2 {
    for w in path.windows(2) {
        let long = w[0].distance(w[1]);
        if metres <= long {
            return w[0].lerp(w[1], metres / long.max(1e-4));
        }
        metres -= long;
    }
    path.last().copied().unwrap_or_default()
}

/// Costs in millimetres, so that they can be sorted.
fn mm(metres: f32) -> u64 {
    (f64::from(metres) * 1000.0) as u64
}

/// The cheapest way from any start to any end. Returns the places passed, and none when there is no way.
fn cheapest(
    n: usize,
    starts: &[(usize, f32)],
    ends: &[(usize, f32)],
    next: impl Fn(usize, &mut dyn FnMut(usize, f32)),
) -> Option<Vec<usize>> {
    let mut cost = vec![u64::MAX; n];
    let mut from = vec![usize::MAX; n];
    let mut open = BinaryHeap::new();
    for &(s, c) in starts {
        if mm(c) < cost[s] {
            cost[s] = mm(c);
            open.push(Reverse((mm(c), s)));
        }
    }
    let mut best: Option<(u64, usize)> = None;
    while let Some(Reverse((c, at))) = open.pop() {
        if best.is_some_and(|b| c >= b.0) {
            break;
        }
        if c > cost[at] {
            continue;
        }
        if let Some(e) = ends.iter().find(|e| e.0 == at) {
            let whole = c + mm(e.1);
            if best.is_none_or(|b| whole < b.0) {
                best = Some((whole, at));
            }
        }
        next(at, &mut |to, metres| {
            let c = c + mm(metres);
            if c < cost[to] {
                (cost[to], from[to]) = (c, at);
                open.push(Reverse((c, to)));
            }
        });
    }
    let mut path = vec![best?.1];
    while let Some(&f) = from.get(*path.last()?).filter(|f| **f != usize::MAX) {
        path.push(f);
    }
    path.reverse();
    Some(path)
}

impl Ways {
    pub fn read(folder: &Path) -> Result<Ways, String> {
        let graph: Graph = json(&folder.join("graph.json"))?;
        let layout: Layout = json(&folder.join("layout.json"))?;
        let index: HashMap<&str, usize> = graph.walk.nodes.iter().enumerate().map(|(i, n)| (n.id.as_str(), i)).collect();
        let nodes = graph.walk.nodes.iter().map(|n| Vec2::new(n.x, n.z)).collect();
        let sides = graph.walk.edges.iter().filter_map(|e| {
            let (a, b) = (*index.get(e.a.as_str())?, *index.get(e.b.as_str())?);
            Some(Side { a, b, crossing: e.kind == "crossing", width: e.width.unwrap_or(2.0) })
        });
        let sides = sides.collect();
        let lights = graph.intersections.iter().filter(|j| j.mode == "signal").map(|j| Vec2::new(j.x, j.z)).collect();
        let anchors = read_anchors(folder)?;
        let shops = anchors.iter().filter(|a| a.name.starts_with("shop-") && a.name.ends_with("-door")).map(|a| {
            let at = a.at();
            Shop { door: Vec2::new(at.x, at.z), out: -forward(a.yaw) }
        });
        let shops = shops.collect();
        let areas = layout.districts.iter().filter(|d| !d.polygon.is_empty()).map(|d| {
            let corners = || d.polygon.iter().map(|p| Vec2::from(*p));
            (District::named(&d.id), corners().fold(Vec2::INFINITY, Vec2::min), corners().fold(Vec2::NEG_INFINITY, Vec2::max))
        });
        Ok(Ways::new(nodes, sides, read_lanes(folder)?, lights, shops, areas.collect()))
    }

    pub fn new(
        nodes: Vec<Vec2>,
        sides: Vec<Side>,
        lanes: Vec<Lane>,
        lights: Vec<Vec2>,
        shops: Vec<Shop>,
        areas: Vec<(District, Vec2, Vec2)>,
    ) -> Ways {
        let mut links = vec![Vec::new(); nodes.len()];
        for s in &sides {
            // A crossing costs a little more than it is long: nobody zigzags over a street.
            let metres = nodes[s.a].distance(nodes[s.b]) + if s.crossing { 6.0 } else { 0.0 };
            links[s.a].push((s.b, metres));
            links[s.b].push((s.a, metres));
        }
        let mut ways = Ways { nodes, sides, links, lanes, kerbs: Vec::new(), lights, shops, areas };
        ways.kerbs = (0..ways.lanes.len()).filter(|&i| ways.is_kerb(i)).collect();
        ways
    }

    /// Straight, long, no turn, and no other lane between it and the pavement on its right.
    fn is_kerb(&self, i: usize) -> bool {
        let path = &self.lanes[i].path;
        let (Some(&a), Some(&b)) = (path.first(), path.last()) else { return false };
        let long = length(path);
        if long < 48.0 || a.distance(b) < long * 0.995 {
            return false;
        }
        let (way, middle) = ((b - a).normalize_or_zero(), a.lerp(b, 0.5));
        !self.lanes.iter().enumerate().any(|(k, other)| {
            let (_, p, along) = onto(&other.path, middle);
            let off = p - middle;
            k != i && along.dot(way) > 0.9 && (1.5..4.5).contains(&off.dot(-left(way))) && off.dot(way).abs() < 2.0
        })
    }

    pub fn district(&self, p: Vec2) -> District {
        self.areas.iter().find(|a| p.cmpge(a.1).all() && p.cmple(a.2).all()).map_or(District::Edge, |a| a.0)
    }

    // ---- on foot ----

    pub fn ends(&self, side: &Side) -> (Vec2, Vec2) {
        (self.nodes[side.a], self.nodes[side.b])
    }

    /// The nearest pavement: which, and the point on it.
    pub fn pavement(&self, p: Vec2) -> Option<(usize, Vec2)> {
        let on = |(i, s): (usize, &Side)| {
            let (a, b) = self.ends(s);
            (i, onto(&[a, b], p).1)
        };
        let all = self.sides.iter().enumerate().filter(|(_, s)| !s.crossing).map(on);
        all.min_by(|x, y| x.1.distance_squared(p).total_cmp(&y.1.distance_squared(p)))
    }

    /// Over pavements and crossings. The last point is `to` itself.
    pub fn walk(&self, from: Vec2, to: Vec2) -> Vec<Vec2> {
        let (Some((a, p)), Some((b, q))) = (self.pavement(from), self.pavement(to)) else { return vec![to] };
        if a == b || from.distance(to) < 6.0 {
            return vec![to];
        }
        let ends = |side: usize, at: Vec2| {
            let s = &self.sides[side];
            [(s.a, self.nodes[s.a].distance(at)), (s.b, self.nodes[s.b].distance(at))]
        };
        let next = |at: usize, go: &mut dyn FnMut(usize, f32)| self.links[at].iter().for_each(|l| go(l.0, l.1));
        let Some(path) = cheapest(self.nodes.len(), &ends(a, p), &ends(b, q), next) else { return vec![to] };
        let mut line: Vec<Vec2> = path.into_iter().map(|n| self.nodes[n]).collect();
        line.push(q);
        if q.distance(to) > 0.5 {
            line.push(to);
        }
        line
    }

    /// Where somebody who walks on in this direction gets to next.
    pub fn stroll(&self, p: Vec2, way: Vec2) -> Vec2 {
        let Some((side, _)) = self.pavement(p) else { return p + way * 10.0 };
        let (a, b) = self.ends(&self.sides[side]);
        let ahead = |q: Vec2| (q - p).normalize_or_zero().dot(way);
        let mut best = (if ahead(a) > ahead(b) { a } else { b }, f32::NEG_INFINITY);
        // At a corner the streets that lead on from there count too.
        for n in [self.sides[side].a, self.sides[side].b].into_iter().filter(|n| self.nodes[*n].distance(p) < 2.5) {
            for &(to, _) in &self.links[n] {
                let q = self.nodes[to];
                if q.distance(p) > 2.5 && ahead(q) > best.1 {
                    best = (q, ahead(q));
                }
            }
        }
        best.0
    }

    // ---- by car ----

    /// The nearest lane that leads this way, if a way is asked for.
    pub fn lane(&self, p: Vec2, yaw: Option<f32>) -> Option<On> {
        let mut best: Option<(f32, On)> = None;
        for (i, lane) in self.lanes.iter().enumerate() {
            let near = |q: &Vec2| q.distance_squared(p);
            // Far from both ends and from its middle: not worth a closer look.
            let (Some(a), Some(b)) = (lane.path.first(), lane.path.last()) else { continue };
            if best.is_some_and(|b| b.0 < 400.0) && near(a).min(near(b)).min(near(&a.lerp(*b, 0.5))) > (a.distance(*b) / 4.0 + 40.0).powi(2)
            {
                continue;
            }
            let (along, at, way) = onto(&lane.path, p);
            let off = yaw.map_or(0.0, |yaw| turn(yaw, crate::heading(way)).abs());
            let cost = at.distance_squared(p) + if off > 1.0 { 400.0 } else { off * 10.0 };
            if best.is_none_or(|b| cost < b.0) {
                best = Some((cost, On { lane: i, at, way, along }));
            }
        }
        best.map(|b| b.1)
    }

    /// Over the lanes from one place to another.
    pub fn road(&self, from: On, to: On) -> Option<Vec<Vec2>> {
        let mut line = vec![from.at];
        let mut add = |lane: usize, low: f32, high: f32| {
            let mut s = 0.0;
            for (i, p) in self.lanes[lane].path.iter().enumerate() {
                if i > 0 {
                    s += self.lanes[lane].path[i - 1].distance(*p);
                }
                if s > low && s < high && line.last().is_none_or(|l| l.distance(*p) > 0.3) {
                    line.push(*p);
                }
            }
        };
        if from.lane == to.lane && to.along > from.along {
            add(from.lane, from.along, to.along);
        } else {
            let rest = |lane: usize| length(&self.lanes[lane].path);
            let starts: Vec<(usize, f32)> = self.lanes[from.lane].next.iter().map(|n| (*n, rest(from.lane) - from.along)).collect();
            let next = |at: usize, go: &mut dyn FnMut(usize, f32)| {
                let turns = if self.lanes[at].u_turn { 60.0 } else { 0.0 };
                self.lanes[at].next.iter().for_each(|n| go(*n, rest(at) + turns));
            };
            let path = cheapest(self.lanes.len(), &starts, &[(to.lane, to.along)], next)?;
            add(from.lane, from.along, f32::INFINITY);
            let last = path.len() - 1;
            for (i, lane) in path.into_iter().enumerate() {
                add(lane, -1.0, if i == last { to.along } else { f32::INFINITY });
            }
        }
        line.push(to.at);
        Some(line)
    }

    /// A road to somewhere so far off, as the crow flies: the line to drive. None when the tries find nothing.
    pub fn away(&self, from: Vec2, yaw: f32, off: (f32, f32), dice: &mut crate::dice::Dice) -> Option<Vec<Vec2>> {
        let start = self.lane(from, Some(yaw))?;
        // Most streets are too far off, and those of the other town across the bay always are.
        for _ in 0..48 {
            let lane = *self.kerbs.get(dice.below(self.kerbs.len()))?;
            let path = &self.lanes[lane].path;
            let s = length(path) * dice.between(0.35, 0.65);
            let at = along(path, s);
            if (off.0..off.1).contains(&at.distance(from)) {
                let to = On { lane, at, way: onto(path, at).2, along: s };
                if let Some(line) = self.road(start, to) {
                    return Some(line);
                }
            }
        }
        None
    }
}

/// The kerb side of a lane, where a car can stop out of the way.
pub fn kerb(at: Vec2, way: Vec2) -> Vec2 {
    at - left(way) * 2.6
}
