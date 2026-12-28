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
    ecs::system::{SystemParamItem, lifetimeless::SRes},
    image::{CompressedImageFormats, ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor, ImageType},
    mesh::{Indices, MeshTag, MeshVertexAttribute, MeshVertexBufferLayoutRef, PrimitiveTopology, VertexAttributeValues},
    pbr::{MaterialPipeline, MaterialPipelineKey},
    reflect::TypePath,
    render::{
        Extract, ExtractSchedule, Render, RenderApp, RenderSystems,
        render_asset::RenderAssets,
        render_resource::{
            AsBindGroup, AsBindGroupError, BindGroupBuilder, BindGroupLayout, BindGroupLayoutEntry, BindingType, BlendComponent,
            BlendFactor, BlendOperation, BlendState, BufferBindingType, Extent3d, RenderPipelineDescriptor, SamplerBindingType,
            ShaderStages, ShaderType, SpecializedMeshPipelineError, TextureDimension, TextureFormat, TextureSampleType, TextureUsages,
            TextureViewDimension, UniformBuffer, UnpreparedBindingResource, VertexFormat,
        },
        renderer::{RenderDevice, RenderQueue},
        texture::GpuImage,
    },
    shader::ShaderRef,
};
use std::collections::BTreeMap;

mod floor;
mod registry;

pub struct DrawPlugin;
impl Plugin for DrawPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<WaterMaterial>::default()).init_resource::<Fleet>().init_resource::<Live>().add_systems(
            Update,
            (
                (set_stage, floor::set).chain().run_if(resource_exists::<Town>).run_if(not(resource_exists::<Stage>)),
                (fleet, foam, light, floor::show).chain(),
            )
                .chain()
                .in_set(Water::Drawn),
        );
        app.add_systems(PostUpdate, shade.in_set(Water::Shaded));
        // Without a graphics card there is nothing to build.
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render
                .init_resource::<LiveBuffers>()
                .add_systems(ExtractSchedule, extract_live)
                .add_systems(Render, write_live.before(RenderSystems::PrepareAssets));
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

/// How the card lets through what lies behind something.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Sheer {
    /// Not at all: some of its pixels are left out.
    Dots,
    /// The sea and the lake: one surface, blended before all else, and what hangs behind it is not drawn over it.
    Water,
    /// The glass of boats: blended over what is behind it, the water too.
    Pane,
}

/// It only names its pictures: a material that changes makes Bevy extract and check every mesh that wears it again. What changes from
/// frame to frame is in [`Live`].
#[derive(Asset, TypePath, Debug, Clone)]
struct WaterMaterial {
    skins: Handle<Image>,
    sheer: Sheer,
}

/// The numbers of the shader for this frame. They go straight into buffers that all three materials already hold.
#[derive(Resource, Clone, Copy, Debug)]
struct Live {
    block: Block,
    cast: Shadows,
}
impl Default for Live {
    fn default() -> Live {
        Live { block: Block { rows: [Vec4::ZERO; ROWS] }, cast: Shadows { rows: Shades::default().0 } }
    }
}

/// [`Live`] on the graphics card.
#[derive(Resource)]
struct LiveBuffers {
    block: UniformBuffer<Block>,
    cast: UniformBuffer<Shadows>,
}
impl Default for LiveBuffers {
    fn default() -> LiveBuffers {
        let Live { block, cast } = Live::default();
        LiveBuffers { block: block.into(), cast: cast.into() }
    }
}

fn extract_live(live: Extract<Res<Live>>, mut buffers: ResMut<LiveBuffers>) {
    buffers.block.set(live.block);
    buffers.cast.set(live.cast);
}

/// The first time this makes the buffers, so it runs before the materials ask for them; later it writes into them.
fn write_live(mut buffers: ResMut<LiveBuffers>, device: Res<RenderDevice>, queue: Res<RenderQueue>) {
    buffers.block.write_buffer(&device, &queue);
    buffers.cast.write_buffer(&device, &queue);
}

/// What `derive(AsBindGroup)` writes, but for the two buffers, which are not made anew. The numbers are those of
/// `assets/water/water.wesl`.
impl AsBindGroup for WaterMaterial {
    type Data = Sheer;
    type Param = (SRes<RenderAssets<GpuImage>>, SRes<LiveBuffers>);

