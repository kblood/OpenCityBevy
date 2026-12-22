//! Fish, sharks, dolphins and whales, and rays.

use crate::{
    beast::Beast,
    coat::{Coat, Region},
    pose::{Pose, Turns, nod, sway, tilt},
    shape::{Build, Feet, Model, Paint, Part, Ring, fine, ring, shade},
};
use glam::{EulerRot, Quat, Vec2, Vec3};
use std::f32::consts::PI;

/// The joints of what [`Fish::model`] makes.
pub mod joint {
    /// The front half. A fin on the back, a rider's place.
    pub const BODY: usize = 0;
    pub const MIDDLE: usize = 1;
    pub const REAR: usize = 2;
    pub const TAIL: usize = 3;
    /// Left and right; of a ray the inner half of its wings.
    pub const FINS: usize = 4;
    /// The outer half of a ray's wings.
    pub const TIPS: usize = 6;
    pub const JAW: usize = 8;
}
use joint::{BODY, FINS, JAW, MIDDLE, REAR, TAIL, TIPS};

/// The measures of something that swims, in metres for size 1. Start from a maker below and end with `..Fish::fish(0.4)` or the
/// like.
#[derive(Clone, Copy, Debug)]
pub struct Fish {
    /// Nose to the root of the tail fin.
    pub length: f32,
    /// Height and width of the trunk.
    pub deep: f32,
    pub wide: f32,
    /// Where it is deepest, from the nose (0) to the tail (1).
    pub belly: f32,
    /// How blunt the nose is: 0 is a point.
    pub blunt: f32,
    /// The length of a beak in front of the nose, as dolphins have; 0 for none.
    pub beak: f32,
    /// Length and height of the tail fin, and how deep it is forked (0 to 1).
    pub tail: [f32; 2],
    pub fork: f32,
    /// The fin on the back: where it begins (0 to 1), its length and height; and whether it stands up like a sail or a sickle.
    pub back_fin: [f32; 3],
    pub sickle: bool,
    /// Length and width of the fins at the sides.
    pub side_fins: [f32; 2],
    /// Beats its tail up and down (dolphins, whales, seals).
    pub mammal: bool,
    /// The span of a ray's wings; 0 for other fish.
    pub span: f32,
    pub coat: Coat,
}

impl Fish {
    #[allow(clippy::self_named_constructors)]
    pub fn fish(length: f32) -> Fish {
        let l = length;
        Fish {
            length: l,
            deep: l * 0.32,
            wide: l * 0.17,
            belly: 0.38,
            blunt: 0.3,
            beak: 0.0,
            tail: [l * 0.22, l * 0.3],
            fork: 0.5,
            back_fin: [0.32, l * 0.4, l * 0.1],
            sickle: false,
            side_fins: [l * 0.16, l * 0.1],
            mammal: false,
            span: 0.0,
            coat: Coat::plain(0x5a7a86, 0x9db3b8, 0xdcdfd8),
        }
    }
    pub fn shark(length: f32) -> Fish {
        let l = length;
        Fish {
            deep: l * 0.19,
            wide: l * 0.17,
            belly: 0.36,
            blunt: 0.25,
            tail: [l * 0.2, l * 0.3],
            fork: 0.75,
            back_fin: [0.38, l * 0.14, l * 0.13],
            sickle: true,
            side_fins: [l * 0.22, l * 0.1],
            coat: Coat::plain(0x5d6a74, 0x73808a, 0xd9dcda),
            ..Fish::fish(l)
        }
    }
    pub fn dolphin(length: f32) -> Fish {
        let l = length;
        Fish {
            deep: l * 0.22,
            wide: l * 0.19,
            belly: 0.38,
            blunt: 0.5,
            beak: l * 0.07,
            tail: [l * 0.12, l * 0.28],
            fork: 0.45,
            back_fin: [0.46, l * 0.13, l * 0.11],
            sickle: true,
            side_fins: [l * 0.17, l * 0.075],
            mammal: true,
            coat: Coat::plain(0x55626e, 0x7b8993, 0xd8dcda),
            ..Fish::fish(l)
        }
    }
    /// `span` from tip to tip.
    pub fn ray(span: f32) -> Fish {
        let s = span;
        Fish {
            deep: s * 0.12,
            wide: s * 0.24,
            belly: 0.4,
            blunt: 0.7,
            tail: [s * 0.55, s * 0.02],
            fork: 0.0,
            back_fin: [0.0, 0.0, 0.0],
            side_fins: [0.0, 0.0],
            span: s,
            coat: Coat::plain(0x2f3a44, 0x36424c, 0xd5d6d0),
            ..Fish::fish(s * 0.55)
        }
    }

