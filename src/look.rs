//! The look: one material for the whole game, its texture array (drawn here in code, plus the car skins), and the mesh builder.

use bevy::{
    asset::RenderAssetUsages,
    camera::primitives::Aabb,
    ecs::system::{SystemParamItem, lifetimeless::SRes},
    image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    mesh::{Indices, MeshVertexAttribute, MeshVertexBufferLayoutRef, PrimitiveTopology, VertexAttributeValues},
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    reflect::TypePath,
    render::{
        Extract, ExtractSchedule, Render, RenderApp, RenderSystems,
        render_asset::RenderAssets,
        render_resource::{
            AsBindGroup, AsBindGroupError, BindGroupBuilder, BindGroupLayout, BindGroupLayoutEntry, BindingType, BufferBindingType,
            Extent3d, RenderPipelineDescriptor, SamplerBindingType, ShaderStages, ShaderType, SpecializedMeshPipelineError,
            TextureDimension, TextureFormat, TextureSampleType, TextureUsages, TextureViewDimension, UniformBuffer,
            UnpreparedBindingResource, VertexFormat,
        },
        renderer::{RenderDevice, RenderQueue},
        texture::GpuImage,
    },
    shader::ShaderRef,
};

// ---- vertex codes (assets/sky/retro.wesl has the same list) --------------------------------------------------------
pub const PLAIN: u8 = 0;
pub const LIT_WARM: u8 = 1;
pub const DARK_GLASS: u8 = 2;
pub const CURTAIN: u8 = 3;
pub const LAMP: u8 = 4;
pub const SKY: u8 = 5;
pub const CAR: u8 = 6;
pub const BLOB: u8 = 7;
/// Like a car, but painted in the colour of the vertex, not of the tag: the second colour.
pub const COAT: u8 = 8;
pub const LIT_COOL: u8 = 9;
/// Like a car, but only every other pixel is there: panes of aircraft.
pub const PANE: u8 = 10;
/// Its normals point away from the middle, and the shader keeps it a pixel wide far away.
pub const TRUNK: u8 = 11;
/// The round that turning blades go through, see [`oc_air::shape::Swept`].
pub const DISC: u8 = oc_air::shape::DISC;
/// Shines in its own colour, by day and by night.
pub const GLOW: u8 = 13;
/// 16 + phase (0..8) * 6 + axis * 3 + lamp (0 red, 1 amber, 2 green).
pub const SIGNAL: u8 = 16;

// ---- mesh tags ----------------------------------------------------------------------------------------------------------
pub const TAG_DETAIL: u32 = 0x0100_0000;
pub const TAG_BRAKE: u32 = 0x0200_0000;
pub const TAG_LAMPS: u32 = 0x0400_0000;
pub const TAG_SEE_THROUGH: u32 = 0x0800_0000;
/// The low 24 bits are a colour; the object also takes the baked ground shadow.
pub const TAG_TINT: u32 = 0x1000_0000;
/// Times 0 to 3: how dark the glass of a car is.
pub const TAG_SHADE: u32 = 0x2000_0000;
/// The inside of a room: drawn a little nearer than it is, so that no bare wall shows through its lining.
pub const TAG_ROOM: u32 = 0x8000_0000;

/// Texture layers. `CARS` is the first of the car skins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Layer {
    Plain,
    Asphalt,
    Pavement,
    Kerb,
    Grass,
    Stucco,
    Concrete,
    Block,
    Membrane,
    RoofTile,
    Glass,
    Leaf,
    Bark,
    Curtain,
    Ground,
    /// Indoors: dark and light squares of half a metre.
    Checker,
    /// Boards of a quarter of a metre, along the first axis.
    Boards,
    /// Tiles of a quarter of a metre.
    Tiles,
    /// A hung ceiling of plates.
    Plates,
    /// Full shelves: tins and boxes, bottles, machines.
    Goods,
    Bottles,
    Gear,
    /// Steel under a car: seams, dirt and rust, 32 texels a metre.
    Underside,
    Cars,
}
/// One texture tile covers this many metres.
pub const TILE: f32 = 8.0;
const N: usize = 128;
const _: () = assert!(N == oc_bodywork::underside::TEXELS);

// ---- material -----------------------------------------------------------------------------------------------------------

/// The uniform of `assets/sky/retro.wesl`: the light as the sky crate writes it, and in rows 2, 3 and 6 to 8 what only core knows.
#[derive(ShaderType, Clone, Copy, Debug)]
pub struct Look {
    pub rows: [Vec4; oc_sky::wants::BLOCK],
}
impl Default for Look {
    fn default() -> Look {
        Look { rows: oc_sky::wants::Light::default().block() }
    }
}

