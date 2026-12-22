//! Birds from their measures, and how they stand, peck, walk, fly, glide, soar, dive and swim.

use crate::{
    beast::{Beast, stride},
    luck::{soft, turn},
    pose::{Pose, Turns, nod, sway, tilt},
    shape::{Build, Feet, Model, Part, ring, shade},
};
use glam::{EulerRot, Quat, Vec2, Vec3};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// The joints of what [`Bird::model`] makes.
pub mod joint {
    pub const BODY: usize = 0;
    pub const NECK: usize = 1;
    pub const NECK_TOP: usize = 2;
    pub const HEAD: usize = 3;
    /// The lower half of the beak.
    pub const JAW: usize = 4;
    /// The arm, left and right, and the hand with the long feathers.
    pub const WING: usize = 5;
    pub const TIP: usize = 7;
    /// Both wings folded to the body, shown when the others are not.
    pub const FOLDED: usize = 9;
    pub const TAIL: usize = 10;
    pub const UPPER: usize = 11;
    pub const LOWER: usize = 13;
    pub const FOOT: usize = 15;
    /// The spread tail of a peacock, shown in [`crate::Pose::Display`].
    pub const FAN: usize = 17;
}
use joint::{BODY, FAN, FOLDED, FOOT, HEAD, JAW, LOWER, NECK, NECK_TOP, TAIL, TIP, UPPER, WING};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum Beak {
    /// Short or long and straight (songbirds, herons, storks).
    #[default]
    Point,
    /// Bent down at the end (birds of prey, parrots, flamingos).
    Hook,
    /// Broad and flat (ducks, geese, swans).
    Flat,
    /// Long with a pouch (pelicans).
    Pouch,
}

/// The colours of a bird.
#[derive(Clone, Copy, Debug)]
pub struct Plumage {
    pub back: u32,
    pub side: u32,
    pub belly: u32,
    pub neck: u32,
    pub head: u32,
    pub wing: u32,
    /// The long feathers at the end of the wing.
    pub tip: u32,
    pub tail: u32,
    pub beak: u32,
    pub legs: u32,
    pub crest: u32,
    pub eye: u32,
}
impl Plumage {
    /// One colour above and one below; everything else follows from them.
    pub fn plain(back: u32, belly: u32) -> Plumage {
        Plumage {
            back,
            side: shade(back, 0.95),
            belly,
            neck: back,
            head: back,
            wing: shade(back, 0.9),
            tip: shade(back, 0.55),
            tail: shade(back, 0.75),
            beak: 0xc99a4a,
            legs: 0xb8863e,
            crest: 0xb3261e,
            eye: 0x14100e,
        }
    }
}

/// The measures of a bird, in metres for size 1. Start from one of the makers below and change what differs; always end with
/// `..Bird::songbird(0.2)` or the like, as fields may be added.
#[derive(Clone, Copy, Debug)]
pub struct Bird {
    /// Length, width and depth of the trunk without neck and tail.
    pub body: [f32; 3],
    /// How upright the trunk is held on the ground: 0 like a duck, 0.6 like a dove, 1.3 like a penguin.
    pub lean: f32,
    /// Ground to hip, and how thick a leg is.
    pub legs: [f32; 2],
    /// The feet's length; webbed ones are broad.
    pub foot: f32,
    pub webbed: bool,
    /// Length, thickness at the root and at the top; how far over level it is held on the ground.
    pub neck: [f32; 3],
    pub neck_up: f32,
    /// Length without the beak, and width.
    pub head: [f32; 2],
    pub beak: Beak,
    /// Length and thickness.
    pub beak_size: [f32; 2],
    /// Tip to tip, and the depth of the wing from front to back.
    pub wings: [f32; 2],
    /// Length, width at the end, and how far over the trunk's line it is held.
    pub tail: [f32; 3],
    /// A comb or a tuft on the head: its height.
    pub crest: f32,
    /// How far the spread tail reaches (peacock); 0 for none.
    pub fan: f32,
    /// Hops with both feet together.
    pub hops: bool,
    pub plumage: Plumage,
}

