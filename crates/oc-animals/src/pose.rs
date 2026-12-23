//! Where every joint is: legs that follow the way gone, wings that beat, tails that swing.

use crate::{
    creature::{Creature, Kind, Pose},
    model::{JOINTS, Model},
};
use glam::{Affine3A, EulerRot, Quat, Vec3};

/// The joints in the world; one that is not shown now is `None`.
pub type Joints = [Option<Affine3A>; JOINTS];

struct Turns {
    /// Moves the whole animal, seen from its feet.
    shift: Vec3,
    /// Tips the nose up, and the left side up.
    tip: f32,
    side: f32,
    turn: [Quat; JOINTS],
    hidden: u16,
}
impl Turns {
    fn hide(&mut self, joints: &[usize]) {
        self.hidden |= joints.iter().fold(0, |all, j| all | 1 << j);
    }
    /// A pair of joints, left before right, turned like mirror images.
    fn pair(&mut self, left: usize, left_turn: Quat, right_turn: Quat) {
        (self.turn[left], self.turn[left + 1]) = (left_turn, right_turn);
    }
    fn wings(&mut self, left: usize, up: f32, back: f32) {
        let one = |s: f32| Quat::from_euler(EulerRot::YZX, back * s, up * s, 0.0);
        self.pair(left, one(1.0), one(-1.0));
    }
    fn legs(&mut self, left: usize, a: f32, b: f32) {
        self.pair(left, nod(a), nod(b));
    }
}

/// Nose down, or a leg backward.
fn nod(a: f32) -> Quat {
    Quat::from_rotation_x(a)
}
/// To the left.
fn sway(a: f32) -> Quat {
    Quat::from_rotation_y(a)
}

fn bird(c: &Creature, t: &mut Turns, time: f32) {
    let small = c.kind == Kind::Pigeon;
    let (leg, seat) = match c.kind {
        Kind::Pigeon => (0.06, 0.06),
        Kind::Gull => (0.12, 0.1),
        Kind::Pelican => (0.21, 0.2),
        _ => (0.5, 0.46),
    };
    let head = sway(c.look);
    let p = c.phase;
    let beat = if small { 0.8 } else { 0.55 };
    match c.pose {
        Pose::Fly | Pose::Glide | Pose::Plunge => {
            t.hide(&[7]);
            t.legs(8, 1.45, 1.45);
            t.turn[1] = nod(if c.kind == Kind::Heron { 0.7 } else { 0.25 });
            match c.pose {
                Pose::Fly => {
                    t.wings(2, 0.12 + beat * p.sin(), 0.0);
                    t.wings(4, beat * 0.9 * (p - 0.8).sin(), 0.12);
                }
                Pose::Glide => {
                    t.wings(2, 0.16, 0.0);
                    t.wings(4, -0.1, 0.1);
                }
                _ => {
                    t.wings(2, 0.25, 0.85);
                    t.wings(4, 0.0, 0.7);
                    t.turn[1] = nod(0.55);
                }
            }
        }
        Pose::Limp => {
            t.hide(&[7, 8, 9]);
            t.shift.y = -leg;
            t.wings(2, -0.12, 0.5);
            t.wings(4, 0.05, 0.6);
            t.turn[1] = nod(0.9);
        }
        Pose::Float | Pose::Sit | Pose::Lie => {
            t.hide(&[2, 3, 4, 5, 8, 9]);
            t.shift.y = -seat;
            t.turn[1] = head;
        }
        _ => {
            t.hide(&[2, 3, 4, 5]);
            let walks = c.velocity.length() > 0.05;
            let step = if walks { 0.5 * p.sin() } else { 0.0 };
            t.legs(8, -step, step);
            t.turn[1] = match c.pose {
                // A pigeon picks several times, a heron holds still over the water.
                Pose::Low if small => nod(1.55 + 0.25 * (time * 9.0 + p).sin()),
                Pose::Low => nod(1.0),
                Pose::Call => nod(-0.4),
                _ if walks && small => nod(0.18 * (2.0 * p).sin()),
                _ => head,
            };
            if c.pose == Pose::Low && small {
                t.tip = -0.3;
            }
        }
    }
}

