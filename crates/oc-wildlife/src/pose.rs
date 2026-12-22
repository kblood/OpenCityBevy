//! Where every joint is: legs that follow the way gone, tails, a neck that goes down to the grass, wings that beat.

use crate::{
    creature::{Creature, Kind, Pose, Rig},
    model::{Frame, JOINTS, Model},
    shapes::LINKS,
};
use glam::{Affine3A, EulerRot, Quat, Vec3, Vec3A};
use std::f32::consts::{FRAC_PI_2, PI};

pub type Joints = [Affine3A; JOINTS];

struct Turns {
    /// Moves the whole animal, seen from its feet.
    shift: Vec3,
    /// Tips the nose up, and the left side up.
    tip: f32,
    side: f32,
    turn: [Quat; JOINTS],
    /// How far the throat is blown up.
    throat: f32,
}
impl Turns {
    /// A pair of joints, the left one first.
    fn legs(&mut self, left: usize, a: f32, b: f32) {
        (self.turn[left], self.turn[left + 1]) = (nod(a), nod(b));
    }
    /// The same turned like mirror images: outer ends up, and back.
    fn wings(&mut self, left: usize, up: f32, back: f32) {
        let one = |s: f32| Quat::from_euler(EulerRot::YZX, back * s, up * s, 0.0);
        (self.turn[left], self.turn[left + 1]) = (one(1.0), one(-1.0));
    }
    /// The hind legs under the haunches, seen from an animal tipped up so far.
    fn haunches(&mut self) {
        let a = self.tip - 1.3;
        self.legs(6, a, a);
        self.legs(10, 2.5, 2.5);
    }
    /// Tipped up about the hips, which then are this high.
    fn tip_up(&mut self, f: &Frame, tip: f32, hips: f32) {
        let (s, c) = tip.sin_cos();
        self.tip = tip;
        self.shift = Vec3::new(0.0, hips - (f.hip * c + f.back * s), f.back - (f.back * c - f.hip * s));
    }
}

/// Nose down, a leg backward, a tail up.
fn nod(a: f32) -> Quat {
    Quat::from_rotation_x(a)
}
/// To the left.
fn sway(a: f32) -> Quat {
    Quat::from_rotation_y(a)
}

/// From this speed on it gallops, or leaps.
fn runs(kind: Kind) -> f32 {
    match kind {
        Kind::Squirrel | Kind::Rabbit => 0.0,
        Kind::Rat | Kind::Raccoon | Kind::Opossum | Kind::Armadillo => 2.2,
        Kind::Piglet | Kind::Otter => 1.8,
        Kind::Pony => 4.6,
        _ => 3.4,
    }
}

fn gait(c: &Creature, f: &Frame, t: &mut Turns, speed: f32, look: impl Fn(f32) -> Quat) {
    let p = c.phase;
    let gallops = speed > runs(c.kind);
    let small = f.hip < 0.12;
    let wide = (0.32 + 0.06 * speed / f.hip.max(0.12).sqrt()).min(if small { 1.0 } else { 0.8 });
    // In a trot the legs go crosswise; when it runs, first the front and then the hind ones.
    let later = if gallops { [0.0, 0.4, PI - 0.4, PI + 0.0] } else { [0.0, PI, PI, 0.0] };
    for (i, late) in later.into_iter().enumerate() {
        let q = p - late;
        t.turn[4 + i] = nod(-wide * q.sin());
        t.turn[8 + i] = nod(q.cos().max(0.0) * wide * 1.3);
    }
    if gallops {
        let leaps = matches!(c.kind, Kind::Rabbit | Kind::Squirrel | Kind::Deer);
        t.shift.y = f.hip * if leaps { 0.55 } else { 0.14 } * p.sin().abs();
        t.tip = if leaps { 0.2 } else { 0.1 } * (p + 0.8).sin();
        t.turn[1] = look(0.2);
        if c.kind == Kind::Deer {
            // The white tail goes up when it flees.
            (t.turn[3], t.turn[13]) = (nod(1.5) * sway(0.3 * p.sin()), nod(0.5));
        }
        if c.kind == Kind::Squirrel {
            (t.turn[3], t.turn[13]) = (nod(-0.5 + 0.2 * p.sin()), nod(-0.9));
        }
    } else if matches!(c.kind, Kind::Bear | Kind::Raccoon | Kind::Boar) {
        // Heavy ones roll from side to side.
        t.side = 0.045 * p.sin();
    }
}

