//! Places by name and the ways between them, from the city export's anchors.json, graph.json and layout.json.
//!
//! A point is `Vec2(x, z)`, a heading `atan2(x, z)`.

use crate::drive::near;
use glam::Vec2;
use oc_city::{collide::World, export::City};
use serde::Deserialize;
use std::{
    cmp::Reverse,
    collections::{BTreeMap, BinaryHeap, HashMap, HashSet, VecDeque},
    path::Path,
};

pub fn heading(way: Vec2) -> f32 {
    way.x.atan2(way.y)
}
pub fn forward(yaw: f32) -> Vec2 {
    Vec2::new(yaw.sin(), yaw.cos())
}
/// To the left of `forward`; traffic drives on the right.
pub fn left(way: Vec2) -> Vec2 {
    Vec2::new(way.y, -way.x)
}
/// Shortest turn from `a` to `b`.
pub fn turn(a: f32, b: f32) -> f32 {
    let d = (b - a).rem_euclid(std::f32::consts::TAU);
    if d > std::f32::consts::PI { d - std::f32::consts::TAU } else { d }
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Anchor {
    pub name: String,
    /// walk, drive, shore, swim or view.
    pub kind: String,
    pub position: [f32; 3],
    pub yaw: f32,
}
impl Anchor {
    pub fn at(&self) -> Vec2 {
        Vec2::new(self.position[0], self.position[2])
    }
}

/// A stretch of road that is driven one way.
#[derive(Clone, Debug)]
pub struct Lane {
    pub id: String,
    pub line: Vec<Vec2>,
    pub length: f32,
    pub limit: f32,
    pub class: String,
    pub street: String,
    /// A way over a junction, not a place to stop or start.
    pub turn: bool,
    pub u_turn: bool,
    /// Lanes that go on from its end.
    pub next: Vec<usize>,
}
impl Lane {
    /// The point and the direction this far along.
    pub fn point(&self, along: f32) -> (Vec2, Vec2) {
        let mut left = along;
        for pair in self.line.windows(2) {
            let part = pair[1] - pair[0];
            let length = part.length();
            if left <= length || pair[1] == self.line[self.line.len() - 1] {
                let way = part.normalize_or(Vec2::Y);
                return (pair[0] + way * left.clamp(0.0, length), way);
            }
            left -= length;
        }
        (self.line[0], Vec2::Y)
    }
}

/// A place on a lane.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub lane: usize,
    pub along: f32,
    pub at: Vec2,
    pub way: Vec2,
    /// From the point that was asked for.
    pub off: f32,
}

#[derive(Default)]
pub struct Map {
    pub anchors: BTreeMap<String, Anchor>,
    pub lanes: Vec<Lane>,
    walks: Vec<Vec2>,
    /// For each pavement corner: the neighbour and the metres to it.
    steps: Vec<Vec<(usize, f32)>>,
    districts: Vec<(String, Vec<Vec2>)>,
    /// Where roads cross, with lights or without: the middle, and from there to where cars wait.
    junctions: Vec<(Vec2, f32)>,
    /// Pedestrian crossings, from kerb to kerb.
    crossings: Vec<(Vec2, Vec2)>,
    /// From [`bus_stops`]; the files read here do not name them all.
    pub bus_stops: Vec<Vec2>,
}

#[derive(Deserialize)]
struct AnchorFile {
    anchors: Vec<Anchor>,
}
#[derive(Deserialize)]
#[serde(untagged)]
enum Point {
    Named { x: f32, z: f32 },
    Pair([f32; 2]),
}
impl Point {
    fn at(&self) -> Vec2 {
        match *self {
            Point::Named { x, z } => Vec2::new(x, z),
            Point::Pair([x, z]) => Vec2::new(x, z),
        }
    }
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LaneRow {
    id: String,
    kind: String,
    from: String,
    to: String,
    path: Vec<Point>,
    speed_limit: f32,
    #[serde(default)]
    class: String,
    #[serde(default)]
    street: String,
    #[serde(default)]
    u_turn: bool,
}
#[derive(Deserialize)]
struct WalkNode {
    id: String,
    x: f32,
    z: f32,
}
#[derive(Deserialize)]
struct WalkEdge {
    a: String,
    b: String,
    #[serde(default)]
    kind: String,
}
#[derive(Deserialize)]
struct Junction {
    x: f32,
    z: f32,
    arms: u32,
    standoff: f32,
}
#[derive(Deserialize)]
struct Walks {
    nodes: Vec<WalkNode>,
    edges: Vec<WalkEdge>,
}
#[derive(Deserialize)]
struct GraphFile {
    lanes: Vec<LaneRow>,
    walk: Walks,
    #[serde(default)]
    intersections: Vec<Junction>,
}
#[derive(Deserialize)]
struct District {
    id: String,
    polygon: Vec<[f32; 2]>,
}
#[derive(Deserialize)]
struct LayoutFile {
    districts: Vec<District>,
}

impl Map {
    pub fn read(folder: &Path) -> Result<Map, String> {
        let text = |name: &str| oc_platform::fs::read_to_string(folder.join(name)).map_err(|e| format!("{name}: {e}"));
        Map::parse(&text("anchors.json")?, &text("graph.json")?, &text("layout.json")?)
    }

