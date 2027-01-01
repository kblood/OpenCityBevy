//! A Christmas tree on each of two open places where people walk: nine metres high, with bulbs and a star. It is hung on the last three
//! winter days, like the strings, and the same rules hold for it: its bulbs are lit from sunset to sunrise, it goes up or down only out
//! of the camera's view, and its bulbs go dark with their block when a hacker puts its lamps out. Its trunk and tiers are solid while it
//! stands, so that nobody walks through it and a car stops against it. It does not go up while a person or a car is within 3 m of it.
//!
//! The places are [`PLACES`]. A place must pass [`refusal`]: off every lane and parking bay, off the pavement lines, away from the
//! junctions, clear of whatever stands, and within reach of the pavement, so that people walk past it.

use crate::{
    collide::{Kind, Obb},
    export::{City, SOLID},
    look::{Builder, Layer, Paint, STRING_BULB},
};
use bevy::{
    camera::primitives::Aabb,
    math::{Mat3, Vec2, Vec3},
    prelude::Mesh,
};

/// The first key of a tree's solid parts in the town's solids; a tree takes `KEY` and the next seven.
pub const KEY: u64 = 0x5EA5_0000_0000;
/// The top of the star, in metres.
pub const HEIGHT: f32 = 9.0;
/// Metres round a tree's foot that nothing standing may be in.
pub const CLEAR: f32 = 4.0;
/// How near a person or a car may be before the tree waits, in metres.
pub const WAIT: f32 = 3.0;
/// The open places: the Wren plaza of the main town (its `plaza-centre` walk anchor), and an open corner of Harrow Point beside the
/// pavement at its south-east end.
pub const PLACES: [Vec2; 2] = [Vec2::new(72.97, 90.79), Vec2::new(2606.0, 348.0)];

const BARK: u32 = 0x4a3020;
const GREEN: u32 = 0x1f6b35;
const GOLD: u32 = 0xffd45a;
const BULB_COLOURS: [u32; 5] = [0xfff1c1, 0xff3b30, 0x34c759, 0x3a7bff, 0xffb020];
/// Bulbs on each tier.
const BULBS: usize = 12;

/// The tiers, from the bottom: foot height, radius at the foot, radius at the top, height, sides and turn.
const TIERS: [(f32, f32, f32, f32, usize, f32); 4] =
    [(0.8, 2.0, 1.25, 2.6, 10, 0.0), (2.9, 1.6, 0.95, 2.5, 10, 0.2), (5.1, 1.2, 0.5, 2.4, 10, 0.4), (7.2, 0.7, 0.05, 1.6, 8, 0.0)];

/// Why a tree may not stand at `at`, or `None` when it may: the rule the places are checked against, read from the city's graph
/// (`graph.json`: lanes, parking, pavement, junctions), from the walk anchors (`anchors.json`: where people are sent to walk) and from
/// what stands in the tiles.
pub fn refusal(at: Vec2, city: &City, graph: &serde_json::Value, walk_anchors: &[Vec2]) -> Option<String> {
    for lane in graph["lanes"].as_array().into_iter().flatten() {
        let width = lane["width"].as_f64().unwrap_or(3.0) as f32;
        let d = line_distance(at, &polyline(&lane["path"])) - width / 2.0;
        if d < 3.0 {
            return Some(format!("{:.1} m from a lane", d.max(0.0)));
        }
    }
    for bay in graph["parking"].as_array().into_iter().flatten() {
        let width = bay["width"].as_f64().unwrap_or(2.4) as f32;
        let d = line_distance(at, &polyline(&bay["points"])) - width / 2.0;
        if d < 3.0 {
            return Some(format!("{:.1} m from a parking bay", d.max(0.0)));
        }
    }
    // Pavement lines: the sidewalks, and the walk edges (crossings included). Most walk edges carry only their two nodes, whose ids
    // are `w:x:z`.
    let mut nearest = f32::MAX;
    for link in graph["sidewalks"].as_array().into_iter().flatten() {
        let width = link["width"].as_f64().unwrap_or(3.0) as f32;
        let d = line_distance(at, &polyline(&link["points"]));
        if d < width / 2.0 + 1.0 {
            return Some(format!("{d:.1} m from a pavement line"));
        }
        nearest = nearest.min(d);
    }
    for edge in graph["walk"]["edges"].as_array().into_iter().flatten() {
        let points = match edge.get("points") {
            Some(points) => polyline(points),
            None => edge["a"].as_str().into_iter().chain(edge["b"].as_str()).filter_map(node_point).collect(),
        };
        let d = line_distance(at, &points);
        // A pavement or a crossing is about 3 m wide: the tree stands clear of its middle.
        if d < 2.5 {
            return Some(format!("{d:.1} m from a walk line"));
        }
        nearest = nearest.min(d);
    }
    if nearest > 10.0 && !walk_anchors.iter().any(|a| a.distance(at) < 0.5) {
        return Some(format!("{nearest:.1} m from the pavement, and no walk anchor"));
    }
    for junction in graph["intersections"].as_array().into_iter().flatten() {
        let d = at.distance(point(junction).unwrap_or(Vec2::splat(f32::MAX)));
        if d < 10.0 {
            return Some(format!("{d:.1} m from a junction"));
        }
    }
    for tile in &city.tiles {
        for b in tile.boxes.iter().filter(|b| b.flags & SOLID != 0) {
            let d = footprint_distance(at, b);
            if d < CLEAR {
                return Some(format!("{d:.1} m from a building"));
            }
        }
        let standing = tile
            .lamps
            .iter()
            .map(|l| (l.x, l.z))
            .chain(tile.signal_poles.iter().map(|p| (p.x, p.z)))
            .chain(tile.trees.iter().map(|t| (t.x, t.z)))
            .chain(tile.props.iter().map(|p| (p.x, p.z)));
        for (x, z) in standing {
            let d = at.distance(Vec2::new(x, z));
            if d < CLEAR {
                return Some(format!("{d:.1} m from something standing"));
            }
        }
    }
    None
}