fn crawler(c: &Creature, t: &mut Turns, time: f32) {
    let gator = c.kind == Kind::Alligator;
    let p = c.phase;
    let afloat = c.ground.is_none();
    let goes = c.velocity.length() > 0.04;
    let step = if goes { 0.5 * p.sin() } else { 0.0 };
    // Forward is towards the head on both sides: left legs turn right for it.
    t.pair(4, sway(-step), sway(-step));
    t.pair(6, sway(step), sway(step));
    t.turn[1] = sway(c.look * 0.5);
    t.turn[2] = sway(c.look * 0.4);
    if gator {
        let swing = if goes { 0.14 } else { 0.03 } * if afloat { 1.7 } else { 1.0 };
        let q = if goes || afloat { p } else { time * 0.5 };
        t.turn[3] = sway(swing * q.sin());
        t.turn[13] = sway(1.9 * swing * (q - 1.0).sin() + 0.1);
        if afloat {
            t.wings(4, 0.1, 1.2);
            t.wings(6, 0.1, 1.2);
        } else if !goes || c.pose == Pose::Lie {
            // Belly on the ground.
            t.shift.y = -0.055;
            t.wings(4, 0.28, 0.2);
            t.wings(6, 0.28, 0.35);
        }
        if c.pose == Pose::Call {
            t.turn[2] = sway(c.look * 0.4) * nod(-0.42);
            t.turn[12] = nod(0.55 + 0.05 * (time * 5.0).sin());
        }
    } else if c.pose == Pose::Hide {
        t.hide(&[1, 2, 3, 4, 5, 6, 7]);
        t.shift.y = -0.03;
    } else if afloat {
        let q = 0.6 * p.sin();
        t.pair(4, sway(-q), sway(q));
        t.pair(6, sway(q), sway(-q));
    }
}

fn swimmer(c: &Creature, t: &mut Turns) {
    let p = c.phase;
    let still = if c.pose == Pose::Limp { 0.15 } else { 1.0 };
    match c.kind {
        Kind::Manta => {
            t.wings(4, 0.36 * still * (p * 0.55).sin(), 0.0);
            t.wings(6, 0.5 * still * (p * 0.55 - 0.9).sin(), 0.0);
            t.turn[2] = nod(0.05 * (p * 0.55).sin());
        }
        Kind::Dolphin => {
            t.turn[2] = nod(0.24 * still * p.sin());
            t.turn[3] = nod(0.4 * still * (p - 1.1).sin());
            t.wings(4, -0.1, 0.2);
        }
        _ => {
            t.turn[2] = sway(0.2 * still * p.sin());
            t.turn[3] = sway(0.38 * still * (p - 1.1).sin());
            if c.pose == Pose::Call {
                t.turn[1] = nod(0.5);
            }
        }
    }
}

/// The joints of an animal as it is drawn. `time` runs on in seconds, for what moves without going anywhere.
pub fn joints(c: &Creature, model: &Model, time: f32) -> Joints {
    let mut t = Turns { shift: Vec3::ZERO, tip: 0.0, side: 0.0, turn: [Quat::IDENTITY; JOINTS], hidden: 0 };
    // Not all in the same beat.
    let time = time + f32::from(c.coat) * 0.7 + c.size * 40.0;
    match c.kind {
        k if k.is_bird() => bird(c, &mut t, time),
        // The kit for animals moves these.
        Kind::Dog | Kind::Cat => {}
        Kind::Alligator | Kind::Turtle => crawler(c, &mut t, time),
        _ => swimmer(c, &mut t),
    }
    let turn = Quat::from_euler(EulerRot::YXZ, c.yaw, -(c.pitch + t.tip), c.roll + t.side);
    let at = c.at + Quat::from_rotation_y(c.yaw) * t.shift * c.size;
    let root = Affine3A::from_scale_rotation_translation(Vec3::splat(c.size), turn, at);
    let mut all = [root; JOINTS];
    let mut shown = [None; JOINTS];
    for (i, (parent, place)) in model.bones.iter().enumerate() {
        // Seen from the parent, whose own place the bones' places still count from.
        let (from, base) = if i == 0 { (root, glam::Vec3A::ZERO) } else { (all[*parent], model.bones[*parent].1) };
        all[i] = from * Affine3A::from_rotation_translation(t.turn[i], Vec3::from(*place - base));
        shown[i] = (t.hidden & 1 << i == 0).then_some(all[i]);
    }
    shown
}
