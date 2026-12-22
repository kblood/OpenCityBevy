//! Where every joint is: wings that beat, legs that follow the way gone, necks that stretch.

use crate::{
    bird::{Bird, Pose},
    kinds::Kind,
    model::{BODY, FOLDED, HAND, HEAD, JOINTS, LEG, Model, NECK, TAIL, WING},
};
use glam::{Affine3A, EulerRot, Quat, Vec3};

/// The joints in the world; one that is not shown now is `None`.
pub type Joints = [Option<Affine3A>; JOINTS];

/// Nose down, or a leg backward.
fn nod(a: f32) -> Quat {
    Quat::from_rotation_x(a)
}
/// To the left.
fn sway(a: f32) -> Quat {
    Quat::from_rotation_y(a)
}

struct Turns {
    /// Moves the whole bird, seen from its feet.
    shift: Vec3,
    /// Tips the nose up, round the middle of the body.
    tip: f32,
    turn: [Quat; JOINTS],
    hidden: u16,
    /// The head lies at the breast.
    tucked: bool,
}
impl Turns {
    fn hide(&mut self, joints: &[usize]) {
        self.hidden |= joints.iter().fold(0, |all, j| all | 1 << j);
    }
    /// Both wings alike, at the shoulder or at the elbow.
    fn wings(&mut self, first: usize, up: f32, back: f32) {
        let one = |s: f32| Quat::from_euler(EulerRot::YZX, back * s, up * s, 0.0);
        (self.turn[first], self.turn[first + 1]) = (one(1.0), one(-1.0));
    }
    fn legs(&mut self, a: f32, b: f32) {
        (self.turn[LEG], self.turn[LEG + 1]) = (nod(a), nod(b));
    }
}

fn in_the_air(b: &Bird, m: &Model, t: &mut Turns) {
    let p = b.phase;
    // The body lies level, however upright the bird stands.
    t.tip = -m.tilt;
    t.hide(&[FOLDED]);
    let fishes = b.kind == Kind::Osprey;
    // Long necks are stretched out ahead, and the head stays level. Only an egret draws its head in between its shoulders.
    t.tucked = b.kind == Kind::Egret;
    let down = if m.neck > 0.2 && !t.tucked { (m.rise - m.tilt - 0.12).max(0.0) } else { 0.0 };
    t.turn[NECK] = nod(down);
    let level = -(m.tilt + down);
    t.turn[HEAD] = nod(level);
    if t.tucked {
        t.hide(&[NECK]);
    }
    if fishes && (b.holds || b.pose == Pose::Stoop) {
        t.legs(-0.5 - m.tilt, -0.7 - m.tilt);
    } else if m.leg > 0.09 {
        t.legs(1.5 - m.tilt, 1.5 - m.tilt);
    } else {
        t.hide(&[LEG, LEG + 1]);
    }
    let wide = if b.kind.is_small() { 0.85 } else { 0.52 };
    match b.pose {
        Pose::Glide => {
            // Vultures hold their wings in a shallow V.
            t.wings(WING, if b.kind == Kind::Vulture { 0.3 } else { 0.12 }, 0.0);
            t.wings(HAND, if b.kind == Kind::Osprey { -0.22 } else { -0.04 }, 0.08);
        }
        Pose::Hover => {
            // The body hangs, the wings beat to and fro.
            t.tip += 0.75;
            t.turn[HEAD] = nod(level + 0.75);
            t.wings(WING, 0.15 + 0.75 * p.sin(), 0.3 * p.cos());
            t.wings(HAND, 0.4 * (p - 0.7).sin(), 0.0);
            t.turn[TAIL] = nod(0.35);
        }
        Pose::Stoop => {
            t.tip -= if fishes { 0.35 } else { 1.0 };
            t.wings(WING, 0.45, 0.75);
            t.wings(HAND, 0.1, 0.7);
        }
        _ => {
            t.wings(WING, 0.12 + wide * p.sin(), 0.0);
            t.wings(HAND, wide * 0.95 * (p - 0.8).sin(), 0.12);
            if b.kind == Kind::Bat {
                t.wings(HAND, 0.9 * (p - 0.9).sin(), 0.35 + 0.35 * p.cos());
            }
        }
    }
}