impl Bird {
    /// Sparrows, doves, crows, jays: `long` is the trunk.
    pub fn songbird(long: f32) -> Bird {
        let l = long;
        Bird {
            body: [l, l * 0.56, l * 0.6],
            lean: 0.45,
            legs: [l * 0.5, l * 0.05],
            foot: l * 0.24,
            webbed: false,
            neck: [l * 0.2, l * 0.42, l * 0.36],
            neck_up: 1.0,
            head: [l * 0.38, l * 0.34],
            beak: Beak::Point,
            beak_size: [l * 0.2, l * 0.1],
            wings: [l * 3.4, l * 0.8],
            tail: [l * 0.62, l * 0.34, 0.0],
            crest: 0.0,
            fan: 0.0,
            hops: true,
            plumage: Plumage::plain(0x6e5a44, 0xb9a88c),
        }
    }
    /// Ducks, geese, swans.
    pub fn waterfowl(long: f32) -> Bird {
        let l = long;
        Bird {
            body: [l, l * 0.52, l * 0.46],
            lean: 0.1,
            legs: [l * 0.36, l * 0.06],
            foot: l * 0.24,
            webbed: true,
            neck: [l * 0.42, l * 0.26, l * 0.18],
            neck_up: 1.25,
            head: [l * 0.3, l * 0.21],
            beak: Beak::Flat,
            beak_size: [l * 0.2, l * 0.12],
            wings: [l * 2.5, l * 0.5],
            tail: [l * 0.26, l * 0.2, 0.35],
            hops: false,
            plumage: Plumage { beak: 0xd2952c, legs: 0xc9702a, ..Plumage::plain(0x7a6a56, 0xb5a78e) },
            ..Bird::songbird(l)
        }
    }
    /// Hens, turkeys, pheasants, peacocks.
    pub fn fowl(long: f32) -> Bird {
        let l = long;
        Bird {
            body: [l, l * 0.66, l * 0.72],
            lean: 0.25,
            legs: [l * 0.62, l * 0.07],
            foot: l * 0.3,
            neck: [l * 0.42, l * 0.42, l * 0.22],
            neck_up: 1.2,
            head: [l * 0.26, l * 0.2],
            beak_size: [l * 0.13, l * 0.09],
            wings: [l * 2.0, l * 0.6],
            tail: [l * 0.5, l * 0.3, 0.9],
            crest: l * 0.14,
            hops: false,
            ..Bird::songbird(l)
        }
    }
    /// Hawks, eagles, vultures, owls.
    pub fn raptor(long: f32) -> Bird {
        let l = long;
        Bird {
            body: [l, l * 0.5, l * 0.5],
            lean: 0.75,
            legs: [l * 0.44, l * 0.11],
            foot: l * 0.26,
            neck: [l * 0.2, l * 0.42, l * 0.34],
            neck_up: 1.2,
            head: [l * 0.34, l * 0.29],
            beak: Beak::Hook,
            beak_size: [l * 0.15, l * 0.14],
            wings: [l * 4.6, l * 0.95],
            tail: [l * 0.58, l * 0.55, 0.4],
            hops: false,
            plumage: Plumage { beak: 0xd6b23c, legs: 0xd6b23c, ..Plumage::plain(0x4c3626, 0x5a4330) },
            ..Bird::songbird(l)
        }
    }
    /// Herons, storks, cranes, flamingos: `long` is the trunk.
    pub fn wader(long: f32) -> Bird {
        let l = long;
        Bird {
            body: [l, l * 0.42, l * 0.44],
            lean: 0.35,
            legs: [l * 1.35, l * 0.05],
            foot: l * 0.26,
            neck: [l * 1.0, l * 0.2, l * 0.12],
            neck_up: 1.2,
            head: [l * 0.28, l * 0.14],
            beak_size: [l * 0.42, l * 0.075],
            wings: [l * 3.6, l * 0.72],
            tail: [l * 0.26, l * 0.2, 0.0],
            hops: false,
            plumage: Plumage { beak: 0xc9a24a, legs: 0x6d6a4c, ..Plumage::plain(0x8b98a4, 0xc3c8c8) },
            ..Bird::songbird(l)
        }
    }
    /// Ostriches, emus: small wings, strong legs.
    pub fn runner(long: f32) -> Bird {
        let l = long;
        Bird {
            body: [l, l * 0.6, l * 0.6],
            lean: 0.1,
            legs: [l * 1.2, l * 0.1],
            foot: l * 0.22,
            neck: [l * 1.0, l * 0.17, l * 0.11],
            neck_up: 1.3,
            head: [l * 0.2, l * 0.14],
            beak: Beak::Flat,
            beak_size: [l * 0.12, l * 0.09],
            wings: [l * 1.5, l * 0.5],
            tail: [l * 0.35, l * 0.35, 0.0],
            hops: false,
            plumage: Plumage {
                neck: 0xc7a391,
                head: 0xc7a391,
                legs: 0xc7a391,
                beak: 0xb58a72,
                tail: 0xe4e0d6,
                tip: 0xe4e0d6,
                ..Plumage::plain(0x24211f, 0x35302c)
            },
            ..Bird::songbird(l)
        }
    }

