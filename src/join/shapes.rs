//! What core draws for the other systems, with its one material: the things in the street that can break, the garages, loose parts,
//! spike strips, and the rings of the missions.

use super::{
    copter, lamplight,
    scenes::Moves,
    solids::{Asked, Block, Hidden},
};
use crate::{
    christmas_tree,
    citymesh::{self, PAVEMENT},
    export::CURB,
    look::*,
    stage::{Drawn, Patch, Stage},
};
use bevy::{
    camera::{
        primitives::Aabb,
        visibility::{NoAutoAabb, NoFrustumCulling, VisibilityRange},
    },
    light::NotShadowCaster,
    mesh::MeshTag,
    prelude::*,
};
use oc_contract::{Body, Filming, Phase, Town};
use oc_missions::wants::Rings;
use oc_police::{shapes, wants::SpikeStrip};
use oc_vehicles::wants::Debris;
use std::collections::HashMap;

/// A thing of the street, by its place in centimetres.
#[derive(Component)]
struct Thing(IVec2);

pub fn dress(stage: &Stage, meshes: &mut Assets<Mesh>, (mesh, bounds): (Mesh, Aabb)) -> Drawn {
    (Mesh3d(meshes.add(mesh)), MeshMaterial3d(stage.retro.clone()), bounds, NoAutoAabb)
}

/// The Christmas strings of a chunk: the wire and the dulled bulbs, hung on the last winter days (see `systems::christmas_lights`).
/// `strings` holds a box for each string of the chunk, so that the chunk is only taken down or put up where the camera cannot see any of them.
#[derive(Component)]
pub struct Christmas {
    pub strings: Vec<Aabb>,
}

/// The lit bulbs of a chunk's strings, on the chunk entity they belong to: shown from sunset to sunrise, and only while that chunk is hung.
#[derive(Component)]
pub struct ChristmasLit(pub Entity);

/// The solid parts of a Christmas tree: in the town's solids while the tree is up (see `systems::christmas_tree_solids`), out while it is
/// down. `up` is what the solids were last made to be.
#[derive(Component)]
pub struct TreeSolids {
    pub parts: Vec<(u64, crate::collide::Obb)>,
    pub up: bool,
}

