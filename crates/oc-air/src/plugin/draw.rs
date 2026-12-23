//! The drawing: meshes in the layout of core's one material, which core puts on everything with [`AirMesh`].

use super::*;
use crate::shape::Shape;
use bevy::{
    asset::RenderAssetUsages,
    camera::{primitives::Aabb, visibility::NoAutoAabb},
    mesh::{Indices, MeshTag, MeshVertexAttribute, PrimitiveTopology, VertexAttributeValues},
    render::render_resource::VertexFormat,
};

pub struct DrawPlugin;
impl Plugin for DrawPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Shelf>().add_systems(
            Update,
            (build_places, dress, pose, far_away, socks, canopies).chain().in_set(Air::Drawn).run_if(resource_exists::<Town>),
        );
    }
}

// The same ids as in the game's materials.
const NORMAL_LAYER: MeshVertexAttribute = MeshVertexAttribute::new("NormalLayer", 7_304_188_201, VertexFormat::Snorm8x4);
const COLOUR_CODE: MeshVertexAttribute = MeshVertexAttribute::new("ColourCode", 7_304_188_202, VertexFormat::Unorm8x4);
// The bits of core's `MeshTag`; the low 24 are the paint.
const TAG_LAMPS: u32 = 0x0400_0000;
const TAG_TINT: u32 = 0x1000_0000;
const WHITE: u32 = TAG_TINT | 0xff_ffff;
/// Metres to which aircraft and places are drawn.
const FAR: f32 = 1750.0;

type Drawn = (Mesh3d, Aabb, NoAutoAabb, AirMesh);

fn drawn(shape: Shape, meshes: &mut Assets<Mesh>) -> Drawn {
    let (low, high) = shape.bounds();
    let sheer = shape.is_sheer();
    let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, shape.at)
        .with_inserted_attribute(NORMAL_LAYER, VertexAttributeValues::Snorm8x4(shape.normal))
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, shape.uv)
        .with_inserted_attribute(COLOUR_CODE, VertexAttributeValues::Unorm8x4(shape.colour))
        .with_inserted_indices(Indices::U32(shape.index));
    (Mesh3d(meshes.add(mesh)), Aabb::from_min_max(low, high), NoAutoAabb, AirMesh { sheer })
}

/// Meshes that were built once.
#[derive(Resource, Default)]
struct Shelf {
    /// Each kind's parts, in the order of the file.
    parts: HashMap<usize, Vec<Drawn>>,
    canopy: Option<Drawn>,
}

/// Something that stands: its middle.
#[derive(Component)]
struct Fixed(Vec3);
#[derive(Component)]
struct Sock;
#[derive(Component)]
struct Dressed;
/// A part of an aircraft: its number.
#[derive(Component)]
struct Piece(usize);
#[derive(Component)]
struct Canopy(Entity);

fn build_places(mut done: Local<bool>, mut meshes: ResMut<Assets<Mesh>>, mut commands: Commands) {
    if std::mem::replace(&mut *done, true) {
        return;
    }
    for (shape, middle) in shape::built() {
        commands.spawn((drawn(shape, &mut meshes), MeshTag::new(0), Fixed(middle), Transform::IDENTITY, Visibility::Visible));
    }
    let sock = drawn(shape::windsock(), &mut meshes);
    for at in places::WINDSOCKS {
        commands.spawn((sock.clone(), MeshTag::new(0), Fixed(at), Sock, Transform::from_translation(at), Visibility::Visible));
    }
}

type Bare = (Or<(With<Aircraft>, With<Visitor>)>, Without<Dressed>);

fn dress(
    (hangar, skins): (Res<Hangar>, Option<Res<Skins>>),
    mut shelf: ResMut<Shelf>,
    mut meshes: ResMut<Assets<Mesh>>,
    bare: Query<(Entity, Option<&Aircraft>, Option<&Visitor>), Bare>,
    mut commands: Commands,
) {
    for (entity, a, v) in &bare {
        let Some(kind) = a.map(|a| a.kind).or(v.map(|v| v.kind)) else { continue };
        let layer = skins.as_ref().map(|s| s.first + kind as u8);
        let build = || hangar.0[kind].parts.iter().map(|p| drawn(p.shape(layer), &mut meshes)).collect();
        let parts = shelf.parts.entry(kind).or_insert_with(build);
        commands.entity(entity).try_insert((Dressed, Transform::IDENTITY, Visibility::Hidden)).with_children(|c| {
            for (i, part) in parts.iter().enumerate() {
                let at = Transform::from_translation(hangar.0[kind].parts[i].pivot);
                c.spawn((part.clone(), MeshTag::new(WHITE), Piece(i), at, Visibility::Inherited));
            }
        });
    }
}

