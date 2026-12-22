//! Where every joint of a horse is, and where on it somebody sits. A pure function of the horse and of what it does with its head.

use crate::{
    ahead,
    breed::{Build, Kind},
    left, lift,
    model::{BIT, JOINTS, Model, POLL, SEAT, STIRRUP},
    ride::{Doing, Horse, REARS},
};
use glam::{Affine3A, EulerRot, Quat, Vec3};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

pub type Joints = [Affine3A; JOINTS];

/// What a horse does with its head. Whoever minds it lets these grow and fade.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Head {
    /// Looks to the left, radians.
    pub turn: f32,
    /// 1 has the nose in the grass.
    pub grazes: f32,
    /// 1 sleeps on its feet, with one hind leg at rest.
    pub sleeps: f32,
    /// 1 has the head thrown up: it neighs, or listens.
    pub calls: f32,
}

/// Nose down, or a leg backward.
fn nod(a: f32) -> Quat {
    Quat::from_rotation_x(a)
}
fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Which gait a speed belongs to, without steps: 1 is a walk, 4 a gallop.
fn level(kind: &Kind, speed: f32) -> f32 {
    let v = speed.abs();
    let i = (1..4).find(|i| v < kind.pace[*i]).unwrap_or(4);
    (i as f32 - 1.0 + (v - kind.pace[i - 1]) / (kind.pace[i] - kind.pace[i - 1])).min(4.0)
}
fn blend(row: [f32; 5], level: f32) -> f32 {
    let i = (level as usize).min(3);
    row[i] + (row[i + 1] - row[i]) * (level - i as f32)
}

/// Upper leg, lower leg and hoof at a moment of its own stride, which begins when the hoof comes down.
fn leg(at: f32, stands: f32, wide: f32, fold: f32) -> [f32; 3] {
    if at < stands {
        let s = at / stands;
        return [wide * (2.0 * s - 1.0), 0.0, 0.12 * (s - 0.5).max(0.0)];
    }
    let s = (at - stands) / (1.0 - stands);
    let up = (PI * s).sin();
    [wide * (1.0 - 2.0 * smooth(s)), fold * up, fold * 0.55 * up]
}