/// The one material. It only names its pictures: a material that changes makes Bevy extract and check every mesh that wears it
/// again, and all of the city does. What changes from frame to frame is in [`Live`].
#[derive(Asset, TypePath, Debug, Clone)]
pub struct Retro {
    pub skins: Handle<Image>,
    pub baked: Handle<Image>,
}
pub const BULBS: usize = 8;
/// So many rooms are drawn and lit at once.
pub const ROOMS: usize = 3;

/// The numbers of the shader for this frame. They go straight into buffers that the material's bind group already holds.
#[derive(Resource, Clone, Copy, Debug)]
pub struct Live {
    pub look: Look,
    /// Four broken street lamps, two in each vector.
    pub dark: [Vec4; 2],
    /// The nearest lamps that are not part of the baked light: where the bulb is, and how far it reaches. 0 ends the list.
    pub bulbs: [Vec4; BULBS],
    /// The nearest rooms, three vectors each as `oc_interiors::Room::light` gives them. A ceiling at 0 ends the list.
    pub rooms: [Vec4; 3 * ROOMS],
}
impl Default for Live {
    fn default() -> Live {
        Live { look: Look::default(), dark: [Vec4::splat(1e5); 2], bulbs: [Vec4::ZERO; BULBS], rooms: [Vec4::ZERO; 3 * ROOMS] }
    }
}

/// [`Live`] on the graphics card.
#[derive(Resource)]
pub struct LiveBuffers {
    look: UniformBuffer<Look>,
    dark: UniformBuffer<[Vec4; 2]>,
    bulbs: UniformBuffer<[Vec4; BULBS]>,
    rooms: UniformBuffer<[Vec4; 3 * ROOMS]>,
}
impl Default for LiveBuffers {
    fn default() -> LiveBuffers {
        let Live { look, dark, bulbs, rooms } = Live::default();
        LiveBuffers { look: look.into(), dark: dark.into(), bulbs: bulbs.into(), rooms: rooms.into() }
    }
}

fn extract_live(live: Extract<Res<Live>>, mut buffers: ResMut<LiveBuffers>) {
    buffers.look.set(live.look);
    buffers.dark.set(live.dark);
    buffers.bulbs.set(live.bulbs);
    buffers.rooms.set(live.rooms);
}

/// The first time this makes the buffers, so it runs before the material asks for them; later it writes into them.
fn write_live(mut buffers: ResMut<LiveBuffers>, device: Res<RenderDevice>, queue: Res<RenderQueue>) {
    buffers.look.write_buffer(&device, &queue);
    buffers.dark.write_buffer(&device, &queue);
    buffers.bulbs.write_buffer(&device, &queue);
    buffers.rooms.write_buffer(&device, &queue);
}

/// The material and its live numbers.
pub struct RetroPlugin;
impl Plugin for RetroPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Live>().add_plugins(MaterialPlugin::<Retro>::default());
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render
                .init_resource::<LiveBuffers>()
                .add_systems(ExtractSchedule, extract_live)
                .add_systems(Render, write_live.before(RenderSystems::PrepareAssets));
        }
    }
}

/// What `derive(AsBindGroup)` writes, but for the four buffers, which are not made anew. The numbers are those of
/// `assets/sky/retro.wesl`: 0 look, 1 and 2 skins, 3 and 4 baked light, 5 broken lamps, 6 bulbs, 7 rooms.
impl AsBindGroup for Retro {
    type Data = ();
    type Param = (SRes<RenderAssets<GpuImage>>, SRes<LiveBuffers>);