/// The tiles of the shopping streets: the streets whose lanes lie in the `downtown` district of the city's graph. Their strings go up.
pub fn downtown_tiles(folder: &std::path::Path) -> std::collections::HashSet<String> {
    let text = std::fs::read_to_string(folder.join("graph.json")).unwrap_or_default();
    let graph: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
    graph["lanes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|lane| lane["district"] == "downtown")
        .filter_map(|lane| lane["tile"].as_str().map(str::to_string))
        .collect()
}

/// Lamps, bins, benches, hydrants and thin trees: each is an entity, so that a car can take it away.
fn street(
    mut commands: Commands,
    town: Res<Town>,
    stage: Res<Stage>,
    seasons: Res<oc_hud::settings::SeasonsOn>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut known: Local<HashMap<(String, i32, i32), Drawn>>,
    mut done: Local<bool>,
) {
    if std::mem::replace(&mut *done, true) {
        return;
    }
    let mut put = |drawn: Drawn, at: Transform, place: Vec2, detail: bool| {
        let tag = MeshTag::new(if detail { TAG_DETAIL } else { 0 });
        let patch = Patch { centre: place, detail, gone: false };
        commands.spawn((drawn, at, tag, patch, Thing(Hidden::key(place)), Visibility::Hidden));
    };
    // The Christmas strings: on the shopping streets and in the squares, and not at all with `OPENCITY_CHRISTMAS=0` (for the comparison).
    let strings_on = seasons.0 && !oc_platform::env::var("OPENCITY_CHRISTMAS").is_ok_and(|v| v == "0");
    let downtown = if strings_on { downtown_tiles(&town.folder) } else { Default::default() };
    let (mut strung, mut lit, mut bulbs) = (Vec::new(), Vec::new(), 0);
    for tile in &town.city.tiles {
        for l in &tile.lamps {
            let (foot, bulb) = (Vec2::new(l.x, l.z), Vec3::from(l.bulb));
            let out = Vec2::new(bulb.x, bulb.z) - foot;
            let round = |v: f32| (v * 20.0).round() as i32;
            let key = ("lamp".to_string(), round(out.length()), round(bulb.y));
            let drawn = known.entry(key).or_insert_with(|| dress(&stage, &mut meshes, citymesh::lamp(out.length(), bulb.y))).clone();
            let at = Transform::from_xyz(l.x, 0.0, l.z).with_rotation(Quat::from_rotation_y(out.x.atan2(out.y)));
            put(drawn, at, foot, false);
        }
        if strings_on {
            // Only the shopping streets are strung: the lamps of the other tiles stay plain.
            let shopping = downtown.contains(&tile.key);
            let lamps: Vec<(Vec3, Vec2)> =
                tile.lamps.iter().filter(|_| shopping).map(|l| (Vec3::from(l.bulb), Vec2::new(l.bulb[0] - l.x, l.bulb[2] - l.z))).collect();
            for made in citymesh::strings(&lamps) {
                bulbs += made.bulbs;
                let strings = made.strings;
                strung.push((dress(&stage, &mut meshes, made.hung), Christmas { strings }));
                lit.push(dress(&stage, &mut meshes, made.lit));
            }
        }
        for p in &tile.props {
            let key = (p.kind.clone(), 0, 0);
            if !known.contains_key(&key) {
                let Some(shape) = citymesh::prop(&p.kind) else { continue };
                known.insert(key.clone(), dress(&stage, &mut meshes, shape));
            }
            let at = Transform::from_xyz(p.x, p.y, p.z).with_rotation(Quat::from_rotation_y(p.yaw));
            put(known[&key].clone(), at, Vec2::new(p.x, p.z), true);
        }
        for t in tile.trees.iter().filter(|t| citymesh::is_thin(t)) {
            put(dress(&stage, &mut meshes, citymesh::thin_tree(t)), Transform::IDENTITY, Vec2::new(t.x, t.z), false);
        }
    }
    if strings_on {
        info!("christmas strings: {} chunks, {} bulbs, {} meshes added", strung.len(), bulbs, 2 * strung.len());
    }
    // One tree on each open place, hung with the strings: its solids come and go with it.
    let mut trees = Vec::new();
    if strings_on {
        for (i, at) in christmas_tree::PLACES.into_iter().enumerate() {
            info!("christmas tree at {:.1}, {:.1}", at.x, at.y);
            let (hung, lit, bounds) = christmas_tree::meshes(at);
            let parts =
                christmas_tree::solids(at).into_iter().enumerate().map(|(j, s)| (christmas_tree::KEY + (i * 8 + j) as u64, s)).collect();
            let tree = (dress(&stage, &mut meshes, hung), Christmas { strings: vec![bounds] }, TreeSolids { parts, up: false });
            trees.push((tree, dress(&stage, &mut meshes, lit)));
        }
    }
    // Strings do not cast shadows, and are not drawn past what can be made out from the street.
    let range = VisibilityRange { use_aabb: true, ..VisibilityRange::abrupt(0.0, 150.0) };
    for ((drawn, christmas), lit) in strung.into_iter().zip(lit) {
        let chunk = commands.spawn((drawn, Transform::IDENTITY, christmas, Visibility::Hidden, NotShadowCaster, range.clone())).id();
        commands.spawn((lit, Transform::IDENTITY, ChristmasLit(chunk), Visibility::Hidden, NotShadowCaster, range.clone()));
    }
    for ((drawn, christmas, solids), lit) in trees {
        let chunk =
            commands.spawn((drawn, Transform::IDENTITY, christmas, solids, Visibility::Hidden, NotShadowCaster, range.clone())).id();
        commands.spawn((lit, Transform::IDENTITY, ChristmasLit(chunk), Visibility::Hidden, NotShadowCaster, range.clone()));
    }
}

/// What lies broken is not drawn standing.
fn break_things(hidden: Res<Hidden>, mut things: Query<(&Thing, &mut Patch)>) {
    for (thing, mut patch) in &mut things {
        let gone = hidden.has(thing.0);
        if patch.gone != gone {
            patch.gone = gone;
        }
    }
}

/// The garages and their shutters, the hideouts, and what else is built of boxes.
fn blocks(
    mut commands: Commands,
    stage: Res<Stage>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut asked: Asked,
    mut built: Local<HashMap<String, Entity>>,
) {
    // A wreck is drawn from its own model; its boxes only stand in the way.
    for (key, blocks) in asked.read().into_iter().filter(|b| !b.0.ends_with("/wreck")) {
        if blocks.is_empty() {
            if let Some(e) = built.remove(&key) {
                commands.entity(e).try_despawn();
            }
            continue;
        }
        let mut out = Builder::default();
        let mut middle = Vec3::ZERO;
        for block in &blocks {
            let (side, top) = build_paint(block.colour, block.size, block.centre);
            out.cuboid(block.centre, block.size / 2.0, Mat3::from_rotation_y(block.yaw), 0x3f, side, top);
            middle += block.centre / blocks.len() as f32;
        }
        if key.contains("/garage/") {
            bills(&mut out, &blocks, middle);
        }
        floors(&mut out, &blocks);
        let entity = *built.entry(key).or_insert_with(|| commands.spawn((Transform::IDENTITY, Visibility::Hidden)).id());
        let patch = Patch { centre: Vec2::new(middle.x, middle.z), detail: false, gone: false };
        commands.entity(entity).try_insert((dress(&stage, &mut meshes, out.finish()), MeshTag::new(0), patch));
    }
}

/// The gang murals: one face on a corner's wall, stuck to it like a painting, its picture in a texture layer of its own. A new one
/// for the same key replaces the old, so a wall that changes hands is painted again.
fn murals(
    mut commands: Commands,
    stage: Res<Stage>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut new: MessageReader<oc_hideouts::wants::Mural>,
    mut built: Local<HashMap<String, Entity>>,
) {
    for m in new.read() {
        let mut out = Builder::default();
        let paint = Paint { colour: [255; 3], code: PLAIN, layer: gang_layer(m.holder), stuck: false }.stuck();
        let uvs = [Vec2::new(0.0, 1.0), Vec2::new(1.0, 1.0), Vec2::new(1.0, 0.0), Vec2::new(0.0, 0.0)];
        out.quad(m.corners, uvs, paint);
        let middle = m.corners.iter().sum::<Vec3>() / 4.0;
        let entity = *built.entry(m.key.clone()).or_insert_with(|| commands.spawn((Transform::IDENTITY, Visibility::Hidden)).id());
        let patch = Patch { centre: Vec2::new(middle.x, middle.z), detail: false, gone: false };
        commands.entity(entity).try_insert((dress(&stage, &mut meshes, out.finish()), MeshTag::new(0), patch));
    }
}

/// The paint of one box of a build, from the build's own palette and the city's materials: a house wall is the city's plaster or
/// brick, its glass is the city's glass, lit warm in seven windows in ten so that a house shows light at night, and its lamps glow.
fn build_paint(colour: u32, size: Vec3, at: Vec3) -> (Paint, Paint) {
    use oc_build::shape as s;
    let plain = |layer: Layer| Paint::new(colour, layer);
    match colour {
        c if citymesh::is_pane(c) => {
            let p = plain(Layer::Glass).code(if window_lit(at) { LIT_WARM } else { DARK_GLASS });
            (p, p)
        }
        s::WALL_C => (plain(Layer::Stucco), plain(Layer::Stucco)),
        s::BRICK_C | s::STONE_C | s::RIM_C => (plain(Layer::Block), plain(Layer::Block)),
        s::ROOF_C => (plain(Layer::Membrane), plain(Layer::Membrane)),
        s::PITCHED_C => (plain(Layer::RoofTile), plain(Layer::RoofTile)),
        s::FLOOR_C => (plain(Layer::Tiles), plain(Layer::Tiles)),
        s::WOOD_C | s::DOOR_C | s::PANEL_C | s::POST_C => (plain(Layer::Boards), plain(Layer::Boards)),
        s::CEIL_C => (plain(Layer::Plates), plain(Layer::Plates)),
        s::MIXER_C => (plain(Layer::Plain), plain(Layer::Plain)),
        s::LAMP_C => {
            let p = plain(Layer::Plain).code(LAMP);
            (p, p)
        }
        _ => {
            let layer = if size.max_element() > 2.0 { Layer::Concrete } else { Layer::Plain };
            (plain(layer), plain(layer))
        }
    }
}

/// Whether the window at `at` shows its light at night: a fixed pattern, so the same house lights the same windows each time.
fn window_lit(at: Vec3) -> bool {
    let cell = |v: f32| (v * 4.0).round() as i64;
    (cell(at.x) * 31 + cell(at.y) * 17 + cell(at.z) * 7).rem_euclid(10) >= 3
}

/// What stands on a block has the block's own ground for a floor, and that may be grass: under a low roof it is paved.
fn floors(out: &mut Builder, blocks: &[Block]) {
    let foot = |b: &Block| b.centre.y - b.size.y / 2.0 - CURB;
    if !blocks.iter().any(|b| foot(b).abs() < 0.05) {
        return;
    }
    for b in blocks.iter().filter(|b| b.size.y < 0.6 && b.size.x.min(b.size.z) > 2.0 && (2.0..5.5).contains(&foot(b))) {
        let axes = Mat3::from_rotation_y(b.yaw);
        let (x, z) = (axes.x_axis * b.size.x / 2.0, axes.z_axis * b.size.z / 2.0);
        let at = b.centre.with_y(CURB + 0.015);
        let corners = [at - x + z, at + x + z, at + x - z, at - x - z];
        // Counted over the whole city, so that a floor under two roofs is the same twice.
        out.quad(corners, corners.map(|p| Vec2::new(p.x, p.z) / TILE), Paint::new(PAVEMENT, Layer::Pavement));
    }
}

/// Bills and dirt on the outside of the blank walls of a lock-up: two flat pictures for every 1.3 m of wall at most, in its own mesh.
fn bills(out: &mut Builder, blocks: &[Block], middle: Vec3) {
    for b in blocks.iter().filter(|b| b.size.y > 2.0 && b.size.x.max(b.size.z) > 3.0) {
        let axes = Mat3::from_rotation_y(b.yaw);
        let (n, deep, long) = if b.size.x < b.size.z { (axes.x_axis, b.size.x, b.size.z) } else { (axes.z_axis, b.size.z, b.size.x) };
        let n = if n.dot(b.centre - middle) < 0.0 { -n } else { n };
        let along = Vec3::Y.cross(n);
        let foot = b.centre + n * deep / 2.0 - Vec3::Y * b.size.y / 2.0;
        // From the left end and up from the foot to a middle; how wide and high.
        let mut stick = |s: f32, y: f32, size: Vec2, off: f32, uvs: [Vec2; 4], layer: Layer| {
            let at = foot + along * (s - long / 2.0) + Vec3::Y * y + n * off;
            let (r, u) = (along * size.x / 2.0, Vec3::Y * size.y / 2.0);
            out.quad([at - r - u, at + r - u, at + r + u, at - r + u], uvs, Paint::new(0xffffff, layer).code(DECAL));
        };
        let slots = (long / 1.3) as i32;
        let place = (b.centre * 4.0).round().as_ivec3();
        let first = (chance(place.x, place.z, 1) * 15.99) as usize;
        for i in 0..slots {
            let roll = |k: i32| chance(place.x + i * 31, place.z, k);
            let s = (i as f32 + 0.5) * long / slots as f32;
            if roll(2) < 0.7 {
                stick(s, b.size.y - 0.75, Vec2::new(1.0, 1.5), 0.012, cell_uvs(cell::STREAK), Layer::Decal);
            }
            if roll(3) < 0.55 {
                // The same one twice, then another, as they are pasted.
                stick(s, 1.55 + 0.1 * roll(4), Vec2::new(1.02, 1.46), 0.02, cell_uvs((first + i as usize / 2 * 5) % 16), Layer::Poster);
            }
        }
    }
}

/// Parts that lie or fly about after something broke. Their owner moves and removes them.
fn debris(
    mut commands: Commands,
    stage: Res<Stage>,
    mut meshes: ResMut<Assets<Mesh>>,
    new: Query<(Entity, &Debris), Added<Debris>>,
    mut known: Local<HashMap<String, Drawn>>,
) {
    for (e, d) in &new {
        let drawn = known.entry(format!("{:?}", d.kind)).or_insert_with(|| {
            let mut out = Builder::default();
            for (at, half, colour) in d.kind.parts() {
                out.block(at, half * 2.0, Paint::new(colour, Layer::Plain));
            }
            dress(&stage, &mut meshes, out.finish())
        });
        commands.entity(e).try_insert((drawn.clone(), MeshTag::new(TAG_TINT | 0xff_ffff), Visibility::Visible, Moves));
    }
}

fn boxes(blocks: &[shapes::Block]) -> (Mesh, Aabb) {
    let mut out = Builder::default();
    for b in blocks {
        out.block(b.at, b.size, Paint { colour: b.colour, ..Paint::new(0, Layer::Plain) });
    }
    out.finish()
}

/// Police things that lie in the road.
fn police(
    mut commands: Commands,
    stage: Res<Stage>,
    mut meshes: ResMut<Assets<Mesh>>,
    new: Query<(Entity, &Body, &SpikeStrip), Added<SpikeStrip>>,
) {
    for (e, body, strip) in &new {
        let place = Transform::from_translation(body.at).with_rotation(Quat::from_rotation_y(body.yaw));
        let drawn = dress(&stage, &mut meshes, boxes(&strip.shape));
        commands.entity(e).try_insert((drawn, MeshTag::new(TAG_TINT | 0xff_ffff), place, Visibility::Visible));
    }
}

/// Where missions start and lead to: low rings of light on the ground. None in a sequence, not even while it flies back to the player.
fn rings(
    mut commands: Commands,
    stage: Res<Stage>,
    (rings, filming): (Res<Rings>, Option<Res<Filming>>),
    mut meshes: ResMut<Assets<Mesh>>,
    mut pool: Local<Vec<Entity>>,
    mut drawn: Query<(&mut Transform, &mut MeshTag, &mut Visibility)>,
) {
    let films = filming.is_some_and(|f| f.on);
    if pool.is_empty() && rings.0.is_empty() {
        return;
    }
    if pool.len() < rings.0.len() {
        let ring = dress(&stage, &mut meshes, ring_mesh());
        for _ in pool.len()..rings.0.len() {
            let parts = (ring.clone(), NoFrustumCulling, MeshTag::new(TAG_TINT), Transform::IDENTITY, Visibility::Hidden, Moves);
            pool.push(commands.spawn(parts).id());
        }
        return;
    }
    for (i, e) in pool.iter().enumerate() {
        let Ok((mut at, mut tag, mut visible)) = drawn.get_mut(*e) else { continue };
        let Some(r) = rings.0.get(i).filter(|_| !films) else {
            visible.set_if_neq(Visibility::Hidden);
            continue;
        };
        at.set_if_neq(Transform::from_translation(r.at).with_scale(Vec3::new(r.radius, 1.0, r.radius)));
        tag.set_if_neq(MeshTag::new(TAG_TINT | r.colour & 0xff_ffff));
        visible.set_if_neq(Visibility::Visible);
    }
}

/// A band of radius 1, seen from both sides, with a broader one flat on the ground.
pub(super) fn ring_mesh() -> (Mesh, Aabb) {
    const SIDES: usize = 20;
    let mut out = Builder::default();
    let white = Paint::new(0xffffff, Layer::Plain);
    let at = |i: usize, r: f32, y: f32| {
        let a = i as f32 / SIDES as f32 * std::f32::consts::TAU;
        Vec3::new(a.sin() * r, y, a.cos() * r)
    };
    let uv = [Vec2::ZERO; 4];
    for i in 0..SIDES {
        let j = i + 1;
        let band = [at(i, 1.0, 0.05), at(j, 1.0, 0.05), at(j, 1.0, 0.45), at(i, 1.0, 0.45)];
        out.quad(band, uv, white);
        out.quad([band[1], band[0], band[3], band[2]], uv, white);
        out.quad([at(i, 1.0, 0.05), at(j, 1.0, 0.05), at(j, 0.88, 0.05), at(i, 0.88, 0.05)], uv, white);
    }
    out.finish()
}

pub struct ShapesPlugin;

impl Plugin for ShapesPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (
                street,
                break_things.run_if(resource_exists_and_changed::<Hidden>),
                blocks,
                murals,
                debris,
                police,
                (copter::pad, (copter::draw, copter::shine).chain()),
                (
                    lamplight::hang,
                    lamplight::go_out
                        .run_if(resource_exists_and_changed::<Hidden>.or_else(resource_exists_and_changed::<crate::hacking::Blackout>)),
                    lamplight::shine,
                )
                    .chain()
                    .after(oc_sky::plugin::Lit),
                rings.run_if(resource_exists::<Rings>),
            )
                .in_set(Phase::Show)
                .run_if(resource_exists::<Stage>.and_then(resource_exists::<Town>)),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ring_faces_up_and_out() {
        let (_, bounds) = ring_mesh();
        assert!((bounds.half_extents.x - 1.0).abs() < 0.02 && bounds.half_extents.y < 0.3);
    }

    #[test]
    fn a_house_on_a_block_has_a_floor_under_its_roof() {
        let block = |y: f32, size: Vec3| Block { centre: Vec3::new(5.0, y, 3.0), size, yaw: 0.0, colour: 0x9e998f, solid: true };
        let (wall, roof) = (block(CURB + 1.5, Vec3::new(0.2, 3.0, 6.0)), block(CURB + 3.1, Vec3::new(6.0, 0.2, 8.0)));
        let laid = |blocks: &[Block]| {
            let mut out = Builder::default();
            floors(&mut out, blocks);
            (out.triangles(), out)
        };
        let (triangles, out) = laid(&[wall, roof]);
        assert_eq!(triangles, 2);
        let (mesh, bounds) = out.finish();
        assert!(Vec3::from(bounds.center).abs_diff_eq(Vec3::new(5.0, CURB + 0.015, 3.0), 1e-3));
        assert!((bounds.half_extents.x - 3.0).abs() < 0.02 && (bounds.half_extents.z - 4.0).abs() < 0.02);
        let Some(bevy::mesh::VertexAttributeValues::Snorm8x4(normal)) = mesh.attribute(NORMAL_LAYER) else { panic!() };
        assert!(normal.iter().all(|n| n[1] == 127 && n[3] as u8 == Layer::Pavement as u8), "it faces up");
        // A shelf, a floor high up, and what stands on the sand or on a roof have none.
        assert_eq!(laid(&[wall, block(CURB + 1.0, Vec3::new(6.0, 0.2, 8.0)), block(20.0, Vec3::new(6.0, 0.2, 8.0))]).0, 0);
        assert_eq!(laid(&[block(1.5, Vec3::new(0.2, 3.0, 6.0)), roof]).0, 0);
    }

    #[test]
    fn bills_hang_on_the_outside_of_a_lock_up_and_nowhere_else() {
        // Three walls round a floor, open to -z, and a roof.
        let block =
            |x: f32, y: f32, z: f32, size: Vec3| Block { centre: Vec3::new(x, y, z), size, yaw: 0.0, colour: 0x9e998f, solid: true };
        let walls = [
            block(-3.0, 1.5, 3.0, Vec3::new(0.2, 3.0, 6.0)),
            block(3.0, 1.5, 3.0, Vec3::new(0.2, 3.0, 6.0)),
            block(0.0, 1.5, 6.0, Vec3::new(5.8, 3.0, 0.2)),
            block(0.0, 3.1, 3.0, Vec3::new(6.2, 0.2, 6.2)),
        ];
        let drawn = |walls: &[Block]| {
            let mut out = Builder::default();
            bills(&mut out, walls, Vec3::new(0.0, 2.3, 3.75));
            (out.triangles(), out.finish().1)
        };
        for (i, wall) in walls[..3].iter().enumerate() {
            let (triangles, bounds) = drawn(std::slice::from_ref(wall));
            assert!((4..=4 * 4).contains(&triangles), "{triangles} on wall {i}");
            let (low, high) = (Vec3::from(bounds.min()), Vec3::from(bounds.max()));
            assert!(low.y > 0.1 && high.y <= 3.001, "{low} {high}");
            // All of them lie flat before its outer face.
            let (near, far) = [(-high.x, -low.x), (low.x, high.x), (low.z, high.z)][i];
            let face = [3.1, 3.1, 6.1][i];
            assert!(near > face + 0.005 && far < face + 0.03, "wall {i}: {near} to {far}");
        }
        assert_eq!(drawn(&walls[3..]).0, 0, "none on the roof");
    }
}

