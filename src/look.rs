//! The look: one material for the whole game, its texture array (drawn here in code, plus the car skins), and the mesh builder.

use bevy::{
    asset::RenderAssetUsages,
    camera::primitives::Aabb,
    ecs::system::{SystemParamItem, lifetimeless::SRes},
    image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    mesh::{Indices, MeshTag, MeshVertexAttribute, MeshVertexBufferLayoutRef, PrimitiveTopology, VertexAttributeValues},
    pbr::{MaterialPipeline, MaterialPipelineKey, MeshPipelineKey},
    prelude::*,
    reflect::TypePath,
    render::{
        Extract, ExtractSchedule, Render, RenderApp, RenderSystems,
        render_asset::RenderAssets,
        render_resource::{
            AsBindGroup, AsBindGroupError, BindGroupBuilder, BindGroupLayout, BindGroupLayoutEntry, BindingType, BlendComponent,
            BlendFactor, BlendOperation, BlendState, BufferBindingType, Extent3d, RenderPipelineDescriptor, SamplerBindingType,
            ShaderStages, ShaderType, SpecializedMeshPipelineError, TextureDimension, TextureFormat, TextureSampleType, TextureUsages,
            TextureViewDimension, UnpreparedBindingResource, VertexFormat,
        },
        renderer::{RenderDevice, RenderQueue},
        texture::GpuImage,
    },
    shader::ShaderRef,
    sprite_render::Material2d,
};

#[cfg_attr(target_arch = "wasm32", path = "look/joined.rs")]
mod buffers;
pub use buffers::LiveBuffers;
#[cfg(any(test, target_arch = "wasm32"))]
pub(crate) mod shader;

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
/// The skin's alpha says how solid it is; the dither thins it.
pub const DECAL: u8 = 14;
/// Like TRUNK, for lines that hang.
pub const CABLE: u8 = 15;
/// 16 + phase (0..8) * 6 + axis * 3 + lamp (0 red, 1 amber, 2 green).
pub const SIGNAL: u8 = 16;
/// The light in the air under a street lamp: a line down from the bulb that the shader makes a cone turned to the eye.
pub const CONE: u8 = 64;
/// The shine round a lamp's bulb: a point that the shader makes a sprite.
pub const HALO: u8 = 65;
/// Like PLAIN, but never in the colour of the tag: what is inside a car is not painted like its outside.
pub const LINING: u8 = 66;
/// The inside of the car the player looks out of. With a car's skin it is open where that has glass, and the sun does not reach it.
pub const INSIDE: u8 = 67;
/// Leaves of a tree, see [`Builder::leaves`]: the shader draws tufts on them and frays the outline.
pub const CROWN: u8 = 68;
/// An eye of a person, see [`oc_figures::eyes`].
pub const EYE: u8 = oc_figures::eyes::EYE;
/// The light in the air from a searchlight: a line along the mesh's own z, which the shader spreads like that of [`CONE`].
pub const SEARCH: u8 = 70;
/// Like PLAIN, but bare steel: the rims of wheels.
pub const METAL: u8 = 71;
/// Like PLAIN, but thin: the sun behind it shines through.
pub const CLOTH: u8 = 72;
/// A bulb of a Christmas string: lit like GLOW, but only while the street lamps of its block burn. Where a hacker has put them out it is
/// dull, as the bulbs are by day. Codes 17 to 63 are SIGNAL.
pub const STRING_BULB: u8 = 73;
/// A card of twigs on a bare winter crown, see [`citymesh`]: drawn in winter only, with alpha cut. The shader dithers it in and out with the
/// leaves, see `winter` in assets/sky/retro.wesl.
pub const TWIG: u8 = 74;
/// A twig card that is only there near the tree: beyond about 40 pixels across the crown the shader drops it (in the vertex stage).
pub const TWIG_FAR: u8 = 75;
/// Leaves of a cherry: the same as CROWN, and in spring some of the leaves are white and pink blossom.
pub const CHERRY: u8 = 76;
/// A limb of a bare winter crown: bark, drawn in winter only.
pub const WINTER: u8 = 77;

// ---- mesh tags ----------------------------------------------------------------------------------------------------------
pub const TAG_DETAIL: u32 = 0x0100_0000;
pub const TAG_BRAKE: u32 = 0x0200_0000;
pub const TAG_LAMPS: u32 = 0x0400_0000;
/// Thin when it is near; of the body of a car the glass is open, and what stands before the driver's eyes is not drawn.
pub const TAG_SEE_THROUGH: u32 = 0x0800_0000;
/// The low 24 bits are a colour; the object also takes the baked ground shadow.
pub const TAG_TINT: u32 = 0x1000_0000;
/// Times 0 to 3: how dark the glass of a car is.
pub const TAG_SHADE: u32 = 0x2000_0000;
/// The inside of a room: drawn a little nearer than it is, so that no bare wall shows through its lining.
pub const TAG_ROOM: u32 = 0x8000_0000;
/// Alone, and without `TAG_TINT`: fur and feathers, which the shader sets off against the ground. See [`furred`].
pub const TAG_FUR: u32 = 1;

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
    /// 4 x 4 pictures with holes: lids, stains, cracks, grilles. See [`cell`].
    Decal,
    /// 4 x 4 posters.
    Poster,
    /// One big painting for a blank wall.
    Mural,
    /// Bare branches for a crown in winter: alpha 1 on a twig, 0 in the gaps. See [`twigs`]. The paintings come after it.
    Twigs,
    /// The first of the [`PICTURES`] paintings of shapes is `Twigs + 1`, see [`Paint::picture`]. The car skins come after them.
    Cars = 27 + PICTURES as u8,
}
/// Bare branches for the twig cards of a winter crown, 128 texels a tile: a main branch in each 32-texel cell, with a side twig from its middle.
/// Cells are drawn with their neighbours', and the hash wraps, so the pattern repeats without a seam. Alpha is 1 on a twig.
fn twigs(x: usize, y: usize) -> [f32; 4] {
    let p = [x as f32 + 0.5, y as f32 + 0.5];
    let (gx, gy) = ((x / 32) as i32, (y / 32) as i32);
    let mut near = f32::MAX;
    let dist = |a: [f32; 2], b: [f32; 2]| {
        let (ab, ap) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
        let t = ((ap[0] * ab[0] + ap[1] * ab[1]) / (ab[0] * ab[0] + ab[1] * ab[1] + 1e-6)).clamp(0.0, 1.0);
        let (dx, dy) = (ap[0] - ab[0] * t, ap[1] - ab[1] * t);
        (dx * dx + dy * dy).sqrt()
    };
    for dy in -1..=1 {
        for dx in -1..=1 {
            let (cx, cy) = (gx + dx, gy + dy);
            let (wx, wy) = (cx.rem_euclid(4), cy.rem_euclid(4));
            let origin = [cx as f32 * 32.0, cy as f32 * 32.0];
            // Three branches in each cell, each with a side twig, so the crown reads as wood and not as loose bits.
            for k in 0..3 {
                let salt = 100 + 10 * k;
                let a = [origin[0] + 32.0 * chance(wx, wy, salt + 1), origin[1] + 32.0 * chance(wx, wy, salt + 2)];
                let turn = chance(wx, wy, salt + 3) * std::f32::consts::TAU;
                let len = 20.0 + 20.0 * chance(wx, wy, salt + 4);
                let b = [a[0] + turn.cos() * len, a[1] + turn.sin() * len];
                near = near.min(dist(a, b));
                let m = [a[0] + (b[0] - a[0]) * 0.55, a[1] + (b[1] - a[1]) * 0.55];
                let side = turn + if chance(wx, wy, salt + 5) > 0.5 { 0.7 } else { -0.7 };
                let c = [m[0] + side.cos() * len * 0.45, m[1] + side.sin() * len * 0.45];
                near = near.min(dist(m, c));
            }
        }
    }
    // Lines one or two texels wide, so that a card of twigs is mostly sky, and dark grey-brown, not orange.
    let twig = near < 0.9;
    let v = if twig { 0.20 + (chance(x as i32, y as i32, 106) - 0.5) * 0.05 } else { 0.0 };
    [v, v * 0.93, v * 0.88, if twig { 1.0 } else { 0.0 }]
}

/// One texture tile covers this many metres.
pub const TILE: f32 = 8.0;
const N: usize = 128;
/// The paintings of shapes for blank walls: 4 sets of colours, 3 motifs and 2 variants of their rolls, see [`picture_index`]. Each is one
/// texture layer, drawn at start-up, so that a painting is one flat face and not a stack of shapes 2 mm apart.
pub const PICTURES: usize = 24;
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
    /// What signs and shop windows throw on the ground.
    pub neon: Handle<Image>,
    /// How high the highest roof over each place is, for the snow.
    pub roofs: Handle<Image>,
    /// The card blends it with what lies behind: light in the air, glass, turning blades. Else some of its pixels are left out.
    pub soft: bool,
    /// Drawn with the program of Low quality, which has nothing in it that only the others draw. See [`Retro::plain`].
    pub low: bool,
}
impl Retro {
    /// Whether the city is drawn with Low's own program in this quality. A browser takes seconds to build a program and has one for all.
    pub fn plain(quality: u8) -> bool {
        quality == 0 && !cfg!(target_arch = "wasm32")
    }
}
pub const BULBS: usize = 8;
/// So many people behind the glass of cars can be seen at once: see [`crate::glass`].
pub const SEATED: usize = 16;
/// So many rooms are drawn and lit at once.
pub const ROOMS: usize = 3;
/// So many things that move throw a shadow at once, and the vectors of each: see [`crate::shade`].
pub const SHADES: usize = 16;
pub const SHADE_ROWS: usize = 11;

/// The numbers of the shader for this frame. They go straight into buffers that the material's bind group already holds.
#[derive(Resource, Clone, Copy, Debug)]
pub struct Live {
    pub look: Look,
    /// Four broken street lamps, two in each vector.
    pub dark: [Vec4; 2],
    /// Where the pictures of the light on the ground lie: [`crate::citymesh::Square::row`]. It shares the lamps' buffer.
    pub square: Vec4,
    /// The nearest lamps that are not part of the baked light: where the bulb is, and how far it reaches. 0 ends the list.
    pub bulbs: [Vec4; BULBS],
    /// Who sits in the nearest cars: the middle of their head, and how clear the glass before them is. 0 ends the list. It shares the
    /// bulbs' buffer.
    pub seated: [Vec4; SEATED],
    /// The nearest rooms, three vectors each as `oc_interiors::Room::light` gives them. A ceiling at 0 ends the list.
    pub rooms: [Vec4; 3 * ROOMS],
    /// The shadows of the nearest people, animals and cars, as [`crate::shade`] writes them; the first vectors of each are the bits of
    /// numbers. A strength of 0 ends the list.
    pub shades: [UVec4; SHADES * SHADE_ROWS],
    /// The blocks whose street lamps a hacker has put out: centre (x, z), reach, and how far out (0 to 1). Nothing is out at 0.
    pub blocks: [Vec4; 4],
}
impl Default for Live {
    fn default() -> Live {
        Live {
            look: Look::default(),
            dark: [Vec4::splat(1e5); 2],
            square: crate::citymesh::SQUARES[0].row(),
            bulbs: [Vec4::ZERO; BULBS],
            seated: [Vec4::ZERO; SEATED],
            rooms: [Vec4::ZERO; 3 * ROOMS],
            shades: [UVec4::ZERO; SHADES * SHADE_ROWS],
            blocks: [Vec4::ZERO; 4],
        }
    }
}
impl Live {
    /// The broken lamps and then the square of the pictures, as one list.
    fn ground(&self) -> [Vec4; 3] {
        [self.dark[0], self.dark[1], self.square]
    }
    /// The bulbs and then who sits in cars, as one list.
    fn points(&self) -> [Vec4; BULBS + SEATED] {
        std::array::from_fn(|i| if i < BULBS { self.bulbs[i] } else { self.seated[i - BULBS] })
    }
}