    fn label() -> &'static str {
        "Retro"
    }

    fn bind_group_data(&self) -> Self::Data {}

    fn build_bind_group(
        &self,
        _: &BindGroupLayout,
        _: &RenderDevice,
        (images, live): &mut SystemParamItem<'_, '_, Self::Param>,
        _: bool,
        output: &mut BindGroupBuilder,
    ) -> Result<(), AsBindGroupError> {
        // All is looked up before anything is handed over: a picture may not be there yet.
        let later = || AsBindGroupError::RetryNextUpdate;
        let skins = images.get(&self.skins).ok_or_else(later)?;
        let baked = images.get(&self.baked).ok_or_else(later)?;
        let look = live.look.buffer().ok_or_else(later)?;
        let dark = live.dark.buffer().ok_or_else(later)?;
        let bulbs = live.bulbs.buffer().ok_or_else(later)?;
        let rooms = live.rooms.buffer().ok_or_else(later)?;
        let to = &mut output.binding_resources;
        to.push((0, UnpreparedBindingResource::Buffer(look.clone())));
        to.push((1, UnpreparedBindingResource::TextureView(TextureViewDimension::D2Array, skins.texture_view.clone())));
        to.push((2, UnpreparedBindingResource::Sampler(SamplerBindingType::Filtering, skins.sampler.clone())));
        to.push((3, UnpreparedBindingResource::TextureView(TextureViewDimension::D2, baked.texture_view.clone())));
        to.push((4, UnpreparedBindingResource::Sampler(SamplerBindingType::Filtering, baked.sampler.clone())));
        to.push((5, UnpreparedBindingResource::Buffer(dark.clone())));
        to.push((6, UnpreparedBindingResource::Buffer(bulbs.clone())));
        to.push((7, UnpreparedBindingResource::Buffer(rooms.clone())));
        Ok(())
    }

    fn bind_group_layout_entries(_: &RenderDevice, _: bool) -> Vec<BindGroupLayoutEntry> {
        layout()
    }
}

fn layout() -> Vec<BindGroupLayoutEntry> {
    let entry = |binding, ty| BindGroupLayoutEntry { binding, visibility: ShaderStages::VERTEX_FRAGMENT, ty, count: None };
    let uniform = |size| BindingType::Buffer { ty: BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: Some(size) };
    let texture = |view_dimension| BindingType::Texture {
        multisampled: false,
        sample_type: TextureSampleType::Float { filterable: true },
        view_dimension,
    };
    let sampler = BindingType::Sampler(SamplerBindingType::Filtering);
    vec![
        entry(0, uniform(Look::min_size())),
        entry(1, texture(TextureViewDimension::D2Array)),
        entry(2, sampler),
        entry(3, texture(TextureViewDimension::D2)),
        entry(4, sampler),
        entry(5, uniform(<[Vec4; 2]>::min_size())),
        entry(6, uniform(<[Vec4; BULBS]>::min_size())),
        entry(7, uniform(<[Vec4; 3 * ROOMS]>::min_size())),
    ]
}

const NORMAL_LAYER: MeshVertexAttribute = MeshVertexAttribute::new("NormalLayer", 7_304_188_201, VertexFormat::Snorm8x4);
pub(crate) const COLOUR_CODE: MeshVertexAttribute = MeshVertexAttribute::new("ColourCode", 7_304_188_202, VertexFormat::Unorm8x4);

impl Material for Retro {
    fn vertex_shader() -> ShaderRef {
        "sky/retro.wesl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "sky/retro.wesl".into()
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
        Ok(())
    }
}

/// The way to the sun of the baked shadows, the same at every hour.
pub fn sun_direction() -> Vec3 {
    Vec3::new(0.52, 0.80, 0.42).normalize()
}

// ---- textures -----------------------------------------------------------------------------------------------------------

/// A small deterministic hash, 0..1.
pub fn chance(a: i32, b: i32, c: i32) -> f32 {
    let mut h = (a as u32).wrapping_mul(0x9E37_79B1) ^ (b as u32).wrapping_mul(0x85EB_CA77) ^ (c as u32).wrapping_mul(0xC2B2_AE3D);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    (h ^ (h >> 15)) as f32 / u32::MAX as f32
}

/// Tiling value noise with `cells` cells over the texture.
fn cloud(x: usize, y: usize, cells: i32, seed: i32) -> f32 {
    let (u, v) = (x as f32 / N as f32 * cells as f32, y as f32 / N as f32 * cells as f32);
    let (i, j) = (u.floor() as i32, v.floor() as i32);
    let ease = |t: f32| t * t * (3.0 - 2.0 * t);
    let (s, t) = (ease(u.fract()), ease(v.fract()));
    let at = |a: i32, b: i32| chance(a.rem_euclid(cells), b.rem_euclid(cells), seed);
    let top = at(i, j) + (at(i + 1, j) - at(i, j)) * s;
    let low = at(i, j + 1) + (at(i + 1, j + 1) - at(i, j + 1)) * s;
    top + (low - top) * t
}

