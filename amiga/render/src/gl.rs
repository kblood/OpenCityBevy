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
    /// The same for quads from all over the array: quad `n` is the vertices from `4 * n` on.
    fn list(&mut self, quads: &[u32]);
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

/// One side of a solid, or a part of it with its own skin.
#[derive(Clone, Copy)]
struct Side {
    quad: u32,
    /// It faces the eye if the eye's coordinate `axis` is beyond this.
    limit: Fx,
    skin: u16,
    /// 0 to 5: west, east, north, south, up, down.
    axis: u8,
}

/// The city as the library sees it.
pub struct Scene {
    /// The first quad of each group of ground.
    ground: Vec<u32>,
    /// The sides of all objects, and where those of each begin; one more at the end.
    sides: Vec<Side>,
    objects: Vec<u32>,
    /// What is seen of each skin, and the skins in the order in which they came.
    lists: Vec<Vec<u32>>,
    skins_seen: Vec<u16>,
    /// The movers that nothing hides.
    seen: Vec<u16>,
    horizon: Horizon,
    /// First vertex and count of each model in each colour.
    movers: Vec<(u32, u32)>,
    materials: usize,
    haze: [u8; 3],
    /// First vertex of the sky's bands.
    sky: u32,
    pub skins: u32,
    pub texture_bytes: u32,
    pub vertices: u32,
}

const WHITE: u16 = 0;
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

impl Builder<'_> {
    fn solid(&mut self, s: &Solid, out: &mut Vec<Side>, gl: &mut impl Gl) {
        let city = self.city;
        let sign = (s.texture == SIGN).then(|| &city.signs[s.sign as usize]);
        let main = match sign {
            Some(sign) => self.skin(gl, sign.texture, LETTERS),
            None => self.skin(gl, s.texture, s.wall),
        };
        // The ground floor of a house may have a skin of its own.
        let split = sign.is_none() && s.shop != NONE && s.texture != NONE && s.y1 - s.y0 > SHOP;
        let shop = if split { self.skin(gl, s.shop, s.wall) } else { WHITE };
        let mut push = |b: &mut Self, axis: u8, limit: Fx, skin: u16| {
            out.push(Side { quad: b.all.len() as u32 / 4 - 1, limit, skin, axis });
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
                let light = self.look.light[i];
                let c = self.colour((skin == WHITE).then_some(s.wall), light);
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
                push(self, i as u8, limit, skin);
            }
        }
        if s.faces & TOP != 0 {
            let c = self.colour(Some(s.roof), self.look.light[4]);
            for (x, z) in [(s.x0, s.z0), (s.x0, s.z1), (s.x1, s.z1), (s.x1, s.z0)] {
                self.push(V3 { x, y: s.y1, z }, (0, 0), c);
            }
            push(self, 4, s.y1, WHITE);
        }
        if s.faces & BOTTOM != 0 {
            let c = self.colour(Some(s.wall), 3);
            for (x, z) in [(s.x0, s.z1), (s.x0, s.z0), (s.x1, s.z0), (s.x1, s.z1)] {
                self.push(V3 { x, y: s.y0, z }, (0, 0), c);
            }
            push(self, 5, -s.y0, WHITE);
        }
    }
}

impl Scene {
    /// Hands everything to the library. Needs no floating point and about a second on the slowest machine.
    pub fn new(city: &City, night: bool, gl: &mut impl Gl) -> Scene {
        let look = &city.looks[night as usize];
        let mut b = Builder { city, look, night, all: Vec::new(), skins: Vec::new() };
        gl.texture(WHITE, 0, 8, &[0xFFFF; 64]);
        let mut ground = Vec::with_capacity(city.groups.len());
        for g in &city.groups {
            ground.push(b.all.len() as u32 / 4);
            for g in &city.grounds[g.first as usize..][..g.count as usize] {
                let c = b.colour(Some(g.material), look.light[4]);
                for (x, z) in [(g.x0, g.z0), (g.x0, g.z1), (g.x1, g.z1), (g.x1, g.z0)] {
                    b.push(V3 { x, y: g.y, z }, (0, 0), c);
                }
            }
        }
        let (mut sides, mut objects) = (Vec::new(), Vec::with_capacity(city.objects.len() + 1));
        for o in &city.objects {
            objects.push(sides.len() as u32);
            for s in &city.solids[o.first as usize..][..o.count as usize] {
                b.solid(s, &mut sides, gl);
            }
        }
        objects.push(sides.len() as u32);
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
            sides,
            objects,
            lists: vec![Vec::new(); skins as usize + 1],
            skins_seen: Vec::new(),
            seen: Vec::new(),
            horizon: Horizon::default(),
            movers,
            materials,
            haze,
            sky,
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
        // Bottom to top.
        let list = &mut self.lists[WHITE as usize];
        for &g in front.groups.iter().rev() {
            let first = self.ground[g as usize];
            list.extend(first..first + city.groups[g as usize].count as u32);
        }
        gl.list(list);
        list.clear();
        gl.depth(true);
        // Nearest first: the depth test then saves texturing what they cover, and the horizon knows what hides the next.
        let e = view.eye.at;
        let eye = [-e.x, e.x, -e.z, e.z, e.y, -e.y];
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
                    for s in &self.sides[self.objects[i as usize] as usize..self.objects[i as usize + 1] as usize] {
                        if eye[s.axis as usize] > s.limit {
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