fn extract_live(live: Extract<Res<Live>>, mut buffers: ResMut<LiveBuffers>) {
    buffers.set(&live);
}

/// The first time this makes the buffers, so it runs before the material asks for them; later it writes into them.
fn write_live(mut buffers: ResMut<LiveBuffers>, device: Res<RenderDevice>, queue: Res<RenderQueue>) {
    buffers.write(&device, &queue);
}

/// The one material for the meshes of small animals.
pub fn furred(material: &Handle<Retro>) -> (MeshMaterial3d<Retro>, MeshTag) {
    (MeshMaterial3d(material.clone()), MeshTag::new(TAG_FUR))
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

/// What `derive(AsBindGroup)` writes, but for the five buffers, which are not made anew. The numbers are those of
/// `assets/sky/retro.wesl`: 0 look, 1 and 2 skins, 3 and 4 baked light, 5 broken lamps, 6 bulbs and who sits in cars, 7 rooms, 8 the light of signs,
/// 9 the shadows of what moves, 10 the roofs.
impl AsBindGroup for Retro {
    /// Whether it is [`Retro::low`]: that chooses the program.
    type Data = bool;
    type Param = (SRes<RenderAssets<GpuImage>>, SRes<LiveBuffers>);

    fn label() -> &'static str {
        "Retro"
    }

    fn bind_group_data(&self) -> bool {
        self.low
    }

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
        let neon = images.get(&self.neon).ok_or_else(later)?;
        let roofs = images.get(&self.roofs).ok_or_else(later)?;
        let live = live.bound(self.soft).ok_or_else(later)?;
        let to = &mut output.binding_resources;
        to.extend(live.map(|(at, buffer)| (at, UnpreparedBindingResource::Buffer(buffer.clone()))));
        to.push((1, UnpreparedBindingResource::TextureView(TextureViewDimension::D2Array, skins.texture_view.clone())));
        to.push((2, UnpreparedBindingResource::Sampler(SamplerBindingType::Filtering, skins.sampler.clone())));
        to.push((3, UnpreparedBindingResource::TextureView(TextureViewDimension::D2, baked.texture_view.clone())));
        to.push((4, UnpreparedBindingResource::Sampler(SamplerBindingType::Filtering, baked.sampler.clone())));
        to.push((8, UnpreparedBindingResource::TextureView(TextureViewDimension::D2, neon.texture_view.clone())));
        to.push((10, UnpreparedBindingResource::TextureView(TextureViewDimension::D2, roofs.texture_view.clone())));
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
    let mut all: Vec<_> = LiveBuffers::sizes().map(|(at, size)| entry(at, uniform(size))).into();
    all.extend([
        entry(1, texture(TextureViewDimension::D2Array)),
        entry(2, sampler),
        entry(3, texture(TextureViewDimension::D2)),
        entry(4, sampler),
        entry(8, texture(TextureViewDimension::D2)),
        entry(10, texture(TextureViewDimension::D2)),
    ]);
    all
}

pub(crate) const NORMAL_LAYER: MeshVertexAttribute = MeshVertexAttribute::new("NormalLayer", 7_304_188_201, VertexFormat::Snorm8x4);
pub(crate) const COLOUR_CODE: MeshVertexAttribute = MeshVertexAttribute::new("ColourCode", 7_304_188_202, VertexFormat::Unorm8x4);

impl Material for Retro {
    fn vertex_shader() -> ShaderRef {
        "sky/retro.wesl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "sky/retro.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        if self.soft { AlphaMode::Blend } else { AlphaMode::Opaque }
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
        if let Some(fragment) = descriptor.fragment.as_mut().filter(|_| key.bind_group_data) {
            fragment.shader_defs.push("LOW".into());
        }
        if key.mesh_key.intersection(MeshPipelineKey::BLEND_RESERVED_BITS) == MeshPipelineKey::BLEND_ALPHA {
            // A program of its own, so that the walls and streets do not pay for it.
            // In a browser it is the same one, see `look/joined.rs`.
            let own = (!cfg!(target_arch = "wasm32")).then(|| "SOFT".into());
            descriptor.vertex.shader_defs.extend(own.clone());
            if let Some(fragment) = descriptor.fragment.as_mut() {
                fragment.shader_defs.extend(own);
                if let Some(Some(target)) = fragment.targets.first_mut() {
                    // Alpha stays what it is: 255, or how far away it is behind this.
                    let alpha =
                        BlendComponent { src_factor: BlendFactor::Zero, dst_factor: BlendFactor::One, operation: BlendOperation::Add };
                    target.blend = Some(BlendState { alpha, ..BlendState::ALPHA_BLENDING });
                }
            }
        }
        descriptor.vertex.buffers = vec![layout.0.get_layout(&[
            Mesh::ATTRIBUTE_POSITION.at_shader_location(0),
            NORMAL_LAYER.at_shader_location(1),
            Mesh::ATTRIBUTE_UV_0.at_shader_location(2),
            COLOUR_CODE.at_shader_location(3),
        ])?];
        Ok(())
    }
}

/// What is sharp in photo mode and in the close pictures of a sequence; what lies before and behind it is blurred. Nothing is while
/// somebody plays.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Blur(pub Option<Sharp>);
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sharp {
    /// Metres from the eye; `None` is whatever stands in the middle of the picture.
    pub at: Option<f32>,
    /// The radius of a point far behind that, as a part of the picture's height.
    pub wide: f32,
}
impl Blur {
    /// `focus` of `assets/sky/lines.wesl`, for a picture so many pixels high.
    pub fn focus(&self, height: u32, lines: bool) -> Vec4 {
        let (at, wide) = self.0.map_or((0.0, 0.0), |s| (s.at.unwrap_or(0.0), s.wide * height as f32));
        Vec4::new(at, wide, f32::from(u8::from(lines)), 0.0)
    }
}

/// The small picture with dark lines drawn round what is in it, or blurred where it is not sharp, laid on the window in place of the
/// plain sprite.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct Lines {
    #[texture(0)]
    pub scene: Handle<Image>,
    /// See [`Blur::focus`].
    #[uniform(1)]
    pub focus: Vec4,
}
impl Material2d for Lines {
    fn fragment_shader() -> ShaderRef {
        "sky/lines.wesl".into()
    }
}

const NOTHING: u8 = 255;
const NEVER: f32 = 1e6;
const TAPS: usize = 64;

/// What `assets/sky/lines.wesl` makes of a picture, for one taken of the scene itself: the phone's camera and photo mode keep that one,
/// and the shader draws on the window only.
pub fn draw_plate(dots: &mut [u8], width: usize, focus: Vec4) {
    if width == 0 || !dots.len().is_multiple_of(4 * width) || dots.is_empty() {
        return;
    }
    let clear = blur(dots, width, focus);
    if focus.z > 0.5 {
        draw_lines(dots, width, &clear);
    }
}

/// Blurs it, and tells how much of a line is left at each pixel; nothing when all of them are.
fn blur(dots: &mut [u8], width: usize, focus: Vec4) -> Vec<f32> {
    let metres = |id: u8| match id {
        0 | NOTHING => NEVER,
        id if focus.z > 0.5 => ((f32::from(id & 31) + 0.5) / 3.7).exp2(),
        id => 0.25 * ((f32::from(id) - 0.5) / 18.0).exp2(),
    };
    let far: [f32; 256] = std::array::from_fn(|id| metres(id as u8));
    let light: [f32; 256] = std::array::from_fn(|c| Srgba::gamma_function(c as f32 / 255.0));
    let (last, low) = (width as i32 - 1, (dots.len() / 4 / width) as i32 - 1);
    let index = |x: i32, y: i32| (y.clamp(0, low) * width as i32 + x.clamp(0, last)) as usize;
    let at = if focus.x > 0.0 {
        focus.x
    } else {
        let middle = |i: i32| index((last + 1) / 2 + (i % 3 - 1) * 2, (low + 1) / 2 + (i / 3 - 1) * 2);
        (0..9).map(|i| far[dots[middle(i) * 4 + 3] as usize]).fold(NEVER, f32::min)
    };
    let wide = focus.y * (12.0 / at).min(1.0);
    if wide < 0.4 {
        return vec![];
    }
    let radius: [f32; 256] = std::array::from_fn(|id| ((1.0 - at / far[id]).abs() * 1.08 - 0.08).clamp(0.0, 1.5) * wide);
    let taps: [(i32, i32, f32); TAPS] = std::array::from_fn(|i| {
        let (out, round) = (((i as f32 + 0.5) / TAPS as f32).sqrt() * 1.5 * wide, i as f32 * 2.399_963);
        ((round.cos() * out + 0.5).floor() as i32, (round.sin() * out + 0.5).floor() as i32, out)
    });
    let was = dots.to_vec();
    let of = |i: usize| (Vec3::from_array([0, 1, 2].map(|c| light[was[i * 4 + c] as usize])), was[i * 4 + 3] as usize);
    let mut clear = Vec::with_capacity(was.len() / 4);
    for (i, dot) in dots.chunks_exact_mut(4).enumerate() {
        let ((mut sum, own), mut weight) = (of(i), 1.0);
        let (x, y) = ((i % width) as i32, (i / width) as i32);
        for (dx, dy, out) in taps {
            let (colour, id) = of(index(x + dx, y + dy));
            let reach = if far[id] > far[own] * 1.05 { radius[id].min(radius[own]) } else { radius[id] };
            let part = (reach - out + 0.5).clamp(0.0, 1.0);
            sum += colour * part;
            weight += part;
        }
        for (c, sum) in dot.iter_mut().zip((sum / weight).to_array()) {
            *c = (Srgba::gamma_function_inverse(sum) * 255.0).round() as u8;
        }
        let t = ((radius[own] - 0.5) / 1.5).clamp(0.0, 1.0);
        clear.push(1.0 - t * t * (3.0 - 2.0 * t));
    }
    clear
}