    pub fn parse(anchors: &str, graph: &str, layout: &str) -> Result<Map, String> {
        let anchors: AnchorFile = serde_json::from_str(anchors).map_err(|e| format!("anchors.json: {e}"))?;
        let graph: GraphFile = serde_json::from_str(graph).map_err(|e| format!("graph.json: {e}"))?;
        let layout: LayoutFile = serde_json::from_str(layout).map_err(|e| format!("layout.json: {e}"))?;

        let mut starts: HashMap<&str, Vec<usize>> = HashMap::new();
        for (i, row) in graph.lanes.iter().enumerate() {
            starts.entry(&row.from).or_default().push(i);
        }
        let lanes = graph
            .lanes
            .iter()
            .map(|row| {
                let line: Vec<Vec2> = row.path.iter().map(Point::at).collect();
                Lane {
                    id: row.id.clone(),
                    length: line.windows(2).map(|p| p[0].distance(p[1])).sum(),
                    line,
                    limit: row.speed_limit,
                    class: row.class.clone(),
                    street: row.street.clone(),
                    turn: row.kind != "lane",
                    u_turn: row.u_turn,
                    next: starts.get(row.to.as_str()).cloned().unwrap_or_default(),
                }
            })
            .collect::<Vec<_>>();
        if let Some(lane) = lanes.iter().find(|l| l.line.len() < 2) {
            return Err(format!("graph.json: {} has no way", lane.id));
        }

        let index: HashMap<&str, usize> = graph.walk.nodes.iter().enumerate().map(|(i, n)| (n.id.as_str(), i)).collect();
        let walks: Vec<Vec2> = graph.walk.nodes.iter().map(|n| Vec2::new(n.x, n.z)).collect();
        let mut steps = vec![Vec::new(); walks.len()];
        let mut crossings = Vec::new();
        for edge in &graph.walk.edges {
            let (Some(&a), Some(&b)) = (index.get(edge.a.as_str()), index.get(edge.b.as_str())) else {
                return Err(format!("graph.json: no pavement corner {} or {}", edge.a, edge.b));
            };
            let metres = walks[a].distance(walks[b]);
            steps[a].push((b, metres));
            steps[b].push((a, metres));
            if edge.kind == "crossing" {
                crossings.push((walks[a], walks[b]));
            }
        }
        // With one arm or two it is a turning place or a bend.
        let junctions = graph.intersections.iter().filter(|j| j.arms > 2);
        Ok(Map {
            anchors: anchors.anchors.into_iter().map(|a| (a.name.clone(), a)).collect(),
            lanes,
            walks,
            steps,
            districts: layout.districts.into_iter().map(|d| (d.id, d.polygon.iter().map(|p| Vec2::from(*p)).collect())).collect(),
            junctions: junctions.map(|j| (Vec2::new(j.x, j.z), j.standoff)).collect(),
            crossings,
            bus_stops: Vec::new(),
        })
    }

    pub fn lane(&self, id: &str) -> Option<usize> {
        self.lanes.iter().position(|l| l.id == id)
    }

    /// What people call this part of town.
    pub fn district(&self, p: Vec2) -> &'static str {
        if let Some(name) = oc_city::outland::larkhaven(p) {
            return name;
        }
        let hit = self.districts.iter().find(|(_, ring)| inside(ring, p)).map(|(id, _)| id.as_str());
        match hit {
            Some("downtown") => "Ledger Heights",
            Some("midrise") => "Midrise",
            Some("corridor") => "Corridor",
            Some("suburb") => "Alderbank",
            _ => "the ring road",
        }
    }

    /// The nearest place on a lane. With a heading, a lane that goes the wrong way counts as up to 20 m farther.
    pub fn nearest_lane(&self, p: Vec2, yaw: Option<f32>) -> Option<Spot> {
        let mut best: Option<(f32, Spot)> = None;
        for (i, lane) in self.lanes.iter().enumerate().filter(|(_, l)| !l.turn) {
            let mut before = 0.0;
            for pair in lane.line.windows(2) {
                let part = pair[1] - pair[0];
                let length = part.length().max(1e-3);
                let way = part / length;
                let along = (p - pair[0]).dot(way).clamp(0.0, length);
                let at = pair[0] + way * along;
                let off = at.distance(p);
                let cost = off + yaw.map_or(0.0, |y| 10.0 * (1.0 - forward(y).dot(way)));
                if best.as_ref().is_none_or(|(c, _)| cost < *c) {
                    best = Some((cost, Spot { lane: i, along: before + along, at, way, off }));
                }
                before += length;
            }
        }
        best.map(|(_, spot)| spot)
    }

