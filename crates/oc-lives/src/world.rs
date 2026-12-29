//! The places of both towns, the door of each on a pavement, and the walking distances between the pavement nodes.
//!
//! Read from the city export on disk: `assets/city` (Port Wren: sites with lots in the tiles, shop and bus stop doors in
//! `anchors.json`) and `towns/larkhaven` (its named lots in `lots.json`). Larkhaven's houses have no position in the export, so
//! they are not places yet; see `docs/LIVES.md`.

use glam::Vec2;
use serde::Deserialize;
use std::{
    cmp::Reverse,
    collections::{BTreeMap, BinaryHeap, HashMap},
    fs,
    path::Path,
};

/// Metres a second: an ordinary walk.
pub const WALK: f32 = 1.3;
/// Pavement nodes are a few hundred to a thousand and fit a `u16` next-hop table.
const MAX_NODES: usize = u16::MAX as usize;
/// A walk's link id when it has none (Larkhaven: its walks are not the game's streets).
pub const NO_LINK: u32 = u32::MAX;
/// A raw walk: from node, to node, its points, and the game's link id.
type Raw = (usize, usize, Vec<Vec2>, u32);
/// How far a door may stand from the nearest pavement node: a shop on a plaza is walked to straight across the open ground, 40 m at most.
pub const DOOR_NEAR: f32 = 40.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Home,
    Work,
    Shop,
    Cafe,
    Park,
    Stop,
}

impl Kind {
    /// Somebody goes in through the door and is inside, out of sight.
    pub fn indoors(self) -> bool {
        matches!(self, Kind::Home | Kind::Work | Kind::Shop | Kind::Cafe)
    }
}

#[derive(Clone, Debug)]
pub struct Place {
    pub id: u32,
    pub name: String,
    pub town: usize,
    pub kind: Kind,
    pub archetype: String,
    /// Where the way in is: on a pavement, or where one stands outdoors.
    pub door: Vec2,
    /// The pavement node nearest the door.
    pub node: usize,
    /// Homes only: how many dwelling units the building has.
    pub units: usize,
    /// Open at night, so a night shift can be worked there.
    pub night: bool,
}

struct Edge {
    to: usize,
    len: f32,
    /// From this node to `to`.
    points: Vec<Vec2>,
}

/// One town's pavement network, with all-pairs walking distances and next steps.
pub struct Town {
    pub name: &'static str,
    /// Its share of the city seed.
    pub seed: u32,
    nodes: Vec<Vec2>,
    edges: Vec<Vec<Edge>>,
    /// The game's link id for each directed walk that has one.
    links: HashMap<(usize, usize), u32>,
    /// `dist[u * n + v]`: metres along the pavement from node `u` to node `v`, or infinity.
    dist: Vec<f32>,
    /// `next[u * n + v]`: the node after `u` on the way to `v`.
    next: Vec<u16>,
}

impl Town {
    /// The game's link ids along the pavement from node `from` to node `to`, if every step has one.
    pub fn links(&self, from: usize, to: usize) -> Option<Vec<u32>> {
        let n = self.nodes.len();
        let (mut u, mut out) = (from, Vec::new());
        while u != to {
            let v = *self.next.get(u * n + to)? as usize;
            if v == u16::MAX as usize {
                return None;
            }
            out.push(*self.links.get(&(u, v))?);
            u = v;
        }
        Some(out)
    }

