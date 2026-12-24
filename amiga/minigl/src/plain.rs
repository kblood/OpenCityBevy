//! [`Gl`] in the plainest way: every dot worked out alone, with floating point and a depth of 32 bits. It shows what a card
//! should make of the same calls, so that a card's picture has something to be compared with. Far too slow to play with.

use oc_amiga_render::{
    gl::*,
    overlay::{Area, TILE},
};
use std::collections::BTreeMap;

type M = [f32; 16];

#[derive(Default)]
pub struct Plain {
    w: usize,
    h: usize,
    pub picture: Vec<[u8; 3]>,
    depths: Vec<f32>,
    all: Vec<Vertex>,
    /// The sizes of each skin, largest first.
    skins: BTreeMap<u16, Vec<(usize, Vec<u16>)>>,
    tiles: BTreeMap<u16, Vec<u16>>,
    projection: M,
    view: M,
    model: Option<M>,
    fog: ([f32; 3], f32, f32),
    skin: u16,
    depth: bool,
}

/// A corner: place before the projection's division, then texture.
type Corner = [f32; 6];

fn times(m: &M, v: [f32; 4]) -> [f32; 4] {
    std::array::from_fn(|r| (0..4).map(|c| m[c * 4 + r] * v[c]).sum())
}
fn rgb(p: u16) -> [f32; 3] {
    [(p >> 11) as f32 / 31.0, (p >> 5 & 63) as f32 / 63.0, (p & 31) as f32 / 31.0]
}

impl Plain {
    pub fn new(width: i32, height: i32) -> Plain {
        let (w, h) = (width as usize, height as usize);
        Plain { w, h, picture: vec![[0; 3]; w * h], depths: vec![0.0; w * h], ..Plain::default() }
    }

    /// Three corners on the picture: x, y, 1/w, u/w, v/w and depth.
    fn triangle(&mut self, t: [&Corner; 3], colour: [f32; 3]) {
        let [a, b, c] = t;
        let whole = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
        if whole.abs() < 1e-6 {
            return;
        }
        // How each value grows to the right and down.
        let slope = |k: usize| {
            let (p, q) = (b[k] - a[k], c[k] - a[k]);
            ((p * (c[1] - a[1]) - q * (b[1] - a[1])) / whole, (q * (b[0] - a[0]) - p * (c[0] - a[0])) / whole)
        };
        let (dw, du, dv, dz) = (slope(2), slope(3), slope(4), slope(5));
        let span = |k: usize, most: usize| {
            let (low, high) = (a[k].min(b[k]).min(c[k]), a[k].max(b[k]).max(c[k]));
            ((low - 0.5).ceil().max(0.0) as usize, ((high - 0.5).floor() + 1.0).clamp(0.0, most as f32) as usize)
        };
        let ((x0, x1), (y0, y1)) = (span(0, self.w), span(1, self.h));
        let skin = self.skins.get(&self.skin);
        for y in y0..y1 {
            for x in x0..x1 {
                let (px, py) = (x as f32 + 0.5 - a[0], y as f32 + 0.5 - a[1]);
                let i = (px * (c[1] - a[1]) - (c[0] - a[0]) * py) / whole;
                let j = ((b[0] - a[0]) * py - px * (b[1] - a[1])) / whole;
                if i < 0.0 || j < 0.0 || i + j > 1.0 {
                    continue;
                }
                let here = |k: usize, d: (f32, f32)| a[k] + d.0 * px + d.1 * py;
                let (away, z, at) = (1.0 / here(2, dw), here(5, dz), y * self.w + x);
                if self.depth && z > self.depths[at] {
                    continue;
                }
                if self.depth {
                    self.depths[at] = z;
                }
                let (u, v) = (here(3, du) * away, here(4, dv) * away);
                let mut c = colour;
                if let Some(levels) = skin.filter(|l| !l.is_empty()) {
                    let large = levels[0].0 as f32;
                    let grow = |d: (f32, f32), v: f32| ((d.0 - v * dw.0) * away * large, (d.1 - v * dw.1) * away * large);
                    let ((ux, uy), (vx, vy)) = (grow(du, u), grow(dv, v));
                    let level = (ux * ux + vx * vx).max(uy * uy + vy * vy).max(1e-12).log2() / 2.0;
                    let (size, texels) = &levels[(level + 0.5).floor().clamp(0.0, levels.len() as f32 - 1.0) as usize];
                    let pick = |v: f32| ((v - v.floor()) * *size as f32) as usize % size;
                    let texel = rgb(texels[pick(v) * size + pick(u)]);
                    c = [c[0] * texel[0], c[1] * texel[1], c[2] * texel[2]];
                }
                let (fog, start, end) = self.fog;
                let far = ((away - start) / (end - start)).clamp(0.0, 1.0);
                self.picture[at] = std::array::from_fn(|k| ((c[k] + (fog[k] - c[k]) * far) * 255.0 + 0.5) as u8);
            }
        }
    }
}