/// Whether a person or a car stands so near a tree standing at `bounds` (its box on the ground) that it must wait: within [`WAIT`] metres
/// of that box.
pub fn crowded(point: Vec2, bounds: &Aabb) -> bool {
    let (min, max) = (bounds.min(), bounds.max());
    let dx = (min.x - point.x).max(point.x - max.x).max(0.0);
    let dz = (min.z - point.y).max(point.y - max.z).max(0.0);
    Vec2::new(dx, dz).length() < WAIT
}

/// The distance from a point to a box's footprint on the ground (its yaw turns the rectangle; negative inside it).
fn footprint_distance(at: Vec2, b: &crate::export::BoxRow) -> f32 {
    let (s, c) = b.yaw.sin_cos();
    let (dx, dz) = (at.x - b.centre[0], at.y - b.centre[2]);
    // The point in the box's own frame: the inverse of the yaw the box is drawn with.
    let (lx, lz) = (c * dx - s * dz, s * dx + c * dz);
    let (ox, oz) = (lx.abs() - b.size[0] / 2.0, lz.abs() - b.size[2] / 2.0);
    if ox <= 0.0 && oz <= 0.0 { ox.max(oz) } else { Vec2::new(ox.max(0.0), oz.max(0.0)).length() }
}

fn point(v: &serde_json::Value) -> Option<Vec2> {
    match v.as_array() {
        Some(a) => Some(Vec2::new(a.first()?.as_f64()? as f32, a.get(1)?.as_f64()? as f32)),
        None => Some(Vec2::new(v["x"].as_f64()? as f32, v["z"].as_f64()? as f32)),
    }
}

/// The place of a walk node, whose id is `w:x:z`.
fn node_point(id: &str) -> Option<Vec2> {
    let mut parts = id.split(':').skip(1);
    Some(Vec2::new(parts.next()?.parse().ok()?, parts.next()?.parse().ok()?))
}

fn polyline(v: &serde_json::Value) -> Vec<Vec2> {
    v.as_array().into_iter().flatten().filter_map(point).collect()
}

fn line_distance(p: Vec2, points: &[Vec2]) -> f32 {
    match points {
        [] => f32::MAX,
        [one] => p.distance(*one),
        _ => points.windows(2).map(|w| segment_distance(p, w[0], w[1])).fold(f32::MAX, f32::min),
    }
}

fn segment_distance(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared().max(1e-9)).clamp(0.0, 1.0);
    (a + ab * t).distance(p)
}

/// The meshes of a tree standing at `at`, in the world: the hung one (the tree, its dulled bulbs and the dull star), the lit one (the
/// bulbs and the star in the glow paint of the strings), and the box that holds both, for the camera.
pub fn meshes(at: Vec2) -> ((Mesh, Aabb), (Mesh, Aabb), Aabb) {
    let foot = Vec3::new(at.x, 0.0, at.y);
    let bark = Paint::new(BARK, Layer::Plain);
    let green = Paint::new(GREEN, Layer::Plain);
    let (mut hung, mut lit) = (Builder::default(), Builder::default());
    hung.cone(foot, 0.14, 0.1, 1.0, 6, 0.0, bark, true);
    let mut bulbs = 0;
    for (y, r0, r1, h, sides, turn) in TIERS {
        hung.cone(foot + Vec3::Y * y, r0, r1, h, sides, turn, green, true);
        // Bulbs on the slope, a ring on each tier, the colours in turn.
        let radius = (r0 + r1) / 2.0 + 0.08;
        for k in 0..BULBS {
            let a = (k as f32 + bulbs as f32 * 0.37) / BULBS as f32 * std::f32::consts::TAU;
            let at = foot + Vec3::new(a.sin() * radius, y + h * 0.45, a.cos() * radius);
            let colour = BULB_COLOURS[bulbs % BULB_COLOURS.len()];
            let dull = Paint::new(dulled(colour), Layer::Plain);
            let glow = Paint::new(colour, Layer::Plain).code(STRING_BULB);
            hung.cuboid(at, Vec3::splat(0.12), Mat3::IDENTITY, 0x3f, dull, dull);
            lit.cuboid(at, Vec3::splat(0.14), Mat3::IDENTITY, 0x3f, glow, glow);
            bulbs += 1;
        }
    }
    let star_foot = foot + Vec3::Y * (HEIGHT - 0.2);
    // The star is gold by day as well, not dimmed: it is the one thing on the tree that should read as gold from the street.
    let gold = Paint::new(GOLD, Layer::Plain);
    hung.cone(star_foot, 0.36, 0.04, 0.5, 5, 0.0, gold, true);
    let glow = Paint::new(GOLD, Layer::Plain).code(STRING_BULB);
    lit.cuboid(star_foot + Vec3::Y * 0.2, Vec3::splat(0.22), Mat3::IDENTITY, 0x3f, glow, glow);
    let hung = hung.finish();
    let lit = lit.finish();
    let bounds = Aabb::from_min_max(foot - Vec3::new(2.2, 0.0, 2.2), foot + Vec3::new(2.2, HEIGHT + 0.5, 2.2));
    (hung, lit, bounds)
}