    fn build(name: &'static str, seed: u32, nodes: Vec<Vec2>, raw: Vec<Raw>) -> Result<Town, String> {
        let n = nodes.len();
        if n > MAX_NODES {
            return Err(format!("{name}: {n} pavement nodes, more than a u16 can name"));
        }
        let mut edges: Vec<Vec<Edge>> = (0..n).map(|_| Vec::new()).collect();
        let mut links = HashMap::new();
        for (a, b, points, link) in raw {
            if a == b {
                continue;
            }
            if link != NO_LINK {
                links.entry((a, b)).or_insert(link);
            }
            let mut points = if points.len() >= 2 { points } else { vec![nodes[a], nodes[b]] };
            let len: f32 = points.windows(2).map(|w| w[0].distance(w[1])).sum();
            // Walk from `a` to `b`, and back the other way.
            let back: Vec<Vec2> = points.iter().rev().copied().collect();
            for (from, to, pts) in [(a, b, std::mem::take(&mut points)), (b, a, back)] {
                match edges[from].iter_mut().find(|e| e.to == to) {
                    Some(e) if e.len <= len => {}
                    Some(e) => {
                        e.len = len;
                        e.points = pts;
                    }
                    None => edges[from].push(Edge { to, len, points: pts }),
                }
            }
        }
        let mut dist = vec![f32::INFINITY; n * n];
        let mut next = vec![u16::MAX; n * n];
        for root in 0..n {
            // Shortest paths towards `root`, in whole millimetres so that ties break the same on every machine.
            let mut best = vec![u64::MAX; n];
            let mut step = vec![usize::MAX; n];
            let mut heap = BinaryHeap::new();
            best[root] = 0;
            heap.push(Reverse((0u64, root)));
            while let Some(Reverse((cost, u))) = heap.pop() {
                if cost > best[u] {
                    continue;
                }
                for e in &edges[u] {
                    let c = cost + (e.len * 1000.0).round() as u64;
                    if c < best[e.to] {
                        best[e.to] = c;
                        step[e.to] = u;
                        heap.push(Reverse((c, e.to)));
                    }
                }
            }
            for u in 0..n {
                if best[u] != u64::MAX {
                    dist[u * n + root] = best[u] as f32 / 1000.0;
                }
                if u != root && step[u] != usize::MAX {
                    next[u * n + root] = step[u] as u16;
                }
            }
        }
        Ok(Town { name, seed, nodes, edges, links, dist, next })
    }

    pub fn node_at(&self, i: usize) -> Vec2 {
        self.nodes[i]
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    /// Whether two pavement nodes can be walked between.
    pub fn connected(&self, a: usize, b: usize) -> bool {
        self.dist[a * self.nodes.len() + b].is_finite()
    }

    /// The route from one node to another as points on the pavement, including both ends.
    pub fn pavement(&self, from: usize, to: usize) -> Vec<Vec2> {
        let n = self.nodes.len();
        let mut out = vec![self.nodes[from]];
        let mut u = from;
        let mut guard = 0;
        while u != to && guard < n {
            let v = self.next[u * n + to] as usize;
            if v >= n {
                break;
            }
            // The cheapest of the walks from u to v; the table was built from exactly these.
            if let Some(e) = self.edges[u].iter().filter(|e| e.to == v).min_by(|a, b| a.len.total_cmp(&b.len)) {
                out.extend(e.points.iter().skip(1).copied());
            }
            u = v;
            guard += 1;
        }
        out
    }

    /// Metres along the pavement between two nodes, or infinity.
    pub fn metres(&self, a: usize, b: usize) -> f32 {
        self.dist[a * self.nodes.len() + b]
    }
}

/// Places near one place, nearest first. Built once; the lists are short.
#[derive(Clone, Debug, Default)]
pub struct Lists {
    pub work: Vec<u32>,
    pub night: Vec<u32>,
    pub shops: Vec<u32>,
    pub cafes: Vec<u32>,
    pub outdoors: Vec<u32>,
    pub homes: Vec<u32>,
}

const NEAR: usize = 8;

/// Both towns, their places and the homes' dwelling units.
pub struct Lives {
    pub seed: u32,
    pub towns: Vec<Town>,
    pub places: Vec<Place>,
    /// One entry per dwelling unit: the home it is in. Households are dealt out over these in turn.
    pub units: Vec<u32>,
    /// Per place: the index in `units` of its first unit.
    pub unit_start: Vec<u32>,
    pub lists: Vec<Lists>,
    /// Places that were read but not on a walkable pavement, and so left out. Their names, for the report.
    pub dropped: Vec<String>,
}

/// Households of up to four are dealt out over the dwelling units, two to a unit.
pub const PER_UNIT: u32 = 2;

impl Lives {
    /// Reads Port Wren from `port_wren` (the export folder) and Larkhaven from `larkhaven` (its `towns` folder).
    pub fn load(port_wren: &Path, larkhaven: &Path) -> Result<Lives, String> {
        let mut towns = Vec::new();
        let mut places = Vec::new();
        let mut dropped = Vec::new();
        let pw = read_port_wren(port_wren)?;
        let lh = read_larkhaven(larkhaven)?;
        for (index, (town, raw)) in [pw, lh].into_iter().enumerate() {
            let town = Town::build(town.0, town.1, town.2, town.3)?;
            let reach = largest_component(&town);
            let mut kept = Vec::new();
            for mut p in raw {
                p.town = index;
                let gap = p.door.distance(town.nodes[p.node]);
                if !reach[p.node] || gap > DOOR_NEAR {
                    let why =
                        if reach[p.node] { format!("door {gap:.1} m off its pavement") } else { "not on the walkable network".to_string() };
                    dropped.push(format!("{} ({}, {}) {} [{}]", p.name, p.door.x.round(), p.door.y.round(), p.archetype, why));
                    continue;
                }
                kept.push(p);
            }
            places.extend(kept);
            towns.push(town);
        }
        for (i, p) in places.iter_mut().enumerate() {
            p.id = i as u32;
        }
        let mut units = Vec::new();
        let mut unit_start = vec![0u32; places.len()];
        for p in places.iter().filter(|p| p.kind == Kind::Home) {
            unit_start[p.id as usize] = units.len() as u32;
            units.extend(std::iter::repeat_n(p.id, p.units.max(1)));
        }
        let seed = towns.iter().fold(0u32, |s, t| s ^ t.seed.rotate_left(13));
        let mut lives = Lives { seed, towns, places, units, unit_start, lists: Vec::new(), dropped };
        lives.lists = (0..lives.places.len()).map(|i| lives.lists_for(i)).collect();
        Ok(lives)
    }

