//! The skeleton: sixteen joints, their sizes in one person, and limbs of two bones that reach for a point.
//!
//! A person's own frame: x to the left, y up, z forward, the origin on the ground between the feet. In the rest pose every bone is
//! upright (no turn at all) and arms and legs hang straight down, so a bone's turn is also its skin's turn.

use glam::{Affine3A, Mat3, Quat, Vec3};
use std::f32::consts::{PI, TAU};

pub const HIPS: usize = 0;
pub const SPINE: usize = 1;
pub const CHEST: usize = 2;
pub const HEAD: usize = 3;
/// Upper arm, forearm and hand follow each other; left, then right.
pub const ARM: [usize; 2] = [4, 7];
/// Thigh, shin and foot follow each other; left, then right.
pub const LEG: [usize; 2] = [10, 13];
pub const BONES: usize = 16;
pub const PARENT: [usize; BONES] = [0, 0, 1, 2, 2, 4, 5, 2, 7, 8, 0, 10, 11, 0, 13, 14];
/// Left is +x.
pub const SIDE: [f32; 2] = [1.0, -1.0];

/// How high the hip joints stand in the body the poses are written for.
pub const HIP_HEIGHT: f32 = 0.93;
const ANKLE: f32 = 0.082;

/// The measures of one body.
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    /// 1 for a body of 1.78 m. Poses and shapes grow with it.
    pub size: f32,
    /// Each joint's place in its parent.
    pub joint: [Vec3; BONES],
    /// Each joint's place in the rest pose.
    pub rest: [Vec3; BONES],
    pub upper: f32,
    pub fore: f32,
    pub thigh: f32,
    pub shin: f32,
    pub ankle: f32,
    /// From under the ankle back to the heel, and forward to the ball of the foot.
    pub heel: f32,
    pub ball: f32,
    /// From the wrist to the middle of the palm.
    pub palm: f32,
}

impl Frame {
    /// `shoulders` and `hips` are half widths between the joints for a body of size 1.
    pub fn new(size: f32, shoulders: f32, hips: f32) -> Frame {
        let v = |x: f32, y: f32, z: f32| Vec3::new(x, y, z) * size;
        let (thigh, shin, upper, fore) = (0.430, 0.418, 0.285, 0.255);
        let mut joint = [Vec3::ZERO; BONES];
        joint[HIPS] = v(0.0, HIP_HEIGHT, 0.0);
        joint[SPINE] = v(0.0, 0.10, 0.0);
        joint[CHEST] = v(0.0, 0.15, 0.0);
        joint[HEAD] = v(0.0, 0.315, 0.0);
        for (i, side) in SIDE.into_iter().enumerate() {
            joint[ARM[i]] = v(side * shoulders, 0.245, -0.005);
            joint[ARM[i] + 1] = v(0.0, -upper, 0.0);
            joint[ARM[i] + 2] = v(0.0, -fore, 0.0);
            joint[LEG[i]] = v(side * hips, 0.0, 0.0);
            joint[LEG[i] + 1] = v(0.0, -thigh, 0.0);
            joint[LEG[i] + 2] = v(0.0, -shin, 0.0);
        }
        let mut rest = joint;
        for i in 1..BONES {
            rest[i] = rest[PARENT[i]] + joint[i];
        }
        Frame {
            size,
            joint,
            rest,
            upper: upper * size,
            fore: fore * size,
            thigh: thigh * size,
            shin: shin * size,
            ankle: ANKLE * size,
            heel: 0.065 * size,
            ball: 0.125 * size,
            palm: 0.075 * size,
        }
    }
}

/// Where the hips are and how every bone is turned in its parent. `turn[HIPS]` and `hips` are in the frame of the person.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub hips: Vec3,
    pub turn: [Quat; BONES],
}

impl Pose {
    pub fn rest(frame: &Frame) -> Pose {
        Pose { hips: frame.joint[HIPS], turn: [Quat::IDENTITY; BONES] }
    }

    /// From turns in the person's frame.
    pub fn from_whole(hips: Vec3, whole: &[Quat; BONES]) -> Pose {
        let mut turn = *whole;
        for i in 1..BONES {
            turn[i] = (whole[PARENT[i]].inverse() * whole[i]).normalize();
        }
        Pose { hips, turn }
    }