/// The joints in the world. `time` runs on in seconds, for what moves without going anywhere.
pub fn joints(h: &Horse, head: &Head, model: &Model, time: f32) -> Joints {
    let kind = h.kind();
    let to = h.build.stretch();
    let l = level(kind, h.speed);
    let v = h.speed.abs();
    let mut turns = [Quat::IDENTITY; JOINTS];

    // The legs follow the way gone: a foot that stands stays where it is.
    let stands = blend([0.7, 0.62, 0.46, 0.38, 0.3], l);
    let fold = blend([0.3, 0.75, 1.15, 1.3, 1.55], l);
    let length = 1.05 * to.leg + 0.1;
    let wide = (kind.stride(v) * stands / (2.0 * length)).min(0.66).asin() * (v / 0.5).min(1.0);
    let back = h.speed < 0.0;
    let mut legs = [[0.0f32; 3]; 4];
    for (i, now) in legs.iter_mut().enumerate() {
        let own = (h.phase - h.order[i]).rem_euclid(1.0);
        *now = if v > 0.05 { leg(own, stands, wide, fold * (v / 0.5).min(1.0)) } else { [0.0; 3] };
        if back {
            now[0] *= 0.6;
        }
    }

    // The trunk swings twice a stride in a trot, and rocks once in the fast gaits.
    let twice = blend([0.0, 0.014, 0.05, 0.0, 0.0], l) * (2.0 * TAU * (h.phase - 0.37)).cos();
    let once = blend([0.0, 0.0, 0.0, 0.075, 0.06], l) * (TAU * (h.phase - 0.92)).cos();
    let rock = blend([0.0, 0.0, 0.0, 0.085, 0.09], l) * (TAU * (h.phase - 0.18)).cos();
    let mut bob = (twice + once) * to.leg;
    let mut tip = rock;
    let mut neck = blend([0.0, 0.05, -0.04, 0.12, 0.36], l) + rock * 0.9 + if l > 0.5 && l < 1.8 { twice * 4.0 } else { 0.0 };
    let mut nose = -0.4 * neck.max(0.0);

    if h.aloft {
        // Forelegs drawn up and then stretched out; the hind legs come after.
        let w = smooth(h.up / (2.0 * kind.spring) + 0.5);
        let mix = |a: [f32; 3], b: [f32; 3]| [0, 1, 2].map(|i| b[i] + (a[i] - b[i]) * w);
        let (front, hind) = (mix([-1.0, 1.75, 0.6], [-0.45, 0.25, 0.1]), mix([0.65, 0.25, 0.4], [-0.05, 1.25, 0.6]));
        legs = [front, [front[0] + 0.12, front[1] * 0.92, front[2]], hind, [hind[0] + 0.08, hind[1], hind[2]]];
        (bob, tip) = (0.0, 0.0);
        neck = 0.25 * (1.0 - w) + 0.1;
        nose = -0.1;
    }

    // Standing: the nose in the grass, or asleep on three legs.
    let still = 1.0 - (v / 0.6).min(1.0);
    let (g, s, c) = (head.grazes * still, head.sleeps * still, head.calls);
    let nibble = 0.05 * (time * 5.0).sin() * g;
    neck += (2.05 + if h.build == Build::Heavy { 0.14 } else { 0.0 }) * g + 0.62 * s - 0.28 * c + nibble;
    nose += -0.8 * g + 0.16 * s - 0.35 * c + nibble;
    tip -= 0.05 * g;
    let rest = |now: &mut [f32; 3], by: [f32; 3], k: f32| (0..3).for_each(|i| now[i] += by[i] * k);
    rest(&mut legs[0], [-0.2, 0.0, 0.0], g);
    rest(&mut legs[1], [0.12, 0.0, 0.0], g);
    rest(&mut legs[2], [-0.16, 0.42, 0.5], s);

    let mut pivot = Vec3::ZERO;
    if let Doing::Rears(t) = h.doing {
        let k = smooth(((REARS - t) / 0.4).min(t / 0.45));
        tip += 0.85 * k;
        // About the hips, which stay over the hind feet; a finger higher, since the thighs come upright.
        pivot = Vec3::from(model.bones[6].1).with_x(0.0);
        bob += 0.02 * to.leg * k;
        // It paws the air; the hind legs stay upright under it.
        let paw = 0.35 * (time * 9.0).sin() * k;
        rest(&mut legs[0], [-0.75 + paw, 1.35 - paw, 0.5], k);
        rest(&mut legs[1], [-0.75 - paw, 1.35 + paw, 0.5], k);
        rest(&mut legs[2], [0.72, 0.1, 0.0], k);
        rest(&mut legs[3], [0.62, 0.2, 0.0], k);
        // The neck goes forward, or it would hit whoever sits behind it.
        neck += 0.5 * k;
        nose += 0.1 * k;
    }
    if h.lies > 0.0 {
        rest(&mut legs[0], [-0.35, 0.5, 0.2], h.lies);
        rest(&mut legs[1], [-0.1, 0.2, 0.1], h.lies);
        rest(&mut legs[2], [0.3, 0.3, 0.1], h.lies);
        rest(&mut legs[3], [0.1, 0.5, 0.2], h.lies);
        neck += 0.45 * h.lies;
    }

    let look = (head.turn + h.spin * 0.3).clamp(-0.9, 0.9);
    turns[1] = Quat::from_euler(EulerRot::YXZ, look * 0.55, neck, 0.0);
    turns[2] = Quat::from_euler(EulerRot::YXZ, look * 0.45, nose, 0.0);
    // The tail hangs, streams behind when it runs, and swats at flies.
    let swat = 0.35 * (time * 1.9).sin() * (time * 0.31).sin().max(0.0) + 0.05 * (TAU * h.phase).sin();
    let stream = blend([0.0, 0.04, 0.2, 0.45, 0.75], l) + if h.aloft { 0.3 } else { 0.0 } - 0.3 * h.lies;
    turns[3] = Quat::from_euler(EulerRot::YXZ, swat, stream, 0.0);
    turns[16] = Quat::from_euler(EulerRot::YXZ, swat, stream * 0.35, 0.0);
    for (i, [upper, lower, hoof]) in legs.into_iter().enumerate() {
        (turns[4 + i], turns[8 + i], turns[12 + i]) = (nod(upper), nod(lower), nod(hoof));
    }

    let side = smooth(h.lies);
    let tipped = |tip: f32| Quat::from_euler(EulerRot::YXZ, h.yaw, -(h.pitch + tip), -h.lean + side * FRAC_PI_2);
    let turn = tipped(tip);
    let shift = Vec3::new(0.95 * side, 0.26 * to.wide * side, 0.0);
    let upright = Quat::from_rotation_y(h.yaw);
    let at = h.at + Vec3::Y * bob + upright * shift + tipped(0.0) * pivot - turn * pivot;
    let root = Affine3A::from_rotation_translation(turn, at);
    let mut all = [root; JOINTS];
    for (i, (parent, place)) in model.bones.iter().enumerate() {
        // Seen from the parent, whose own place the bones' places still count from.
        let (from, base) = if i == 0 { (root, glam::Vec3A::ZERO) } else { (all[*parent], model.bones[*parent].1) };
        all[i] = from * Affine3A::from_rotation_translation(turns[i], Vec3::from(*place - base));
    }
    all
}

