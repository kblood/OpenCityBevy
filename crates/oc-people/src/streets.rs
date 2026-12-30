//! Where people walk: pavement lines, crossings, carriageways, benches and districts, read from the city export.

use crate::trouble::Trouble;
use glam::Vec2;
use oc_city::{
    collide::World,
    export::{BoxRow, City},
    fill::{self, walks},
    graph::read_anchors,
};
use oc_platform::fs;
use serde::Deserialize;
use std::{
    cmp::Reverse,
    collections::{BinaryHeap, HashMap},
    path::Path,
    sync::OnceLock,
};

/// The road class of an alley. Its mouth is a driveway that the pavement runs straight across, so it counts as no street.
const ALLEY: u8 = 4;
/// A walker's body, and the height range that solids are looked for in.
pub const RADIUS: f32 = 0.28;
pub const LOW: f32 = 0.25;
pub const HIGH: f32 = 1.75;
/// Half width of the walk strip at a corner.
const PORTAL: f32 = 0.6;
/// The look for free ground beside a walk line: every metre along it, every 0.2 m to each side, up to 3 m out.
const STEP: f32 = 1.0;
const SLOT: f32 = 0.2;
const SLOTS: i32 = 15;
/// No free ground is looked for farther aside than this.
pub const WIDEST: f32 = SLOTS as f32 * SLOT;

/// The right-hand side of a direction (y up, right-handed).
pub fn right(way: Vec2) -> Vec2 {
    Vec2::new(-way.y, way.x)
}
pub fn yaw_of(way: Vec2) -> f32 {
    way.x.atan2(way.y)
}

/// One direction of a walk line. Links come in pairs: `id ^ 1` is the same line walked the other way.
#[derive(Clone, Copy, Debug)]
pub struct Link {
    pub from: u32,
    pub to: u32,
    pub a: Vec2,
    pub b: Vec2,
    pub way: Vec2,
    pub length: f32,
    /// How far a walker may stray to each side of the line.
    pub half: f32,
    pub crossing: Option<u32>,
}
impl Link {
    /// Metres along the line and to its right.
    pub fn place(&self, p: Vec2) -> (f32, f32) {
        let d = p - self.a;
        (d.dot(self.way), d.dot(right(self.way)))
    }
    pub fn point(&self, along: f32, side: f32) -> Vec2 {
        self.a + self.way * along + right(self.way) * side
    }
    /// The strip's half width there: it narrows to a portal at both corners.
    pub fn half_at(&self, along: f32) -> f32 {
        let inside = along.clamp(0.0, self.length);
        self.half.min(PORTAL + inside.min(self.length - inside))
    }
    /// 0 for a line along x, 1 along z: the two walk signals of a junction.
    pub fn axis(&self) -> usize {
        usize::from(self.way.y.abs() > self.way.x.abs())
    }
}