    /// The way for a car, as points, from one place on a lane to another. The first point is `from.at`, the last `to.at`.
    pub fn road(&self, from: Spot, to: Spot) -> Option<Vec<Vec2>> {
        if from.lane == to.lane && from.along <= to.along {
            return Some(self.cut(from.lane, from.along, to.along, Vec::new()));
        }
        // Dijkstra over lanes, counted at each lane's end. A U-turn costs as much as a block.
        let mut cost = vec![f32::INFINITY; self.lanes.len()];
        let mut came = vec![usize::MAX; self.lanes.len()];
        let mut open = BinaryHeap::new();
        cost[from.lane] = self.lanes[from.lane].length - from.along;
        // A loop back onto the first lane is found when it is entered a second time.
        let mut again = None;
        open.push((Reverse(order(cost[from.lane])), from.lane));
        while let Some((Reverse(c), i)) = open.pop() {
            if c > order(cost[i]) {
                continue;
            }
            if i == to.lane && i != from.lane {
                break;
            }
            for &n in &self.lanes[i].next {
                if n == to.lane && n == from.lane {
                    again = again.or(Some(i));
                    open.clear();
                    break;
                }
                let lane = &self.lanes[n];
                let next = cost[i] + lane.length + if lane.u_turn { 120.0 } else { 0.0 };
                if next < cost[n] {
                    (cost[n], came[n]) = (next, i);
                    open.push((Reverse(order(next)), n));
                }
            }
        }
        let mut chain = Vec::new();
        let mut i = if to.lane == from.lane { again? } else { to.lane };
        if to.lane == from.lane {
            chain.push(to.lane);
        }
        while i != from.lane {
            if i == usize::MAX || cost[i].is_infinite() {
                return None;
            }
            chain.push(i);
            i = came[i];
        }
        let mut line = self.cut(from.lane, from.along, f32::INFINITY, Vec::new());
        for (n, &i) in chain.iter().rev().enumerate() {
            let end = if n + 1 == chain.len() { to.along } else { f32::INFINITY };
            line = self.cut(i, 0.0, end, line);
        }
        Some(line)
    }

    /// The way for somebody who only wants to be gone: on along the street, as straight as the crossings let them, this far or a
    /// little more.
    pub fn onward(&self, from: Spot, metres: f32) -> Vec<Vec2> {
        let mut line = self.cut(from.lane, from.along, f32::INFINITY, Vec::new());
        let (mut lane, mut far) = (from.lane, self.lanes[from.lane].length - from.along);
        while far < metres {
            let way = self.lanes[lane].point(self.lanes[lane].length).1;
            let straight = |n: usize| self.lanes[n].point(self.lanes[n].length).1.dot(way) - f32::from(self.lanes[n].u_turn) * 9.0;
            let next = self.lanes[lane].next.iter().copied().filter(|n| self.lanes[*n].length > 0.05);
            let Some(next) = next.max_by(|a, b| straight(*a).total_cmp(&straight(*b))) else { break };
            line = self.cut(next, 0.0, f32::INFINITY, line);
            (lane, far) = (next, far + self.lanes[next].length);
        }
        line
    }

    /// Adds the part of a lane between two distances to `line`.
    fn cut(&self, lane: usize, from: f32, to: f32, mut line: Vec<Vec2>) -> Vec<Vec2> {
        let lane = &self.lanes[lane];
        let mut add = |p: Vec2| {
            if line.last().is_none_or(|q: &Vec2| q.distance(p) > 0.05) {
                line.push(p);
            }
        };
        add(lane.point(from).0);
        let mut along = 0.0;
        for pair in lane.line.windows(2) {
            along += pair[0].distance(pair[1]);
            if along > from && along < to {
                add(pair[1]);
            }
        }
        // A place in the middle of a crossing lies at the very end of a lane, and that end belongs to the way there.
        if to <= lane.length {
            add(lane.point(to).0);
        }
        line
    }

    /// The nearest point on a pavement, and the corners at the ends of that pavement.
    pub fn pavement(&self, p: Vec2) -> Option<(Vec2, usize, usize)> {
        let mut best: Option<(f32, Vec2, usize, usize)> = None;
        for (a, steps) in self.steps.iter().enumerate() {
            for &(b, length) in steps.iter().filter(|(b, _)| *b > a) {
                let part = self.walks[b] - self.walks[a];
                let along = (p - self.walks[a]).dot(part) / (length * length).max(1e-3);
                let at = self.walks[a] + part * along.clamp(0.0, 1.0);
                let off = at.distance(p);
                if best.is_none_or(|b| off < b.0) {
                    best = Some((off, at, a, b));
                }
            }
        }
        best.map(|(_, at, a, b)| (at, a, b))
    }

