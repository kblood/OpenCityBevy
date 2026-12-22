//! All that swims in one frame, in one mesh with the vertex format of the game's material.

use crate::{
    body::{Face, Pose, Shape, bend, wave, waves},
    geo::lift,
    kinds::Kind,
};
use glam::{Mat3, Vec2, Vec3};

/// The material's code for a soft round shadow, and for what shines by itself.
pub const BLOB: u8 = 7;
pub const GLOW: u8 = 13;
/// No picture has more points than this; whatever comes later is left out.
pub const MOST: usize = 26_000;
/// The picture is about 90 degrees wide, and its corners are 49 degrees off the middle; this is 56, so that nobody is missed who
/// comes in while the camera turns.
const SIGHT: f32 = 0.56;

#[derive(Clone, Debug, Default)]
pub struct Batch {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[i8; 4]>,
    pub uvs: Vec<[f32; 2]>,
    pub colours: Vec<[u8; 4]>,
    pub indices: Vec<u32>,
    /// The points of one body, bent.
    bent: Vec<[f32; 3]>,
}

fn packed(n: Vec3) -> [i8; 4] {
    let n = n * 127.0;
    [n.x as i8, n.y as i8, n.z as i8, 0]
}

/// Somewhere between two colours; the code stays.
pub fn blend(from: [u8; 4], to: u32, share: f32) -> [u8; 4] {
    let [_, r, g, b] = to.to_be_bytes();
    let mix = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * share) as u8;
    [mix(from[0], r), mix(from[1], g), mix(from[2], b), from[3]]
}

impl Batch {
    pub fn with_room(verts: usize) -> Batch {
        Batch {
            positions: Vec::with_capacity(verts),
            normals: Vec::with_capacity(verts),
            uvs: Vec::with_capacity(verts),
            colours: Vec::with_capacity(verts),
            indices: Vec::with_capacity(verts * 3 / 2),
            bent: Vec::with_capacity(400),
        }
    }

    pub fn quad(&mut self, at: [Vec3; 4], normal: Vec3, uvs: [[f32; 2]; 4], colour: [u8; 4]) {
        let first = self.positions.len() as u32;
        self.positions.extend(at.map(|p| p.to_array()));
        self.normals.extend([packed(normal); 4]);
        self.uvs.extend(uvs);
        self.colours.extend([colour; 4]);
        self.indices.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
    }

    /// A shape as it stands, in the world's own places.
    pub fn faces(&mut self, faces: &[Face]) {
        for f in faces {
            self.quad(f.at, f.normal, [[0.0; 2]; 4], f.colour);
        }
    }

    /// An animal. Nothing when the picture is full.
    pub fn body(&mut self, kind: Kind, shape: &Shape, pose: &Pose) {
        let (first, sides) = (self.positions.len(), &shape.sides);
        if first + sides.len() * 4 > MOST {
            return;
        }
        let turn = Mat3::from_quat(pose.turn);
        let sized = turn * pose.size;
        self.bent.clear();
        if waves(kind) {
            // Most points have a neighbour as far along the body, and the sine is what costs.
            let (mut z, mut aside) = (f32::NAN, 0.0);
            self.bent.extend(shape.points.iter().map(|(p, _)| {
                if p.z != z {
                    (z, aside) = (p.z, wave(p.z, pose));
                }
                (pose.at + sized * Vec3::new(p.x + aside, p.y, p.z)).to_array()
            }));
        } else {
            self.bent.extend(shape.points.iter().map(|(p, limb)| (pose.at + sized * bend(kind, *p, *limb, pose)).to_array()));
        }
        let bent = &self.bent;
        self.positions.extend(sides.iter().flat_map(|f| f.at.map(|i| bent[usize::from(i)])));
        self.normals.extend(sides.iter().flat_map(|f| [packed(turn * f.normal); 4]));
        self.uvs.resize(self.positions.len(), [0.0; 2]);
        match pose.dye {
            Some((to, share)) => self.colours.extend(sides.iter().flat_map(|f| [blend(f.colour, to, share); 4])),
            None => self.colours.extend(sides.iter().flat_map(|f| [f.colour; 4])),
        }
        let corners = |n: usize| [0, 1, 2, 0, 2, 3].map(|i| (first + n * 4 + i) as u32);
        self.indices.extend((0..sides.len()).flat_map(corners));
    }

    /// A shadow: half sizes across `way` and along it.
    pub fn blob(&mut self, at: Vec3, way: Vec2, half: Vec2) {
        if self.positions.len() + 4 > MOST {
            return;
        }
        let (z, x) = (lift(way, 0.0) * half.y, Vec3::new(way.y, 0.0, -way.x) * half.x);
        let corners = [(0.0, 0.0), (0.0, 1.0), (1.0, 1.0), (1.0, 0.0)];
        let at = corners.map(|(u, v)| at + x * (u * 2.0 - 1.0) + z * (v * 2.0 - 1.0));
        self.quad(at, Vec3::Y, corners.map(|(u, v)| [u, v]), [0, 0, 0, BLOB]);
    }

    /// A flat patch on the water, seen from above: foam, a ring, ink.
    pub fn patch(&mut self, at: Vec3, way: Vec2, half: Vec2, colour: u32, code: u8) {
        if self.positions.len() + 4 > MOST {
            return;
        }
        let (z, x) = (lift(way, 0.0) * half.y, Vec3::new(way.y, 0.0, -way.x) * half.x);
        let [_, r, g, b] = colour.to_be_bytes();
        self.quad([at - x - z, at - x + z, at + x + z, at + x - z], Vec3::Y, [[0.0; 2]; 4], [r, g, b, code]);
    }
}

/// Where somebody looks from.
#[derive(Clone, Copy, Debug, Default)]
pub struct Eye {
    pub at: Vec3,
    pub forward: Vec3,
}
impl Eye {
    /// How far away a thing is that reaches so far round its middle, if it is in sight and not farther than `most`.
    pub fn sees(&self, at: Vec3, round: f32, most: f32) -> Option<f32> {
        let to = at - self.at;
        let far = to.length();
        (far < most + round && to.dot(self.forward) + round > SIGHT * far).then_some(far)
    }
}