fn on_the_ground(b: &Bird, m: &Model, t: &mut Turns, time: f32) {
    let small = b.kind.is_small();
    let walks = b.velocity.length() > 0.05;
    let p = b.phase;
    t.hide(&[WING, WING + 1, HAND, HAND + 1]);
    let owl = b.kind == Kind::Owl;
    t.turn[NECK] = sway(if owl { 0.0 } else { b.look * 0.4 });
    t.turn[HEAD] = sway(if owl { b.look } else { b.look * 0.7 });
    match b.pose {
        Pose::Float | Pose::Dabble | Pose::Sleep => {
            let afloat = b.pose != Pose::Sleep || b.afloat;
            t.hide(&[LEG, LEG + 1]);
            t.shift.y = -m.leg - if afloat { m.half * 0.55 } else { 0.0 };
            if b.pose == Pose::Sleep {
                // The bill goes under a wing. Long necks lie down on the back for it.
                if m.neck > 0.2 {
                    t.turn[NECK] = nod(-1.15);
                    t.turn[HEAD] = nod(0.9) * sway(2.6);
                } else if !owl {
                    t.turn[HEAD] = sway(2.5) * nod(0.35);
                }
            } else if b.pose == Pose::Dabble {
                // Tail up, head under water, with a wriggle.
                t.tip = -1.25 + 0.08 * (time * 7.0).sin();
                t.turn[NECK] = nod(0.5);
            }
            return;
        }
        Pose::Limp => {
            t.hide(&[LEG, LEG + 1]);
            t.hidden &= !(0b1111 << WING);
            t.hide(&[FOLDED]);
            t.shift.y = -m.leg * 0.9;
            t.tip = -m.tilt;
            t.wings(WING, -0.1, 0.4);
            t.wings(HAND, 0.05, 0.6);
            t.turn[NECK] = nod(0.7);
            return;
        }
        Pose::Dry => {
            // Half open wings, held out to the wind.
            t.hidden = 0;
            t.hide(&[FOLDED]);
            let sways = 0.05 * (time * 1.3).sin();
            t.wings(WING, 0.3 + sways, 0.15);
            t.wings(HAND, -0.75 - sways, 0.45);
        }
        _ => {}
    }
    let step = if walks { 0.55 * p.sin() } else { 0.0 };
    t.legs(-step, step);
    if walks && b.kind != Kind::Sandpiper && small {
        // Hops with both feet.
        t.legs(0.3 * p.sin(), 0.3 * p.sin());
        t.shift.y = 0.03 * p.sin().abs();
    } else if walks && b.kind == Kind::Crow {
        t.turn[HEAD] = nod(0.16 * (2.0 * p).sin());
    }
    match b.pose {
        Pose::Low if m.neck > 0.2 => {
            // Down into the water: a spoonbill mows to and fro, an egret holds still, and then stabs.
            let far = m.rise + 0.55;
            let mows = b.kind == Kind::Spoonbill;
            let stabs = if mows { 1.0 } else { ((time * 0.45).sin() * 9.0 - 7.6).clamp(0.0, 1.0) };
            t.tip = if mows { -0.3 } else { -0.12 - 0.2 * stabs };
            let aside = if mows { 0.6 * (time * 2.2).sin() } else { b.look * 0.3 };
            t.turn[NECK] = sway(aside) * nod(if mows { far } else { 0.35 + (far - 0.35) * stabs });
            t.turn[HEAD] = nod(-0.45);
        }
        Pose::Low => {
            t.tip = -m.tilt * 0.8 - 0.35;
            let pecks = 0.5 + 0.35 * (time * 8.0).sin();
            t.turn[NECK] = nod(pecks);
            t.turn[HEAD] = nod(0.4);
        }
        Pose::Call => {
            let bobs = 0.12 * (time * 11.0).sin();
            t.turn[NECK] = nod(-0.12);
            t.turn[HEAD] = nod(-0.45 + bobs);
            t.turn[TAIL] = nod(0.3 + bobs);
            if b.kind == Kind::Crow {
                // It bows for every caw.
                t.tip = -0.25 + 2.0 * bobs;
            }
        }
        _ => {}
    }
    // However the body bows, the feet stay under it.
    for leg in [LEG, LEG + 1] {
        t.turn[leg] = nod(t.tip) * t.turn[leg];
    }
}

/// The joints of a bird as it is drawn. `time` runs on in seconds, for what moves without going anywhere.
pub fn joints(b: &Bird, m: &Model, time: f32) -> Joints {
    let mut t = Turns { shift: Vec3::ZERO, tip: 0.0, turn: [Quat::IDENTITY; JOINTS], hidden: 0, tucked: false };
    // Not all in the same beat.
    let time = time + f32::from(b.coat) * 0.7 + b.size * 40.0;
    if b.pose.flies() {
        in_the_air(b, m, &mut t)
    } else {
        on_the_ground(b, m, &mut t, time)
    }
    let yaw = Quat::from_rotation_y(b.yaw);
    let turn = yaw * Quat::from_euler(EulerRot::XZY, -(b.pitch + t.tip), b.roll, 0.0);
    // It turns round the middle of its body, and not round its feet.
    let at = b.at + yaw * (m.middle + t.shift) * b.size - turn * m.middle * b.size;
    let root = Affine3A::from_scale_rotation_translation(Vec3::splat(b.size), turn, at);
    let mut all = [root; JOINTS];
    let mut shown = [None; JOINTS];
    for i in 0..JOINTS {
        let (parent, mut place) = m.bones[i];
        if i == HEAD && t.tucked {
            place = m.bones[NECK].1 + Vec3::new(0.0, 0.05, 0.08);
        }
        // Seen from the parent, whose own place the bones' places still count from.
        let (from, base) = if i == BODY { (root, Vec3::ZERO) } else { (all[parent], m.bones[parent].1) };
        all[i] = from * Affine3A::from_rotation_translation(t.turn[i], place - base);
        shown[i] = (t.hidden & 1 << i == 0).then_some(all[i]);
    }
    shown
}
