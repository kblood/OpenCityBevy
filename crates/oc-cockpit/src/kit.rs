//! Triangles and the few shapes everything here is made of.

use glam::{Quat, Vec3};
use std::f32::consts::TAU;

/// Against the clock as seen from its front.
#[derive(Clone, Copy, Debug)]
pub struct Triangle {
    pub at: [Vec3; 3],
    pub colour: u32,
    /// Shines by itself.
    pub lit: bool,
}

/// A colour made darker or lighter.
pub fn shade(hex: u32, by: f32) -> u32 {
    let part = |at: u32| (((hex >> at & 255) as f32 * by).clamp(0.0, 255.0) as u32) << at;
    part(16) | part(8) | part(0)
}

/// A place on a dial or a wheel, this far with the clock from its top.
pub(crate) fn round(turn: f32, r: f32) -> Vec3 {
    let (s, c) = turn.sin_cos();
    Vec3::new(-s * r, c * r, 0.0)
}

#[derive(Clone, Debug, Default)]
pub struct Parts(pub Vec<Triangle>);

impl Parts {
    /// A flat shape in just this colour.
    pub fn flat(&mut self, shape: &[Vec3], colour: u32, lit: bool) {
        self.0.extend((2..shape.len()).map(|i| Triangle { at: [shape[0], shape[i - 1], shape[i]], colour, lit }));
    }

    /// The same with the shade it has in a car: the light in there comes from everywhere, and alone would leave no edges.
    pub fn face(&mut self, shape: &[Vec3], colour: u32) {
        let n = (shape[1] - shape[0]).cross(shape[2] - shape[0]).normalize_or(Vec3::Y);
        self.flat(shape, shade(colour, 0.80 + 0.20 * n.y.max(-n.z).max(0.0) - 0.14 * n.y.min(0.0).abs()), false);
    }

    /// From corner to corner, without its far side.
    pub fn block(&mut self, a: Vec3, b: Vec3, colour: u32) {
        self.wedge(a, b, 0.0, colour);
    }

    /// A block whose near side is smaller by `bevel` all round, and that far nearer.
    pub fn wedge(&mut self, a: Vec3, b: Vec3, bevel: f32, colour: u32) {
        let (a, b) = (a.min(b), a.max(b));
        let ring = |by: f32, z: f32| {
            [
                Vec3::new(b.x - by, a.y + by, z),
                Vec3::new(a.x + by, a.y + by, z),
                Vec3::new(a.x + by, b.y - by, z),
                Vec3::new(b.x - by, b.y - by, z),
            ]
        };
        let (near, edge, far) = (ring(bevel, a.z), ring(0.0, a.z + bevel), ring(0.0, b.z));
        self.face(&near, colour);
        for i in 0..4 {
            let j = (i + 1) % 4;
            if bevel > 0.0 {
                self.face(&[edge[i], edge[j], near[j], near[i]], colour);
            }
            self.face(&[far[i], far[j], edge[j], edge[i]], colour);
        }
    }

    /// A rod with this many sides, open at its ends.
    pub fn rod(&mut self, from: Vec3, to: Vec3, r: f32, sides: usize, colour: u32) {
        let turn = Quat::from_rotation_arc(Vec3::Y, (to - from).normalize_or(Vec3::Y));
        let at = |i: usize| {
            let (s, c) = (i as f32 / sides as f32 * TAU).sin_cos();
            turn * Vec3::new(s * r, 0.0, c * r)
        };
        for i in 0..sides {
            let (a, b) = (at(i), at(i + 1));
            self.face(&[from + a, from + b, to + b, to + a], colour);
        }
    }

    /// The same with a lid on both ends.
    pub fn stub(&mut self, from: Vec3, to: Vec3, r: f32, sides: usize, colour: u32) {
        self.rod(from, to, r, sides, colour);
        let turn = Quat::from_rotation_arc(Vec3::Y, (to - from).normalize_or(Vec3::Y));
        let lid = |at: Vec3, way: f32| -> Vec<Vec3> {
            let ring = (0..sides).map(|i| (way * i as f32 / sides as f32 * TAU).sin_cos());
            ring.map(|(s, c)| at + turn * Vec3::new(s * r, 0.0, c * r)).collect()
        };
        self.face(&lid(to, 1.0), colour);
        self.face(&lid(from, -1.0), colour);
    }

    /// A disc that looks at the driver.
    pub fn disc(&mut self, middle: Vec3, r: f32, sides: usize, colour: u32, lit: bool) {
        let shape: Vec<Vec3> = (0..sides).map(|i| middle + round(-(i as f32 + 0.5) / sides as f32 * TAU, r)).collect();
        self.flat(&shape, colour, lit);
    }

    /// A part of a flat ring, from one turn to another with the clock.
    pub fn arc(&mut self, middle: Vec3, (inner, outer): (f32, f32), (from, to): (f32, f32), steps: usize, colour: u32, lit: bool) {
        for i in 0..steps {
            let [a, b] = [i, i + 1].map(|i| from + (to - from) * i as f32 / steps as f32);
            self.flat(&[(a, inner), (b, inner), (b, outer), (a, outer)].map(|(turn, r)| middle + round(turn, r)), colour, lit);
        }
    }

    /// A flat rectangle that looks at the driver.
    pub fn plate(&mut self, middle: Vec3, wide: f32, high: f32, colour: u32, lit: bool) {
        let at = |x: f32, y: f32| middle + Vec3::new(x * wide / 2.0, y * high / 2.0, 0.0);
        self.flat(&[at(1.0, -1.0), at(-1.0, -1.0), at(-1.0, 1.0), at(1.0, 1.0)], colour, lit);
    }

    /// All of another one, moved.
    pub fn add(&mut self, other: &Parts, turn: Quat, by: Vec3) {
        self.0.extend(other.0.iter().map(|t| Triangle { at: t.at.map(|p| turn * p + by), ..*t }));
    }
}
