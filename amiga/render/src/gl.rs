//! The MiniGL back end. The city goes to the library once, as arrays of vertices in metres; a frame then names the runs
//! of quads to draw, one list of quads for each skin. The library turns the corners itself, because on both machines it runs as native ARM code while
//! ours is translated 68k code: a corner turned there costs a tenth of one turned here.
//!
//! Every quad runs counter-clockwise seen from outside, so the library can drop those that face away.
//!
//! Floats cross as their bits, so nothing here needs floating point. `minigl/` holds two back ends: MiniGL, and one that works
//! out every dot alone and shows what a card should make of the same calls.

use crate::{
    city::*,
    fixed::*,
    front::*,
    horizon::Horizon,
    models::{BOX, LETTERS, MODELS, OWN, PUFF, bounds},
    overlay::{Dots, Overlay, TILE},
};
use alloc::{vec, vec::Vec};
use core::ops::Range;

pub trait Gl {
    /// One size of a texture in RGB565; level 0 is the largest.
    fn texture(&mut self, id: u16, level: u8, size: u16, pixels: &[u16]);
    /// The one array everything is drawn from; the back end keeps it as long as it draws.
    fn vertices(&mut self, all: Vec<Vertex>);
    /// New colours for the quads from number `first` on, one for all four corners of each.
    fn repaint(&mut self, first: u32, colours: &[[u8; 4]]);
    /// Other corners for the quads from number `first` on.
    fn replace(&mut self, first: u32, with: &[Vertex]);
    /// Wipes the picture with the colour of the fog, and the depth.
    fn begin(&mut self, projection: &Matrix, view: &Matrix, fog: &Fog);
    /// The ground is painted bottom to top without depth, everything else with it.
    fn depth(&mut self, on: bool);
    fn skin(&mut self, id: u16);
    /// Places what follows, until `None`.
    fn model(&mut self, matrix: Option<&Matrix>);
    fn quads(&mut self, first: u32, vertices: u32);
    /// The same for quads from all over the array: quad `n` is the vertices from `4 * n` on.
    fn list(&mut self, quads: &[u32]);
    /// A piece of what lies flat on the picture, 64 x 64 in 4-4-4-4 bits, cover lowest. It replaces what `id` was before.
    fn tile(&mut self, id: u16, pixels: &[u16]);
    /// Lays piece `id` over the picture with its top left at a pixel. Nothing else follows but more of them.
    fn flat(&mut self, id: u16, x: i32, y: i32);
    /// Where piece `id` would lie, a square of one colour, packed as in `tile`. A card can do without a texture for that.
    fn even(&mut self, id: u16, colour: u16, x: i32, y: i32) {
        self.tile(id, &[colour; (TILE * TILE) as usize]);
        self.flat(id, x, y);
    }
    fn end(&mut self);
}

/// Grows evenly from `start` to `end`, which are metres ahead of the eye, as floating point bits.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct Fog {
    pub colour: [u8; 3],
    pub start: u32,
    pub end: u32,
}
impl Fog {
    /// The straight line that comes closest to the eight steps of the software picture.
    fn of(colour: [u8; 3], view: &View) -> Fog {
        let step = view.detail.haze as u32;
        Fog { colour, start: float_bits(2 << step, 0), end: float_bits(33 << step, 2) }
    }
}

/// Column by column, as OpenGL wants it.
pub type Matrix = [u32; 16];

#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct Vertex {
    pub place: [u32; 3],
    pub uv: [u32; 2],
    pub rgba: [u8; 4],
}

/// One side of a solid, or a part of it with its own skin.
#[derive(Clone, Copy)]
struct Side {
    quad: u32,
    /// The side of a square as large as the largest side of the same solid, so that one is there as a whole or not at all.
    size: Fx,
    /// It faces the eye if the eye's coordinate `axis` is beyond this.
    limit: Fx,
    skin: u16,
    /// 0 to 5: west, east, north, south, up, down.
    axis: u8,
}