#[derive(Clone, Debug)]
pub struct Crossing {
    /// The junction's id, or the export's id of a crossing between junctions.
    pub id: String,
    pub signalled: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Bench {
    pub at: Vec2,
    pub y: f32,
    /// The way a sitter faces.
    pub front: Vec2,
}

/// The roof of a bus stop, open to the street.
#[derive(Clone, Debug)]
pub struct Shelter {
    pub at: Vec2,
    /// Towards the road.
    pub front: Vec2,
    /// Where people stand, the ones at the back first.
    pub places: Vec<Vec2>,
}
impl Shelter {
    pub fn new(at: Vec2, front: Vec2, y: f32, solids: &World) -> Shelter {
        let spot = |ahead: f32, side: f32| at + front * ahead + right(front) * side;
        let rows = [(0.1, 0.0), (0.1, 1.4), (0.1, -1.4), (0.1, 0.7), (0.1, -0.7), (0.8, 1.05), (0.8, 0.0), (0.8, -1.05)];
        let places = rows.map(|(ahead, side)| spot(ahead, side)).into_iter().filter(|p| !in_solid(solids, *p, y)).collect();
        Shelter { at, front, places }
    }
}

/// Where a musician plays, and where people stop to listen.
#[derive(Clone, Debug)]
pub struct Stage {
    pub at: Vec2,
    /// Towards the listeners.
    pub front: Vec2,
    pub places: Vec<Vec2>,
}
/// The named places with a musician nearby.
const STAGES: [&str; 3] = ["plaza-centre", "downtown-street", "midrise-street"];

#[derive(Clone, Copy, Debug)]
struct Strip {
    x0: f32,
    z0: f32,
    x1: f32,
    z1: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineKind {
    Pavement,
    Crossing,
}
/// A walk line to build [`Streets`] from.
#[derive(Clone, Debug)]
pub struct Line {
    pub a: usize,
    pub b: usize,
    pub kind: LineKind,
    pub width: f32,
    /// The junction or crossing it belongs to, or its street.
    pub id: String,
}

#[derive(Default)]
pub struct Streets {
    pub nodes: Vec<Vec2>,
    pub links: Vec<Link>,
    /// The links that leave each node.
    pub out: Vec<Vec<u32>>,
    pub crossings: Vec<Crossing>,
    pub benches: Vec<Bench>,
    pub shelters: Vec<Shelter>,
    pub stages: Vec<Stage>,
    roads: Vec<Strip>,
    road_cells: HashMap<(i32, i32), Vec<u32>>,
    districts: Vec<(String, Vec2, Vec2)>,
    /// Free ground beside each line, found when somebody first walks it.
    free: Vec<OnceLock<Box<[u32]>>>,
}

const CELL: f32 = 16.0;
fn cell(v: f32) -> i32 {
    (v / CELL).floor() as i32
}

#[derive(Deserialize)]
struct Graph {
    intersections: Vec<Junction>,
    walk: Walk,
}
#[derive(Deserialize)]
struct Junction {
    id: String,
    mode: String,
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
    id: Option<String>,
    link: Option<String>,
    junction: Option<String>,
    width: Option<f32>,
}
#[derive(Deserialize)]
struct Layout {
    districts: Vec<District>,
}
#[derive(Deserialize)]
struct District {
    id: String,
    polygon: Vec<[f32; 2]>,
}

fn json<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T, String> {
    let text = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_slice(&text).map_err(|e| format!("{}: {e}", path.display()))
}

impl Streets {
    pub fn read(folder: &Path, city: &City, solids: &World) -> Result<Streets, String> {
        let graph: Graph = json(&folder.join("graph.json"))?;
        let layout: Layout = json(&folder.join("layout.json"))?;
        let index: HashMap<&str, usize> = graph.walk.nodes.iter().enumerate().map(|(i, n)| (n.id.as_str(), i)).collect();
        let mut lines = Vec::with_capacity(graph.walk.edges.len());
        for e in &graph.walk.edges {
            let (Some(&a), Some(&b)) = (index.get(e.a.as_str()), index.get(e.b.as_str())) else {
                return Err(format!("graph.json: walk edge {}/{} has no such node", e.a, e.b));
            };
            let kind = if e.kind == "crossing" { LineKind::Crossing } else { LineKind::Pavement };
            let id = e.id.clone().or_else(|| e.junction.clone()).or_else(|| e.link.as_ref().map(|l| format!("street:{l}")));
            lines.push(Line { a, b, kind, width: e.width.unwrap_or(2.0), id: id.unwrap_or_default() });
        }
        let roads: Vec<[f32; 4]> =
            city.tiles.iter().flat_map(|t| &t.roads).filter(|r| r.kind != ALLEY).map(|r| [r.x0, r.z0, r.x1, r.z1]).collect();
        let signals = graph.intersections.into_iter().filter(|j| j.mode == "signal").map(|j| j.id).collect::<Vec<_>>();
        let mut nodes: Vec<Vec2> = graph.walk.nodes.iter().map(|n| Vec2::new(n.x, n.z)).collect();
        let free = |a: Vec2, b: Vec2| {
            let steps = (a.distance(b) / 0.25).ceil() as i32;
            let on = |p: Vec2| roads.iter().any(|r| p.x > r[0] && p.x < r[2] && p.y > r[1] && p.y < r[3]);
            (0..=steps).map(|i| a.lerp(b, i as f32 / steps.max(1) as f32)).all(|p| !on(p) && !in_solid(solids, p, 0.0))
        };
        for walk in walks() {
            tie(&mut nodes, &mut lines, &walk, &free);
        }
        let mut streets = Streets::build(nodes, &lines, roads, &signals);
        for d in layout.districts {
            let low = d.polygon.iter().fold(Vec2::INFINITY, |m, p| m.min(Vec2::from(*p)));
            let high = d.polygon.iter().fold(Vec2::NEG_INFINITY, |m, p| m.max(Vec2::from(*p)));
            streets.districts.push((d.id, low, high));
        }
        for p in city.tiles.iter().flat_map(|t| &t.props).filter(|p| p.kind == "bench") {
            let (at, front) = (Vec2::new(p.x, p.z), Vec2::new(p.yaw.sin(), p.yaw.cos()));
            // Sit towards the open side.
            let open = |way: Vec2| !streets.on_road(at + way * 0.75, 0.1) && !in_solid(solids, at + way * 0.75, p.y);
            if let Some(front) = [front, -front].into_iter().find(|way| open(*way)) {
                streets.benches.push(Bench { at, y: p.y, front });
            }
        }
        // Every bus stop has the same roof, 1.91 m by 4.44 m; the road is to one of its long sides.
        let is = |a: f32, b: f32| (a - b).abs() < 0.02;
        let roof = |b: &&BoxRow| is(b.size[0], 1.91) && is(b.size[1], 0.08) && is(b.size[2], 4.44) && b.centre[1] < 4.0;
        for b in city.tiles.iter().flat_map(|t| &t.boxes).filter(roof) {
            let (at, front) = (Vec2::new(b.centre[0], b.centre[2]), Vec2::new(b.yaw.cos(), -b.yaw.sin()));
            if streets.shelters.iter().any(|s| s.at.distance(at) < 1.0) {
                continue;
            }
            let road = |way: Vec2| (2..=8).find(|&m| streets.on_road(at + way * m as f32, 0.0)).unwrap_or(99);
            let front = if road(-front) < road(front) { -front } else { front };
            let shelter = Shelter::new(at, front, 0.16, solids);
            streets.shelters.push(shelter);
        }
        let anchors = read_anchors(folder)?;
        let spot = |p: [f32; 3]| Vec2::new(p[0], p[2]);
        let doors: Vec<Vec2> = anchors.iter().filter(|a| a.name.ends_with("-door")).map(|a| spot(a.position)).collect();
        for a in anchors.iter().filter(|a| STAGES.contains(&a.name.as_str())) {
            let stage = streets.stage(spot(a.position), a.position[1], solids, &doors);
            streets.stages.extend(stage);
        }
        Ok(streets)
    }