/// Where a rider's hips, hands and feet are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Saddle {
    pub hip: Vec3,
    pub turn: Quat,
    pub hands: [Vec3; 2],
    pub feet: [Vec3; 2],
    /// Forward.
    pub lean: f32,
}

pub fn saddle(h: &Horse, joints: &Joints) -> Saddle {
    let (kind, to, trunk) = (h.kind(), h.build.stretch(), joints[0]);
    let l = level(kind, h.speed);
    let seat = to.place(SEAT);
    // Up and down with every second step of a trot; out of the saddle in a gallop and over a fence.
    let post = blend([0.0, 0.0, 0.05, 0.0, 0.0], l) * (1.0 + (2.0 * TAU * (h.phase - 0.4)).cos());
    let rise = post + blend([0.0, 0.0, 0.0, 0.02, 0.09], l) + if h.aloft { 0.1 } else { 0.0 };
    let hip = trunk.transform_point3(seat + Vec3::Y * (0.06 + rise));
    // Whoever sits well stays upright while the horse goes up and down.
    let rears = matches!(h.doing, Doing::Rears(_));
    let nose = trunk.transform_vector3(Vec3::Z).y.clamp(-1.0, 1.0).asin();
    let turn = Quat::from_euler(EulerRot::YXZ, h.yaw, -nose * 0.45, -h.lean * 0.85);
    let foot = to.place(STIRRUP) + Vec3::Y * 0.04;
    // The hands go with the horse's mouth, or at least a little.
    let mouth = joints[2].transform_point3(Vec3::ZERO) - trunk.transform_point3(seat);
    let give = mouth.dot(lift(ahead(h.yaw), 0.0)).clamp(0.5, 1.4) * 0.12;
    let hand = seat + Vec3::new(0.0, 0.27 + rise * 0.6, 0.34 + give);
    let both = |p: Vec3, x: f32| [x, -x].map(|x| trunk.transform_point3(Vec3::new(x, p.y, p.z)));
    let lean = blend([0.02, 0.04, 0.12, 0.2, 0.62], l) + if h.aloft { 0.45 } else { 0.0 } + if rears { 0.5 } else { 0.0 };
    Saddle { hip, turn, hands: both(hand, 0.09), feet: both(foot, foot.x), lean }
}

/// The two ends of the bit, for the reins.
pub fn bit(h: &Horse, joints: &Joints) -> [Vec3; 2] {
    let by = (BIT - POLL) * h.build.stretch().reach;
    [1.0, -1.0].map(|s| joints[2].transform_point3(by * Vec3::new(s, 1.0, 1.0)))
}

/// Beside the horse, where one stands before getting on and after getting off: the left side first, then the right, then behind; and
/// where those are taken by its shoulders, by its croup and before it.
pub fn beside(h: &Horse) -> [Vec3; 8] {
    let (f, l, half) = (ahead(h.yaw), left(ahead(h.yaw)), h.half());
    let (out, end) = (l * (half.x + 0.5), f * half.y);
    let round = [out, -out, -end - f * 0.5, out + end * 0.8, end * 0.8 - out, out - end * 0.8, -out - end * 0.8, end + f * 0.5];
    round.map(|by| h.at + lift(by, 0.0))
}
