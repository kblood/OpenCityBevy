//! The shape of a horse, built of tapered bars on joints. One table for all builds: each stretches it its own way.

use crate::breed::*;
use glam::{Vec2, Vec3, Vec3A};

/// 0 trunk, 1 neck, 2 head, 3 tail, 4 to 7 upper legs (left before right, front before hind), 8 to 11 lower legs, 12 to 15 hooves,
/// 16 end of the tail.
pub const JOINTS: usize = 17;

/// The joint, one end with its half width and half height, the other end likewise, and the inks above, at the sides and below.
/// Places are those of a riding horse that stands and looks along +z, its left at +x.
struct Bar(u8, [f32; 3], [f32; 2], [f32; 3], [f32; 2], [u8; 3]);

const Q: u8 = QUARTER;
const B: u8 = BARREL;
const S: u8 = SHOULDER;
const U: u8 = BELLY;
const H: u8 = HEAD;
const M: u8 = MANE;
const L: u8 = SHANK;
const F: u8 = HOOF;
const N: u8 = MUZZLE;
const E: u8 = EYE;
const T: u8 = LEATHER;
const C: u8 = CLOTH;
const W: u8 = BLAZE;
const K: u8 = SOCK;

/// Parent and place of each joint.
const BONES: [(u8, [f32; 3]); JOINTS] = [
    (0, [0.0, 0.0, 0.0]),
    (0, [0.0, 1.36, 0.56]),
    (1, [0.0, 1.98, 0.98]),
    (0, [0.0, 1.48, -0.84]),
    (0, [0.16, 1.08, 0.5]),
    (0, [-0.16, 1.08, 0.5]),
    (0, [0.17, 1.14, -0.6]),
    (0, [-0.17, 1.14, -0.6]),
    (4, [0.15, 0.56, 0.5]),
    (5, [-0.15, 0.56, 0.5]),
    (6, [0.17, 0.6, -0.76]),
    (7, [-0.17, 0.6, -0.76]),
    (8, [0.15, 0.15, 0.49]),
    (9, [-0.15, 0.15, 0.49]),
    (10, [0.17, 0.15, -0.71]),
    (11, [-0.17, 0.15, -0.71]),
    (3, [0.0, 1.16, -1.0]),
];

const NEAR: &[Bar] = &[
    // Croup, barrel, shoulder and chest.
    Bar(0, [0.0, 1.3, -0.86], [0.13, 0.16], [0.0, 1.31, -0.52], [0.27, 0.27], [Q, Q, Q]),
    Bar(0, [0.0, 1.31, -0.52], [0.27, 0.27], [0.0, 1.25, -0.06], [0.27, 0.26], [Q, B, U]),
    Bar(0, [0.0, 1.25, -0.06], [0.27, 0.26], [0.0, 1.25, 0.4], [0.24, 0.3], [B, B, U]),
    Bar(0, [0.0, 1.25, 0.4], [0.24, 0.3], [0.0, 1.24, 0.72], [0.14, 0.2], [S, S, S]),
    // Neck: deep below, narrow above. The mane hangs over its ridge.
    Bar(1, [0.0, 1.34, 0.5], [0.13, 0.22], [0.0, 1.72, 0.8], [0.09, 0.17], [S, S, S]),
    Bar(1, [0.0, 1.72, 0.8], [0.09, 0.17], [0.0, 2.0, 0.97], [0.07, 0.12], [S, S, S]),
    Bar(1, [0.0, 1.53, 0.42], [0.028, 0.07], [0.0, 1.81, 0.68], [0.032, 0.085], [M, M, M]),
    Bar(1, [0.0, 1.81, 0.68], [0.032, 0.085], [0.0, 2.05, 0.87], [0.03, 0.08], [M, M, M]),
    // Head: broad jaw, long nose, muzzle; forelock, blaze, eyes and ears.
    Bar(2, [0.0, 2.02, 0.92], [0.092, 0.115], [0.0, 1.9, 1.16], [0.08, 0.115], [H, H, H]),
    Bar(2, [0.0, 1.9, 1.16], [0.074, 0.1], [0.0, 1.76, 1.4], [0.052, 0.066], [H, H, H]),
    Bar(2, [0.0, 1.76, 1.4], [0.058, 0.066], [0.0, 1.7, 1.49], [0.05, 0.05], [N, N, N]),
    Bar(2, [0.0, 2.01, 1.13], [0.024, 0.012], [0.0, 1.845, 1.38], [0.02, 0.012], [W, W, W]),
    Bar(2, [0.0, 2.14, 0.94], [0.035, 0.03], [0.0, 2.035, 1.1], [0.03, 0.018], [M, M, M]),
    Bar(2, [0.083, 1.985, 1.05], [0.014, 0.018], [0.078, 1.965, 1.09], [0.014, 0.018], [E, E, E]),
    Bar(2, [0.052, 2.11, 0.93], [0.026, 0.02], [0.066, 2.26, 0.945], [0.008, 0.008], [H, H, H]),
    // Tail.
    Bar(3, [0.0, 1.47, -0.82], [0.035, 0.04], [0.0, 1.17, -1.0], [0.06, 0.06], [M, M, M]),
    Bar(16, [0.0, 1.17, -1.0], [0.06, 0.06], [0.0, 0.62, -1.04], [0.035, 0.04], [M, M, M]),
    // Front legs: forearm, knee and cannon, hoof.
    Bar(4, [0.16, 1.16, 0.5], [0.075, 0.12], [0.15, 0.56, 0.5], [0.044, 0.05], [S, S, S]),
    Bar(8, [0.15, 0.59, 0.5], [0.046, 0.052], [0.15, 0.15, 0.49], [0.034, 0.038], [L, L, L]),
    Bar(12, [0.15, 0.16, 0.49], [0.038, 0.042], [0.15, 0.07, 0.53], [0.042, 0.046], [K, K, K]),
    Bar(12, [0.15, 0.075, 0.53], [0.045, 0.05], [0.15, 0.0, 0.55], [0.056, 0.066], [F, F, F]),
    // Hind legs: thigh, gaskin down to the hock, cannon, hoof.
    Bar(6, [0.165, 1.3, -0.58], [0.1, 0.22], [0.17, 0.92, -0.62], [0.078, 0.13], [Q, Q, Q]),
    Bar(6, [0.17, 0.92, -0.62], [0.078, 0.13], [0.17, 0.6, -0.76], [0.044, 0.056], [Q, Q, Q]),
    Bar(10, [0.17, 0.64, -0.77], [0.045, 0.056], [0.17, 0.15, -0.71], [0.036, 0.04], [L, L, L]),
    Bar(14, [0.17, 0.16, -0.71], [0.04, 0.044], [0.17, 0.07, -0.67], [0.043, 0.047], [K, K, K]),
    Bar(14, [0.17, 0.075, -0.67], [0.046, 0.052], [0.17, 0.0, -0.65], [0.056, 0.066], [F, F, F]),
];