    /// The way on foot over pavements and crossings. Ends at `to` itself.
    pub fn walk(&self, from: Vec2, to: Vec2) -> Option<Vec<Vec2>> {
        let (Some(a), Some(b)) = (self.pavement(from), self.pavement(to)) else {
            return None;
        };
        if (a.1, a.2) == (b.1, b.2) || from.distance(to) < 6.0 {
            return Some(vec![to]);
        }
        let mut cost = vec![f32::INFINITY; self.walks.len()];
        let mut came = vec![usize::MAX; self.walks.len()];
        let mut open = BinaryHeap::new();
        for end in [a.1, a.2] {
            cost[end] = a.0.distance(self.walks[end]);
            open.push((Reverse(order(cost[end])), end));
        }
        while let Some((Reverse(c), i)) = open.pop() {
            if c > order(cost[i]) {
                continue;
            }
            for &(n, metres) in &self.steps[i] {
                if cost[i] + metres < cost[n] {
                    (cost[n], came[n]) = (cost[i] + metres, i);
                    open.push((Reverse(order(cost[n])), n));
                }
            }
        }
        let rest = |end: usize| cost[end] + self.walks[end].distance(b.0);
        let mut i = if rest(b.1) <= rest(b.2) { b.1 } else { b.2 };
        if cost[i].is_infinite() {
            return None;
        }
        let mut line = vec![to, b.0];
        while i != usize::MAX {
            line.push(self.walks[i]);
            i = came[i];
        }
        line.reverse();
        Some(line)
    }

    /// Whether a person can stand here, with free ground all the way from a pavement or a lane.
    pub fn on_foot(&self, solids: &World, p: Vec2) -> Result<(), String> {
        // On the beach one walks straight down from the grass, into the water to the knees.
        let grass = oc_city::collide::stay_in_world(p, 0.35);
        let sand = p.x > grass.x && crate::sea::bottom(p) > -2.4;
        let p = if sand { grass } else { p };
        let floor = solids.ground(p, 1.0, 0.0);
        // The coast across the bay is dry above the sea, and its beach lies lower than Port Wren's streets: its ground is the
        // game's own, so only the water is refused there. Port Wren keeps its floor at knee height.
        let dry_coast = oc_city::outland::COAST.near(p) && floor > oc_city::outland::SEA;
        if !dry_coast && (floor < -0.5 || oc_city::collide::stay_in_world(p, 0.35).distance(p) > 0.01) {
            return Err("in the water or outside the city".into());
        }
        let (stand, _) = solids.slide(p, 0.35, floor + 0.35, floor + 1.8);
        if stand.distance(p) > 0.6 {
            return Err(format!("something solid stands there ({:.1} m off)", stand.distance(p)));
        }
        if self.way_out(solids, stand, 0.35) { Ok(()) } else { Err("no free way from a pavement or a road".into()) }
    }

    /// Whether something round of this radius can get from here to a pavement or a lane, round whatever stands in between. A car
    /// needs a lane.
    fn way_out(&self, solids: &World, from: Vec2, radius: f32) -> bool {
        const STEP: f32 = 0.5;
        // The water's edge on the beach lies 75 m from the nearest pavement.
        const FAR: f32 = 80.0;
        let foot = radius < 1.0;
        let pavements = self.steps.iter().enumerate().flat_map(|(a, s)| s.iter().map(move |(b, _)| (self.walks[a], self.walks[*b])));
        let lanes = self.lanes.iter().flat_map(|l| l.line.windows(2).map(|p| (p[0], p[1])));
        let ends: Vec<_> = pavements.filter(|_| foot).chain(lanes).filter(|(a, b)| near(from, *a, *b) < FAR).collect();
        let mut seen = HashSet::from([(0, 0)]);
        let mut next = VecDeque::from([((0, 0), solids.ground(from, 1.0, 0.0))]);
        while let Some(((x, z), floor)) = next.pop_front() {
            let p = from + Vec2::new(x as f32, z as f32) * STEP;
            if ends.iter().any(|(a, b)| near(p, *a, *b) < 1.0) {
                return true;
            }
            for (x, z) in [(x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)] {
                let to = from + Vec2::new(x as f32, z as f32) * STEP;
                if to.distance(from) > FAR || !seen.insert((x, z)) {
                    continue;
                }
                next.extend(free_step(solids, to, floor, radius).map(|ground| ((x, z), ground)));
            }
        }
        false
    }

    /// Whether a car can come here: a lane passes, over a junction too, or there is a free way out to one, as from a forecourt.
    pub fn by_car(&self, solids: &World, p: Vec2) -> Result<(), String> {
        let off = |l: &Lane| l.line.windows(2).map(|s| near(p, s[0], s[1])).fold(f32::INFINITY, f32::min);
        if self.lanes.iter().any(|l| off(l) < 9.0) {
            let spot = self.nearest_lane(p, None).ok_or("no roads")?;
            return fits(solids, spot.at, heading(spot.way));
        }
        if self.way_out(solids, p, 1.2) { Ok(()) } else { Err("no way out to a road".into()) }
    }

