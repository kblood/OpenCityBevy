//! Long bodies that wind: snakes, eels, and with short legs lizards and crocodiles. The body follows its own head: each part comes
//! where the one before it was.

use crate::{
    beast::Beast,
    coat::{Coat, Region},
    pose::{Pose, Turns, nod, sway, tilt},
    shape::{Build, Feet, Model, Part, Ring, fine, ring, shade},
};
use glam::{Vec2, Vec3};
use std::f32::consts::{PI, TAU};

/// The joints of what [`Long::model`] makes: the trunk is one chain of [`joint::PIECES`] pieces.
pub mod joint {
    /// The middle piece, where the animal is.
    pub const BODY: usize = 0;
    /// Pieces of the body; the first five after [`BODY`] go forward to the neck, the next five back to the end of the tail.
    pub const PIECES: usize = 11;
    pub const HEAD: usize = 11;
    pub const JAW: usize = 12;
    /// Shown in [`crate::Pose::Display`].
    pub const HOOD: usize = 13;
    /// Front left, front right, hind left, hind right, if there are legs.
    pub const LEGS: usize = 14;
}
use joint::{BODY, HEAD, HOOD, JAW, LEGS, PIECES};

const HALF: usize = PIECES / 2;

/// The measures of a long animal, in metres for size 1. Start from a maker below and end with `..Long::snake(1.2)` or the like.
#[derive(Clone, Copy, Debug)]
pub struct Long {
    pub length: f32,
    /// How wide it is at its widest, and how high for its width.
    pub wide: f32,
    pub flat: f32,
    /// How thick the neck is, and the end of the tail, for the widest place.
    pub neck: f32,
    pub tail: f32,
    /// Where the widest place is, from the nose (0) to the end (1).
    pub belly: f32,
    /// Length, width and height.
    pub head: [f32; 3],
    /// How narrow the snout is for the head: 1 is as broad.
    pub snout: f32,
    /// Hip to ground, with 0 for none; they stand out to the sides.
    pub legs: f32,
    /// How thick a leg is.
    pub leg_thick: f32,
    /// Horny points along the back: their height.
    pub ridge: f32,
    /// The width of the hood a cobra spreads.
    pub hood: f32,
    /// How far it winds as it goes, in radians.
    pub winds: f32,
    pub coat: Coat,
}

impl Long {
    pub fn snake(length: f32) -> Long {
        let l = length;
        Long {
            length: l,
            wide: l * 0.042,
            flat: 0.85,
            neck: 0.55,
            tail: 0.12,
            belly: 0.45,
            head: [l * 0.055, l * 0.042, l * 0.026],
            snout: 0.55,
            legs: 0.0,
            leg_thick: 0.0,
            ridge: 0.0,
            hood: 0.0,
            winds: 0.85,
            coat: Coat::plain(0x6b6a3c, 0x7a7748, 0xb8ae7c),
        }
    }
    pub fn lizard(length: f32) -> Long {
        let l = length;
        Long {
            wide: l * 0.11,
            flat: 0.8,
            neck: 0.7,
            tail: 0.08,
            belly: 0.32,
            head: [l * 0.13, l * 0.09, l * 0.07],
            snout: 0.5,
            legs: l * 0.09,
            leg_thick: l * 0.026,
            winds: 0.42,
            coat: Coat::plain(0x5d8a3a, 0x6f9a48, 0xb4bd84),
            ..Long::snake(l)
        }
    }
    pub fn crocodile(length: f32) -> Long {
        let l = length;
        Long {
            wide: l * 0.15,
            flat: 0.72,
            neck: 0.72,
            tail: 0.1,
            belly: 0.36,
            head: [l * 0.2, l * 0.105, l * 0.062],
            snout: 0.6,
            legs: l * 0.085,
            leg_thick: l * 0.04,
            ridge: l * 0.014,
            winds: 0.3,
            coat: Coat::plain(0x4c5236, 0x5b6040, 0xb7ad84),
            ..Long::snake(l)
        }
    }

    /// Half the width and half the height at a place from nose (0) to end (1).
    fn thick(&self, t: f32) -> Vec2 {
        let b = self.belly;
        let k = if t < b {
            self.neck + (1.0 - self.neck) * (t / b * PI * 0.5).sin()
        } else {
            1.0 + (self.tail - 1.0) * ((t - b) / (1.0 - b)).powf(1.25)
        };
        Vec2::new(self.wide * k, self.wide * self.flat * k) * 0.5
    }