const FAR: &[Bar] = &[
    Bar(0, [0.0, 1.3, -0.86], [0.16, 0.18], [0.0, 1.26, -0.06], [0.27, 0.27], [Q, B, U]),
    Bar(0, [0.0, 1.26, -0.06], [0.27, 0.27], [0.0, 1.25, 0.7], [0.17, 0.23], [S, S, U]),
    Bar(1, [0.0, 1.36, 0.52], [0.12, 0.22], [0.0, 2.02, 0.95], [0.075, 0.13], [M, S, S]),
    Bar(2, [0.0, 2.04, 0.92], [0.085, 0.12], [0.0, 1.72, 1.46], [0.052, 0.06], [H, H, H]),
    Bar(3, [0.0, 1.46, -0.84], [0.05, 0.05], [0.0, 0.68, -1.03], [0.05, 0.05], [M, M, M]),
    Bar(4, [0.16, 1.14, 0.5], [0.07, 0.11], [0.15, 0.56, 0.5], [0.045, 0.05], [S, S, S]),
    Bar(8, [0.15, 0.58, 0.5], [0.045, 0.05], [0.15, 0.0, 0.52], [0.042, 0.048], [L, L, L]),
    Bar(6, [0.165, 1.26, -0.58], [0.095, 0.2], [0.17, 0.6, -0.74], [0.048, 0.06], [Q, Q, Q]),
    Bar(10, [0.17, 0.62, -0.76], [0.047, 0.055], [0.17, 0.0, -0.68], [0.044, 0.05], [L, L, L]),
];

/// The long hair over the hooves of the heavy ones.
const FEATHER: &[Bar] = &[
    Bar(12, [0.15, 0.25, 0.48], [0.036, 0.04], [0.15, 0.05, 0.5], [0.068, 0.084], [K, K, K]),
    Bar(14, [0.17, 0.25, -0.73], [0.038, 0.042], [0.17, 0.05, -0.7], [0.07, 0.086], [K, K, K]),
];