fn draw_lines(dots: &mut [u8], width: usize, clear: &[f32]) {
    let ids: Vec<u8> = dots.chunks_exact(4).map(|d| d[3]).collect();
    let (last, height) = (width - 1, ids.len() / width);
    let deep = |id: u8| if id == 0 { 31 } else { i32::from(id & 31) };
    for (i, dot) in dots.chunks_exact_mut(4).enumerate() {
        let (x, y, own) = (i % width, i / width, ids[i]);
        if own == NOTHING || own == 0 {
            continue;
        }
        let id = |x: usize, y: usize| ids[y * width + x];
        let around = [id((x + 1).min(last), y), id(x, (y + 1).min(height - 1)), id(x.saturating_sub(1), y), id(x, y.saturating_sub(1))];
        let here = deep(own);
        let mut line = 0.0f32;
        for (k, other) in around.into_iter().enumerate().filter(|(_, other)| *other != NOTHING) {
            let step = deep(other) - here;
            if step >= 2 {
                line = 1.0;
            } else if k < 2 && step.abs() < 2 && other >> 5 != own >> 5 {
                line = line.max(0.6);
            }
        }
        if line > 0.0 {
            let far = ((here as f32 - 17.0) / 6.0).clamp(0.0, 1.0);
            let left = 1.0 - 0.78 * line * (1.0 - far * far * (3.0 - 2.0 * far)) * clear.get(i).unwrap_or(&1.0);
            for c in &mut dot[..3] {
                let light = Srgba::gamma_function(f32::from(*c) / 255.0) * left;
                *c = (Srgba::gamma_function_inverse(light) * 255.0).round() as u8;
            }
        }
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
            // Slabs of a metre.
            let (i, j) = (xi / 16, yi / 16);
            let joint = x.is_multiple_of(16) || y.is_multiple_of(16);
            let stain = (cloud(x, y, 7, 8) - 0.62).max(0.0) * 0.35;
            grey(0.5 + (chance(i, j, 3) - 0.5) * 0.06 + speck * 0.06 - stain - if joint { 0.075 } else { 0.0 })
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
        Layer::Decal => decal(x / 32 + y / 32 * 4, x % 32, y % 32),
        Layer::Poster => poster(xi / 32 + yi / 32 * 4, x % 32, y % 32),
        Layer::Mural => mural(x, y),
        Layer::Twigs => twigs(x, y),
        Layer::Cars => grey(0.5),
    }
}

/// The places of the pictures in [`Layer::Decal`].
pub mod cell {
    pub const MANHOLE: usize = 0;
    pub const DRAIN: usize = 1;
    pub const TAR: usize = 2;
    pub const OIL: usize = 3;
    pub const CRACK: usize = 4;
    pub const LEAVES: usize = 5;
    pub const LITTER: usize = 6;
    /// Dirt that runs down a wall.
    pub const STREAK: usize = 7;
    pub const SCRAWL: usize = 8;
    pub const TAG: usize = 9;
    pub const RUST: usize = 10;
    /// Black lines of a mended road.
    pub const SEAMS: usize = 11;
    pub const GRILLE: usize = 12;
    pub const FAN: usize = 13;
    pub const HATCH: usize = 14;
    pub const DOOR: usize = 15;
}

/// The corners of a cell of a layer of 4 x 4 pictures, for [`Builder::quad`]. Half a texel stays free at the edges.
pub fn cell_uvs(cell: usize) -> [Vec2; 4] {
    let edge = 0.5 / N as f32;
    let (u, v) = ((cell % 4) as f32 / 4.0, (cell / 4) as f32 / 4.0);
    let (u0, u1, v0, v1) = (u + edge, u + 0.25 - edge, v + edge, v + 0.25 - edge);
    [Vec2::new(u0, v1), Vec2::new(u1, v1), Vec2::new(u1, v0), Vec2::new(u0, v0)]
}

/// The paint that darkens [`cell::CRACK`] on a road.
pub const CRACK_IN_ASPHALT: u32 = 0x585858;

/// A colour as a skin keeps it: 0.5 is full.
fn ink(hex: u32, solid: f32) -> [f32; 4] {
    let [r, g, b] = rgb(hex).map(|v| v as f32 / 510.0);
    [r, g, b, solid]
}
fn shaded(hex: u32, by: f32, solid: f32) -> [f32; 4] {
    let [r, g, b, a] = ink(hex, solid);
    [r * by, g * by, b * by, a]
}

/// A texel of one of the small pictures of 32 x 32. What is not there still has the picture's colour, for the mips.
fn decal(which: usize, x: usize, y: usize) -> [f32; 4] {
    let (xi, yi) = (x as i32, y as i32);
    let (u, v) = (x as f32 - 15.5, y as f32 - 15.5);
    let r = u.hypot(v);
    let speck = chance(xi, yi, 200 + which as i32);
    // Uneven round edges, the same all round the picture.
    let ragged = |much: f32| much * (cloud(x * 4, y * 4, 8, 40 + which as i32) - 0.5);
    match which {
        cell::MANHOLE => {
            let ring = r > 12.5;
            let knob = (x / 3 + y / 3).is_multiple_of(2);
            let hole = r < 2.2;
            let by = if ring {
                1.15
            } else if hole {
                0.4
            } else if knob {
                1.0
            } else {
                0.72
            };
            shaded(0x4c4a47, by, (r < 15.0) as u8 as f32)
        }
        cell::DRAIN => {
            let frame = !(3..29).contains(&x) || !(8..24).contains(&y);
            let inside = (1..31).contains(&x) && (6..26).contains(&y);
            shaded(
                0x4b4d50,
                if frame {
                    1.1
                } else if x % 4 < 2 {
                    0.9
                } else {
                    0.18
                },
                inside as u8 as f32,
            )
        }
        cell::TAR => {
            let edge = u.abs().max(v.abs()) + ragged(5.0);
            shaded(0x2c2e31, 0.9 + 0.25 * speck, if edge < 12.5 { 0.92 } else { 0.0 })
        }
        cell::OIL => shaded(0x1b1b1e, 0.9 + 0.2 * speck, (0.95 - (r + ragged(12.0)) / 15.0).clamp(0.0, 0.62)),
        cell::CRACK => {
            // Each row reaches as far aside as the next one begins, or the line would fall apart into chips.
            let line = |k: i32, at: f32| {
                let bend = |y: usize| at + (cloud(y * 4, 0, 8, k) - 0.5) * 9.0 + (cloud(y * 4, 0, 32, k + 1) - 0.5) * 2.5;
                let (a, b) = (bend(y), bend(y + 1));
                (a.min(b) - 0.5..=a.max(b) + 0.5).contains(&u)
            };
            let side = line(63, 5.0) && y > 14;
            // Full of dust on pale paving; [`CRACK_IN_ASPHALT`] over it makes it the dark line of a road.
            ink(0x7c776b, if line(61, -2.0) || side { 1.0 } else { 0.0 })
        }
        cell::LEAVES => {
            // One in a square of four texels, two texels long, its stalk end darker, and it lies in any of four ways.
            let (i, j) = (xi / 4, yi / 4);
            let roll = |k: i32| chance(i, j, 70 + k);
            let (a, b) = (xi % 4 - (roll(1) * 2.99) as i32, yi % 4 - (roll(2) * 2.99) as i32);
            let end = [(1, 0), (1, 1), (0, 1), (1, -1)][(roll(3) * 3.99) as usize];
            let there = (a, b) == (0, 0) || (a, b) == end;
            let hex = [0x7b6c3c, 0x66703c, 0x835f36][(roll(4) * 2.99) as usize];
            shaded(hex, if (a, b) == end { 0.78 } else { 1.0 }, (there && roll(0) > 0.12 + r * 0.030) as u8 as f32)
        }
        cell::LITTER => {
            // A few scraps of paper and card, none like the next, each with a fold in it.
            let (i, j) = (xi / 5, yi / 5);
            let roll = |k: i32| chance(i, j, 80 + k);
            let (wide, high) = (2 + (roll(1) * 1.99) as i32, 1 + (roll(2) * 1.99) as i32);
            let (a, b) = (xi % 5 - (roll(3) * 1.99) as i32, yi % 5 - (roll(4) * 2.99) as i32);
            // A corner is torn off.
            let there = (0..wide).contains(&a) && (0..high).contains(&b) && !(a == wide - 1 && b == 0 && high > 1);
            let hex = [0xc9c4b5, 0xb3a27c, 0xa39f94, 0x93604f][(roll(5) * 3.99) as usize];
            shaded(hex, if a == 1 { 0.82 } else { 1.0 }, (there && roll(0) > 0.80 && r < 14.0) as u8 as f32)
        }
        cell::STREAK => {
            let run = cloud(x * 4, 0, 16, 74);
            let down = 1.0 - y as f32 / (12.0 + 24.0 * run);
            let side = 1.0 - (u.abs() / 15.0).powi(2);
            ink(0x37322b, (down * side * (0.35 + 0.6 * run)).clamp(0.0, 0.6))
        }
        cell::SCRAWL | cell::TAG => {
            // Loops of a spray can, no letters.
            let first = which == cell::SCRAWL;
            let near = (0..64).any(|k| {
                let t = k as f32 / 64.0 * std::f32::consts::TAU;
                let (a, b) = if first { (3.0, 1.0) } else { (2.0, 5.0) };
                let p = Vec2::new((t - std::f32::consts::PI) * 3.4 + (t * a).sin() * 3.0, (t * a + 0.8).cos() * 6.0 + (t * b).sin() * 3.0);
                p.distance(Vec2::new(u, v)) < if first { 1.7 } else { 1.2 }
            });
            ink(0xffffff, near as u8 as f32)
        }
        cell::RUST => shaded(0x7a4a2c, 0.8 + 0.4 * speck, (0.8 - (r + ragged(14.0)) / 14.0).clamp(0.0, 0.5)),
        cell::SEAMS => {
            let across = (v + (cloud(x * 4, 0, 8, 76) - 0.5) * 5.0).abs() < 1.0;
            let along = (u - 6.0 + (cloud(y * 4, 0, 8, 77) - 0.5) * 5.0).abs() < 1.0;
            ink(0x232427, if across || along && y > 15 { 0.95 } else { 0.0 })
        }
        cell::GRILLE => {
            let frame = !(2..30).contains(&x) || !(2..30).contains(&y);
            shaded(
                0x8f9498,
                if frame {
                    1.0
                } else if y % 4 < 2 {
                    0.8
                } else {
                    0.3
                },
                1.0,
            )
        }
        cell::FAN => {
            let blade = ((v.atan2(u) * 5.0 / std::f32::consts::TAU + 5.0).fract() < 0.55) && r < 11.0;
            let by = if r > 12.0 {
                1.0
            } else if r < 2.5 {
                0.8
            } else if blade {
                0.55
            } else {
                0.22
            };
            shaded(0xb9bcb8, by * if (r - 12.0).abs() < 0.8 { 0.6 } else { 1.0 }, 1.0)
        }
        cell::HATCH => {
            let edge = u.abs().max(v.abs());
            let handle = (20..24).contains(&x) && (13..19).contains(&y);
            shaded(
                0x7e8285,
                if edge > 14.0 {
                    0.6
                } else if handle {
                    0.4
                } else {
                    0.9 + 0.12 * speck
                },
                1.0,
            )
        }
        _ => {
            // A steel service door: frame, two panels, a handle and a small window with wire.
            let frame = !(2..30).contains(&x) || y < 2;
            let window = (11..21).contains(&x) && (5..11).contains(&y);
            let handle = (25..27).contains(&x) && (15..19).contains(&y);
            let seam = y == 13 || y == 29;
            let by = if frame {
                0.55
            } else if window {
                0.35
            } else if handle {
                1.5
            } else if seam {
                0.7
            } else {
                1.0
            };
            shaded(0x6d7a78, by * (0.96 + 0.08 * speck), 1.0)
        }
    }
}

const PAPER: [u32; 5] = [0xe9dfc6, 0x1f2b46, 0xd9a441, 0xc6402f, 0x2f7f7a];
const STRONG: [u32; 5] = [0xd2452f, 0xf1c04b, 0x23304d, 0xf3e6cd, 0xf07a9a];