/// One face of a model, in the model's own 1/256 metre.
#[derive(Clone, Copy)]
struct Face {
    /// As with [`Side`], of the largest face of the same hull.
    size: Fx,
    /// Outwards, at most 4096 long along each axis, and how far out along it the face lies.
    normal: [i32; 3],
    out: i32,
}
impl Face {
    fn new(p: [[i32; 3]; 4]) -> Face {
        // The product of the diagonals: twice the area, and right for faces that narrow towards one end too. The other way round than
        // usual, because right, up and ahead are a left-handed set.
        let line = |a: [i32; 3], b: [i32; 3]| [0, 1, 2].map(|k| (b[k] - a[k]) as i64);
        let (a, b) = (line(p[1], p[3]), line(p[0], p[2]));
        let n = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
        let most = n.iter().map(|n| n.abs()).max().unwrap_or(0).max(1);
        let normal = n.map(|n| (n * 4096 / most) as i32);
        let area = (n.iter().map(|n| (n * n) as u64).sum::<u64>()).isqrt() / 2;
        Face { size: (area.isqrt() as i32) << 8, normal, out: (0..3).map(|k| normal[k] * p[0][k]).sum() }
    }
    /// Whether it turns its front to an eye there.
    fn towards(&self, eye: [i32; 3]) -> bool {
        self.normal[0] * eye[0] + self.normal[1] * eye[1] + self.normal[2] * eye[2] > self.out
    }
}

/// What a quad is painted with, whatever the time of day: the material, or `NONE` under a skin, and how it is lit:
/// the number of a side as in [`Look::light`], as day and night have another bright side, or `LIT` and one of the four lights.
type Paint = [u8; 2];
const LIT: u8 = 5;

fn shade(look: &Look, night: bool, [material, light]: Paint) -> [u8; 4] {
    let bare = material == NONE;
    let rgb = if bare { [255; 3] } else { look.rgb[material as usize] };
    // The night's colours are already dark; a skin at night has its light baked in.
    let light = look.light.get(light as usize).copied().unwrap_or(light.wrapping_sub(LIT));
    let light = if night && bare { 256 } else { LIGHTS[light as usize] };
    let c = rgb.map(|c| ((c as i32 * light) >> 8).min(255) as u8);
    [c[0], c[1], c[2], 255]
}

/// Hands over some sizes of a skin: a texture as it looks on a material.
fn dress(city: &City, night: bool, id: u16, (texture, material): (u8, u8), levels: Range<usize>, gl: &mut impl Gl) {
    let look = &city.looks[night as usize];
    let shades = &look.shades[material as usize * 2048 + if night { 1024 } else { 0 }..][..64];
    let texels = &city.textures[texture as usize].texels;
    for level in levels {
        let size = 128usize >> level;
        let pixels: Vec<u16> = texels[MIP_AT[level]..][..size * size]
            .iter()
            .map(|&t| rgb565(&look.palette[shades[(t & 63) as usize] as usize * 3..][..3]))
            .collect();
        gl.texture(id, level as u8, size as u16, &pixels);
    }
}

/// So many quads are kept for the models of cars and people. One is made in a colour when it is first seen in it: all of them in
/// all colours would take 3 MB. A picture begins with at least `SPARE` of them free.
const ROOM: usize = 4096;
const SPARE: usize = 2048;

/// How many quads the city makes, or a few more: an array that grows step by step would take twice the memory in the end.
fn quads(city: &City, materials: usize) -> usize {
    let solid = |s: &Solid| {
        let split = s.texture != SIGN && s.shop != NONE && s.texture != NONE && s.y1 - s.y0 > SHOP;
        let walls = (s.faces & (WEST | EAST | NORTH | SOUTH)).count_ones() << split as u32;
        (walls + (s.faces & (TOP | BOTTOM)).count_ones()) as usize
    };
    let solids = city.objects.iter().flat_map(|o| &city.solids[o.first as usize..][..o.count as usize]).map(solid).sum::<usize>();
    let grounds = city.groups.iter().map(|g| g.count as usize).sum::<usize>();
    grounds + solids + materials * 8 + ROOM + 32
}

/// The city as the library sees it.
pub struct Scene {
    /// The first quad of each group of ground.
    ground: Vec<u32>,
    /// Of each rectangle of ground the cube root of its area: how far off it still matters goes by that.
    reaches: Vec<Fx>,
    /// The sides of all objects, and where those of each begin; one more at the end.
    sides: Vec<Side>,
    objects: Vec<u32>,
    /// What is seen of each skin, and the skins in the order in which they came.
    lists: Vec<Vec<u32>>,
    skins_seen: Vec<u16>,
    /// The movers that nothing hides.
    seen: Vec<u16>,
    horizon: Horizon,
    /// First vertex and count of each model in each colour; none of those that are not there now.
    movers: Vec<(u32, u32)>,
    /// The faces of the models, the same in every colour, and where those of each begin; one more at the end.
    faces: Vec<Face>,
    kinds: [u32; MODELS.len() + 1],
    /// The first quad of the room for models, and how much of it is taken.
    models: u32,
    taken: usize,
    /// A model on its way there.
    fresh: Vec<Vertex>,
    /// Those of one mover that are seen.
    shown: Vec<u32>,
    materials: usize,
    haze: [u8; 3],
    /// First vertex of the sky's bands.
    sky: u32,
    /// Of all quads before the sky's.
    paints: Vec<Paint>,
    /// Texture and material of each skin from 1 on.
    dresses: Vec<(u8, u8)>,
    night: bool,
    /// Steps of the change between day and night done, see [`Scene::turn`].
    turned: u32,
    pub skins: u32,
    pub texture_bytes: u32,
    pub vertices: u32,
}