    /// Places of the same town, nearest first by their doors (then by id, so ties are settled the same way everywhere).
    fn lists_for(&self, i: usize) -> Lists {
        let me = &self.places[i];
        let mut others: Vec<(u32, u32)> = self
            .places
            .iter()
            .filter(|p| p.town == me.town && p.id as usize != i)
            .map(|p| ((p.door.distance(me.door) * 1000.0) as u32, p.id))
            .collect();
        others.sort();
        let pick = |want: &dyn Fn(&Place) -> bool| -> Vec<u32> {
            others.iter().map(|o| o.1).filter(|&id| want(&self.places[id as usize])).take(NEAR).collect()
        };
        Lists {
            work: pick(&|p| matches!(p.kind, Kind::Work | Kind::Shop)),
            night: pick(&|p| matches!(p.kind, Kind::Work | Kind::Shop) && p.night),
            shops: pick(&|p| p.kind == Kind::Shop),
            cafes: pick(&|p| p.kind == Kind::Cafe),
            outdoors: pick(&|p| matches!(p.kind, Kind::Park | Kind::Stop)),
            homes: pick(&|p| p.kind == Kind::Home),
        }
    }

    pub fn town(&self, place: u32) -> &Town {
        &self.towns[self.places[place as usize].town]
    }

    pub fn place(&self, id: u32) -> &Place {
        &self.places[id as usize]
    }

    /// The metres walked from one place's door to another's, along the pavement.
    pub fn metres(&self, from: u32, to: u32) -> f32 {
        if from == to {
            return 0.0;
        }
        let (a, b) = (self.place(from), self.place(to));
        let town = self.town(from);
        let along = if a.node == b.node { 0.0 } else { town.metres(a.node, b.node) };
        a.door.distance(town.nodes[a.node]) + along + town.nodes[b.node].distance(b.door)
    }

    /// The walk from one place's door to another's, as points: the way in, the pavement, the way in.
    pub fn route(&self, from: u32, to: u32) -> Vec<Vec2> {
        let (a, b) = (self.place(from), self.place(to));
        let town = self.town(from);
        let mut out = vec![a.door];
        if a.node == b.node {
            out.push(town.nodes[a.node]);
        } else {
            out.extend(town.pavement(a.node, b.node));
        }
        out.push(b.door);
        out
    }

    /// Hours it takes to walk from one place to another.
    pub fn walk_hours(&self, from: u32, to: u32) -> f32 {
        self.metres(from, to) / (WALK * 3600.0)
    }

    /// Places of a kind, by id.
    pub fn of_kind(&self, kind: Kind) -> impl Iterator<Item = &Place> {
        self.places.iter().filter(move |p| p.kind == kind)
    }