/// One texel of a drawn layer. 0.5 leaves the vertex colour as it is; 16 texels are a metre.
fn texel(layer: Layer, x: usize, y: usize) -> [f32; 4] {
    let (xi, yi) = (x as i32, y as i32);
    let speck = chance(xi, yi, layer as i32) - 0.5;
    let grey = |v: f32| [v, v, v, 1.0];
    match layer {
        Layer::Plain => grey(0.5 + speck * 0.02),
        Layer::Asphalt => {
            let patch = cloud(x, y, 4, 1) - 0.5;
            let stone = if chance(xi, yi, 91) > 0.93 { 0.10 } else { 0.0 };
            // A few wandering cracks.
            let crack = (cloud(x, y, 6, 5) - 0.5).abs() < 0.012 && cloud(x, y, 3, 6) > 0.55;
            grey(0.49 + patch * 0.10 + speck * 0.10 + stone - if crack { 0.15 } else { 0.0 })
        }
        Layer::Pavement => {
            let (i, j) = (xi / 32, yi / 32);
            let joint = x.is_multiple_of(32) || y.is_multiple_of(32);
            let stain = (cloud(x, y, 7, 8) - 0.62).max(0.0) * 0.35;
            grey(0.5 + (chance(i, j, 3) - 0.5) * 0.07 + speck * 0.06 - stain - if joint { 0.13 } else { 0.0 })
        }
        Layer::Kerb => grey(0.5 + speck * 0.08 - if x.is_multiple_of(32) { 0.12 } else { 0.0 }),
        Layer::Grass => {
            let v = 0.47 + (cloud(x, y, 8, 2) - 0.5) * 0.2 + speck * 0.24;
            [v * 1.02, v * 1.04, v * 0.92, 1.0]
        }
        Layer::Stucco => {
            // Rain streaks down the wall, and an uneven coat.
            let streak = (cloud(x, 0, 32, 14) - 0.5) * 0.05 + (cloud(x, y, 5, 4) - 0.5) * 0.07;
            grey(0.5 + streak + speck * 0.045)
        }
        Layer::Concrete => {
            let joint = x.is_multiple_of(64) || y.is_multiple_of(64);
            let hole = (x % 64 == 8 || x % 64 == 56) && (y % 64 == 8 || y % 64 == 56);
            grey(0.5 + (cloud(x, y, 6, 9) - 0.5) * 0.09 + speck * 0.05 - if joint { 0.12 } else { 0.0 } - if hole { 0.16 } else { 0.0 })
        }
        Layer::Block => {
            let course = yi / 4;
            let shifted = xi + if course % 2 == 0 { 0 } else { 4 };
            let mortar = y.is_multiple_of(4) || shifted % 8 == 0;
            let brick = (chance(shifted.rem_euclid(128) / 8, course, 7) - 0.5) * 0.14;
            grey(if mortar { 0.40 } else { 0.51 + brick } + speck * 0.03)
        }
        Layer::Membrane => {
            let seam = x.is_multiple_of(32);
            grey(0.5 + (cloud(x, y, 5, 11) - 0.5) * 0.12 + speck * 0.07 - if seam { 0.08 } else { 0.0 })
        }
        Layer::RoofTile => {
            let row = yi / 6;
            let edge = y % 6 == 5;
            let hump = ((x + if row % 2 == 0 { 0 } else { 2 }) % 4) as f32 / 3.0;
            grey(0.43 + hump * 0.12 + (chance(xi / 4, row, 12) - 0.5) * 0.10 - if edge { 0.16 } else { 0.0 })
        }
        Layer::Glass => grey(0.5 + if (xi + yi * 2).rem_euclid(64) < 9 { 0.08 } else { 0.0 }),
        Layer::Leaf => {
            let v = 0.46 + (cloud(x, y, 16, 13) - 0.5) * 0.34 + speck * 0.26;
            [v * 1.03, v * 1.03, v * 0.9, 1.0]
        }
        Layer::Bark => grey(0.48 + (cloud(x, y / 4, 32, 15) - 0.5) * 0.3 + speck * 0.08),
        Layer::Curtain => {
            // Alpha marks the glass; the rest is mullions and floor bands.
            let (u, v) = (x % 64, y % 64);
            if v >= 54 {
                [0.62, 0.63, 0.64, 0.0]
            } else if u % 32 < 2 || v == 53 {
                [0.36, 0.37, 0.39, 0.0]
            } else {
                let sheen = if (u + v) % 40 < 6 { 0.07 } else { 0.0 } + (chance(xi / 32, yi / 64, 21) - 0.5) * 0.08;
                [0.47 + sheen, 0.5 + sheen, 0.53 + sheen, 1.0]
            }
        }
        Layer::Ground => {
            let v = 0.48 + (cloud(x, y, 9, 16) - 0.5) * 0.18 + speck * 0.16;
            [v * 1.02, v, v * 0.95, 1.0]
        }
        Layer::Checker => {
            let light = (xi / 8 + yi / 8) % 2 == 0;
            grey(if light { 0.55 } else { 0.27 } + (chance(xi / 8, yi / 8, 31) - 0.5) * 0.05 + speck * 0.03)
        }
        Layer::Boards => {
            let (row, joint) = (yi / 4, y % 4 == 3);
            let end = (xi + (chance(row, 0, 32) * 64.0) as i32) % 64 == 0;
            let own = (chance(row, 1, 33) - 0.5) * 0.10 + (cloud(x, y, 32, 34) - 0.5) * 0.06;
            grey(0.52 + own + speck * 0.05 - if joint { 0.10 } else { 0.0 } - if end { 0.12 } else { 0.0 })
        }
        Layer::Tiles => {
            let joint = x.is_multiple_of(4) || y.is_multiple_of(4);
            grey(if joint { 0.42 } else { 0.52 + (chance(xi / 4, yi / 4, 35) - 0.5) * 0.06 } + speck * 0.015)
        }
        Layer::Plates => {
            let joint = x.is_multiple_of(16) || y.is_multiple_of(16);
            let hole = chance(xi, yi, 36) > 0.9;
            grey(if joint { 0.36 } else { 0.52 } - if hole { 0.05 } else { 0.0 } + (chance(xi / 16, yi / 16, 37) - 0.5) * 0.03)
        }
        Layer::Goods | Layer::Bottles | Layer::Gear => {
            // Shelves of half a metre; the lowest begins at the foot of the box. Here the colours are the things' own.
            let (up, shelf) = ((127 - yi) % 8, (127 - yi) / 8);
            let own = |hex: u32, light: f32| {
                let [r, g, b] = rgb(hex).map(|v| v as f32 / 255.0 * 0.5 * light);
                [r, g, b, 1.0]
            };
            let wide = [4, 3, 8][layer as usize - Layer::Goods as usize];
            let (i, along) = (xi / wide, xi % wide);
            let pick = |of: &[u32]| of[(chance(i, shelf, 41 + layer as i32) * of.len() as f32) as usize % of.len()];
            let tall = 4 + (chance(i, shelf, 45) * 3.0) as i32;
            if up == 0 {
                return own(0x8f8878, 1.0);
            }
            match layer {
                Layer::Goods if up <= tall && along < 3 => {
                    let label = up == 2 || up == 3;
                    let colour = pick(&[0xb8453a, 0xd9a93c, 0x4f8a5a, 0x3f6f9a, 0xd9d0b8, 0x8a4f7a, 0xc9743a, 0x5f9aa0]);
                    if label && i % 2 == 0 { own(0xe6dfc8, 0.95) } else { own(colour, 1.0 - along as f32 * 0.12) }
                }
                Layer::Bottles if up <= 4 && along < 2 || up <= tall.min(6) && along == 0 => {
                    let colour = pick(&[0x4a7a4a, 0x7a4a2a, 0xc9964a, 0x8fb0a8, 0x6a2f35, 0xd8d4c0]);
                    if up == 2 && along == 1 { own(0xe0d6b8, 0.9) } else { own(colour, 1.0 - along as f32 * 0.2) }
                }
                Layer::Gear if up <= tall && along < 7 => {
                    let screen = up >= 2 && up < tall && (1..5).contains(&along);
                    let glow = pick(&[0x5fa0b0, 0x39424a, 0x7fae7a, 0x39424a, 0xb08a4a]);
                    let case = pick(&[0x4a4d52, 0x6d6a62, 0x3a3436, 0x8a857a]);
                    if screen {
                        own(glow, 1.0)
                    } else if along == 6 && up == 2 {
                        own(0xd8574a, 1.0)
                    } else {
                        own(case, 1.0)
                    }
                }
                _ => own(0x3a352f, 0.9),
            }
        }
        Layer::Underside => {
            let [r, g, b] = oc_bodywork::underside::texel(x, y);
            [r, g, b, 1.0]
        }
        Layer::Cars => grey(0.5),
    }
}