fn four_feet(c: &Creature, f: &Frame, t: &mut Turns, time: f32) {
    let speed = c.velocity.length();
    let look = |down: f32| Quat::from_euler(EulerRot::YXZ, c.look * 0.5, down, 0.0);
    t.turn[1] = look(0.0);
    t.turn[2] = sway(c.look * 0.5);
    let wag = 0.16 * (time * 1.9).sin() + if speed > 0.1 { 0.12 * c.phase.sin() } else { 0.0 };
    (t.turn[3], t.turn[13]) = (sway(wag), sway(wag * 1.4));
    let nibble = 0.05 * (time * 7.0).sin();
    match c.pose {
        Pose::Sit => {
            let upright = matches!(c.kind, Kind::Squirrel | Kind::Raccoon | Kind::Bear | Kind::Rat | Kind::Otter);
            if upright {
                t.tip_up(f, 1.05, f.hip * 0.35);
                let work = 0.1 * (time * 11.0).sin();
                t.legs(4, 0.45 + work, 0.45 - work);
                t.legs(8, -1.3, -1.3);
                t.turn[1] = look(0.75 + nibble);
            } else {
                let tip = (0.65 * f.hip / (f.back.abs() * 1.9)).clamp(0.2, 0.9).asin();
                t.tip_up(f, tip, f.hip * 0.35);
                t.legs(4, tip, tip);
                t.turn[1] = look(tip * 0.6);
            }
            t.haunches();
            t.turn[3] = Quat::from_euler(EulerRot::YXZ, wag, t.tip * if upright { 0.9 } else { 0.5 }, 0.0);
        }
        Pose::Lie => {
            t.shift.y = -f.belly + 0.01;
            t.legs(4, -1.45, -1.45);
            t.haunches();
            t.turn[1] = look(0.1);
            (t.turn[3], t.turn[13]) = (nod(-0.35) * sway(0.5), sway(0.6));
        }
        Pose::Limp => {
            // On its side, breathing.
            t.side = FRAC_PI_2 + 0.01 * (time * 2.0).sin();
            t.shift = Vec3::new(f.middle, f.wide, 0.0);
            t.legs(4, -0.4, -0.1);
            t.legs(6, 0.35, 0.1);
            t.turn[1] = nod(0.25);
        }
        Pose::Rear => {
            let tip = if c.kind == Kind::Pony { 0.75 } else { 1.15 };
            t.tip_up(f, tip, f.hip);
            t.legs(6, tip, tip);
            let work = 0.25 * (time * 6.0).sin();
            t.legs(4, tip - 0.75 + work, tip - 0.75 - work);
            t.legs(8, 0.35, 0.35);
            t.turn[1] = look(tip * 0.75);
        }
        Pose::Swim => {
            // Only the head and the line of the back are over the water.
            t.shift.y = -f.top * 0.82;
            t.tip = 0.08;
            let paddle = 0.6 * c.phase.sin();
            t.legs(4, 0.4 + paddle, 0.4 - paddle);
            t.legs(6, 0.9 - paddle, 0.9 + paddle);
            t.turn[1] = look(-0.35);
            t.turn[3] = sway(0.35 * c.phase.sin());
            t.turn[13] = sway(0.4 * (c.phase - 1.0).sin());
        }
        Pose::Float => {
            // On the back, the paws on the chest.
            t.side = PI + 0.12 * (time * 0.9).sin();
            t.shift.y = f.belly + 0.05 + 0.015 * (time * 1.3).sin();
            t.legs(4, -0.5, -0.5);
            t.legs(8, 1.4, 1.4);
            t.legs(6, 0.6, 0.6);
            t.turn[1] = nod(0.55);
        }
        _ => {
            if speed > 0.08 {
                gait(c, f, t, speed, look);
            }
            match c.pose {
                Pose::Low => {
                    t.turn[1] = look(f.graze + nibble);
                    t.turn[2] = sway(c.look * 0.3) * nod(-0.1);
                    if speed < 0.08 && f.bow > 0.0 {
                        // Its neck is too short: it bows, one foot before the other.
                        t.tip = -f.bow;
                        t.legs(4, -0.5 - f.bow, 0.1 - f.bow);
                        t.legs(8, 0.7, 0.5);
                        t.legs(6, -f.bow, -f.bow);
                    }
                }
                Pose::Alert => {
                    t.turn[1] = look(-0.12);
                    t.turn[3] = nod(0.5);
                }
                Pose::Threat => {
                    t.turn[1] = look(f.graze * 0.3);
                    t.turn[3] = nod(0.7);
                    if speed < 0.3 {
                        // Paws the ground.
                        let paw = (time * 6.0).sin();
                        (t.turn[4], t.turn[8]) = (nod(-0.35 + 0.45 * paw), nod(0.5 * (time * 6.0).cos().max(0.0)));
                        t.shift.y = -f.hip * 0.04;
                    }
                }
                Pose::Creep => {
                    t.shift.y -= 0.2 * f.hip;
                    for i in 0..4 {
                        let s = if i < 2 { 0.65 } else { -0.65 };
                        t.turn[4 + i] = nod(s) * t.turn[4 + i];
                        t.turn[8 + i] = nod(-1.9 * s).slerp(t.turn[8 + i], 0.25);
                    }
                    t.turn[1] = look(0.35);
                    t.turn[2] = look(-0.3);
                }
                _ => {}
            }
        }
    }
}