/// Posters without a word on them: discs, stripes, towers, palms and waves in two inks.
fn poster(which: i32, x: usize, y: usize) -> [f32; 4] {
    let (paper, strong) = (PAPER[(which % 5) as usize], STRONG[((which * 2 + which / 5) % 5) as usize]);
    let (u, v) = (x as f32 - 15.5, y as f32 - 15.5);
    let wave = |k: f32| (u * 0.55 + k).sin() * 1.6;
    let shape = match which % 6 {
        0 => u.hypot(v + 5.0) < 8.0 && !(y.is_multiple_of(4) && v > -5.0),
        1 => ((x + y) / 5).is_multiple_of(2) && y < 22,
        2 => {
            let tower = |at: f32, half: f32, top: f32| (u - at).abs() < half && v > top;
            (tower(-8.0, 3.0, -3.0) || tower(0.0, 2.5, -10.0) || tower(8.0, 3.5, -6.0))
                && y < 25
                && !(x.is_multiple_of(3) && y.is_multiple_of(3))
        }
        3 => {
            let trunk = (u - v * 0.12).abs() < 1.1 && (-7.0..9.0).contains(&v);
            let crown = (v + 7.0 - (u.abs() * 0.9 - 4.0).max(0.0)).abs() < 1.7 && u.abs() < 11.0;
            trunk || crown
        }
        4 => (v - 2.0 - wave(0.0)).rem_euclid(6.0) < 2.6 && v > -2.0 || u.hypot(v + 9.0) < 4.0,
        _ => u.abs() + v.abs() < 11.0 && u.abs() + v.abs() > 5.0,
    };
    let edge = x < 1 || y < 1 || x > 30 || y > 30;
    // Lines too small to read, and paper that was torn and rained on.
    let small = (26..29).contains(&y) && (4..27).contains(&x) && y != 27;
    let torn = chance(x as i32 / 5, y as i32 / 4, 300 + which) > 0.965;
    let hex = if torn {
        0x9a968c
    } else if edge {
        0xd8d2c2
    } else if shape || small {
        strong
    } else {
        paper
    };
    shaded(hex, 0.84 + 0.12 * cloud(x * 4, y * 4, 8, 80 + which), 1.0)
}

/// A low sun in stripes over the bay, palms before it.
fn mural(x: usize, y: usize) -> [f32; 4] {
    let (u, v) = (x as f32, y as f32);
    let sun = Vec2::new(u - 74.0, v - 58.0).length();
    let palm = |foot: f32, top: f32, lean: f32| {
        let t = (v - top) / (112.0 - top);
        let trunk = (0.0..1.0).contains(&t) && (u - foot - lean * (1.0 - t) * (1.0 - t)).abs() < 1.6 + t;
        let (du, dv) = (u - foot - lean, v - top);
        let frond = (0..7).any(|k| {
            let a = k as f32 * 0.52 - 0.1;
            let (cx, cy) = (a.cos(), -a.sin() * 0.7);
            let along = du * cx + dv * cy;
            (0.0..22.0).contains(&along) && (du * -cy + dv * cx * cx.signum() - along * along * 0.022).abs() < 1.8 - along * 0.05
        });
        trunk || frond
    };
    let hill = v > 84.0 - 10.0 * (u * 0.045 + 1.0).sin() - 4.0 * (u * 0.13).sin();
    let water = v > 92.0;
    let hex = if palm(20.0, 34.0, 8.0) || palm(108.0, 50.0, -6.0) {
        0x1d2b3f
    } else if v > 112.0 {
        0x24455a
    } else if water {
        if ((v * 0.9 + (u * 0.21).sin() * 1.5) as i32) % 5 == 0 { 0xf0a657 } else { 0x2f7d86 }
    } else if sun < 30.0 && !(v > 56.0 && (v as i32) % 6 < 2) {
        0xf7cf5e
    } else if hill {
        0x5c3f6b
    } else {
        [0x36456f, 0x7a4f80, 0xc85f73, 0xee8a5c][((v / 23.0) as usize).min(3)]
    };
    // Old paint: chalky, with worn spots.
    let worn = cloud(x, y, 9, 90) > 0.86;
    shaded(hex, if worn { 1.15 } else { 0.9 } * (0.93 + 0.14 * chance(x as i32, y as i32, 91)), 1.0)
}

/// The colours of the paintings of shapes, from the lightest to the last shape's: `dress` takes one of the four at random.
pub const PICTURE_SETS: [[u32; 5]; 4] = [
    [0xe8d9b4, 0xd9764a, 0x3f7f86, 0x2f4f6a, 0xe9b84c],
    [0xcfe0dc, 0x5a8f6a, 0x2f5f56, 0xd9a441, 0xc85a4a],
    [0x33405f, 0x6a5a8f, 0xc46a8a, 0xf0b070, 0xf2e6c8],
    [0xf0e6d0, 0x7fa8c0, 0x4a6f94, 0xb84f46, 0x3a3f4a],
];
/// The texture layer of a painting of shapes: set (0..4), motif (0..3) and variant (0..2), which is a roll of the wall.
pub fn picture_index(set: usize, motif: usize, variant: usize) -> usize {
    (set.min(3) * 3 + motif.min(2)) * 2 + variant.min(1)
}

/// The shapes of painting `k` in order, each with its colour: a share of the picture in each corner, from its lower left one, against the
/// clock. The picture is twice as wide as high, and later shapes lie before earlier ones. Corners outside it are drawn at its edge.
pub fn motif_shapes(k: usize) -> Vec<(u32, Vec<[f32; 2]>)> {
    let (set, motif, variant) = (k / 6, k / 2 % 3, k % 2);
    let hues = PICTURE_SETS[set];
    let mut out = vec![(hues[0], vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]])];
    // A circle, twice as wide as high in shares of the picture.
    let round = |c: [f32; 2], r: f32| -> Vec<[f32; 2]> {
        (0..10).map(|k| (k as f32 * std::f32::consts::PI / 5.0).sin_cos()).map(|(s, x)| [c[0] + x * r * 0.5, c[1] + s * r]).collect()
    };
    match motif {
        0 => {
            // Bands, and a sun low over them.
            for k in 0..4 {
                let (a, b) = (0.08 + k as f32 * 0.17, 0.28);
                out.push((hues[k + 1], vec![[a, 0.0], [a + 0.11, 0.0], [a + b + 0.11, 1.0], [a + b, 1.0]]));
            }
            out.push((hues[4], round([0.16 + 0.14 * variant as f32, 0.74], 0.17)));
        }
        1 => {
            // A sun behind hills, with a sea.
            let x = [0.38, 0.62][variant];
            for (k, r) in [(3, 0.44), (4, 0.33), (1, 0.22)] {
                out.push((hues[k], round([x, 0.52], r)));
            }
            out.push((hues[2], vec![[0.0, 0.0], [0.62, 0.0], [0.27, 0.56], [0.0, 0.3]]));
            out.push((hues[3], vec![[0.35, 0.0], [1.0, 0.0], [1.0, 0.38], [0.72, 0.62]]));
            out.push((hues[1], vec![[0.0, 0.0], [1.0, 0.0], [1.0, 0.12], [0.0, 0.17]]));
        }
        _ => {
            // Fish, five of them, each a little different in each variant.
            const SIZES: [[f32; 5]; 2] = [[0.2, 0.6, 0.9, 0.4, 0.8], [0.7, 0.1, 0.5, 0.9, 0.3]];
            for k in 0..5 {
                let (x, y, r) = (0.14 + 0.18 * k as f32, 0.3 + 0.4 * ((k * 2 % 5) as f32 / 4.0), 0.13 + 0.05 * SIZES[variant][k]);
                let long = r * 0.75;
                let hue = hues[1 + k % 4];
                out.push((hue, vec![[x - long, y], [x, y - r * 0.7], [x + long, y], [x, y + r * 0.7]]));
                out.push((hue, vec![[x + long * 0.8, y], [x + long * 1.5, y - r * 0.6], [x + long * 1.5, y + r * 0.6]]));
                out.push((hues[0], round([x - long * 0.55, y + r * 0.12], r * 0.12)));
            }
        }
    }
    for (_, corners) in &mut out {
        for c in corners.iter_mut() {
            *c = c.map(|v| v.clamp(0.0, 1.0));
        }
    }
    out
}

/// Whether a point lies in a polygon (even-odd).
fn inside(p: [f32; 2], poly: &[[f32; 2]]) -> bool {
    let mut hit = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[j]);
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0] {
            hit = !hit;
        }
        j = i;
    }
    hit
}

/// Painting `k` as texels, row 0 at the top: the colour of the last shape that a texel's middle is in, with the same grain as the stucco
/// of the walls had.
fn picture_texels(k: usize) -> Vec<[f32; 4]> {
    let shapes = motif_shapes(k);
    (0..N * N)
        .map(|i| {
            let (x, y) = (i % N, i / N);
            let p = [(x as f32 + 0.5) / N as f32, 1.0 - (y as f32 + 0.5) / N as f32];
            let hex = shapes.iter().fold(0, |hex, (hue, poly)| if inside(p, poly) { *hue } else { hex });
            let grain = (cloud(x, 0, 32, 14) - 0.5) * 0.05 + (chance(x as i32, y as i32, 17 + k as i32) - 0.5) * 0.045;
            shaded(hex, 1.0 + grain, 1.0)
        })
        .collect()
}

const DRAWN: [Layer; Layer::Twigs as usize + 1] = [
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
    Layer::Decal,
    Layer::Poster,
    Layer::Mural,
    Layer::Twigs,
];

/// The code in the alpha of a vehicle's skin, without its three lowest bits: they say how much of a second colour the texel has, are taken
/// off 255 and added to the other codes. `Skin` in tools/lib/skin.mjs writes them, `skin_key` in assets/sky/retro.wesl reads them.
pub fn skin_code(alpha: u8) -> u8 {
    if alpha >= 248 { 255 } else { alpha & 248 }
}

/// What a plain texel of a skin is made of, by its colour: the palette of `tools/make-vehicles.mjs` is the same for all vehicles. These are
/// codes of alpha like the others, but no skin has them: they are written in when it is read. The shader takes off 208 and has the number
/// of a surface in eights.
const PAINTED: u8 = 216;
const MATT: u8 = 224;
const STEEL: u8 = 232;
const CHROME: u8 = 240;
const MADE_OF: [(u32, u8); 20] = [
    // Cars in their works' or their service's own paint.
    (0xdee0dc, PAINTED),
    (0x263552, PAINTED),
    (0xe8b228, PAINTED),
    (0xb02620, PAINTED),
    (0xde5c24, PAINTED),
    (0xece2c8, PAINTED),
    (0xe8dec2, PAINTED),
    // Rubber, plastic, and what is black under a car.
    (0x1e1f23, MATT),
    (0x18191c, MATT),
    (0x222326, MATT),
    (0x161719, MATT),
    (0x161718, MATT),
    (0x2c2f32, MATT),
    // Loading beds, exhausts, forks.
    (0x686c70, STEEL),
    (0x6c6f72, STEEL),
    (0x3a3c40, STEEL),
    (0x5c5e62, STEEL),
    // Bumpers, grilles, strips, spinners.
    (0x969a9e, CHROME),
    (0x969a9a, CHROME),
    (0xbabec2, CHROME),
];
fn made_of(mut skin: Vec<u8>) -> Vec<u8> {
    let what = |t: &[u8]| MADE_OF.iter().find(|(colour, _)| skin_code(t[3]) == 255 && rgb(*colour) == t[..3]).map(|m| m.1);
    // Where whole walls have the colour of a bumper, as on a lorry, it is bare metal.
    let walls = skin.chunks_exact(4).filter(|t| what(t) == Some(CHROME)).count() > 400;
    for t in skin.chunks_exact_mut(4) {
        if let Some(code) = what(t).map(|code| if walls && code == CHROME { STEEL } else { code }) {
            // A plain one has its lowest bits taken off 255, the others have them added.
            t[3] = code + (255 - t[3]);
        }
    }
    skin
}