    /// Makes the shape. Do it once at the start and keep it.
    pub fn model(&self) -> Model {
        let s = self;
        let trunk = s.length - s.head[0];
        let piece = trunk / PIECES as f32;
        let high = s.wide * s.flat;
        let y = high * 0.5 + s.legs * 0.62;
        let crawls = s.legs > 0.0;
        let mut build =
            Build::of(if crawls { Feet::Sprawl } else { Feet::None }, s.length, s.wide, y + high * 0.5, s.legs.max(s.wide * 0.5));
        build.radius = s.wide * 0.6 + s.length * 0.03;
        build.middle = y;
        build.hit = s.length * 0.3;
        build.quick = 2.2 / (0.5 + s.length * 0.4);
        build.wades = true;
        build.shadow = Vec2::new(s.wide * if crawls { 1.0 } else { 1.6 }, s.length * 0.45);
        build.near = 8.0 + 7.0 * s.length;
        build.seen = (40.0 + 45.0 * s.length).min(180.0);

        // The front edge of piece k from the head on is this far before the middle.
        let edge = |k: usize| trunk * 0.5 - piece * k as f32;
        let mut m = Model::new(build, Vec3::new(0.0, y, 0.0));
        for i in 1..=HALF {
            m.joint(i - 1, Vec3::new(0.0, y, edge(HALF + 1 - i)));
        }
        for i in 1..=HALF {
            m.joint(if i == 1 { BODY } else { HALF + i - 1 }, Vec3::new(0.0, y, edge(HALF + i)));
        }
        let front = edge(0);
        let [hl, hw, hh] = s.head;
        let base = Vec3::new(0.0, y, front);
        m.joint(HALF, base);
        m.joint(HEAD, base + Vec3::new(0.0, -hh * 0.08, hl * 0.12));
        m.joint(HALF, base);
        // Shoulders and hips.
        let places = [(0.2, 1.0), (0.2, -1.0), (0.47, 1.0), (0.47, -1.0)];
        if crawls {
            for (t, x) in places {
                let z = front - trunk * t;
                let on = piece_at(trunk, piece, z);
                m.joint(on, Vec3::new(x * s.thick(t).x * 0.8, y, z));
            }
        }
        m.rig = crate::pose::Rig::Long(Rig { piece, trunk, winds: s.winds, crawls, high, y });

        let hide = s.coat.on(Region::Body(y - high * 0.5, y + high * 0.5));
        let grained = |rings: Vec<Ring>, near: bool| match s.coat.grain() {
            Some(step) => fine(&rings, step.max(piece * if near { 0.3 } else { 0.7 })),
            None => rings,
        };
        for near in [true, false] {
            let sides = if near { 8 } else { 4 };
            // From the head to the end: the joint of each piece.
            for k in 0..PIECES {
                let joint = if k <= HALF { HALF - k } else { k };
                let (a, b) = (k as f32 / PIECES as f32, (k as f32 + 1.0) / PIECES as f32);
                let at = |t: f32, over: f32| {
                    ring([0.0, y - (high * 0.5 - s.thick(t).y) * if crawls { 0.4 } else { 1.0 }, front - trunk * t + over], s.thick(t))
                };
                // They reach into each other, so that no gap opens in a bend.
                let rings = vec![at(a, piece * 0.16), at((a + b) / 2.0, 0.0), at(b, -piece * 0.16)];
                onto(&mut m, near, joint, |part| {
                    if k + 1 == PIECES || k == 0 {
                        part.loft(&grained(rings, near), sides, hide)
                    } else {
                        part.tube(&grained(rings, near), sides, hide)
                    }
                    if s.ridge > 0.0 {
                        for (j, t) in [0.25, 0.75].into_iter().enumerate().take(if near { 2 } else { 1 }) {
                            let t = a + (b - a) * t;
                            let top = Vec3::new(0.0, y + s.thick(t).y * if t > 0.5 { 0.85 } else { 0.95 }, front - trunk * t);
                            let r = s.ridge * if t < 0.1 { 0.6 } else { 1.0 };
                            let rows: &[f32] = if t > 0.62 { &[0.0] } else { &[0.45, -0.45] };
                            for x in rows {
                                let foot = top + Vec3::X * *x * s.thick(t).x;
                                part.bar(
                                    foot,
                                    [r * 0.5, r * 1.2],
                                    foot + Vec3::new(0.0, r, -r * 0.5 - 0.001 * j as f32),
                                    [r * 0.12, r * 0.3],
                                    shade(s.coat.over, 0.82),
                                );
                            }
                        }
                    }
                });
            }
            onto(&mut m, near, HEAD, |part| {
                let on = |t: f32, up: f32| base + Vec3::new(0.0, up * hh, t * hl);
                let head = s.coat.on(Region::Head);
                part.loft(
                    &[
                        ring(on(-0.12, 0.02), s.thick(0.0) * 0.95),
                        ring(on(0.2, 0.08), [hw * 0.5, hh * 0.46]),
                        ring(on(0.45, 0.06), [hw * 0.45, hh * 0.4]),
                        ring(on(0.72, 0.0), [hw * 0.5 * s.snout, hh * 0.27]),
                        ring(on(1.0, -0.02), [hw * 0.42 * s.snout, hh * 0.2]),
                    ],
                    if near { 6 } else { 4 },
                    head,
                );
                if near {
                    for x in [1.0, -1.0] {
                        let r = hh * 0.13;
                        let eye = on(0.36, 0.38) + Vec3::X * x * hw * 0.34;
                        part.bar(eye - Vec3::Z * r, [r, r], eye + Vec3::Z * r, [r, r], s.coat.eye);
                    }
                }
            });
            onto(&mut m, near, JAW, |part| {
                let on = |t: f32| base + Vec3::new(0.0, -hh * 0.32, t * hl);
                let inside = |_: Vec3, n: Vec3| if n.y > 0.5 { 0xb0605c } else { s.coat.under };
                part.bar(on(0.02), [hw * 0.4, hh * 0.16], on(0.96), [hw * 0.36 * s.snout, hh * 0.1], inside);
                if near && !crawls {
                    // The tongue shows a little.
                    part.bar(
                        on(0.9) + Vec3::Y * hh * 0.14,
                        [hw * 0.05, hh * 0.02],
                        on(1.35) + Vec3::Y * hh * 0.14,
                        [hw * 0.05, hh * 0.02],
                        0x4a1f24,
                    );
                }
            });
            if s.hood > 0.0 {
                onto(&mut m, near, HOOD, |part| {
                    let r = s.hood * 0.5;
                    part.loft(
                        &[
                            ring(base - Vec3::Z * piece * 1.6, [s.thick(0.1).x, high * 0.3]),
                            ring(base - Vec3::Z * piece * 0.7, [r, high * 0.22]),
                            ring(base + Vec3::Z * hl * 0.1, [r * 0.5, high * 0.25]),
                        ],
                        6,
                        hide,
                    );
                });
            }
            if crawls {
                for (i, (_, x)) in places.into_iter().enumerate() {
                    let from = m.joints[LEGS + i].place;
                    onto(&mut m, near, LEGS + i, |part| {
                        let r = s.leg_thick * 0.5;
                        let back = if i < 2 { -0.25 } else { 0.35 };
                        let elbow = from + Vec3::new(x * s.legs * 0.85, s.legs * 0.1, back * s.legs);
                        let foot = Vec3::new(elbow.x + x * s.legs * 0.25, 0.0, elbow.z + s.legs * 0.25);
                        part.bar(from, [r * 1.3; 2], elbow, [r; 2], s.coat.on(Region::Thigh));
                        part.bar(elbow + Vec3::Y * r, [r; 2], foot + Vec3::Y * r * 0.5, [r * 0.8; 2], s.coat.on(Region::Leg));
                        part.bar(
                            foot + Vec3::new(0.0, r * 0.4, -r),
                            [r * 0.8, r * 0.4],
                            foot + Vec3::new(x * r, r * 0.35, r * 3.0),
                            [r * 1.7, r * 0.3],
                            s.coat.on(Region::Leg),
                        );
                    });
                }
            }
        }
        m
    }
}