const DRAWN: [Layer; Layer::Cars as usize] = [
    Layer::Plain,
    Layer::Asphalt,
    Layer::Pavement,
    Layer::Kerb,
    Layer::Grass,
    Layer::Stucco,
    Layer::Concrete,
    Layer::Block,
    Layer::Membrane,
    Layer::RoofTile,
    Layer::Glass,
    Layer::Leaf,
    Layer::Bark,
    Layer::Curtain,
    Layer::Ground,
    Layer::Checker,
    Layer::Boards,
    Layer::Tiles,
    Layer::Plates,
    Layer::Goods,
    Layer::Bottles,
    Layer::Gear,
    Layer::Underside,
];

/// Half-size copy. Codes in alpha survive because a mip texel is one of its four sources there, and their mean in colour.
fn halve(from: &[u8], size: usize, pick: bool) -> Vec<u8> {
    let half = size / 2;
    let mut out = Vec::with_capacity(half * half * 4);
    for y in 0..half {
        for x in 0..half {
            let at = |dx: usize, dy: usize| ((y * 2 + dy) * size + x * 2 + dx) * 4;
            let four = [at(0, 0), at(1, 0), at(0, 1), at(1, 1)];
            if pick {
                // The commonest code wins, ties go to the first; then the mean of the texels that have it.
                let count = |code: u8| four.iter().filter(|&&i| from[i + 3] == code).count();
                let code = four.iter().map(|&i| from[i + 3]).max_by_key(|&c| (count(c), c)).unwrap();
                let same: Vec<usize> = four.into_iter().filter(|&i| from[i + 3] == code).collect();
                for k in 0..3 {
                    out.push((same.iter().map(|&i| from[i + k] as usize).sum::<usize>() / same.len()) as u8);
                }
                out.push(code);
            } else {
                for k in 0..4 {
                    out.push((four.iter().map(|&i| from[i + k] as usize).sum::<usize>() / 4) as u8);
                }
            }
        }
    }
    out
}

