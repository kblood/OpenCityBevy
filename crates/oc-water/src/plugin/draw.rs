//! Everything on the screen: the water, the shore, the boats, their wakes. One material, `assets/water/water.wesl`.

use super::*;
use crate::{
    mesh::{self, DRY_BOATS, DRY_ROWS, Dry, Shape, Wake},
    water::{POND, SEA, WAVES},
};
use bevy::{
    asset::RenderAssetUsages,
    camera::{
        primitives::Aabb,
        visibility::{NoAutoAabb, NoFrustumCulling},
    },
    image::{CompressedImageFormats, ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor, ImageType},
    mesh::{Indices, MeshTag, MeshVertexAttribute, MeshVertexBufferLayoutRef, PrimitiveTopology, VertexAttributeValues},
    pbr::{MaterialPipeline, MaterialPipelineKey},
    reflect::TypePath,
    render::{
        RenderApp,
        render_resource::{
            AsBindGroup, Extent3d, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError, TextureDimension, TextureFormat,
            TextureUsages, VertexFormat,
        },
    },
    shader::ShaderRef,
};
use std::collections::BTreeMap;

mod floor;

pub struct DrawPlugin;
impl Plugin for DrawPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<WaterMaterial>::default()).init_resource::<Fleet>().add_systems(
            Update,
            (
                (set_stage, floor::set).chain().run_if(resource_exists::<Town>).run_if(not(resource_exists::<Stage>)),
                (fleet, foam, light, floor::show).chain(),
            )
                .chain()
                .in_set(Water::Drawn),
        );
        app.add_systems(PostUpdate, shade.in_set(Water::Shaded).run_if(resource_exists::<Stage>));
        // Without a graphics card there is nothing to build.
        if app.get_sub_app(RenderApp).is_some() {
            app.add_systems(Startup, warm_up);
        }
    }
}

/// Rows of the uniform: the look, the waves, wind and foam and level, the dry boats.
const ROWS: usize = LOOK + WAVES + 1 + DRY_BOATS * DRY_ROWS;

/// `struct Look` of `assets/water/water.wesl`.
#[derive(ShaderType, Clone, Copy, Debug)]
struct Block {
    rows: [Vec4; ROWS],
}