const WHITE: u16 = 0;
/// What is drawn this far is a house or a part of one.
const HOUSE: Fx = metres(300);
/// How bright each of the four lights is by day, in 256ths; the converter uses the same.
pub const LIGHTS: [i32; 4] = [256, 214, 176, 146];

fn rgb565(c: &[u8]) -> u16 {
    ((c[0] as u16) >> 3) << 11 | ((c[1] as u16) >> 2) << 5 | (c[2] as u16) >> 3
}

struct Builder<'a> {
    city: &'a City,
    look: &'a Look,
    night: bool,
    all: Vec<Vertex>,
    paints: Vec<Paint>,
    skins: Vec<(u8, u8)>,
}

impl Builder<'_> {
    fn skin(&mut self, gl: &mut impl Gl, texture: u8, material: u8) -> u16 {
        if texture == NONE {
            return WHITE;
        }
        if let Some(i) = self.skins.iter().position(|&s| s == (texture, material)) {
            return i as u16 + 1;
        }
        self.skins.push((texture, material));
        let id = self.skins.len() as u16;
        dress(self.city, self.night, id, (texture, material), 0..MIP_AT.len(), gl);
        id
    }

    /// Of the next quad: to be asked once for each, as it is noted for the change between day and night.
    fn colour(&mut self, material: Option<u8>, light: u8) -> [u8; 4] {
        let paint = [material.unwrap_or(NONE), light];
        self.paints.push(paint);
        shade(self.look, self.night, paint)
    }

    fn push(&mut self, p: V3, uv: (i32, i32), rgba: [u8; 4]) {
        let f = |v| float_bits(v, 16);
        self.all.push(Vertex { place: [f(p.x), f(p.y), f(p.z)], uv: [f(uv.0), f(uv.1)], rgba });
    }
}

impl Builder<'_> {
    fn solid(&mut self, s: &Solid, out: &mut Vec<Side>, gl: &mut impl Gl) {
        let city = self.city;
        let start = out.len();
        let sign = (s.texture == SIGN).then(|| &city.signs[s.sign as usize]);
        let main = match sign {
            Some(sign) => self.skin(gl, sign.texture, LETTERS),
            None => self.skin(gl, s.texture, s.wall),
        };
        // The ground floor of a house may have a skin of its own.
        let split = sign.is_none() && s.shop != NONE && s.texture != NONE && s.y1 - s.y0 > SHOP;
        let shop = if split { self.skin(gl, s.shop, s.wall) } else { WHITE };
        let mut push = |b: &mut Self, axis: u8, limit: Fx, skin: u16, size: Fx| {
            out.push(Side { quad: b.all.len() as u32 / 4 - 1, size, limit, skin, axis });
        };
        let walls = [
            (WEST, (s.x0, s.z0), (s.x0, s.z1), -s.x0),
            (EAST, (s.x1, s.z1), (s.x1, s.z0), s.x1),
            (NORTH, (s.x1, s.z0), (s.x0, s.z0), -s.z0),
            (SOUTH, (s.x0, s.z1), (s.x1, s.z1), s.z1),
        ];
        for (i, (bit, p, q, limit)) in walls.into_iter().enumerate() {
            if s.faces & bit == 0 {
                continue;
            }
            // Of a board the sides without letters are plain.
            let sign = sign.filter(|_| s.shop & bit != 0);
            let skin = if s.texture == SIGN && sign.is_none() { WHITE } else { main };
            let whole = [(s.y0, s.y1, skin, s.texture), (0, 0, 0, NONE)];
            let parts = [(s.y0, s.y0 + SHOP, shop, s.shop), (s.y0 + SHOP, s.y1, skin, s.texture)];
            for &(foot, head, skin, map) in if split { &parts[..] } else { &whole[..1] } {
                let c = self.colour((skin == WHITE).then_some(s.wall), i as u8);
                // Texels in 65536ths of the texture. The corners already run from left to right as one sees them.
                let ([u0, v0], [u, v]) = match sign {
                    Some(s) => ([s.u, s.v].map(|n| (n as i32) << 9), [s.u + s.width, s.v + s.height].map(|n| (n as i32) << 9)),
                    None if skin == WHITE => ([0; 2], [0; 2]),
                    None => {
                        let t = &city.textures[map as usize];
                        ([0; 2], [mul((q.0 - p.0).abs() + (q.1 - p.1).abs(), t.u_scale), mul(head - foot, t.v_scale)])
                    }
                };
                for ((x, z), y, uv) in [(p, foot, (u0, v0)), (q, foot, (u, v0)), (q, head, (u, v)), (p, head, (u0, v))] {
                    self.push(V3 { x, y, z }, uv, c);
                }
                push(self, i as u8, limit, skin, square((q.0 - p.0).abs() + (q.1 - p.1).abs(), head - foot));
            }
        }
        if s.faces & TOP != 0 {
            let c = self.colour(Some(s.roof), 4);
            for (x, z) in [(s.x0, s.z0), (s.x0, s.z1), (s.x1, s.z1), (s.x1, s.z0)] {
                self.push(V3 { x, y: s.y1, z }, (0, 0), c);
            }
            push(self, 4, s.y1, WHITE, square(s.x1 - s.x0, s.z1 - s.z0));
        }
        if s.faces & BOTTOM != 0 {
            let c = self.colour(Some(s.wall), LIT + 3);
            for (x, z) in [(s.x0, s.z1), (s.x0, s.z0), (s.x1, s.z0), (s.x1, s.z1)] {
                self.push(V3 { x, y: s.y0, z }, (0, 0), c);
            }
            push(self, 5, -s.y0, WHITE, square(s.x1 - s.x0, s.z1 - s.z0));
        }
        let most = out[start..].iter().map(|s| s.size).max().unwrap_or(0);
        out[start..].iter_mut().for_each(|s| s.size = most);
    }
}