    /// Every bone's place and turn, in the frame `root` puts the person in.
    pub fn place(&self, frame: &Frame, root: &Affine3A) -> [Affine3A; BONES] {
        let mut out = [Affine3A::IDENTITY; BONES];
        out[HIPS] = *root * Affine3A::from_rotation_translation(self.turn[HIPS], self.hips);
        for i in 1..BONES {
            out[i] = out[PARENT[i]] * Affine3A::from_rotation_translation(self.turn[i], frame.joint[i]);
        }
        out
    }

    pub fn mix(&self, to: &Pose, share: f32) -> Pose {
        let mut turn = self.turn;
        for (a, b) in turn.iter_mut().zip(&to.turn) {
            *a = a.lerp(*b, share);
        }
        Pose { hips: self.hips.lerp(to.hips, share), turn }
    }

    /// The same body seen from another frame.
    pub fn moved(&self, from: &Affine3A, to: &Affine3A) -> Pose {
        let change = to.inverse() * *from;
        let mut pose = *self;
        pose.hips = change.transform_point3(self.hips);
        pose.turn[HIPS] = (Quat::from_mat3a(&change.matrix3) * self.turn[HIPS]).normalize();
        pose
    }
}

/// Forward, to the left, and leaning to the left, in radians.
pub fn turned(pitch: f32, yaw: f32, roll: f32) -> Quat {
    Quat::from_rotation_y(yaw) * Quat::from_rotation_x(pitch) * Quat::from_rotation_z(-roll)
}

/// The turn that takes y to `up` and z as near to `ahead` as it can.
pub fn facing(up: Vec3, ahead: Vec3) -> Quat {
    let y = up.normalize_or(Vec3::Y);
    let x = y.cross(ahead).try_normalize().unwrap_or_else(|| y.any_orthonormal_vector());
    Quat::from_mat3(&Mat3::from_cols(x, y, x.cross(y)))
}

/// An angle between -pi and pi.
pub fn wrap(angle: f32) -> f32 {
    (angle + PI).rem_euclid(TAU) - PI
}

pub fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The share of the way a value goes in `dt` at `rate` a second.
pub fn ease(rate: f32, dt: f32) -> f32 {
    1.0 - (-rate * dt).exp()
}

/// Two bones that reach for a point.
#[derive(Clone, Copy, Debug)]
pub struct Reach {
    pub upper: Quat,
    pub lower: Quat,
    pub middle: Vec3,
    /// Where the end came: the goal, or as near to it as the bones go.
    pub end: Vec3,
}

/// An elbow or a knee folds until about 30 degrees are left between the bones.
const FOLDED: f32 = 0.866;

/// `pole` is the way the middle joint points. A knee folds back (`bends` -1), an elbow folds forward (`bends` 1).
pub fn reach(from: Vec3, to: Vec3, a: f32, b: f32, pole: Vec3, bends: f32) -> Reach {
    let way = to - from;
    let dir = way.normalize_or(Vec3::NEG_Y);
    let near = (a * a + b * b - 2.0 * a * b * FOLDED).max(0.0).sqrt();
    let l = way.length().clamp(near, (a + b) * 0.9995);
    let side = (pole - dir * pole.dot(dir)).try_normalize().unwrap_or_else(|| dir.any_orthonormal_vector());
    let along = (a * a - b * b + l * l) / (2.0 * l);
    let out = (a * a - along * along).max(0.0).sqrt();
    let middle = from + dir * along + side * out;
    let end = from + dir * l;
    let x = dir.cross(side) * bends;
    let turn = |bone: Vec3| {
        let y = -bone.normalize_or(dir);
        Quat::from_mat3(&Mat3::from_cols(x, y, x.cross(y)))
    };
    Reach { upper: turn(middle - from), lower: turn(end - middle), middle, end }
}

/// How far `turn` goes round the y axis.
pub fn twist(turn: Quat) -> f32 {
    wrap(2.0 * turn.y.atan2(turn.w))
}