    /// `roads` are x0, z0, x1, z1. `signals` names the junctions with lights.
    pub fn build(nodes: Vec<Vec2>, lines: &[Line], roads: Vec<[f32; 4]>, signals: &[String]) -> Streets {
        let mut s = Streets { out: vec![Vec::new(); nodes.len()], nodes, ..Default::default() };
        for r in roads {
            let i = s.roads.len() as u32;
            // One metre more, so that a widened question still finds the road in one cell.
            for x in cell(r[0] - 1.0)..=cell(r[2] + 1.0) {
                for z in cell(r[1] - 1.0)..=cell(r[3] + 1.0) {
                    s.road_cells.entry((x, z)).or_default().push(i);
                }
            }
            s.roads.push(Strip { x0: r[0], z0: r[1], x1: r[2], z1: r[3] });
        }
        let mut named: HashMap<String, u32> = HashMap::new();
        for line in lines {
            let (a, b) = (s.nodes[line.a], s.nodes[line.b]);
            let length = a.distance(b);
            if length < 0.01 || s.out[line.a].iter().any(|&l| s.links[l as usize].to == line.b as u32) {
                continue;
            }
            // A pavement line that runs over a carriageway is a crossing in all but name.
            let steps = (length / 0.25).ceil() as i32;
            let over = || (0..=steps).any(|i| s.on_road(a.lerp(b, i as f32 / steps as f32), -0.05));
            let crossing = (line.kind == LineKind::Crossing || over()).then(|| {
                *named.entry(line.id.clone()).or_insert_with(|| {
                    let signalled = signals.contains(&line.id);
                    s.crossings.push(Crossing { id: line.id.clone(), signalled });
                    s.crossings.len() as u32 - 1
                })
            });
            let half = (if crossing.is_some() { 2.4 } else { line.width } / 2.0 - 0.3).max(0.2);
            let link = Link { from: line.a as u32, to: line.b as u32, a, b, way: (b - a) / length, length, half, crossing };
            s.out[line.a].push(s.links.len() as u32);
            s.links.push(link);
            s.out[line.b].push(s.links.len() as u32);
            s.links.push(Link { from: link.to, to: link.from, a: b, b: a, way: -link.way, ..link });
        }
        s.free.resize_with(s.links.len() / 2, OnceLock::new);
        s
    }