    /// Makes the shape. Do it once at the start and keep it.
    pub fn model(&self) -> Model {
        let s = self;
        let [long, wide, deep] = s.body;
        let hip = s.legs[0];
        let mut build = Build::of(Feet::Two, long * 1.3, wide, hip + deep * 0.6 + s.neck[0] * 0.5, hip);
        build.middle = hip + deep * 0.1;
        build.hit = long * 0.6 + 0.08;
        build.near = 9.0 + 14.0 * (long + s.neck[0] * 0.5);
        build.seen = (60.0 + 90.0 * (long + s.neck[0] * 0.5) + 14.0 * s.wings[0]).min(240.0);
        build.shadow = Vec2::new(wide * 0.6, long * 0.62);

        let (sin, cos) = s.lean.sin_cos();
        let (along, up) = (Vec3::new(0.0, sin, cos), Vec3::new(0.0, cos, -sin));
        // The body hangs over the feet: its middle is a little before the hip.
        let body = Vec3::new(0.0, hip + deep * 0.12, long * 0.06);
        let on = |t: f32, high: f32| body + along * long * t + up * deep * high;
        let mut m = Model::new(build, body);
        let root = on(0.36, 0.12);
        let out = Vec3::new(0.0, s.neck_up.sin(), s.neck_up.cos());
        // Long necks bend like an S: the lower half goes back.
        let bow = if s.neck[0] > long * 0.6 { 0.35 } else { 0.0 };
        let low = Vec3::new(0.0, (s.neck_up - bow).sin(), (s.neck_up - bow).cos());
        let middle = root + low * s.neck[0] * 0.5;
        let poll = middle + Vec3::new(0.0, (s.neck_up + bow).sin(), (s.neck_up + bow).cos()) * s.neck[0] * 0.5;
        let nose = poll + Vec3::new(0.0, 0.08 * s.head[0], s.head[0] * 0.62);
        m.joint(BODY, root);
        m.joint(NECK, middle);
        m.joint(NECK_TOP, poll);
        m.joint(HEAD, nose - Vec3::Z * s.head[0] * 0.1);
        let span = (s.wings[0] - wide) * 0.5;
        for x in [1.0, -1.0] {
            m.joint(BODY, on(0.2, 0.3) + Vec3::X * x * wide * 0.36);
        }
        for (i, x) in [1.0, -1.0].into_iter().enumerate() {
            m.joint(WING + i, on(0.2, 0.3) + Vec3::X * x * (wide * 0.36 + span * 0.42));
        }
        m.joint(BODY, on(0.25, 0.1));
        let seat = on(-0.42, 0.1);
        m.joint(BODY, seat);
        let x = wide * 0.24;
        let ankle = [Vec3::new(x, hip * 0.55, -hip * 0.1), Vec3::new(x, 0.0, 0.0)];
        for (k, place) in [Vec3::new(x, hip, 0.0), ankle[0], ankle[1]].into_iter().enumerate() {
            for i in 0..2 {
                let parent = [BODY, UPPER + i, LOWER + i][k];
                m.joint(parent, place * Vec3::new(if i == 0 { 1.0 } else { -1.0 }, 1.0, 1.0));
            }
        }
        if s.fan > 0.0 {
            m.joint(BODY, on(-0.3, 0.35));
        }
        m.rig = crate::pose::Rig::Bird(Rig {
            lean: s.lean,
            under: body.y - deep * 0.5 * cos.max(0.5) - long * 0.42 * sin,
            beak: Vec2::new(nose.y, nose.z + s.beak_size[0]),
            long,
            deep,
            small: long < 0.3 && s.neck[0] < long * 0.6,
            hops: s.hops,
            fan: s.fan > 0.0,
            stiff: s.lean > 1.1,
            stretched: s.neck[0] > long * 0.6,
            rise: s.tail[2],
        });

        let c = s.plumage;
        for near in [true, false] {
            let coat = move |_: Vec3, n: Vec3| {
                let y = n.dot(up);
                if y > 0.4 {
                    c.back
                } else if y > -0.35 {
                    c.side
                } else {
                    c.belly
                }
            };
            let [w, d] = [wide * 0.5, deep * 0.5];
            onto(&mut m, near, BODY, |part| {
                let mut rings = vec![
                    ring(on(-0.52, 0.12), [w * 0.3, d * 0.3]),
                    ring(on(-0.3, 0.04), [w * 0.78, d * 0.76]),
                    ring(on(0.02, 0.0), [w, d]),
                    ring(on(0.3, 0.03), [w * 0.86, d * 0.86]),
                    ring(on(0.49, 0.1), [w * 0.42, d * 0.46]),
                ];
                if !near {
                    rings.remove(3);
                    rings.remove(1);
                }
                part.loft(&rings, if near { 8 } else { 6 }, coat);
            });
            // Neck and head.
            let few = if near { 6 } else { 4 };
            let (r0, r1) = (s.neck[1] * 0.5, s.neck[2] * 0.5);
            let rm = (r0 + r1) * 0.46;
            let throat = move |_: Vec3, n: Vec3| if n.z + n.y > 0.0 || c.neck != c.back { c.neck } else { shade(c.neck, 0.9) };
            onto(&mut m, near, NECK, |part| {
                let from = root - low * r0 * 0.8;
                part.loft(&[ring(from, [r0; 2]), ring(middle + low * r1 * 0.4, [rm; 2])], few, throat);
            });
            onto(&mut m, near, NECK_TOP, |part| part.loft(&[ring(middle - out * r1 * 0.3, [rm; 2]), ring(poll, [r1; 2])], few, throat));
            let [hl, hw] = s.head;
            onto(&mut m, near, HEAD, |part| {
                let at = |t: f32, y: f32| poll + Vec3::new(0.0, y * hw, t * hl);
                part.loft(
                    &[
                        ring(at(-0.36, 0.08), [hw * 0.26, hw * 0.26]),
                        ring(at(-0.08, 0.14), [hw * 0.5, hw * 0.52]),
                        ring(at(0.3, 0.12), [hw * 0.46, hw * 0.46]),
                        ring(at(0.62, 0.04), [hw * 0.24, hw * 0.24]),
                    ],
                    few,
                    c.head,
                );
                if near {
                    for x in [1.0, -1.0] {
                        let r = hw * 0.12;
                        let eye = at(0.24, 0.24) + Vec3::X * x * hw * 0.42;
                        part.bar(eye - Vec3::Z * r, [r * 0.7, r], eye + Vec3::Z * r, [r * 0.7, r], c.eye);
                    }
                }
                let [bl, bt] = s.beak_size;
                let from = nose - Vec3::Z * hl * 0.06;
                match s.beak {
                    Beak::Point => part.bar(
                        from + Vec3::Y * bt * 0.1,
                        [bt * 0.42, bt * 0.36],
                        from + Vec3::new(0.0, -bt * 0.15, bl),
                        [bt * 0.08; 2],
                        c.beak,
                    ),
                    Beak::Hook => part.loft(
                        &[
                            ring(from + Vec3::Y * bt * 0.12, [bt * 0.36, bt * 0.46]),
                            ring(from + Vec3::new(0.0, bt * 0.08, bl * 0.68), [bt * 0.26, bt * 0.36]),
                            ring(from + Vec3::new(0.0, -bt * 0.55, bl), [bt * 0.07; 2]),
                        ],
                        4,
                        c.beak,
                    ),
                    Beak::Flat => part.loft(
                        &[
                            ring(from + Vec3::Y * bt * 0.12, [bt * 0.42, bt * 0.36]),
                            ring(from + Vec3::new(0.0, -bt * 0.05, bl * 0.6), [bt * 0.46, bt * 0.16]),
                            ring(from + Vec3::new(0.0, -bt * 0.08, bl), [bt * 0.36, bt * 0.1]),
                        ],
                        4,
                        c.beak,
                    ),
                    Beak::Pouch => part.bar(
                        from + Vec3::Y * bt * 0.1,
                        [bt * 0.3, bt * 0.14],
                        from + Vec3::new(0.0, -bt * 0.1, bl),
                        [bt * 0.2, bt * 0.07],
                        c.beak,
                    ),
                }
                if s.crest > 0.0 {
                    let h = s.crest;
                    part.bar(at(-0.25, 0.5), [hw * 0.07, h * 0.3], at(0.3, 0.5) + Vec3::Y * h * 0.25, [hw * 0.07, h * 0.55], c.crest);
                }
            });
            // Far away the beak is one piece.
            onto(&mut m, near, JAW, |part| {
                if !near && s.beak != Beak::Pouch {
                    return;
                }
                let [bl, bt] = s.beak_size;
                let from = nose - Vec3::new(0.0, bt * 0.28, hl * 0.06);
                let dark = shade(c.beak, 0.8);
                match s.beak {
                    Beak::Pouch => part.loft(
                        &[
                            ring(from - Vec3::Y * bt * 0.2, [bt * 0.28, bt * 0.36]),
                            ring(from + Vec3::new(0.0, -bt * 0.3, bl * 0.4), [bt * 0.3, bt * 0.46]),
                            ring(from + Vec3::Z * bl * 0.96, [bt * 0.14, bt * 0.06]),
                        ],
                        4,
                        dark,
                    ),
                    Beak::Flat => part.bar(from, [bt * 0.36, bt * 0.12], from + Vec3::Z * bl * 0.94, [bt * 0.3, bt * 0.06], dark),
                    _ => part.bar(
                        from,
                        [bt * 0.32, bt * 0.18],
                        from + Vec3::Z * bl * if s.beak == Beak::Hook { 0.6 } else { 0.9 },
                        [bt * 0.07; 2],
                        dark,
                    ),
                }
            });
            // Spread wings, made for level flight: the poses turn the trunk level.
            let chord = s.wings[1];
            for (i, x) in [1.0, -1.0].into_iter().enumerate() {
                let shoulder = m.joints[WING + i].place;
                let wrist = m.joints[TIP + i].place;
                let end = shoulder + Vec3::X * x * span;
                let thick = (chord * 0.05).max(0.006);
                let go = along;
                let wing = move |_: Vec3, n: Vec3| if n.dot(up) < 0.0 { shade(c.wing, 1.25) } else { c.wing };
                let hand = move |_: Vec3, n: Vec3| if n.dot(up) < 0.0 { shade(c.tip, 1.25) } else { c.tip };
                onto(&mut m, near, WING + i, |part| {
                    let inside = shoulder - Vec3::X * x * wide * 0.12;
                    let (a, b) = (inside + go * chord * 0.42, wrist + go * chord * 0.5);
                    let (e, d) = (inside - go * chord * 0.5, wrist - go * chord * 0.5);
                    slab(part, [a, b, d, e], up * thick, x, wing);
                    if near {
                        // The long feathers behind the arm.
                        let q = |p: Vec3, back: f32| p - go * chord * back - up * thick * 0.4;
                        slab(part, [q(e, -0.06), q(d, -0.06), q(d, 0.16), q(e, 0.1)], up * thick * 0.5, x, hand);
                    }
                });
                onto(&mut m, near, TIP + i, |part| {
                    let (a, d) = (wrist + go * chord * 0.5, wrist - go * chord * 0.52);
                    let b = end - go * chord * 0.02;
                    if near && s.wings[0] > 1.1 {
                        // Fingers: they make a big bird big.
                        let half = wrist.lerp(end, 0.5);
                        slab(part, [a, half + go * chord * 0.34, half - go * chord * 0.42, d], up * thick, x, wing);
                        for k in 0..4 {
                            let (t0, t1) = (0.34 - 0.19 * k as f32, 0.34 - 0.19 * (k as f32 + 0.78));
                            let tip = half.lerp(end, 1.0 - 0.09 * k as f32) - go * chord * (0.05 + 0.17 * k as f32);
                            slab(
                                part,
                                [half + go * chord * t0, tip + go * chord * 0.04, tip - go * chord * 0.05, half + go * chord * t1],
                                up * thick * 0.6,
                                x,
                                hand,
                            );
                        }
                    } else {
                        slab(part, [a, b + go * chord * 0.06, b - go * chord * 0.1, d], up * thick, x, hand);
                    }
                });
            }
            // Folded wings.
            onto(&mut m, near, FOLDED, |part| {
                for x in [1.0, -1.0] {
                    let side = Vec3::X * x * w * 0.9;
                    let thick = w * 0.18;
                    part.loft(
                        &[
                            ring(on(0.3, 0.12) + side * 0.86, [thick * 0.7, d * 0.4]),
                            ring(on(0.05, 0.1) + side, [thick, d * 0.62]),
                            ring(on(-0.36, 0.14) + side * 0.72, [thick, d * 0.4]),
                        ],
                        4,
                        c.wing,
                    );
                    part.bar(
                        on(-0.3, 0.16) + side * 0.72,
                        [thick * 0.9, d * 0.32],
                        on(-0.72, 0.16) + side * 0.24,
                        [thick * 0.3, d * 0.08],
                        c.tip,
                    );
                }
            });
            onto(&mut m, near, TAIL, |part| {
                let [tl, tw, rise] = s.tail;
                let way = (along * -rise.cos() + up * rise.sin()).normalize();
                if s.crest > 0.0 && rise > 0.6 {
                    // Cocks and hens: a high narrow sickle.
                    part.loft(
                        &[
                            ring(seat, [tw * 0.24, d * 0.5]),
                            ring(seat + way * tl * 0.6, [tw * 0.2, d * 0.62]),
                            ring(seat + way * tl - along * tl * 0.2, [tw * 0.1, d * 0.3]),
                        ],
                        4,
                        c.tail,
                    );
                } else {
                    part.bar(seat - way * tl * 0.1, [w * 0.36, d * 0.16], seat + way * tl, [tw * 0.5, d * 0.05], c.tail);
                }
            });
            for i in 0..2 {
                let [top, ankle, foot] = [UPPER, LOWER, FOOT].map(|j| m.joints[j + i].place);
                let r = s.legs[1] * 0.5;
                onto(&mut m, near, UPPER + i, |part| {
                    part.bar(
                        top + Vec3::Y * r,
                        [r * 2.4, r * 2.8],
                        ankle,
                        [r, r * 1.1],
                        if s.legs[0] > long * 0.9 { c.legs } else { c.belly },
                    )
                });
                onto(&mut m, near, LOWER + i, |part| {
                    part.bar(ankle + Vec3::Y * r * 0.6, [r * 1.05; 2], foot + Vec3::Y * r * 0.5, [r * 0.85; 2], c.legs)
                });
                onto(&mut m, near, FOOT + i, |part| {
                    let f = s.foot;
                    let high = (r * 0.5).max(0.004);
                    let broad = if s.webbed { f * 0.5 } else { f * 0.2 };
                    part.bar(
                        foot + Vec3::new(0.0, high, -f * 0.2),
                        [f * 0.1, high],
                        foot + Vec3::new(0.0, high, f * 0.75),
                        [broad, high * 0.7],
                        c.legs,
                    );
                    if !s.webbed && near {
                        for x in [1.0, -1.0] {
                            part.bar(
                                foot + Vec3::Y * high,
                                [f * 0.07, high],
                                foot + Vec3::new(x * f * 0.45, high, f * 0.55),
                                [f * 0.06, high * 0.7],
                                c.legs,
                            );
                        }
                    }
                });
            }
            if s.fan > 0.0 {
                let from = m.joints[FAN].place;
                let n = if near { 11 } else { 5 };
                onto(&mut m, near, FAN, |part| {
                    for k in 0..n {
                        let a = |k: f32| (k / n as f32 - 0.5) * PI * 1.02;
                        let at = |a: f32, r: f32| from + Vec3::new(a.sin() * r, a.cos() * r, -0.22 * r);
                        let (a0, a1) = (a(k as f32), a(k as f32 + 1.0));
                        let mid = (a0 + a1) / 2.0;
                        part.leaf(
                            [at(a0, 0.04), at(a0, s.fan * 0.96), at(a1, s.fan * 0.96), at(a1, 0.04)],
                            if k % 2 == 0 { c.tail } else { shade(c.tail, 0.82) },
                        );
                        // An eye at the end of each feather, seen from both sides.
                        for (r, half, colour, off) in [(0.82, 0.085, 0xb9963c, 0.006), (0.83, 0.05, 0x1d3f8f, 0.012)] {
                            let (c0, h) = (at(mid, s.fan * r), s.fan * half);
                            for z in [off, -off] {
                                let c1 = c0 + Vec3::Z * z;
                                let (x, y) = (Vec3::new(mid.cos(), -mid.sin(), 0.0) * h, Vec3::new(mid.sin(), mid.cos(), -0.22) * h);
                                part.leaf([c1 - x - y, c1 + x - y, c1 + x + y, c1 - x + y], colour);
                            }
                        }
                    }
                });
            }
        }
        m
    }
}