/// The solid parts of a tree standing at `at`: the trunk and one box in each tier. A car stops against them, and nobody walks through.
pub fn solids(at: Vec2) -> Vec<Obb> {
    let mut out = vec![Obb::new(Vec3::new(at.x, 0.5, at.y), Vec3::new(0.6, 1.0, 0.6), 0.0, 0.0, Kind::Solid)];
    for (y, r0, _, h, _, _) in TIERS {
        out.push(Obb::new(Vec3::new(at.x, y + h / 2.0, at.y), Vec3::new(1.4 * r0, h, 1.4 * r0), 0.0, 0.0, Kind::Solid));
    }
    out
}

/// The same colour as the dull bulbs of the strings: 55% of each channel.
fn dulled(hex: u32) -> u32 {
    let part = |shift: u32| ((hex >> shift) & 0xff) * 55 / 100;
    part(16) << 16 | part(8) << 8 | part(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::collide::World;

    /// The city, its graph and its walk anchors, when the city is in the worktree.
    fn town() -> Option<(City, serde_json::Value, Vec<Vec2>)> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/city");
        if !dir.join("layout.json").exists() {
            return None;
        }
        let graph = serde_json::from_str(&std::fs::read_to_string(dir.join("graph.json")).ok()?).ok()?;
        let anchors: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(dir.join("anchors.json")).ok()?).ok()?;
        let walk = anchors["anchors"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|a| a["kind"] == "walk")
            .filter_map(|a| Some(Vec2::new(a["position"][0].as_f64()? as f32, a["position"][2].as_f64()? as f32)))
            .collect();
        Some((City::read(&dir).ok()?, graph, walk))
    }

    #[test]
    fn the_places_are_open_ground_where_people_walk() {
        let Some((city, graph, walk)) = town() else { return };
        let refused: Vec<String> =
            PLACES.iter().filter_map(|&at| refusal(at, &city, &graph, &walk).map(|why| format!("{at:?}: {why}"))).collect();
        assert!(refused.is_empty(), "places refused: {refused:#?}");
    }

    #[test]
    fn the_road_junctions_of_the_squares_are_refused() {
        let Some((city, graph, walk)) = town() else { return };
        for at in [Vec2::ZERO, Vec2::new(2304.0, 0.0)] {
            assert!(refusal(at, &city, &graph, &walk).is_some(), "{at:?} is a junction, not a place for a tree");
        }
    }

    #[test]
    fn a_tree_waits_while_someone_is_within_three_metres() {
        let at = Vec2::new(3.0, 4.0);
        let bounds = meshes(at).2;
        assert!(crowded(at + Vec2::new(4.0, 0.0), &bounds), "a walker 1.8 m off the box waits the tree");
        assert!(!crowded(at + Vec2::new(8.0, 0.0), &bounds), "a walker 5.8 m off the box does not");
    }

    #[test]
    fn the_solid_parts_stop_a_walker_and_leave_the_pavement_open() {
        let at = Vec2::new(10.0, -5.0);
        let world = World::from_boxes(solids(at));
        let blocked = |p: Vec2| !world.has_room(p, 0.3, 0.2, 1.5);
        assert!(blocked(at + Vec2::new(0.4, 0.0)), "the trunk stops a walker");
        assert!(blocked(at + Vec2::new(1.2, 0.0)), "the lowest tier stops a walker");
        assert!(!blocked(at + Vec2::new(4.0, 0.0)), "three metres out a walker is free");
    }

    #[test]
    fn the_tree_is_nine_metres_and_its_lit_bulbs_carry_the_string_code() {
        let ((_, hung), (_, lit), bounds) = meshes(Vec2::new(3.0, 4.0));
        assert!(bounds.max().y >= HEIGHT && bounds.max().y < HEIGHT + 1.0);
        // The tree itself is the whole height; the lit bulbs and the star reach from the second tier to the top.
        assert!(hung.half_extents.y > 4.0, "the tree is tall: {}", hung.half_extents.y);
        assert!(lit.half_extents.y > 3.0 && lit.half_extents.y < hung.half_extents.y + 0.5, "lit bulbs are on the tree");
        assert!(bounds.min().x < 3.0 && bounds.max().x > 3.0);
    }
}
