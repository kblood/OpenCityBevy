//! All animals and all that moves on the farm in one mesh a frame, in the vertex format of the game's material.

use crate::{
    beast::{Figure, Kind, ahead, flat, lift},
    model::{Model, Part, model},
    pose::joints,
};
use glam::{Affine3A, Quat, Vec2, Vec3, Vec3A};

/// The material's code for a soft round shadow on the ground.
const BLOB: u8 = 7;
/// The picture is about 90 degrees wide; what is nearer than `BESIDE` is always drawn.
const SIGHT: f32 = 0.5;
const BESIDE: f32 = 6.0;

#[derive(Clone, Debug, Default)]
pub struct Batch {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[i8; 4]>,
    pub uvs: Vec<[f32; 2]>,
    pub colours: Vec<[u8; 4]>,
    pub indices: Vec<u32>,
}

fn packed(n: Vec3A) -> [i8; 4] {
    let n = n * 127.0;
    [n.x as i8, n.y as i8, n.z as i8, 0]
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
            self.normals.extend([packed((place.matrix3 * face[0].normal).normalize_or_zero()); 4]);
        }
        self.uvs.resize(self.positions.len(), [0.0; 2]);
        self.colours.extend(part.verts.iter().map(|v| v.colour));
        self.faces(first, part.verts.len() as u32 / 4);
    }

    fn faces(&mut self, first: u32, count: u32) {
        self.indices.extend((0..count).flat_map(|f| [0, 1, 2, 0, 2, 3].map(|i| first + f * 4 + i)));
    }

    /// One face with corners counter-clockwise from outside.
    fn quad(&mut self, corners: [Vec3; 4], uvs: [[f32; 2]; 4], normal: Vec3, colour: [u8; 4]) {
        let first = self.positions.len() as u32;
        self.positions.extend(corners.map(|c| c.to_array()));
        self.normals.extend([packed(normal.into()); 4]);
        self.uvs.extend(uvs);
        self.colours.extend([colour; 4]);
        self.faces(first, 1);
    }

    /// A box in one colour by its middle and half size.
    pub fn block(&mut self, at: Vec3, half: Vec3, turn: Quat, hex: u32, code: u8) {
        let colour = [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8, code];
        let (x, y, z) = (turn * Vec3::X * half.x, turn * Vec3::Y * half.y, turn * Vec3::Z * half.z);
        for (n, u, v) in [(x, y, z), (y, z, x), (z, x, y)] {
            let normal = n.normalize_or(Vec3::Y);
            self.quad([at + n - u - v, at + n + u - v, at + n + u + v, at + n - u + v], [[0.0; 2]; 4], normal, colour);
            self.quad([at - n - u - v, at - n - u + v, at - n + u + v, at - n + u - v], [[0.0; 2]; 4], -normal, colour);
        }
    }

    /// A level rectangle on the ground.
    pub fn floor(&mut self, low: Vec2, high: Vec2, y: f32, hex: u32) {
        let colour = [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8, 0];
        let corners = [low, Vec2::new(low.x, high.y), high, Vec2::new(high.x, low.y)].map(|p| lift(p, y));
        self.quad(corners, [[0.0; 2]; 4], Vec3::Y, colour);
    }

    /// A shadow on the ground: half sizes across `way` and along it.
    pub fn shadow(&mut self, at: Vec3, way: Vec2, half: Vec2) {
        let (z, x) = (lift(way, 0.0) * half.y, Vec3::new(way.y, 0.0, -way.x) * half.x);
        self.quad(
            [at - x - z, at - x + z, at + x + z, at + x - z],
            [[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]],
            Vec3::Y,
            [0, 0, 0, BLOB],
        );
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

/// Every shape, made once: three coats of each kind.
pub struct Shapes(Vec<Model>);
impl Default for Shapes {
    fn default() -> Shapes {
        Shapes(Kind::ALL.iter().flat_map(|k| (0..3).map(|coat| model(*k, coat))).collect())
    }
}
impl Shapes {
    pub fn model(&self, kind: Kind, coat: u8) -> &Model {
        &self.0[kind as usize * 3 + usize::from(coat % 3)]
    }

    /// Draws an animal, unless it is out of sight. `ground` is under its shadow.
    pub fn draw(&self, f: &Figure, ground: f32, eye: &Eye, out: &mut Batch) {
        let facts = f.kind.facts();
        let Some(away) = eye.sees(f.at, facts.most) else { return };
        let model = self.model(f.kind, f.coat);
        let places = joints(f, model, eye.time);
        for part in if away < facts.far { &model.near } else { &model.far } {
            if let Some(place) = &places[part.joint] {
                out.part(part, place);
            }
        }
        if away < facts.far * 2.0 && f.float < 0.5 {
            let wide = 1.25 + 0.9 * f.fall;
            let half = Vec2::new(facts.half.x * wide, facts.half.z * 1.05) * f.size;
            out.shadow(lift(flat(f.at), ground + 0.03), ahead(f.yaw), half);
        }
    }
}