    /// Inside a place where roads cross.
    pub fn in_junction(&self, p: Vec2) -> bool {
        self.junctions.iter().any(|(middle, half)| (p - *middle).abs().max_element() < *half)
    }

    /// Where a car left standing is in the way: where roads cross, less than 5 m from a crossing, or at a bus stop.
    pub fn in_the_way(&self, p: Vec2) -> bool {
        self.in_junction(p)
            || self.crossings.iter().any(|(a, b)| near(p, *a, *b) < 5.0)
            || self.bus_stops.iter().any(|s| s.distance(p) < 8.0)
    }

    /// Where a new car comes to stand at the kerb, and which of `cars` have to go first: at `p` itself, where parked cars give way, or
    /// beside it when somebody else's car stands there. By day a street may be parked full, with no place left but where roads cross.
    pub fn room(&self, solids: &World, p: Vec2, way: Vec2, cars: &[Standing]) -> (Vec2, Vec<usize>) {
        let place = self.free_place(solids, p, way, |q| cars.iter().any(|c| !c.parked && c.reaches(q, way, 2.8)));
        // Room for a truck, and for a car to pull out.
        let gone = cars.iter().enumerate().filter(|(_, c)| c.parked && c.reaches(place, way, 4.0));
        (place, gone.map(|(i, _)| i).collect())
    }

    /// A free place for a car near `p`: `p` itself, or the nearest one along `way` that `taken` leaves free, where no tree or lamp
    /// stands and where the car is not in the way. When there is none within 26 m, on along the same street up to 52 m, and then
    /// rather in the way than nowhere.
    pub fn free_place(&self, solids: &World, p: Vec2, way: Vec2, taken: impl Fn(Vec2) -> bool) -> Vec2 {
        if !taken(p) {
            return p;
        }
        let free = |q: &Vec2| !taken(*q) && fits(solids, *q, heading(way)).is_ok();
        // No farther than 52 m: the depots take a car away that is too far from the player, and would bring it again at once.
        let places = |from: i32, to: i32| (from..=to).flat_map(move |n| [n, -n]).map(move |n| p + way * (6.5 * n as f32));
        let street = |q: Vec2| self.nearest_lane(q, Some(heading(way))).map(|s| (self.lanes[s.lane].street.as_str(), s.off));
        // Off the street there may be a wall farther on.
        let here = street(p).filter(|s| s.1 < 9.0);
        let same = |q: Vec2| here.zip(street(q)).is_some_and(|(a, b)| a.0 == b.0 && (a.1 - b.1).abs() < 1.0);
        places(1, 4)
            .find(|q| free(q) && !self.in_the_way(*q))
            .or_else(|| places(5, 8).find(|q| free(q) && !self.in_the_way(*q) && same(*q)))
            .or_else(|| places(1, 4).find(free))
            .unwrap_or(p)
    }

    /// A place on the streets around `p` for something that must arrive from out of sight: between `near` and `far` away,
    /// closest to `ideal`, and not in `seen`.
    pub fn out_of_sight(&self, p: Vec2, near: f32, far: f32, ideal: f32, seen: impl FnMut(Vec2) -> bool) -> Option<Spot> {
        // One that drives towards `p` is better than one that drives away.
        self.pick(p, near, far, seen, |s| (s.off - ideal).abs() + 20.0 * (1.0 - s.way.dot((p - s.at) / s.off)))
    }

    /// The same for a car that is to drive to `p`: `ideal` metres to go by road. On the wrong side of a street, or in the next one,
    /// those can be six times the metres as the crow flies.
    pub fn comes_from(&self, p: Vec2, near: f32, far: f32, ideal: f32, seen: impl FnMut(Vec2) -> bool) -> Option<Spot> {
        let to = self.nearest_lane(p, None)?;
        let rest = self.rest(to);
        self.pick(p, near, far, seen, |s| (self.by_road(&rest, s, to) - ideal).abs())
    }