#[cfg(test)]
mod build_paint_tests {
    use super::*;
    use oc_build::shape as s;

    #[test]
    fn a_house_is_painted_in_the_citys_own_materials() {
        let at = Vec3::new(1.0, 1.0, 1.0);
        let big = Vec3::new(4.0, 2.7, 4.0);
        assert_eq!(build_paint(s::WALL_C, big, at).0.layer, Layer::Stucco as u8);
        assert_eq!(build_paint(s::BRICK_C, big, at).0.layer, Layer::Block as u8);
        assert_eq!(build_paint(s::PITCHED_C, big, at).1.layer, Layer::RoofTile as u8);
        assert_eq!(build_paint(s::FLOOR_C, big, at).1.layer, Layer::Tiles as u8);
        assert_eq!(build_paint(s::WOOD_C, big, at).0.layer, Layer::Boards as u8);
        assert_eq!(build_paint(s::CEIL_C, big, at).0.layer, Layer::Plates as u8);
        assert_eq!(build_paint(s::MIXER_C, big, at).0.layer, Layer::Plain as u8);
    }

    #[test]
    fn glass_is_city_glass_and_lamps_glow() {
        let at = Vec3::new(1.0, 1.0, 1.0);
        let (glass, _) = build_paint(s::GLASS_C, Vec3::new(1.0, 1.2, 0.1), at);
        assert_eq!(glass.layer, Layer::Glass as u8);
        assert!(glass.code == LIT_WARM || glass.code == DARK_GLASS);
        assert_eq!(build_paint(s::LAMP_C, Vec3::splat(0.1), at).0.code, LAMP);
    }

    #[test]
    fn about_seven_windows_in_ten_are_lit() {
        let lit = (0..100).filter(|i| window_lit(Vec3::new(*i as f32 * 0.25, 1.5, (*i % 7) as f32 * 0.25))).count();
        assert!((55..=85).contains(&lit), "lit windows: {lit}");
    }
}

#[cfg(test)]
mod christmas_places_tests {
    use super::downtown_tiles;

    #[test]
    fn only_the_shopping_tiles_are_strung() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/city");
        if !dir.join("graph.json").exists() {
            return;
        }
        let shopping = downtown_tiles(&dir);
        assert!(shopping.contains("0_0"), "the Wren plaza's tile is a shopping street");
        assert!(!shopping.contains("1_-2"), "a suburb street has no strings");
        assert!(shopping.len() < 60, "far fewer tiles than the whole city: {}", shopping.len());
    }
}