    pub fn link(&self, id: u32) -> &Link {
        &self.links[id as usize]
    }

    /// On a carriageway, or within `grow` metres of one (at most 1).
    pub fn on_road(&self, p: Vec2, grow: f32) -> bool {
        self.road_cells.get(&(cell(p.x), cell(p.y))).is_some_and(|list| {
            list.iter().any(|&i| {
                let r = &self.roads[i as usize];
                p.x > r.x0 - grow && p.x < r.x1 + grow && p.y > r.z0 - grow && p.y < r.z1 + grow
            })
        })
    }

    /// No road on the straight line from `a` to `b`.
    pub fn dry_way(&self, a: Vec2, b: Vec2) -> bool {
        let steps = a.distance(b).ceil().max(1.0) as i32;
        (0..=steps).all(|i| !self.on_road(a.lerp(b, i as f32 / steps as f32), 0.1))
    }

    /// The best place for a musician near `wish`: room for listeners, his back to a wall, out of the way of whoever walks by.
    pub fn stage(&self, wish: Vec2, y: f32, solids: &World, doors: &[Vec2]) -> Option<Stage> {
        let on = |l: &Link, p: Vec2| l.point(l.place(p).0.clamp(0.0, l.length), 0.0).distance(p);
        let lines: Vec<&Link> = self.links.iter().step_by(2).filter(|l| on(l, wish) < 16.0).collect();
        let aside = |p: Vec2, gap: f32| lines.iter().all(|l| on(l, p) > gap);
        let free = |p: Vec2| !self.on_road(p, 0.4) && !in_solid(solids, p, y) && doors.iter().all(|d| d.distance(p) > 3.0);
        let mut best: Option<(f32, Stage)> = None;
        for i in 0..17 * 17 {
            let at = wish + Vec2::new((i % 17 - 8) as f32, (i / 17 - 8) as f32) * 1.25;
            if !aside(at, 1.1) || !free(at) {
                continue;
            }
            for front in (0..8).map(|k| Vec2::from_angle(k as f32 * std::f32::consts::FRAC_PI_4)) {
                let arc = [(0.0, 2.6), (0.45, 2.3), (-0.45, 2.3), (0.95, 2.5), (-0.95, 2.5)];
                let spots = arc.map(|(turn, reach)| at + Vec2::from_angle(turn).rotate(front) * reach);
                let places: Vec<Vec2> = spots.into_iter().filter(|p| free(*p) && free(at.midpoint(*p))).collect();
                if places.len() < 3 {
                    continue;
                }
                let roomy = places.iter().filter(|p| aside(**p, 0.7)).count() as f32;
                let wall = if in_solid(solids, at - front * 1.2, y) { 1.5 } else { 0.0 };
                let score = places.len() as f32 + roomy + wall - at.distance(wish) * 0.1;
                if best.as_ref().is_none_or(|b| score > b.0) {
                    best = Some((score, Stage { at, front, places }));
                }
            }
        }
        best.map(|b| b.1)
    }

