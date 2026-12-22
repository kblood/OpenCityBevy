//! The MiniGL back end. The city goes to the library once, as arrays of vertices in metres; a frame then names the runs
//! of quads to draw. The library turns the corners itself, because on both machines it runs as native ARM code while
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
    models::{BOX, LETTERS, MODELS, OWN, PUFF},
    overlay::Overlay,
};
use alloc::{vec, vec::Vec};

pub trait Gl {
    /// One size of a texture in RGB565; level 0 is the largest.
    fn texture(&mut self, id: u16, level: u8, size: u16, pixels: &[u16]);
    /// The one array everything is drawn from; the back end keeps it as long as it draws.
    fn vertices(&mut self, all: Vec<Vertex>);
    /// Wipes the picture with the colour of the fog, and the depth.
    fn begin(&mut self, projection: &Matrix, view: &Matrix, fog: &Fog);
    /// The ground is painted bottom to top without depth, everything else with it.
    fn depth(&mut self, on: bool);
    fn skin(&mut self, id: u16);
    /// Places what follows, until `None`.
    fn model(&mut self, matrix: Option<&Matrix>);
    fn quads(&mut self, first: u32, vertices: u32);
    /// A piece of what lies flat on the picture, 64 x 64 in 4-4-4-4 bits, cover lowest. It replaces what `id` was before.
    fn tile(&mut self, id: u16, pixels: &[u16]);
    /// Lays piece `id` over the picture with its top left at a pixel. Nothing else follows but more of them.
    fn flat(&mut self, id: u16, x: i32, y: i32);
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

#[derive(Clone, Copy)]
struct Run {
    skin: u16,
    first: u32,
    count: u32,
}
struct Chunk {
    bounds: [Fx; 4],
    top: Fx,
    far: Fx,
    runs: Vec<Run>,
}

/// The city as the library sees it.
pub struct Scene {
    ground: Vec<Chunk>,
    solid: Vec<Chunk>,
    /// First vertex and count of each model in each colour.
    movers: Vec<(u32, u32)>,
    materials: usize,
    haze: [u8; 3],
    /// First vertex of the sky's bands.
    sky: u32,
    near: Vec<(Fx, u16)>,
    pub skins: u32,
    pub texture_bytes: u32,
    pub vertices: u32,
}

const WHITE: u16 = 0;
/// Edge of a chunk of city in metres.
const CHUNK: i32 = 72;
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
        let shades = &self.look.shades[material as usize * 2048 + if self.night { 1024 } else { 0 }..][..64];
        let texels = &self.city.textures[texture as usize].texels;
        for (level, &at) in MIP_AT.iter().enumerate() {
            let size = 128usize >> level;
            let pixels: Vec<u16> = texels[at..][..size * size]
                .iter()
                .map(|&t| rgb565(&self.look.palette[shades[(t & 63) as usize] as usize * 3..][..3]))
                .collect();
            gl.texture(id, level as u8, size as u16, &pixels);
        }
        id
    }

    fn colour(&self, material: Option<u8>, light: u8) -> [u8; 4] {
        let rgb = material.map_or([255; 3], |m| self.look.rgb[m as usize]);
        // The night's colours are already dark; a skin at night has its light baked in.
        let light = match (self.night, material) {
            (true, None) => 256,
            _ => LIGHTS[light as usize],
        };
        let c = rgb.map(|c| ((c as i32 * light) >> 8).min(255) as u8);
        [c[0], c[1], c[2], 255]
    }

    fn push(&mut self, p: V3, uv: (i32, i32), rgba: [u8; 4]) {
        let f = |v| float_bits(v, 16);
        self.all.push(Vertex { place: [f(p.x), f(p.y), f(p.z)], uv: [f(uv.0), f(uv.1)], rgba });
    }
}