/// Where the chrome of a car's parts lies on its skin. All corners of a part have this one place, with the four decimals of the models.
const BRIGHT: [f32; 2] = [0.5469, 0.9844];
fn foot_and_top(face: &[[f32; 8]; 3]) -> (f32, f32) {
    face.iter().fold((f32::MAX, f32::MIN), |(low, high), v| (low.min(v[1]), high.max(v[1])))
}
/// Bumpers and rails are round, though they are drawn flat: from its foot to its top such a face goes over a small part of the chrome on the
/// skin, and the shader knows by that which way the metal looks there. It is small, or a thin strip far off would get its colour from a small
/// copy of the skin, where chrome is mixed with what lies beside it. What is tall, as a grille, stays flat.
pub fn round_off(vertices: &mut [[f32; 8]]) {
    for face in vertices.as_chunks_mut::<3>().0 {
        let (low, high) = foot_and_top(face);
        let bright = face.iter().all(|v| (v[6] - BRIGHT[0]).abs() < 1e-3 && (v[7] - BRIGHT[1]).abs() < 1e-3 && v[4].abs() < 0.5);
        if bright && (0.02..0.2).contains(&(high - low)) {
            face.iter_mut().for_each(|v| v[7] = BRIGHT[1] + ((v[1] - low) / (high - low) - 0.5) * 0.38 / 128.0);
        }
    }
}