impl Gl for Plain {
    fn texture(&mut self, id: u16, level: u8, size: u16, pixels: &[u16]) {
        let levels = self.skins.entry(id).or_default();
        levels.truncate(level as usize);
        levels.push((size as usize, pixels.to_vec()));
    }
    fn vertices(&mut self, all: Vec<Vertex>) {
        self.all = all;
    }
    fn repaint(&mut self, first: u32, colours: &[[u8; 4]]) {
        for (quad, c) in self.all[first as usize * 4..].chunks_exact_mut(4).zip(colours) {
            quad.iter_mut().for_each(|v| v.rgba = *c);
        }
    }
    fn replace(&mut self, first: u32, with: &[Vertex]) {
        self.all[first as usize * 4..][..with.len()].copy_from_slice(with);
    }
    fn begin(&mut self, projection: &Matrix, view: &Matrix, fog: &Fog) {
        (self.projection, self.view) = (projection.map(f32::from_bits), view.map(f32::from_bits));
        self.fog = (fog.colour.map(|c| c as f32 / 255.0), f32::from_bits(fog.start), f32::from_bits(fog.end));
        self.picture.fill(fog.colour);
        self.depths.fill(1.0);
    }
    fn depth(&mut self, on: bool) {
        self.depth = on;
    }
    fn skin(&mut self, id: u16) {
        self.skin = id;
    }
    fn model(&mut self, matrix: Option<&Matrix>) {
        self.model = matrix.map(|m| m.map(f32::from_bits));
    }
    fn quads(&mut self, first: u32, count: u32) {
        for q in (first as usize..(first + count) as usize).step_by(4) {
            let quad: [Vertex; 4] = std::array::from_fn(|i| self.all[q + i]);
            let corners = quad.map(|v| {
                let [x, y, z] = v.place.map(f32::from_bits);
                let p = self.model.map_or([x, y, z, 1.0], |m| times(&m, [x, y, z, 1.0]));
                let [x, y, z, w] = times(&self.projection, times(&self.view, p));
                [x, y, w, f32::from_bits(v.uv[0]), f32::from_bits(v.uv[1]), z]
            });
            // Cut off what is nearer than the near plane.
            let mut poly: Vec<Corner> = Vec::with_capacity(5);
            for i in 0..4 {
                let (p, q) = (corners[i], corners[(i + 1) % 4]);
                let (a, b) = (p[5] + p[2], q[5] + q[2]);
                if a >= 0.0 {
                    poly.push(p);
                }
                if (a >= 0.0) != (b >= 0.0) {
                    poly.push(std::array::from_fn(|k| p[k] + (q[k] - p[k]) * a / (a - b)));
                }
            }
            if poly.len() < 3 {
                continue;
            }
            for p in &mut poly {
                let part = 1.0 / p[2].max(1e-6);
                *p = [
                    (p[0] * part + 1.0) * self.w as f32 / 2.0,
                    (1.0 - p[1] * part) * self.h as f32 / 2.0,
                    part,
                    p[3] * part,
                    p[4] * part,
                    p[5] * part * 0.5 + 0.5,
                ];
            }
            // Rows run down, so what faces us turns the other way here.
            let area: f32 = (0..poly.len()).map(|i| (poly[i], poly[(i + 1) % poly.len()])).map(|(a, b)| a[0] * b[1] - a[1] * b[0]).sum();
            if area >= 0.0 {
                continue;
            }
            let c = quad[3].rgba;
            for i in 1..poly.len() - 1 {
                self.triangle([&poly[0], &poly[i], &poly[i + 1]], [c[0], c[1], c[2]].map(|c| c as f32 / 255.0));
            }
        }
    }
    fn list(&mut self, quads: &[u32]) {
        quads.iter().for_each(|q| self.quads(q * 4, 4));
    }
    fn tile(&mut self, id: u16, pixels: &[u16]) {
        self.tiles.insert(id, pixels.to_vec());
    }
    fn part(&mut self, id: u16, pixels: &[u16], a: Area) {
        // Only what a card would get, so that a picture shows if that is too little.
        let tile = self.tiles.entry(id).or_insert_with(|| vec![0; (TILE * TILE) as usize]);
        for y in a.y..a.y + a.h {
            let row = (y * TILE + a.x) as usize..(y * TILE + a.x + a.w) as usize;
            tile[row.clone()].copy_from_slice(&pixels[row]);
        }
    }
    fn flat(&mut self, id: u16, x: i32, y: i32) {
        let Some(tile) = self.tiles.get(&id) else { return };
        for (n, p) in tile.iter().enumerate() {
            let (x, y) = (x + n as i32 % TILE, y + n as i32 / TILE);
            if (0..self.w as i32).contains(&x) && (0..self.h as i32).contains(&y) {
                let under = &mut self.picture[y as usize * self.w + x as usize];
                let cover = (p & 15) as u32;
                *under =
                    std::array::from_fn(|k| (((p >> (12 - 4 * k) & 15) as u32 * 17 * cover + under[k] as u32 * (15 - cover)) / 15) as u8);
            }
        }
    }
    fn end(&mut self) {}
}