fn lizard(c: &Creature, f: &Frame, t: &mut Turns, time: f32) {
    let p = c.phase;
    let step = if c.speed() > 0.04 { 0.5 * p.sin() } else { 0.0 };
    // Forward is towards the head on both sides: left legs turn right for it.
    (t.turn[4], t.turn[5]) = (sway(-step), sway(-step));
    (t.turn[6], t.turn[7]) = (sway(step), sway(step));
    t.turn[0] = sway(0.3 * step);
    t.turn[1] = sway(c.look * 0.5 - 0.3 * step);
    t.turn[2] = sway(c.look * 0.4);
    let swing = if step == 0.0 { 0.08 * (time * 0.6).sin() } else { 0.3 * (p - 0.8).sin() };
    (t.turn[3], t.turn[13]) = (sway(swing), sway(1.3 * swing + 0.15));
    match c.pose {
        Pose::Limp => {
            // Stiff on its back, all four in the air.
            t.side = PI;
            t.shift.y = f.top * 0.8;
        }
        Pose::Alert => t.turn[1] = nod(-0.35 + 0.2 * (time * 7.0).sin()),
        Pose::Low => t.turn[1] = nod(0.25 + 0.1 * (time * 5.0).sin()),
        _ => {}
    }
}

fn frog(c: &Creature, t: &mut Turns, time: f32) {
    let flies = c.velocity.y.abs() > 0.05;
    if flies || c.pose == Pose::Swim {
        // The long legs stretched behind it.
        let s = if flies { 1.0 } else { 0.5 + 0.5 * c.phase.sin() };
        (t.turn[6], t.turn[7]) = (sway(1.6 * s), sway(-1.6 * s));
        (t.turn[10], t.turn[11]) = (sway(-1.9 * s), sway(1.9 * s));
        t.legs(4, 0.7, 0.7);
        t.tip = if flies { 0.25 } else { 0.0 };
    } else {
        t.tip = 0.18;
        t.shift.y = 0.014;
        t.legs(4, 0.3, 0.3);
        t.throat = match c.pose {
            Pose::Alert => 1.0 + 1.1 * (time * 5.0).sin().max(0.0),
            _ => 1.0 + 0.12 * (time * 6.0).sin(),
        };
    }
    if c.pose == Pose::Limp {
        (t.side, t.shift.y) = (PI, 0.08);
    }
}

