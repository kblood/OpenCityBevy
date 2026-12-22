//! The helicopter and the spike strip as coloured boxes, in the low-poly look of the game. Our own drawing, no badge or brand.

use glam::Vec3;

/// A box in the frame of its thing: middle, size, and colour as sRGB.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Block {
    pub at: Vec3,
    pub size: Vec3,
    pub colour: [u8; 3],
}
const fn block(at: [f32; 3], size: [f32; 3], colour: [u8; 3]) -> Block {
    Block { at: Vec3::from_array(at), size: Vec3::from_array(size), colour }
}

const NAVY: [u8; 3] = [28, 38, 66];
const WHITE: [u8; 3] = [214, 218, 222];
const GLASS: [u8; 3] = [70, 104, 120];
const STEEL: [u8; 3] = [62, 64, 70];

/// Its middle at the origin, the nose along +z.
pub const HELICOPTER: [Block; 13] = [
    block([0.0, 0.0, 0.2], [1.7, 1.5, 3.2], NAVY),
    block([0.0, 0.05, 2.2], [1.5, 1.1, 1.0], GLASS),
    block([0.0, -0.45, 2.5], [1.2, 0.4, 0.9], NAVY),
    block([0.0, -0.2, 0.2], [1.74, 0.3, 3.0], WHITE),
    block([0.0, 0.95, 0.0], [0.9, 0.45, 1.8], NAVY),
    block([0.0, 0.35, -3.2], [0.42, 0.45, 3.9], NAVY),
    block([0.0, 0.95, -5.0], [0.14, 1.5, 0.7], WHITE),
    block([0.0, 0.4, -4.6], [1.7, 0.08, 0.5], NAVY),
    block([0.85, -1.25, 0.3], [0.12, 0.12, 3.4], STEEL),
    block([-0.85, -1.25, 0.3], [0.12, 0.12, 3.4], STEEL),
    block([0.0, -0.98, 1.1], [1.6, 0.5, 0.1], STEEL),
    block([0.0, -0.98, -0.5], [1.6, 0.5, 0.1], STEEL),
    block([0.0, -0.85, 1.9], [0.4, 0.35, 0.4], WHITE),
];
/// Turns about y at [`ROTOR_AT`].
pub const ROTOR: [Block; 3] = [
    block([0.0, 0.0, 0.0], [9.6, 0.05, 0.3], STEEL),
    block([0.0, 0.0, 0.0], [0.3, 0.05, 9.6], STEEL),
    block([0.0, -0.1, 0.0], [0.4, 0.3, 0.4], STEEL),
];
pub const ROTOR_AT: Vec3 = Vec3::new(0.0, 1.4, 0.0);
/// Turns about x at [`TAIL_AT`].
pub const TAIL: [Block; 2] = [block([0.0; 3], [0.05, 1.7, 0.14], STEEL), block([0.0; 3], [0.05, 0.14, 1.7], STEEL)];
pub const TAIL_AT: Vec3 = Vec3::new(0.2, 1.1, -5.1);

/// A spike strip across x, lying on the road.
pub fn strip(length: f32) -> Vec<Block> {
    let teeth = (length / 0.45) as i32;
    let row = |i: i32| (i as f32 + 0.5 - teeth as f32 / 2.0) * 0.45;
    let spikes = (0..teeth).map(|i| block([row(i), 0.08, if i % 2 == 0 { 0.12 } else { -0.12 }], [0.06, 0.12, 0.06], WHITE));
    std::iter::once(block([0.0, 0.015, 0.0], [length, 0.03, 0.5], [34, 34, 38])).chain(spikes).collect()
}

/// What a Bevy `Mesh` needs. Colours are linear, one for each corner.
#[derive(Clone, Debug, Default)]
pub struct Faces {
    pub at: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub colours: Vec<[f32; 4]>,
    pub triangles: Vec<u32>,
}

/// The faces of a list of boxes, each face with its own corners.
pub fn mesh(blocks: &[Block]) -> Faces {
    let Faces { mut at, mut normals, mut colours, mut triangles } = Faces::default();
    for b in blocks {
        let colour = b.colour.map(|c| (c as f32 / 255.0).powf(2.2));
        for axis in 0..3 {
            for sign in [-1.0f32, 1.0] {
                let mut n = [0.0; 3];
                n[axis] = sign;
                let first = at.len() as u32;
                for (u, v) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                    let mut p = [0.0; 3];
                    p[axis] = sign;
                    p[(axis + 1) % 3] = u;
                    p[(axis + 2) % 3] = v;
                    at.push((b.at + Vec3::from(p) * b.size * 0.5).to_array());
                    normals.push(n);
                    colours.push([colour[0], colour[1], colour[2], 1.0]);
                }
                let order = if sign > 0.0 { [0, 1, 2, 0, 2, 3] } else { [0, 2, 1, 0, 3, 2] };
                triangles.extend(order.map(|i| first + i));
            }
        }
    }
    Faces { at, normals, colours, triangles }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn faces_look_outwards() {
        let Faces { at, normals, colours, triangles } = mesh(&HELICOPTER);
        assert_eq!((at.len(), colours.len(), triangles.len()), (13 * 24, 13 * 24, 13 * 36));
        for t in triangles.chunks_exact(3) {
            let [a, b, c] = [0, 1, 2].map(|i| Vec3::from(at[t[i] as usize]));
            assert!((b - a).cross(c - a).dot(Vec3::from(normals[t[0] as usize])) > 0.0);
        }
        assert!(strip(6.0).iter().all(|b| b.at.x.abs() <= 3.0));
    }
}
