//! All horses and loose poles of one frame in one mesh, in the vertex format of the game's material.

use crate::{
    ahead,
    breed::{Build, Coat},
    flat, left, lift,
    model::{Model, Part},
    places::{Brick, FENCE_HALF, FENCES},
    pose::{Head, bit, joints},
    ride::Horse,
};
use glam::{Affine3A, Mat3, Quat, Vec2, Vec3, Vec3A};

/// The material's code for a soft round shadow on the ground.
const BLOB: u8 = 7;
/// The code for what glows by itself.
const GLOW: u8 = 13;
/// A tile of the city's textures covers this many metres.
const TILE: f32 = 8.0;
/// The picture is about 90 degrees wide; what is nearer than this is always drawn.
const SIGHT: f32 = 0.5;
const BESIDE: f32 = 6.0;
/// From here on the simple shape is enough, and from there on nothing is drawn.
pub const PLAIN: f32 = 34.0;
pub const SEEN: f32 = 250.0;

#[derive(Clone, Debug, Default)]
pub struct Batch {
    pub positions: Vec<[f32; 3]>,
    /// The fourth is the texture layer.
    pub normals: Vec<[i8; 4]>,
    pub uvs: Vec<[f32; 2]>,
    /// The fourth is the code.
    pub colours: Vec<[u8; 4]>,
    pub indices: Vec<u32>,
}

fn packed(n: Vec3A, layer: u8) -> [i8; 4] {
    let n = n * 127.0;
    [n.x as i8, n.y as i8, n.z as i8, layer as i8]
}

impl Batch {
    pub fn with_room(verts: usize) -> Batch {
        Batch {
            positions: Vec::with_capacity(verts),
            normals: Vec::with_capacity(verts),
            uvs: Vec::with_capacity(verts),
            colours: Vec::with_capacity(verts),
            indices: Vec::with_capacity(verts * 3 / 2),
        }
    }

    pub fn part(&mut self, part: &Part, place: &Affine3A) {
        let first = self.positions.len() as u32;
        self.positions.extend(part.verts.iter().map(|v| place.transform_point3a(v.at).to_array()));
        // Four points have one normal.
        for face in part.verts.chunks_exact(4) {
            self.normals.extend([packed((place.matrix3 * face[0].normal).normalize_or_zero(), 0); 4]);
        }
        self.uvs.resize(self.positions.len(), [0.0; 2]);
        self.colours.extend(part.verts.iter().map(|v| v.colour));
        let faces = part.verts.len() as u32 / 4;
        self.indices.extend((0..faces).flat_map(|f| [0, 1, 2, 0, 2, 3].map(|i| first + f * 4 + i)));
    }

    /// Four corners, counter-clockwise from outside.
    pub fn quad(&mut self, corners: [Vec3; 4], uvs: [Vec2; 4], [r, g, b]: [u8; 3], layer: u8, code: u8) {
        let normal = Vec3A::from((corners[1] - corners[0]).cross(corners[3] - corners[0]).normalize_or(Vec3::Y));
        let first = self.positions.len() as u32;
        for (p, uv) in corners.into_iter().zip(uvs) {
            self.positions.push(p.to_array());
            self.normals.push(packed(normal, layer));
            self.uvs.push(uv.to_array());
            self.colours.push([r, g, b, code]);
        }
        self.indices.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
    }

    /// A shadow on the ground: half sizes across `way` and along it.
    fn blob(&mut self, at: Vec3, way: Vec2, half: Vec2) {
        let (z, x) = (lift(way, 0.0) * half.y, lift(left(way), 0.0) * half.x);
        let uv = [(0.0, 0.0), (0.0, 1.0), (1.0, 1.0), (1.0, 0.0)];
        let corners = uv.map(|(u, v)| at + x * (u * 2.0 - 1.0) + z * (v * 2.0 - 1.0));
        self.quad(corners, uv.map(|(u, v)| Vec2::new(u, v)), [0; 3], 0, BLOB);
    }

    /// A box of a place, its texture in metres. What lies flat shows only its top.
    pub fn brick(&mut self, b: &Brick) {
        let turn = Mat3::from_quat(Quat::from_rotation_y(b.yaw) * Quat::from_rotation_x(b.pitch));
        let half = b.size / 2.0;
        let (x, y, z) = (Vec3::X, Vec3::Y, Vec3::Z);
        let sides = [(y, x, -z), (x, -z, y), (-x, z, y), (z, x, y), (-z, -x, y), (-y, x, z)];
        // Paint and paving is thinner than anything that stands.
        let lies = b.size.y <= 0.04;
        let [_, red, green, blue] = b.colour.to_be_bytes();
        for (n, u, v) in &sides[..if lies { 1 } else { 6 }] {
            let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(s, t)| {
                let p = (*n + *u * s + *v * t) * half;
                let narrow = if p.y > 0.0 { b.taper } else { Vec2::ONE };
                (p, b.at + turn * Vec3::new(p.x * narrow.x, p.y, p.z * narrow.y))
            });
            let uvs = corners.map(|(own, p)| if lies { flat(p) } else { Vec2::new(own.dot(*u), -own.dot(*v)) } / TILE);
            self.quad(corners.map(|c| c.1), uvs, [red, green, blue], b.look as u8, b.code);
        }
    }

    /// A light that stands in the world, such as the marks of a race.
    pub fn glow(&mut self, foot: Vec3, height: f32, half: f32, colour: u32) {
        let brick = Brick { code: GLOW, ..Brick::on(foot.x, foot.y, foot.z, [half * 2.0, height, half * 2.0], colour) };
        self.brick(&brick);
    }

    /// A thin square stick between two places.
    pub fn stick(&mut self, a: Vec3, b: Vec3, half: f32, colours: [u32; 3]) {
        let mut one = Part::default();
        one.bar(a, Vec2::splat(half), b, Vec2::splat(half), colours);
        self.part(&one, &Affine3A::IDENTITY);
    }
}