impl Scene {
    /// Hands everything to the library. Needs no floating point and about a second on the slowest machine.
    pub fn new(city: &City, night: bool, gl: &mut impl Gl) -> Scene {
        let look = &city.looks[night as usize];
        let most = quads(city, look.rgb.len());
        let (all, paints) = (Vec::with_capacity(most * 4), Vec::with_capacity(most));
        let mut b = Builder { city, look, night, all, paints, skins: Vec::new() };
        gl.texture(WHITE, 0, 8, &[0xFFFF; 64]);
        let mut ground = Vec::with_capacity(city.groups.len());
        let mut reaches = Vec::new();
        for g in &city.groups {
            ground.push(b.all.len() as u32 / 4);
            for g in &city.grounds[g.first as usize..][..g.count as usize] {
                reaches.push(cube_root(((g.x1 - g.x0) as i64 * (g.z1 - g.z0) as i64 >> 16).min(i32::MAX as i64) as i32));
                let c = b.colour(Some(g.material), 4);
                for (x, z) in [(g.x0, g.z0), (g.x0, g.z1), (g.x1, g.z1), (g.x1, g.z0)] {
                    b.push(V3 { x, y: g.y, z }, (0, 0), c);
                }
            }
        }
        let (mut sides, mut objects) = (Vec::with_capacity(most - b.paints.len()), Vec::with_capacity(city.objects.len() + 1));
        for o in &city.objects {
            objects.push(sides.len() as u32);
            for s in &city.solids[o.first as usize..][..o.count as usize] {
                b.solid(s, &mut sides, gl);
            }
        }
        objects.push(sides.len() as u32);
        // Boxes and puffs are there in all colours, models as they are needed.
        let materials = look.rgb.len();
        let mut movers = vec![(0, 0); (PUFF as usize + 1) * materials];
        for kind in [BOX, PUFF] {
            for material in 0..materials {
                let first = b.all.len() as u32;
                if kind == BOX {
                    b.cube(material as u8)
                } else {
                    b.puff(material as u8)
                }
                movers[kind as usize * materials + material] = (first, b.all.len() as u32 - first);
            }
        }
        let models = b.all.len() as u32 / 4;
        b.all.resize(b.all.len() + ROOM * 4, Vertex { place: [0; 3], uv: [0; 2], rgba: [0; 4] });
        b.paints.resize(b.paints.len() + ROOM, [NONE, LIT]);
        let (mut faces, mut kinds) = (Vec::new(), [0; MODELS.len() + 1]);
        for (kind, end) in kinds[1..].iter_mut().enumerate() {
            add_faces(kind, &mut faces);
            *end = faces.len() as u32;
        }
        // The sky: one band for each of its colours, a slope of 1 high in all, the last one going on.
        let sky = b.all.len() as u32;
        debug_assert_eq!(sky as usize, b.paints.len() * 4);
        for i in 0..32 {
            let low = ONE / 32 * i as i32;
            let high = if i == 31 { ONE * 16 } else { low + ONE / 32 };
            for (x, y) in [(-ONE, low), (ONE, low), (ONE, high), (-ONE, high)] {
                b.push(V3 { x, y, z: 0 }, (0, 0), band(look, i));
            }
        }
        let [r, g, blue, _] = band(look, 0);
        let haze = [r, g, blue];
        let (skins, vertices) = (b.skins.len() as u32, b.all.len() as u32);
        gl.vertices(b.all);
        Scene {
            ground,
            reaches,
            sides,
            objects,
            lists: vec![Vec::new(); skins as usize + 1],
            skins_seen: Vec::new(),
            seen: Vec::new(),
            horizon: Horizon::default(),
            movers,
            faces,
            kinds,
            models,
            taken: 0,
            fresh: Vec::new(),
            shown: Vec::new(),
            materials,
            haze,
            sky,
            paints: b.paints,
            dresses: b.skins,
            night,
            turned: u32::MAX,
            skins,
            texture_bytes: skins * TEXTURE_BYTES as u32 * 2,
            vertices,
        }
    }

