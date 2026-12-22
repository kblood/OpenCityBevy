//! Where animals are found: open ground, roofs, posts in the harbour, the banks, garden walls and alleys. Looked up once, when the
//! city is there.

use crate::creature::{Luck, ahead, flat, left, lift};
use glam::{Vec2, Vec3};
use oc_city::{
    collide::{LAKE, QUAY, World},
    export::{City, SOLID},
};
use std::collections::BTreeMap;

/// The road class of an alley.
const ALLEY: u8 = 4;
/// The still water of the bay and of the lake.
pub const SEA: f32 = -2.0;
pub const POND: f32 = -0.25;
/// At this share of the lake's radii the water meets the bank.
pub const WATERLINE: f32 = 0.875;
/// Most birds of one flock.
const SPOTS: usize = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    Ground,
    Roof,
    /// The mole, the quay and the piles of the pontoons.
    Harbour,
    /// Wet feet: round the lake and along the beach.
    Bank,
}

/// Where a flock settles, with a place for each bird.
#[derive(Clone, Debug)]
pub struct Site {
    pub class: Class,
    pub at: Vec3,
    pub spots: Vec<Vec3>,
}

/// The top of a garden wall, from end to end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wall {
    pub a: Vec3,
    pub b: Vec3,
}
impl Wall {
    pub fn middle(&self) -> Vec3 {
        (self.a + self.b) / 2.0
    }
    /// The place on top that is nearest to one beside it.
    pub fn nearest(&self, p: Vec2) -> Vec3 {
        let way = flat(self.b - self.a);
        let t = ((p - flat(self.a)).dot(way) / way.length_squared().max(1e-6)).clamp(0.1, 0.9);
        self.a.lerp(self.b, t)
    }
}

#[derive(Clone, Debug, Default)]
pub struct Places {
    pub sites: Vec<Site>,
    pub walls: Vec<Wall>,
    /// Quiet corners in alleys.
    pub alleys: Vec<Vec3>,
    /// The streets without the alleys: the lowest and the highest corner of each.
    pub roads: Vec<(Vec2, Vec2)>,
}

/// So far from a street somebody small is out of the traffic.
const KERB: f32 = 0.8;
/// Who goes there goes this much farther, because they stop a little before.
const PAST: f32 = 0.4;

/// A place on the lake's bank: its angle seen from the middle (0 is north to south, along +z), and its share of the radii.
pub fn lake(angle: f32, ring: f32) -> Vec2 {
    LAKE.0 + LAKE.1 * Vec2::new(angle.sin(), angle.cos()) * ring
}
/// 0 in the middle of the lake, 1 at the rim of its bank.
pub fn ring(p: Vec2) -> f32 {
    ((p - LAKE.0) / LAKE.1).length()
}

/// Room for something this wide that stands at this height.
pub fn free(solids: &World, p: Vec2, y: f32, radius: f32) -> bool {
    solids.slide(p, radius, y + 0.25, y + 1.6).0.distance_squared(p) < 1e-6
}

/// Chance from a place, so that it does not depend on the order of the tiles.
fn hash(at: Vec3) -> u32 {
    let q = (at * 10.0).round().as_ivec3();
    Luck((u64::from(q.x as u32) << 32) ^ (u64::from(q.z as u32) << 8) ^ u64::from(q.y as u32)).roll()
}
fn cell(at: Vec3, size: f32) -> (i32, i32) {
    ((at.x / size).floor() as i32, (at.z / size).floor() as i32)
}