    fn label() -> &'static str {
        "WaterMaterial"
    }

    fn bind_group_data(&self) -> Self::Data {
        self.sheer
    }

    fn build_bind_group(
        &self,
        _: &BindGroupLayout,
        _: &RenderDevice,
        (images, live): &mut SystemParamItem<'_, '_, Self::Param>,
        _: bool,
        output: &mut BindGroupBuilder,
    ) -> Result<(), AsBindGroupError> {
        // All is looked up before anything is handed over: the picture may not be there yet.
        let later = || AsBindGroupError::RetryNextUpdate;
        let skins = images.get(&self.skins).ok_or_else(later)?;
        let block = live.block.buffer().ok_or_else(later)?;
        let cast = live.cast.buffer().ok_or_else(later)?;
        let to = &mut output.binding_resources;
        to.push((0, UnpreparedBindingResource::Buffer(block.clone())));
        to.push((1, UnpreparedBindingResource::TextureView(TextureViewDimension::D2Array, skins.texture_view.clone())));
        to.push((2, UnpreparedBindingResource::Sampler(SamplerBindingType::Filtering, skins.sampler.clone())));
        to.push((3, UnpreparedBindingResource::Buffer(cast.clone())));
        Ok(())
    }

    fn bind_group_layout_entries(_: &RenderDevice, _: bool) -> Vec<BindGroupLayoutEntry> {
        layout()
    }
}