    /// Makes day or night of it, one step with each call: to be asked before every picture. All at once would stop the slowest
    /// machine for seconds, so the houses change one after the other while the sky goes over evenly. Returns whether all is done.
    pub fn turn(&mut self, city: &City, night: bool, gl: &mut impl Gl) -> bool {
        if core::mem::replace(&mut self.night, night) != night {
            self.turned = 0;
        }
        // The largest size of a skin is most of the work, so the others make a step of their own.
        let steps = (self.skins * 2).max(1);
        if self.turned >= steps {
            return true;
        }
        let step = self.turned as usize;
        self.turned += 1;
        if let Some(&skin) = self.dresses.get(step / 2) {
            let levels = if step % 2 == 0 { 0..1 } else { 1..MIP_AT.len() };
            dress(city, night, step as u16 / 2 + 1, skin, levels, gl);
        }
        let [old, look] = [!night, night].map(|n| &city.looks[n as usize]);
        let at = |step: usize| self.paints.len() * step / steps as usize;
        let colours: Vec<[u8; 4]> = self.paints[at(step)..at(step + 1)].iter().map(|p| shade(look, night, *p)).collect();
        gl.repaint(at(step) as u32, &colours);
        let part = self.turned as i32;
        let sky: [[u8; 4]; 32] = core::array::from_fn(|i| {
            let (a, b) = (band(old, i), band(look, i));
            core::array::from_fn(|k| (a[k] as i32 + (b[k] as i32 - a[k] as i32) * part / steps as i32) as u8)
        });
        gl.repaint(self.sky / 4, &sky);
        self.haze.copy_from_slice(&sky[0][..3]);
        self.turned >= steps
    }

    /// Makes a model in a colour, unless it is there. Nothing of the same picture is overwritten, for the library may read late.
    fn make(&mut self, look: &Look, m: &Mover, gl: &mut impl Gl) {
        let slot = m.kind as usize * self.materials + m.material as usize;
        if self.movers[slot].1 != 0 {
            return;
        }
        let quads = (self.kinds[m.kind as usize + 1] - self.kinds[m.kind as usize]) as usize;
        if self.taken + quads > ROOM {
            // More than `SPARE` in one picture: better a wrong colour in it than a stop.
            self.forget_models();
        }
        let first = self.models as usize + self.taken;
        self.taken += quads;
        self.fresh.clear();
        let mut paints = self.paints[first..].iter_mut();
        each_face(m.kind as usize, &mut |p, material, light| {
            let paint = [if material == OWN { m.material } else { material }, LIT + light];
            if let Some(p) = paints.next() {
                *p = paint;
            }
            let rgba = shade(look, self.night, paint);
            self.fresh.extend(p.map(|p| Vertex { place: p.map(|v| float_bits(v << 8, 16)), uv: [float_bits(0, 16); 2], rgba }));
        });
        gl.replace(first as u32, &self.fresh);
        self.movers[slot] = (first as u32 * 4, quads as u32 * 4);
    }

    fn forget_models(&mut self) {
        self.taken = 0;
        self.movers[..MODELS.len() * self.materials].fill((0, 0));
    }