/// `shades` there.
#[derive(ShaderType, Clone, Copy, Debug)]
struct Shadows {
    rows: [UVec4; SHADE_LIST],
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
struct WaterMaterial {
    #[uniform(0)]
    block: Block,
    #[texture(1, dimension = "2d_array")]
    #[sampler(2)]
    skins: Handle<Image>,
    #[uniform(3)]
    cast: Shadows,
}

// The same ids as the game's other materials have.
const NORMAL_LAYER: MeshVertexAttribute = MeshVertexAttribute::new("NormalLayer", 7_304_188_201, VertexFormat::Snorm8x4);
const COLOUR_CODE: MeshVertexAttribute = MeshVertexAttribute::new("ColourCode", 7_304_188_202, VertexFormat::Unorm8x4);

impl Material for WaterMaterial {
    fn vertex_shader() -> ShaderRef {
        "water/water.wesl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "water/water.wesl".into()
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
    fn specialize(
        _: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        layout: &MeshVertexBufferLayoutRef,
        _: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.vertex.buffers = vec![layout.0.get_layout(&[
            Mesh::ATTRIBUTE_POSITION.at_shader_location(0),
            NORMAL_LAYER.at_shader_location(1),
            Mesh::ATTRIBUTE_UV_0.at_shader_location(2),
            COLOUR_CODE.at_shader_location(3),
        ])?];
        // The surface is seen from below, sails from both sides.
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

// The bits of a boat's `MeshTag`; the low 24 are its paint.
const TAG_BRAKE: u32 = 0x0200_0000;
const TAG_LAMPS: u32 = 0x0400_0000;
/// Without what the skipper holds.
const TAG_OWN: u32 = 0x0800_0000;

#[derive(Resource)]
struct Stage {
    material: Handle<WaterMaterial>,
    /// Each kind's parts, in the order of the file.
    parts: Vec<Vec<Handle<Mesh>>>,
    dry: Vec<Dry>,
    /// A lamp of the police boat's bar.
    lamps: [Handle<Mesh>; 2],
    foam: Handle<Mesh>,
    shape: Shape,
}

/// The sea's grid, which follows the camera.
#[derive(Component)]
struct Grid;

fn mesh(shape: &Shape, usage: RenderAssetUsages) -> Mesh {
    let mut m = Mesh::new(PrimitiveTopology::TriangleList, usage);
    fill(&mut m, shape);
    m
}
fn fill(m: &mut Mesh, shape: &Shape) {
    m.insert_attribute(Mesh::ATTRIBUTE_POSITION, shape.at.clone());
    m.insert_attribute(NORMAL_LAYER, VertexAttributeValues::Snorm8x4(shape.normal.clone()));
    m.insert_attribute(Mesh::ATTRIBUTE_UV_0, shape.uv.clone());
    m.insert_attribute(COLOUR_CODE, VertexAttributeValues::Unorm8x4(shape.colour.clone()));
    m.insert_indices(Indices::U32(shape.index.clone()));
}

const SKIN: usize = 128;

/// All skins in one image, a layer each. A skin that cannot be read is white paint.
fn skins(yard: &Yard) -> Image {
    let mut data = Vec::new();
    for kind in yard.0.iter() {
        let read = Image::from_buffer(
            &kind.skin,
            ImageType::Extension("png"),
            CompressedImageFormats::NONE,
            false,
            ImageSampler::Default,
            RenderAssetUsages::MAIN_WORLD,
        );
        let texels = read.ok().and_then(|i| i.data).filter(|d| d.len() == SKIN * SKIN * 4);
        data.extend(texels.unwrap_or_else(|| {
            warn!("{}: its skin is not 128 x 128 RGBA", kind.model.id);
            [232, 232, 232, 128].repeat(SKIN * SKIN)
        }));
    }
    if data.is_empty() {
        data = [232, 232, 232, 128].repeat(SKIN * SKIN);
    }
    let layers = (data.len() / (SKIN * SKIN * 4)) as u32;
    let size = Extent3d { width: SKIN as u32, height: SKIN as u32, depth_or_array_layers: layers };
    let mut image = Image::new_uninit(size, TextureDimension::D2, TextureFormat::Rgba8Unorm, RenderAssetUsages::RENDER_WORLD);
    image.data = Some(data);
    image.texture_descriptor.usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST;
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Nearest,
        min_filter: ImageFilterMode::Nearest,
        mipmap_filter: ImageFilterMode::Nearest,
        ..default()
    });
    image
}

/// On the one thing that is drawn with this material while the city loads.
#[derive(Component)]
struct Warm;

/// A quad without a size.
fn nothing() -> Shape {
    let mut shape = Shape::default();
    shape.quad([Vec3::ZERO; 4], [Vec2::ZERO; 4], (0, mesh::PLAIN));
    shape
}

/// The shader is built for the graphics card when something is first drawn with it, which may take seconds. So that happens while the
/// city loads, and not when the player first sees the bay.
fn warm_up(
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<WaterMaterial>>,
    mut commands: Commands,
) {
    // Two layers, as in `set_stage`.
    let (size, fixed) = (Extent3d { width: 1, height: 1, depth_or_array_layers: 2 }, RenderAssetUsages::RENDER_WORLD);
    let skins = images.add(Image::new_fill(size, TextureDimension::D2, &[255; 4], TextureFormat::Rgba8Unorm, fixed));
    let (block, cast) = (Block { rows: [Vec4::ZERO; ROWS] }, Shadows { rows: Shades::default().0 });
    let material = materials.add(WaterMaterial { block, skins, cast });
    commands.spawn((Mesh3d(meshes.add(mesh(&nothing(), fixed))), MeshMaterial3d(material), NoFrustumCulling, Warm));
}

fn set_stage(
    yard: Res<Yard>,
    warm: Query<Entity, With<Warm>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<WaterMaterial>>,
    mut commands: Commands,
) {
    warm.iter().for_each(|e| commands.entity(e).despawn());
    let mut image = skins(&yard);
    // One layer alone would make a plain texture of it.
    if image.texture_descriptor.size.depth_or_array_layers == 1 {
        let data = image.data.take().unwrap_or_default();
        image.data = Some(data.repeat(2));
        image.texture_descriptor.size.depth_or_array_layers = 2;
    }
    let (block, cast) = (Block { rows: [Vec4::ZERO; ROWS] }, Shadows { rows: Shades::default().0 });
    let material = materials.add(WaterMaterial { block, skins: images.add(image), cast });
    let fixed = RenderAssetUsages::RENDER_WORLD;

    commands.spawn((Mesh3d(meshes.add(mesh(&mesh::sea(), fixed))), MeshMaterial3d(material.clone()), NoFrustumCulling, Grid));
    let lake = mesh::lake();
    let land = mesh::land();
    for (shape, y, up) in [(lake, POND, 0.5), (land, 0.0, 0.0)] {
        let (low, high) = shape.bounds();
        commands.spawn((
            Mesh3d(meshes.add(mesh(&shape, fixed))),
            MeshMaterial3d(material.clone()),
            Transform::from_xyz(0.0, y, 0.0),
            Aabb::from_min_max(low - Vec3::Y * up, high + Vec3::Y * up),
            NoAutoAabb,
        ));
    }

    let foam = meshes.add(mesh(&nothing(), RenderAssetUsages::default()));
    commands.spawn((Mesh3d(foam.clone()), MeshMaterial3d(material.clone()), NoFrustumCulling));

    let parts = |(layer, kind): (usize, &Kind)| -> Vec<Handle<Mesh>> {
        kind.model.parts.iter().map(|p| mesh(&mesh::part(p, layer as u8), fixed)).map(|m| meshes.add(m)).collect()
    };
    let parts = yard.0.iter().enumerate().map(parts).collect();
    let lamp = |x: f32, colour: u32| {
        let mut s = Shape::default();
        s.block(Vec3::new(x - 0.38, 2.43, 1.05), Vec3::new(x + 0.38, 2.63, 1.25), 0.0, (colour, mesh::GLOW));
        s
    };
    let lamps = [lamp(0.41, 0xff3020), lamp(-0.41, 0x3060ff)].map(|s| meshes.add(mesh(&s, fixed)));
    let dry = yard.0.iter().map(|k| Dry::of(&k.model)).collect();
    commands.insert_resource(Stage { material, parts, dry, lamps, foam, shape: Shape::default() });
}

/// What stands on the stage for one boat.
struct Shown {
    root: Entity,
    parts: Vec<Entity>,
    lamps: Option<[Entity; 2]>,
    wake: Wake,
    /// Left out of a sequence's picture.
    away: bool,
}
/// In order, for in it the drawn boats are taken away, and who is spawned next gets their numbers.
#[derive(Resource, Default)]
struct Fleet(BTreeMap<Entity, Shown>);

/// Boats farther away than this are lost in the haze.
const SEEN: f32 = 700.0;

type Pieces<'w, 's> = Query<'w, 's, (&'static mut Transform, &'static mut Visibility, Option<&'static mut MeshTag>)>;

fn fleet(
    stage: Option<Res<Stage>>,
    (clock, view, yard, helm): (Res<Clock>, Res<View>, Res<Yard>, Res<OwnHelm>),
    boats: Query<(Entity, &Craft, &Body, &Vehicle, &Pedals, Has<Cast>)>,
    filming: Option<Res<Filming>>,
    mut fleet: ResMut<Fleet>,
    mut pieces: Pieces,
    mut commands: Commands,
) {
    let Some(stage) = stage else { return };
    fleet.0.retain(|e, shown| {
        let stays = boats.contains(*e);
        if !stays {
            commands.entity(shown.root).try_despawn();
        }
        stays
    });
    let filming = filming.map_or_else(default, |f| *f);
    for (entity, craft, body, vehicle, pedals, cast) in &boats {
        let m = &yard.0[craft.kind].model;
        let mut tag = vehicle.paint & 0x00ff_ffff;
        if vehicle.lights || vehicle.seats[0].is_some() {
            tag |= TAG_LAMPS;
        }
        if pedals.handbrake {
            tag |= TAG_BRAKE;
        }
        if helm.0 == Some(entity) {
            tag |= TAG_OWN;
        }
        let shown = fleet.0.entry(entity).or_insert_with(|| {
            let root = commands.spawn((Transform::from_translation(body.at), Visibility::default())).id();
            let mut piece = |mesh: &Handle<Mesh>| {
                let looks = (Mesh3d(mesh.clone()), MeshMaterial3d(stage.material.clone()), MeshTag::new(tag));
                commands.spawn((looks, Transform::IDENTITY, Visibility::Inherited, ChildOf(root))).id()
            };
            let parts = stage.parts[craft.kind].iter().map(&mut piece).collect();
            let lamps = (m.id == "harbour_patrol").then(|| [piece(&stage.lamps[0]), piece(&stage.lamps[1])]);
            Shown { root, parts, lamps, wake: Wake::default(), away: false }
        });
        let boat = Boat { at: body.at, yaw: body.yaw, ..craft.boat };
        shown.away = filming.hides(cast);
        // In a sequence the others lie still.
        if cast || !filming.on {
            shown.wake.follow(&boat, m, clock.seconds);
        }
        // New ones have their pieces from the next frame on.
        let Ok((mut root, mut seen, _)) = pieces.get_mut(shown.root) else { continue };
        let near = !shown.away && body.at.distance(view.eye) < SEEN;
        seen.set_if_neq(if near { Visibility::Inherited } else { Visibility::Hidden });
        if !near {
            continue;
        }
        (root.translation, root.rotation) = (boat.at, boat.turned());
        for (part, e) in m.parts.iter().zip(&shown.parts) {
            let Ok((mut place, _, own)) = pieces.get_mut(*e) else { continue };
            if let Some(mut own) = own {
                own.set_if_neq(MeshTag::new(tag));
            }
            if matches!(part.name.as_str(), "hull" | "glass") {
                continue;
            }
            let (turn, shift) = boat.part_moves(m, part);
            place.set_if_neq(Transform { translation: shift, rotation: turn, scale: Vec3::new(boat.part_mirror(part), 1.0, 1.0) });
        }
        // Red, blue, dark, three times a second.
        let beat = ((clock.seconds * 6.0) as u64 % 4) as usize;
        for (k, e) in shown.lamps.iter().flatten().enumerate() {
            if let Ok((_, mut seen, _)) = pieces.get_mut(*e) {
                let on = vehicle.siren && beat == 2 * k;
                seen.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
            }
        }
    }
}

fn foam(
    stage: Option<ResMut<Stage>>,
    (clock, view): (Res<Clock>, Res<View>),
    (fleet, dive): (Res<Fleet>, Res<Dive>),
    rings: Res<Rings>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut empty: Local<bool>,
) {
    let Some(mut stage) = stage else { return };
    let mut shape = std::mem::take(&mut stage.shape);
    shape.clear();
    for shown in fleet.0.values().filter(|s| !s.away) {
        shown.wake.draw(clock.seconds, &mut shape);
    }
    for r in rings.0.iter().filter(|r| r.at.distance(flat(view.eye)) < 120.0) {
        mesh::ring(r, clock.seconds, &mut shape);
    }
    floor::boil(view.eye, &clock, &dive, &mut shape);
    let nothing = shape.index.is_empty();
    if nothing {
        shape.quad([Vec3::ZERO; 4], [Vec2::ZERO; 4], (0, mesh::PLAIN));
    }
    // An empty mesh is sent only once.
    if !(nothing && *empty)
        && let Some(mut m) = meshes.get_mut(&stage.foam)
    {
        fill(&mut m, &shape);
    }
    *empty = nothing;
    stage.shape = shape;
}

/// The bodies are drawn after [`light`], and their shadows are known only then. That one has already told the renderer that the
/// material is a new one, as it does every frame.
fn shade(stage: Res<Stage>, shades: Res<Shades>, mut materials: ResMut<Assets<WaterMaterial>>) {
    if let Some(material) = materials.get_mut_untracked(&stage.material) {
        material.cast.rows = shades.0;
    }
}

/// The uniform, and the grid under the camera.
fn light(
    stage: Option<Res<Stage>>,
    (sea, shine, murk, view): (Res<Sea>, Res<Shine>, Res<Murk>, Res<View>),
    boats: Query<(&Craft, &Body)>,
    mut materials: ResMut<Assets<WaterMaterial>>,
    mut grid: Query<&mut Transform, With<Grid>>,
    mut near: Local<Vec<(f32, Boat, usize)>>,
) {
    let Some(stage) = stage else { return };
    for mut place in &mut grid {
        let at = (flat(view.eye) / mesh::SNAP).round() * mesh::SNAP;
        place.set_if_neq(Transform::from_xyz(at.x, SEA, at.y));
    }
    let Some(mut material) = materials.get_mut(&stage.material) else { return };
    let mut look = shine.rows;
    murk.dim(&mut look);
    let rows = &mut material.block.rows;
    rows[..LOOK].copy_from_slice(&look);
    rows[LOOK..LOOK + WAVES].copy_from_slice(&sea.waves);
    rows[LOOK + WAVES] = Vec4::new(sea.wind.x, sea.wind.y, sea.foam, murk.deep.unwrap_or(-1.0));

    near.clear();
    near.extend(boats.iter().map(|(c, b)| (b.at.distance_squared(view.eye), Boat { at: b.at, yaw: b.yaw, ..c.boat }, c.kind)));
    near.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    let dry = &mut rows[LOOK + WAVES + 1..];
    dry.fill(Vec4::new(1e6, 1e6, 0.0, 1.0));
    for ((_, boat, kind), out) in near.iter().zip(dry.chunks_exact_mut(DRY_ROWS)) {
        for (row, new) in out.iter_mut().zip(stage.dry[*kind].rows(boat)) {
            *row = Vec4::from_array(new);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;

    /// Its shader is built when it is first drawn, so something of it is drawn while the city loads, and only then.
    #[test]
    fn the_shader_of_the_water_is_wanted_before_the_town_is_there() {
        let mut world = World::new();
        world.init_resource::<Assets<Mesh>>();
        world.init_resource::<Assets<Image>>();
        world.init_resource::<Assets<WaterMaterial>>();
        world.insert_resource(Yard(Arc::default()));
        let mut drawn = world.query_filtered::<(&MeshMaterial3d<WaterMaterial>, Has<Warm>), With<NoFrustumCulling>>();
        world.run_system_once(warm_up).unwrap();
        let all: Vec<_> = drawn.iter(&world).map(|(material, warm)| (material.0.clone(), warm)).collect();
        let [(material, true)] = &all[..] else { panic!("{all:?}") };
        let skins = world.resource::<Assets<WaterMaterial>>().get(material).unwrap().skins.clone();
        let layers = world.resource::<Assets<Image>>().get(&skins).unwrap().texture_descriptor.size.depth_or_array_layers;
        assert!(layers > 1, "or the card would take it for a plain texture, and the shader wants a list of them");

        world.run_system_once(set_stage).unwrap();
        let left: Vec<bool> = drawn.iter(&world).map(|(_, warm)| warm).collect();
        assert_eq!(left, [false; 2], "the sea and the foam");
    }
}