    fn thick(&self, t: f32) -> Vec2 {
        let k = if t < self.belly {
            let u = t / self.belly;
            self.blunt * 0.5 + (1.0 - self.blunt * 0.5) * (u * (2.0 - u)).max(0.0).sqrt()
        } else {
            let u = (t - self.belly) / (1.0 - self.belly);
            1.0 - 0.8 * u * u * (1.6 - 0.6 * u)
        };
        Vec2::new(self.wide * k, self.deep * k) * 0.5
    }

    /// Makes the shape; `at` is the middle of the body. Do it once at the start and keep it.
    pub fn model(&self) -> Model {
        let s = self;
        let l = s.length;
        let mut build = Build::of(Feet::None, l + s.tail[0], s.wide, s.deep, s.wide);
        build.radius = s.wide * 0.5 + l * 0.05;
        build.middle = 0.0;
        build.hit = (l * 0.35).max(s.span * 0.3) + 0.05;
        build.near = 7.0 + 9.0 * l.max(s.span * 0.7);
        build.seen = (30.0 + 60.0 * l.max(s.span * 0.7)).min(220.0);
        build.shadow = Vec2::ZERO;
        let z = |t: f32| l * (0.5 - t);
        let mut m = Model::new(build, Vec3::ZERO);
        let ray = s.span > 0.0;
        m.joint(BODY, [0.0, 0.0, z(0.45)]);
        m.joint(MIDDLE, [0.0, 0.0, z(0.72)]);
        m.joint(REAR, [0.0, 0.0, z(0.97)]);
        let fin = s.thick(0.34);
        for x in [1.0, -1.0] {
            m.joint(BODY, [x * fin.x * 0.85, if ray { 0.0 } else { -fin.y * 0.35 }, z(0.34)]);
        }
        for (i, x) in [1.0, -1.0].into_iter().enumerate() {
            m.joint(FINS + i, [x * s.span * 0.3, 0.0, z(0.42)]);
        }
        m.joint(BODY, [0.0, -s.thick(0.12).y * 0.3, z(0.2)]);
        m.rig = crate::pose::Rig::Fish(Rig { mammal: s.mammal, ray, small: l < 0.8 });

        let hide = s.coat.on(Region::Body(-s.deep * 0.5, s.deep * 0.5));
        let grained = |rings: Vec<Ring>, near: bool| match s.coat.grain() {
            Some(step) => fine(&rings, (if near { step } else { step * 1.8 }).max(l * 0.02)),
            None => rings,
        };
        for near in [true, false] {
            let sides = if near && l > 0.25 { 8 } else { 4 };
            let run = |ts: &[f32]| -> Vec<Ring> { ts.iter().map(|t| ring([0.0, 0.0, z(*t)], s.thick(*t))).collect() };
            let (a, b, c): (&[f32], &[f32], &[f32]) = if near {
                (&[0.0, 0.08, 0.22, 0.38, 0.48], &[0.42, 0.58, 0.74], &[0.7, 0.85, 1.0])
            } else {
                (&[0.0, 0.2, 0.48], &[0.42, 0.74], &[0.7, 1.0])
            };
            onto(&mut m, near, BODY, |part| {
                part.loft(&grained(run(a), near), sides, hide);
                if s.beak > 0.0 {
                    let (r, y) = (s.thick(0.0) * 0.8, -s.thick(0.0).y * 0.35);
                    part.bar([0.0, y, z(0.05)], [r.x, r.y * 0.7], [0.0, y * 1.3, z(0.0) + s.beak], [r.x * 0.45, r.y * 0.35], hide);
                }
                if near {
                    let t = if ray { 0.1 } else { 0.13 };
                    let r = (l * 0.02).max(0.004);
                    for x in [1.0, -1.0] {
                        let eye = Vec3::new(x * s.thick(t).x * 0.97, s.thick(t).y * 0.25, z(t));
                        part.bar(eye - Vec3::Z * r, [r * 0.6, r], eye + Vec3::Z * r, [r * 0.6, r], s.coat.eye);
                    }
                }
            });
            onto(&mut m, near, MIDDLE, |part| part.tube(&grained(run(b), near), sides, hide));
            onto(&mut m, near, REAR, |part| part.loft(&grained(run(c), near), sides, hide));
            let dark = shade(s.coat.over, 0.85);
            let thin = l * 0.008;
            // The fin on the back sits on the joint under it.
            let [from, long, tall] = s.back_fin;
            if tall > 0.0 {
                let mid = from + long / l * 0.5;
                let joint = if mid < 0.45 {
                    BODY
                } else if mid < 0.72 {
                    MIDDLE
                } else {
                    REAR
                };
                let on = |t: f32| Vec3::new(0.0, s.thick(t).y * 0.9, z(t));
                let (a, d) = (on(from), on(from + long / l));
                let (b, c) = if s.sickle {
                    (a + Vec3::new(0.0, tall, -long * 0.75), a + Vec3::new(0.0, tall * 0.96, -long * 0.95))
                } else {
                    (a + Vec3::new(0.0, tall, -long * 0.25), d + Vec3::new(0.0, tall * 0.55, 0.0))
                };
                onto(&mut m, near, joint, |part| blade(part, [a, b, c, d], Vec3::X * thin, dark));
            }
            onto(&mut m, near, TAIL, |part| {
                let [long, high] = s.tail;
                let root = Vec3::new(0.0, 0.0, z(0.96));
                if ray {
                    part.bar(root, [s.wide * 0.09; 2], root - Vec3::Z * long, [s.wide * 0.02; 2], dark);
                    return;
                }
                let up = if s.mammal { Vec3::X } else { Vec3::Y };
                let side = if s.mammal { Vec3::Y } else { Vec3::X } * thin;
                for x in [1.0, -1.0] {
                    // The upper half of a shark's is the longer one.
                    let tall = high * 0.5 * if s.sickle && !s.mammal && x < 0.0 { 0.65 } else { 1.0 };
                    let r = up * x * s.thick(1.0).y * 0.8;
                    let tip = root + up * x * tall - Vec3::Z * long;
                    blade(part, [root + r, tip + Vec3::Z * long * 0.24, tip, root - Vec3::Z * long * (1.0 - s.fork * 0.75)], side, dark);
                }
            });
            for (i, x) in [1.0, -1.0].into_iter().enumerate() {
                let root = m.joints[FINS + i].place;
                if ray {
                    let half = s.span * 0.5;
                    let wing = |at: Vec3, n: Vec3| Paint::at(&hide, at, n);
                    let (r, elbow) = (s.deep * 0.16, m.joints[TIPS + i].place);
                    onto(&mut m, near, FINS + i, |part| {
                        let inside = root - Vec3::X * x * s.wide * 0.2;
                        wedge(
                            part,
                            [
                                inside + Vec3::Z * l * 0.3,
                                elbow + Vec3::Z * l * 0.16,
                                elbow - Vec3::Z * l * 0.24,
                                inside - Vec3::Z * l * 0.46,
                            ],
                            [r, r * 0.6],
                            x,
                            wing,
                        );
                    });
                    onto(&mut m, near, TIPS + i, |part| {
                        let tip = Vec3::new(x * half, 0.0, elbow.z - l * 0.14);
                        wedge(
                            part,
                            [elbow + Vec3::Z * l * 0.16, tip, tip - Vec3::Z * l * 0.05, elbow - Vec3::Z * l * 0.24],
                            [r * 0.6, r * 0.12],
                            x,
                            wing,
                        );
                    });
                } else {
                    onto(&mut m, near, FINS + i, |part| {
                        let [long, wide] = s.side_fins;
                        let out = root + Vec3::new(x * long * 0.8, -long * 0.3, -long * 0.55);
                        blade(
                            part,
                            [
                                root + Vec3::Z * wide * 0.5,
                                out + Vec3::Z * wide * 0.2,
                                out - Vec3::Z * wide * 0.2,
                                root - Vec3::Z * wide * 0.5,
                            ],
                            Vec3::Y * thin,
                            dark,
                        );
                    });
                }
            }
            onto(&mut m, near, JAW, |part| {
                if near && !ray {
                    let (a, b) = (s.thick(0.2), s.thick(0.03));
                    let under = |_: Vec3, n: Vec3| if n.y > 0.5 { 0x9a5a56 } else { s.coat.under };
                    part.bar(
                        [0.0, -a.y * 0.62, z(0.2)],
                        [a.x * 0.6, a.y * 0.3],
                        [0.0, -b.y * 0.55, z(0.02)],
                        [b.x * 0.7, b.y * 0.3],
                        under,
                    );
                }
            });
        }
        m
    }
}

