//! The drawing: the grounds once, and every frame one mesh with all horses, rails and marks. In the layout of core's one material,
//! which the game puts on everything with [`BeastMesh`].

use super::*;
use crate::{
    batch::{Batch, Eye, SEEN, built, poles},
    places::{ARENA, FENCES},
};
use bevy::{
    asset::RenderAssetUsages,
    camera::{
        primitives::Aabb,
        visibility::{NoAutoAabb, NoFrustumCulling},
    },
    mesh::{Indices, MeshTag, MeshVertexAttribute, PrimitiveTopology, VertexAttributeValues, VertexFormat},
};
use oc_beasts::mesh::BeastMesh;

// The same ids as in the game's materials.
const NORMAL_LAYER: MeshVertexAttribute = MeshVertexAttribute::new("NormalLayer", 7_304_188_201, VertexFormat::Snorm8x4);
const COLOUR_CODE: MeshVertexAttribute = MeshVertexAttribute::new("ColourCode", 7_304_188_202, VertexFormat::Unorm8x4);
/// Takes the baked shadow of the ground.
const TAG: u32 = 0x1000_0000 | 0xff_ffff;
/// The grounds are drawn up to here.
const PLACES: f32 = 1400.0;

pub(super) struct DrawPlugin;
impl Plugin for DrawPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, make_mesh)
            .add_systems(Update, (build_places, far_away, show).in_set(Phase::Show).run_if(resource_exists::<Town>));
    }
}

/// The mesh that is new in every frame.
#[derive(Component)]
struct Herd;
/// A piece of the grounds: its middle.
#[derive(Component)]
struct Fixed(Vec3);

fn mesh_of(mut b: Batch) -> Mesh {
    if b.indices.is_empty() {
        // The renderer wants something: one triangle without a size.
        b.positions = vec![[0.0, -100.0, 0.0]; 3];
        (b.normals, b.uvs, b.colours, b.indices) = (vec![[0, 127, 0, 0]; 3], vec![[0.0; 2]; 3], vec![[0; 4]; 3], vec![0, 1, 2]);
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, b.positions)
        .with_inserted_attribute(NORMAL_LAYER, VertexAttributeValues::Snorm8x4(b.normals))
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, b.uvs)
        .with_inserted_attribute(COLOUR_CODE, VertexAttributeValues::Unorm8x4(b.colours))
        .with_inserted_indices(Indices::U32(b.indices))
}

fn make_mesh(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    let mesh = Mesh3d(meshes.add(mesh_of(Batch::default())));
    commands.spawn((Herd, BeastMesh, mesh, MeshTag::new(TAG), NoFrustumCulling, Transform::IDENTITY, Visibility::Visible));
}

fn build_places(mut done: Local<bool>, mut meshes: ResMut<Assets<Mesh>>, mut commands: Commands) {
    if std::mem::replace(&mut *done, true) {
        return;
    }
    for (piece, low, high) in built() {
        let mesh = (Mesh3d(meshes.add(mesh_of(piece))), Aabb::from_min_max(low, high), NoAutoAabb);
        commands.spawn((mesh, BeastMesh, MeshTag::new(0), Fixed((low + high) / 2.0), Transform::IDENTITY, Visibility::Visible));
    }
}

fn far_away(view: Res<View>, mut pieces: Query<(&Fixed, &mut Visibility)>) {
    for (at, mut visible) in &mut pieces {
        let near = at.0.distance_squared(view.eye) < PLACES * PLACES;
        visible.set_if_neq(if near { Visibility::Visible } else { Visibility::Hidden });
    }
}

fn show(
    (view, clock, stable): (Res<View>, Res<Clock>, Res<Stable>),
    mut drawer: ResMut<Drawer>,
    mounts: Query<(&Mount, &Vehicle, &Body)>,
    riders: Query<&Rider>,
    drawn_on: Query<&Mesh3d, With<Herd>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut room: Local<usize>,
) {
    let middle = lift((ARENA.0 + ARENA.1) / 2.0, 0.0);
    let arena = view.eye.distance(middle) < 220.0;
    if *room == 0 && !arena && mounts.iter().all(|m| m.2.at.distance_squared(view.eye) > SEEN * SEEN) {
        return;
    }
    let eye = Eye { at: view.eye, forward: view.forward, time: (clock.seconds % 3600.0) as f32 };
    let mut batch = Batch::with_room(*room);
    for (m, vehicle, body) in &mounts {
        let h = Horse { at: body.at, yaw: body.yaw, ..m.horse };
        let hands = vehicle.seats[0].and_then(|who| riders.get(who).ok()).map(|r| r.hands);
        // Out in the paddock they wear nothing.
        let tack = vehicle.seats[0].is_some()
            || matches!(m.mind.task, Task::Waits | Task::Comes)
            || m.mind.task == Task::Leads(rail(true).1, false);
        drawer.0.draw(&h, &m.mind.head, m.looks, tack, hands, &eye, &mut batch);
    }
    if arena {
        for (i, f) in FENCES.iter().enumerate() {
            if eye.sees(lift(f.at, 0.5), 200.0).is_some() {
                poles(i, stable.rails[i] <= 0.0, &mut batch);
            }
        }
    }
    if let Some((feet, y)) = games::gate(&stable) {
        let beat = 0.5 + 0.5 * (clock.seconds as f32 % 1.0 * std::f32::consts::TAU).sin();
        for p in feet {
            batch.glow(lift(p, y), 3.0 + 0.3 * beat, 0.09, 0xffc84a);
        }
    }
    let empty = batch.indices.is_empty();
    if empty && *room == 0 {
        return;
    }
    // A little more than now, so that the next frame need not grow it.
    *room = if empty { 0 } else { batch.positions.len() * 9 / 8 + 64 };
    if let Ok(on) = drawn_on.single() {
        _ = meshes.insert(&on.0, mesh_of(batch));
    }
}