    /// Metres by road from the end of each lane to a place. A U-turn costs as much as in [`Map::road`].
    pub fn rest(&self, to: Spot) -> Vec<f32> {
        let mut before = vec![Vec::new(); self.lanes.len()];
        for (i, lane) in self.lanes.iter().enumerate() {
            lane.next.iter().for_each(|n| before[*n].push(i));
        }
        let mut rest = vec![f32::INFINITY; self.lanes.len()];
        // Into the lane itself only the part up to the place counts, through any other one all of it.
        let mut open = BinaryHeap::from([(Reverse(0), None)]);
        while let Some((Reverse(c), i)) = open.pop() {
            if i.is_some_and(|i: usize| c > order(rest[i])) {
                continue;
            }
            let (lane, metres) = i.map_or((to.lane, to.along), |i| (i, rest[i] + self.lanes[i].length));
            let metres = metres + if self.lanes[lane].u_turn { 120.0 } else { 0.0 };
            for &i in &before[lane] {
                if metres < rest[i] {
                    rest[i] = metres;
                    open.push((Reverse(order(metres)), Some(i)));
                }
            }
        }
        rest
    }
    /// Metres by road from one place to another, with what [`Map::rest`] says of that one.
    pub fn by_road(&self, rest: &[f32], from: Spot, to: Spot) -> f32 {
        if from.lane == to.lane && from.along <= to.along {
            to.along - from.along
        } else {
            rest[from.lane] + self.lanes[from.lane].length - from.along
        }
    }

    fn pick(&self, p: Vec2, near: f32, far: f32, mut seen: impl FnMut(Vec2) -> bool, cost: impl Fn(Spot) -> f32) -> Option<Spot> {
        let mut best: Option<(f32, Spot)> = None;
        for (i, lane) in self.lanes.iter().enumerate().filter(|(_, l)| !l.turn && l.length > 12.0) {
            let count = (lane.length / 12.0) as usize;
            for n in 0..count {
                let along = 6.0 + n as f32 * 12.0;
                let (at, way) = lane.point(along);
                let off = at.distance(p);
                if off < near || off > far {
                    continue;
                }
                let spot = Spot { lane: i, along, at, way, off };
                let cost = cost(spot);
                if best.as_ref().is_none_or(|(c, _)| cost < *c) && !seen(at) {
                    best = Some((cost, spot));
                }
            }
        }
        best.map(|(_, s)| s)
    }
}

/// Every bus stop has the same roof, 1.91 m by 4.44 m.
pub fn bus_stops(city: &City) -> Vec<Vec2> {
    let is = |a: f32, b: f32| (a - b).abs() < 0.02;
    let boxes = city.tiles.iter().flat_map(|t| &t.boxes);
    let roofs = boxes.filter(|b| is(b.size[0], 1.91) && is(b.size[1], 0.08) && is(b.size[2], 4.44) && b.centre[1] < 4.0);
    roofs.map(|b| Vec2::new(b.centre[0], b.centre[2])).collect()
}

/// A car that is there already.
#[derive(Clone, Copy, Debug)]
pub struct Standing {
    pub at: Vec2,
    /// Where its nose points.
    pub way: Vec2,
    /// Half its width and half its length.
    pub half: Vec2,
    /// One of the city's parked cars, which nobody has touched.
    pub parked: bool,
}
impl Standing {
    /// Whether it reaches into a place at the kerb, `long` metres before and behind its middle. What drives by in the lane does not.
    fn reaches(&self, place: Vec2, way: Vec2, long: f32) -> bool {
        let (off, along) = (self.at - place, self.way.dot(way).abs().min(1.0));
        let across = (1.0 - along * along).sqrt();
        off.dot(way).abs() < long + self.half.y * along + self.half.x * across
            && off.perp_dot(way).abs() < 1.3 + self.half.x * along + self.half.y * across
    }
}

/// Whether a car stands free at a place.
pub fn fits(solids: &World, p: Vec2, yaw: f32) -> Result<(), String> {
    match solids.rect_contact(p, forward(yaw), Vec2::new(0.95, 2.3), 0.4, 1.6) {
        Some(c) if c.depth > 0.2 => Err(format!("something solid stands there ({:.1} m deep)", c.depth)),
        _ => Ok(()),
    }
}

/// The ground at a place where something round of this radius can stand, coming from a floor at `floor`. A shut door that opens for
/// whoever comes does not stand in the way.
fn free_step(solids: &World, p: Vec2, floor: f32, radius: f32) -> Option<f32> {
    let ground = solids.ground(p, floor + 0.4, 0.0);
    (ground > -0.5 && solids.slide_past(p, radius, ground + 0.35, ground + 1.8, |b| b.gives).0.distance(p) < 0.02).then_some(ground)
}

/// The shortest way on foot round walls and through doors, from a place with its floor at `floor`. `None` when it would be longer
/// than `most` metres. From the first turn to `to` itself.
pub fn way_round(solids: &World, from: Vec2, floor: f32, to: Vec2, most: f32) -> Option<Vec<Vec2>> {
    way_round_in(solids, from, floor, to, most, 4000)
}