fn onto(m: &mut Model, near: bool, joint: usize, draw: impl FnOnce(&mut Part)) {
    if near { m.near(joint, draw) } else { m.far(joint, draw) }
}

/// A flat piece with an upper and a lower side: front inside, front outside, back outside, back inside. `x` is +1 on the left.
fn slab(part: &mut Part, [a, b, c, d]: [Vec3; 4], up: Vec3, x: f32, paint: impl Fn(Vec3, Vec3) -> u32) {
    let (top, low) = ([a, b, c, d].map(|p| p + up), [a, b, c, d].map(|p| p - up));
    let mut one = |f: [Vec3; 4]| if x > 0.0 { part.face(f, &paint) } else { part.face([f[3], f[2], f[1], f[0]], &paint) };
    one([top[0], top[1], top[2], top[3]]);
    one([low[3], low[2], low[1], low[0]]);
    for k in 0..4 {
        let n = (k + 1) % 4;
        one([low[k], low[n], top[n], top[k]]);
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Rig {
    lean: f32,
    /// The lowest place of the trunk.
    under: f32,
    /// The end of the beak: y and z.
    beak: Vec2,
    long: f32,
    deep: f32,
    small: bool,
    hops: bool,
    fan: bool,
    /// Stands bolt upright and waddles.
    stiff: bool,
    /// Has a long neck.
    stretched: bool,
    /// How far the standing bird holds its tail over the line of its back.
    rise: f32,
}

/// Turns a pair of wings up and back, about the axes of a trunk that leans.
fn wings(t: &mut Turns, lean: f32, left: usize, up: f32, back: f32) {
    for (i, s) in [1.0, -1.0].into_iter().enumerate() {
        t.set(left + i, nod(-lean) * Quat::from_euler(EulerRot::YZX, back * s, up * s, 0.0) * nod(lean));
    }
}

fn spun(v: Vec2, a: f32) -> Vec2 {
    Vec2::from_angle(a).rotate(v)
}

pub(crate) fn pose(r: &Rig, m: &Model, b: &Beast, pose: Pose, time: f32, t: &mut Turns) {
    let at = |j: usize| Vec2::new(m.joints[j].place.y, m.joints[j].place.z);
    let head = |t: &mut Turns, low: f32, high: f32, face: f32, look: f32| {
        t.set(NECK, sway(look * 0.3) * nod(low));
        t.set(NECK_TOP, sway(look * 0.3) * nod(high));
        // The head stays level whatever the neck does.
        t.set(HEAD, sway(look * 0.4) * nod(face - low - high));
    };
    if r.fan {
        t.hide(if pose == Pose::Display { TAIL } else { FAN });
    }
    let folded = |t: &mut Turns| (WING..WING + 4).for_each(|j| t.hide(j));
    let p = b.phase;
    match pose {
        Pose::Fly | Pose::Glide | Pose::Soar | Pose::Dive => {
            t.hide(FOLDED);
            // Level in the air; legs back under the tail.
            let tip = r.lean + if pose == Pose::Dive { 0.25 } else { 0.0 };
            t.set(BODY, nod(tip));
            t.set(TAIL, nod(-r.rise.min(0.5)));
            for i in 0..2 {
                t.set(UPPER + i, nod(1.4 - tip));
                t.set(LOWER + i, nod(0.2));
                t.set(FOOT + i, nod(0.9));
            }
            let neck = (at(NECK_TOP) - at(NECK)).to_angle();
            // Long necks stretch out ahead.
            let down = if r.stretched { FRAC_PI_2 - neck - 0.1 } else { 0.25 - r.lean * 0.4 };
            head(t, down - tip, if r.stretched { 0.1 } else { 0.0 }, if pose == Pose::Dive { 0.3 - tip } else { -tip }, b.look * 0.5);
            let beat = if r.small { 0.95 } else { 0.62 };
            match pose {
                Pose::Fly => {
                    wings(t, r.lean, WING, 0.14 + beat * p.sin(), 0.0);
                    wings(t, r.lean, TIP, beat * 0.85 * (p - 0.9).sin() - 0.05, 0.12);
                    t.shift.y = -0.05 * r.long * p.sin();
                }
                Pose::Glide => {
                    wings(t, r.lean, WING, 0.16, 0.0);
                    wings(t, r.lean, TIP, -0.1, 0.14);
                }
                Pose::Soar => {
                    let sway = 0.03 * (time * 1.3).sin();
                    wings(t, r.lean, WING, 0.2 + sway, -0.06);
                    wings(t, r.lean, TIP, 0.12, -0.04);
                }
                _ => {
                    wings(t, r.lean, WING, 0.12, 0.7);
                    wings(t, r.lean, TIP, -0.1, 0.75);
                }
            }
        }
        Pose::Limp => {
            // On its back, legs up: it breathes, and gets up again.
            folded(t);
            t.set(BODY, tilt(PI) * nod(r.lean));
            t.shift.y = r.deep * if r.stretched { 0.55 } else { 0.8 } - m.joints[BODY].place.y;
            // Long necks lie along the ground.
            let level = FRAC_PI_2 - (at(NECK_TOP) - at(NECK)).to_angle() - r.lean + 0.1;
            let (low, high) = if r.stretched { (level, 0.7) } else { (0.3, 0.2) };
            head(t, low, high, 0.2 - r.lean, 0.5);
            for i in 0..2 {
                let kick = 0.12 * (time * 2.0 + i as f32 * 2.0).sin();
                t.set(UPPER + i, nod(-0.35 + kick));
                t.set(LOWER + i, nod(0.7));
                t.set(FOOT + i, nod(0.6));
            }
        }
        Pose::Float | Pose::Swim => {
            folded(t);
            t.set(BODY, nod(r.lean));
            t.shift.y = r.deep * 0.2 - m.joints[BODY].place.y;
            for i in 0..2 {
                t.hide(UPPER + i);
                t.hide(LOWER + i);
                t.hide(FOOT + i);
            }
            let bob = 0.05 * (p * 1.0).sin();
            head(t, bob - r.lean * 0.6, 0.0, -r.lean * 0.4, b.look);
        }
        Pose::Sit | Pose::Lie | Pose::Sleep => {
            folded(t);
            t.shift.y = 0.01 - r.under;
            for i in 0..2 {
                t.hide(UPPER + i);
                t.hide(LOWER + i);
                t.hide(FOOT + i);
            }
            if pose == Pose::Sleep {
                // The beak in the feathers of the back.
                head(t, -0.5, 0.25, 0.35, 2.7);
            } else {
                head(t, 0.0, 0.0, 0.0, b.look);
            }
        }
        _ => {
            folded(t);
            let speed = b.pace / b.size;
            let leg = m.build.leg;
            let goes = soft(0.03, 0.3, speed / leg.sqrt());
            let round = p / TAU;
            let long = if speed > 0.02 { stride(leg, speed) } else { 0.0 };
            let froude = speed * speed / (9.8 * leg);
            let fast = soft(0.5, 1.6, froude);
            let stays = 0.62 - 0.27 * fast;
            let hop = r.hops && speed < 2.0;
            let bob =
                if hop { 0.45 * leg * goes * (round * TAU).sin().max(0.0) } else { 0.04 * leg * goes * (2.0 * TAU * (round - 0.4)).cos() };
            let waddle = if r.stiff || m.build.leg < r.long * 0.45 { 0.14 } else { 0.03 };
            let side = if hop { 0.0 } else { waddle * goes * (round * TAU).sin() };
            let body = at(BODY);
            let mut tip = 0.12 * fast;
            let look = b.look;
            match pose {
                Pose::Graze | Pose::Low => {
                    // Down to the ground with the beak; pecks some times, then looks up.
                    let picks = pose == Pose::Graze;
                    let q = (time * 0.35).fract();
                    let up = if picks { soft(0.62, 0.7, q) * (1.0 - soft(0.92, 1.0, q)) } else { 0.0 };
                    let peck = if picks { (time * 11.0).sin().max(0.0) * (1.0 - up) } else { 0.0 };
                    let (root, top, poll) = (at(NECK), at(NECK_TOP), at(HEAD));
                    let height = 0.004 + peck * 0.12 * leg.min(0.3);
                    let face = 1.15;
                    let reach = |tip: f32, a: f32| {
                        let base = body + spun(root - body, tip);
                        (base + spun(top - root, tip + a) + spun(poll - top, tip + a * 1.25) + spun(r.beak - poll, face)).x
                    };
                    while reach(tip, 2.0) > height && tip < 1.15 {
                        tip += 0.08;
                    }
                    let (mut low, mut high) = (-0.6, 2.0);
                    for _ in 0..9 {
                        let mid = (low + high) / 2.0;
                        if reach(tip, mid) > height { low = mid } else { high = mid }
                    }
                    let some = 1.0 - up;
                    tip *= some;
                    head(t, low * some, low * 0.25 * some, face * some - tip, look * up);
                }
                Pose::Call => {
                    let cry = (time * 5.0).sin().abs();
                    t.set(JAW, nod(0.2 + 0.5 * cry));
                    head(t, -0.15, -0.1, -0.35, look);
                }
                _ => {
                    // Small ones hold the head still over the ground and then throw it ahead.
                    let jerk = if r.small || !r.stretched { 0.2 } else { 0.07 };
                    let j = goes * jerk * (2.0 * TAU * round).sin();
                    let quick = if r.small && goes < 0.5 { 0.35 * ((time * 1.9).sin() * 3.0).clamp(-1.0, 1.0) } else { 0.0 };
                    head(t, j + 0.15 * fast, -j * 0.4, -tip, look + quick);
                }
            }
            t.shift.y = bob;
            t.set(BODY, tilt(side) * nod(tip));
            t.set(TAIL, nod(if r.small { 0.12 * (time * 6.0).sin().max(0.0) } else { 0.0 }));
            for i in 0..2 {
                let u = (round - if hop { 0.0 } else { 0.5 * i as f32 }).rem_euclid(1.0);
                let sweep = (stays * long).min(1.1 * leg);
                let (z, up) = if hop {
                    (0.12 * leg * (round * TAU).cos() * goes, (round * TAU).sin().max(0.0) * 0.45 / 0.3)
                } else if u < stays {
                    (sweep * (0.5 - u / stays), 0.0)
                } else {
                    let s = (u - stays) / (1.0 - stays);
                    (sweep * (soft(0.0, 1.0, s) - 0.5), (s * PI).sin())
                };
                let foot = Vec2::new(up * goes * leg * 0.3, at(FOOT + i).y + z);
                let (top, ankle, low) = (at(UPPER + i), at(LOWER + i), at(FOOT + i));
                let hip = body + Vec2::new(bob, 0.0) + spun(top - body, tip);
                let (a, c) = (top.distance(ankle), ankle.distance(low));
                let way = foot - hip;
                let d = way.length().clamp((a - c).abs() + 0.02 * leg, (a + c) * 0.9995);
                let angle = ((a * a + d * d - c * c) / (2.0 * a * d)).clamp(-1.0, 1.0).acos();
                let knee = way.to_angle() + angle;
                let end = hip + way.normalize_or(Vec2::NEG_X) * d;
                let one = turn((ankle - top).to_angle(), knee);
                let two = turn((low - ankle).to_angle(), (end - hip - Vec2::from_angle(knee) * a).to_angle());
                t.set(UPPER + i, nod(one - tip));
                t.set(LOWER + i, nod(two - one));
                // Toes hang while the foot is up.
                t.set(FOOT + i, nod(0.9 * up * goes - two));
            }
        }
    }
}
