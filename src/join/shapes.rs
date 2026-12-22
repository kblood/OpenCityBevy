//! What core draws for the other systems, with its one material: the things in the street that can break, the garages, loose parts,
//! the police helicopter and spike strips, and the rings of the missions.

use super::solids::Hidden;
use crate::{
    citymesh,
    look::*,
    stage::{Drawn, Patch, Stage},
};
use bevy::{
    camera::{
        primitives::Aabb,
        visibility::{NoAutoAabb, NoFrustumCulling},
    },
    mesh::MeshTag,
    prelude::*,
};
use oc_contract::{Body, Clock, Phase, Town};
use oc_missions::wants::Rings;
use oc_police::{
    shapes,
    wants::{Helicopter, SpikeStrip},
};
use oc_vehicles::wants::Debris;
use std::collections::HashMap;

/// A thing of the street, by its place in centimetres.
#[derive(Component)]
struct Thing(IVec2);

fn dress(stage: &Stage, meshes: &mut Assets<Mesh>, (mesh, bounds): (Mesh, Aabb)) -> Drawn {
    (Mesh3d(meshes.add(mesh)), MeshMaterial3d(stage.retro.clone()), bounds, NoAutoAabb)
}

/// Lamps, bins, benches, hydrants and thin trees: each is an entity, so that a car can take it away.
fn street(
    mut commands: Commands,
    town: Res<Town>,
    stage: Res<Stage>,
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
}

/// How far the middle of a solid may be from the thing it stands for, in centimetres.
const NEAR: i32 = 35;

/// What lies broken is not drawn standing.
fn break_things(hidden: Res<Hidden>, mut things: Query<(&Thing, &mut Patch)>) {
    for (thing, mut patch) in &mut things {
        let gone = hidden.0.iter().any(|at| at.distance_squared(thing.0) < NEAR * NEAR);
        if patch.gone != gone {
            patch.gone = gone;
        }
    }
}

/// The garages, their shutters, and what else the economy builds.
fn blocks(
    mut commands: Commands,
    stage: Res<Stage>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut asked: MessageReader<oc_economy::wants::Blocks>,
    mut built: Local<HashMap<String, Entity>>,
) {
    for b in asked.read() {
        if b.blocks.is_empty() {
            if let Some(e) = built.remove(&b.key) {
                commands.entity(e).try_despawn();
            }
            continue;
        }
        let mut out = Builder::default();
        let mut middle = Vec3::ZERO;
        for block in &b.blocks {
            let layer = if block.size.max_element() > 2.0 { Layer::Concrete } else { Layer::Plain };
            let paint = Paint::new(block.colour, layer);
            out.cuboid(block.centre, block.size / 2.0, Mat3::from_rotation_y(block.yaw), 0x3f, paint, paint);
            middle += block.centre / b.blocks.len() as f32;
        }
        let entity = *built.entry(b.key.clone()).or_insert_with(|| commands.spawn((Transform::IDENTITY, Visibility::Hidden)).id());
        let patch = Patch { centre: Vec2::new(middle.x, middle.z), detail: false, gone: false };
        commands.entity(entity).insert((dress(&stage, &mut meshes, out.finish()), MeshTag::new(0), patch));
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
        commands.entity(e).try_insert((drawn.clone(), MeshTag::new(TAG_TINT | 0xff_ffff), Visibility::Visible));
    }
}

fn boxes(blocks: &[shapes::Block]) -> (Mesh, Aabb) {
    let mut out = Builder::default();
    for b in blocks {
        out.block(b.at, b.size, Paint { colour: b.colour, ..Paint::new(0, Layer::Plain) });
    }
    out.finish()
}

/// The turning parts of a helicopter: the big rotor, or the small one at the tail.
#[derive(Component)]
struct Rotor {
    tail: bool,
}

/// Police things that only have a `Body`.
fn police(
    mut commands: Commands,
    stage: Res<Stage>,
    clock: Res<Clock>,
    mut meshes: ResMut<Assets<Mesh>>,
    new: Query<(Entity, &Body, Option<&SpikeStrip>), Or<(Added<Helicopter>, Added<SpikeStrip>)>>,
    mut moving: Query<(&Body, &mut Transform), (With<Helicopter>, Without<Rotor>)>,
    mut rotors: Query<(&Rotor, &mut Transform), Without<Helicopter>>,
) {
    let place = |b: &Body| Transform::from_translation(b.at).with_rotation(Quat::from_rotation_y(b.yaw));
    let tag = || MeshTag::new(TAG_TINT | 0xff_ffff);
    for (e, body, strip) in &new {
        let hull = dress(&stage, &mut meshes, boxes(strip.map_or(&shapes::HELICOPTER[..], |s| &s.shape)));
        commands.entity(e).try_insert((hull, tag(), place(body), Visibility::Visible));
        if strip.is_some() {
            continue;
        }
        for (tail, at, blocks) in [(false, shapes::ROTOR_AT, &shapes::ROTOR[..]), (true, shapes::TAIL_AT, &shapes::TAIL[..])] {
            let drawn = dress(&stage, &mut meshes, boxes(blocks));
            commands.spawn((drawn, tag(), Transform::from_translation(at), Visibility::Inherited, Rotor { tail }, ChildOf(e)));
        }
    }
    for (body, mut at) in &mut moving {
        at.set_if_neq(place(body));
    }
    let turn = Helicopter::rotor(clock.seconds);
    for (rotor, mut at) in &mut rotors {
        at.rotation = if rotor.tail { Quat::from_rotation_x(turn) } else { Quat::from_rotation_y(turn) };
    }
}

/// Where missions start and lead to: low rings of light on the ground.
fn rings(
    mut commands: Commands,
    stage: Res<Stage>,
    rings: Res<Rings>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut pool: Local<Vec<Entity>>,
    mut drawn: Query<(&mut Transform, &mut MeshTag, &mut Visibility)>,
) {
    if pool.is_empty() && rings.0.is_empty() {
        return;
    }
    if pool.len() < rings.0.len() {
        let ring = dress(&stage, &mut meshes, ring_mesh());
        for _ in pool.len()..rings.0.len() {
            let parts = (ring.clone(), NoFrustumCulling, MeshTag::new(TAG_TINT), Transform::IDENTITY, Visibility::Hidden);
            pool.push(commands.spawn(parts).id());
        }
        return;
    }
    for (i, e) in pool.iter().enumerate() {
        let Ok((mut at, mut tag, mut visible)) = drawn.get_mut(*e) else { continue };
        let Some(r) = rings.0.get(i) else {
            visible.set_if_neq(Visibility::Hidden);
            continue;
        };
        at.set_if_neq(Transform::from_translation(r.at).with_scale(Vec3::new(r.radius, 1.0, r.radius)));
        tag.set_if_neq(MeshTag::new(TAG_TINT | r.colour & 0xff_ffff));
        visible.set_if_neq(Visibility::Visible);
    }
}

/// A band of radius 1, seen from both sides, with a broader one flat on the ground.
fn ring_mesh() -> (Mesh, Aabb) {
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
                debris,
                police,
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
}