    /// One picture. The front half has already found the movers; chunks are found the same way.
    pub fn draw(&mut self, city: &City, view: &View, front: &Front, sines: &Sines, over: Option<&mut Overlay>, gl: &mut impl Gl) {
        if self.taken + SPARE > ROOM {
            self.forget_models();
        }
        gl.begin(&projection(view), &camera(view), &Fog::of(view.under.unwrap_or(self.haze), view));
        gl.depth(false);
        gl.skin(WHITE);
        // Under water there is no sky, only the colour that everything goes over into.
        if view.under.is_none() {
            gl.model(Some(&hung(view)));
            let (first, count) = bands(view);
            gl.quads(self.sky + first * 4, count * 4);
            gl.model(None);
        }
        // Bottom to top.
        let list = &mut self.lists[WHITE as usize];
        // Seen from the height h, an area A at the distance d covers A h / d^3 of slope squared.
        let tiny = view.detail.tiny;
        let height = view.eye.at.y.max(ONE);
        let reach = cube_root((((height as i64) << 24) / tiny as i64).min(i32::MAX as i64) as i32) as i64;
        let reach = (reach * cube_root((UNIT / tiny) << 16) as i64 >> 16) as i32;
        for &g in front.groups.iter().rev() {
            // Every quad of the ground comes before all others, so it has the number of its rectangle in the groups' order.
            let first = self.ground[g as usize];
            let g = &city.groups[g as usize];
            for (i, r) in city.grounds[g.first as usize..][..g.count as usize].iter().enumerate() {
                let quad = first + i as u32;
                if view.reach(r.x0, r.z0, r.x1, r.z1) <= mul(self.reaches[quad as usize], reach) && view.sees(r.x0, r.z0, r.x1, r.z1, 0) {
                    list.push(quad);
                }
            }
        }
        gl.list(list);
        list.clear();
        gl.depth(true);
        // Nearest first: the depth test then saves texturing what they cover, and the horizon knows what hides the next.
        let e = view.eye.at;
        let eye = [-e.x, e.x, -e.z, e.z, e.y, -e.y];
        let look = &city.looks[self.night as usize];
        self.horizon.clear();
        self.seen.clear();
        for &item in &front.items {
            match item {
                Item::Object(i) => {
                    let o = &city.objects[i as usize];
                    let solids = &city.solids[o.first as usize..][..o.count as usize];
                    if self.horizon.hides(view, [o.x0, o.z0, o.x1, o.z1], solids[solids.len() - 1].y1) {
                        continue;
                    }
                    // A house is cut into many small pieces, and its roof shows a hole where one is missing.
                    let least = if o.far >= HOUSE { 0 } else { mul_dir(view.reach(o.x0, o.z0, o.x1, o.z1), tiny) };
                    for s in &self.sides[self.objects[i as usize] as usize..self.objects[i as usize + 1] as usize] {
                        if s.size >= least && eye[s.axis as usize] > s.limit {
                            let list = &mut self.lists[s.skin as usize];
                            if list.is_empty() {
                                self.skins_seen.push(s.skin);
                            }
                            list.push(s.quad);
                        }
                    }
                    self.horizon.add(view, solids);
                }
                Item::Mover(i) => {
                    let m = &city.movers[i as usize];
                    let (radius, _, height, _) = bounds(m);
                    let r = radius << 8;
                    if !self.horizon.hides(view, [m.x - r, m.z - r, m.x + r, m.z + r], m.y + (height << 8)) {
                        self.seen.push(i);
                        if (m.kind as usize) < MODELS.len() {
                            self.make(look, m, gl);
                        }
                    }
                }
            }
        }
        for skin in self.skins_seen.drain(..) {
            let list = &mut self.lists[skin as usize];
            gl.skin(skin);
            gl.list(list);
            list.clear();
        }
        gl.skin(WHITE);
        for &i in &self.seen {
            let m = &city.movers[i as usize];
            let (first, count) = self.movers[m.kind as usize * self.materials + m.material as usize];
            if m.kind == BOX || m.kind == PUFF {
                gl.model(Some(&stretched(m, view, sines)));
                gl.quads(first, count);
                continue;
            }
            let (s, c) = (sines.sin(m.yaw), sines.cos(m.yaw));
            // The eye as the model sees it: right is (-cos, 0, sin), ahead is (sin, 0, cos).
            let (x, y, z) = (e.x - m.x, e.y - m.y, e.z - m.z);
            let eye = [(mul_dir(z, s) - mul_dir(x, c)) >> 8, y >> 8, (mul_dir(x, s) + mul_dir(z, c)) >> 8];
            // Half as strict as with houses, or people far off would lose their shirts before their legs.
            let least = mul_dir(x.abs().max(z.abs()), tiny / 2);
            self.shown.clear();
            let faces = &self.faces[self.kinds[m.kind as usize] as usize..][..count as usize / 4];
            self.shown.extend((first / 4..).zip(faces).filter(|(_, f)| f.size >= least && f.towards(eye)).map(|(quad, _)| quad));
            if self.shown.is_empty() {
                continue;
            }
            let (s, c) = (float_bits(s, 24), float_bits(c, 24));
            let one = float_bits(1, 0);
            gl.model(Some(&[
                c ^ MINUS,
                0,
                s,
                0,
                0,
                one,
                0,
                0,
                s,
                0,
                c,
                0,
                float_bits(m.x, 16),
                float_bits(m.y, 16),
                float_bits(m.z, 16),
                one,
            ]));
            gl.list(&self.shown);
        }
        gl.model(None);
        if let Some(over) = over {
            lay(over, gl);
        }
        gl.end();
    }
}