impl Scene {
    /// Hands everything to the library. Needs no floating point and about a second on the slowest machine.
    pub fn new(city: &City, night: bool, gl: &mut impl Gl) -> Scene {
        let look = &city.looks[night as usize];
        let mut b = Builder { city, look, night, all: Vec::new(), skins: Vec::new() };
        gl.texture(WHITE, 0, 8, &[0xFFFF; 64]);
        // Ground: the groups in reverse, so that upper layers come later.
        let mut ground = Vec::new();
        for g in city.groups.iter().rev() {
            let first = b.all.len() as u32;
            for g in &city.grounds[g.first as usize..][..g.count as usize] {
                let c = b.colour(Some(g.material), look.light[4]);
                for (x, z) in [(g.x0, g.z0), (g.x0, g.z1), (g.x1, g.z1), (g.x1, g.z0)] {
                    b.push(V3 { x, y: g.y, z }, (0, 0), c);
                }
            }
            let runs = vec![Run { skin: WHITE, first, count: b.all.len() as u32 - first }];
            ground.push(Chunk { bounds: [g.x0, g.z0, g.x1, g.z1], top: 0, far: g.far, runs });
        }
        // Solids: by chunk, whether they are small, and skin.
        let mut parts: Vec<(i32, i32, Fx, u16, u16, bool)> = Vec::new();
        for o in &city.objects {
            for i in o.first..o.first + o.count as u16 {
                let s = &city.solids[i as usize];
                let at = |a: Fx, b: Fx| ((a + b) / 2).div_euclid(metres(CHUNK));
                let (x, z) = (at(o.x0, o.x1), at(o.z0, o.z1));
                let lettered = s.texture == SIGN;
                let main = if lettered { b.skin(gl, city.signs[s.sign as usize].texture, LETTERS) } else { b.skin(gl, s.texture, s.wall) };
                parts.push((x, z, o.far, main, i, false));
                if !lettered && s.shop != NONE && s.texture != NONE && s.y1 - s.y0 > SHOP {
                    let shop = b.skin(gl, s.shop, s.wall);
                    parts.push((x, z, o.far, shop, i, true));
                }
                if s.faces & if lettered { !s.shop } else { TOP | BOTTOM } != 0 && main != WHITE {
                    parts.push((x, z, o.far, WHITE, i, true));
                }
            }
        }
        parts.sort_unstable();
        let mut solid: Vec<Chunk> = Vec::new();
        let mut last = None;
        for &(x, z, far, skin, i, extra) in &parts {
            let s = city.solids[i as usize];
            let first = b.all.len() as u32;
            let sign = (s.texture == SIGN).then(|| &city.signs[s.sign as usize]);
            // Of a board the lettered sides come with the letters, all else is plain.
            let shown = match (sign, skin) {
                (Some(_), WHITE) => s.faces & !s.shop,
                (Some(_), _) => s.faces & s.shop,
                _ => s.faces,
            };
            let split = sign.is_none() && s.shop != NONE && s.texture != NONE && s.y1 - s.y0 > SHOP;
            let foot = if split && !extra { s.y0 + SHOP } else { s.y0 };
            let head = if split && extra { s.y0 + SHOP } else { s.y1 };
            let map = if extra { s.shop } else { s.texture };
            if skin != WHITE || s.texture == NONE || sign.is_some() {
                let scale = match (skin, sign) {
                    (WHITE, _) | (_, Some(_)) => (0, 0),
                    _ => (city.textures[map as usize].u_scale, city.textures[map as usize].v_scale),
                };
                let sides = [
                    (WEST, (s.x0, s.z0), (s.x0, s.z1)),
                    (EAST, (s.x1, s.z1), (s.x1, s.z0)),
                    (NORTH, (s.x1, s.z0), (s.x0, s.z0)),
                    (SOUTH, (s.x0, s.z1), (s.x1, s.z1)),
                ];
                for (i, (bit, p, q)) in sides.into_iter().enumerate() {
                    if shown & bit == 0 {
                        continue;
                    }
                    let c = b.colour((skin == WHITE).then_some(s.wall), look.light[i]);
                    let u = mul((q.0 - p.0).abs() + (q.1 - p.1).abs(), scale.0);
                    let v = mul(head - foot, scale.1);
                    let ([u0, v0], [u, v]) = sign.map_or(([0, 0], [u, v]), |s| {
                        // Texels in 65536ths of the texture. The corners already run from left to right as one sees them.
                        ([s.u, s.v].map(|n| (n as i32) << 9), [s.u + s.width, s.v + s.height].map(|n| (n as i32) << 9))
                    });
                    for ((x, z), y, uv) in [(p, foot, (u0, v0)), (q, foot, (u, v0)), (q, head, (u, v)), (p, head, (u0, v))] {
                        b.push(V3 { x, y, z }, uv, c);
                    }
                }
            }
            if skin == WHITE && s.faces & TOP != 0 {
                let c = b.colour(Some(s.roof), look.light[4]);
                for (x, z) in [(s.x0, s.z0), (s.x0, s.z1), (s.x1, s.z1), (s.x1, s.z0)] {
                    b.push(V3 { x, y: s.y1, z }, (0, 0), c);
                }
            }
            if skin == WHITE && s.faces & BOTTOM != 0 {
                let c = b.colour(Some(s.wall), 3);
                for (x, z) in [(s.x0, s.z1), (s.x0, s.z0), (s.x1, s.z0), (s.x1, s.z1)] {
                    b.push(V3 { x, y: s.y0, z }, (0, 0), c);
                }
            }
            let count = b.all.len() as u32 - first;
            if last != Some((x, z, far)) {
                last = Some((x, z, far));
                solid.push(Chunk { bounds: [s.x0, s.z0, s.x1, s.z1], top: 0, far, runs: Vec::new() });
            }
            if let Some(chunk) = solid.last_mut() {
                let c = &mut chunk.bounds;
                *c = [c[0].min(s.x0), c[1].min(s.z0), c[2].max(s.x1), c[3].max(s.z1)];
                chunk.top = chunk.top.max(s.y1);
                match chunk.runs.last_mut() {
                    Some(run) if run.skin == skin => run.count += count,
                    _ => chunk.runs.push(Run { skin, first, count }),
                }
            }
        }
        // Every model in every colour it is used in: `city.movers` must hold each pair once when the scene is made. Boxes and
        // puffs are there in all colours.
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
        for m in &city.movers {
            let slot = m.kind as usize * materials + m.material as usize;
            if movers[slot].1 == 0 {
                let first = b.all.len() as u32;
                b.model(m.kind, m.material);
                movers[slot] = (first, b.all.len() as u32 - first);
            }
        }
        // The sky: one band for each of its colours, a slope of 1 high in all, the last one going on.
        let sky = b.all.len() as u32;
        for (i, &colour) in look.sky.iter().enumerate() {
            let c = &look.palette[colour as usize * 3..];
            let low = ONE / 32 * i as i32;
            let high = if i == 31 { ONE * 16 } else { low + ONE / 32 };
            for (x, y) in [(-ONE, low), (ONE, low), (ONE, high), (-ONE, high)] {
                b.push(V3 { x, y, z: 0 }, (0, 0), [c[0], c[1], c[2], 255]);
            }
        }
        let mut haze = [0; 3];
        haze.copy_from_slice(&look.palette[look.sky[0] as usize * 3..][..3]);
        let (skins, vertices) = (b.skins.len() as u32, b.all.len() as u32);
        gl.vertices(b.all);
        Scene {
            ground,
            solid,
            movers,
            materials,
            haze,
            sky,
            near: Vec::new(),
            skins,
            texture_bytes: skins * TEXTURE_BYTES as u32 * 2,
            vertices,
        }
    }