/// A thin plate of four corners, seen from both sides and with a thickness.
fn blade(part: &mut Part, c: [Vec3; 4], half: Vec3, colour: u32) {
    let n = (c[2] - c[0]).cross(c[3] - c[1]);
    let half = if n.dot(half) < 0.0 { -half } else { half };
    let (a, b) = (c.map(|p| p + half), c.map(|p| p - half));
    part.face(a, colour);
    part.face([b[3], b[2], b[1], b[0]], colour);
    for k in 0..4 {
        let next = (k + 1) % 4;
        part.face([b[k], b[next], a[next], a[k]], colour);
    }
}

/// A flat wing, thinner outside than inside: front inside, front outside, back outside, back inside.
fn wedge(part: &mut Part, c: [Vec3; 4], [inner, outer]: [f32; 2], x: f32, paint: impl Fn(Vec3, Vec3) -> u32) {
    let half = [inner, outer, outer, inner];
    let at = |up: f32| [0, 1, 2, 3].map(|k| c[k] + Vec3::Y * half[k] * up);
    let (a, b) = (at(1.0), at(-1.0));
    let mut one = |f: [Vec3; 4]| if x > 0.0 { part.face(f, &paint) } else { part.face([f[3], f[2], f[1], f[0]], &paint) };
    one(a);
    one([b[3], b[2], b[1], b[0]]);
    for k in 0..4 {
        let next = (k + 1) % 4;
        one([b[k], b[next], a[next], a[k]]);
    }
}