/// Saddle, cloth, girth, stirrups and bridle.
const TACK: &[Bar] = &[
    Bar(0, [0.0, 1.38, -0.34], [0.284, 0.195], [0.0, 1.37, 0.24], [0.262, 0.195], [C, C, C]),
    Bar(0, [0.0, 1.57, -0.28], [0.15, 0.05], [0.0, 1.555, 0.12], [0.11, 0.035], [T, T, T]),
    Bar(0, [0.0, 1.62, -0.31], [0.13, 0.04], [0.0, 1.6, -0.24], [0.13, 0.03], [T, T, T]),
    Bar(0, [0.0, 1.6, 0.1], [0.05, 0.06], [0.0, 1.62, 0.16], [0.04, 0.04], [T, T, T]),
    Bar(0, [0.285, 1.4, 0.02], [0.012, 0.16], [0.27, 1.38, 0.18], [0.012, 0.13], [T, T, T]),
    Bar(0, [0.0, 1.17, 0.14], [0.272, 0.205], [0.0, 1.17, 0.22], [0.266, 0.215], [T, T, T]),
    Bar(0, [0.3, 1.34, 0.08], [0.01, 0.02], [0.32, 0.98, 0.09], [0.008, 0.016], [T, T, T]),
    Bar(0, [0.32, 0.965, 0.03], [0.05, 0.01], [0.32, 0.965, 0.15], [0.05, 0.01], [N, N, N]),
    Bar(2, [0.0, 1.835, 1.25], [0.073, 0.092], [0.0, 1.815, 1.285], [0.07, 0.087], [T, T, T]),
    Bar(2, [0.0, 2.05, 0.97], [0.097, 0.095], [0.0, 2.03, 1.005], [0.096, 0.098], [T, T, T]),
];

/// Where the rider's things are on a riding horse, seen from the trunk: the seat, a stirrup; and from the head: the bit.
pub const SEAT: Vec3 = Vec3::new(0.0, 1.62, -0.1);
pub const STIRRUP: Vec3 = Vec3::new(0.34, 0.99, 0.1);
pub const BIT: Vec3 = Vec3::new(0.07, 1.78, 1.36);
/// Where the head turns on the neck.
pub const POLL: Vec3 = Vec3::new(0.0, 1.98, 0.98);

/// How a build stretches the table.
#[derive(Clone, Copy, Debug)]
pub struct Stretch {
    /// Up to the belly, and above it.
    pub leg: f32,
    pub deep: f32,
    pub wide: f32,
    pub long: f32,
    /// Neck and head beyond the chest.
    pub reach: f32,
    /// How thick the legs are.
    pub bone: f32,
}

/// The height of the elbow in the table.
const ELBOW: f32 = 1.0;
const CHEST: f32 = 0.5;
const CREST: f32 = 1.5;

impl Build {
    pub const fn stretch(self) -> Stretch {
        match self {
            Build::Riding => Stretch { leg: 1.0, deep: 1.0, wide: 1.0, long: 1.0, reach: 1.0, bone: 1.0 },
            Build::Heavy => Stretch { leg: 1.0, deep: 1.34, wide: 1.34, long: 1.1, reach: 1.08, bone: 1.5 },
            Build::Pony => Stretch { leg: 0.7, deep: 0.92, wide: 0.92, long: 0.79, reach: 0.8, bone: 0.95 },
        }
    }
}