    /// The nearest point on a pavement line: the link, the point and its distance.
    pub fn nearest(&self, p: Vec2) -> Option<(u32, Vec2, f32)> {
        let mut best: Option<(u32, Vec2, f32)> = None;
        for (i, link) in self.links.iter().enumerate().step_by(2).filter(|(_, l)| l.crossing.is_none()) {
            let on = link.point(link.place(p).0.clamp(0.0, link.length), 0.0);
            let gap = on.distance(p);
            if best.is_none_or(|b| gap < b.2) {
                best = Some((i as u32, on, gap));
            }
        }
        best
    }

    /// The pavement node nearest to a point on the ground that has a line out of it, and its distance.
    pub fn nearest_node(&self, p: Vec2) -> Option<(u32, f32)> {
        (0..self.nodes.len())
            .filter(|&n| !self.out[n].is_empty())
            .map(|n| (n as u32, self.nodes[n].distance(p)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// The cheapest way along the pavements from one node to another, as the links to walk in order (crossings included). Empty when
    /// they are the same node; `None` when no way links them.
    pub fn route(&self, from: u32, to: u32) -> Option<Vec<u32>> {
        let mut best = vec![f32::INFINITY; self.nodes.len()];
        let mut came = vec![u32::MAX; self.nodes.len()];
        best[from as usize] = 0.0;
        // Non-negative floats order the same as their bits, so the heap can hold the bits.
        let mut heap = BinaryHeap::from([Reverse((0u32, from))]);
        while let Some(Reverse((bits, node))) = heap.pop() {
            if node == to {
                break;
            }
            let here = f32::from_bits(bits);
            if here > best[node as usize] {
                continue;
            }
            for &l in &self.out[node as usize] {
                let link = self.link(l);
                let d = here + link.length;
                if d < best[link.to as usize] {
                    best[link.to as usize] = d;
                    came[link.to as usize] = l;
                    heap.push(Reverse((d.to_bits(), link.to)));
                }
            }
        }
        if !best[to as usize].is_finite() {
            return None;
        }
        let mut path = Vec::new();
        let mut at = to;
        while at != from {
            let l = came[at as usize];
            path.push(l);
            at = self.link(l).from;
        }
        path.reverse();
        Some(path)
    }

    pub fn district(&self, p: Vec2) -> &str {
        let gap = |d: &(String, Vec2, Vec2)| (d.1 - p).max(p - d.2).max(Vec2::ZERO).length();
        self.districts.iter().min_by(|a, b| gap(a).total_cmp(&gap(b))).map_or("downtown", |d| d.0.as_str())
    }

    /// How many people a district draws, as a share of downtown's.
    pub fn busy(&self, p: Vec2) -> f32 {
        match self.district(p) {
            "midrise" => 0.85,
            "park" => 0.78,
            "suburb" | "suburbs" => 0.65,
            "corridor" | "industrial" => 0.5,
            "docks" => 0.42,
            "highway" => 0.0,
            _ => 1.0,
        }
    }
    /// How full its purses are.
    pub fn wealth(&self, p: Vec2) -> f32 {
        match self.district(p) {
            "downtown" => 1.25,
            "midrise" => 1.1,
            "park" | "corridor" => 0.9,
            "industrial" => 0.75,
            "docks" => 0.7,
            _ => 1.0,
        }
    }

    /// The free side offset nearest to `wish` on the next metres of a link, so that a walker goes round a bench or a tree in
    /// good time. `wish` comes back when everything ahead is blocked.
    pub fn clear_side(&self, solids: &World, id: u32, along: f32, wish: f32) -> f32 {
        let link = &self.links[id as usize];
        // Kept for the first link of the pair; its twin reads it backwards.
        let reverse = id & 1 == 1;
        let rows = self.free[id as usize / 2].get_or_init(|| {
            let link = &self.links[(id & !1) as usize];
            (0..=(link.length / STEP).ceil() as i32)
                .map(|row| {
                    (-SLOTS..=SLOTS).fold(0u32, |bits, slot| {
                        let p = link.point((row as f32 * STEP).min(link.length), slot as f32 * SLOT);
                        let open = !in_solid(solids, p, 0.0) && (link.crossing.is_some() || !self.on_road(p, 0.3));
                        bits | (u32::from(open) << (slot + SLOTS))
                    })
                })
                .collect()
        });
        let (from, sign) = if reverse { (link.length - along, -1) } else { (along, 1) };
        let row = |ahead: f32| {
            let at = ((from + ahead * sign as f32) / STEP).round() as i32;
            rows[at.clamp(0, rows.len() as i32 - 1) as usize]
        };
        for reach in [&[0.0f32, 1.0, 2.0, 3.0][..], &[0.0, 1.0, 2.0], &[1.0, 2.0], &[1.0]] {
            let open = reach.iter().filter(|&&r| along + r < link.length + 0.5).fold(u32::MAX, |bits, &r| bits & row(r));
            let gap = |slot: &i32| ((slot * sign) as f32 * SLOT - wish).abs();
            let best = (-SLOTS..=SLOTS).filter(|slot| open >> (slot + SLOTS) & 1 == 1).min_by(|a, b| gap(a).total_cmp(&gap(b)));
            if let Some(slot) = best {
                let side = (slot * sign) as f32 * SLOT;
                return if (side - wish).abs() < SLOT { wish } else { side };
            }
        }
        wish
    }

    /// Up to four links to a random place at least two links away, inside `reach` of `centre` when there is one.
    /// Never into `trouble`, so there may be none.
    pub fn trip(&self, start: u32, came_from: u32, centre: Vec2, reach: f32, roll: f32, trouble: &Trouble) -> Vec<u32> {
        let mut steps = vec![(start, usize::MAX, 0u32, 0u8, true)];
        let mut seen = vec![start];
        if self.out[start as usize].iter().any(|&l| self.link(l).to != came_from) {
            seen.push(came_from);
        }
        let mut i = 0;
        while i < steps.len() {
            let (node, _, _, depth, inside) = steps[i];
            if depth < 4 {
                for &l in &self.out[node as usize] {
                    let Link { to, a, b, .. } = *self.link(l);
                    if !seen.contains(&to) && trouble.bars(a, b).is_none() {
                        seen.push(to);
                        steps.push((to, i, l, depth + 1, inside && self.nodes[to as usize].distance(centre) < reach));
                    }
                }
            }
            i += 1;
        }
        let pick = |test: &dyn Fn(&Step) -> bool| {
            let fit: Vec<usize> = (1..steps.len()).filter(|&i| test(&steps[i])).collect();
            (!fit.is_empty()).then(|| fit[((roll * fit.len() as f32) as usize).min(fit.len() - 1)])
        };
        let end = pick(&|s| s.3 >= 2 && s.4).or_else(|| pick(&|s| s.3 >= 2)).or_else(|| pick(&|_| true));
        trace(&steps, end.unwrap_or(0), |s| (s.1, s.2))
    }

    /// The way along pavements, never over a crossing, that best trades distance from `danger` and all `trouble` for its length.
    pub fn escape(&self, start: u32, danger: Vec2, trouble: &Trouble) -> Vec<u32> {
        let mut steps = vec![(start, usize::MAX, 0u32, 0u8, 0.0f32)];
        let mut seen = vec![start];
        let (mut best, mut score) = (0, trouble.gap(self.nodes[start as usize], danger));
        let mut i = 0;
        while i < steps.len() {
            let (node, _, _, depth, cost) = steps[i];
            if depth < 5 {
                for &l in &self.out[node as usize] {
                    let link = self.link(l);
                    if link.crossing.is_some() || seen.contains(&link.to) {
                        continue;
                    }
                    seen.push(link.to);
                    let cost = cost + link.length;
                    steps.push((link.to, i, l, depth + 1, cost));
                    let worth = trouble.gap(link.b, danger) - cost * 0.45;
                    if worth > score {
                        (best, score) = (steps.len() - 1, worth);
                    }
                }
            }
            i += 1;
        }
        trace(&steps, best, |s| (s.1, s.2))
    }
}

/// So far from a pavement a path may end, and so much beside the straight way to it somebody looks for a free one.
const TO_PAVEMENT: f32 = 14.5;
const BESIDE: [f32; 9] = [0.0, 1.0, -1.0, 2.0, -2.0, 3.5, -3.5, 5.0, -5.0];

/// Ties the paths of a park, a wood or a car park to the pavements beside it. A path that ends at a wall or far from any pavement is
/// left out, and so is a park that nobody gets to.
pub fn tie(nodes: &mut Vec<Vec2>, lines: &mut Vec<Line>, walk: &fill::Walk, free: &dyn Fn(Vec2, Vec2) -> bool) {
    let places: Vec<Vec2> = walk.places.iter().map(|p| Vec2::from(*p)).collect();
    let mut ways = walk.ways.clone();
    // Where each mouth comes to a pavement: before anything is changed, so that two mouths may come to the same one.
    let mut joined = Vec::new();
    for &(mouth, out) in &walk.mouths {
        let (from, out) = (places[mouth], Vec2::from(out));
        let ends = lines.iter().filter(|l| l.kind == LineKind::Pavement).flat_map(|l| {
            let (a, b) = (nodes[l.a], nodes[l.b]);
            let (long, way) = (a.distance(b), (b - a).normalize_or_zero());
            let straight = (from - a).dot(way);
            BESIDE.into_iter().map(move |aside| a + way * (straight + aside).clamp(0.0, long))
        });
        // Out of the park, and not along its hedge.
        let mut ends: Vec<(f32, Vec2)> =
            ends.map(|p| (p.distance(from), p)).filter(|(d, p)| *d < TO_PAVEMENT && (*p - from).dot(out) > d * 0.5).collect();
        ends.sort_by(|a, b| a.0.total_cmp(&b.0));
        match ends.iter().find(|(_, p)| free(from, *p)) {
            Some((_, p)) => joined.push((mouth, *p)),
            None => ways.retain(|w| w.0 != mouth && w.1 != mouth),
        }
    }
    if joined.is_empty() {
        return;
    }
    let first = nodes.len();
    nodes.extend(&places);
    let id = format!("walk:{}:{}", places[0].x, places[0].y);
    let line = |a: usize, b: usize| Line { a, b, kind: LineKind::Pavement, width: 2.0, id: id.clone() };
    lines.extend(ways.iter().map(|&(a, b)| line(first + a, first + b)));
    for (mouth, p) in joined {
        let corner = nodes[..first]
            .iter()
            .position(|n| n.distance(p) < 1.5)
            .filter(|&n| nodes[n].distance(p) < 0.05 || free(places[mouth], nodes[n]));
        let on = corner.unwrap_or_else(|| {
            nodes.push(p);
            let new = nodes.len() - 1;
            // The pavement now goes through here.
            let on = |l: &Line| {
                let (a, b) = (nodes[l.a], nodes[l.b]);
                let long = a.distance(b);
                let along = (p - a).dot((b - a) / long.max(0.01));
                l.kind == LineKind::Pavement && along > 0.0 && along < long && (a + (b - a) / long * along).distance(p) < 0.01
            };
            if let Some(i) = lines.iter().position(on) {
                let rest = Line { a: new, ..lines[i].clone() };
                lines[i].b = new;
                lines.push(rest);
            }
            new
        });
        lines.push(line(first + mouth, on));
    }
}

/// A node, the step before it, the link between, how many links from the start, and whether all of it is within reach.
type Step = (u32, usize, u32, u8, bool);

fn trace<T>(steps: &[T], mut at: usize, back: impl Fn(&T) -> (usize, u32)) -> Vec<u32> {
    let mut path = Vec::new();
    while at > 0 {
        let (parent, link) = back(&steps[at]);
        path.push(link);
        at = parent;
    }
    path.reverse();
    path
}

/// How deep a person standing at `p` is in something solid.
pub fn depth(solids: &World, p: Vec2, y: f32) -> f32 {
    solids.slide(p, RADIUS, y + LOW, y + HIGH).0.distance(p)
}
pub fn in_solid(solids: &World, p: Vec2, y: f32) -> bool {
    depth(solids, p, y) > 0.01
}