/// The texture array with hand-made mips: the drawn layers, then one skin per car.
pub fn skins(cars: &[Vec<u8>]) -> Image {
    let mips = N.ilog2() + 1;
    let mut data = Vec::new();
    let mut add = |first: Vec<u8>, pick: bool| {
        let (mut level, mut size) = (first, N);
        loop {
            data.extend_from_slice(&level);
            if size == 1 {
                break;
            }
            level = halve(&level, size, pick);
            size /= 2;
        }
    };
    for layer in DRAWN {
        let mut first = Vec::with_capacity(N * N * 4);
        for y in 0..N {
            for x in 0..N {
                first.extend(texel(layer, x, y).map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8));
            }
        }
        add(first, layer == Layer::Curtain);
    }
    for skin in cars {
        assert_eq!(skin.len(), N * N * 4, "a car skin has the wrong size");
        add(skin.clone(), true);
    }
    let size = Extent3d { width: N as u32, height: N as u32, depth_or_array_layers: (DRAWN.len() + cars.len()) as u32 };
    let mut image = Image::new_uninit(size, TextureDimension::D2, TextureFormat::Rgba8Unorm, RenderAssetUsages::RENDER_WORLD);
    image.texture_descriptor.mip_level_count = mips;
    image.texture_descriptor.usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST;
    image.data = Some(data);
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

/// Reads a car skin.
pub fn read_skin(path: &std::path::Path) -> Result<Vec<u8>, String> {
    let file = std::fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut reader = png::Decoder::new(std::io::BufReader::new(file)).read_info().map_err(|e| format!("{}: {e}", path.display()))?;
    let mut data = vec![0; reader.output_buffer_size().unwrap_or(0)];
    let info = reader.next_frame(&mut data).map_err(|e| format!("{}: {e}", path.display()))?;
    if (info.width, info.height, info.color_type) != (N as u32, N as u32, png::ColorType::Rgba) {
        return Err(format!("{}: not a {N} x {N} RGBA skin", path.display()));
    }
    Ok(data)
}

// ---- meshes -------------------------------------------------------------------------------------------------------------

pub fn rgb(hex: u32) -> [u8; 3] {
    [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8]
}

/// Collects triangles for one mesh.
#[derive(Default)]
pub struct Builder {
    positions: Vec<[f32; 3]>,
    normals: Vec<[i8; 4]>,
    uvs: Vec<[f32; 2]>,
    colours: Vec<[u8; 4]>,
    indices: Vec<u32>,
    min: Vec3,
    max: Vec3,
    /// Boxes begin so far along in their texture.
    pub shift: f32,
}

/// How a face is painted.
#[derive(Clone, Copy)]
pub struct Paint {
    pub colour: [u8; 3],
    pub code: u8,
    pub layer: u8,
}

impl Paint {
    pub fn new(hex: u32, layer: Layer) -> Paint {
        Paint { colour: rgb(hex), code: PLAIN, layer: layer as u8 }
    }
    pub fn code(self, code: u8) -> Paint {
        Paint { code, ..self }
    }
}