/// Texts and map over the picture.
pub fn lay(over: &mut Overlay, gl: &mut impl Gl) {
    over.tiles(|id, x, y, dots| {
        match dots {
            Dots::Same => {}
            Dots::New(pixels) => gl.tile(id, pixels),
            Dots::Even(colour) => return gl.even(id, colour, x, y),
        }
        gl.flat(id, x, y);
    });
}

/// The colour of one of the sky's bands.
fn band(look: &Look, i: usize) -> [u8; 4] {
    let c = &look.palette[look.sky[i] as usize * 3..];
    [c[0], c[1], c[2], 255]
}

/// Places the unit cube or the unit puff, as large as the mover says.
fn stretched(m: &Mover, view: &View, sines: &Sines) -> Matrix {
    let axes = if m.kind == BOX {
        let (s, c) = (sines.sin(m.yaw), sines.cos(m.yaw));
        [V3 { x: -c, y: 0, z: s }, V3 { x: 0, y: UNIT, z: 0 }, V3 { x: s, y: 0, z: c }]
    } else {
        // Turned to the eye. The third axis only has to be there, as a puff is flat.
        let a = view.ahead;
        [view.right, view.up, V3 { x: -a.x, y: -a.y, z: -a.z }]
    };
    let mut out = [0; 16];
    for (i, (axis, size)) in axes.into_iter().zip(m.size).enumerate() {
        for (k, d) in [axis.x, axis.y, axis.z].into_iter().enumerate() {
            // 1/256 metre is 256 of 65536.
            out[i * 4 + k] = float_bits(mul_dir((size as i32) << 8, d), 16);
        }
    }
    for (k, d) in [m.x, m.y, m.z].into_iter().enumerate() {
        out[12 + k] = float_bits(d, 16);
    }
    out[15] = float_bits(1, 0);
    out
}

/// Hangs the sky's bands two metres ahead, nearer than any haze, tilted with the eye: a band's height is then the slope of the
/// screen's rows it covers, as in the software picture.
fn hung(view: &View) -> Matrix {
    let (r, u, e) = (view.right, view.up, view.eye.at);
    let f = |v| float_bits(v, 23);
    let at = |v| float_bits(v, 16);
    // Eight times as wide as it is far. Level ahead is what is right, a quarter turn back.
    let wide = |v| float_bits(v, 20);
    let ahead = [r.z, 0, -r.x];
    [
        wide(r.x),
        wide(r.y),
        wide(r.z),
        0,
        f(u.x),
        f(u.y),
        f(u.z),
        0,
        f(-ahead[0]),
        0,
        f(-ahead[2]),
        0,
        at(e.x + (ahead[0] >> 7)),
        at(e.y),
        at(e.z + (ahead[2] >> 7)),
        float_bits(1, 0),
    ]
}

/// Which of the sky's 32 bands are on the picture: the first, and how many.
fn bands(view: &View) -> (u32, u32) {
    // A band at the slope s stands at (sin + s) / cos of the eye's pitch above the middle.
    let half = mul_dir(view.pixel * (view.height / 2 + 1), view.up.y);
    let at = |s: Dir| s.div_euclid(UNIT / 32);
    let (first, last) = (at(view.ahead.y - half), at(view.ahead.y + half));
    if last < 0 { (0, 1) } else { (first.clamp(0, 31) as u32, (last.min(31) - first.clamp(0, 31) + 1) as u32) }
}

const MINUS: u32 = 1 << 31;

