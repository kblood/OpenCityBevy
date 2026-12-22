//! Where every joint is: gaits that follow the way gone, and what each kind does while it stands, sits, sleeps or bathes.

use crate::{
    kind::Kind,
    model::{JOINTS, Model},
};
use glam::{Affine3A, EulerRot, Quat, Vec3, Vec3A};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// What an animal does with its body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pose {
    /// Stands, or goes at whatever speed it has.
    Stand,
    /// The head down to the ground, as a grazer eats.
    Graze,
    /// The head, or the trunk, up into the leaves.
    Browse,
    /// At the water; a giraffe spreads its legs for it.
    Drink,
    /// Bends down to somebody at the rail.
    Stoop,
    Sit,
    /// On its belly with the head up.
    Lie,
    /// The way it sleeps: on its side, standing, coiled or with its head in its feathers.
    Sleep,
    /// On its back with the paws up.
    Sprawl,
    /// Up on the hind legs.
    Rear,
    /// Uses its voice; the hippo yawns, the gorilla drums.
    Call,
    Threat,
    /// Water over its own back, out of the trunk.
    Shower,
    Swim,
    /// Up a pole, or along a rope below it.
    Climb,
    Hang,
    OneLeg,
    Clap,
    /// Spread wings; the ostrich sways with them.
    Dance,
    /// Two kangaroos have something to settle.
    Box,
    /// Inside its shell.
    Tuck,
    /// Something in the hand or the trunk goes to the mouth.
    Eat,
    /// Fallen, and gets up again later.
    Down,
}

/// Everything that decides how one animal looks now.
#[derive(Clone, Copy, Debug)]
pub struct Look {
    pub kind: Kind,
    pub coat: u8,
    pub size: f32,
    /// Between its feet.
    pub at: Vec3,
    pub yaw: f32,
    /// Nose up.
    pub pitch: f32,
    pub pose: Pose,
    /// What it did before, and how much of the change is done.
    pub was: Pose,
    pub mix: f32,
    /// Runs on with the way gone, in radians.
    pub phase: f32,
    pub speed: f32,
    /// The head to its left, and down.
    pub aside: f32,
    pub down: f32,
    /// Height of the ground its shadow lies on; none in water.
    pub ground: Option<f32>,
}
impl Look {
    pub fn new(kind: Kind, at: Vec3, yaw: f32) -> Look {
        Look {
            kind,
            coat: 0,
            size: 1.0,
            at,
            yaw,
            pitch: 0.0,
            pose: Pose::Stand,
            was: Pose::Stand,
            mix: 1.0,
            phase: 0.0,
            speed: 0.0,
            aside: 0.0,
            down: 0.0,
            ground: Some(at.y),
        }
    }
}

/// The joints in the world; one that is not shown now is `None`.
pub type Joints = [Option<Affine3A>; JOINTS];

/// How far the legs swing at a speed.
fn swing(kind: Kind, speed: f32) -> f32 {
    let b = kind.build();
    let most = if matches!(kind, Kind::Elephant | Kind::Rhino | Kind::Hippo | Kind::Tortoise) { 0.5 } else { 0.75 };
    (0.26 + 0.42 * (speed / b.run)).min(most)
}
/// How fast the phase runs at a speed, so that the feet hold on to the ground.
pub fn pace(kind: Kind, speed: f32, size: f32) -> f32 {
    let b = kind.build();
    match kind {
        // One hop, one hump, one wave.
        Kind::Kangaroo => TAU * speed / ((0.9 + 0.45 * speed) * size),
        Kind::Seal => TAU * speed / (0.55 * size),
        Kind::Snake => TAU * speed / (1.35 * size),
        Kind::Crocodile => PI * speed / (0.5 * size),
        _ => PI * speed / (2.0 * b.leg * size * swing(kind, speed).sin()),
    }
}