type Shown<'w, 's> = Query<
    'w,
    's,
    (
        Option<&'static Aircraft>,
        Option<&'static Visitor>,
        Option<&'static Vehicle>,
        &'static Children,
        &'static mut Transform,
        &'static mut Visibility,
        Has<Cast>,
    ),
    (With<Dressed>, Without<Piece>),
>;

fn pose(
    (hangar, view, field, filming): (Res<Hangar>, Res<View>, Res<Field>, Option<Res<Filming>>),
    mut crafts: Shown,
    mut pieces: Query<(&Piece, &mut Transform, &mut Visibility, &mut MeshTag)>,
) {
    let filming = filming.map_or_else(default, |f| *f);
    for (aircraft, visitor, vehicle, children, mut transform, mut visible, cast) in &mut crafts {
        let (kind, craft, moving, paint) = match (aircraft, visitor) {
            (Some(a), _) => (a.kind, a.craft, a.moving, vehicle.map_or(0xff_ffff, |v| v.paint)),
            (_, Some(v)) => (v.kind, v.flight.craft(), v.moving, v.paint),
            _ => continue,
        };
        let near = !filming.hides(cast) && craft.at.distance(view.eye) < FAR;
        visible.set_if_neq(if near { Visibility::Visible } else { Visibility::Hidden });
        if !near {
            continue;
        }
        // Between two steps, as its `Body`. A visitor is always exact.
        let late = if aircraft.is_some() && !cast { field.owed } else { 0.0 };
        let turn = craft.turn * Quat::from_scaled_axis(craft.spin * late);
        transform.set_if_neq(Transform::from_translation(craft.at + craft.velocity * late).with_rotation(turn));
        let tag = MeshTag::new(TAG_TINT | paint & 0xff_ffff | if craft.engine { TAG_LAMPS } else { 0 });
        for child in children.iter() {
            let Ok((piece, mut own, mut shown, mut old)) = pieces.get_mut(child) else { continue };
            let part = &hangar.0[kind].parts[piece.0];
            shown.set_if_neq(if part.shown(craft.rotor) { Visibility::Inherited } else { Visibility::Hidden });
            let angle = part.angle(&moving);
            own.set_if_neq(Transform::from_translation(part.pivot).with_rotation(Quat::from_axis_angle(part.axis, angle)));
            let haze = TAG_TINT | shape::haze(craft.rotor);
            old.set_if_neq(if part.is_blur() { MeshTag::new(haze) } else { tag.clone() });
        }
    }
}

fn far_away(view: Res<View>, mut fixed: Query<(&Fixed, &mut Visibility)>) {
    for (at, mut visible) in &mut fixed {
        visible.set_if_neq(if at.0.distance(view.eye) < FAR { Visibility::Visible } else { Visibility::Hidden });
    }
}

fn socks((clock, weather): (Res<Clock>, Res<Weather>), mut socks: Query<&mut Transform, With<Sock>>) {
    for mut sock in &mut socks {
        sock.rotation = shape::blown(weather.wind, (clock.seconds % 3600.0) as f32);
    }
}

fn canopies(
    jumps: Query<(Entity, &Jump, &Body)>,
    mut open: Query<(Entity, &Canopy, &mut Transform)>,
    mut shelf: ResMut<Shelf>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut commands: Commands,
) {
    for (entity, canopy, mut transform) in &mut open {
        let Some((chute, at)) = jumps.get(canopy.0).ok().and_then(|(_, j, b)| Some((j.chute?, b.at))) else {
            commands.entity(entity).try_despawn();
            continue;
        };
        let wide = 0.15 + 0.85 * chute.open;
        *transform = Transform::from_translation(at)
            .with_rotation(Quat::from_rotation_y(chute.yaw) * Quat::from_rotation_z(-chute.lean * 0.35))
            .with_scale(Vec3::new(wide, 0.5 + 0.5 * chute.open, wide));
    }
    for (who, _, body) in jumps.iter().filter(|j| j.1.chute.is_some()) {
        if open.iter().all(|c| c.1.0 != who) {
            let canopy = shelf.canopy.get_or_insert_with(|| drawn(shape::canopy(), &mut meshes)).clone();
            commands.spawn((canopy, MeshTag::new(0), Canopy(who), Transform::from_translation(body.at), Visibility::Visible));
        }
    }
}
