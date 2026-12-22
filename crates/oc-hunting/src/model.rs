//! Boxes and flat shapes in the vertex format of the game's material.

use glam::{Affine3A, Vec2, Vec3, Vec3A};

/// The material's codes for what shines by itself, and for dark glass.
pub const GLOW: u8 = 13;
pub const GLASS: u8 = 2;

#[derive(Clone, Copy, Debug)]
pub struct Vert {
    pub at: Vec3A,
    pub normal: Vec3A,
    pub colour: [u8; 4],
}

/// Every four points are a face.
#[derive(Clone, Debug, Default)]
pub struct Part(pub Vec<Vert>);

pub fn paint(hex: u32, code: u8) -> [u8; 4] {
    [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8, code]
}

impl Part {
    /// A face in the order that looks outward; one without a size is left out.
    pub fn face(&mut self, corners: [Vec3; 4], colour: [u8; 4]) {
        let [a, b, c, d] = corners;
        let normal = (c - a).cross(d - b);
        if normal.length_squared() > 1e-16 {
            let normal = Vec3A::from(normal.normalize());
            self.0.extend(corners.map(|p| Vert { at: p.into(), normal, colour }));
        }
    }

    /// An upright box by its centre and full size.
    pub fn block(&mut self, centre: Vec3, size: Vec3, hex: u32, code: u8) {
        self.beam(centre - Vec3::Y * size.y / 2.0, centre + Vec3::Y * size.y / 2.0, Vec2::new(size.x, size.z), hex, code);
    }

    /// A box from the middle of its foot to the middle of its top, both cut level: `thick` is its full width along x and z.
    pub fn beam(&mut self, foot: Vec3, top: Vec3, thick: Vec2, hex: u32, code: u8) {
        let (half, colour) = (thick / 2.0, paint(hex, code));
        let p = |x: f32, up: bool, z: f32| if up { top } else { foot } + Vec3::new(x * half.x, 0.0, z * half.y);
        self.face([p(-1.0, true, -1.0), p(-1.0, true, 1.0), p(1.0, true, 1.0), p(1.0, true, -1.0)], colour);
        self.face([p(-1.0, false, -1.0), p(1.0, false, -1.0), p(1.0, false, 1.0), p(-1.0, false, 1.0)], colour);
        self.face([p(-1.0, false, 1.0), p(1.0, false, 1.0), p(1.0, true, 1.0), p(-1.0, true, 1.0)], colour);
        self.face([p(1.0, false, -1.0), p(-1.0, false, -1.0), p(-1.0, true, -1.0), p(1.0, true, -1.0)], colour);
        self.face([p(1.0, false, 1.0), p(1.0, false, -1.0), p(1.0, true, -1.0), p(1.0, true, 1.0)], colour);
        self.face([p(-1.0, false, -1.0), p(-1.0, false, 1.0), p(-1.0, true, 1.0), p(-1.0, true, -1.0)], colour);
    }

    /// A flat shape on the ground, longer along z, its corners cut off.
    pub fn patch(&mut self, at: Vec2, half: Vec2, hex: u32) {
        let p = |x: f32, z: f32| Vec3::new(at.x + x * half.x, 0.0, at.y + z * half.y);
        self.face([p(-0.6, -1.0), p(-0.6, 1.0), p(0.6, 1.0), p(0.6, -1.0)], paint(hex, 0));
        self.face([p(0.6, -0.6), p(0.6, 0.6), p(1.0, 0.45), p(1.0, -0.45)], paint(hex, 0));
        self.face([p(-1.0, -0.45), p(-1.0, 0.45), p(-0.6, 0.6), p(-0.6, -0.6)], paint(hex, 0));
    }
}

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
        self.positions.extend(part.0.iter().map(|v| place.transform_point3a(v.at).to_array()));
        // Four points have one normal.
        for face in part.0.chunks_exact(4) {
            self.normals.extend([packed((place.matrix3 * face[0].normal).normalize_or_zero()); 4]);
        }
        self.uvs.resize(self.positions.len(), [0.0; 2]);
        self.colours.extend(part.0.iter().map(|v| v.colour));
        let faces = part.0.len() as u32 / 4;
        self.indices.extend((0..faces).flat_map(|f| [0, 1, 2, 0, 2, 3].map(|i| first + f * 4 + i)));
    }
}
