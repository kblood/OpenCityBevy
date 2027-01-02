//! Where a home building's street doors go: on an outer wall that faces a free way to the pavement, one door per [`CHUNK`] metres of
//! wall, and the homes of the building shared out among them.
//!
//! The chooser is pure. The caller says what is free ([`Free`]) and how far the way to the pavement is from a point outside a wall
//! ([`Way`]). Only points outside the building are asked about: the wall itself is the building's own. See `docs/HOMES.md`.

use crate::world::Plot;
use glam::{Vec2, Vec3};
use oc_interiors::doors::Style;

/// How far a way to the pavement may be from the door, metres.
pub const WAY_MAX: f32 = 40.0;
/// The door is 0.9 m wide: it needs this much clear wall on either side of its middle.
const HALF_DOOR: f32 = 0.45;
/// How far in front of the wall the walk starts (the yard in front of the door), metres.
const YARD: f32 = 0.5;
/// Clear wall kept free at each corner of a wall, metres.
const CORNER: f32 = 0.3;
/// How far a slide along the wall steps, metres.
const STEP: f32 = 0.25;
/// How far outward from the wall the clear zone is checked, metres: the door's own depth.
const DEPTH: [f32; 4] = [0.05, 0.3, 0.6, 1.0];
/// A wall longer than this gets one more door per this many metres of it, and the homes are shared among them.
pub const CHUNK: f32 = 12.0;
/// Two doors on one wall are at least this far apart, metres.
const APART: f32 = 8.0;

/// A door placed on a building's outer wall.
#[derive(Clone, Debug, PartialEq)]
pub struct Entrance {
    /// The building: the place id of its first home.
    pub building: u32,
    /// The middle of the door, on the wall.
    pub at: Vec2,
    /// The wall's outward normal (unit).
    pub out: Vec2,
    /// The door's style: wood for a house, glass on rails for flats and towers.
    pub style: Style,
    /// The door's colour, by building number.
    pub colour: u32,
    /// The homes that go through it.
    pub homes: Vec<u32>,
    /// The pavement node (of the town) its way ends at, and the corner the way turns at, if any.
    pub node: usize,
    pub yard: Vec<Vec2>,
    /// The ground under the door, metres.
    pub ground: f32,
}

impl Entrance {
    /// The point outside the door, where the walk to it ends.
    pub fn outside(&self) -> Vec2 {
        self.at + self.out * YARD
    }
    /// The point just inside the door.
    pub fn inside(&self) -> Vec2 {
        self.at - self.out * YARD
    }
}

/// Whether a point outside a building is free for a door's footprint: no other building, window, shop front, awning, sign, tree,
/// lamp or door there. The caller shrinks the other buildings by a small tolerance.
pub trait Free {
    fn free(&self, p: Vec2) -> bool;
    /// Whether a solid wall stands right behind a door at `at` facing `out`: at every point of its width and height. The city
    /// decides ([`Clear`]); a place without solids has none to check.
    fn wall(&self, at: Vec2, _out: Vec2) -> Option<Vec2> {
        Some(at)
    }
}

/// Heights of the wall tests above the ground: the foot, the handle and the top of the leaf.
const WALL_HEIGHTS: [f32; 3] = [0.3, 1.0, 1.9];
/// How far outside the plot's edge the tests start, and how far in the wall may stand from that edge.
const WALL_START: f32 = 0.5;
const WALL_DEPTH: f32 = 12.0;
/// The nine rays of a door must meet the same wall within this.
const WALL_FLAT: f32 = 0.05;
/// The strip in front of a door that must be empty of the drawn city: from the wall out this far, up to the lintel.
const FRONT_DEPTH: f32 = 0.6;
/// Size of the cells the drawn boxes are sorted into, metres.
const CELL: f32 = 8.0;

/// One box of the drawn city, flat in the ground plane: its centre, its half sizes along its own axes, and its height.
#[derive(Clone, Copy, Debug)]
pub struct Brick {
    centre: Vec2,
    half: Vec2,
    yaw: f32,
    low: f32,
    high: f32,
}