/// Where somebody looks from, and the time in seconds.
#[derive(Clone, Copy, Debug)]
pub struct Eye {
    pub at: Vec3,
    pub forward: Vec3,
    pub time: f32,
}
impl Eye {
    /// How far away a thing is that is in sight, up to a distance.
    pub fn sees(&self, at: Vec3, most: f32) -> Option<f32> {
        let to = at - self.at;
        let far = to.length();
        (far < BESIDE || far < most && to.dot(self.forward) > SIGHT * far).then_some(far)
    }
}

/// What a horse looks like.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Looks {
    pub build: Build,
    pub coat: Coat,
    pub cloth: u32,
}

/// The shapes that were needed so far, made once each.
#[derive(Default)]
pub struct Shapes(Vec<(Looks, Model)>);
impl Shapes {
    pub fn model(&mut self, looks: Looks) -> &Model {
        let at = self.0.iter().position(|s| s.0 == looks).unwrap_or_else(|| {
            self.0.push((looks, Model::new(looks.build, looks.coat, looks.cloth)));
            self.0.len() - 1
        });
        &self.0[at].1
    }

    /// Draws a horse unless it is out of sight. `tack` puts a saddle on; `hands` hold the reins.
    pub fn draw(&mut self, h: &Horse, head: &Head, looks: Looks, tack: bool, hands: Option<[Vec3; 2]>, eye: &Eye, out: &mut Batch) {
        let Some(away) = eye.sees(h.at, SEEN) else { return };
        let model = self.model(looks);
        // Not all in the same beat.
        let places = joints(h, head, model, eye.time + looks.cloth as f32 * 0.37 % 40.0);
        let near = away < PLAIN;
        for part in if near { &model.near } else { &model.far } {
            out.part(part, &places[part.joint]);
        }
        if near && tack {
            for part in &model.tack {
                out.part(part, &places[part.joint]);
            }
            if away < PLAIN * 0.6 {
                let neck = places[1].transform_point3(Vec3::new(0.0, 0.32, -0.02));
                for (i, from) in bit(h, &places).into_iter().enumerate() {
                    // Without a rider they lie on the neck.
                    out.stick(from, hands.map_or(neck, |h| h[i]), 0.009, [0x2a1c14; 3]);
                }
            }
        }
        if away < PLAIN * 2.0 {
            let half = h.half() * Vec2::new(1.25, 1.0) * (1.0 + h.lies * 0.5);
            let ground = if h.aloft { h.at.y - (h.at.y * 0.9).clamp(0.0, 1.2) } else { h.at.y };
            out.blob(Vec3::new(h.at.x, ground + 0.03, h.at.z), ahead(h.yaw), half);
        }
    }
}

/// All that stands on the grounds, in pieces so that what is out of the picture is left out, each with its least and greatest corner.
pub fn built() -> Vec<(Batch, Vec3, Vec3)> {
    const PIECE: f32 = 130.0;
    let mut pieces: std::collections::BTreeMap<(i32, i32), Batch> = std::collections::BTreeMap::new();
    for b in crate::places::bricks().iter().filter(|b| b.seen) {
        let key = ((b.at.x / PIECE).floor() as i32, (b.at.z / PIECE).floor() as i32);
        pieces.entry(key).or_default().brick(b);
    }
    let bounds = |b: Batch| {
        let all = || b.positions.iter().map(|p| Vec3::from_array(*p));
        let (low, high) = (all().fold(Vec3::MAX, Vec3::min), all().fold(Vec3::MIN, Vec3::max));
        (b, low, high)
    };
    pieces.into_values().map(bounds).collect()
}

/// The two poles of a fence: on their cups, or on the ground.
pub fn poles(i: usize, stands: bool, out: &mut Batch) {
    const PAINT: [u32; 4] = [0xc2453a, 0x3a68a8, 0xd9a52f, 0x3f8a55];
    let f = &FENCES[i];
    let (way, side) = (ahead(f.yaw), left(ahead(f.yaw)));
    let at = if stands { [(0.0, f.high - 0.07), (0.0, f.high * 0.5)] } else { [(0.75, 0.07), (0.35, 0.07)] };
    for (k, (on, y)) in at.into_iter().enumerate() {
        // On the ground they lie a little askew.
        let askew = if stands { 0.0 } else { 0.25 - 0.4 * k as f32 };
        let point = |t: f32| lift(f.at + side * (t * FENCE_HALF) + way * (on + askew * t), y);
        for s in 0..6 {
            let colour = if s % 2 == 0 { PAINT[i % 4] } else { 0xe8e4d8 };
            out.stick(point(-1.0 + s as f32 / 3.0), point(-1.0 + (s + 1) as f32 / 3.0), 0.06, [colour; 3]);
        }
    }
}
