//! A Christmas tree in the middle of each of the two squares of the town: nine metres high, with bulbs and a star. It is hung on the last
//! three winter days, like the strings, and the same rules hold for it: its bulbs are lit from sunset to sunrise, it goes up or down only
//! out of the camera's view, and its bulbs go dark with their block when a hacker puts its lamps out. Its trunk and tiers are solid while
//! it stands, so that nobody walks through it and a car stops against it.
//!
//! The place is the first place near the middle of a square where nothing stands within [`CLEAR`] metres: no lamp, signal pole, tree,
//! prop or solid box.

use crate::{
    citymesh::{SQUARES, Square},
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
/// Metres round a tree's foot that nothing else may stand in.
pub const CLEAR: f32 = 4.0;
/// How far from the middle of a square the tree may stand.
const SEARCH: f32 = 30.0;

const BARK: u32 = 0x4a3020;
const GREEN: u32 = 0x1f6b35;
const GOLD: u32 = 0xffd45a;
const BULB_COLOURS: [u32; 5] = [0xfff1c1, 0xff3b30, 0x34c759, 0x3a7bff, 0xffb020];

/// The tiers, from the bottom: foot height, radius at the foot, radius at the top, height, sides and turn.
const TIERS: [(f32, f32, f32, f32, usize, f32); 4] =
    [(0.8, 2.0, 1.25, 2.6, 10, 0.0), (2.9, 1.6, 0.95, 2.5, 10, 0.2), (5.1, 1.2, 0.5, 2.4, 10, 0.4), (7.2, 0.7, 0.05, 1.6, 8, 0.0)];

/// Where the trees stand: one per square, the nearest clear place to its middle. Squares with no clear place have none.
pub fn spots(city: &City) -> Vec<Vec2> {
    let obstacles = obstacles(city);
    SQUARES.iter().filter_map(|sq| spot(sq, &obstacles)).collect()
}

/// Places where something stands, as a centre and a radius that the tree must keep clear of.
fn obstacles(city: &City) -> Vec<(Vec2, f32)> {
    let mut out = Vec::new();
    for tile in &city.tiles {
        for b in tile.boxes.iter().filter(|b| b.flags & SOLID != 0) {
            let half = Vec2::new(b.size[0], b.size[2]).length() / 2.0;
            out.push((Vec2::new(b.centre[0], b.centre[2]), half));
        }
        out.extend(tile.lamps.iter().map(|l| (Vec2::new(l.x, l.z), 0.0)));
        out.extend(tile.signal_poles.iter().map(|p| (Vec2::new(p.x, p.z), 0.0)));
        out.extend(tile.trees.iter().map(|t| (Vec2::new(t.x, t.z), 0.0)));
        out.extend(tile.props.iter().map(|p| (Vec2::new(p.x, p.z), 0.0)));
    }
    out
}

/// The clear place nearest to the middle of a square, looking one metre at a time out to [`SEARCH`].
fn spot(sq: &Square, obstacles: &[(Vec2, f32)]) -> Option<Vec2> {
    let mut best: Option<(f32, Vec2)> = None;
    let steps = SEARCH as i32;
    for dx in -steps..=steps {
        for dz in -steps..=steps {
            let p = sq.centre + Vec2::new(dx as f32, dz as f32);
            let d = p.distance(sq.centre);
            if d > SEARCH || sq.distance(p) > 0.0 || best.is_some_and(|(b, _)| b <= d) {
                continue;
            }
            let clear = obstacles.iter().all(|(at, reach)| at.distance(p) > CLEAR + reach);
            if clear {
                best = Some((d, p));
            }
        }
    }
    best.map(|(_, p)| p)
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
        // Bulbs on the slope, a ring of six on each tier, the colours in turn.
        let radius = (r0 + r1) / 2.0 + 0.06;
        for k in 0..6 {
            let a = (k as f32 + bulbs as f32 * 0.37) / 6.0 * std::f32::consts::TAU;
            let at = foot + Vec3::new(a.sin() * radius, y + h * 0.45, a.cos() * radius);
            let colour = BULB_COLOURS[bulbs % BULB_COLOURS.len()];
            let dull = Paint::new(dulled(colour), Layer::Plain);
            let glow = Paint::new(colour, Layer::Plain).code(STRING_BULB);
            hung.cuboid(at, Vec3::splat(0.07), Mat3::IDENTITY, 0x3f, dull, dull);
            lit.cuboid(at, Vec3::splat(0.09), Mat3::IDENTITY, 0x3f, glow, glow);
            bulbs += 1;
        }
    }
    let star_foot = foot + Vec3::Y * (HEIGHT - 0.2);
    let dull = Paint::new(dulled(GOLD), Layer::Plain);
    hung.cone(star_foot, 0.2, 0.02, 0.3, 5, 0.0, dull, true);
    let glow = Paint::new(GOLD, Layer::Plain).code(STRING_BULB);
    lit.cuboid(star_foot + Vec3::Y * 0.1, Vec3::splat(0.12), Mat3::IDENTITY, 0x3f, glow, glow);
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

    fn city() -> Option<City> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/city");
        dir.join("layout.json").exists().then(|| City::read(&dir).ok()).flatten()
    }

    #[test]
    fn a_tree_stands_clear_in_each_square() {
        let Some(city) = city() else { return };
        let spots = spots(&city);
        assert_eq!(spots.len(), SQUARES.len(), "a tree for each square");
        let obstacles = obstacles(&city);
        for (sq, at) in SQUARES.iter().zip(&spots) {
            assert!(sq.distance(*at) == 0.0 && at.distance(sq.centre) <= SEARCH, "{at:?} is in its square");
            assert!(obstacles.iter().all(|(o, r)| o.distance(*at) > CLEAR + r), "{at:?} is clear");
        }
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