fn snake(c: &Creature, t: &mut Turns, time: f32) {
    let speed = c.speed();
    let slow = 0.6 * (time * 0.8).sin();
    for i in 1..LINKS {
        let at = i as f32;
        t.turn[i] = match c.pose {
            // In a ring, the tail inside.
            Pose::Curl | Pose::Threat | Pose::Lie => sway(0.62 + 0.03 * at),
            // Hangs from a hand.
            Pose::Limp => nod(if i == 1 { -1.2 } else { 0.12 * (time * 2.0 + at * 0.6).sin() }) * sway(0.1 * slow),
            _ => sway((0.36 + 0.05 * speed.min(3.0)) * (c.phase + 0.85 * at + 0.1 * slow).sin()),
        };
    }
    match c.pose {
        Pose::Threat => {
            t.shift.y = 0.13;
            t.turn[1] = nod(-0.8);
            t.turn[3] = nod(0.8) * t.turn[3];
        }
        Pose::Limp => {}
        _ => t.tip = 0.0,
    }
}

fn insect(c: &Creature, t: &mut Turns, time: f32) {
    let sits = c.pose == Pose::Sit;
    match c.kind {
        Kind::Butterfly => {
            let up = if sits { 1.0 + 0.4 * (time * 2.0).sin() } else { 0.35 + 0.95 * (time * 17.0).sin() };
            t.wings(2, up, 0.0);
            t.wings(4, up * 0.9, 0.0);
        }
        Kind::Dragonfly => {
            t.wings(2, 0.35 * (time * 60.0).sin(), 0.0);
            t.wings(4, 0.35 * (time * 60.0 + 2.0).sin(), 0.0);
        }
        _ => t.wings(2, 0.3 + 0.6 * (time * 90.0).sin(), 0.0),
    }
}

/// The joints of an animal as it is drawn. `time` runs on in seconds, for what moves without going anywhere.
pub fn joints(c: &Creature, model: &Model, time: f32) -> Joints {
    let mut t = Turns { shift: Vec3::ZERO, tip: 0.0, side: 0.0, turn: [Quat::IDENTITY; JOINTS], throat: 1.0 };
    // Not all in the same beat.
    let time = time + f32::from(c.coat) * 0.7 + c.size * 40.0;
    let f = &model.frame;
    match c.kind.rig() {
        Rig::Four => four_feet(c, f, &mut t, time),
        Rig::Lizard => lizard(c, f, &mut t, time),
        Rig::Frog => frog(c, &mut t, time),
        Rig::Snake => snake(c, &mut t, time),
        Rig::Insect => insect(c, &mut t, time),
    }
    // First the ground, the trunk or the wall it is on, then the heading on it, then what the pose does.
    let on = Quat::from_euler(EulerRot::YXZ, c.yaw, -c.pitch, 0.0) * Quat::from_rotation_y(c.spin);
    let turn = on * Quat::from_euler(EulerRot::XYZ, -t.tip, 0.0, t.side);
    let root = Affine3A::from_scale_rotation_translation(Vec3::splat(c.size), turn, c.at + on * t.shift * c.size);
    let mut all = [root; JOINTS];
    for (i, (parent, place)) in model.bones.iter().enumerate() {
        // Seen from the parent, whose own place the bones' places still count from.
        let (from, base) = if i == 0 { (root, Vec3A::ZERO) } else { (all[*parent], model.bones[*parent].1) };
        let swell = Vec3::splat(if i == 12 { t.throat } else { 1.0 });
        all[i] = from * Affine3A::from_scale_rotation_translation(swell, t.turn[i], Vec3::from(*place - base));
    }
    all
}