fn layout() -> Vec<BindGroupLayoutEntry> {
    let entry = |binding, ty| BindGroupLayoutEntry { binding, visibility: ShaderStages::VERTEX_FRAGMENT, ty, count: None };
    let uniform = |size| BindingType::Buffer { ty: BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: Some(size) };
    let texture = BindingType::Texture {
        multisampled: false,
        sample_type: TextureSampleType::Float { filterable: true },
        view_dimension: TextureViewDimension::D2Array,
    };
    vec![
        entry(0, uniform(Block::min_size())),
        entry(1, texture),
        entry(2, BindingType::Sampler(SamplerBindingType::Filtering)),
        entry(3, uniform(Shadows::min_size())),
    ]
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
    fn alpha_mode(&self) -> AlphaMode {
        if self.sheer == Sheer::Dots { AlphaMode::Opaque } else { AlphaMode::Blend }
    }
    /// The water before everything else that is blended: smoke and light hang over it.
    fn depth_bias(&self) -> f32 {
        if self.sheer == Sheer::Water { -1e6 } else { 0.0 }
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
        key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        let sheer = key.bind_group_data;
        if sheer != Sheer::Dots
            && let Some(target) = descriptor.fragment.as_mut().and_then(|f| f.targets.first_mut()?.as_mut())
        {
            // Alpha stays what it is: 255, or how far away it is behind this.
            let alpha = BlendComponent { src_factor: BlendFactor::Zero, dst_factor: BlendFactor::One, operation: BlendOperation::Add };
            target.blend = Some(BlendState { alpha, ..BlendState::ALPHA_BLENDING });
        }
        if sheer == Sheer::Water
            && let Some(depth) = descriptor.depth_stencil.as_mut()
        {
            depth.depth_write_enabled = Some(true);
        }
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
    /// The same one, blended, for the sea and the lake.
    soft: Handle<WaterMaterial>,
    /// And for the glass of boats.
    pane: Handle<WaterMaterial>,
    /// Each kind's parts, in the order of the file.
    parts: Vec<Vec<Handle<Mesh>>>,
    dry: Vec<Dry>,
    /// A lamp of the police boat's bar.
    lamps: [Handle<Mesh>; 2],
    /// The lanterns of each kind: red, green, white over the stern and in the bow.
    lanterns: Vec<Handle<Mesh>>,
    /// And the chain from its bow, down into the water.
    chains: Vec<Handle<Mesh>>,
    foam: Handle<Mesh>,
    shape: Shape,
}

/// The sea's grid, which follows the camera.
#[derive(Component)]
struct Grid;
/// One sees through it. It is kept beside the tables: with one more table of meshes Bevy starts more tasks in every frame to look through
/// them.
#[derive(Component, Clone, Copy, PartialEq)]
#[component(storage = "SparseSet")]
enum Clear {
    /// The sea and the lake.
    Water,
    /// The glass of a boat.
    Glass,
}

/// Whether the card blends the water and glass. `water` and `fragment` in the shader ask the same rows, `beam_dir` and `wet`.
fn sheer(look: &[Vec4; LOOK]) -> bool {
    look[8].w > 0.5 && look[15].w < 0.5
}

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
    let quad = meshes.add(mesh(&nothing(), fixed));
    // What is blended is a program of its own.
    for sheer in [Sheer::Dots, Sheer::Water, Sheer::Pane] {
        let material = materials.add(WaterMaterial { skins: skins.clone(), sheer });
        commands.spawn((Mesh3d(quad.clone()), MeshMaterial3d(material), NoFrustumCulling, Warm));
    }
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
    let skins = images.add(image);
    let [material, soft, pane] =
        [Sheer::Dots, Sheer::Water, Sheer::Pane].map(|sheer| materials.add(WaterMaterial { skins: skins.clone(), sheer }));
    let fixed = RenderAssetUsages::RENDER_WORLD;

    commands.spawn((Mesh3d(meshes.add(mesh(&mesh::sea(), fixed))), MeshMaterial3d(material.clone()), NoFrustumCulling, Grid, Clear::Water));
    let lake = mesh::lake();
    let land = mesh::land();
    for (shape, y, up) in [(lake, POND, 0.5), (land, 0.0, 0.0)] {
        let (low, high) = shape.bounds();
        let mut piece = commands.spawn((
            Mesh3d(meshes.add(mesh(&shape, fixed))),
            MeshMaterial3d(material.clone()),
            Transform::from_xyz(0.0, y, 0.0),
            Aabb::from_min_max(low - Vec3::Y * up, high + Vec3::Y * up),
            NoAutoAabb,
        ));
        if y == POND {
            piece.insert(Clear::Water);
        }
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
    let lanterns = |k: &Kind| {
        let mut s = Shape::default();
        let size = 0.035 + 0.006 * k.model.size.z;
        for (at, colour) in k.model.lanterns().into_iter().zip([0xff2418, 0x20f060, 0xfff4d8, 0xfff0c0]) {
            let (low, high) = (at - Vec3::new(size, 0.02, size), at + Vec3::new(size, size * 1.6, size));
            s.block(low, high, 0.0, (colour, mesh::GLOW));
        }
        meshes.add(mesh(&s, fixed))
    };
    let lanterns = yard.0.iter().map(lanterns).collect();
    let chain = |k: &Kind| {
        let mut s = Shape::default();
        let bow = k.model.lanterns()[3];
        for i in 0..28 {
            let at = Vec3::new(0.14, bow.y - 0.12 - 0.13 * i as f32, bow.z + 0.02 + 0.045 * i as f32);
            // Every other link stands across.
            let half = if i % 2 == 0 { Vec3::new(0.045, 0.085, 0.02) } else { Vec3::new(0.02, 0.085, 0.045) };
            s.block(at - half, at + half, 0.0, (0x7c8288, mesh::PLAIN));
        }
        meshes.add(mesh(&s, fixed))
    };
    let chains = yard.0.iter().map(chain).collect();
    let dry = yard.0.iter().map(|k| Dry::of(&k.model)).collect();
    commands.insert_resource(Stage { material, soft, pane, parts, dry, lamps, lanterns, chains, foam, shape: Shape::default() });
}

/// What stands on the stage for one boat.
struct Shown {
    root: Entity,
    parts: Vec<Entity>,
    lamps: Option<[Entity; 2]>,
    lanterns: Entity,
    chain: Entity,
    wake: Wake,
    inscription: Option<(String, u32)>,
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
    (shine, player): (Res<Shine>, Query<Entity, With<Player>>),
    boats: Query<(Entity, &Craft, &Body, &Vehicle, &Pedals, Has<Cast>)>,
    filming: Option<Res<Filming>>,
    mut fleet: ResMut<Fleet>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut pieces: Pieces,
    mut commands: Commands,
) {
    let Some(stage) = stage else { return };
    let mut budget = registry::Budget::default();
    fleet.0.retain(|e, shown| {
        let stays = boats.contains(*e);
        budget.count += usize::from(stays && shown.inscription.is_some());
        if !stays {
            commands.entity(shown.root).try_despawn();
        }
        stays
    });
    let filming = filming.map_or_else(default, |f| *f);
    // When the street lamps are lit.
    let dark = shine.rows[14].x > 0.35;
    let player = player.single().ok();
    for (entity, craft, body, vehicle, pedals, cast) in &boats {
        let m = &yard.0[craft.kind].model;
        let mut tag = vehicle.paint & 0x00ff_ffff;
        let own = player.is_some() && vehicle.seats[0] == player;
        let burn = lanterns_burn(vehicle, own, dark);
        if burn || !own && vehicle.seats[0].is_some() {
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
            let mut piece = |mesh: &Handle<Mesh>, name: &str| {
                let looks = (Mesh3d(mesh.clone()), MeshMaterial3d(stage.material.clone()), MeshTag::new(tag));
                let mut piece = commands.spawn((looks, Transform::IDENTITY, Visibility::Inherited, ChildOf(root)));
                if name == "glass" {
                    piece.insert(Clear::Glass);
                }
                piece.id()
            };
            let parts = stage.parts[craft.kind].iter().zip(&m.parts).map(|(mesh, part)| piece(mesh, &part.name)).collect();
            let lamps = (m.id == "harbour_patrol").then(|| [0, 1].map(|k| piece(&stage.lamps[k], "lamp")));
            let lanterns = piece(&stage.lanterns[craft.kind], "lanterns");
            let chain = piece(&stage.chains[craft.kind], "chain");
            Shown { root, parts, lamps, lanterns, chain, wake: Wake::default(), away: false, inscription: None }
        });
        let boat = Boat { at: body.at, yaw: body.yaw, ..craft.boat };
        shown.away = filming.hides(cast);
        // In a sequence the others lie still.
        if cast || !filming.on {
            shown.wake.follow(&boat, m, clock.seconds);
        }
        // New ones have their pieces from the next frame on.
        let Ok((mut root, mut seen, _)) = pieces.get_mut(shown.root) else { continue };
        let distance = if shown.away { f32::INFINITY } else { body.at.distance(view.eye) };
        budget.update(shown, distance, craft, vehicle.paint, m, &stage, &mut meshes, &mut commands);
        let near = distance < SEEN;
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
            let (translation, rotation, scale) = boat.part_drawn(m, part);
            place.set_if_neq(Transform { translation, rotation, scale });
        }
        if let Ok((_, mut seen, _)) = pieces.get_mut(shown.lanterns) {
            seen.set_if_neq(if burn { Visibility::Inherited } else { Visibility::Hidden });
        }
        if let Ok((_, mut seen, _)) = pieces.get_mut(shown.chain) {
            let anchored = craft.boat.tied.is_some() && !craft.boat.sunk && !crate::berths::alongside(flat(body.at));
            seen.set_if_neq(if anchored { Visibility::Inherited } else { Visibility::Hidden });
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

/// The bodies are drawn after [`light`], and their shadows are known only then.
fn shade(shades: Res<Shades>, mut live: ResMut<Live>) {
    live.cast.rows = shades.0;
}

/// The uniform, the grid under the camera, and whether the card blends the water and the glass of boats.
fn light(
    stage: Option<Res<Stage>>,
    (sea, shine, murk, view): (Res<Sea>, Res<Shine>, Res<Murk>, Res<View>),
    boats: Query<(&Craft, &Body)>,
    mut live: ResMut<Live>,
    mut grid: Query<&mut Transform, With<Grid>>,
    mut clear: Query<(&mut MeshMaterial3d<WaterMaterial>, &Clear)>,
    mut near: Local<Vec<(f32, Boat, usize)>>,
) {
    let Some(stage) = stage else { return };
    for mut place in &mut grid {
        let at = (flat(view.eye) / mesh::SNAP).round() * mesh::SNAP;
        place.set_if_neq(Transform::from_xyz(at.x, SEA, at.y));
    }
    let mut look = shine.rows;
    murk.dim(&mut look);
    let soft = sheer(&look);
    for (mut material, of) in &mut clear {
        let blended = if *of == Clear::Water { &stage.soft } else { &stage.pane };
        material.set_if_neq(MeshMaterial3d(if soft { blended } else { &stage.material }.clone()));
    }
    let rows = &mut live.block.rows;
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
        // Once with dots, once as blended water and once as glass, for these are three programs.
        let [(hard, true), (soft, true), (pane, true)] = &all[..] else { panic!("{all:?}") };
        let of = |h: &Handle<WaterMaterial>| world.resource::<Assets<WaterMaterial>>().get(h).unwrap().clone();
        assert_eq!([hard, soft, pane].map(|h| of(h).alpha_mode()), [AlphaMode::Opaque, AlphaMode::Blend, AlphaMode::Blend]);
        assert!(of(soft).depth_bias() < of(pane).depth_bias(), "what lies under the water is seen through the glass over it");
        let skins = of(hard).skins;
        let layers = world.resource::<Assets<Image>>().get(&skins).unwrap().texture_descriptor.size.depth_or_array_layers;
        assert!(layers > 1, "or the card would take it for a plain texture, and the shader wants a list of them");

        world.run_system_once(set_stage).unwrap();
        let left: Vec<bool> = drawn.iter(&world).map(|(_, warm)| warm).collect();
        assert_eq!(left, [false; 2], "the sea and the foam");
    }

    /// Low quality and the outlines keep the dots, and then nothing is drawn blended.
    #[test]
    fn the_card_blends_the_sea_the_lake_and_glass_where_it_may() {
        let mut world = World::new();
        world.init_resource::<Assets<Mesh>>();
        world.init_resource::<Assets<Image>>();
        world.init_resource::<Assets<WaterMaterial>>();
        let yard = Yard::read(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/boats"));
        let boat = Craft::staged(&yard, "heron_cruiser", 0xff_ffff, Vec3::new(700.0, SEA, 0.0)).unwrap();
        world.spawn(boat);
        world.insert_resource(yard);
        world.init_resource::<Sea>();
        world.init_resource::<Murk>();
        world.init_resource::<Shine>();
        world.init_resource::<Clock>();
        world.init_resource::<OwnHelm>();
        world.init_resource::<Fleet>();
        world.init_resource::<Live>();
        world.insert_resource(View { eye: Vec3::new(650.0, 2.0, 0.0), ..default() });
        world.run_system_once(set_stage).unwrap();
        world.run_system_once(fleet).unwrap();
        let mut pieces = world.query_filtered::<Entity, With<MeshTag>>();
        let mut tables: Vec<_> = pieces.iter(&world).map(|e| world.entity(e).archetype().table_id()).collect();
        assert!(tables.len() > 1, "a boat has a hull and glass");
        tables.dedup();
        assert_eq!(tables.len(), 1, "a table of its own for glass would cost every frame");
        for (quality, outline, blended) in [(0.0, 0.0, 0), (1.0, 0.0, 1), (2.0, 0.0, 1), (2.0, 1.0, 0)] {
            let mut shine = world.resource_mut::<Shine>();
            (shine.rows[8].w, shine.rows[15].w) = (quality, outline);
            world.run_system_once(fleet).unwrap();
            world.run_system_once(light).unwrap();
            let [soft, pane] = [&world.resource::<Stage>().soft, &world.resource::<Stage>().pane].map(Handle::clone);
            let mut drawn = world.query::<&MeshMaterial3d<WaterMaterial>>();
            let count = |h: &Handle<WaterMaterial>| drawn.iter(&world).filter(|m| m.0 == *h).count();
            // The sea and the lake, and one part of the boat.
            assert_eq!([&soft, &pane].map(count), [2 * blended, blended], "{quality} {outline}");
            let rows = world.resource::<Live>().block.rows;
            assert_eq!((rows[8].w, rows[15].w), (quality, outline), "the shader hears of it too");
            assert!(rows[LOOK + WAVES + 1].x.abs() < 1e5, "and of the boat, which stays dry: {}", rows[LOOK + WAVES + 1]);
        }
    }

    /// Else the card would draw nothing with it.
    #[test]
    fn the_material_binds_what_the_shader_asks_for() {
        let shader = include_str!("../../../../assets/water/water.wesl");
        let entries = layout();
        assert_eq!(shader.matches("@binding(").count(), entries.len());
        for e in entries {
            let asked = shader.split_once(&format!("@binding({})", e.binding)).expect("a binding too many").1;
            let asked = asked.split(';').next().unwrap();
            let fits = match e.ty {
                BindingType::Buffer { min_binding_size, .. } => {
                    let rows = if e.binding == 0 { ROWS } else { SHADE_LIST };
                    asked.contains("var<uniform>") && min_binding_size.map(|s| s.get()) == Some(rows as u64 * 16)
                }
                BindingType::Texture { view_dimension: TextureViewDimension::D2Array, .. } => asked.contains("texture_2d_array<f32>"),
                BindingType::Sampler(_) => asked.ends_with("sampler"),
                _ => false,
            };
            assert!(fits, "{}: {asked}", e.binding);
        }
    }
}