/// The boxes the city draws (walls, panes, signs, canopies, trim), in cells of [`CELL`] metres.
#[derive(Default)]
pub struct Frontage {
    cells: std::collections::HashMap<(i32, i32), Vec<Brick>>,
}

impl Frontage {
    /// Every box of every tile, as the export draws it.
    pub fn new(city: &oc_city::export::City) -> Frontage {
        let mut f = Frontage::default();
        for tile in &city.tiles {
            for b in &tile.boxes {
                let c = Vec2::new(b.centre[0], b.centre[2]);
                let brick = Brick {
                    centre: c,
                    half: Vec2::new(b.size[0], b.size[2]) / 2.0,
                    yaw: b.yaw,
                    low: b.centre[1] - b.size[1] / 2.0,
                    high: b.centre[1] + b.size[1] / 2.0,
                };
                // A long box is filed under every cell its extent covers: its centre may lie far from the door it stands in front of.
                let reach = brick.half.length();
                let (lo, hi) = (cell(c - Vec2::splat(reach)), cell(c + Vec2::splat(reach)));
                for cx in lo.0..=hi.0 {
                    for cz in lo.1..=hi.1 {
                        f.cells.entry((cx, cz)).or_default().push(brick);
                    }
                }
            }
        }
        f
    }

    /// Whether nothing the city draws stands in front of the wall at `on` (facing `out`): no box reaches out from the wall plane into
    /// the strip of [`FRONT_DEPTH`], across the door's width and up to its lintel. A box inside the wall does not count.
    pub fn clear(&self, on: Vec2, out: Vec2) -> bool {
        let t = along(out);
        let reach = FRONT_DEPTH + 1.0;
        let (lo, hi) = (cell(on - Vec2::splat(reach)), cell(on + Vec2::splat(reach)));
        for cx in lo.0..=hi.0 {
            for cz in lo.1..=hi.1 {
                for b in self.cells.get(&(cx, cz)).into_iter().flatten() {
                    // The wall itself is a box too: one that holds the point just inside the wall is the building, not a thing in front.
                    if b.low < DOOR_HIGH && b.high > 0.0 && !inside(b, on - out * 0.05) && overlaps(b, on, t, out) {
                        return false;
                    }
                }
            }
        }
        true
    }
}

fn cell(p: Vec2) -> (i32, i32) {
    ((p.x / CELL).floor() as i32, (p.y / CELL).floor() as i32)
}

/// Whether a point (in the ground plane) is in a box's footprint.
pub(crate) fn inside(b: &Brick, p: Vec2) -> bool {
    let (ax, az) = (Vec2::new(b.yaw.cos(), -b.yaw.sin()), Vec2::new(b.yaw.sin(), b.yaw.cos()));
    let d = p - b.centre;
    d.dot(ax).abs() <= b.half.x && d.dot(az).abs() <= b.half.y
}

/// Whether a box's footprint meets the door's strip, by sampling both: the box's corners and a grid over the strip.
fn overlaps(b: &Brick, on: Vec2, t: Vec2, out: Vec2) -> bool {
    let (ax, az) = (Vec2::new(b.yaw.cos(), -b.yaw.sin()), Vec2::new(b.yaw.sin(), b.yaw.cos()));
    let inside_box = |p: Vec2| {
        let d = p - b.centre;
        d.dot(ax).abs() <= b.half.x && d.dot(az).abs() <= b.half.y
    };
    for u in [-1.0f32, 1.0] {
        for v in [-1.0f32, 1.0] {
            let corner = b.centre + ax * (u * b.half.x) + az * (v * b.half.y);
            let (a, o) = ((corner - on).dot(t), (corner - on).dot(out));
            if a.abs() <= HALF_DOOR && (FRONT_FROM..=FRONT_DEPTH).contains(&o) {
                return true;
            }
        }
    }
    for i in 0..=6 {
        for j in 0..=6 {
            let a = -HALF_DOOR + 2.0 * HALF_DOOR * i as f32 / 6.0;
            let o = FRONT_FROM + (FRONT_DEPTH - FRONT_FROM) * j as f32 / 6.0;
            if inside_box(on + t * a + out * o) {
                return true;
            }
        }
    }
    false
}