    /// One picture. The front half has already found the movers; chunks are found the same way.
    pub fn draw(&mut self, city: &City, view: &View, front: &Front, sines: &Sines, over: Option<&mut Overlay>, gl: &mut impl Gl) {
        gl.begin(&projection(view), &camera(view), &Fog::of(self.haze, view));
        gl.depth(false);
        gl.skin(WHITE);
        gl.model(Some(&hung(view)));
        gl.quads(self.sky, 128);
        gl.model(None);
        for c in &self.ground {
            if c.seen(view) {
                gl.quads(c.runs[0].first, c.runs[0].count);
            }
        }
        gl.depth(true);
        // Near chunks first: the depth test then saves texturing what they cover.
        self.near.clear();
        for (i, c) in self.solid.iter().enumerate() {
            if c.seen(view) {
                let [x0, z0, x1, z1] = c.bounds;
                self.near.push((view.reach(x0, z0, x1, z1), i as u16));
            }
        }
        self.near.sort_unstable();
        for &(_, i) in &self.near {
            for run in &self.solid[i as usize].runs {
                gl.skin(run.skin);
                gl.quads(run.first, run.count);
            }
        }
        gl.skin(WHITE);
        for item in &front.items {
            if let Item::Mover(i) = *item {
                let m = &city.movers[i as usize];
                let (first, count) = self.movers[m.kind as usize * self.materials + m.material as usize];
                if m.kind == BOX || m.kind == PUFF {
                    gl.model(Some(&stretched(m, view, sines)));
                    gl.quads(first, count);
                    continue;
                }
                let (s, c) = (float_bits(sines.sin(m.yaw), 24), float_bits(sines.cos(m.yaw), 24));
                let one = float_bits(1, 0);
                // Right is (-cos, 0, sin), ahead is (sin, 0, cos).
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
                gl.quads(first, count);
            }
        }
        gl.model(None);
        if let Some(over) = over {
            over.tiles(|id, x, y, pixels| {
                if let Some(pixels) = pixels {
                    gl.tile(id, pixels);
                }
                gl.flat(id, x, y);
            });
        }
        gl.end();
    }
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

const MINUS: u32 = 1 << 31;

impl Chunk {
    fn seen(&self, view: &View) -> bool {
        let [x0, z0, x1, z1] = self.bounds;
        view.reach(x0, z0, x1, z1) < view.detail.reach(self.far) && view.sees(x0, z0, x1, z1, self.top)
    }
}

impl Builder<'_> {
    /// Two metres wide and deep, one high; the size of a box is half its width, its height and half its depth.
    fn cube(&mut self, material: u8) {
        let c = [(-1, 0, -1), (1, 0, -1), (1, 0, 1), (-1, 0, 1), (-1, 1, -1), (1, 1, -1), (1, 1, 1), (-1, 1, 1)];
        for (q, light) in [([3, 0, 4, 7], 2), ([1, 2, 6, 5], 1), ([0, 1, 5, 4], 2), ([2, 3, 7, 6], 1), ([4, 5, 6, 7], 0)] {
            let colour = self.colour(Some(material), light);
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
            let colour = self.colour(Some(material), light);
            for (x, y) in [(-wide0, y0), (wide0, y0), (wide1, y1), (-wide1, y1)] {
                self.push(V3 { x, y, z: 0 }, (0, 0), colour);
            }
        }
    }