/// Half-size copy. Codes in alpha survive because a mip texel is one of its four sources there, and their mean in colour.
fn halve(from: &[u8], size: usize, pick: bool) -> Vec<u8> {
    let half = size / 2;
    let mut out = Vec::with_capacity(half * half * 4);
    for y in 0..half {
        for x in 0..half {
            let at = |dx: usize, dy: usize| ((y * 2 + dy) * size + x * 2 + dx) * 4;
            let four = [at(0, 0), at(1, 0), at(0, 1), at(1, 1)];
            if pick {
                // The commonest code wins, ties go to the first; then the mean of the texels that have it. What is plain is mixed whatever
                // it is made of, and then of what most of it was.
                let own = |i: usize| skin_code(from[i + 3]);
                let kind = |i: usize| if own(i) >= PAINTED { 255 } else { own(i) };
                let count = |code: u8| four.iter().filter(|&&i| kind(i) == code).count();
                let code = four.iter().map(|&i| kind(i)).max_by_key(|&c| (count(c), c)).unwrap();
                let same: Vec<usize> = four.into_iter().filter(|&i| kind(i) == code).collect();
                let code = same.iter().map(|&i| own(i)).max_by_key(|&c| (same.iter().filter(|&&i| own(i) == c).count(), c)).unwrap();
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

/// The texture array with hand-made mips: the drawn layers, the paintings of shapes, then one skin per car.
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
    for k in 0..PICTURES {
        let first = picture_texels(k).iter().flat_map(|v| v.map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8)).collect();
        add(first, false);
    }
    for skin in cars {
        assert_eq!(skin.len(), N * N * 4, "a car skin has the wrong size");
        add(made_of(skin.clone()), true);
    }
    assert_eq!(DRAWN.len() + PICTURES, Layer::Cars as usize, "the car skins come after the paintings");
    let size = Extent3d { width: N as u32, height: N as u32, depth_or_array_layers: (Layer::Cars as usize + cars.len()) as u32 };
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
    let file = oc_platform::fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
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
    /// Stuck on a wall: the shader pulls it a little towards the eye, see `STUCK_PULL` in assets/sky/retro.wesl. Such a layer
    /// is stored as -(layer + 1) in the normals, so it must be below 127.
    pub stuck: bool,
}

impl Paint {
    pub fn new(hex: u32, layer: Layer) -> Paint {
        Paint { colour: rgb(hex), code: PLAIN, layer: layer as u8, stuck: false }
    }
    /// Painting `k` of [`PICTURES`], in white: its texels have the colours.
    pub fn picture(k: usize) -> Paint {
        debug_assert!(k < PICTURES);
        Paint { colour: [255; 3], code: PLAIN, layer: Layer::Twigs as u8 + 1 + k as u8, stuck: false }
    }
    pub fn code(self, code: u8) -> Paint {
        Paint { code, ..self }
    }
    /// The same paint, for a face stuck on a wall.
    pub fn stuck(self) -> Paint {
        debug_assert!(self.layer < 127, "a stuck layer is stored as -(layer + 1)");
        Paint { stuck: true, ..self }
    }
}

impl Builder {
    pub fn is_empty(&self) -> bool {
        self.positions.is_empty()
    }

    /// Adds the faces of another builder to this one.
    pub fn append(&mut self, other: Builder) {
        if other.is_empty() {
            return;
        }
        let base = self.positions.len() as u32;
        if self.is_empty() {
            (self.min, self.max) = (other.min, other.max);
        } else {
            (self.min, self.max) = (self.min.min(other.min), self.max.max(other.max));
        }
        self.positions.extend(other.positions);
        self.normals.extend(other.normals);
        self.uvs.extend(other.uvs);
        self.colours.extend(other.colours);
        self.indices.extend(other.indices.into_iter().map(|i| i + base));
    }
    pub fn triangles(&self) -> usize {
        self.indices.len() / 3
    }

    /// Corners, texture coordinates and layer of every triangle.
    #[cfg(test)]
    pub fn faces(&self) -> impl Iterator<Item = ([Vec3; 3], [Vec2; 3], u8)> + '_ {
        self.indices.chunks_exact(3).map(|t| {
            let of = [0, 1, 2].map(|i| t[i] as usize);
            let w = self.normals[of[0]][3];
            let layer = if w < 0 { (-w - 1) as u8 } else { w as u8 };
            (of.map(|i| Vec3::from(self.positions[i])), of.map(|i| Vec2::from(self.uvs[i])), layer)
        })
    }

    pub fn vertex(&mut self, p: Vec3, n: Vec3, uv: Vec2, paint: Paint) -> u32 {
        if self.positions.is_empty() {
            (self.min, self.max) = (p, p);
        }
        self.min = self.min.min(p);
        self.max = self.max.max(p);
        let q = (n * 127.0).round();
        self.positions.push(p.to_array());
        let w = if paint.stuck { -(paint.layer as i8) - 1 } else { paint.layer as i8 };
        self.normals.push([q.x as i8, q.y as i8, q.z as i8, w]);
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

    /// One paint colour at each corner, interpolated over the face.
    pub fn triangle_colours(&mut self, corners: [Vec3; 3], uvs: [Vec2; 3], paints: [Paint; 3]) {
        let n = (corners[1] - corners[0]).cross(corners[2] - corners[0]).normalize_or(Vec3::Y);
        let ids = [0, 1, 2].map(|i| self.vertex(corners[i], n, uvs[i], paints[i]));
        self.indices.extend(ids);
    }

    /// A triangle with a normal of its own at each corner.
    pub fn rounded(&mut self, corners: [(Vec3, Vec3, Vec2); 3], paint: Paint) {
        let ids = corners.map(|(p, n, uv)| self.vertex(p, n, uv, paint));
        self.indices.extend(ids);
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

    /// A clump of leaves: six-sided rings over each other, each with its height over `foot`, its radius and how bright it is, open below
    /// and closed above. The light falls on it as on a ball round a point `middle` metres up; without one, as on a slim cone.
    pub fn leaves(&mut self, foot: Vec3, turn: f32, middle: Option<f32>, rings: &[[f32; 3]], paint: impl Fn(f32) -> Paint) {
        const SIDES: usize = 6;
        let out = |i: usize| {
            let a = turn + i as f32 / SIDES as f32 * std::f32::consts::TAU;
            Vec3::new(a.sin(), 0.0, a.cos())
        };
        let normal = |i: usize, y: f32, r: f32| match middle {
            Some(middle) => (out(i) * r + Vec3::Y * (y - middle)).normalize_or(Vec3::Y),
            None => (out(i) + Vec3::Y * 0.45).normalize(),
        };
        // The picture of the leaves goes round a whole number of times, or a seam would show.
        let wide = rings.iter().fold(0.0, |wide: f32, ring| wide.max(ring[1]));
        let step = (SIDES as f32 * wide / TILE).round().max(1.0) / SIDES as f32;
        let mut v = 0.0;
        let mut below: Option<(u32, [f32; 2])> = None;
        for &[y, r, bright] in rings {
            if let Some((_, [low, wide])) = below {
                v -= Vec2::new(y - low, r - wide).length() / TILE;
            }
            let first = self.positions.len() as u32;
            for i in 0..=SIDES {
                self.vertex(foot + out(i) * r + Vec3::Y * y, normal(i, y, r), Vec2::new(i as f32 * step, v), paint(bright));
            }
            if let Some((low, _)) = below {
                self.indices.extend((0..SIDES as u32).flat_map(|i| {
                    let (a, b) = (low + i, first + i);
                    [a, a + 1, b + 1, a, b + 1, b]
                }));
            }
            below = Some((first, [y, r]));
        }
        let Some(&[y, r, bright]) = rings.last() else { return };
        let top = self.vertex(foot + Vec3::Y * y, Vec3::Y, Vec2::ZERO, paint(bright));
        for i in 0..SIDES {
            self.vertex(foot + out(i) * r + Vec3::Y * y, normal(i, y, r), out(i).xz() * r / TILE, paint(bright));
        }
        self.indices.extend((0..SIDES as u32).flat_map(|i| [top, top + 1 + i, top + 1 + (i + 1) % SIDES as u32]));
    }

    /// A limb from `from` to `to`, a prism of `sides` sides that tapers from `r0` to `r1`, open at both ends. Its bark is the shader's
    /// trunk, which grows to a pixel when it is thinner, so it does not come and go far away.
    pub fn limb(&mut self, from: Vec3, to: Vec3, r0: f32, r1: f32, sides: usize, paint: Paint) {
        let paint = paint.code(WINTER);
        let axis = (to - from).normalize_or(Vec3::Y);
        let across = if axis.y.abs() > 0.9 { Vec3::X } else { Vec3::Y };
        let (u, v) = (axis.cross(across).normalize(), axis.cross(axis.cross(across)).normalize());
        let first = self.positions.len() as u32;
        for i in 0..=sides {
            let a = i as f32 / sides as f32 * std::f32::consts::TAU;
            let n = u * a.cos() + v * a.sin();
            let (low, high) = (from + n * r0, to + n * r1);
            self.vertex(low, n, Vec2::new(i as f32 * 0.09, 0.0), paint);
            self.vertex(high, n, Vec2::new(i as f32 * 0.09, (to - from).length() / TILE), paint);
        }
        for i in 0..sides as u32 {
            let (low, high) = (first + 2 * i, first + 2 * i + 1);
            self.indices.extend([low, low + 2, high + 2, low, high + 2, high]);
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

    /// A line between two points that hangs through by `sag` metres in the middle. The shader keeps it a pixel wide.
    pub fn cable(&mut self, from: Vec3, to: Vec3, sag: f32, paint: Paint) {
        const PARTS: u32 = 6;
        const THICK: f32 = 0.014;
        let paint = paint.code(CABLE);
        let side = (to - from).cross(Vec3::Y).normalize_or(Vec3::X);
        let round = [Vec3::Y, side * 0.87 - Vec3::Y * 0.5, side * -0.87 - Vec3::Y * 0.5];
        for part in 0..=PARTS {
            let t = part as f32 / PARTS as f32;
            let at = from.lerp(to, t) - Vec3::Y * sag * 4.0 * t * (1.0 - t);
            let first = self.positions.len() as u32;
            for n in round {
                self.vertex(at + n * THICK, n, Vec2::new(t, 0.0), paint);
            }
            if part < PARTS {
                for k in 0..3 {
                    let (a, b) = (first + k, first + (k + 1) % 3);
                    self.indices.extend([a, b, b + 3, a, b + 3, a + 3]);
                }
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

    const RETRO: &str = include_str!("../assets/sky/retro.wesl");

    #[test]
    fn the_shader_knows_the_new_codes() {
        for (name, code) in [
            ("CONE", CONE),
            ("HALO", HALO),
            ("LINING", LINING),
            ("INSIDE", INSIDE),
            ("CROWN", CROWN),
            ("TWIG", TWIG),
            ("TWIG_FAR", TWIG_FAR),
            ("CHERRY", CHERRY),
            ("WINTER", WINTER),
            ("EYE", EYE),
            ("SEARCH", SEARCH),
            ("DECAL", DECAL),
            ("CABLE", CABLE),
            ("LAMP", LAMP),
            ("LIT_COOL", LIT_COOL),
            ("METAL", METAL),
            ("CLOTH", CLOTH),
            ("PAINT", (PAINTED - 208) / 8),
            ("MATT", (MATT - 208) / 8),
            ("STEEL", (STEEL - 208) / 8),
            ("CHROME", (CHROME - 208) / 8),
        ] {
            assert!(RETRO.contains(&format!("const {name}: u32 = {code}u;")), "{name}");
        }
        assert!(RETRO.contains(&format!("const LEAF: u32 = {}u;", Layer::Leaf as u8)));
        assert!(RETRO.contains(&format!("const TWIGS: u32 = {}u;", Layer::Twigs as u8)));
        // Eyes are drawn twice, here and for the menus: in the same colours.
        let eye = RETRO.split_once("fn eye_at(").unwrap().1.split_once("\n}").unwrap().0;
        for [r, g, b] in oc_figures::eyes::IRISES.map(rgb) {
            assert!(eye.contains(&format!("vec3<f32>({r}.0, {g}.0, {b}.0)")), "{r} {g} {b}");
        }
        assert_eq!(eye.matches("0.8333").count(), 2);
        assert!((oc_figures::eyes::HALF.y / oc_figures::eyes::HALF.x - 0.8333).abs() < 1e-3);
        assert!(RETRO.contains(&format!("const TAG_FUR: u32 = {TAG_FUR}u;")) && RETRO.contains("in.tag == TAG_FUR && rich > 0.5"));
        assert!(DRAWN.iter().enumerate().all(|(i, l)| *l as usize == i), "the drawn layers are in the order of their numbers");
    }

    #[test]
    fn every_small_picture_shows_something() {
        let solid = |which: usize| (0..32 * 32).filter(|i| decal(which, i % 32, i / 32)[3] > 0.05).count();
        for which in 0..16 {
            assert!(solid(which) > 8, "picture {which} is empty");
            let [low, _, high, _] = cell_uvs(which);
            assert!(low.x < high.x && low.y > high.y && low.min(high).min_element() > 0.0 && low.max(high).max_element() < 1.0);
        }
        assert!([cell::MANHOLE, cell::LEAVES, cell::OIL].iter().all(|w| solid(*w) < 32 * 32), "these have holes");
        // Paper has none, and no colour runs over.
        let inks = (0..16 * 32 * 32).map(|i| poster(i as i32 / 1024, i % 32, i / 32 % 32));
        assert!(inks.into_iter().all(|c| c[3] == 1.0 && c.iter().take(3).all(|v| (0.0..=1.0).contains(v))));
    }

    /// Every set, motif and variant is a picture of its own: several colours, with its shapes in places, and not the same as another.
    #[test]
    fn every_painting_of_shapes_is_a_picture_of_its_own() {
        let mut seen = Vec::new();
        for (set, sheet) in PICTURE_SETS.iter().enumerate() {
            for motif in 0..3 {
                for variant in 0..2 {
                    let k = picture_index(set, motif, variant);
                    assert_eq!(motif_shapes(k)[0].0, sheet[0]);
                    let texels = picture_texels(k);
                    let colours: std::collections::BTreeSet<[u32; 3]> =
                        texels.iter().map(|t| [t[0], t[1], t[2]].map(|v| (v * 1000.0) as u32)).collect();
                    assert!(colours.len() > 3, "picture {k} is one colour");
                    // Each of its own colours is in the picture, and its first shape is the ground.
                    for hue in PICTURE_SETS[set].iter().skip(1).take(motif_shapes(k).len().min(3)) {
                        let want = shaded(*hue, 1.0, 1.0);
                        assert!(texels.iter().any(|t| (0..3).all(|c| (t[c] - want[c]).abs() < 0.06)), "picture {k} has no {hue:x}");
                    }
                    let key: Vec<u32> = texels.iter().map(|t| (t[0] * 1000.0) as u32 + (t[1] * 1000.0) as u32 * 3).collect();
                    assert!(!seen.contains(&key), "picture {k} is the same as an earlier one");
                    seen.push(key);
                }
            }
        }
        assert_eq!(seen.len(), PICTURES);
    }

    /// The paintings come after the drawn layers and before the car skins, and each is a layer of its own in the texture array.
    #[test]
    fn paintings_sit_between_the_drawn_layers_and_the_car_skins() {
        assert_eq!(Layer::Twigs as usize + 1, DRAWN.len());
        assert_eq!(Layer::Cars as usize, DRAWN.len() + PICTURES);
        for k in 0..PICTURES {
            assert_eq!(Paint::picture(k).layer as usize, DRAWN.len() + k);
            assert!((Paint::picture(k).layer as usize) < Layer::Cars as usize);
        }
    }

    #[test]
    fn a_crack_is_one_line() {
        let row = |y: usize| (0..32).filter(|x| decal(cell::CRACK, *x, y)[3] > 0.5).collect::<Vec<usize>>();
        for y in 0..31 {
            let (here, next) = (row(y), row(y + 1));
            assert!((1..14).contains(&here.len()), "{y}: {here:?}");
            assert!(here.iter().any(|a| next.iter().any(|b| a.abs_diff(*b) <= 1)), "{y}: {here:?} {next:?}");
        }
    }

    #[test]
    fn leaves_and_litter_are_small_and_lie_apart() {
        // How many texels hang together, side by side or at a corner.
        let pieces = |which: usize| {
            let mut left: Vec<(i32, i32)> = (0..32 * 32).map(|i| (i % 32, i / 32)).collect();
            left.retain(|(x, y)| decal(which, *x as usize, *y as usize)[3] > 0.5);
            let (all, mut sizes) = (left.len(), Vec::new());
            while let Some(first) = left.pop() {
                let mut piece = vec![first];
                let mut k = 0;
                while k < piece.len() {
                    let (x, y) = piece[k];
                    let (near, far) = left.iter().partition(|p| (p.0 - x).abs() <= 1 && (p.1 - y).abs() <= 1);
                    left = far;
                    piece.extend::<Vec<(i32, i32)>>(near);
                    k += 1;
                }
                sizes.push(piece.len());
            }
            (all, sizes)
        };
        for (which, many, texels, largest) in [(cell::LEAVES, 10, 30..160, 14), (cell::LITTER, 3, 8..60, 8)] {
            let (all, sizes) = pieces(which);
            assert!(sizes.len() >= many && texels.contains(&all) && sizes.iter().max() <= Some(&largest), "{which}: {all} in {sizes:?}");
        }
        // On pale paving a crack is a shade darker, on asphalt a dark line.
        let crack = (0..32 * 32).map(|i| decal(cell::CRACK, i % 32, i / 32)).find(|t| t[3] > 0.5).unwrap()[0] * 2.0;
        let on_road = crack * f32::from(rgb(CRACK_IN_ASPHALT)[0]) / 255.0;
        assert!((0.45..0.55).contains(&crack) && on_road < 0.19, "{crack} {on_road}");
    }

    /// In Low's own program the quality is a plain 0, so whoever asks for it there leaves out what only the others draw.
    #[test]
    fn low_has_a_program_of_its_own() {
        assert!(RETRO.contains("@if(LOW) const LOW_ONLY: bool = true;\n@if(!LOW) const LOW_ONLY: bool = false;\n"));
        assert!(RETRO.contains("return select(look.beam_dir.w, 0.0, LOW_ONLY);"));
        let (_, fragment) = RETRO.split_once("\nfn fragment(").unwrap();
        assert!(fragment.contains("let rich = quality();") && !fragment.contains("look.beam_dir.w"), "it asks the buffer");
        assert_eq!([0, 1, 2].map(Retro::plain), [true, false, false]);
    }

    #[test]
    fn lawns_stand_up_only_in_high_and_low_has_none_of_it() {
        let lawn = RETRO.split_once("fn meadow(").unwrap().1.split_once("\n}").unwrap().0;
        let ground =
            RETRO.split_once("} else if (rich > 0.5 && snowed < 0.97 && n.y > 0.7) {").unwrap().1.split_once("\n    }\n").unwrap().0;
        assert!(ground.contains("if (in.layer == GRASS) {\n            base = meadow(") && lawn.matches("for (").count() == 1);
        assert!(lawn.find("look.beam_dir.w > 1.5").unwrap() < lawn.find("for (").unwrap());
        // A slab is a metre, and the whole tile has a round number of them.
        let light = |x: usize| (0..N).map(|y| texel(Layer::Pavement, x, y)[0]).sum::<f32>();
        assert!((0..N).all(|x| (light(x) < light((x + 8) % N) - 5.5) == x.is_multiple_of(16)));
    }

    /// A wall before the sky, a corner between two walls, and everything as the shader has it.
    #[test]
    fn a_photo_has_the_lines_of_the_window() {
        const SKY: u8 = 0;
        const WALL: u8 = 2 * 32 + 8;
        const SIDE: u8 = 4 * 32 + 8;
        const FAR_WALL: u8 = 2 * 32 + 24;
        let taken = |ids: &[u8]| {
            let mut dots: Vec<u8> = ids.iter().flat_map(|id| [200, 200, 200, *id]).collect();
            draw_plate(&mut dots, ids.len(), Blur::default().focus(1, true));
            assert!(dots.chunks_exact(4).zip(ids).all(|(d, id)| d[3] == *id && d[0] == d[1] && d[1] == d[2]));
            dots.chunks_exact(4).map(|d| d[0]).collect::<Vec<_>>()
        };
        assert_eq!(taken(&[255, 255, 255, 255]), [200; 4], "lamps and rain have none");
        let edge = taken(&[SKY, WALL, WALL, WALL]);
        assert!(edge[0] == 200 && (95..105).contains(&edge[1]) && edge[2..] == [200, 200], "{edge:?}");
        let corner = taken(&[WALL, WALL, SIDE, SIDE]);
        assert!(corner[0] == 200 && (140..165).contains(&corner[1]) && corner[2..] == [200, 200], "{corner:?}");
        assert_eq!(taken(&[FAR_WALL, SKY, 255, WALL]), [200; 4], "no line far away, and none because of a lamp");

        let shader = include_str!("../assets/sky/lines.wesl");
        for same in ["0.78 * line * (1.0 - smoothstep(17.0, 23.0, f32(here)))", "step >= 2", "max(line, 0.6)", "NOTHING: i32 = 255"] {
            assert!(shader.contains(same), "{same}");
        }
    }

    /// Somebody at 2 m before a wall at 50 m, and a post at half a metre: a row of pixels, light on dark.
    #[test]
    fn a_photo_is_blurred_as_the_window_is() {
        let id = |metres: f32| 1 + ((metres * 4.0).log2() * 18.0) as u8;
        let picture = |ids: &[(usize, f32, u8)]| -> Vec<u8> {
            let row: Vec<u8> = ids.iter().flat_map(|(n, far, c)| [*c, *c, *c, id(*far)].repeat(*n)).collect();
            row.repeat(41)
        };
        let row = |dots: &[u8], width: usize| dots.chunks_exact(4).skip(20 * width).take(width).map(|d| d[0]).collect::<Vec<_>>();
        let sharp = |at, wide| Blur(Some(Sharp { at, wide })).focus(100, false);
        // The wall has a white stripe; the person in the middle is dark.
        let scene = picture(&[(10, 50.0, 0), (1, 50.0, 255), (9, 50.0, 0), (21, 2.0, 60), (20, 50.0, 255)]);
        let mut same = scene.clone();
        draw_plate(&mut same, 61, Blur::default().focus(100, false));
        assert_eq!(same, scene, "nothing is blurred while nobody asks for it");
        for at in [None, Some(2.0)] {
            let mut dots = scene.clone();
            draw_plate(&mut dots, 61, sharp(at, 0.04));
            let seen = row(&dots, 61);
            assert!(seen[10] < 200 && seen[8] > 20 && seen[12] > 20, "the stripe is wide and pale: {seen:?}");
            assert!(seen[20..41].iter().all(|c| *c == 60), "whoever is sharp keeps their edge, and no wall runs over them: {seen:?}");
            assert!(dots.chunks_exact(4).zip(scene.chunks_exact(4)).all(|(a, b)| a[3] == b[3]));
        }
        // Before what is sharp things are blurred too, and those run over it.
        let mut dots = picture(&[(30, 2.0, 0), (5, 0.5, 255), (26, 2.0, 0)]);
        draw_plate(&mut dots, 61, sharp(Some(2.0), 0.04));
        assert!(row(&dots, 61)[28] > 20, "{:?}", row(&dots, 61));
        // The wall itself is too far away for a lens to blur the sky behind it much, and with the sky in the middle all is sharp.
        let far = picture(&[(30, 400.0, 0), (1, 400.0, 255), (30, 400.0, 0)]);
        let mut dots = far.clone();
        draw_plate(&mut dots, 61, sharp(None, 0.04));
        assert_eq!(dots, far);

        let shader = include_str!("../assets/sky/lines.wesl");
        for same in [
            "abs(1.0 - sharp.x / far) * 1.08 - 0.08, 0.0, 1.5) * sharp.y",
            "min(1.0, 12.0 / at)",
            "far > here * 1.05",
            "clamp(reach - out + 0.5, 0.0, 1.0)",
            "exp2((f32(id & 31) + 0.5) / 3.7)",
            "0.25 * exp2((f32(id) - 0.5) / 18.0)",
            "TAPS: i32 = 64",
            "sharp.y >= 0.4",
        ] {
            assert!(shader.contains(same), "{same}");
        }
        for shader in [RETRO, include_str!("../assets/sky/sky.wesl"), include_str!("../assets/water/water.wesl")] {
            assert!(shader.contains("(1.0 + floor(clamp(log2(max(distance, 0.25) * 4.0) * 18.0, 0.0, 253.0))) / 255.0"));
        }
    }

    /// Dots that are drawn as often as they are bright give the same light as few bright ones, without the grid.
    #[test]
    fn light_in_the_air_is_as_bright_as_it_was() {
        let sky = include_str!("../assets/sky/sky.wesl");
        for same in ["cover * smoothstep(0.06, 0.20, cover)", "sqrt(max(bright"] {
            assert!(RETRO.contains(same), "{same}");
        }
        assert!(sky.contains("cover *= smoothstep(0.06, 0.20, cover);") && sky.contains("var cover = sqrt(max(bright"));
        let melted = |bright: f32| {
            let cover = bright.sqrt();
            let t = ((cover - 0.06) / 0.14).clamp(0.0, 1.0);
            cover * t * t * (3.0 - 2.0 * t)
        };
        for bright in [0.05, 0.1, 0.17, 0.25, 0.5, 0.8, 1.0] {
            // What the sixteen pixels of the dither add up to, from black to a lamp of 1.
            let cover = melted(bright);
            let sum = (0..16).filter(|t| (*t as f32 + 0.5) / 16.0 <= cover).count() as f32 / 16.0 * cover;
            assert!((sum - bright).abs() < 0.04, "{bright}: {sum}");
        }
        assert!(melted(0.0) == 0.0 && melted(0.003) < 1.0 / 32.0, "no pixel stands alone at the rim");
    }

    /// Middle and High see the street in a pane, Low the plain two colours it always had; and nobody loses the pane itself.
    #[test]
    fn glass_mirrors_the_street_but_not_in_low() {
        assert_eq!(RETRO.matches("surfaced(").count(), 2, "made once, and used once for vehicles and for all other panes");
        let (_, after) = RETRO.split_once("if (rich > 0.5) {\n            // Zero where a bike").expect("only for Middle and High");
        let (high, low) = after.split_once("} else {").unwrap();
        assert!(high.contains("let seen = surfaced("));
        let most = RETRO.split_once("var much = ").unwrap().1;
        let share = |text: &str| -> f32 {
            let sum = text.split_once("gloss * (").unwrap().1.split_once(')').unwrap().0;
            sum.replace(" * aslant", "").split(" + ").map(|n| n.parse::<f32>().unwrap()).sum()
        };
        // 0.45 is the most any pane shines.
        assert!(share(most) * 0.45 < 0.7 && (share(low) - 0.75).abs() < 1e-3, "{} {}", share(most), share(low));
        // The sky in all that is smooth is made in one place, and not for Low.
        assert!(!low.split_once("c += look.sun_colour").unwrap().0.contains("sky("));
        assert!(RETRO.contains("if (rich > 0.5 && above.x > 0.0) { c += sky(normalize(way)) * above; }"));
    }

    /// The windows of the houses over there were dark squares on every bonnet. A vehicle mirrors the street without them.
    #[test]
    fn a_vehicle_mirrors_no_windows() {
        let glass = RETRO.split_once("fn surfaced(").unwrap().1.split_once("\n}").unwrap().0;
        let (before, houses) = glass.split_once("0.15 * distance; }\n    if (still) {").unwrap();
        let (houses, after) = houses.split_once("\n    }\n").unwrap();
        assert!(houses.contains("fract(hit.y / 3.2) > 0.45") && houses.contains("hash(floor(hit.xz") && houses.contains("soft = 0.4;"));
        let every = before.split_once("let hit =").unwrap().1;
        assert!([every, after].iter().all(|text| ["floor(", "fract(", "hash("].iter().all(|hard| !text.contains(hard))), "{glass}");
    }

    /// The alpha of a vehicle's skin says what a texel is and how much of a second colour it has. The second never changes the first, and
    /// the small copies have the first alone.
    #[test]
    fn how_sure_a_texel_is_does_not_change_what_it_is() {
        for (code, all) in [(255, 248..=255), (200, 200..=207), (128, 128..=135), (64, 64..=71), (32, 32..=39)] {
            assert!(all.into_iter().all(|a: u8| skin_code(a) == code), "{code}");
        }
        assert_eq!(skin_code(0), 0, "a curtain has only 0 and 255");
        let four = [[10, 10, 10, 251], [20, 20, 20, 255], [200, 0, 0, 67], [30, 30, 30, 248]].concat();
        assert_eq!(halve(&four, 2, true), [20, 20, 20, 255]);

        let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
        let mut drawn = 0;
        for folder in ["cars", "vehicles", "army"] {
            for file in std::fs::read_dir(assets.join(folder)).unwrap().map(|f| f.unwrap().path()) {
                if file.extension().is_none_or(|e| e != "png") {
                    continue;
                }
                let skin = read_skin(&file).unwrap();
                let odd = skin.chunks_exact(4).find(|t| ![255, 200, 128, 64, 32].contains(&skin_code(t[3])));
                assert!(odd.is_none(), "{}: {odd:?}", file.display());
                drawn += usize::from(skin.chunks_exact(4).any(|t| t[3] != skin_code(t[3])));
            }
        }
        assert!(drawn >= 24, "only {drawn} skins say where an edge goes through a texel");
    }

    /// What a texel is made of is told by the one palette of all skins, and nothing else about it changes: not its colour, not how sure it
    /// is, and in the small copies neither. No glass and no lamp becomes metal.
    #[test]
    fn a_skin_knows_what_it_is_made_of() {
        let four = [[0x96, 0x9a, 0x9e, 251], [0x1e, 0x1f, 0x23, 255], [0x96, 0x9a, 0x9e, 64], [10, 20, 30, 250]].concat();
        let made = made_of(four.clone());
        assert_eq!([made[3], made[7], made[11], made[15]], [CHROME + 4, MATT, 64, 250]);
        // As `is_glass` in the shader has it, and what is a pane to Low.
        let blue = |t: &[u8]| (f32::from(t[2]) - f32::from(t[0])) / 255.0;
        let glass = |t: &[u8]| [0.066..0.145, 0.24..0.32].iter().any(|r| r.contains(&blue(t)));
        let low = |t: &[u8]| (t[3] > 210 && blue(t) > 0.05, f32::from(t[3]) / 255.0 > 0.82 && glass(t));
        assert!(RETRO.contains("return t.a > 0.82 && ((blue > 0.066 && blue < 0.145) || (blue > 0.24 && blue < 0.32));"));
        let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
        for file in ["vehicles/merrow_sedan.png", "vehicles/marlow_cabrio.png", "vehicles/police_saloon.png", "cars/skarv_gt.png"] {
            let (mut skin, mut size) = (read_skin(&assets.join(file)).unwrap(), N);
            let mut made = made_of(skin.clone());
            // The old saloon and the cabriolet wear most of it, and a patrol car's own paint is paint.
            let many = |code: u8| made.chunks_exact(4).filter(|t| skin_code(t[3]) == code).count();
            assert!(!["merrow", "marlow"].iter().any(|old| file.contains(old)) || many(CHROME) > 200, "{file}");
            assert!(many(MATT) > 300 && (many(PAINTED) > 5000) == file.contains("police"), "{file}");
            while size > 1 {
                for (a, b) in skin.chunks_exact(4).zip(made.chunks_exact(4)) {
                    let kind = |a: u8| if skin_code(a) >= PAINTED { 255 } else { skin_code(a) };
                    assert!(a[..3] == b[..3] && kind(a[3]) == kind(b[3]), "{file} at {size}: {a:?} {b:?}");
                    assert_eq!(low(a), low(b), "Low draws {file} at {size} as if nobody had said what it is made of: {a:?} {b:?}");
                }
                (skin, made, size) = (halve(&skin, size, true), halve(&made, size, true), size / 2);
            }
        }
        // The walls of a lorry have the colour of a bumper and are no mirror.
        let lorry = made_of(read_skin(&assets.join("vehicles/dray_box.png")).unwrap());
        let codes: Vec<u8> = lorry.chunks_exact(4).map(|t| skin_code(t[3])).collect();
        assert!(!codes.contains(&CHROME) && codes.iter().filter(|&&c| c == STEEL).count() > 1000);
        assert!(MADE_OF.iter().all(|(c, code)| !glass(&rgb(*c)) && code % 8 == 0) && glass(&rgb(0x2a3646)));
        // Low does not ask what a thing is made of, has only what stands behind the point of a number, and none of the sun through leaves.
        let asks: Vec<&str> = RETRO.lines().filter(|l| l.contains("a > 210u")).collect();
        assert_eq!(asks, ["        } else if (rich > 0.5 && a > 210u && a < 248u) {"]);
        assert!(RETRO.contains("let gloss = fract(shine) * ") && RETRO.contains("if ((gloss > 0.0 || (rich > 0.5 && shine >= 1.0)) &&"));
        let (before, _) = RETRO.split_once("light += lit_through(").unwrap();
        assert!(before.trim_end().rsplit('\n').next().unwrap().trim().starts_with("if (rich > 0.5 && look.disc.w > 0.0 &&"));
    }

    /// A bumper is round from its foot to its top and a tall grille is flat, and neither leaves the chrome on the skin.
    #[test]
    fn thin_chrome_is_round_and_tall_chrome_is_not() {
        let bow = |v: f32| {
            let high = v * 128.0 - 126.0032;
            (high * if high.abs() < 1.0 { 7.987 } else { 0.7987 }).sin()
        };
        assert!(
            RETRO.contains(
                "let high = in.uv.y * 128.0 - 126.0032;\n            let bow = sin(high * select(0.7987, 7.987, abs(high) < 1.0));"
            )
        );
        let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/vehicles");
        let skin = read_skin(&assets.join("merrow_sedan.png")).unwrap();
        let model = crate::car::Model::read(&assets.join("merrow_sedan.json")).unwrap();
        let (mut thin, mut tall) = (0, 0);
        for t in model.vertices.as_chunks::<3>().0.iter().filter(|t| t.iter().all(|v| (v[6] - BRIGHT[0]).abs() < 1e-3 && v[7] > 0.96)) {
            assert!(t.iter().all(|v| {
                let at = ((v[7] * 128.0) as usize * N + (v[6] * 128.0) as usize) * 4;
                skin[at..at + 3] == rgb(0x969a9e)
            }));
            let (low, high) = foot_and_top(t);
            let bows: Vec<f32> = t.iter().map(|v| bow(v[7]) * if v[1] - low > high - v[1] { 1.0 } else { -1.0 }).collect();
            // From the third small copy on the chrome is mixed with what lies beside it. One is read where a dot covers six texels: here more
            // than ten times the whole strip.
            assert!(t.iter().all(|v| (v[7] - BRIGHT[1]).abs() * 128.0 < 0.2), "{t:?}");
            if t[0][4].abs() < 0.5 && high - low < 0.2 {
                thin += 1;
                assert!(bows.iter().all(|&b| b > 0.95), "{t:?}");
            } else {
                tall += (high - low > 0.4) as u32;
                assert!(bows.iter().all(|&b| b.abs() < 0.01), "{t:?}");
            }
        }
        assert!(thin >= 16 && tall >= 8, "{thin} {tall}");
        // The strip along a car is round too, and a bike's chrome, whose tubes are really round, is as its mesh says.
        assert!(bow(26.0 / 128.0) > 0.9 && bow(28.0 / 128.0) < 0.0 && bow(8.0 / 128.0).abs() < 0.01);
    }

    /// What `voted` in the shader does with a slanting edge that `Skin` in tools/lib/skin.mjs has drawn: with the lowest bits of alpha it is a
    /// line, without them it is a stair.
    #[test]
    fn a_slanting_edge_is_a_line() {
        let voted = RETRO.split_once("fn skin_key(").unwrap().1.split_once("// An eye of a person").unwrap().0;
        for same in [
            "key ^ 0x07000000u, key >= 0xf8000000u",
            "weight * (7.0 - f32((key >> 24u) & 7u))",
            "vec4<u32>(0xf8ffffffu)",
            "0.75 - off * off",
        ] {
            assert!(voted.contains(same), "{same}");
        }
        // How far from the true line the drawn edge gets, in texels.
        let worst = |rise: f32, bits: bool| {
            let line = |x: f32| 8.13 + rise * (x - 8.0);
            let texel = |x: i32, y: i32| {
                let inside = (0..64).filter(|i| y as f32 + ((i / 8) as f32 + 0.5) / 8.0 > line(x as f32 + ((i % 8) as f32 + 0.5) / 8.0));
                let share = inside.count() as f32 / 64.0;
                let lead = (share - 0.5).abs();
                let doubt = ((1.0 - lead / (0.75 - lead * lead)) * 7.0).round();
                (share > 0.5, if bits { 1.0 - doubt / 7.0 } else { 1.0 })
            };
            let weight = |off: f32| if off.abs() < 0.5 { 0.75 - off * off } else { 0.5 * (1.5 - off.abs()).powi(2) };
            let mut far = 0.0f32;
            for (px, py) in (0..80 * 80).map(|i| (4.0 + (i % 80) as f32 * 0.1, 4.03 + (i / 80) as f32 * 0.1)) {
                let (x, y) = (px as i32, py as i32);
                let sum: f32 = (0..9)
                    .map(|i| (x + i % 3 - 1, y + i / 3 - 1))
                    .map(|(x, y)| {
                        let (under, sure) = texel(x, y);
                        let w = weight(px - x as f32 - 0.5) * weight(py - y as f32 - 0.5) * sure;
                        if under { w } else { -w }
                    })
                    .sum();
                if (sum > 0.0) != (py > line(px)) {
                    far = far.max((py - line(px)).abs() / (1.0 + rise * rise).sqrt());
                }
            }
            far
        };
        for rise in [0.12, 0.3, 0.55, 0.9] {
            let (with, without) = (worst(rise, true), worst(rise, false));
            assert!(with < 0.15 && without > 0.3, "{rise}: {with} texels off the line, {without} without the bits");
        }
    }

    /// Leaves look outwards like a ball, all faces from outside, and cost no more than the flat cones they were.
    #[test]
    fn a_crown_is_round_and_closed() {
        let paint = |bright: f32| Paint { colour: [(bright * 100.0) as u8; 3], ..Paint::new(0, Layer::Leaf).code(CROWN) };
        for middle in [Some(1.0), None] {
            let (mut b, foot) = (Builder::default(), Vec3::new(9.0, 2.0, -4.0));
            b.leaves(foot, 0.4, middle, &[[0.0, 0.5, 0.6], [0.8, 1.1, 0.9], [1.9, 0.3, 1.1]], paint);
            assert_eq!((b.triangles(), b.positions.len()), (2 * 12 + 6, 3 * 7 + 7));
            let at = |i: u32| Vec3::from(b.positions[i as usize]) - foot;
            for t in b.indices.chunks_exact(3) {
                let [p, q, r] = [at(t[0]), at(t[1]), at(t[2])];
                let face = (q - p).cross(r - p);
                assert!(face.length() > 0.01 && face.dot((p + q + r) / 3.0 - Vec3::Y) > 0.0, "{p} {q} {r}");
                for i in t {
                    let n = Vec3::from_slice(&b.normals[*i as usize].map(f32::from)[..3]) / 127.0;
                    assert!((n.length() - 1.0).abs() < 0.02 && n.dot(at(*i).with_y(0.0)) >= -0.01, "{n}");
                }
            }
            // The first and the last corner of a ring lie on one place, a whole picture apart.
            let turns = b.uvs[6][0] - b.uvs[0][0];
            assert!(at(0).abs_diff_eq(at(6), 1e-5) && turns > 0.99 && turns.fract().min(1.0 - turns.fract()) < 1e-5, "{turns}");
        }
        for text in ["if (is_crown(in.code) && rich > 0.5) {", "base *= 1.55 - 1.1 * tuft;"] {
            assert!(RETRO.contains(text), "{text}");
        }
    }

    /// Snow lies on the upper half of a crown and leaves the lower one green; it comes from the top, and costs less than on the ground.
    #[test]
    fn a_crown_is_white_above_and_green_below() {
        let snow = RETRO.split_once("fn snow_on(").unwrap().1;
        let crown = snow.split_once("if (is_crown(code)) {").unwrap().1.split_once('}').unwrap().0;
        assert!(
            !crown.contains("noise")
                && !crown.contains("texture")
                && snow.find("is_crown(code)").unwrap() < snow.find("textureSampleLevel").unwrap()
        );
        for text in [
            "let least = mix(1.4, -0.10, min(look.drift.w * 1.15, 1.0));",
            "smoothstep(least, least + 0.42, n.y + 0.7 * (grain - 0.5)) * 0.92",
        ] {
            assert!(crown.contains(text), "{text}");
        }
        let white = |lies: f32, up: f32| {
            let from = 1.4 - 1.5 * (lies * 1.15f32).min(1.0);
            let t = ((up - from) / 0.42).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        assert!(white(0.0, 1.0) == 0.0 && white(0.45, 1.0) > 0.5 && white(0.45, 0.4) == 0.0);
        // The four rings of a clump, as they lie round its middle.
        let ring = |y: f32, r: f32| Vec2::new(r, y - 0.85).normalize().y;
        let [foot, belly, shoulder, top] = [[0.0, 0.45], [0.6, 1.0], [1.2, 0.82], [1.7, 0.25]].map(|[y, r]| white(1.0, ring(y, r)));
        assert!(foot == 0.0 && belly == 0.0 && shoulder > 0.9 && top == 1.0, "{foot} {belly} {shoulder} {top}");
    }

    #[test]
    fn a_cable_hangs_through() {
        let mut b = Builder::default();
        b.cable(Vec3::new(0.0, 6.0, 0.0), Vec3::new(10.0, 6.0, 0.0), 0.4, Paint::new(0, Layer::Plain));
        assert_eq!(b.triangles(), 36);
        let (_, bounds) = b.finish();
        assert!((bounds.min().y - 5.6).abs() < 0.03 && (bounds.max().y - 6.0).abs() < 0.03, "{bounds:?}");
    }

    #[test]
    fn the_material_binds_what_the_shader_asks_for() {
        let shader = RETRO;
        let entries = layout();
        assert_eq!(shader.matches("@binding(").count(), entries.len());
        for e in entries {
            let asked = shader.split_once(&format!("@binding({})", e.binding)).expect("a binding too many").1;
            let asked = asked.split(';').next().unwrap();
            let fits = match e.ty {
                BindingType::Buffer { min_binding_size, .. } => {
                    let rows = match e.binding {
                        0 => oc_sky::wants::BLOCK,
                        5 => 3,
                        6 => BULBS + SEATED,
                        7 => 3 * ROOMS,
                        9 => SHADES * SHADE_ROWS,
                        11 => 4,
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

#[cfg(test)]
mod stuck_tests {
    use super::*;

    #[test]
    fn a_face_stuck_on_a_wall_keeps_its_layer_and_says_so() {
        let mut b = Builder::default();
        let corners = [Vec3::ZERO, Vec3::X, Vec3::X + Vec3::Y, Vec3::Y];
        b.quad(corners, [Vec2::ZERO; 4], Paint::new(0, Layer::Poster).stuck());
        b.quad(corners, [Vec2::ZERO; 4], Paint::new(0, Layer::Plain));
        let layers: Vec<u8> = b.faces().map(|f| f.2).collect();
        // One entry per triangle: two for each quad.
        assert_eq!(layers, [Layer::Poster as u8, Layer::Poster as u8, Layer::Plain as u8, Layer::Plain as u8]);
        assert!(b.normals[0][3] < 0 && b.normals[4][3] == 0);
    }
}
