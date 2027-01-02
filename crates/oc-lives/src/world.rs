//! The places of both towns, the door of each on a pavement, and the walking distances between the pavement nodes.
//!
//! Read from the city export on disk: `assets/city` (Port Wren: sites with lots in the tiles, shop and bus stop doors in
//! `anchors.json`) and `towns/larkhaven` (its named lots in `lots.json`). Larkhaven's houses have no position in the export, so
//! they are not places yet; see `docs/LIVES.md`.

use glam::Vec2;
use oc_city::collide::World as Solids;
use oc_interiors::doors::Style;
use oc_people::streets::{Streets, in_solid};
use serde::Deserialize;
use std::{
    cmp::Reverse,
    collections::{BinaryHeap, HashMap},
    fs,
    path::Path,
};

/// Metres a second: an ordinary walk.
pub const WALK: f32 = 1.3;
/// Pavement nodes are a few hundred to a thousand and fit a `u16` next-hop table.
const MAX_NODES: usize = u16::MAX as usize;
/// A raw walk: from node, to node, its points, and the game's link id.
type Raw = (usize, usize, Vec<Vec2>, u32);
/// How far a door may stand from the nearest pavement node: a shop on a plaza is walked to straight across the open ground, 40 m at most.
pub const DOOR_NEAR: f32 = 40.0;
/// How far a home's way from its door to the pavement may be: a straight or one-cornered walk over its yard, 40 m at most.
pub const WAY_MAX: f32 = 40.0;
/// The game's interior door, as `oc_interiors` has it.
type Drawn = oc_interiors::doors::Door;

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
    /// The lot the place stands on, where the export gives one.
    pub footprint: Option<Plot>,
    /// For a house drawn from the export's boxes: the facade group of those boxes.
    pub facade: Option<i32>,
    /// The way from the pavement node to the door, where it turns: the corner in between, if any. Empty for a straight way.
    pub yard: Vec<Vec2>,
    /// Whether the game draws a door on this house (its interior door), which the way starts from; else the wall's own door.
    pub drawn: bool,
    /// Homes only: the street door they go through, an index into [`Lives::doors`].
    pub street: Option<u32>,
}

/// A lot's footprint: its centre, the way it faces, and its size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plot {
    pub centre: Vec2,
    pub yaw: f32,
    pub width: f32,
    pub depth: f32,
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
    /// The town's own index of each node of the streets it is cut from.
    index: HashMap<usize, usize>,
}

impl Town {
    /// The town's own index of a node of the streets, if the town has that node.
    pub fn local(&self, street_node: usize) -> Option<usize> {
        self.index.get(&street_node).copied()
    }

    /// Every pavement segment of the town: a node and the next one along the streets, by node index.
    pub fn segments(&self) -> Vec<(usize, usize)> {
        self.edges.iter().enumerate().flat_map(|(u, es)| es.iter().map(move |e| (u, e.to))).collect()
    }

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
            links.entry((a, b)).or_insert(link);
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
        Ok(Town { name, seed, nodes, edges, links, dist, next, index: HashMap::new() })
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
    /// Homes with a known entrance (the export's drawn door): by place, the point outside it and the point in it.
    pub known_doors: HashMap<u32, (Vec2, Vec2)>,
    /// One entry per dwelling unit: the home it is in. Households are dealt out over these in turn.
    pub units: Vec<u32>,
    /// Per place: the index in `units` of its first unit.
    pub unit_start: Vec<u32>,
    pub lists: Vec<Lists>,
    /// Places that were read but not on a walkable pavement, and so left out. Their names, for the report.
    pub dropped: Vec<String>,
    /// The street doors of the home buildings: see [`crate::entrances`].
    pub doors: Vec<crate::entrances::Entrance>,
    /// The known doors that are opaque (a house's wood door, not a flat's or a lobby's glass): (outside, inside), to knock at.
    pub knockable: Vec<(Vec2, Vec2)>,
    /// Whether the street doors are on (see [`street_doors_shown`]). Off, the game has the rule it had before them.
    pub street_shown: bool,
}