/// The joint of the piece that a place along the body is on.
fn piece_at(trunk: f32, piece: f32, z: f32) -> usize {
    let k = (((trunk * 0.5 - z) / piece) as usize).min(PIECES - 1);
    if k <= HALF { HALF - k } else { k }
}

fn onto(m: &mut Model, near: bool, joint: usize, draw: impl FnOnce(&mut Part)) {
    if near { m.near(joint, draw) } else { m.far(joint, draw) }
}

#[derive(Clone, Debug)]
pub(crate) struct Rig {
    piece: f32,
    trunk: f32,
    winds: f32,
    crawls: bool,
    high: f32,
    y: f32,
}

pub(crate) fn pose(r: &Rig, m: &Model, b: &Beast, pose: Pose, time: f32, t: &mut Turns) {
    if pose != Pose::Display {
        t.hide(HOOD);
    }
    let speed = b.pace / b.size;
    let goes = crate::luck::soft(0.02, 0.25, speed);
    // The way each piece points: the same wave that the ones before it went through.
    let wave = m.build.stride(speed);
    let mut wide = if r.crawls { r.winds * goes } else { r.winds * (0.55 + 0.45 * goes) };
    let mut round = b.phase;
    if pose == Pose::Swim {
        (wide, round) = (r.winds * 1.2, b.phase + time * 4.0);
        // The back just out of the water.
        t.shift.y = -r.y - r.high * 0.35;
    }
    let heading = |k: usize| {
        // From the nose (0) to the end; the trunk of a lizard is stiffer than its tail.
        let ahead = r.trunk * 0.5 - r.piece * (k as f32 + 0.5);
        let loose = if r.crawls { 0.35 + 1.1 * (k as f32 / PIECES as f32) } else { 1.0 };
        wide * loose * (round + TAU * ahead / wave).sin()
    };
    match pose {
        Pose::Coil if !r.crawls => {
            // Rolled up from the tail inward, the head in the middle and a little raised.
            for i in 1..=HALF {
                t.set(i, sway(0.75 + 0.13 * i as f32));
                t.set(HALF + i, sway(0.05 * i as f32 - 0.72));
            }
            t.set(HALF - 1, sway(1.1) * nod(-0.3));
            t.set(HALF, sway(0.8) * nod(-0.2));
            t.set(HEAD, sway(b.look * 0.5) * nod(0.45));
        }
        Pose::Limp => {
            t.set(BODY, tilt(PI));
            t.shift.y = r.high * 0.5 - r.y;
            for i in 1..PIECES {
                t.set(i, sway(if i % 3 == 0 { 0.2 } else { -0.09 }));
            }
            if r.crawls {
                (0..4).for_each(|i| t.set(LEGS + i, tilt(if i % 2 == 0 { -0.7 } else { 0.7 })));
            }
        }
        _ => {
            t.set(BODY, sway(heading(HALF)));
            t.shift.x = -wide * wave / TAU * (round).cos() * if r.crawls { 0.35 } else { 1.0 };
            for i in 1..=HALF {
                t.set(i, sway(heading(HALF - i) - heading(HALF + 1 - i)));
                // Behind, a piece hangs on the one before it.
                t.set(HALF + i, sway(heading(HALF + i) - heading(HALF + i - 1)));
            }
            // The head looks where it goes.
            t.set(HEAD, sway(b.look * 0.7 - heading(0) * 0.8));
            if pose == Pose::Display && !r.crawls {
                for (i, a) in [(HALF - 2, -0.55), (HALF - 1, -0.6), (HALF, -0.25)] {
                    t.more(i, nod(a));
                }
                t.set(HEAD, sway(b.look * 0.7 + 0.12 * (time * 1.7).sin()) * nod(1.3));
            }
            if r.crawls {
                let still = matches!(pose, Pose::Lie | Pose::Sleep | Pose::Coil) || goes < 0.05 && pose != Pose::Swim;
                if still {
                    // The belly on the ground.
                    t.shift.y = r.high * 0.5 - r.y;
                }
                for i in 0..4 {
                    let x = if i % 2 == 0 { 1.0 } else { -1.0 };
                    if pose == Pose::Swim {
                        t.set(LEGS + i, sway(x * 1.2));
                        continue;
                    }
                    // Crosswise. A left leg goes forward by a turn to the right.
                    let q = b.phase + if i == 0 || i == 3 { 0.0 } else { PI };
                    let lift = if still { 0.45 } else { 0.35 * q.cos().max(0.0) * goes };
                    t.set(LEGS + i, sway(-x * 0.6 * goes * q.sin()) * tilt(x * lift));
                }
            }
        }
    }
    if matches!(pose, Pose::Call | Pose::Display) {
        t.set(JAW, nod(0.5 + 0.06 * (time * 5.0).sin()));
        if pose == Pose::Call || r.crawls {
            t.more(HEAD, nod(-0.35));
        }
    }
}
