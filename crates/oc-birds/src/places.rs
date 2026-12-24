//! Where birds are found: crowns, wires, roof edges, lamps, bins, the piles and the mole, the beach, the marsh and the tubs of
//! flowers. All of it is read from the city's own data, once for each city, and every perch lies on something that is there.

use crate::{
    frame::{Luck, ahead, flat, left, lift, yaw_of},
    model::{BOARD, TUB},
};
use glam::{Vec2, Vec3};
use oc_city::{
    collide::{Kind as Solid, LAKE, Obb, QUAY, World},
    export::{BoxRow, City, Lamp, SOLID, Tile, Tree},
};
use std::{
    collections::BTreeMap,
    f32::consts::{PI, TAU},
};

/// The still water of the bay and of the lake.
pub const SEA: f32 = -2.0;
pub const POND: f32 = -0.25;
/// Most perches of one place.
const PERCHES: usize = 10;
/// Where shallow water is looked for, north of the city: least and greatest corner. Until there is a marsh, nothing is found.
const MARSH: (Vec2, Vec2) = (Vec2::new(84.0, -1000.0), Vec2::new(659.0, -700.0));
/// The birdwatcher would like to stand here, on the bank beside the jetty.
const WATCHER: Vec2 = Vec2::new(-206.0, 562.5);
/// The lost parrot goes from lamp to lamp. These are the feet of three lamps of the city, and the nearest ones are taken: a place between
/// lamps would send it to another one as soon as somebody puts up a new lamp there.
pub const LOST: [Vec2; 3] = [Vec2::new(-162.08, 426.57), Vec2::new(-50.08, 322.37), Vec2::new(48.65, 136.14)];
/// Warm air rises here all day, over open country. Vultures know.
pub const THERMALS: [Vec2; 7] = [
    Vec2::new(-1080.0, -420.0),
    Vec2::new(-860.0, -30.0),
    Vec2::new(-1250.0, 420.0),
    Vec2::new(-830.0, 800.0),
    Vec2::new(-150.0, 1090.0),
    Vec2::new(-520.0, -1150.0),
    Vec2::new(420.0, 1040.0),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Class {
    /// A round crown.
    Crown,
    /// A slim, stepped one: the nearest thing to a palm the city has.
    Slim,
    Wire,
    /// The edge of a roof.
    Edge,
    Lamp,
    Bin,
    /// The mole, and the piles of the pontoons.
    Harbour,
    Beach,
    Marsh,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Perch {
    pub at: Vec3,
    /// Birds sit across a wire and look out from a roof. `None` is any way.
    pub yaw: Option<f32>,
}

#[derive(Clone, Debug)]
pub struct Site {
    pub class: Class,
    pub at: Vec3,
    /// High ones first, then `floor`: places on the ground beside it, where there are crumbs.
    pub perches: Vec<Perch>,
    pub high: usize,
    /// So high a flock circles over it without touching anything.
    pub clear: f32,
    /// Chance of its own, which decides who lives here.
    pub luck: u32,
}

/// Something of ours that stands somewhere.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stand {
    pub at: Vec3,
    pub yaw: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Places {
    pub sites: Vec<Site>,
    /// Lamps for bats, thinned out: the light itself.
    pub lights: Vec<Vec3>,
    /// Tubs of flowers beside benches. The first one is the birdwatcher's.
    pub tubs: Vec<Vec3>,
    /// The birdwatcher, their telescope and their board.
    pub watcher: Option<Stand>,
    pub telescope: Option<Stand>,
    pub board: Option<Stand>,
    pub lost: Vec<Perch>,
}

/// A number from a place, so that it does not depend on the order of the tiles.
fn hash(at: Vec3) -> u32 {
    let q = (at * 10.0).round().as_ivec3();
    Luck((u64::from(q.x as u32) << 32) ^ (u64::from(q.z as u32) << 8) ^ u64::from(q.y as u32)).roll()
}

/// Keeps one of each cell: the one with the highest number that passes the test.
struct Best<T> {
    size: f32,
    cells: BTreeMap<(i32, i32), (u32, T)>,
}
impl<T> Best<T> {
    fn new(size: f32) -> Best<T> {
        Best { size, cells: BTreeMap::new() }
    }
    fn offer(&mut self, at: Vec3, make: impl FnOnce() -> Option<T>) {
        let key = ((at.x / self.size).floor() as i32, (at.z / self.size).floor() as i32);
        let rank = hash(at);
        if self.cells.get(&key).is_none_or(|c| c.0 < rank)
            && let Some(new) = make()
        {
            self.cells.insert(key, (rank, new));
        }
    }
    fn all(self) -> impl Iterator<Item = T> {
        self.cells.into_values().map(|c| c.1)
    }
}

/// 0 in the middle of the lake, 1 at the rim of its bank.
pub fn ring(p: Vec2) -> f32 {
    ((p - LAKE.0) / LAKE.1).length()
}

/// Room for something this wide that stands at this height.
pub fn free(solids: &World, p: Vec2, y: f32, radius: f32) -> bool {
    solids.slide(p, radius, y + 0.2, y + 1.6).0.distance_squared(p) < 1e-6
}
/// Room for a bird that sits here.
fn airy(solids: &World, at: Vec3) -> bool {
    solids.slide(flat(at), 0.14, at.y + 0.06, at.y + 0.3).0.distance_squared(flat(at)) < 1e-6
}

/// The city's own chance for the shape of a crown (`chance` beside the picture of the city): perches lie on what is drawn.
fn chance(a: i32, b: i32, c: i32) -> f32 {
    let mut h = (a as u32).wrapping_mul(0x9E37_79B1) ^ (b as u32).wrapping_mul(0x85EB_CA77) ^ (c as u32).wrapping_mul(0xC2B2_AE3D);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    (h ^ (h >> 15)) as f32 / u32::MAX as f32
}

/// The middle of a tree, at the height of its crown. From this follows who lives there.
fn tip(t: &Tree) -> Vec3 {
    let share = if t.species == 1 { 1.0 } else { 0.8725 - 0.07 * chance((t.x * 8.0) as i32, (t.z * 8.0) as i32, 5) };
    Vec3::new(t.x, 0.1 + 4.5 * t.scale * share, t.z)
}

/// Places on the crown of a tree as it is drawn (`add_tree` beside the picture of the city): on its leaves, the high ones first,
/// and where somebody below can see who sits there.
pub fn crown(t: &Tree) -> Vec<Vec3> {
    let height = 4.5 * t.scale;
    let foot = Vec3::new(t.x, 0.1, t.z);
    let r = |k: usize| chance((t.x * 8.0) as i32, (t.z * 8.0) as i32, k as i32);
    // Palms grow along the water, and here and there in the town.
    if t.x > 470.0 || r(77) < 0.07 {
        return palm(t, height, |k| r(20 + k));
    }
    // On a six-sided cone, at a share of its height, over an edge.
    let on = |middle: Vec3, r0: f32, r1: f32, high: f32, turn: f32, share: f32, i: usize| {
        middle + lift(ahead(turn + i as f32 * TAU / 6.0) * (r0 + (r1 - r0) * share), high * share)
    };
    if t.species == 1 {
        let steps = [(0.68, 0.10, 2.0), (0.46, 0.14, 1.0), (0.24, 0.17, 0.0)];
        let mut all = vec![foot + Vec3::Y * height];
        for (k, (low, wide, turn)) in steps.into_iter().enumerate() {
            let sides: &[usize] = [&[1, 4][..], &[0, 2, 4], &[1, 3, 5, 0]][k];
            let (at, wide) = (foot + Vec3::Y * height * low, height * wide);
            all.extend(sides.iter().map(|i| on(at, wide, wide * 0.35, height * 0.32, t.yaw + turn, 0.32, *i)));
        }
        return all;
    }
    // Three clumps, each a low lantern of three rings: its foot, how wide it is, and its turn.
    let clumps: [(Vec3, f32, f32); 3] = std::array::from_fn(|k| {
        let (turn, off) = (t.yaw + k as f32 * 2.2, if k == 0 { 0.0 } else { height * 0.15 });
        let wide = height * if k == 0 { 0.25 } else { 0.17 + 0.03 * r(k) };
        let middle = height * (0.66 + 0.07 * (k as f32 - 1.0) * r(k + 5)) - wide * 0.85;
        (foot + lift(ahead(turn) * off, middle), wide, turn)
    });
    let within = |p: Vec3| {
        clumps.iter().any(|(low, wide, _)| {
            let (out, up) = (flat(p).distance(flat(*low)) / wide, (p.y - low.y) / wide);
            let ring = if up < 0.6 {
                0.45 + 0.92 * up
            } else if up < 1.2 {
                1.18 - 0.3 * up
            } else {
                2.188 - 1.14 * up
            };
            (0.0..1.7).contains(&up) && out < ring
        })
    };
    // On the rims of the tops, and on the shoulders, with free air before them and down to the street.
    let places = [(0.98, [0, 3]), (0.98, [2, 5]), (0.06, [0, 3]), (0.06, [1, 4]), (0.06, [2, 5])];
    let open = |p: Vec3, out: Vec2| (0..8).map(|i| i as f32 * 0.25).all(|s| !within(p + lift(out * s, 0.12 - 0.3 * s)));
    let mut all = Vec::new();
    for (share, sides) in places {
        for (low, wide, turn) in &clumps {
            for i in sides {
                let p = on(*low + Vec3::Y * wide * 1.2, wide * 0.82, wide * 0.25, wide * 0.5, *turn, share, i);
                if all.len() < PERCHES && open(p, ahead(turn + i as f32 * TAU / 6.0)) {
                    all.push(p);
                }
            }
        }
    }
    all
}

/// The leaves of a palm, where they hang over.
fn palm(t: &Tree, height: f32, r: impl Fn(usize) -> f32) -> Vec<Vec3> {
    const LEAVES: usize = 9;
    let top = Vec3::new(t.x, 0.1 + height * (0.82 + 0.12 * r(0)), t.z);
    let leaf = |k: usize| {
        let turn = t.yaw + (k as f32 + 0.5 * r(k + 1)) / LEAVES as f32 * TAU;
        let long = height * (0.30 + 0.07 * r(k + 12));
        let (out, high) = (2.0 / 3.0, 0.10 + 0.30 * r(k + 24));
        top + lift(ahead(turn) * long * out, long * (high * out * 2.2 - 1.15 * out * out))
    };
    (0..LEAVES).map(leaf).collect()
}

/// Whether a street runs here, or close by.
fn on_road(t: &Tile, p: Vec2, room: f32) -> bool {
    t.roads.iter().any(|r| p.x > r.x0 - room && p.x < r.x1 + room && p.y > r.z0 - room && p.y < r.z1 + room)
}

/// Whether something is over a place on the ground, at the height of a shelter's roof. Such roofs are no solids.
fn roofed(t: &Tile, p: Vec2, y: f32, room: f32) -> bool {
    t.boxes.iter().filter(|b| b.size[0].min(b.size[2]) > 0.5 && (y + 1.5..y + 4.0).contains(&b.centre[1])).any(|b| {
        let (d, way) = (p - Vec2::new(b.centre[0], b.centre[2]), ahead(b.yaw));
        d.dot(left(way)).abs() < b.size[0] / 2.0 + room && d.dot(way).abs() < b.size[2] / 2.0 + room
    })
}

/// Free places on the ground round something, off the street and under the open sky.
fn floor(t: &Tile, solids: &World, at: Vec2, near: f32, far: f32) -> Vec<Perch> {
    let around = (0..14).map(|i| {
        let out = near + (far - near) * ((i * 5 % 14) as f32 / 13.0);
        at + ahead(i as f32 * 2.4) * out
    });
    let good = around.filter(|p| !on_road(t, *p, 0.6)).filter_map(|p| {
        let y = solids.ground(p, 0.4, 0.0);
        let ok = y > -0.02 && solids.walks(p, 0.3) && free(solids, p, y, 0.25) && solids.ceiling(p, y + 0.5).is_infinite();
        ok.then_some(Perch { at: lift(p, y), yaw: None })
    });
    good.take(6).collect()
}

/// Clear air over a place and round it.
fn clear(solids: &World, at: Vec3) -> f32 {
    let around = (0..8).map(|i| flat(at) + ahead(i as f32 * TAU / 8.0) * 10.0);
    around.map(|p| solids.ground(p, 300.0, 1.5)).fold(at.y, f32::max) + 2.5
}

fn site(solids: &World, class: Class, high: Vec<Perch>, floor: Vec<Perch>) -> Option<Site> {
    let first = high.first().or(floor.first())?.at;
    Some(site_at(first, solids, class, high, floor))
}
fn site_at(at: Vec3, solids: &World, class: Class, high: Vec<Perch>, floor: Vec<Perch>) -> Site {
    let mut perches = high;
    let count = perches.len();
    perches.extend(floor);
    Site { class, at, high: count, perches, clear: clear(solids, at), luck: hash(at) }
}

/// Places in a row on a long thin thing: every 0.3 to 0.7 metres, with gaps, as birds sit.
fn row(b: &BoxRow, wide: f32) -> Vec<Perch> {
    let (size, middle) = (Vec3::from(b.size), Vec3::from(b.centre));
    let top = middle + Vec3::Y * (size.y / 2.0);
    let long = size.x.max(size.z);
    let way = if size.x > size.z { left(ahead(b.yaw)) } else { ahead(b.yaw) };
    let mut luck = Luck(u64::from(hash(top)));
    let room = long - 0.6;
    let start = (luck.unit() * (room - wide).max(0.0)).min(room);
    let mut along = start - room / 2.0;
    let mut all = Vec::new();
    while along < room / 2.0 && all.len() < PERCHES {
        let yaw = yaw_of(left(way)) + if luck.unit() < 0.3 { PI } else { 0.0 };
        all.push(Perch { at: top + lift(way * along, 0.0), yaw: Some(yaw) });
        along += luck.between(0.3, 0.7);
    }
    all
}

fn is_wire(b: &BoxRow) -> bool {
    let [x, y, z] = b.size;
    b.flags & SOLID == 0 && b.pitch == 0.0 && y <= 0.075 && x.min(z) <= 0.075 && x.max(z) > 6.0 && b.centre[1] > 3.2
}
fn is_edge(b: &BoxRow) -> bool {
    let [x, y, z] = b.size;
    let top = b.centre[1] + y / 2.0;
    b.flags & SOLID != 0 && b.pitch == 0.0 && y < 1.6 && x.min(z) < 0.5 && x.max(z) > 3.0 && (4.5..46.0).contains(&top)
}

/// The end of a lamp's arm, over the light, and the middle of the arm.
fn lamp_top(l: &Lamp) -> Vec<Perch> {
    let (bulb, foot) = (Vec3::from(l.bulb), Vec2::new(l.x, l.z));
    let arm = flat(bulb) - foot;
    let yaw = Some(yaw_of(arm));
    vec![Perch { at: bulb + Vec3::Y * 0.15, yaw }, Perch { at: lift(foot + arm * 0.45, bulb.y + 0.155), yaw }]
}

impl Places {
    pub fn find(city: &City, solids: &World) -> Places {
        let mut out = Places::default();
        let (mut crowns, mut slims, mut wires, mut edges) = (Best::new(34.0), Best::new(26.0), Best::new(24.0), Best::new(46.0));
        let (mut lamps, mut bins, mut lights, mut tubs) = (Best::new(58.0), Best::new(62.0), Best::new(48.0), Best::new(115.0));
        for t in &city.tiles {
            for tree in &t.trees {
                let class = if tree.species == 1 { Class::Slim } else { Class::Crown };
                let cells = if tree.species == 1 { &mut slims } else { &mut crowns };
                cells.offer(Vec3::new(tree.x, 0.0, tree.z), || {
                    let high: Vec<Perch> = crown(tree).into_iter().filter(|p| airy(solids, *p)).map(|at| Perch { at, yaw: None }).collect();
                    let below = floor(t, solids, Vec2::new(tree.x, tree.z), 1.4, 4.2);
                    (high.len() >= 6).then(|| site_at(tip(tree), solids, class, high, below))
                });
            }
            for b in t.boxes.iter().filter(|b| is_wire(b) || is_edge(b)) {
                let wire = is_wire(b);
                let (cells, class) = if wire { (&mut wires, Class::Wire) } else { (&mut edges, Class::Edge) };
                cells.offer(Vec3::from(b.centre), || {
                    let open = |p: &Perch| airy(solids, p.at) && solids.ceiling(flat(p.at), p.at.y - 0.05).is_infinite();
                    let high: Vec<Perch> = row(b, 5.0).into_iter().filter(open).collect();
                    (high.len() >= 5).then(|| site(solids, class, high, Vec::new())).flatten()
                });
            }
            for l in &t.lamps {
                let bulb = Vec3::from(l.bulb);
                lamps.offer(bulb, || {
                    let high: Vec<Perch> = lamp_top(l).into_iter().filter(|p| airy(solids, p.at)).collect();
                    (high.len() == 2).then(|| site(solids, Class::Lamp, high, Vec::new())).flatten()
                });
                lights.offer(bulb, || Some(bulb));
            }
            for p in &t.props {
                let foot = Vec3::new(p.x, p.y, p.z);
                match p.kind.as_str() {
                    "bin" => bins.offer(foot, || {
                        let below = floor(t, solids, flat(foot), 0.6, 1.9);
                        let lid = Perch { at: foot + Vec3::Y * 0.93, yaw: None };
                        (below.len() >= 3).then(|| site(solids, Class::Bin, vec![lid], below)).flatten()
                    }),
                    "bench" => tubs.offer(foot, || {
                        let beside = [1.45, -1.45, 1.9, -1.9].map(|x| flat(foot) + left(ahead(p.yaw)) * x);
                        let good = beside.into_iter().find(|q| {
                            let y = solids.ground(*q, 0.4, 0.0);
                            // Nobody puts flowers into a bus shelter.
                            let open = !on_road(t, *q, 1.0) && !roofed(t, *q, y, TUB.1 / 2.0);
                            y > -0.02 && open && free(solids, *q, y, TUB.1 / 2.0 + 0.08) && solids.walks(*q, 0.5)
                        });
                        good.map(|q| lift(q, solids.ground(q, 0.4, 0.0)))
                    }),
                    _ => {}
                }
            }
        }
        out.sites.extend(crowns.all().chain(slims.all()).chain(wires.all()).chain(edges.all()).chain(lamps.all()).chain(bins.all()));
        out.lights.extend(lights.all());
        out.corner(solids);
        out.tubs.extend(tubs.all());
        out.harbour(solids);
        out.beach(solids);
        out.marsh(solids);
        for wish in LOST {
            let all = city.tiles.iter().flat_map(|t| &t.lamps);
            let far = |l: &&Lamp| Vec2::new(l.x, l.z).distance_squared(wish);
            let lamp = all.min_by(|a, b| far(a).total_cmp(&far(b)));
            // On the arm: over the light it is hidden from whoever stands below.
            out.lost.extend(lamp.map(|l| lamp_top(l)[1]));
        }
        if out.lost.len() < LOST.len() {
            out.lost.clear();
        }
        out
    }

    /// The birdwatcher's corner at the lake, with what stands there.
    fn corner(&mut self, solids: &World) {
        let good = |p: Vec2, room: f32| {
            let y = solids.ground(p, 0.4, 0.0);
            (y > -0.02 && solids.walks(p, room) && free(solids, p, y, room)).then_some(lift(p, y))
        };
        let mut steps = (0..40).map(|i| WATCHER + ahead(i as f32 * 2.4) * 0.9 * (i as f32).sqrt());
        let Some(at) = steps.find_map(|p| good(p, 1.6)) else { return };
        let (to, p) = ((LAKE.0 - flat(at)).normalize_or(Vec2::Y), flat(at));
        let side = left(to);
        self.watcher = Some(Stand { at, yaw: yaw_of(to) });
        self.telescope = good(p + to * 0.75 + side * 0.75, 0.3).map(|at| Stand { at, yaw: yaw_of(to) + 0.1 });
        // Whoever comes from the city sees its front.
        self.board = good(p - side * 1.9 - to * 0.3, 0.5).map(|at| Stand { at, yaw: yaw_of(-to) });
        self.tubs.extend(good(p + side * 2.1 - to * 0.3, 0.4));
    }

    /// The telescope, the board and the tubs, as the city's solids.
    pub fn solids(&self) -> Vec<Obb> {
        let block = |s: Stand, low: f32, size: Vec3| Obb::new(s.at + Vec3::Y * (low + size.y / 2.0), size, s.yaw, 0.0, Solid::Solid);
        let (foot, wide, high) = BOARD;
        let mut all = Vec::new();
        all.extend(self.telescope.map(|s| block(s, 0.0, Vec3::new(0.5, 1.4, 0.5))));
        all.extend(self.board.map(|s| block(s, 0.0, Vec3::new(wide, foot + high, 0.12))));
        all.extend(self.tubs.iter().map(|at| block(Stand { at: *at, yaw: 0.0 }, 0.0, Vec3::new(TUB.1, 0.6, TUB.1))));
        all
    }

    fn harbour(&mut self, solids: &World) {
        let stands = |x: f32, z: f32, low: f32| {
            let p = Vec2::new(x, z);
            let y = solids.ground(p, 1.2, 0.0);
            (y > low).then_some(Perch { at: lift(p, y), yaw: Some(std::f32::consts::FRAC_PI_2) })
        };
        let mole = (0..7).filter_map(|i| stands(626.0 + 2.6 * i as f32, -147.5, 0.3));
        let mut all = vec![mole.collect::<Vec<_>>()];
        for z in [55.0, 235.0, 415.0] {
            let piles = [651.0, 636.0, 621.0].into_iter().flat_map(|x| [(x, z - 1.56), (x, z + 1.56)]);
            all.push(piles.filter_map(|(x, z)| stands(x, z, 0.0)).collect());
        }
        self.sites.extend(all.into_iter().filter(|p| p.len() >= 3).filter_map(|p| site(solids, Class::Harbour, p, Vec::new())));
    }

    /// Where the bay runs out on the sand.
    fn beach(&mut self, solids: &World) {
        for i in 0..8 {
            let z = -600.0 + 58.0 * i as f32;
            let line = (0..90).map(|k| Vec2::new(QUAY + 1.0 + 0.6 * k as f32, z)).find(|p| solids.ground(*p, 0.5, 0.0) < SEA + 0.02);
            let Some(p) = line.filter(|p| solids.ground(*p, 0.5, 0.0) > SEA - 0.3) else { continue };
            let spots = (0..8).map(|k| Perch { at: Vec3::new(p.x - 1.0, SEA + 0.05, z + 0.8 * k as f32), yaw: None });
            self.sites.extend(site(solids, Class::Beach, Vec::new(), spots.collect()));
        }
    }

    /// Water to the knees of a heron, and not far from it more of it.
    fn marsh(&mut self, solids: &World) {
        let wet = |p: Vec2| {
            let y = solids.ground(p, 0.5, 0.0);
            (SEA - 0.3..SEA - 0.04).contains(&y).then_some(Perch { at: lift(p, y), yaw: None })
        };
        let mut pools = Best::new(62.0);
        let across = |low: f32, high: f32| (0..((high - low) / 11.0) as i32).map(move |i| low + 5.5 + 11.0 * i as f32);
        for x in across(MARSH.0.x, MARSH.1.x) {
            for z in across(MARSH.0.y, MARSH.1.y) {
                let p = Vec2::new(x, z);
                pools.offer(lift(p, 0.0), || {
                    wet(p)?;
                    let spots = (0..16).map(|i| p + ahead(i as f32 * 2.4) * 1.7 * (i as f32).sqrt()).filter_map(wet);
                    let spots: Vec<Perch> = spots.take(PERCHES).collect();
                    (spots.len() >= 6).then(|| site(solids, Class::Marsh, Vec::new(), spots)).flatten()
                });
            }
        }
        self.sites.extend(pools.all());
    }
}