    /// Households: two dwelling units a home, so the resident numbers below `4 * households()` are the ones there are.
    pub fn households(&self) -> u32 {
        self.units.len() as u32 * PER_UNIT
    }
}

/// Which pavement nodes can be walked to from the largest piece of the network.
fn largest_component(town: &Town) -> Vec<bool> {
    let n = town.nodes.len();
    let mut label = vec![usize::MAX; n];
    let mut best = (0usize, usize::MAX);
    for start in 0..n {
        if label[start] != usize::MAX {
            continue;
        }
        let mut stack = vec![start];
        label[start] = start;
        let mut size = 0;
        while let Some(u) = stack.pop() {
            size += 1;
            for e in &town.edges[u] {
                if label[e.to] == usize::MAX {
                    label[e.to] = start;
                    stack.push(e.to);
                }
            }
        }
        if size > best.0 {
            best = (size, start);
        }
    }
    label.iter().map(|&l| l == best.1).collect()
}

/// What a town reads from disk, before its places are known: name, seed, nodes, raw walks and places.
type Read = ((&'static str, u32, Vec<Vec2>, Vec<Raw>), Vec<Place>);

#[derive(Deserialize)]
struct Graph {
    walk: Walk,
}
#[derive(Deserialize)]
struct Walk {
    nodes: Vec<Node>,
    edges: Vec<Edge2>,
}
#[derive(Deserialize)]
struct Node {
    id: String,
    x: f32,
    z: f32,
}
#[derive(Deserialize)]
struct Edge2 {
    a: String,
    b: String,
    #[serde(default)]
    points: Vec<[f32; 2]>,
}
#[derive(Deserialize)]
struct Layout {
    seed: u32,
}

fn json<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T, String> {
    let text = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_slice(&text).map_err(|e| format!("{}: {e}", path.display()))
}

fn walk_graph(folder: &Path) -> Result<(Vec<Vec2>, Vec<Raw>), String> {
    let graph: Graph = json(&folder.join("graph.json"))?;
    let index: BTreeMap<&str, usize> = graph.walk.nodes.iter().enumerate().map(|(i, n)| (n.id.as_str(), i)).collect();
    let nodes: Vec<Vec2> = graph.walk.nodes.iter().map(|n| Vec2::new(n.x, n.z)).collect();
    let mut edges = Vec::new();
    for e in &graph.walk.edges {
        let (Some(&a), Some(&b)) = (index.get(e.a.as_str()), index.get(e.b.as_str())) else {
            return Err(format!("{}: walk edge {}/{} has no such node", folder.display(), e.a, e.b));
        };
        edges.push((a, b, e.points.iter().map(|p| Vec2::from(*p)).collect(), NO_LINK));
    }
    Ok((nodes, edges))
}

/// The way in: the pavement node nearest the lot that stands just outside its walls (within 12 m of them), with its index and the
/// distance from the centre. Yards are in the footprint, so the sides of the footprint are not the pavement.
fn door_of(centre: Vec2, yaw: f32, width: f32, depth: f32, nodes: &[Vec2]) -> (Vec2, usize, f32) {
    let forward = Vec2::new(yaw.sin(), yaw.cos());
    let right = Vec2::new(yaw.cos(), -yaw.sin());
    let (hw, hd) = (width / 2.0, depth / 2.0);
    // Outside the footprint, and within 12 m of it.
    let outside = |p: Vec2| {
        let d = p - centre;
        let (x, z) = (d.dot(right).abs(), d.dot(forward).abs());
        x <= hw + 12.0 && z <= hd + 12.0 && (x > hw || z > hd)
    };
    let mut best: Option<(usize, f32)> = None;
    for (i, n) in nodes.iter().enumerate() {
        if !outside(*n) {
            continue;
        }
        let d = n.distance(centre);
        if best.is_none_or(|(_, b)| d < b) {
            best = Some((i, d));
        }
    }
    match best {
        Some((i, d)) => (nodes[i], i, d),
        None => {
            let (node, gap) = nearest(nodes, centre);
            (nodes[node], node, gap)
        }
    }
}

fn nearest(nodes: &[Vec2], p: Vec2) -> (usize, f32) {
    let mut best = (0usize, f32::INFINITY);
    for (i, n) in nodes.iter().enumerate() {
        let d = n.distance(p);
        if d < best.1 {
            best = (i, d);
        }
    }
    best
}

fn place(name: String, kind: Kind, archetype: &str, door: Vec2, nodes: &[Vec2], units: usize, night: bool) -> Place {
    let (node, _) = nearest(nodes, door);
    Place { id: 0, name, town: 0, kind, archetype: archetype.to_string(), door, node, units, night }
}

#[derive(Deserialize)]
struct TileFile {
    #[serde(default)]
    sites: Vec<Site>,
}
#[derive(Deserialize)]
struct Site {
    archetype: String,
    name: Option<String>,
    lot: Option<Lot>,
    footprint: Option<Footprint>,
}
#[derive(Deserialize)]
struct Lot {
    x: f32,
    z: f32,
    yaw: f32,
}
#[derive(Deserialize)]
struct Footprint {
    width: f32,
    depth: f32,
}

#[derive(Deserialize)]
struct Anchor {
    name: String,
    kind: String,
    position: [f32; 3],
}
#[derive(Deserialize)]
struct Anchors {
    anchors: Vec<Anchor>,
}

/// The kind of a building by its archetype: homes, work, shops, or nothing we model.
fn building(archetype: &str) -> Option<(Kind, usize, bool)> {
    Some(match archetype {
        "house-real" => (Kind::Home, 1, false),
        "apartment-real" => (Kind::Home, 6, false),
        "tower-real" | "garage-warehouse" | "lockup-row-real" | "parking-garage-real" => (Kind::Work, 0, false),
        "motel-real" => (Kind::Work, 0, true),
        "supermarket-real" | "strip-centre-real" => (Kind::Shop, 0, false),
        "gas-station-real" => (Kind::Shop, 0, true),
        _ => return None,
    })
}

fn read_port_wren(folder: &Path) -> Result<Read, String> {
    let layout: Layout = json(&folder.join("layout.json"))?;
    // The pavement the crowd walks: the walk graph with the walks of the plazas, forecourts and parks tied in, from oc-people's streets.
    let city = oc_city::export::City::read(folder)?;
    let solids = oc_city::collide::World::from_city(&city);
    let streets = oc_people::streets::Streets::read(folder, &city, &solids)?;
    let nodes: Vec<Vec2> = streets.nodes.clone();
    let edges: Vec<Raw> =
        streets.links.iter().enumerate().map(|(i, l)| (l.from as usize, l.to as usize, vec![l.a, l.b], i as u32)).collect();
    let mut places = Vec::new();
    let mut tiles: Vec<_> = fs::read_dir(folder.join("tiles"))
        .map_err(|e| format!("{}: {e}", folder.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    tiles.sort();
    for path in tiles {
        let tile: TileFile = json(&path)?;
        for s in tile.sites {
            let (Some(lot), Some(fp), Some((kind, units, night))) = (s.lot, s.footprint, building(&s.archetype)) else {
                continue;
            };
            let (door, _, _) = door_of(Vec2::new(lot.x, lot.z), lot.yaw, fp.width, fp.depth, &nodes);
            let name = s.name.unwrap_or_else(|| s.archetype.clone());
            places.push(place(name, kind, &s.archetype, door, &nodes, units, night));
        }
    }
    let anchors: Anchors = json(&folder.join("anchors.json"))?;
    for a in anchors.anchors {
        let at = Vec2::new(a.position[0], a.position[2]);
        let (kind, label, night) = if let Some(inner) = a.name.strip_prefix("shop-").and_then(|s| s.strip_suffix("-door")) {
            let label = inner.trim_end_matches(|c: char| c.is_ascii_digit() || c == '-');
            let kind = if matches!(label, "diner" | "burger" | "pizza") { Kind::Cafe } else { Kind::Shop };
            (kind, title(label), matches!(label, "gas" | "liquor" | "pharmacy"))
        } else if a.name == "hospital-1" {
            (Kind::Work, "Hospital".to_string(), true)
        } else if a.name.starts_with("bus-stop-") {
            (Kind::Stop, "Bus stop".to_string(), false)
        } else if a.kind == "shore" || matches!(a.name.as_str(), "plaza-centre" | "plaza-market") {
            (Kind::Park, title(&a.name), false)
        } else {
            continue;
        };
        places.push(place(label, kind, &a.name, at, &nodes, 0, night));
    }
    Ok((("Port Wren", layout.seed, nodes, edges), places))
}

#[derive(Deserialize)]
struct LhLot {
    archetype: String,
    name: String,
    x: f32,
    z: f32,
    yaw: f32,
}

fn read_larkhaven(folder: &Path) -> Result<Read, String> {
    let layout: Layout = json(&folder.join("layout.json"))?;
    let (nodes, edges) = walk_graph(folder)?;
    let lots: Vec<LhLot> = json(&folder.join("lots.json"))?;
    let mut places = Vec::new();
    for lot in lots {
        // Larkhaven's lots carry no size in the export: a standard lot of 12 m.
        let (door, _, _) = door_of(Vec2::new(lot.x, lot.z), lot.yaw, 12.0, 12.0, &nodes);
        let (kind, units, night) = match lot.archetype.as_str() {
            "apartment-real" => (Kind::Home, 6, false),
            "storefront-row" => (Kind::Shop, 0, false),
            other => match building(other) {
                Some(found) => found,
                None => continue,
            },
        };
        places.push(place(lot.name.clone(), kind, &lot.archetype, door, &nodes, units, night));
    }
    Ok((("Larkhaven", layout.seed, nodes, edges), places))
}

fn title(label: &str) -> String {
    let mut s = label.replace('-', " ");
    if let Some(first) = s.get_mut(0..1) {
        first.make_ascii_uppercase();
    }
    s
}