/// `way_round` with the number of cells it may search: each is half a metre square, so 4000 cells reach about 30 m round, which is
/// not far enough to walk round a walled yard. The tests search farther.
pub fn way_round_in(solids: &World, from: Vec2, floor: f32, to: Vec2, most: f32, cells: usize) -> Option<Vec<Vec2>> {
    const STEP: f32 = 0.5;
    const RADIUS: f32 = 0.3;
    let at = |(x, z): (i32, i32)| from + Vec2::new(x as f32, z as f32) * STEP;
    let mut came = HashMap::from([((0, 0), ((0, 0), 0.0f32, floor))]);
    let mut done = HashSet::new();
    let mut open = BinaryHeap::from([(Reverse(order(from.distance(to))), (0, 0))]);
    while let Some((_, cell)) = open.pop() {
        if !done.insert(cell) {
            continue;
        }
        if done.len() > cells {
            return None;
        }
        let (_, gone, floor) = came[&cell];
        if at(cell).distance(to) < 0.75 {
            if cell == (0, 0) {
                return Some(vec![to]);
            }
            let (mut line, mut cell) = (vec![to], cell);
            while cell != (0, 0) {
                cell = came[&cell].0;
                line.push(at(cell));
            }
            line.reverse();
            return Some(straighten(solids, line, came[&(0, 0)].2));
        }
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
            let next = (cell.0 + dx, cell.1 + dz);
            let gone = gone + STEP * Vec2::new(dx as f32, dz as f32).length();
            let rest = at(next).distance(to);
            if done.contains(&next) || gone + rest > most || came.get(&next).is_some_and(|c| c.1 <= gone) {
                continue;
            }
            if let Some(ground) = free_step(solids, at(next), floor, RADIUS) {
                came.insert(next, (cell, gone, ground));
                open.push((Reverse(order(gone + rest)), next));
            }
        }
    }
    None
}

/// Leaves out the points of a way that one can pass straight by.
fn straighten(solids: &World, line: Vec<Vec2>, mut floor: f32) -> Vec<Vec2> {
    let free = |a: Vec2, b: Vec2, floor: f32| {
        let steps = (a.distance(b) / 0.25).ceil().max(1.0);
        (1..=steps as i32).try_fold(floor, |floor, n| free_step(solids, a.lerp(b, n as f32 / steps), floor, 0.3))
    };
    let mut short = Vec::new();
    let mut n = 0;
    while n + 1 < line.len() {
        let next = (n + 2..line.len()).map_while(|m| free(line[n], line[m], floor).map(|f| (m, f))).last();
        (n, floor) = next.unwrap_or_else(|| (n + 1, free(line[n], line[n + 1], floor).unwrap_or(floor)));
        short.push(line[n]);
    }
    short
}

/// Distances as whole centimetres, which can be ordered.
fn order(metres: f32) -> u64 {
    (metres * 100.0) as u64
}

pub fn length(line: &[Vec2]) -> f32 {
    line.windows(2).map(|p| p[0].distance(p[1])).sum()
}

/// The two towns that side work is done in: Port Wren on the west shore, and Larkhaven across the bay. Their roads are one map.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Settlement {
    PortWren,
    Larkhaven,
}
impl Settlement {
    pub const ALL: [Settlement; 2] = [Settlement::PortWren, Settlement::Larkhaven];
    pub fn index(self) -> usize {
        self as usize
    }
}

/// The town where side work begins at `p`: Larkhaven on its land, Port Wren everywhere else. Work that begins in one town stays in it,
/// and every job asks this one function, so that the rule is in one place.
pub fn settlement_at(p: Vec2) -> Settlement {
    if oc_city::outland::larkhaven(p).is_some() { Settlement::Larkhaven } else { Settlement::PortWren }
}

fn inside(ring: &[Vec2], p: Vec2) -> bool {
    let mut odd = false;
    for i in 0..ring.len() {
        let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            odd = !odd;
        }
    }
    odd
}