impl Builder {
    pub fn is_empty(&self) -> bool {
        self.positions.is_empty()
    }
    pub fn triangles(&self) -> usize {
        self.indices.len() / 3
    }

    pub fn vertex(&mut self, p: Vec3, n: Vec3, uv: Vec2, paint: Paint) -> u32 {
        if self.positions.is_empty() {
            (self.min, self.max) = (p, p);
        }
        self.min = self.min.min(p);
        self.max = self.max.max(p);
        let q = (n * 127.0).round();
        self.positions.push(p.to_array());
        self.normals.push([q.x as i8, q.y as i8, q.z as i8, paint.layer as i8]);
        self.uvs.push(uv.to_array());
        self.colours.push([paint.colour[0], paint.colour[1], paint.colour[2], paint.code]);
        self.positions.len() as u32 - 1
    }

    /// Four corners, counter-clockwise from outside.
    pub fn quad(&mut self, corners: [Vec3; 4], uvs: [Vec2; 4], paint: Paint) {
        let n = (corners[1] - corners[0]).cross(corners[3] - corners[0]).normalize_or(Vec3::Y);
        let i = self.vertex(corners[0], n, uvs[0], paint);
        for k in 1..4 {
            self.vertex(corners[k], n, uvs[k], paint);
        }
        self.indices.extend([i, i + 1, i + 2, i, i + 2, i + 3]);
    }

    pub fn triangle(&mut self, corners: [Vec3; 3], uvs: [Vec2; 3], paint: Paint) {
        let n = (corners[1] - corners[0]).cross(corners[2] - corners[0]).normalize_or(Vec3::Y);
        let i = self.vertex(corners[0], n, uvs[0], paint);
        self.vertex(corners[1], n, uvs[1], paint);
        self.vertex(corners[2], n, uvs[2], paint);
        self.indices.extend([i, i + 1, i + 2]);
    }

    /// A level rectangle, seen from above, textured by its place in the world.
    pub fn floor(&mut self, x0: f32, z0: f32, x1: f32, z1: f32, y: f32, paint: Paint) {
        let p = [(x0, z0), (x0, z1), (x1, z1), (x1, z0)];
        self.quad(p.map(|(x, z)| Vec3::new(x, y, z)), p.map(|(x, z)| Vec2::new(x, z) / TILE), paint);
    }

    /// A box by centre, half size and axes. `faces` are the bits +x -x +y -y +z -z; the top may have its own paint.
    pub fn cuboid(&mut self, c: Vec3, h: Vec3, axes: Mat3, faces: u8, side: Paint, top: Paint) {
        let (x, y, z) = (axes.x_axis, axes.y_axis, axes.z_axis);
        // Texture coordinates count from the box's own lower corner, so a wall's courses start at its foot.
        for (bit, n, u, v, hn, hu, hv) in [
            (1, x, -z, y, h.x, h.z, h.y),
            (2, -x, z, y, h.x, h.z, h.y),
            (4, y, x, -z, h.y, h.x, h.z),
            (8, -y, x, z, h.y, h.x, h.z),
            (16, z, x, y, h.z, h.x, h.y),
            (32, -z, -x, y, h.z, h.x, h.y),
        ] {
            if faces & bit == 0 {
                continue;
            }
            let on = c + n * hn;
            let corners = [on - u * hu - v * hv, on + u * hu - v * hv, on + u * hu + v * hv, on - u * hu + v * hv];
            let (w, t) = (hu * 2.0 / TILE, hv * 2.0 / TILE);
            let s = self.shift;
            let uvs = [Vec2::new(s, 0.0), Vec2::new(s + w, 0.0), Vec2::new(s + w, -t), Vec2::new(s, -t)];
            self.quad(corners, uvs, if bit == 4 { top } else { side });
        }
    }

    pub fn block(&mut self, c: Vec3, size: Vec3, paint: Paint) {
        self.cuboid(c, size / 2.0, Mat3::IDENTITY, 0x3f, paint, paint);
    }