/// From the wall outwards, the strip starts this far out: a box flush with the wall, or sunk into it, is not in front of it.
const FRONT_FROM: f32 = 0.02;

/// Free ground for a door, and the drawn city in front of its wall: what the placement and the tests both ask.
pub(crate) struct Face<'a> {
    pub(crate) solids: &'a oc_city::collide::World,
    pub(crate) front: &'a Frontage,
}
impl Free for Face<'_> {
    fn free(&self, p: Vec2) -> bool {
        Clear(self.solids).free(p)
    }
    fn wall(&self, at: Vec2, out: Vec2) -> Option<Vec2> {
        let on = Clear(self.solids).wall(at, out)?;
        self.front.clear(on, out).then_some(on)
    }
}

/// The walk from a point outside a wall to the pavement.
#[derive(Clone, Debug, PartialEq)]
pub struct Route {
    /// Metres along the walk.
    pub metres: f32,
    /// The pavement node it ends at, and the corner it turns at, if any.
    pub node: usize,
    pub yard: Vec<Vec2>,
}

/// The walk from a point outside a wall to the pavement, or None when there is no way within [`WAY_MAX`].
pub trait Way {
    fn route(&self, from: Vec2) -> Option<Route>;
}

/// A wall of a plot: its outward normal, its midpoint, and half its length.
#[derive(Clone, Copy, Debug)]
pub struct Wall {
    pub out: Vec2,
    pub mid: Vec2,
    pub half: f32,
}

/// The four walls of a plot in the order a door is tried: the longest first, so that a long front takes the several doors of a row;
/// between walls of the same length, the one numbered `number % 4` comes first, so that a street of houses does not all open the same
/// way.
pub fn walls(plot: &Plot, number: u32) -> [Wall; 4] {
    let forward = Vec2::new(plot.yaw.sin(), plot.yaw.cos());
    let right = Vec2::new(plot.yaw.cos(), -plot.yaw.sin());
    let (hw, hd) = (plot.width / 2.0, plot.depth / 2.0);
    // The walls on the sides run along the depth, the front and back along the width.
    let all = [(right, hw, hd), (forward, hd, hw), (-right, hw, hd), (-forward, hd, hw)];
    let first = (number % 4) as usize;
    let mut order: [usize; 4] = std::array::from_fn(|i| (first + i) % 4);
    order.sort_by(|&a, &b| all[b].2.total_cmp(&all[a].2));
    std::array::from_fn(|i| {
        let (out, dist, half) = all[order[i]];
        Wall { out, mid: plot.centre + out * dist, half }
    })
}

/// The tangent of a wall, the way along it.
fn along(out: Vec2) -> Vec2 {
    Vec2::new(-out.y, out.x)
}

/// Whether a door fits at `at` on `wall`: its footprint, outward from the wall, is free, and so is its yard.
fn fits(wall: &Wall, at: Vec2, free: &dyn Free) -> bool {
    let t = along(wall.out);
    DEPTH.iter().all(|&d| [-HALF_DOOR, 0.0, HALF_DOOR].iter().all(|&s| free.free(at + t * s + wall.out * d)))
}

/// Where along a wall a door may stand: the middle first, then sliding to either side, nearest first, within the corners.
fn spots(wall: &Wall) -> Vec<f32> {
    let slide = wall.half - CORNER - HALF_DOOR;
    if slide < 0.0 {
        return Vec::new();
    }
    let steps = (slide / STEP).floor() as i32;
    let mut out = Vec::new();
    for k in 0..=steps * 2 {
        // 0, +1, -1, +2, -2, ... steps.
        let n = (k + 1) / 2;
        let s = if k % 2 == 0 { -(n as f32) * STEP } else { (n as f32) * STEP };
        if s.abs() <= slide {
            out.push(s);
        }
    }
    out
}