/// Keeps one of each cell: the one with the highest hash that passes the test.
struct Best<T> {
    size: f32,
    cells: BTreeMap<(i32, i32), (u32, T)>,
}
impl<T> Best<T> {
    fn new(size: f32) -> Best<T> {
        Best { size, cells: BTreeMap::new() }
    }
    fn offer(&mut self, at: Vec3, make: impl FnOnce() -> Option<T>) {
        let (key, rank) = (cell(at, self.size), hash(at));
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

/// Places in a sunflower's order round a middle, `half` wide and deep, turned by `yaw`.
fn sunflower(at: Vec3, yaw: f32, half: Vec2) -> impl Iterator<Item = Vec3> {
    let way = ahead(yaw);
    (0..SPOTS).map(move |i| {
        let (r, a) = (((i as f32 + 0.5) / SPOTS as f32).sqrt(), i as f32 * 2.4);
        let q = half * r * Vec2::new(a.sin(), a.cos());
        at + lift(left(way) * q.x + way * q.y, 0.0)
    })
}

fn ground_site(solids: &World, p: Vec2) -> Option<Site> {
    let y = solids.ground(p, 0.5, 0.0);
    if y < -0.01 || !solids.walks(p, 2.0) || !free(solids, p, y, 2.2) || solids.ceiling(p, y + 0.5) < 12.0 {
        return None;
    }
    let at = lift(p, y);
    let good = |s: &Vec3| (solids.ground(flat(*s), y + 0.2, 0.0) - y).abs() < 0.02 && free(solids, flat(*s), y, 0.2);
    let spots: Vec<Vec3> = sunflower(at, 0.0, Vec2::splat(3.2)).filter(good).collect();
    (spots.len() >= 8).then_some(Site { class: Class::Ground, at, spots })
}

impl Places {
    /// Whether something that lies here is in the way of the traffic.
    pub fn on_road(&self, p: Vec2) -> bool {
        self.beside_road(p, KERB)
    }
    /// Whether it is no place to go to and stay.
    pub fn no_goal(&self, p: Vec2) -> bool {
        self.beside_road(p, KERB + PAST)
    }
    fn beside_road(&self, p: Vec2, room: f32) -> bool {
        self.roads.iter().any(|(low, high)| p.cmpgt(*low - room).all() && p.cmplt(*high + room).all())
    }
    /// The nearest place beside the street; one that is not on a street stays as it is.
    pub fn kerb(&self, mut p: Vec2) -> Vec2 {
        // Twice, because the way off one street may end on the one that crosses it.
        for (low, high) in self.roads.iter().chain(&self.roads) {
            let (low, high) = (*low - KERB - PAST - 0.1, *high + KERB + PAST + 0.1);
            if p.cmpgt(low).all() && p.cmplt(high).all() {
                let (down, up) = (p - low, high - p);
                let least = down.min(up).min_element();
                p = match least {
                    d if d == down.x => Vec2::new(low.x, p.y),
                    d if d == up.x => Vec2::new(high.x, p.y),
                    d if d == down.y => Vec2::new(p.x, low.y),
                    _ => Vec2::new(p.x, high.y),
                };
            }
        }
        p
    }

    pub fn find(city: &City, solids: &World) -> Places {
        let mut out = Places::default();
        let mut ground = Best::new(44.0);
        let mut roofs = Best::new(40.0);
        let mut walls = Best::new(26.0);
        for t in &city.tiles {
            let streets = t.roads.iter().filter(|r| r.kind != ALLEY);
            out.roads.extend(streets.map(|r| (Vec2::new(r.x0, r.z0), Vec2::new(r.x1, r.z1))));
            let dry = |p: Vec2| {
                let grow = 3.6;
                !t.roads.iter().any(|r| p.x > r.x0 - grow && p.x < r.x1 + grow && p.y > r.z0 - grow && p.y < r.z1 + grow)
            };
            let across = |low: f32, high: f32| (0..((high - low) / 11.0).max(0.0) as i32).map(move |i| low + 5.5 + 11.0 * i as f32);
            let grid =
                across(t.bounds.min_x, t.bounds.max_x).flat_map(|x| across(t.bounds.min_z, t.bounds.max_z).map(move |z| Vec2::new(x, z)));
            // People sit on benches, and some of them share their lunch.
            let benches = t.props.iter().filter(|p| p.kind == "bench");
            let benches = benches.map(|p| Vec2::new(p.x, p.z) + ahead(p.yaw) * 3.4);
            for p in grid.chain(benches).filter(|p| dry(*p)) {
                ground.offer(lift(p, 0.0), || ground_site(solids, p));
            }
            for r in t.roads.iter().filter(|r| r.kind == ALLEY) {
                let (low, high) = (Vec2::new(r.x0, r.z0), Vec2::new(r.x1, r.z1));
                let size = high - low;
                let way = if size.x > size.y { Vec2::X } else { Vec2::Y };
                let (long, wide) = (size.dot(way), size.dot(Vec2::ONE - way));
                let side = (Vec2::ONE - way) * (wide / 2.0 - 0.7).max(0.0);
                for i in 0..(long / 24.0) as i32 {
                    let middle = (low + high) / 2.0 + way * (24.0 * (i as f32 + 0.5) - long / 2.0);
                    for p in [middle + side, middle - side] {
                        let y = solids.ground(p, 0.5, 0.0);
                        if free(solids, p, y, 0.4) && solids.walks(p, 0.5) {
                            out.alleys.push(lift(p, y));
                        }
                    }
                }
            }
            for b in t.boxes.iter().filter(|b| b.flags & SOLID != 0 && b.pitch == 0.0) {
                let (size, middle) = (Vec3::from(b.size), Vec3::from(b.centre));
                let top = middle + Vec3::Y * (size.y / 2.0);
                let open = |p: Vec3| solids.ceiling(flat(p), top.y - 0.05).is_infinite();
                let (thin, long) = (size.x.min(size.z), size.x.max(size.z));
                if thin >= 2.3 && (2.4..60.0).contains(&top.y) {
                    roofs.offer(top, || {
                        let half = (Vec2::new(size.x, size.z) / 2.0 - 0.4).min(Vec2::splat(4.5));
                        let level = |s: &Vec3| open(*s) && (solids.ground(flat(*s), top.y + 3.0, 0.0) - top.y).abs() < 0.02;
                        let spots: Vec<Vec3> = sunflower(top, b.yaw, half).filter(level).collect();
                        (spots.len() >= 8).then_some(Site { class: Class::Roof, at: top, spots })
                    });
                } else if (0.1..0.7).contains(&thin) && long > 2.6 && (0.8..2.7).contains(&top.y) && middle.y - size.y / 2.0 < 0.5 {
                    walls.offer(top, || {
                        let way = if size.x > size.z { left(ahead(b.yaw)) } else { ahead(b.yaw) };
                        let end = lift(way * (long / 2.0 - 0.3), 0.0);
                        [top, top - end, top + end].iter().all(|p| open(*p)).then_some(Wall { a: top - end, b: top + end })
                    });
                }
            }
        }
        out.sites.extend(ground.all());
        out.sites.extend(roofs.all());
        out.walls.extend(walls.all());
        out.harbour(solids);
        out.banks(solids);
        out
    }

    fn harbour(&mut self, solids: &World) {
        let stands = |x: f32, z: f32, low: f32| {
            let p = Vec2::new(x, z);
            let y = solids.ground(p, 1.0, 0.0);
            (y > low).then_some(lift(p, y))
        };
        let mut add = |spots: Vec<Vec3>| {
            if spots.len() >= 3 {
                let at = spots.iter().sum::<Vec3>() / spots.len() as f32;
                self.sites.push(Site { class: Class::Harbour, at, spots });
            }
        };
        // Along both edges of the mole, out to its head.
        for x in [619.0, 636.0] {
            let edge = (0..SPOTS).filter_map(|i| stands(x + (i / 2) as f32 * 1.4, if i % 2 == 0 { -147.4 } else { -152.6 }, 0.3));
            add(edge.collect());
        }
        // The piles of the pontoons.
        for z in [55.0, 415.0, 235.0] {
            let piles = [621.0, 636.0, 651.0].into_iter().flat_map(|x| [(x, z - 1.56), (x, z + 1.56)]);
            add(piles.filter_map(|(x, z)| stands(x, z, 0.0)).collect());
        }
        // The edge of the quay.
        for i in 0..11 {
            let z = -110.0 + 64.0 * i as f32;
            let edge =
                (0..SPOTS).filter_map(|k| stands(QUAY - 0.6, z + 0.9 * k as f32, -0.01)).filter(|p| free(solids, flat(*p), p.y, 0.3));
            add(edge.collect());
        }
    }

    fn banks(&mut self, solids: &World) {
        let round = (0..20).map(|i| lake(0.16 + i as f32 * 0.314, WATERLINE - 0.012));
        let beach = (0..9).map(|i| Vec2::new(QUAY + 43.5, -620.0 + 50.0 * i as f32));
        for p in round.chain(beach) {
            let y = solids.ground(p, 0.5, 0.0);
            let water = if p.x > QUAY { SEA } else { POND };
            if (water - 0.6..water + 0.1).contains(&y) {
                self.sites.push(Site { class: Class::Bank, at: lift(p, y), spots: vec![lift(p, y)] });
            }
        }
    }
}