impl Builder<'_> {
    /// Two metres wide and deep, one high; the size of a box is half its width, its height and half its depth.
    fn cube(&mut self, material: u8) {
        let c = [(-1, 0, -1), (1, 0, -1), (1, 0, 1), (-1, 0, 1), (-1, 1, -1), (1, 1, -1), (1, 1, 1), (-1, 1, 1)];
        for (q, light) in [([3, 0, 4, 7], 2), ([1, 2, 6, 5], 1), ([0, 1, 5, 4], 2), ([2, 3, 7, 6], 1), ([4, 5, 6, 7], 0)] {
            let colour = self.colour(Some(material), LIT + light);
            for k in q {
                let (x, y, z): (i32, i32, i32) = c[k];
                self.push(V3 { x: x * ONE, y: y * ONE, z: z * ONE }, (0, 0), colour);
            }
        }
    }

    /// An octagon of radius 1 in three bands.
    fn puff(&mut self, material: u8) {
        let near = ONE * 13 / 32;
        for (light, (y1, wide1), (y0, wide0)) in
            [(0, (ONE, near), (near, ONE)), (1, (near, ONE), (-near, ONE)), (2, (-near, ONE), (-ONE, near))]
        {
            let colour = self.colour(Some(material), LIT + light);
            for (x, y) in [(-wide0, y0), (wide0, y0), (wide1, y1), (-wide1, y1)] {
                self.push(V3 { x, y, z: 0 }, (0, 0), colour);
            }
        }
    }
}

/// The faces of a model with their materials and lights, those of a hull five by five and the patches after them.
fn each_face(kind: usize, to: &mut dyn FnMut([[i32; 3]; 4], u8, u8)) {
    let model = &MODELS[kind];
    // One goes behind people and cars most of the time, so their backs are the bright side.
    const SIDES: [u8; 5] = [2, 1, 1, 2, 0];
    for h in model.hulls {
        let (b, t) = (h.bottom, h.top);
        let c = [
            [b[0], h.y0, b[1]],
            [b[2], h.y0, b[1]],
            [b[2], h.y0, b[3]],
            [b[0], h.y0, b[3]],
            [t[0], h.y1, t[1]],
            [t[2], h.y1, t[1]],
            [t[2], h.y1, t[3]],
            [t[0], h.y1, t[3]],
        ];
        for (i, q) in [[3, 0, 4, 7], [1, 2, 6, 5], [0, 1, 5, 4], [2, 3, 7, 6], [4, 5, 6, 7]].into_iter().enumerate() {
            to(q.map(|k: usize| c[k]), h.materials[i], SIDES[i]);
        }
    }
    for p in model.patches {
        to(p.corners(&model.hulls[0]).map(|(x, y, z)| [x, y, z]), p.material, SIDES[p.side as usize]);
    }
}

fn add_faces(kind: usize, faces: &mut Vec<Face>) {
    let start = faces.len();
    each_face(kind, &mut |p, _, _| faces.push(Face::new(p)));
    for hull in faces[start..][..MODELS[kind].hulls.len() * 5].chunks_exact_mut(5) {
        let most = hull.iter().map(|f| f.size).max().unwrap_or(0);
        hull.iter_mut().for_each(|f| f.size = most);
    }
}

fn projection(v: &View) -> Matrix {
    let one = float_bits(1, 0);
    let mut m = [0; 16];
    // The half screen over the focal length is a small fraction; its inverse is what OpenGL wants.
    m[0] = float_bits(((v.focal as i64) << 17).div_euclid(v.width as i64) as i32, 16);
    m[5] = float_bits(((v.focal as i64) << 17).div_euclid(v.height as i64) as i32, 16);
    // Near half a metre, far 640: 16 bits of depth then part 5 cm at 50 m and 4 m at the horizon.
    let (near, far) = (32768i64, FAR as i64);
    m[10] = float_bits(-(((far + near) << 24) / (far - near)) as i32, 24);
    m[14] = float_bits(-((2 * far * near / (far - near)) as i32), 16);
    m[11] = one | MINUS;
    m
}

fn camera(v: &View) -> Matrix {
    let e = v.eye.at;
    let mut m = [0; 16];
    let back = V3 { x: -v.ahead.x, y: -v.ahead.y, z: -v.ahead.z };
    for (row, a) in [v.right, v.up, back].into_iter().enumerate() {
        m[row] = float_bits(a.x, 24);
        m[4 + row] = float_bits(a.y, 24);
        m[8 + row] = float_bits(a.z, 24);
        m[12 + row] = float_bits(-(mul_dir(e.x, a.x) + mul_dir(e.y, a.y) + mul_dir(e.z, a.z)), 16);
    }
    m[15] = float_bits(1, 0);
    m
}