impl Stretch {
    pub fn place(&self, p: Vec3) -> Vec3 {
        let mut y = if p.y < ELBOW { p.y * self.leg } else { ELBOW * self.leg + (p.y - ELBOW) * self.deep };
        let mut z = p.z * self.long;
        if p.z > CHEST {
            // What is before the chest grows by its own measure, or a heavy horse would have a crane for a neck.
            z = CHEST * self.long + (p.z - CHEST) * self.reach;
            if p.y > CREST {
                y = ELBOW * self.leg + (CREST - ELBOW) * self.deep + (p.y - CREST) * self.reach;
            }
        }
        Vec3::new(p.x * self.wide, y, z)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Vert {
    pub at: Vec3A,
    pub normal: Vec3A,
    pub colour: [u8; 4],
}

/// What hangs stiffly on one joint. Its places are seen from the joint. Every four points are a face.
#[derive(Clone, Debug, Default)]
pub struct Part {
    pub joint: usize,
    pub verts: Vec<Vert>,
}

fn rgb(hex: u32) -> [u8; 4] {
    [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8, 0]
}

impl Part {
    /// A face in the order that looks outward; one without a size is left out.
    fn face(&mut self, corners: [Vec3; 4], colour: u32) {
        let [a, b, c, d] = corners;
        let normal = (c - a).cross(d - b);
        if normal.length_squared() > 1e-14 {
            let normal = Vec3A::from(normal.normalize());
            self.verts.extend(corners.map(|p| Vert { at: p.into(), normal, colour: rgb(colour) }));
        }
    }

    /// A tapered bar from one end to the other. Its ends are cut straight across the axis it mostly runs along, so that the next
    /// bar fits on without a gap; what is above is its upper side.
    pub fn bar(&mut self, a: Vec3, half_a: Vec2, b: Vec3, half_b: Vec2, [over, side, under]: [u32; 3]) {
        let way = b - a;
        let size = way.abs();
        let (axis, wide) = if size.y > size.x.max(size.z) * 1.35 {
            (Vec3::Y * way.y.signum(), Vec3::X)
        } else if size.x > size.z {
            (Vec3::X * way.x.signum(), Vec3::NEG_Z * way.x.signum())
        } else {
            (Vec3::Z * way.z.signum(), Vec3::X * way.z.signum())
        };
        let high = axis.cross(wide);
        let low = |x: f32, y: f32| a + wide * half_a.x * x + high * half_a.y * y;
        let far = |x: f32, y: f32| b + wide * half_b.x * x + high * half_b.y * y;
        self.face([low(1.0, -1.0), low(1.0, 1.0), far(1.0, 1.0), far(1.0, -1.0)], side);
        self.face([low(-1.0, -1.0), far(-1.0, -1.0), far(-1.0, 1.0), low(-1.0, 1.0)], side);
        self.face([low(-1.0, 1.0), far(-1.0, 1.0), far(1.0, 1.0), low(1.0, 1.0)], over);
        self.face([low(-1.0, -1.0), low(1.0, -1.0), far(1.0, -1.0), far(-1.0, -1.0)], under);
        self.face([far(-1.0, -1.0), far(1.0, -1.0), far(1.0, 1.0), far(-1.0, 1.0)], side);
        self.face([low(-1.0, -1.0), low(-1.0, 1.0), low(1.0, 1.0), low(1.0, -1.0)], side);
    }
}

#[derive(Clone, Debug)]
pub struct Model {
    /// Parent and place of each joint in the resting horse.
    pub bones: [(usize, Vec3A); JOINTS],
    pub near: Vec<Part>,
    pub far: Vec<Part>,
    /// Drawn with the near shape of a horse that is saddled.
    pub tack: Vec<Part>,
}

impl Model {
    pub fn new(build: Build, coat: Coat, cloth: u32) -> Model {
        let (to, inks) = (build.stretch(), coat.inks(cloth));
        let bones = BONES.map(|(p, at)| (usize::from(p), Vec3A::from(to.place(at.into()))));
        let make = |lists: &[&[Bar]]| {
            let mut parts: Vec<Part> = Vec::new();
            for Bar(joint, a, half_a, b, half_b, paint) in lists.iter().flat_map(|l| l.iter()) {
                let sides: &[f32] = if a[0] + b[0] > 0.01 { &[1.0, -1.0] } else { &[1.0] };
                // Legs grow in thickness, trunk and neck with the body.
                let leg = matches!(joint, 4..=15);
                let head = *joint == 2;
                // Where a leg goes into the trunk it is as wide and as long as the trunk there, or it would stick out of it.
                let hip = |p: &[f32; 3]| matches!(joint, 4..=7) && p[1] > 1.1;
                let thick = |p: &[f32; 3], h: &[f32; 2]| match (leg, head) {
                    (true, _) if hip(p) => Vec2::new(h[0] * to.wide, h[1] * to.long),
                    (true, _) => Vec2::from(*h) * to.bone,
                    (_, true) => Vec2::from(*h) * to.reach,
                    _ => Vec2::new(h[0] * to.wide, h[1] * to.deep),
                };
                for side in sides {
                    let joint = usize::from(if *side < 0.0 && leg { joint ^ 1 } else { *joint });
                    let found = parts.iter().position(|p| p.joint == joint).unwrap_or_else(|| {
                        parts.push(Part { joint, verts: Vec::new() });
                        parts.len() - 1
                    });
                    let place = |p: &[f32; 3]| {
                        let mut q = to.place(Vec3::from(*p));
                        if head {
                            // The head keeps its own shape, whatever the body does.
                            let own = Vec3::from(BONES[2].1);
                            q = to.place(own) + (Vec3::from(*p) - own) * to.reach;
                        }
                        Vec3::new(q.x * side, q.y, q.z) - Vec3::from(bones[joint].1)
                    };
                    let colours = paint.map(|i| inks[usize::from(i)]);
                    parts[found].bar(place(a), thick(a, half_a), place(b), thick(b, half_b), colours);
                }
            }
            parts
        };
        let hair: &[Bar] = if build == Build::Heavy { FEATHER } else { &[] };
        Model { near: make(&[NEAR, hair]), far: make(&[FAR]), tack: make(&[TACK]), bones }
    }

    pub fn count(parts: &[Part]) -> usize {
        parts.iter().map(|p| p.verts.len()).sum()
    }
}