fn onto(m: &mut Model, near: bool, joint: usize, draw: impl FnOnce(&mut Part)) {
    if near { m.near(joint, draw) } else { m.far(joint, draw) }
}

#[derive(Clone, Debug)]
pub(crate) struct Rig {
    mammal: bool,
    ray: bool,
    small: bool,
}

pub(crate) fn pose(r: &Rig, b: &Beast, pose: Pose, time: f32, t: &mut Turns) {
    // A little even when it stands in the water.
    let p = b.phase + time;
    let much = if pose == Pose::Limp { 0.15 } else { 1.0 };
    let fins = |t: &mut Turns, left: usize, up: f32, back: f32| {
        for (i, s) in [1.0, -1.0].into_iter().enumerate() {
            t.set(left + i, Quat::from_euler(EulerRot::YZX, back * s, up * s, 0.0));
        }
    };
    if r.ray {
        let q = p * 0.6;
        fins(t, FINS, 0.34 * much * q.sin(), 0.0);
        fins(t, TIPS, 0.55 * much * (q - 0.9).sin(), 0.0);
        t.set(REAR, nod(0.06 * q.sin()));
        t.set(TAIL, sway(0.12 * (q * 0.7).sin()));
    } else {
        let bend = if r.mammal { nod } else { sway };
        let k = much * if r.small { 1.25 } else { 1.0 };
        t.set(BODY, bend(-0.07 * k * (p + 0.9).sin()));
        t.set(MIDDLE, bend(0.14 * k * p.sin()));
        t.set(REAR, bend(0.24 * k * (p - 0.7).sin()));
        t.set(TAIL, bend(0.42 * k * (p - 1.5).sin()));
        fins(t, FINS, 0.18 * (time * if r.small { 7.0 } else { 1.7 }).sin(), 0.1);
    }
    match pose {
        // Belly up until it comes to itself again.
        Pose::Limp => t.more(BODY, tilt(PI)),
        Pose::Call | Pose::Graze => t.set(JAW, nod(0.28 + 0.2 * (time * 5.0).sin())),
        _ => {}
    }
}