/// The street doors of one building: on the first wall (in the order of [`walls`]) where a door fits and its way to the pavement is at
/// most [`WAY_MAX`]. A wall longer than [`CHUNK`] gets one door more per chunk, each at least [`APART`] from the others; the homes are
/// shared out among them in order. Empty when no wall has a free place.
pub fn entrances(
    plot: &Plot,
    building: u32,
    number: u32,
    homes: &[u32],
    style: Style,
    colour: u32,
    free: &dyn Free,
    way: &dyn Way,
) -> Vec<Entrance> {
    for wall in walls(plot, number) {
        let t = along(wall.out);
        let spots = spots(&wall);
        // The way is only asked for where the door fits: the first spot that has one is kept with its route.
        let fits_here = |s: f32| {
            let at = free.wall(wall.mid + t * s, wall.out)?;
            if !fits(&wall, at, free) {
                return None;
            }
            way.route(at + wall.out * YARD).filter(|r| r.metres <= WAY_MAX).map(|r| (at, r))
        };
        let Some(first) = spots.iter().copied().find_map(fits_here) else { continue };
        let mut doors = vec![first];
        // Extra doors along a long wall, from the first one outward, each APART from the rest.
        let wanted = ((wall.half * 2.0 / CHUNK).ceil() as usize).clamp(1, homes.len().max(1));
        for &s in &spots {
            if doors.len() >= wanted {
                break;
            }
            if doors.iter().all(|(a, _)| (wall.mid + t * s - *a).length() >= APART)
                && let Some(found) = fits_here(s)
            {
                doors.push(found);
            }
        }
        // Shared out in order: the first door takes the first homes, and so on.
        let per = homes.len().div_ceil(doors.len().max(1)).max(1);
        return doors
            .into_iter()
            .enumerate()
            .map(|(i, (at, route))| Entrance {
                building,
                at,
                out: wall.out,
                style,
                colour,
                homes: homes.iter().skip(i * per).take(per).copied().collect(),
                node: route.node,
                yard: route.yard,
                ground: 0.0,
            })
            .collect();
    }
    Vec::new()
}

/// What a door cell touches, metres around it: a solid box of the city within this is in the way.
const RADIUS: f32 = 0.02;
/// Solids below this height are in the way of a door: the lintel is above it.
const DOOR_HIGH: f32 = 2.3;
/// The muted colours of the doors, by building number.
pub const PALETTE: [u32; 4] = [0x3c464b, 0x5a4a3c, 0x2f5f63, 0x6b5f52];

/// Clear of every solid box of the city: walls, fences, lamps, trees, benches, bins, signs and panes of glass.
pub(crate) struct Clear<'a>(pub(crate) &'a oc_city::collide::World);
impl Free for Clear<'_> {
    fn free(&self, p: Vec2) -> bool {
        let mut hit = false;
        let r = Vec2::splat(RADIUS);
        self.0.solids_between(p - r, p + r, 0.0, DOOR_HIGH, |b| hit |= b.touches(p, RADIUS));
        !hit
    }
    fn wall(&self, at: Vec2, out: Vec2) -> Option<Vec2> {
        // The door goes on the drawn wall, wherever it stands behind the plot's edge.
        let d = wall_distance(self.0, at, out)?;
        Some(at + out * (WALL_START - d))
    }
}

/// The distance from a door's outside point to the drawn wall behind it: the mean of the nine rays (three heights, three places across),
/// when they all meet one flat wall within [`WALL_DEPTH`]. `None` when a ray meets nothing or the rays differ by more than [`WALL_FLAT`].
pub fn wall_distance(world: &oc_city::collide::World, at: Vec2, out: Vec2) -> Option<f32> {
    let t = along(out);
    let mut found = Vec::with_capacity(9);
    for &h in &WALL_HEIGHTS {
        for s in [-HALF_DOOR, 0.0, HALF_DOOR] {
            let p = at + t * s + out * WALL_START;
            let origin = Vec3::new(p.x, h, p.y);
            let dir = Vec3::new(-out.x, 0.0, -out.y);
            let max = WALL_START + WALL_DEPTH;
            let d = world.sweep(origin, dir, max, 0.0);
            if d >= max - 1e-3 {
                return None;
            }
            found.push(d);
        }
    }
    let (lo, hi) = found.iter().fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), &d| (lo.min(d), hi.max(d)));
    (hi - lo <= WALL_FLAT).then(|| found.iter().sum::<f32>() / found.len() as f32)
}