/// A cross of four 100 m streets with pavements, for tests that need ways but no city.
#[cfg(test)]
pub fn small() -> Map {
    let mut lanes = Vec::new();
    let arms = [("n", Vec2::Y), ("e", Vec2::X), ("s", -Vec2::Y), ("w", -Vec2::X)];
    let row = |id: String, kind: &str, from: String, to: String, line: &[Vec2]| {
        let path: Vec<_> = line.iter().map(|p| [p.x, p.y]).collect();
        serde_json::json!({ "id": id, "kind": kind, "from": from, "to": to, "path": path, "speedLimit": 11.2,
            "class": "downtown", "street": "small", "uTurn": false })
    };
    for (a, way) in arms {
        let side = left(way) * -1.675;
        lanes.push(row(format!("{a}:out"), "lane", format!("{a}o0"), format!("{a}o1"), &[way * 8.0 + side, way * 108.0 + side]));
        lanes.push(row(format!("{a}:in"), "lane", format!("{a}i0"), format!("{a}i1"), &[way * 108.0 - side, way * 8.0 - side]));
        lanes.push(row(
            format!("{a}:end"),
            "connector",
            format!("{a}o1"),
            format!("{a}i0"),
            &[way * 108.0 + side, way * 112.0, way * 108.0 - side],
        ));
        for (b, other) in arms.iter().filter(|(b, _)| *b != a) {
            let to = *other * 8.0 + left(*other) * -1.675;
            lanes.push(row(format!("{a}>{b}"), "connector", format!("{a}i1"), format!("{b}o0"), &[way * 8.0 - side, to]));
        }
    }
    let corner = |id: &str, x: f32, z: f32| serde_json::json!({ "id": id, "x": x, "z": z });
    let edge = |a: &str, b: &str| serde_json::json!({ "a": a, "b": b });
    let graph = serde_json::json!({ "lanes": lanes, "walk": {
        "nodes": [corner("a", 7.0, 7.0), corner("b", 7.0, 107.0), corner("c", 107.0, 7.0), corner("d", -7.0, 7.0), corner("e", -7.0, 107.0)],
        "edges": [edge("a", "b"), edge("a", "c"), edge("a", "d"), edge("d", "e")] } });
    let anchors = serde_json::json!({ "anchors": [
        { "name": "hospital-1", "kind": "walk", "position": [7.0, 0.16, 90.0], "yaw": 0.0 }] });
    let layout =
        serde_json::json!({ "districts": [{ "id": "downtown", "polygon": [[-120, -120], [120, -120], [120, 120], [-120, 120]] }] });
    Map::parse(&anchors.to_string(), &graph.to_string(), &layout.to_string()).expect("small map")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roads_follow_lanes_and_come_back_round() {
        let map = small();
        let spot = |id: &str, along: f32| {
            let lane = map.lane(id).unwrap();
            let (at, way) = map.lanes[lane].point(along);
            Spot { lane, along, at, way, off: 0.0 }
        };
        let straight = map.road(spot("n:in", 20.0), spot("n:in", 60.0)).unwrap();
        assert!((length(&straight) - 40.0).abs() < 0.1);
        let across = map.road(spot("n:in", 20.0), spot("e:out", 50.0)).unwrap();
        assert!((length(&across) - 143.0).abs() < 8.0, "{}", length(&across));
        // To the very end of a lane, where a place in the middle of a crossing lies.
        for (id, metres) in [("n:in", 80.0), ("e:out", 193.0)] {
            let end = spot(id, map.lanes[map.lane(id).unwrap()].length);
            let whole = map.road(spot("n:in", 20.0), end).unwrap();
            assert!((length(&whole) - metres).abs() < 8.0 && whole.last().unwrap().distance(end.at) < 0.1, "{id}: {}", length(&whole));
        }
        // Behind us on our own lane: round by the ends of two streets.
        let back = map.road(spot("n:in", 60.0), spot("n:in", 20.0)).unwrap();
        assert!(length(&back) > 200.0 && back.last().unwrap().distance(spot("n:in", 20.0).at) < 0.1);
        assert!(back.windows(2).all(|p| p[0].distance(p[1]) < 101.0));
        // Whoever only wants to be gone goes straight over the crossing.
        let gone = map.onward(spot("n:in", 60.0), 130.0);
        assert!(length(&gone) >= 130.0 && gone.windows(2).all(|p| p[0].distance(p[1]) < 101.0));
        assert!(gone.iter().any(|p| p.y < -100.0) && gone.iter().all(|p| p.x.abs() < 5.0), "{gone:?}");
        let foot = map.walk(Vec2::new(-7.0, 90.0), Vec2::new(100.0, 8.0)).unwrap();
        assert_eq!(foot.last(), Some(&Vec2::new(100.0, 8.0)));
        assert!(foot.contains(&Vec2::new(7.0, 7.0)));
    }

    #[test]
    fn work_belongs_to_the_town_where_it_begins() {
        // The hospital and the harbour of Larkhaven, the middle of Port Wren, and the water in the bay between.
        assert_eq!(settlement_at(Vec2::new(2151.7, -171.3)), Settlement::Larkhaven);
        assert_eq!(settlement_at(Vec2::new(2463.1, 62.6)), Settlement::Larkhaven);
        assert_eq!(settlement_at(Vec2::new(0.0, 0.0)), Settlement::PortWren);
        assert_eq!(settlement_at(Vec2::new(1800.0, 0.0)), Settlement::PortWren);
    }

    #[test]
    fn the_nearest_lane_heeds_the_heading() {
        let map = small();
        let north = map.nearest_lane(Vec2::new(0.1, 50.0), Some(0.0)).unwrap();
        let south = map.nearest_lane(Vec2::new(0.1, 50.0), Some(std::f32::consts::PI)).unwrap();
        assert!(north.way.y > 0.9 && north.at.x < 0.0, "traffic drives on the right");
        assert!(south.way.y < -0.9 && south.at.x > 0.0);
        assert!((turn(3.0, -3.0) - 0.283).abs() < 0.01);
    }
}