    /// A box whose top and bottom differ: the character's limbs. The origin is `foot`, `up` its height.
    pub fn taper(&mut self, foot: Vec3, low: Vec2, high: Vec2, up: f32, shift: f32, paint: Paint) {
        let ring = |s: Vec2, y: f32, dz: f32| {
            [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, z)| foot + Vec3::new(x * s.x / 2.0, y, z * s.y / 2.0 + dz))
        };
        let (a, b) = (ring(low, 0.0, 0.0), ring(high, up, shift));
        let uv = [Vec2::ZERO; 4];
        self.quad([a[0], a[1], a[2], a[3]], uv, paint);
        self.quad([b[3], b[2], b[1], b[0]], uv, paint);
        for i in 0..4 {
            let j = (i + 1) % 4;
            self.quad([a[j], a[i], b[i], b[j]], uv, paint);
        }
    }

    /// An upright prism between two radii, open below, closed above.
    #[allow(clippy::too_many_arguments)]
    pub fn cone(&mut self, foot: Vec3, r0: f32, r1: f32, height: f32, sides: usize, turn: f32, paint: Paint, cap: bool) {
        let ring = |r: f32, y: f32, i: usize| {
            let a = turn + i as f32 / sides as f32 * std::f32::consts::TAU;
            foot + Vec3::new(a.sin() * r, y, a.cos() * r)
        };
        for i in 0..sides {
            let j = i + 1;
            let (u0, u1) = (i as f32 * 0.09, j as f32 * 0.09);
            let v = height / TILE;
            if r1 > 0.001 {
                self.quad(
                    [ring(r0, 0.0, i), ring(r0, 0.0, j), ring(r1, height, j), ring(r1, height, i)],
                    [Vec2::new(u0, 0.0), Vec2::new(u1, 0.0), Vec2::new(u1, -v), Vec2::new(u0, -v)],
                    paint,
                );
                if cap {
                    let top = foot + Vec3::Y * height;
                    let uv = |p: Vec3| Vec2::new(p.x, p.z) / TILE;
                    let (a, b) = (ring(r1, height, i), ring(r1, height, j));
                    self.triangle([top, a, b], [uv(top), uv(a), uv(b)], paint);
                }
            } else {
                self.triangle(
                    [ring(r0, 0.0, i), ring(r0, 0.0, j), foot + Vec3::Y * height],
                    [Vec2::new(u0, 0.0), Vec2::new(u1, 0.0), Vec2::new((u0 + u1) / 2.0, -v)],
                    paint,
                );
            }
        }
    }

    /// A round upright trunk, open at both ends, that the shader keeps a pixel wide.
    pub fn trunk(&mut self, foot: Vec3, r0: f32, r1: f32, height: f32, sides: usize, paint: Paint) {
        let paint = paint.code(TRUNK);
        for i in 0..=sides {
            let a = i as f32 / sides as f32 * std::f32::consts::TAU;
            let (n, u) = (Vec3::new(a.sin(), 0.0, a.cos()), i as f32 * 0.09);
            let low = self.vertex(foot + n * r0, n, Vec2::new(u, 0.0), paint);
            self.vertex(foot + n * r1 + Vec3::Y * height, n, Vec2::new(u, -height / TILE), paint);
            if i < sides {
                self.indices.extend([low, low + 2, low + 3, low, low + 3, low + 1]);
            }
        }
    }

    /// The finished mesh and its bounds. It lives on the GPU only.
    pub fn finish(self) -> (Mesh, Aabb) {
        let bounds = Aabb::from_min_max(self.min, self.max);
        let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
            .with_inserted_attribute(NORMAL_LAYER, VertexAttributeValues::Snorm8x4(self.normals))
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs)
            .with_inserted_attribute(COLOUR_CODE, VertexAttributeValues::Unorm8x4(self.colours))
            .with_inserted_indices(Indices::U32(self.indices));
        (mesh, bounds)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_material_binds_what_the_shader_asks_for() {
        let shader = include_str!("../assets/sky/retro.wesl");
        let entries = layout();
        assert_eq!(shader.matches("@binding(").count(), entries.len());
        for e in entries {
            let asked = shader.split_once(&format!("@binding({})", e.binding)).expect("a binding too many").1;
            let asked = asked.split(';').next().unwrap();
            let fits = match e.ty {
                BindingType::Buffer { min_binding_size, .. } => {
                    let rows = match e.binding {
                        0 => oc_sky::wants::BLOCK,
                        5 => 2,
                        6 => BULBS,
                        7 => 3 * ROOMS,
                        _ => 0,
                    };
                    asked.contains("var<uniform>") && min_binding_size.map(|s| s.get()) == Some(rows as u64 * 16)
                }
                BindingType::Texture { view_dimension: TextureViewDimension::D2Array, .. } => asked.contains("texture_2d_array<f32>"),
                BindingType::Texture { .. } => asked.contains("texture_2d<f32>"),
                BindingType::Sampler(_) => asked.ends_with("sampler"),
                _ => false,
            };
            assert!(fits, "{}: {asked}", e.binding);
        }
    }
}