/// The street doors show in debug builds and with `OPENCITY_EARLY=1`: the same gate as the game's `early()` features. Until the
/// coordinator opens it, a release build has the game as it was before the street doors.
pub fn street_doors_shown() -> bool {
    cfg!(debug_assertions) || std::env::var("OPENCITY_EARLY").is_ok_and(|v| v == "1")
}

/// Households of up to four are dealt out over the dwelling units, two to a unit.
pub const PER_UNIT: u32 = 2;

impl Lives {
    /// Reads Port Wren from `port_wren` (the export folder) and Larkhaven's named lots from `larkhaven` (its `towns` folder).
    pub fn load(port_wren: &Path, larkhaven: &Path) -> Result<Lives, String> {
        let streets = streets_of(port_wren)?;
        Lives::load_with(port_wren, &streets, larkhaven)
    }

    /// As [`Lives::load`], with the game's streets already read: the game reads the city once and shares its streets.
    /// Both towns are cut from those streets, and every house is where the export draws it.
    pub fn load_with(port_wren: &Path, streets: &Streets, larkhaven: &Path) -> Result<Lives, String> {
        let city = oc_city::export::City::read(port_wren)?;
        let solids = Solids::from_city(&city);
        let (nodes, edges) = pavement(streets);
        let names = [
            ("Port Wren", json::<Layout>(&port_wren.join("layout.json"))?.seed),
            ("Larkhaven", json::<Layout>(&larkhaven.join("layout.json"))?.seed),
        ];
        let mut towns = Vec::new();
        for (t, (name, seed)) in names.into_iter().enumerate() {
            let (own, local) = cut_nodes(&nodes, t);
            let mut town = Town::build(name, seed, own, cut_edges(&edges, &local))?;
            town.index = local;
            towns.push(town);
        }
        // An export without a town's walk nodes (an old Port-Wren-only snapshot) cannot place its residents.
        if let Some(t) = towns.iter().position(|t| t.nodes.is_empty()) {
            return Err(format!(
                "{} has no pavement nodes in this city folder ({}); the towns need the full city, assets/city",
                names[t].0,
                port_wren.display()
            ));
        }
        let reach: Vec<Vec<bool>> = towns.iter().map(largest_component).collect();
        let mut places = Vec::new();
        let mut dropped = Vec::new();
        let cands = port_wren_sites(port_wren)?.into_iter().chain(houses(&city)).chain(larkhaven_lots(larkhaven)?);
        let drawn: Vec<Drawn> = oc_interiors::doors::doors(&oc_interiors::rooms());
        for c in cands {
            let at = match c.spot {
                Spot::Lot { centre, .. } => centre,
                Spot::Door(d) => d,
            };
            let t = oc_city::outland::larkhaven(at).is_some() as usize;
            let own = &towns[t].nodes;
            let mut footprint = None;
            let access = match c.spot {
                Spot::Door(d) => {
                    let (node, gap) = nearest(own, d);
                    if gap > DOOR_NEAR { None } else { Some(Access { door: d, node, yard: Vec::new(), drawn: false, gap }) }
                }
                Spot::Lot { centre, yaw, width, depth } => {
                    let plot = Plot { centre, yaw, width, depth };
                    footprint = Some(plot);
                    if c.facade.is_some() {
                        // A house: the drawn door on its footprint decides, else the shortest clear way from one of its walls.
                        let drawn_here = drawn
                            .iter()
                            .filter(|d| footprint_gap(d.middle, centre, yaw, width, depth) <= 2.0)
                            .min_by(|a, b| a.middle.distance(centre).total_cmp(&b.middle.distance(centre)));
                        match drawn_here {
                            Some(d) => {
                                let out = d.middle + Vec2::new(0.0, d.out);
                                way_from(&solids, out, own, &[]).map(|w| Access {
                                    door: out,
                                    node: w.node,
                                    yard: w.yard,
                                    drawn: true,
                                    gap: w.len,
                                })
                            }
                            None => wall_way(&solids, own, plot),
                        }
                    } else {
                        let (door, node, _) = door_of(centre, yaw, width, depth, own);
                        let gap = footprint_gap(door, centre, yaw, width, depth);
                        if gap <= DOOR_NEAR {
                            Some(Access { door, node, yard: Vec::new(), drawn: false, gap })
                        } else if c.archetype == "parking-garage-real" {
                            None
                        } else {
                            wall_way(&solids, own, plot)
                        }
                    }
                }
            };
            let Some(access) = access else {
                dropped.push(format!(
                    "{} ({}, {}) {} [{}]",
                    c.name,
                    at.x.round(),
                    at.y.round(),
                    c.archetype,
                    "no clear way to the pavement within 40 m"
                ));
                continue;
            };
            let limit = if c.facade.is_some() { WAY_MAX } else { DOOR_NEAR };
            let node = access.node;
            if !reach[t][node] || access.gap > limit {
                let why = if reach[t][node] {
                    format!("door {:.1} m off its pavement", access.gap)
                } else {
                    "not on the walkable network".to_string()
                };
                dropped.push(format!("{} ({}, {}) {} [{}]", c.name, access.door.x.round(), access.door.y.round(), c.archetype, why));
                continue;
            }
            places.push(Place {
                id: 0,
                name: c.name,
                town: t,
                kind: c.kind,
                archetype: c.archetype,
                door: access.door,
                node,
                units: c.units,
                night: c.night,
                footprint,
                facade: c.facade,
                yard: access.yard,
                drawn: access.drawn,
                street: None,
            });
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
        let front = crate::entrances::Frontage::new(&city);
        let mut doors = crate::entrances::city_doors(&solids, &front, &towns, &reach, &places);
        // A home with a drawn entrance uses that (its residents' way and opening). No street door is hung on it, nor on a flat or
        // tower with none drawn, nor on a Larkhaven home: it has no known entrance, so its residents use the door they had before the
        // street doors, and only while nobody sees it (see `visit::unseen_doors`).
        // The homes with a known entrance: the export's door, matched by the lot's centre. Their residents use it, and no street door.
        let known: Vec<&oc_city::export::Known> = city.tiles.iter().flat_map(|t| t.known.iter()).collect();
        let mut known_doors = HashMap::new();
        let mut knockable = Vec::new();
        for p in places.iter_mut().filter(|p| p.kind == Kind::Home) {
            let Some(plot) = p.footprint else { continue };
            if let Some(k) = known.iter().find(|k| Vec2::from(k.lot).distance(plot.centre) < 0.5) {
                // The entrance is on the drawn wall; the way out of it is one metre along the unit `out`, and in is the other way.
                let (at, out) = (Vec2::from(k.at), Vec2::from(k.out));
                known_doors.insert(p.id, (at + out, at - out));
                // Opaque doors are houses' wood doors; a flat's or a tower's door is glass, and nobody knocks on glass.
                let glass = p.archetype.contains("apartment") || p.archetype.contains("flat");
                if !glass && street_doors_shown() {
                    knockable.push((at + out, at - out));
                }
                if street_doors_shown() {
                    // Their way: from a pavement node along its segment to where the walk leaves it, then to the door.
                    if let Some((node, yard)) = way_to(&towns[p.town], &solids, at + out) {
                        p.node = node;
                        p.yard = yard;
                    }
                }
            }
        }
        for e in doors.iter_mut() {
            e.homes.retain(|&h| {
                let p = &places[h as usize];
                !p.drawn && e.style == Style::Wood && p.town == 0 && !known_doors.contains_key(&h)
            });
        }
        doors.retain(|e| !e.homes.is_empty());
        // Not ready for players: the street doors show in debug builds and with OPENCITY_EARLY=1 only (as the game's early() features).
        // Without them no home has a door in the street, so its residents are out of sight, as the homes with no door.
        let street_shown = street_doors_shown();
        if !street_shown {
            doors.clear();
        }
        // A home's door is its street door: its way and pavement node are the door's.
        for (i, e) in doors.iter().enumerate() {
            for &h in &e.homes {
                let p = &mut places[h as usize];
                p.door = e.outside();
                p.node = e.node;
                p.yard = e.yard.clone();
                p.drawn = false;
                p.street = Some(i as u32);
            }
        }
        let mut lives =
            Lives { seed, towns, places, known_doors, units, unit_start, lists: Vec::new(), dropped, doors, knockable, street_shown };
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

#[derive(Deserialize)]
struct Layout {
    seed: u32,
}

fn json<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T, String> {
    let text = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_slice(&text).map_err(|e| format!("{}: {e}", path.display()))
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

/// Whether a resident can walk straight from `a` to `b` on the ground without crossing a solid (as the game's own walks are checked).
pub(crate) fn walk_clear(solids: &Solids, a: Vec2, b: Vec2) -> bool {
    let way = b - a;
    let far = way.length();
    far < 0.5 || solids.sweep(glam::Vec3::new(a.x, 1.0, a.y), glam::Vec3::new(way.x, 0.0, way.y) / far, far, 0.02) > far - 0.3
}

/// The closest point of the segment from `a` to `b` to `p`.
fn closest_on(a: Vec2, b: Vec2, p: Vec2) -> Vec2 {
    let ab = b - a;
    let t = if ab.length_squared() > 0.0 { ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0) } else { 0.0 };
    a + ab * t
}

/// The way from the pavement to a door on the ground: the node to walk from, and the point on its pavement segment to walk to (where
/// the way leaves the pavement, if not the node itself). The last walk to the door crosses no solid.
fn way_to(town: &Town, solids: &Solids, door: Vec2) -> Option<(usize, Vec<Vec2>)> {
    let mut segs: Vec<(f32, usize, usize, Vec2)> = town
        .segments()
        .into_iter()
        .map(|(u, v)| {
            let q = closest_on(town.node_at(u), town.node_at(v), door);
            (q.distance(door), u, v, q)
        })
        .filter(|s| s.0 <= WAY_MAX)
        .collect();
    segs.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, u, v, q) in segs.into_iter().take(40) {
        if walk_clear(solids, q, door) {
            let node = if town.node_at(u).distance(q) <= town.node_at(v).distance(q) { u } else { v };
            let yard = if town.node_at(node).distance(q) < 0.5 { Vec::new() } else { vec![q] };
            return Some((node, yard));
        }
    }
    None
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

/// A town's streets as the game reads them: the walk graph with the walks of the plazas, forecourts and parks tied in.
pub fn streets_of(folder: &Path) -> Result<Streets, String> {
    let city = oc_city::export::City::read(folder)?;
    let solids = oc_city::collide::World::from_city(&city);
    Streets::read(folder, &city, &solids)
}

/// A town's pavement, as the crowd walks it. Every walk has the game's link id, so a visitor can be handed the walk that is in the street.
fn pavement(streets: &Streets) -> (Vec<Vec2>, Vec<Raw>) {
    let nodes: Vec<Vec2> = streets.nodes.clone();
    let edges: Vec<Raw> =
        streets.links.iter().enumerate().map(|(i, l)| (l.from as usize, l.to as usize, vec![l.a, l.b], i as u32)).collect();
    (nodes, edges)
}

/// Where a place is, as the export has it: a lot with its footprint, or a door already given.
#[derive(Clone, Copy)]
enum Spot {
    Lot { centre: Vec2, yaw: f32, width: f32, depth: f32 },
    Door(Vec2),
}

/// A place before its door is on a pavement.
struct Cand {
    name: String,
    kind: Kind,
    archetype: String,
    spot: Spot,
    units: usize,
    night: bool,
    facade: Option<i32>,
}

/// The streets' pavement nodes in town `t` (0 Port Wren, 1 Larkhaven), and each one's index among the streets' nodes.
fn cut_nodes(nodes: &[Vec2], t: usize) -> (Vec<Vec2>, HashMap<usize, usize>) {
    let mut own = Vec::new();
    let mut index = HashMap::new();
    for (i, n) in nodes.iter().enumerate() {
        if oc_city::outland::larkhaven(*n).is_some() as usize == t {
            index.insert(i, own.len());
            own.push(*n);
        }
    }
    (own, index)
}

/// The walks with both ends in the town, on the town's own node indices. Each keeps the game's link id.
fn cut_edges(edges: &[Raw], index: &HashMap<usize, usize>) -> Vec<Raw> {
    edges.iter().filter_map(|(a, b, points, link)| Some((*index.get(a)?, *index.get(b)?, points.clone(), *link))).collect()
}

/// A door, the pavement node its way ends at, the corner the way turns at, and the way's length.
pub(crate) struct Way {
    pub(crate) node: usize,
    pub(crate) yard: Vec<Vec2>,
    pub(crate) len: f32,
}

/// The way from a door to the pavement: the straight walk to a pavement node, or one with a single corner, the shortest of them,
/// within [`WAY_MAX`]. Every quarter metre of it is clear of buildings, walls, fences and water, by the solids the walkers use.
/// `reach` says which of the town's nodes may be the end of a way (empty: all of them).
pub(crate) fn way_from(solids: &Solids, out: Vec2, own: &[Vec2], reach: &[bool]) -> Option<Way> {
    let clear = |a: Vec2, b: Vec2| {
        let steps = (a.distance(b) / 0.25).ceil().max(1.0) as usize;
        (0..=steps).all(|i| {
            let p = a.lerp(b, i as f32 / steps as f32);
            !in_solid(solids, p, 0.0) && solids.walks(p, 0.3) && oc_city::outland::wet(p) != Some(true)
        })
    };
    if !clear(out, out) {
        return None;
    }
    let mut best: Option<Way> = None;
    for (node, &n) in own.iter().enumerate() {
        if out.distance(n) > WAY_MAX || !reach.get(node).copied().unwrap_or(true) {
            continue;
        }
        let mut options = Vec::new();
        if clear(out, n) {
            options.push((out.distance(n), Vec::new()));
        }
        for corner in [Vec2::new(out.x, n.y), Vec2::new(n.x, out.y)] {
            let len = out.distance(corner) + corner.distance(n);
            if len <= WAY_MAX && clear(out, corner) && clear(corner, n) {
                options.push((len, vec![corner]));
            }
        }
        for (len, yard) in options {
            if best.as_ref().is_none_or(|b| len < b.len) {
                best = Some(Way { node, yard, len });
            }
        }
    }
    best
}

/// The door of a house drawn on its box: out from the wall, on the side of the shortest clear way to the pavement among its four walls.
/// The door is 0.5 m out from its wall, so the walk starts on the yard.
fn wall_way(solids: &Solids, own: &[Vec2], plot: Plot) -> Option<Access> {
    let forward = Vec2::new(plot.yaw.sin(), plot.yaw.cos());
    let right = Vec2::new(plot.yaw.cos(), -plot.yaw.sin());
    let (hw, hd) = (plot.width / 2.0, plot.depth / 2.0);
    let mut best: Option<Access> = None;
    for (normal, half) in [(right, hw), (-right, hw), (forward, hd), (-forward, hd)] {
        let out = plot.centre + normal * (half + 0.5);
        let Some(w) = way_from(solids, out, own, &[]) else { continue };
        if best.as_ref().is_none_or(|b| w.len < b.gap) {
            best = Some(Access { door: out, node: w.node, yard: w.yard, drawn: false, gap: w.len });
        }
    }
    best
}

/// Where a place is let in, from the pavement: the door, the pavement node the way ends at, the corner, whether the game draws the
/// door, and the way's length (or, for a door at the pavement, how far it is from it).
struct Access {
    door: Vec2,
    node: usize,
    yard: Vec<Vec2>,
    drawn: bool,
    gap: f32,
}

/// How far a point is from a lot's footprint: 0 on it or inside it.
pub fn footprint_gap(p: Vec2, centre: Vec2, yaw: f32, width: f32, depth: f32) -> f32 {
    let forward = Vec2::new(yaw.sin(), yaw.cos());
    let right = Vec2::new(yaw.cos(), -yaw.sin());
    let d = p - centre;
    let x = (d.dot(right).abs() - width / 2.0).max(0.0);
    let z = (d.dot(forward).abs() - depth / 2.0).max(0.0);
    (x * x + z * z).sqrt()
}

/// The lots and doors of Port Wren's tiles and anchors, as the export names them.
fn port_wren_sites(folder: &Path) -> Result<Vec<Cand>, String> {
    let mut out = Vec::new();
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
            let name = s.name.unwrap_or_else(|| s.archetype.clone());
            let spot = Spot::Lot { centre: Vec2::new(lot.x, lot.z), yaw: lot.yaw, width: fp.width, depth: fp.depth };
            out.push(Cand { name, kind, archetype: s.archetype, spot, units, night, facade: None });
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
        out.push(Cand { name: label, kind, archetype: a.name, spot: Spot::Door(at), units: 0, night, facade: None });
    }
    Ok(out)
}

/// Larkhaven's houses with no lot, where the game draws them: a house, or an apartment block of six units.
/// Port Wren's houses with no lot are left out: they would add people to the city, and the city's people are fixed for now.
fn houses(city: &oc_city::export::City) -> Vec<Cand> {
    let mut out = Vec::new();
    for tile in &city.tiles {
        for h in &tile.houses {
            let centre = Vec2::new(h.centre[0], h.centre[1]);
            let Some((kind, units, night)) = building(&h.archetype).filter(|_| oc_city::outland::larkhaven(centre).is_some()) else {
                continue;
            };
            let spot = Spot::Lot { centre, yaw: 0.0, width: h.size[0], depth: h.size[1] };
            out.push(Cand { name: h.name.clone(), kind, archetype: h.archetype.clone(), spot, units, night, facade: Some(h.facade) });
        }
    }
    out
}

#[derive(Deserialize)]
struct LhLot {
    archetype: String,
    name: String,
    x: f32,
    z: f32,
    yaw: f32,
}

/// Larkhaven's named lots that are not homes: its homes are the export's houses, which carry the positions.
fn larkhaven_lots(folder: &Path) -> Result<Vec<Cand>, String> {
    let lots: Vec<LhLot> = json(&folder.join("lots.json"))?;
    let mut out = Vec::new();
    for lot in lots {
        let (kind, units, night) = match lot.archetype.as_str() {
            "apartment-real" => continue,
            "storefront-row" => (Kind::Shop, 0, false),
            other => match building(other) {
                Some(found) => found,
                None => continue,
            },
        };
        // Larkhaven's lots carry no size in the export: a standard lot of 12 m.
        let spot = Spot::Lot { centre: Vec2::new(lot.x, lot.z), yaw: lot.yaw, width: 12.0, depth: 12.0 };
        out.push(Cand { name: lot.name, kind, archetype: lot.archetype, spot, units, night, facade: None });
    }
    Ok(out)
}
fn title(label: &str) -> String {
    let mut s = label.replace('-', " ");
    if let Some(first) = s.get_mut(0..1) {
        first.make_ascii_uppercase();
    }
    s
}