/// The city's drawn wall behind a door at `at`: the rays of [`wall_distance`] as a list, for the tests.
pub fn wall_distances(world: &oc_city::collide::World, at: Vec2, out: Vec2) -> Option<f32> {
    wall_distance(world, at, out)
}

/// The walk to the pavement that the game walks: clear of every solid box, to a node of the town's largest network.
struct Pavement<'a> {
    solids: &'a oc_city::collide::World,
    own: &'a [Vec2],
    reach: &'a [bool],
}
impl Way for Pavement<'_> {
    fn route(&self, from: Vec2) -> Option<Route> {
        let w = crate::world::way_from(self.solids, from, self.own, self.reach)?;
        Some(Route { metres: w.len, node: w.node, yard: w.yard })
    }
}

/// The street doors of every home building of both towns: a building is the homes with one footprint. In order of their first home.
pub fn city_doors(
    solids: &oc_city::collide::World,
    front: &Frontage,
    towns: &[crate::world::Town],
    reach: &[Vec<bool>],
    places: &[crate::world::Place],
) -> Vec<Entrance> {
    use crate::world::Kind;
    let mut order: Vec<(String, u32)> = Vec::new();
    let mut groups: std::collections::HashMap<String, Vec<u32>> = std::collections::HashMap::new();
    for p in places.iter().filter(|p| p.kind == Kind::Home && p.footprint.is_some()) {
        // Facade numbers restart in every tile, so a building is the homes with one footprint.
        let f = p.footprint.expect("homes with a footprint");
        let key = format!("{:.2} {:.2} {:.2} {:.2}", f.centre.x, f.centre.y, f.width, f.depth);
        if !groups.contains_key(&key) {
            order.push((key.clone(), p.id));
        }
        groups.entry(key).or_default().push(p.id);
    }
    let mut out = Vec::new();
    for (key, first) in order {
        let homes = &groups[&key];
        let place = &places[first as usize];
        let Some(plot) = place.footprint else { continue };
        let colour = PALETTE[first as usize % PALETTE.len()];
        let style = if place.archetype.contains("apartment") || place.archetype.contains("flat") { Style::Glass } else { Style::Wood };
        let town = &towns[place.town];
        let own: Vec<Vec2> = (0..town.node_count()).map(|i| town.node_at(i)).collect();
        let way = Pavement { solids, own: &own, reach: &reach[place.town] };
        let mut made = entrances(&plot, first, first, homes, style, colour, &Face { solids, front }, &way);
        for e in &mut made {
            e.ground = solids.ground(e.outside(), 0.3, 0.05);
        }
        out.extend(made);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Open;
    impl Free for Open {
        fn free(&self, _: Vec2) -> bool {
            true
        }
    }
    impl Way for Open {
        fn route(&self, _: Vec2) -> Option<Route> {
            Some(Route { metres: 5.0, node: 0, yard: Vec::new() })
        }
    }
    struct Blocked<F: Fn(Vec2) -> bool>(F);
    impl<F: Fn(Vec2) -> bool> Free for Blocked<F> {
        fn free(&self, p: Vec2) -> bool {
            !(self.0)(p)
        }
    }
    struct Far(f32);
    impl Way for Far {
        fn route(&self, _: Vec2) -> Option<Route> {
            Some(Route { metres: self.0, node: 0, yard: Vec::new() })
        }
    }

    fn plot() -> Plot {
        Plot { centre: Vec2::ZERO, yaw: 0.0, width: 10.0, depth: 8.0 }
    }

    fn one(p: &Plot, homes: &[u32], free: &dyn Free, way: &dyn Way) -> Option<Entrance> {
        entrances(p, 7, 0, homes, Style::Wood, 0x123456, free, way).into_iter().next()
    }

    #[test]
    fn an_open_wall_takes_its_middle() {
        let e = one(&plot(), &[7], &Open, &Open).unwrap();
        assert!((e.out.length() - 1.0).abs() < 1e-4);
        // The first wall is the longest, the front (10 m, at z = 4): its middle.
        assert!((e.at - Vec2::new(0.0, 4.0)).length() < 1e-3, "{:?}", e.at);
        assert_eq!(e.homes, vec![7]);
    }

    #[test]
    fn a_taken_middle_slides_along_the_wall() {
        // The front (z = 4) is first: its middle is taken, so the door moves along it.
        let taken = Vec2::new(0.0, 4.0);
        let e = one(&plot(), &[1], &Blocked(move |p: Vec2| p.distance(taken) < 0.6), &Open).unwrap();
        assert!((e.at.y - 4.0).abs() < 1e-3, "still on the same wall: {:?}", e.at);
        assert!(e.at.x.abs() > 0.5, "slid along it: {:?}", e.at);
    }

    #[test]
    fn a_neighbour_that_touches_the_wall_does_not_refuse_the_front() {
        // A neighbour on the right-hand side, touching the wall (x > 5 is inside it): the right wall is refused, the front is not.
        let touching = Blocked(|p: Vec2| p.x > 5.0 && p.y.abs() < 4.0);
        let e = one(&plot(), &[1], &touching, &Open).unwrap();
        assert!(e.out.x.abs() < 0.5, "{:?}", e.out);
    }

    #[test]
    fn no_free_place_means_no_door() {
        assert!(one(&plot(), &[1], &Blocked(|_| true), &Open).is_none());
    }

    #[test]
    fn a_way_longer_than_forty_metres_is_refused() {
        assert!(one(&plot(), &[1], &Open, &Far(41.0)).is_none());
        assert!(one(&plot(), &[1], &Open, &Far(40.0)).is_some());
    }

    #[test]
    fn a_long_wall_gets_several_doors_sharing_the_homes() {
        let long = Plot { centre: Vec2::ZERO, yaw: 0.0, width: 30.0, depth: 8.0 };
        let homes: Vec<u32> = (0..6).collect();
        let doors = entrances(&long, 7, 0, &homes, Style::Wood, 0, &Open, &Open);
        assert!(doors.len() >= 2, "{}", doors.len());
        let shared: usize = doors.iter().map(|d| d.homes.len()).sum();
        assert_eq!(shared, 6, "every home goes through one door");
        for w in doors.windows(2) {
            assert!((w[0].at - w[1].at).length() >= APART - 1e-3);
        }
    }

    #[test]
    fn the_wall_that_has_a_way_is_taken_when_the_first_has_none() {
        // Only the left-hand side has a way: the right-hand wall is refused, and the front is taken with its door slid to the left.
        struct OnlyLeft;
        impl Way for OnlyLeft {
            fn route(&self, from: Vec2) -> Option<Route> {
                (from.x < 0.0).then_some(Route { metres: 3.0, node: 0, yard: Vec::new() })
            }
        }
        let e = one(&plot(), &[0], &Open, &OnlyLeft).unwrap();
        assert!(e.out.x.abs() < 0.5 && e.at.x < 0.0, "{:?} {:?}", e.at, e.out);
    }

    #[test]
    fn walls_turn_with_the_plot_and_a_building_number_starts_elsewhere() {
        // On a square plot every wall is as long as the next, so the building number picks the first.
        let square = Plot { centre: Vec2::ZERO, yaw: 0.0, width: 8.0, depth: 8.0 };
        let first: Vec<Vec2> = (0..4).map(|n| walls(&square, n)[0].out).collect();
        assert!(first.iter().enumerate().all(|(i, a)| first[..i].iter().all(|b| a != b)), "{first:?}");
        let a = walls(&plot(), 0);
        // The long front (10 m) comes before the sides (8 m).
        assert!(a[0].half >= a[3].half && a[0].half == 5.0, "{a:?}");
        for w in a {
            assert!((w.mid - plot().centre).dot(w.out) > 0.0, "the midpoint is on the outward side");
        }
    }
}