struct Turns {
    /// Moves the whole animal, seen from its feet.
    shift: Vec3,
    /// Tips the nose up, and the left side up.
    tip: f32,
    side: f32,
    turn: [Quat; JOINTS],
    hidden: u32,
}
impl Turns {
    /// A pair of joints, left before right, turned like mirror images.
    fn wings(&mut self, first: usize, up: f32, back: f32) {
        let one = |s: f32| Quat::from_euler(EulerRot::YZX, back * s, up * s, 0.0);
        (self.turn[first], self.turn[first + 1]) = (one(1.0), one(-1.0));
    }
    fn legs(&mut self, first: usize, a: f32, b: f32) {
        (self.turn[first], self.turn[first + 1]) = (nod(a), nod(b));
    }
    fn chain(&mut self, joints: [usize; 3], nods: [f32; 3]) {
        for (j, a) in joints.into_iter().zip(nods) {
            self.turn[j] = nod(a);
        }
    }
    /// Tips the body about its hips, which come to `high`; the hind legs keep to the world: `up` for the thighs, `low` for what
    /// follows, bent against them.
    fn rear(&mut self, hip: Vec3A, tip: f32, high: f32, up: f32, low: f32) {
        self.tip = tip;
        let (s, c) = tip.sin_cos();
        self.shift.y = high - (hip.y * c + hip.z * s);
        self.shift.z = hip.z - (hip.z * c - hip.y * s);
        self.legs(6, tip + up, tip + up);
        self.legs(10, low, low);
    }
    /// Over on its left or right side; the middle of its trunk is `high` above the feet and half as `thick`.
    fn over(&mut self, turn: f32, high: f32, thick: f32) {
        self.side = turn;
        self.shift = Vec3::new(turn.sin() * high, thick - turn.cos() * high, 0.0);
    }
    fn to(mut self, next: Turns, part: f32) -> Turns {
        let part = part * part * (3.0 - 2.0 * part);
        self.shift = self.shift.lerp(next.shift, part);
        self.tip += (next.tip - self.tip) * part;
        self.side += (next.side - self.side) * part;
        for (a, b) in self.turn.iter_mut().zip(next.turn) {
            *a = a.slerp(b, part);
        }
        self.hidden = next.hidden;
        self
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

/// The middle of the trunk above the ground, half its thickness, and how far the belly is from the ground.
fn trunk(kind: Kind) -> (f32, f32, f32) {
    match kind {
        Kind::Elephant => (2.05, 0.72, 1.2),
        Kind::Giraffe => (2.35, 0.32, 1.72),
        Kind::Zebra => (1.08, 0.25, 0.74),
        Kind::Rhino => (1.05, 0.56, 0.42),
        Kind::Hippo => (0.82, 0.64, 0.2),
        Kind::Bear => (0.82, 0.33, 0.38),
        Kind::Gorilla => (0.85, 0.32, 0.45),
        Kind::Monkey => (0.33, 0.07, 0.22),
        Kind::Kangaroo => (0.75, 0.18, 0.2),
        Kind::Crocodile => (0.3, 0.3, 0.07),
        Kind::Seal => (0.3, 0.24, 0.0),
        _ => (0.85, 0.19, 0.52),
    }
}
/// How far neck, middle of the neck and head turn down until the mouth is at the ground.
fn bow(kind: Kind) -> [f32; 3] {
    match kind {
        Kind::Zebra => [1.75, 0.0, -0.55],
        Kind::Giraffe => [1.95, 0.35, -0.75],
        Kind::Rhino => [0.42, 0.0, 0.1],
        Kind::Hippo => [0.35, 0.0, 0.25],
        Kind::Kangaroo => [1.3, 0.0, 0.3],
        Kind::Ostrich => [2.35, 0.55, -0.9],
        Kind::Bear => [0.75, 0.0, 0.3],
        Kind::Gorilla => [0.6, 0.0, 0.2],
        Kind::Monkey => [0.7, 0.0, 0.5],
        Kind::Tortoise => [0.75, 0.0, 0.1],
        Kind::Crocodile => [0.05, 0.0, 0.0],
        Kind::Elephant => [0.12, 0.0, 0.05],
        _ => [0.85, 0.0, 0.25],
    }
}

/// Elephants, cats, hoofed animals, bears and apes.
fn four_feet(l: &Look, m: &Model, t: &mut Turns, pose: Pose, time: f32) {
    let k = l.kind;
    let b = k.build();
    let cat = matches!(k, Kind::Lion | Kind::Lioness | Kind::Tiger);
    let ape = matches!(k, Kind::Monkey | Kind::Gorilla);
    let hoofed = matches!(k, Kind::Zebra | Kind::Giraffe | Kind::Rhino | Kind::Hippo);
    let long_neck = k == Kind::Giraffe;
    let (high, thick, low) = trunk(k);
    let hip = m.bones[6].1;
    let slow = |rate: f32| (time * rate).sin();
    let look = |down: f32| Quat::from_euler(EulerRot::YXZ, l.aside * 0.5, down + l.down * 0.5, 0.0);
    t.turn[1] = look(0.0);
    t.turn[2] = look(0.0);
    // Tails: the cat's wanders, the grazer's strikes at flies now and then.
    let wag = if cat {
        0.35 * slow(1.3) + 0.12 * slow(3.1)
    } else if k == Kind::Monkey {
        0.3 * slow(2.0)
    } else {
        0.5 * slow(4.5) * (slow(0.7) * 3.0 - 1.6).clamp(0.12, 1.0)
    };
    t.turn[3] = sway(wag);
    t.turn[13] = sway(wag * if cat { 1.4 } else { 0.7 });
    if k == Kind::Elephant {
        t.wings(14, 0.0, 0.16 + 0.16 * slow(1.6));
        let hang = 0.09 * slow(0.9);
        t.turn[16] = Quat::from_euler(EulerRot::YXZ, 0.0, 0.05 + hang, 0.14 * slow(0.63));
        t.turn[17] = Quat::from_euler(EulerRot::YXZ, 0.0, 0.1 + hang, 0.12 * slow(0.63));
        t.turn[18] = nod(-0.25 - 2.0 * hang);
    } else {
        // An ear listens somewhere else.
        let flick = (slow(1.1) * 6.0 - 5.0).clamp(0.0, 1.0) * 0.6;
        (t.turn[14], t.turn[15]) = (sway(flick), sway(-0.5 * flick));
    }

    if l.speed > 0.04 && !matches!(pose, Pose::Climb | Pose::Hang) {
        let wide = swing(k, l.speed);
        let runs = l.speed > b.run * 0.5 && !matches!(k, Kind::Elephant | Kind::Hippo);
        // The left legs before the right: fore, hind.
        let late: [f32; 4] = match k {
            // Both legs of a side go nearly together.
            Kind::Giraffe if !runs => [0.5, PI + 0.5, 0.0, PI],
            _ if runs => [0.0, 0.55, PI - 0.4, PI + 0.15],
            Kind::Hippo if l.speed > 1.6 => [0.0, PI, PI, 0.0],
            _ => [FRAC_PI_2, PI + FRAC_PI_2, 0.0, PI],
        };
        let bend = if matches!(k, Kind::Elephant | Kind::Rhino | Kind::Hippo) { 1.0 } else { 1.5 };
        for (i, late) in late.into_iter().enumerate() {
            let q = l.phase - late;
            // Bent while it swings forward.
            let lifted = q.cos().max(0.0) * wide * bend;
            t.turn[4 + i] = nod(-wide * q.sin() - 0.25 * lifted);
            t.turn[8 + i] = nod(lifted);
        }
        t.shift.y = -b.leg * (1.0 - wide.cos()) * 0.45;
        if runs {
            t.shift.y += 0.07 * b.leg * (l.phase + 0.6).sin();
            t.tip = 0.08 * (l.phase + 0.8).sin();
            t.turn[1] = look(if cat { 0.3 } else { 0.14 } - 0.1 * (l.phase + 0.8).sin());
        } else {
            t.turn[1] = look(0.045 * (2.0 * l.phase).sin() + if cat { 0.22 } else { 0.0 });
            t.side = 0.02 * l.phase.sin();
        }
    }
    // Hind and fore legs under the belly.
    let fold = |t: &mut Turns| {
        t.legs(6, -1.25, -1.25);
        t.legs(10, 2.55, 2.55);
        if hoofed || k == Kind::Elephant {
            t.legs(4, -1.2, -1.2);
            t.legs(8, 2.5, 2.5);
        } else {
            t.legs(4, -1.4, -1.4);
        }
    };
    match pose {
        Pose::Stand | Pose::OneLeg => {}
        Pose::Graze | Pose::Drink if k == Kind::Elephant => {
            // The trunk goes down, takes something, and brings it to the mouth.
            let q = (time * 0.9).rem_euclid(TAU);
            let up = if pose == Pose::Graze { ((q - 3.4) * 1.6).clamp(0.0, 1.0) * ((TAU - q) * 1.6).clamp(0.0, 1.0) } else { 0.0 };
            t.chain([16, 17, 18], [-0.12 - 0.5 * up, 0.05 + 1.3 * up, -0.5 + 1.9 * up]);
            t.turn[2] = nod(0.12);
        }
        Pose::Graze | Pose::Drink => {
            let [neck, middle, head] = bow(k);
            let chews = 0.05 * slow(5.0);
            t.chain([1, 16, 2], [neck, middle, head + chews]);
            t.turn[12] = nod(0.1 + 0.1 * slow(5.0));
            if long_neck {
                // Legs apart, or it does not get there.
                (t.turn[4], t.turn[5]) = (Quat::from_rotation_z(0.5) * nod(-0.25), Quat::from_rotation_z(-0.5) * nod(-0.25));
                t.tip = -0.12;
                t.shift.y = -0.12;
            } else if cat || ape {
                t.legs(4, 0.35, 0.35);
                t.legs(8, -0.7, -0.7);
                t.tip = -0.12;
                t.shift.y = -0.04;
            }
        }
        Pose::Browse if k == Kind::Elephant => {
            let pick = 0.25 * slow(1.3);
            t.chain([16, 17, 18], [-1.9 + pick, -0.55, -0.4 - pick]);
            t.turn[1] = nod(-0.12);
            t.turn[12] = nod(0.25);
        }
        Pose::Browse => {
            t.turn[1] = look(-0.12 + 0.05 * slow(1.7));
            t.turn[2] = nod(-0.35 + 0.12 * slow(2.3));
            t.turn[12] = nod(0.16 + 0.14 * slow(6.0));
        }
        Pose::Stoop => {
            t.chain([1, 16, 2], if long_neck { [1.05, 0.5, -0.75] } else { [0.4, 0.0, 0.1] });
            t.turn[2] = Quat::from_euler(EulerRot::YXZ, 0.3 * slow(0.8), if long_neck { -0.75 } else { 0.1 }, 0.0);
            if k == Kind::Elephant {
                // Its trunk over the moat, to ask.
                t.chain([16, 17, 18], [-0.95 + 0.1 * slow(1.1), -0.35, -0.5 + 0.35 * slow(2.0)]);
            }
        }
        Pose::Sit | Pose::Eat if cat => {
            t.rear(hip, 0.62, 0.33, -1.35, 2.3);
            t.legs(4, 0.6, 0.6);
            t.turn[1] = look(0.2);
            t.turn[2] = look(0.3);
            t.turn[3] = nod(-0.1) * sway(0.5 + 0.2 * slow(1.0));
            t.turn[13] = sway(0.7 + 0.3 * slow(1.0));
        }
        Pose::Sit | Pose::Eat if ape || k == Kind::Bear => {
            // Upright on the behind, the legs in front.
            let (tip, seat) = match k {
                Kind::Gorilla => (0.62, 0.3),
                Kind::Monkey => (0.85, 0.11),
                _ => (1.0, 0.36),
            };
            t.rear(hip, tip, seat, -1.5, 1.3);
            t.turn[1] = look(tip * 0.5);
            t.turn[2] = look(tip * 0.45);
            t.legs(4, tip - 0.5, tip - 0.5);
            t.legs(8, -0.5, -0.5);
            t.turn[3] = if k == Kind::Monkey { nod(0.6) * sway(0.4) } else { Quat::IDENTITY };
            if pose == Pose::Eat {
                let bite = slow(2.2).max(0.0);
                t.turn[4] = Quat::from_euler(EulerRot::YXZ, -0.3, tip - 0.9 - 0.3 * bite, 0.0);
                t.turn[8] = nod(-1.0 - 0.9 * bite);
                t.turn[12] = nod(0.18 * slow(7.0).max(0.0));
            }
        }
        Pose::Sit | Pose::Eat if k == Kind::Elephant => {
            let up = slow(1.1).max(0.0);
            t.chain([16, 17, 18], [-0.12 - 0.5 * up, 0.05 + 1.3 * up, -0.5 + 1.9 * up]);
        }
        Pose::Lie | Pose::Sit | Pose::Eat => {
            t.shift.y = -low;
            fold(t);
            if cat || ape {
                t.turn[1] = look(0.1);
                t.turn[3] = nod(-0.35) * sway(0.5 + 0.2 * slow(0.9));
                t.turn[13] = sway(0.4 + 0.3 * slow(0.9));
            }
            if pose == Pose::Eat {
                t.chain([1, 16, 2], if long_neck { [0.6, 0.2, 0.2] } else { [0.45, 0.0, 0.45 + 0.1 * slow(4.0)] });
            }
        }
        // An elephant and a giraffe sleep on their feet.
        Pose::Sleep if k == Kind::Elephant => {
            t.turn[1] = nod(0.14 + 0.02 * slow(0.6));
            t.chain([16, 17, 18], [0.0, 0.02, -0.5]);
            t.wings(14, 0.0, 0.3);
        }
        Pose::Sleep if long_neck => {
            // Folded up, the neck laid back over the flank.
            t.shift.y = -low;
            fold(t);
            t.turn[1] = Quat::from_euler(EulerRot::YXZ, 0.5, -0.35, 0.0);
            t.turn[16] = Quat::from_euler(EulerRot::YXZ, 1.4, 1.0, 0.0);
            t.turn[2] = nod(0.8);
        }
        Pose::Sleep if k == Kind::Zebra || k == Kind::Hippo || k == Kind::Rhino => {
            t.shift.y = -low;
            fold(t);
            t.turn[1] = nod(if k == Kind::Zebra { 0.9 } else { 0.22 } + 0.02 * slow(0.8));
            t.turn[2] = nod(if k == Kind::Zebra { 0.1 } else { 0.05 });
        }
        Pose::Sleep if k == Kind::Monkey => {
            t.rear(hip, 0.4, 0.1, -1.5, 1.9);
            t.legs(4, 0.0, 0.0);
            t.legs(8, -0.9, -0.9);
            t.turn[1] = nod(0.8);
            t.turn[2] = nod(0.5);
            t.turn[3] = nod(0.7) * sway(0.9);
        }
        Pose::Sleep | Pose::Down => {
            // On its side, breathing.
            t.over(FRAC_PI_2 - 0.12, high, thick + 0.012 * slow(1.4));
            t.legs(4, -0.4, -0.12);
            t.legs(8, 0.2, 0.35);
            t.legs(6, 0.3, 0.05);
            t.legs(10, 0.25, 0.4);
            t.turn[1] = nod(0.18);
            t.turn[2] = nod(0.1);
            t.turn[3] = nod(-0.1) * sway(0.05 * slow(0.5));
            t.turn[13] = sway(0.3 * (slow(0.4) * 4.0 - 3.0).max(0.0));
            if k == Kind::Elephant {
                t.chain([16, 17, 18], [-0.3, -0.2, -0.3]);
            }
        }
        Pose::Sprawl => {
            t.over(PI - 0.35, high, thick + 0.02 + 0.012 * slow(1.4));
            t.legs(4, -0.5, 0.25);
            t.legs(8, 1.1, 1.4);
            t.legs(6, 0.5, -0.1);
            t.legs(10, -0.5, 0.6);
            t.turn[1] = nod(-0.35);
            t.turn[2] = nod(-0.3);
            t.turn[12] = nod(0.18);
        }
        Pose::Rear | Pose::Box => {
            let sways = 0.04 * slow(1.6);
            t.rear(hip, if hoofed || k == Kind::Elephant { 0.75 } else { 1.22 } + sways, hip.y, 0.0, 0.0);
            t.turn[1] = look(0.55);
            t.turn[2] = look(0.5);
            t.legs(4, 0.5 + 0.2 * slow(2.0), 0.4 - 0.2 * slow(2.0));
            t.legs(8, -0.7, -0.6);
        }
        Pose::Call if k == Kind::Gorilla => {
            // Up, and both hands on the chest in turn.
            t.rear(hip, 0.95, hip.y * 0.92, -0.15, 0.3);
            let beat = (time * 17.0).sin();
            for (j, s) in [(4, 1.0), (5, -1.0)] {
                t.turn[j] = Quat::from_euler(EulerRot::YXZ, -0.35 * s, 0.2 - 0.22 * beat * s, 0.35 * s);
                t.turn[j + 4] = Quat::from_euler(EulerRot::YXZ, 0.0, -1.95 - 0.3 * beat * s, -0.5 * s);
            }
            t.turn[1] = look(0.2);
            t.turn[2] = nod(0.35);
            t.turn[12] = nod(0.4);
        }
        Pose::Call => match k {
            Kind::Elephant => {
                t.chain([16, 17, 18], [-1.75, -0.6, -0.55 + 0.15 * slow(9.0)]);
                t.turn[1] = nod(-0.18);
                t.turn[12] = nod(0.4);
                t.wings(14, 0.05, -0.55);
            }
            // The yawn.
            Kind::Hippo => {
                t.turn[1] = nod(-0.25);
                t.turn[2] = nod(-0.5);
                t.turn[12] = nod(1.25 + 0.05 * slow(3.0));
            }
            _ if cat => {
                t.turn[1] = nod(0.08);
                t.turn[2] = nod(-0.3);
                t.turn[12] = nod(0.62 + 0.05 * slow(11.0));
            }
            _ => {
                t.turn[1] = look(-0.12);
                t.turn[2] = nod(-0.2);
                t.turn[12] = nod(0.2 + 0.2 * slow(9.0).abs());
            }
        },
        Pose::Threat => {
            match k {
                Kind::Elephant => {
                    t.wings(14, 0.1, -0.75);
                    t.turn[1] = nod(-0.2 + 0.08 * slow(3.0));
                    t.chain([16, 17, 18], [-0.5, 0.9, 1.0]);
                }
                Kind::Hippo => {
                    t.turn[2] = nod(-0.3);
                    t.turn[12] = nod(0.95);
                }
                Kind::Rhino => {
                    t.turn[1] = nod(0.3 + 0.12 * slow(3.0));
                    t.turn[2] = nod(0.1);
                }
                _ if cat => {
                    // Low in the shoulders, ears back, teeth.
                    t.shift.y = -0.14;
                    t.legs(4, -0.5, -0.4);
                    t.legs(8, 0.75, 0.65);
                    t.legs(6, -0.45, -0.35);
                    t.legs(10, 0.7, 0.6);
                    t.turn[1] = look(0.25);
                    t.turn[12] = nod(0.4);
                    t.wings(14, 0.2, 0.9);
                    t.turn[13] = sway(0.9 * slow(7.0));
                }
                Kind::Gorilla => {
                    t.turn[1] = nod(0.1);
                    t.turn[12] = nod(0.45);
                }
                _ => {
                    t.turn[1] = nod(0.2 + 0.1 * slow(3.0));
                    t.turn[12] = nod(0.35);
                }
            }
            // One foot scrapes.
            if hoofed || k == Kind::Elephant {
                let q = slow(4.0);
                t.turn[4] = nod(0.3 * q - 0.1);
                t.turn[8] = nod(0.45 * q.max(0.0) + 0.1);
            }
        }
        Pose::Shower if k == Kind::Elephant => {
            let q = (time * 0.8).rem_euclid(TAU);
            // Down into the water, then over the head.
            let up = ((q - 1.6) * 1.4).clamp(0.0, 1.0) * ((5.9 - q) * 1.4).clamp(0.0, 1.0);
            let at = |low: f32, high: f32| low + (high - low) * up;
            t.chain([16, 17, 18], [at(-0.1, -2.35), at(0.05, -0.75), at(-0.5, -0.75)]);
            t.turn[1] = nod(at(0.08, -0.22));
            t.wings(14, 0.0, at(0.2, -0.35));
        }
        Pose::Swim => {
            // Level, with the nose out of the water and the legs rowing.
            for (i, late) in [0.0, PI, PI, 0.0].into_iter().enumerate() {
                let q = time * 3.0 - late;
                t.turn[4 + i] = nod(-0.4 * q.sin() - 0.3);
                t.turn[8 + i] = nod(0.8);
            }
            t.turn[1] = look(if k == Kind::Hippo { -0.25 } else { -0.3 });
        }
        Pose::Climb => {
            t.tip = 1.35;
            t.shift = Vec3::new(0.0, 0.0, 0.33);
            let q = l.phase * 1.4;
            for (i, late) in [0.0, PI, PI, 0.0].into_iter().enumerate() {
                let s = (q - late).sin();
                t.turn[4 + i] = nod(if i < 2 { -0.85 + 0.5 * s } else { -0.2 + 0.5 * s });
                t.turn[8 + i] = nod(if i < 2 { -0.25 - 0.4 * s } else { 0.7 - 0.5 * s });
            }
            t.turn[1] = nod(0.5);
            t.turn[3] = nod(0.5);
        }
        Pose::Hang => {
            // Hand over hand; the rope is where the feet would be.
            let q = l.phase * 1.4;
            t.tip = 1.1 + 0.12 * q.sin();
            t.shift = Vec3::new(0.0, -0.62, 0.33);
            t.side = 0.12 * q.cos();
            t.legs(4, t.tip - PI + 0.55 * q.sin(), t.tip - PI - 0.55 * q.sin());
            t.legs(6, 0.9 + 0.2 * q.sin(), 0.9 - 0.2 * q.sin());
            t.legs(10, 0.5, 0.6);
            t.turn[1] = nod(0.4);
            t.turn[2] = nod(0.3);
            t.turn[3] = nod(-0.6);
        }
        _ => {}
    }
}

fn kangaroo(l: &Look, m: &Model, t: &mut Turns, pose: Pose, time: f32) {
    let look = |down: f32| Quat::from_euler(EulerRot::YXZ, l.aside * 0.6, down + l.down * 0.5, 0.0);
    t.turn[1] = look(0.0);
    let flick = (time * 1.3).sin().max(0.0).powi(6) * 0.7;
    (t.turn[14], t.turn[15]) = (sway(flick), sway(-0.4 * flick));
    if l.speed > 0.05 {
        // In the air for half of each hop.
        let (s, c) = l.phase.sin_cos();
        let air = s.max(0.0);
        let far = (l.speed / 6.5).min(1.0);
        t.tip = -0.25 - 0.35 * far + 0.1 * c;
        t.shift.y = (0.18 + 0.5 * far) * air - 0.07 * (-s).max(0.0);
        // Stretched behind when it pushes off, forward before it lands.
        t.legs(6, 0.2 + 0.75 * c * air + 0.2 * air, 0.2 + 0.75 * c * air + 0.2 * air);
        t.legs(10, 0.25 - 0.9 * air * (0.5 + 0.5 * c), 0.25 - 0.9 * air * (0.5 + 0.5 * c));
        t.turn[3] = nod(0.3 + 0.35 * c);
        t.turn[13] = nod(-0.1 + 0.35 * s);
        t.turn[1] = look(-t.tip * 0.8);
        return;
    }
    let (_, thick, _) = trunk(l.kind);
    match pose {
        Pose::Graze | Pose::Drink | Pose::Eat => {
            // On all fours and the tail.
            t.rear(m.bones[6].1, -0.95, 0.56, 0.0, 0.0);
            t.legs(4, -0.75, -0.75);
            t.legs(8, 0.35, 0.35);
            t.turn[1] = look(0.35 + 0.05 * (time * 4.0).sin());
            t.turn[2] = nod(0.55);
            t.turn[3] = nod(-0.75);
            t.turn[13] = nod(-0.1);
        }
        Pose::Lie | Pose::Sleep | Pose::Down | Pose::Sit => {
            // On its side, like somebody in front of a television.
            t.over(1.35, 0.55, thick);
            t.tip = -0.85;
            t.legs(6, -0.1, 0.15);
            t.legs(10, 0.5, 0.35);
            t.turn[1] = nod(if pose == Pose::Lie { -0.3 } else { 0.35 });
            t.turn[3] = nod(-0.7);
        }
        Pose::Box | Pose::Rear | Pose::Threat => {
            // Up on toes and tail, fists going.
            t.tip = 0.22 + 0.06 * (time * 3.0).sin();
            t.shift.y = 0.16;
            t.turn[3] = nod(0.3);
            t.turn[13] = nod(-0.2);
            let q = (time * 7.0).sin();
            t.legs(4, -0.9 - 0.5 * q, -0.9 + 0.5 * q);
            t.legs(8, -0.2 + 0.4 * q, -0.2 - 0.4 * q);
            t.turn[1] = nod(-0.3);
        }
        // Scratches its chest.
        Pose::Stand if (time * 0.31).sin() > 0.8 => t.turn[4] = nod(0.5 + 0.35 * (time * 13.0).sin()),
        _ => {}
    }
}

fn bird(l: &Look, t: &mut Turns, pose: Pose, time: f32) {
    let k = l.kind;
    let look = |down: f32| Quat::from_euler(EulerRot::YXZ, l.aside * 0.8, down + l.down * 0.5, 0.0);
    t.turn[2] = look(0.0);
    let slow = |rate: f32| (time * rate).sin();
    if k == Kind::Penguin {
        t.hidden |= 1 << 1;
        t.wings(4, 0.25, 0.1);
        let wide = if l.speed > 0.03 { 0.22 } else { 0.0 };
        // From one foot to the other.
        t.side = wide * l.phase.sin();
        t.legs(6, -1.4 * wide * l.phase.cos(), 1.4 * wide * l.phase.cos());
        match pose {
            Pose::Swim | Pose::Sprawl => {
                // Flies under water, or slides on its belly.
                t.side = 0.0;
                t.tip = -1.45;
                t.shift = Vec3::new(0.0, if pose == Pose::Swim { 0.0 } else { 0.13 }, -0.3);
                t.legs(6, 1.3, 1.3);
                t.wings(4, 0.6 + if pose == Pose::Swim { 0.8 * slow(9.0) } else { 0.4 }, 0.3);
                t.turn[2] = nod(-1.2);
            }
            Pose::Call | Pose::Dance => {
                t.wings(4, 1.1 + 0.25 * slow(8.0), 0.1);
                t.turn[2] = nod(-0.85 + 0.12 * slow(10.0));
                t.tip = 0.12;
            }
            Pose::Eat | Pose::Browse => t.turn[2] = nod(-0.7 + 0.3 * slow(5.0)),
            Pose::Graze | Pose::Drink | Pose::Stoop => {
                t.tip = -0.45;
                t.turn[2] = nod(0.4);
            }
            Pose::Sleep => t.turn[2] = nod(0.55),
            Pose::Down | Pose::Lie => {
                t.tip = -1.4;
                t.shift = Vec3::new(0.0, 0.13, -0.3);
                t.legs(6, 1.3, 1.3);
                t.wings(4, 1.0, 0.0);
            }
            Pose::Threat => {
                t.wings(4, 0.9, 0.5);
                t.tip = -0.3;
            }
            _ => {}
        }
        return;
    }
    let ostrich = k == Kind::Ostrich;
    if l.speed > 0.04 {
        let wide = swing(k, l.speed) * 1.1;
        for (i, late) in [0.0, PI].into_iter().enumerate() {
            let q = l.phase - late;
            let lifted = q.cos().max(0.0) * wide * 1.6;
            t.turn[6 + i] = nod(-wide * q.sin() - 0.2 * lifted);
            // Its heel is where one looks for a knee, so it bends the other way.
            t.turn[10 + i] = nod(if ostrich { lifted * 0.4 } else { -lifted } - 0.15 * wide * q.sin());
        }
        // The head stays while the body goes on.
        t.turn[1] = nod(0.06 * (2.0 * l.phase).sin() + if l.speed > 3.0 { 0.25 } else { 0.0 });
    }
    match pose {
        Pose::Graze | Pose::Drink | Pose::Eat if ostrich => {
            let [neck, middle, head] = bow(k);
            t.chain([1, 16, 2], [neck + 0.05 * slow(3.0), middle, head + 0.2 * slow(3.0)]);
        }
        Pose::Graze | Pose::Drink | Pose::Eat => {
            // The bill upside down through the water.
            t.chain([1, 16, 17], [1.25, 1.0, -0.15]);
            t.turn[2] = Quat::from_euler(EulerRot::YXZ, 0.25 * slow(2.2), 0.25, 0.0);
        }
        Pose::OneLeg => {
            t.turn[7] = nod(0.35);
            t.turn[11] = nod(-2.45);
            t.side = 0.03;
        }
        Pose::Sleep if !ostrich => {
            t.turn[7] = nod(0.35);
            t.turn[11] = nod(-2.45);
            // The head back into the feathers.
            t.turn[1] = nod(-0.5);
            t.turn[16] = Quat::from_euler(EulerRot::YXZ, 0.25, -1.1, 0.0);
            t.turn[17] = nod(-1.35);
            t.turn[2] = nod(-0.3);
        }
        Pose::Sleep | Pose::Lie | Pose::Sit | Pose::Down => {
            // Down on folded legs.
            t.shift.y = if ostrich { -0.82 } else { -0.66 };
            t.legs(6, -1.25, -1.25);
            t.legs(10, 2.6, 2.6);
            if pose != Pose::Lie && pose != Pose::Sit {
                t.turn[1] = nod(if ostrich { 1.55 } else { 1.2 });
                t.turn[16] = nod(0.35);
            }
        }
        Pose::Dance if ostrich => {
            let q = slow(2.4);
            t.shift.y = -0.5;
            t.legs(6, -0.95, -0.95);
            t.legs(10, 1.75, 1.75);
            t.side = 0.16 * q;
            t.wings(4, 1.0 + 0.4 * q, 0.1);
            t.turn[5] = Quat::from_euler(EulerRot::YZX, -0.1, -1.0 + 0.4 * q, 0.0);
            t.turn[1] = Quat::from_rotation_z(-0.55 * q);
        }
        Pose::Dance | Pose::Call | Pose::Threat => {
            // Heads high, now left, now right; wings out.
            t.wings(4, 1.15 + 0.2 * slow(3.0), 0.0);
            t.turn[1] = nod(if ostrich && pose == Pose::Threat { 0.35 } else { -0.35 });
            t.turn[2] = sway(0.9 * slow(4.0).signum() * slow(4.0).abs().sqrt());
            t.turn[12] = nod(0.4 * slow(8.0).max(0.0));
        }
        _ => {}
    }
}

fn crocodile(l: &Look, t: &mut Turns, pose: Pose, time: f32) {
    let goes = l.speed > 0.04;
    let swims = pose == Pose::Swim;
    let step = if goes && !swims { 0.5 * l.phase.sin() } else { 0.0 };
    // Forward is towards the head on both sides.
    (t.turn[4], t.turn[5]) = (sway(-step), sway(-step));
    (t.turn[6], t.turn[7]) = (sway(step), sway(step));
    t.turn[1] = sway(l.aside * 0.5);
    let q = if goes { l.phase * if swims { 0.7 } else { 1.0 } } else { time * 0.4 };
    let wide = if swims {
        0.22
    } else if goes {
        0.14
    } else {
        0.03
    };
    t.turn[3] = sway(wide * q.sin());
    t.turn[13] = sway(2.0 * wide * (q - 1.0).sin() + if goes { 0.0 } else { 0.12 });
    match pose {
        Pose::Swim => {
            t.wings(4, 0.1, 1.2);
            t.wings(6, 0.1, 1.2);
        }
        Pose::Call | Pose::Threat | Pose::Eat => {
            t.turn[2] = nod(-0.48);
            t.turn[12] = nod(0.42 + if pose == Pose::Call { 0.02 } else { 0.25 } * (time * 6.0).sin());
        }
        Pose::Down => t.over(PI - 0.2, 0.3, 0.3),
        _ => {}
    }
    if !goes && !matches!(pose, Pose::Swim | Pose::Down) {
        // The belly on the ground, the feet beside it.
        t.shift.y = -0.07;
        t.wings(4, 0.3, 0.2);
        t.wings(6, 0.3, 0.4);
    }
}

fn tortoise(l: &Look, t: &mut Turns, pose: Pose, time: f32) {
    t.turn[1] = sway(l.aside * 0.6);
    if matches!(pose, Pose::Tuck | Pose::Sleep | Pose::Down | Pose::Threat) {
        // Nobody at home.
        t.hidden |= 0b1111 << 8 | 1 << 2 | 1 << 1 | 1 << 3;
        t.shift.y = -0.15;
        return;
    }
    if l.speed > 0.01 {
        for (i, late) in [0.0, PI, PI, 0.0].into_iter().enumerate() {
            let q = l.phase - late;
            t.turn[4 + i] = nod(-0.35 * q.sin());
            t.turn[8 + i] = nod(0.5 * q.cos().max(0.0));
        }
        t.side = 0.04 * l.phase.sin();
    }
    match pose {
        Pose::Graze | Pose::Eat | Pose::Drink => {
            t.turn[1] = nod(0.75);
            t.turn[2] = nod(0.1 + 0.12 * (time * 2.0).sin());
        }
        // Stretches, to be scratched.
        Pose::Browse | Pose::Call => t.turn[1] = nod(-0.6),
        _ => {}
    }
}

fn snake(l: &Look, t: &mut Turns, pose: Pose, time: f32) {
    let goes = l.speed > 0.01;
    for i in 1..=10 {
        let k = i as f32;
        t.turn[i] = match pose {
            // Rolled up, the middle tighter than the rest.
            Pose::Sleep | Pose::Lie | Pose::Sit | Pose::Threat | Pose::Call if !goes => sway(0.42 + 0.055 * k),
            _ => sway(0.55 * (l.phase + if goes { 0.0 } else { 0.2 * (time * 0.3).sin() } - 0.95 * k).cos()),
        };
    }
    // The tongue comes and goes.
    if (time * 1.9).sin() < 0.55 || pose == Pose::Sleep {
        t.hidden |= 1 << 12;
    } else {
        t.turn[12] = nod(0.4 * (time * 23.0).sin());
    }
    if matches!(pose, Pose::Threat | Pose::Call) {
        t.tip = 0.35;
        t.turn[1] = nod(-0.35) * t.turn[1];
        t.shift.y = 0.07;
    }
}

fn seal(l: &Look, t: &mut Turns, pose: Pose, time: f32) {
    let slow = |rate: f32| (time * rate).sin();
    let look = |down: f32| Quat::from_euler(EulerRot::YXZ, l.aside * 0.6, down + l.down * 0.5, 0.0);
    t.turn[1] = look(0.0);
    if l.speed > 0.05 && pose != Pose::Swim {
        // Like a caterpillar, but in a hurry.
        let (s, c) = l.phase.sin_cos();
        t.shift.y = 0.07 * s.max(0.0);
        t.tip = 0.12 * c;
        t.turn[1] = look(-0.18 * c);
        t.turn[3] = nod(0.22 * s);
        t.wings(4, 0.1 + 0.2 * s, 0.35 * c);
    }
    match pose {
        Pose::Swim => {
            let q = if l.speed > 0.2 { l.phase * 0.25 } else { time * 1.5 };
            t.tip = -0.08;
            t.turn[1] = look(if l.speed > 0.4 { 0.4 } else { -0.25 });
            t.turn[2] = nod(if l.speed > 0.4 { -0.4 } else { 0.1 });
            t.turn[3] = sway(0.3 * q.sin());
            t.wings(4, -0.2, 0.8);
        }
        Pose::Clap => {
            // Up on the belly, both flippers together in front.
            let beat = slow(8.0);
            t.tip = 0.4;
            t.shift.y = -0.02;
            t.turn[3] = nod(-0.42);
            for (j, s) in [(4, 1.0), (5, -1.0)] {
                t.turn[j] = Quat::from_euler(EulerRot::YZX, (-1.05 - 0.45 * beat) * s, 0.35 * s, 0.0);
            }
            t.turn[2] = nod(-0.25);
            t.turn[12] = nod(0.3 * slow(5.0).max(0.0));
        }
        Pose::Call | Pose::Threat => {
            t.tip = 0.22;
            t.turn[3] = nod(-0.25);
            t.turn[1] = nod(-0.15);
            t.turn[2] = nod(-0.3);
            t.turn[12] = nod(0.55 * slow(6.0).max(0.0));
        }
        Pose::Eat | Pose::Browse => {
            t.tip = 0.2;
            t.turn[3] = nod(-0.22);
            t.turn[2] = nod(-0.6 + 0.2 * slow(5.0));
            t.turn[12] = nod(0.4 * slow(5.0).max(0.0));
        }
        // Like a banana, both ends up.
        Pose::Lie | Pose::Sit => {
            t.turn[1] = look(-0.1);
            t.turn[3] = nod(-0.35);
            t.turn[6] = nod(-0.3 + 0.1 * slow(0.9));
            t.turn[7] = nod(-0.3 + 0.1 * slow(0.9));
        }
        Pose::Sleep | Pose::Sprawl | Pose::Down => {
            t.over(1.2, 0.3, 0.25);
            t.turn[1] = nod(0.45);
            t.wings(4, 0.4, 0.4);
        }
        _ => {}
    }
}

fn turns(l: &Look, m: &Model, pose: Pose, time: f32) -> Turns {
    let mut t = Turns { shift: Vec3::ZERO, tip: 0.0, side: 0.0, turn: [Quat::IDENTITY; JOINTS], hidden: 0 };
    match l.kind {
        k if k.is_bird() => bird(l, &mut t, pose, time),
        Kind::Kangaroo => kangaroo(l, m, &mut t, pose, time),
        Kind::Crocodile => crocodile(l, &mut t, pose, time),
        Kind::Tortoise => tortoise(l, &mut t, pose, time),
        Kind::Snake => snake(l, &mut t, pose, time),
        Kind::Seal => seal(l, &mut t, pose, time),
        _ => four_feet(l, m, &mut t, pose, time),
    }
    t
}

/// The joints of an animal as it is drawn. `time` runs on in seconds, for what moves without going anywhere.
pub fn joints(l: &Look, model: &Model, time: f32) -> Joints {
    // Not all in the same beat.
    let time = time + f32::from(l.coat) * 1.7 + l.size * 40.0;
    let mut t = turns(l, model, l.pose, time);
    if l.mix < 1.0 && l.was != l.pose {
        t = turns(l, model, l.was, time).to(t, l.mix);
    }
    let turn = Quat::from_euler(EulerRot::YXZ, l.yaw, -(l.pitch + t.tip), t.side);
    let at = l.at + Quat::from_rotation_y(l.yaw) * t.shift * l.size;
    let root = Affine3A::from_scale_rotation_translation(Vec3::splat(l.size), turn, at);
    let mut all = [root; JOINTS];
    let mut shown = [None; JOINTS];
    let place_of = |all: &[Affine3A; JOINTS], i: usize| {
        let (parent, place) = model.bones[i];
        // Seen from the parent, whose own place the bones' places still count from.
        let (from, base) = if i == 0 { (root, Vec3A::ZERO) } else { (all[parent], model.bones[parent].1) };
        from * Affine3A::from_rotation_translation(t.turn[i], Vec3::from(place - base))
    };
    // Trunks and long necks first: a head may hang on them although it has a smaller number.
    let rest = (0..model.bones.len()).filter(|i| *i != 1 && *i < 16);
    let second = model.bones.get(16).is_some_and(|b| b.0 != 2);
    let order = [0, 1].into_iter().chain(if second { 16..model.bones.len() } else { 0..0 });
    let order = order.chain(rest.filter(|i| *i != 0)).chain(if second { 0..0 } else { 16.min(model.bones.len())..model.bones.len() });
    for i in order {
        all[i] = place_of(&all, i);
        shown[i] = (t.hidden & 1 << i == 0).then_some(all[i]);
    }
    shown
}