    fn model(&mut self, kind: u8, own: u8) {
        let model = &MODELS[kind as usize];
        let pick = |m: u8| if m == OWN { own } else { m };
        let quad = |b: &mut Self, p: [(i32, i32, i32); 4], material: u8, light: u8| {
            let c = b.colour(Some(pick(material)), light);
            for (x, y, z) in p {
                b.push(V3 { x: x << 8, y: y << 8, z: z << 8 }, (0, 0), c);
            }
        };
        const SIDES: [u8; 5] = [2, 1, 2, 1, 0];
        for h in model.hulls {
            let (b, t) = (h.bottom, h.top);
            let c = [
                (b[0], h.y0, b[1]),
                (b[2], h.y0, b[1]),
                (b[2], h.y0, b[3]),
                (b[0], h.y0, b[3]),
                (t[0], h.y1, t[1]),
                (t[2], h.y1, t[1]),
                (t[2], h.y1, t[3]),
                (t[0], h.y1, t[3]),
            ];
            for (i, q) in [[3, 0, 4, 7], [1, 2, 6, 5], [0, 1, 5, 4], [2, 3, 7, 6], [4, 5, 6, 7]].into_iter().enumerate() {
                quad(self, q.map(|k: usize| c[k]), h.materials[i], SIDES[i]);
            }
        }
        for p in model.patches {
            quad(self, p.corners(&model.hulls[0]), p.material, SIDES[p.side as usize]);
        }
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
