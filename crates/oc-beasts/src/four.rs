//! Four-legged animals from their measures, and how they stand, go, graze, lie, sit, rear and fall. Feet are put on the ground and the
//! legs follow, so that no foot slides while it carries.

use crate::{
    beast::{Beast, stride},
    coat::{Coat, Region},
    luck::{soft, turn},
    pose::{Pose, Turns, nod, sway, tilt},
    shape::{Build, Feet, Model, Part, Ring, fine, ring, shade},
};
use glam::{Vec2, Vec3};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// The joints of what [`FourLegs::model`] makes, to hang something of your own on. Legs: front left, front right, hind left, hind right.
pub mod joint {
    /// Chest and front of the trunk: a saddle, a pack, a rider.
    pub const BODY: usize = 0;
    /// The hind part of the trunk, behind the loin.
    pub const RUMP: usize = 1;
    /// The lower half of the neck: a collar.
    pub const NECK: usize = 2;
    pub const NECK_TOP: usize = 3;
    /// A halter, a hat.
    pub const HEAD: usize = 4;
    pub const JAW: usize = 5;
    pub const TAIL: usize = 6;
    pub const TAIL_END: usize = 7;
    /// Left, then right.
    pub const EARS: usize = 8;
    pub const UPPER: usize = 10;
    pub const LOWER: usize = 14;
    pub const FOOT: usize = 18;
    /// Four joints one after the other, if there is a trunk.
    pub const TRUNK: usize = 22;
}
use joint::{BODY, EARS, FOOT, HEAD, JAW, LOWER, NECK, NECK_TOP, RUMP, TAIL, TAIL_END, TRUNK, UPPER};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[non_exhaustive]
pub enum Ears {
    None,
    /// Pointed and up (cats, shepherds, horses).
    #[default]
    Up,
    /// Up, with the tip falling over (terriers, collies).
    Tipped,
    /// To the side (cattle, sheep, deer).
    Side,
    /// Hanging down beside the cheeks (hounds, goats).
    Hang,
    /// Small and round (bears, lions).
    Round,
    /// Big sheets (elephants).
    Sheet,
}

/// Lengths in metres.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[non_exhaustive]
pub enum Horns {
    #[default]
    None,
    /// Out to the side and up (cattle).
    Cow(f32),
    /// Straight up and a little back (goats, antelopes).
    Back(f32),
    /// Rolled up beside the cheeks (rams).
    Ram(f32),
    /// Branches (deer).
    Antlers(f32),
    /// On the nose, and a smaller one behind it (rhinoceros).
    Nose(f32),
    /// Two short knobs (giraffes).
    Knobs(f32),
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[non_exhaustive]
pub enum Tail {
    /// Even hair to the tip (dogs, cats).
    #[default]
    Plain,
    /// Thick in the middle (foxes, huskies).
    Bush,
    /// Long hair from the root (horses).
    Hair,
    /// Thin with a tuft (cattle, lions, elephants, donkeys).
    Tuft,
    /// Rolled up over the back (pigs, pugs, spitzes).
    Curl,
}

/// Heights and lengths in metres.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[non_exhaustive]
pub enum Mane {
    #[default]
    None,
    /// Stands up (zebras, donkeys).
    Crest(f32),
    /// Falls to the side (horses).
    Hair(f32),
    /// All round the head and the neck (lions).
    Round(f32),
    /// Long hair on throat and chest (collies, goats' beards).
    Bib(f32),
}

/// The measures of a four-legged animal, in metres for size 1. Start from [`FourLegs::hoofed`], [`FourLegs::pawed`] or
/// [`FourLegs::heavy`] for its height and change what differs: `FourLegs { length: 1.9, ..FourLegs::hoofed(1.5) }`. Always end with
/// such a `..`, as fields may be added.
#[derive(Clone, Copy, Debug)]
pub struct FourLegs {
    pub feet: Feet,
    /// The height of the back over the front legs, and over the hind legs.
    pub withers: f32,
    pub croup: f32,
    /// Chest to buttocks.
    pub length: f32,
    /// Width and depth of the trunk at the chest, behind the ribs, and at the hips.
    pub chest: [f32; 2],
    pub waist: [f32; 2],
    pub hips: [f32; 2],
    /// Length, depth at the root, depth at the top.
    pub neck: [f32; 3],
    /// Over level, in radians.
    pub neck_up: f32,
    /// Length with the muzzle, width and depth of the skull.
    pub head: [f32; 3],
    /// How much of the head's length is muzzle, and its width and depth.
    pub muzzle: [f32; 3],
    /// How far the nose points down, in radians.
    pub face: f32,
    /// How thick: under the elbow, over the foot, the foot itself.
    pub legs: [f32; 3],
    /// How thick the thigh is along the body.
    pub thigh: f32,
    /// The share of the leg below wrist and hock.
    pub cannon: [f32; 2],
    pub ears: Ears,
    /// Length and width.
    pub ear: [f32; 2],
    pub horns: Horns,
    pub tail: Tail,
    /// Length and thickness, and how far over level it is held.
    pub tail_size: [f32; 2],
    pub tail_up: f32,
    pub mane: Mane,
    /// Over the shoulders (zebu, bison) or in the middle of the back (camel): its height; below 0: two of them.
    pub hump: f32,
    pub hump_at: f32,
    /// The length of a trunk, with 0 for none; and of tusks.
    pub trunk: f32,
    pub tusks: f32,
    /// How far the wool or the long coat stands off.
    pub wool: f32,
    pub udder: bool,
    pub coat: Coat,
}

impl FourLegs {
    /// A horse-like one of this height at the withers.
    pub fn hoofed(withers: f32) -> FourLegs {
        let h = withers;
        FourLegs {
            feet: Feet::Hoof,
            withers: h,
            croup: h * 0.99,
            length: h * 1.02,
            chest: [h * 0.28, h * 0.46],
            waist: [h * 0.3, h * 0.41],
            hips: [h * 0.32, h * 0.4],
            neck: [h * 0.52, h * 0.34, h * 0.19],
            neck_up: 0.85,
            head: [h * 0.4, h * 0.14, h * 0.2],
            muzzle: [0.45, h * 0.09, h * 0.11],
            face: 0.75,
            legs: [h * 0.095, h * 0.05, h * 0.085],
            thigh: h * 0.27,
            cannon: [0.36, 0.42],
            ears: Ears::Up,
            ear: [h * 0.1, h * 0.045],
            horns: Horns::None,
            tail: Tail::Hair,
            tail_size: [h * 0.5, h * 0.09],
            tail_up: -1.1,
            mane: Mane::None,
            hump: 0.0,
            hump_at: 0.3,
            trunk: 0.0,
            tusks: 0.0,
            wool: 0.0,
            udder: false,
            coat: Coat::plain(0x8a5a34, 0x7c4e2c, 0x5e3a22),
        }
    }
    /// A dog-like one of this height at the shoulder.
    pub fn pawed(withers: f32) -> FourLegs {
        let h = withers;
        FourLegs {
            feet: Feet::Paw,
            withers: h,
            croup: h * 0.98,
            length: h * 1.12,
            chest: [h * 0.34, h * 0.48],
            waist: [h * 0.29, h * 0.36],
            hips: [h * 0.31, h * 0.38],
            neck: [h * 0.32, h * 0.32, h * 0.25],
            neck_up: 0.8,
            head: [h * 0.4, h * 0.21, h * 0.22],
            muzzle: [0.45, h * 0.11, h * 0.11],
            face: 0.15,
            legs: [h * 0.12, h * 0.08, h * 0.11],
            thigh: h * 0.26,
            cannon: [0.2, 0.3],
            ears: Ears::Up,
            ear: [h * 0.17, h * 0.1],
            horns: Horns::None,
            tail: Tail::Plain,
            tail_size: [h * 0.62, h * 0.08],
            tail_up: 0.1,
            mane: Mane::None,
            hump: 0.0,
            hump_at: 0.3,
            trunk: 0.0,
            tusks: 0.0,
            wool: 0.0,
            udder: false,
            coat: Coat::plain(0x9a7446, 0x8a663c, 0xb59a70),
        }
    }
    /// An elephant-like one of this height at the shoulder, without the trunk.
    pub fn heavy(withers: f32) -> FourLegs {
        let h = withers;
        FourLegs {
            feet: Feet::Heavy,
            withers: h,
            croup: h * 0.96,
            length: h * 1.1,
            chest: [h * 0.5, h * 0.58],
            waist: [h * 0.58, h * 0.6],
            hips: [h * 0.5, h * 0.56],
            neck: [h * 0.22, h * 0.42, h * 0.34],
            neck_up: 0.35,
            head: [h * 0.38, h * 0.3, h * 0.34],
            muzzle: [0.4, h * 0.2, h * 0.2],
            face: 0.8,
            legs: [h * 0.18, h * 0.15, h * 0.18],
            thigh: h * 0.28,
            cannon: [0.18, 0.18],
            ears: Ears::Round,
            ear: [h * 0.08, h * 0.08],
            horns: Horns::None,
            tail: Tail::Tuft,
            tail_size: [h * 0.4, h * 0.035],
            tail_up: -1.3,
            mane: Mane::None,
            hump: 0.0,
            hump_at: 0.0,
            trunk: 0.0,
            tusks: 0.0,
            wool: 0.0,
            udder: false,
            coat: Coat::plain(0x86817c, 0x77726d, 0x5f5b57),
        }
    }

    /// Makes the shape. Do it once at the start and keep it.
    pub fn model(&self) -> Model {
        let s = self;
        let half = s.length / 2.0;
        let (front_z, hind_z) = (half - 0.15 * s.length, -half + 0.18 * s.length);
        let lowest = (s.withers - s.chest[1]).min(s.croup - s.hips[1]);
        let mut build = Build::of(s.feet, s.length, s.chest[0].max(s.waist[0]) + 2.0 * s.wool, s.withers.max(s.croup), lowest);
        build.leg = s.withers - 0.5 * s.chest[1];
        let stiff = matches!(s.feet, Feet::Heavy);

        let body = Vec3::new(0.0, s.withers - 0.5 * s.chest[1], 0.12 * s.length);
        let mut m = Model::new(build, body);
        let loin = Vec3::new(0.0, s.croup - 0.4 * s.waist[1], -0.1 * s.length);
        m.joint(BODY, loin);
        let out = Vec3::new(0.0, s.neck_up.sin(), s.neck_up.cos());
        let root = Vec3::new(0.0, s.withers - 0.5 * s.neck[1] - 0.03 * s.withers, 0.36 * s.length);
        let (middle, poll) = (root + out * s.neck[0] * 0.5, root + out * s.neck[0]);
        m.joint(BODY, root);
        m.joint(NECK, middle);
        m.joint(NECK_TOP, poll);
        let ahead = Vec3::new(0.0, -s.face.sin(), s.face.cos());
        let up = Vec3::new(0.0, s.face.cos(), s.face.sin());
        let hinge = poll + ahead * s.head[0] * 0.25 - up * s.head[2] * 0.2;
        m.joint(HEAD, hinge);
        let croup = Vec3::new(0.0, s.croup - 0.16 * s.hips[1], -half + 0.03 * s.length);
        let back = Vec3::new(0.0, s.tail_up.sin(), -s.tail_up.cos());
        let end = croup + back * s.tail_size[0] * 0.5;
        m.joint(RUMP, croup);
        m.joint(TAIL, end);
        for x in [1.0, -1.0] {
            m.joint(HEAD, poll + ahead * s.head[0] * 0.08 + up * s.head[2] * 0.3 + Vec3::X * x * s.head[1] * 0.38);
        }
        // Shoulder or hip, elbow or knee, wrist or hock, and the ground.
        let legs = [0, 1, 2, 3].map(|i| {
            let x = if i % 2 == 0 { 1.0 } else { -1.0 };
            let ([wide, deep], high, z) = if i < 2 { (s.chest, s.withers, front_z) } else { (s.hips, s.croup, hind_z) };
            let x = x * (wide * 0.5 - s.legs[0] * 0.42).max(s.legs[2] * 0.52);
            let top = Vec3::new(x, high - 0.52 * deep, z);
            let l = top.y;
            if i < 2 {
                let off = if stiff { 0.03 } else { 0.1 };
                let wrist = s.cannon[0] * l;
                [top, Vec3::new(x, (l + wrist) * 0.53, z - off * l), Vec3::new(x, wrist, z), Vec3::new(x, 0.0, z)]
            } else {
                let (knee, hock) = if stiff { (0.05, 0.0) } else { (0.11, 0.12) };
                let low = s.cannon[1] * l;
                [
                    top,
                    Vec3::new(x, low + (l - low) * 0.46, z + knee * l),
                    Vec3::new(x, low, z - hock * l),
                    Vec3::new(x, 0.0, z - hock * l * 0.8),
                ]
            }
        });
        for k in 0..3 {
            for (i, leg) in legs.iter().enumerate() {
                let parent = [if i < 2 { BODY } else { RUMP }, UPPER + i, LOWER + i][k];
                m.joint(parent, leg[k]);
            }
        }
        let nose = poll + ahead * s.head[0];
        if s.trunk > 0.0 {
            let mut parent = HEAD;
            for i in 0..4 {
                parent = m.joint(parent, nose - up * s.head[2] * 0.1 - Vec3::Y * s.trunk * 0.25 * i as f32);
            }
        }
        m.rig = crate::pose::Rig::Four(Rig {
            feet: s.feet,
            ground: legs.map(|l| l[3].z),
            under: lowest - s.wool,
            muzzle: Vec2::new(nose.y, nose.z),
            wide: s.chest[0].max(s.waist[0]) * 0.5 + s.wool,
            cheek: s.head[1] * 0.5,
            foot: s.legs[2] * 0.5,
            elbow: s.legs[0] * 0.5,
            knee: s.thigh * 0.26,
            hangs: s.ears == Ears::Hang,
            trunk: s.trunk > 0.0,
            hose: [s.trunk * 0.265, s.muzzle[1] * 0.5],
            wags: s.feet == Feet::Paw && s.tail != Tail::Tuft,
        });

        let places = Places { root, middle, poll, ahead, up, croup, back, end };
        for near in [true, false] {
            self.trunk(&mut m, near, &places);
            self.front(&mut m, near, &places);
            self.limbs(&mut m, near, &legs);
            self.extras(&mut m, near, &places);
        }
        m
    }

    fn trunk(&self, m: &mut Model, near: bool, p: &Places) {
        let s = self;
        let w = s.wool;
        // Back height, width, depth along the trunk.
        let at = |share: f32, back: f32, [wide, deep]: [f32; 2], by: [f32; 2], down: f32| {
            ring([0.0, back - deep * 0.5 - down * deep, share * s.length], [wide * 0.5 * by[0] + w, deep * 0.5 * by[1] + w])
        };
        let mix = |a: [f32; 2], b: [f32; 2]| [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5];
        let mid = (s.withers + s.croup) * 0.5;
        let dip = if s.feet == Feet::Hoof { 0.03 } else { 0.0 } * s.withers;
        let mut front = vec![
            at(0.5, s.withers, s.chest, [0.4, 0.4], 0.1),
            at(0.44, s.withers, s.chest, [0.78, 0.74], 0.07),
            at(0.3, s.withers, s.chest, [1.0, 1.0], 0.0),
            at(0.1, mid - dip * 0.7, s.chest, [1.03, 0.98], 0.0),
            at(-0.12, mid - dip, mix(s.chest, s.waist), [1.0, 0.99], 0.0),
        ];
        let mut hind = vec![
            at(0.0, mid - dip, mix(s.chest, s.waist), [0.96, 0.95], 0.0),
            at(-0.18, s.croup - dip * 0.6, s.waist, [1.0, 1.0], 0.0),
            at(-0.33, s.croup, s.hips, [1.0, 1.0], 0.0),
            at(-0.44, s.croup, s.hips, [0.84, 0.82], 0.02),
            at(-0.5, s.croup, s.hips, [0.46, 0.46], 0.03),
        ];
        if !near {
            front.remove(1);
            front.remove(2);
            hind.remove(3);
        }
        let under = s.withers - s.chest[1] - w;
        let hide = s.coat.on(Region::Body(under, s.withers.max(s.croup) + w));
        let sides = if near { 8 } else { 6 };
        for (joint, rings) in [(BODY, front), (RUMP, hind)] {
            let rings = s.grained(rings, near);
            onto(m, near, joint, |part| part.loft(&rings, sides, hide));
        }
        for (z, high) in match s.hump {
            h if h > 0.0 => vec![(s.hump_at, h)],
            h if h < 0.0 => vec![(s.hump_at + 0.13, -h), (s.hump_at - 0.21, -h)],
            _ => Vec::new(),
        } {
            let (z, back, wide) = (z * s.length, s.withers - 0.12 * s.chest[1], s.chest[0]);
            let joint = if z < loin_z(s) { RUMP } else { BODY };
            let long = 0.17 * s.length;
            let hump = [
                ring([0.0, back, z], [wide * 0.4, long]),
                ring([0.0, back + 0.12 * s.chest[1] + high * 0.6, z], [wide * 0.27, long * 0.7]),
                ring([0.0, back + 0.12 * s.chest[1] + high, z], [wide * 0.1, long * 0.3]),
            ];
            onto(m, near, joint, |part| part.loft(&hump, 6, hide));
        }
        if s.udder && near {
            let y = s.croup - s.hips[1];
            let z = -0.24 * s.length;
            let bag = [
                ring([0.0, y + 0.05 * s.croup, z], [s.hips[0] * 0.28, 0.11 * s.length]),
                ring([0.0, y - 0.05 * s.croup, z], [s.hips[0] * 0.2, 0.07 * s.length]),
            ];
            onto(m, near, RUMP, |part| part.loft(&bag, 6, 0xc99a8c));
        }
        // The tail.
        let [long, thick] = s.tail_size;
        let r = thick * 0.5;
        let tail = s.coat.on(Region::Tail);
        let tip = p.end + (p.back - Vec3::Y * 0.12).normalize() * long * 0.5;
        let start = p.croup - p.back * r;
        let (root, last): (Vec<Ring>, Vec<Ring>) = match s.tail {
            Tail::Plain => {
                (vec![ring(start, [r; 2]), ring(p.end, [r * 0.85; 2])], vec![ring(p.end, [r * 0.85; 2]), ring(tip, [r * 0.45; 2])])
            }
            Tail::Bush => (
                vec![ring(start, [r * 0.55; 2]), ring(p.end, [r; 2])],
                vec![ring(p.end, [r; 2]), ring(p.end.lerp(tip, 0.6), [r * 0.95; 2]), ring(tip, [r * 0.2; 2])],
            ),
            Tail::Hair => (
                vec![ring(start, [r * 0.5; 2]), ring(p.end, [r, r * 0.8])],
                vec![ring(p.end, [r, r * 0.8]), ring(p.end.lerp(tip, 0.6), [r * 0.9, r * 0.85]), ring(tip, [r * 0.35, r * 0.3])],
            ),
            Tail::Tuft => (
                vec![ring(start, [r * 1.2; 2]), ring(p.end, [r * 0.8; 2])],
                vec![
                    ring(p.end, [r * 0.8; 2]),
                    ring(p.end.lerp(tip, 0.6), [r * 0.8; 2]),
                    ring(p.end.lerp(tip, 0.72), [r * 2.2; 2]),
                    ring(tip, [r * 1.2; 2]),
                ],
            ),
            Tail::Curl => {
                // Up, forward, and down again.
                let a = p.croup + Vec3::new(0.0, long * 0.3, -long * 0.12);
                let b = p.croup + Vec3::new(long * 0.06, long * 0.36, long * 0.16);
                let c = p.croup + Vec3::new(long * 0.12, long * 0.14, long * 0.2);
                (vec![ring(start, [r; 2]), ring(a, [r; 2])], vec![ring(a, [r; 2]), ring(b, [r * 0.9; 2]), ring(c, [r * 0.5; 2])])
            }
        };
        let (skin, hair) = if s.tail == Tail::Tuft { (s.coat.side, s.coat.tail) } else { (s.coat.tail, s.coat.tail) };
        let two = |low: f32| {
            move |at: Vec3, n: Vec3| {
                if n.y < -0.45 {
                    shade(hair, 0.8)
                } else if at.y < low {
                    hair
                } else {
                    skin
                }
            }
        };
        let tuft_from = p.end.lerp(tip, 0.6).y;
        let sides = if near { 6 } else { 4 };
        onto(
            m,
            near,
            TAIL,
            |part| if s.tail == Tail::Tuft { part.loft(&root, 4, skin) } else { part.loft(&s.grained(root, near), sides, tail) },
        );
        onto(m, near, TAIL_END, |part| {
            if s.tail == Tail::Tuft { part.loft(&last, 4, two(tuft_from)) } else { part.loft(&s.grained(last, near), sides, tail) }
        });
    }

    /// Neck and head.
    fn front(&self, m: &mut Model, near: bool, p: &Places) {
        let s = self;
        let sides = if near { 6 } else { 4 };
        let [long, deep, thin] = s.neck;
        let out = (p.poll - p.root).normalize();
        let w = s.wool * 0.8;
        let flat = if s.feet == Feet::Heavy { 0.42 } else { 0.31 };
        let halves = |d: f32| [d * flat + w, d * 0.5 + w];
        let mid = (deep + thin) * 0.5 - 0.06 * deep;
        let low = [
            ring(p.root - out * deep * 0.35, halves(deep * 1.02)),
            ring(p.root + out * long * 0.1, halves(deep * 0.95)),
            ring(p.middle + out * long * 0.06, halves(mid)),
        ];
        let high = [ring(p.middle - out * long * 0.06, halves(mid)), ring(p.poll + out * thin * 0.12, halves(thin))];
        let hide = s.coat.on(Region::Neck);
        onto(m, near, NECK, |part| part.tube(&s.limb(&low, near), sides, hide));
        onto(m, near, NECK_TOP, |part| part.tube(&s.limb(&high, near), sides, hide));

        let [hl, hw, hd] = s.head;
        let [share, mw, md] = s.muzzle;
        // The back of the nose runs straight on from the forehead, or steps down where the muzzle is much flatter.
        let on = |t: f32, high: f32| p.poll + p.ahead * hl * t + p.up * high;
        let stop = 1.0 - share;
        let drop = |d: f32| (hd - d) * -0.32;
        let skull = [
            ring(on(-0.1, 0.0), [hw * 0.32 + w * 0.5, hd * 0.34 + w * 0.5]),
            ring(on(0.08, 0.02 * hd), [hw * 0.48 + w * 0.5, hd * 0.5 + w * 0.5]),
            ring(on(stop * 0.72, 0.0), [hw * 0.5, hd * 0.48]),
            ring(on(stop, drop(md) * 0.8), [(hw * 0.4).max(mw * 0.5), hd * 0.2 + md * 0.24]),
        ];
        let long_face = [
            ring(on(stop - 0.03, drop(md) * 0.85), [(hw * 0.36).max(mw * 0.5), hd * 0.16 + md * 0.26]),
            ring(on(stop + share * 0.65, drop(md)), [mw * 0.5, md * 0.4]),
            ring(on(1.0, drop(md) * 1.02), [mw * 0.42, md * 0.3]),
        ];
        let (head, muzzle) = (s.coat.on(Region::Head), s.coat.on(Region::Muzzle));
        let blazed = s.coat.blaze != s.coat.over;
        let up = p.up;
        let head = |at: Vec3, n: Vec3| if blazed && n.dot(up) > 0.75 { s.coat.blaze } else { crate::shape::Paint::at(&head, at, n) };
        let muzzle = |at: Vec3, n: Vec3| if blazed && n.dot(up) > 0.75 { s.coat.blaze } else { crate::shape::Paint::at(&muzzle, at, n) };
        onto(m, near, HEAD, |part| {
            part.loft(if near { &skull } else { &skull[1..] }, if near { 8 } else { 4 }, head);
            part.loft(&s.limb(&long_face, near), sides, muzzle);
            if near {
                // Nose and eyes.
                let tip = on(1.0, drop(md) * 0.9 + md * 0.12);
                part.bar(
                    tip - p.ahead * 0.05 * hl,
                    [mw * 0.27, md * 0.17],
                    tip + p.ahead * 0.025 * hl,
                    [mw * 0.22, md * 0.13],
                    s.coat.nose,
                );
                for x in [1.0, -1.0] {
                    let eye = on(stop * 0.78, hd * 0.17) + Vec3::X * x * hw * 0.44;
                    let r = (hl * 0.045).max(0.009);
                    part.bar(eye - p.ahead * r, [hw * 0.08, r], eye + p.ahead * r, [hw * 0.07, r * 0.8], s.coat.eye);
                }
            }
        });
        onto(m, near, JAW, |part| {
            if !near {
                return;
            }
            let low = |t: f32, d: f32| on(t, -hd * 0.5 + (hd - md) * 0.18 * soft(0.2, 1.0, t) + d);
            let under = |_: Vec3, n: Vec3| if n.dot(up) > 0.5 { 0x8a4a48 } else { shade(s.coat.muzzle, 0.92) };
            part.bar(low(0.28, 0.1 * hd), [hw * 0.34, md * 0.16], low(0.95, 0.12 * hd), [mw * 0.38, md * 0.1], under);
        });
        self.ears(m, near, p);
    }

    fn ears(&self, m: &mut Model, near: bool, p: &Places) {
        let s = self;
        let [long, wide] = s.ear;
        let hide = s.coat.on(Region::Ear);
        let inner = shade(s.coat.ears, 0.72);
        for (i, x) in [1.0, -1.0].into_iter().enumerate() {
            let at = m.joints[EARS + i].place;
            let side = Vec3::X * x;
            let up = p.up;
            onto(m, near, EARS + i, |part| match s.ears {
                Ears::None => {}
                Ears::Up | Ears::Tipped => {
                    let tall = if s.ears == Ears::Up { long } else { long * 0.6 };
                    let top = at + (up + side * 0.22 - p.ahead * 0.12) * tall;
                    let foot = at - up * wide * 0.3;
                    part.loft(
                        &[
                            ring(foot, [wide * 0.5, wide * 0.24]),
                            ring(at.lerp(top, 0.45), [wide * 0.42, wide * 0.17]),
                            ring(top, [wide * 0.07; 2]),
                        ],
                        4,
                        |at: Vec3, n: Vec3| {
                            if n.dot(p.ahead) > 0.6 { inner } else { crate::shape::Paint::at(&hide, at, n) }
                        },
                    );
                    if s.ears == Ears::Tipped {
                        let out = p.ahead * 0.75 + side * 0.35 - up * 0.45;
                        part.bar(top - up * wide * 0.1, [wide * 0.4, wide * 0.12], top + out * long * 0.5, [wide * 0.1, wide * 0.06], hide);
                    }
                }
                Ears::Side => {
                    let end = at + side * long - up * long * 0.18;
                    let mid = at.lerp(end, 0.45) + up * long * 0.04;
                    part.loft(
                        &[ring(at, [wide * 0.25, wide * 0.2]), ring(mid, [wide * 0.5, wide * 0.16]), ring(end, [wide * 0.12, wide * 0.08])],
                        4,
                        hide,
                    );
                }
                Ears::Hang => {
                    let from = at + side * wide * 0.1 - up * wide * 0.1;
                    let end = from + side * wide * 0.35 - up * long + p.ahead * long * 0.12;
                    part.loft(
                        &[
                            ring(from + up * wide * 0.12, [wide * 0.16, wide * 0.34]),
                            ring(from.lerp(end, 0.55), [wide * 0.13, wide * 0.5]),
                            ring(end, [wide * 0.08, wide * 0.26]),
                        ],
                        4,
                        hide,
                    );
                }
                Ears::Round => {
                    let top = at + (up + side * 0.35) * long;
                    part.loft(
                        &[
                            ring(at - up * long * 0.3, [wide * 0.5, wide * 0.2]),
                            ring(at.lerp(top, 0.6), [wide * 0.52, wide * 0.18]),
                            ring(top, [wide * 0.26, wide * 0.1]),
                        ],
                        4,
                        hide,
                    );
                }
                Ears::Sheet => {
                    let back = (side * 0.72 - Vec3::Z * 0.7).normalize();
                    let a = at + up * long * 0.18;
                    let (b, c, d) =
                        (a + back * wide, a + back * wide * 0.95 - Vec3::Y * long * 0.6, at + back * wide * 0.35 - Vec3::Y * long);
                    let e = at - Vec3::Y * long * 0.45;
                    let skin = |_: Vec3, n: Vec3| if n.z > 0.0 { s.coat.ears } else { inner };
                    part.leaf([a, b, c, e], skin);
                    part.leaf([e, c, d, d], skin);
                }
            });
        }
    }

    fn limbs(&self, m: &mut Model, near: bool, legs: &[[Vec3; 4]; 4]) {
        let s = self;
        let [thick, thin, foot] = s.legs;
        let sides = if near { 6 } else { 4 };
        let (thigh, leg, toes) = (s.coat.on(Region::Thigh), s.coat.on(Region::Leg), s.coat.on(Region::Foot));
        for (i, &[top, knee, hock, ground]) in legs.iter().enumerate() {
            let front = i < 2;
            let deep = if front { s.thigh * 0.8 } else { s.thigh };
            let w = thick * 0.5;
            let upper = [
                ring(top + Vec3::Y * deep * 0.25, [w * 1.05, deep * 0.44]),
                ring(top.lerp(knee, 0.4), [w * 1.15, deep * 0.5]),
                ring(knee - (top - knee).normalize() * w * 0.5, [w * 0.92, if front { w * 1.15 } else { deep * 0.33 }]),
            ];
            let joint = thin * 0.62;
            let lower = [
                ring(knee + (knee - hock).normalize() * w * 0.4, [w * 0.88, if front { w * 1.1 } else { deep * 0.3 }]),
                ring(knee.lerp(hock, 0.6), [(w + thin * 0.5) * 0.46, (w + thin * 0.5) * 0.52]),
                ring(hock - Vec3::Y * joint * 0.4, [joint, joint * 1.15]),
            ];
            onto(m, near, UPPER + i, |part| part.tube(&s.limb(&upper, near), sides, thigh));
            onto(m, near, LOWER + i, |part| part.tube(&s.limb(&lower, near), sides, thigh));
            onto(m, near, FOOT + i, |part| {
                let t = thin * 0.5;
                let f = foot * 0.5;
                match s.feet {
                    Feet::Hoof | Feet::Pacing => {
                        let fetlock = ground.lerp(hock, 0.24);
                        let hoof = ground + Vec3::new(0.0, foot * 0.62, foot * 0.12);
                        let cannon = [
                            ring(hock + Vec3::Y * joint * 0.3, [joint * 0.95, joint * 1.1]),
                            ring(hock.lerp(fetlock, 0.45), [t * 0.82, t * 0.95]),
                            ring(fetlock, [t * 1.1, t * 1.25]),
                            ring(hoof, [t * 0.95, t * 1.1]),
                        ];
                        part.tube(&s.limb(&cannon, near), sides, leg);
                        part.bar(hoof + Vec3::Y * 0.004, [f * 0.82, f * 0.9], ground + Vec3::Z * foot * 0.2, [f, f * 1.15], toes);
                    }
                    Feet::Heavy => {
                        part.bar(hock + Vec3::Y * t * 0.3, [t; 2], ground, [f; 2], leg);
                        if near {
                            // Toenails.
                            part.bar(
                                ground + Vec3::new(0.0, f * 0.1, f * 0.7),
                                [f * 0.7, f * 0.1],
                                ground + Vec3::new(0.0, f * 0.18, f * 1.07),
                                [f * 0.6, f * 0.16],
                                toes,
                            );
                        }
                    }
                    _ => {
                        part.bar(hock + Vec3::Y * joint * 0.3, [joint * 0.9, joint], ground + Vec3::Y * f * 0.5, [t, t * 1.05], leg);
                        part.loft(
                            &[
                                ring(ground + Vec3::new(0.0, f * 0.55, -f * 0.7), [f * 0.8, f * 0.5]),
                                ring(ground + Vec3::new(0.0, f * 0.5, f * 0.7), [f, f * 0.5]),
                                ring(ground + Vec3::new(0.0, f * 0.3, f * 1.5), [f * 0.72, f * 0.28]),
                            ],
                            4,
                            if s.coat.hoof == 0x2c2622 { s.coat.legs } else { s.coat.hoof },
                        );
                    }
                }
            });
        }
    }

    /// Mane, horns, trunk and tusks.
    fn extras(&self, m: &mut Model, near: bool, p: &Places) {
        let s = self;
        let hair = s.coat.on(Region::Mane);
        let out = (p.poll - p.root).normalize();
        let over = Vec3::new(0.0, out.z, -out.y);
        let [_, deep, thin] = s.neck;
        let on = |t: f32, up: f32| p.root.lerp(p.poll, t) + over * ((deep + (thin - deep) * t) * 0.46 + up);
        match s.mane {
            Mane::None => {}
            Mane::Crest(high) | Mane::Hair(high) => {
                let falls = matches!(s.mane, Mane::Hair(_));
                let w = thin * 0.13;
                for (joint, a, b) in [(NECK, 0.0, 0.56), (NECK_TOP, 0.46, 1.06)] {
                    onto(m, near, joint, |part| {
                        let up = if falls { 0.0 } else { high * 0.4 };
                        let h = if falls { thin * 0.14 } else { high * 0.6 };
                        part.bar(on(a, up), [w, h], on(b, up), [w, h], hair);
                        if falls {
                            // On the right side, as it lies on most of them.
                            let side = |t: f32, down: f32| on(t, -down) - Vec3::X * (deep + (thin - deep) * t) * 0.34;
                            part.loft(&[ring(side(a, high * 0.4), [w, high * 0.55]), ring(side(b, high * 0.4), [w, high * 0.55])], 4, hair);
                        }
                    });
                }
                if falls && near {
                    // The forelock.
                    onto(m, near, HEAD, |part| {
                        let from = p.poll + p.up * s.head[2] * 0.5;
                        part.bar(from, [thin * 0.2, thin * 0.1], from + p.ahead * s.head[0] * 0.3, [thin * 0.08, thin * 0.05], hair);
                    });
                }
            }
            Mane::Round(high) => {
                let r = thin * 0.5 + high;
                onto(m, near, NECK, |part| {
                    part.loft(
                        &[ring(p.root - out * deep * 0.2, [r * 0.85, r * 1.1]), ring(p.root.lerp(p.poll, 0.5), [r, r * 1.12])],
                        8,
                        hair,
                    );
                });
                onto(m, near, NECK_TOP, |part| {
                    part.loft(
                        &[
                            ring(p.root.lerp(p.poll, 0.4), [r * 0.98, r * 1.1]),
                            ring(p.poll, [r, r * 1.02]),
                            ring(p.poll + out * thin * 0.35, [r * 0.72, r * 0.76]),
                        ],
                        8,
                        hair,
                    );
                });
            }
            Mane::Bib(high) => {
                onto(m, near, NECK, |part| {
                    let low = p.root - over * (deep * 0.4 + high * 0.3);
                    part.loft(
                        &[
                            ring(low - out * deep * 0.3, [deep * 0.2, high * 0.6]),
                            ring(low + out * s.neck[0] * 0.5, [deep * 0.26, high * 0.7]),
                            ring(low + out * s.neck[0] * 0.95, [thin * 0.2, high * 0.3]),
                        ],
                        6,
                        hair,
                    );
                });
            }
        }
        let horn = s.coat.horn;
        let [hl, hw, hd] = s.head;
        let foot = |x: f32| p.poll + p.ahead * hl * 0.1 + p.up * hd * 0.42 + Vec3::X * x * hw * 0.3;
        // A bent horn: points from its foot, as shares of its length, and a thickness.
        let curve = |part: &mut Part, x: f32, long: f32, r: f32, at: &[[f32; 3]]| {
            let mut from = (foot(x), r);
            for (i, d) in at.iter().enumerate() {
                let to = foot(x) + (Vec3::X * x * d[0] + p.up * d[1] + p.ahead * d[2]) * long;
                let r = r * (1.0 - (i + 1) as f32 / (at.len() as f32 + 0.25));
                part.bar(from.0, [from.1; 2], to, [r; 2], horn);
                from = (to, r);
            }
        };
        onto(m, near, HEAD, |part| {
            for x in [1.0, -1.0] {
                match s.horns {
                    Horns::None | Horns::Nose(_) => {}
                    Horns::Cow(l) => curve(part, x, l, l * 0.11, &[[0.55, 0.05, 0.05], [0.85, 0.4, 0.2], [0.75, 0.75, 0.3]]),
                    Horns::Back(l) => curve(part, x, l, l * 0.075, &[[0.08, 0.5, -0.05], [0.2, 0.95, -0.35]]),
                    Horns::Ram(l) => {
                        curve(part, x, l, l * 0.17, &[[0.3, 0.12, -0.3], [0.5, -0.3, -0.35], [0.62, -0.5, 0.05], [0.8, -0.3, 0.25]])
                    }
                    Horns::Knobs(l) => {
                        part.bar(foot(x), [l * 0.13; 2], foot(x) + (p.up - p.ahead * 0.3) * l, [l * 0.17; 2], s.coat.mane);
                    }
                    Horns::Antlers(l) => {
                        curve(part, x, l, l * 0.045, &[[0.3, 0.4, -0.25], [0.52, 0.75, -0.1], [0.42, 1.08, 0.2]]);
                        let tine = |part: &mut Part, a: [f32; 3], b: [f32; 3]| {
                            let at = |d: [f32; 3]| foot(x) + (Vec3::X * x * d[0] + p.up * d[1] + p.ahead * d[2]) * l;
                            part.bar(at(a), [l * 0.03; 2], at(b), [l * 0.012; 2], horn);
                        };
                        tine(part, [0.05, 0.08, -0.04], [0.12, 0.3, 0.35]);
                        tine(part, [0.3, 0.4, -0.25], [0.4, 0.66, 0.14]);
                        if near {
                            tine(part, [0.52, 0.75, -0.1], [0.78, 1.05, -0.2]);
                        }
                    }
                }
            }
            if let Horns::Nose(l) = s.horns {
                for (t, l) in [(0.9, l), (0.66, l * 0.45)] {
                    let at = p.poll + p.ahead * hl * t + p.up * hd * 0.08;
                    let r = l * 0.17;
                    part.bar(at, [r, r * 1.2], at + (p.up * 0.75 - p.ahead * 0.1) * l * 0.6, [r * 0.6, r * 0.7], horn);
                    part.bar(
                        at + (p.up * 0.75 - p.ahead * 0.1) * l * 0.58,
                        [r * 0.6, r * 0.7],
                        at + (p.up - p.ahead * 0.32) * l,
                        [r * 0.08; 2],
                        horn,
                    );
                }
            }
            for x in [1.0, -1.0] {
                if s.tusks > 0.0 {
                    let at = p.poll + p.ahead * hl * 0.72 - p.up * hd * 0.3 + Vec3::X * x * s.muzzle[1] * 0.46;
                    let bend = at + (Vec3::Z * 0.6 - Vec3::Y * 0.35 + Vec3::X * x * 0.12) * s.tusks * 0.7;
                    let r = s.tusks * 0.06;
                    part.bar(at, [r; 2], bend, [r * 0.8; 2], horn);
                    part.bar(bend, [r * 0.8; 2], bend + (Vec3::Z * 0.45 + Vec3::Y * 0.16) * s.tusks, [r * 0.3; 2], horn);
                }
            }
        });
        if s.trunk > 0.0 {
            let sides = if near { 6 } else { 4 };
            for i in 0..4 {
                let from = m.joints[TRUNK + i].place;
                let r = |k: f32| s.muzzle[1] * 0.5 * (1.0 - 0.62 * k / 4.0);
                let k = i as f32;
                let top = from + Vec3::Y * r(k) * 0.35;
                onto(m, near, TRUNK + i, |part| {
                    part.loft(
                        &[ring(top, [r(k); 2]), ring(from - Vec3::Y * s.trunk * 0.265, [r(k + 1.0); 2])],
                        sides,
                        s.coat.on(Region::Muzzle),
                    )
                });
            }
        }
    }

    /// Faces small enough for the pattern.
    fn grained(&self, rings: Vec<Ring>, near: bool) -> Vec<Ring> {
        match self.coat.grain() {
            Some(step) => fine(&rings, if near { step } else { step * 1.6 }),
            None => rings,
        }
    }
    /// A piece of a limb: far away only its two ends count.
    fn limb(&self, rings: &[Ring], near: bool) -> Vec<Ring> {
        if near || rings.len() < 3 {
            self.grained(rings.to_vec(), near)
        } else {
            self.grained(vec![rings[0], rings[rings.len() - 1]], false)
        }
    }
}

struct Places {
    root: Vec3,
    middle: Vec3,
    poll: Vec3,
    ahead: Vec3,
    up: Vec3,
    croup: Vec3,
    back: Vec3,
    end: Vec3,
}

fn loin_z(s: &FourLegs) -> f32 {
    -0.1 * s.length
}

fn onto(m: &mut Model, near: bool, joint: usize, draw: impl FnOnce(&mut Part)) {
    if near { m.near(joint, draw) } else { m.far(joint, draw) }
}

/// What the poses must know beside the places of the joints.
#[derive(Clone, Debug)]
pub(crate) struct Rig {
    feet: Feet,
    /// Where each foot stands, along z.
    ground: [f32; 4],
    /// The lowest place of the trunk, wool and all.
    under: f32,
    /// The end of the nose: y and z.
    muzzle: Vec2,
    /// Half the width of the trunk and of the head, half the thickness of a foot and of the leg under the elbow.
    wide: f32,
    cheek: f32,
    foot: f32,
    elbow: f32,
    /// How high the knee is when it lies on the ground.
    knee: f32,
    /// The ears hang.
    hangs: bool,
    trunk: bool,
    /// The length of a piece of the trunk, and how thick it is where it begins.
    hose: [f32; 2],
    wags: bool,
}

/// The angle of something that hangs from this height and is so long, turned up as far as the ground asks for: `way` is -1 for
/// what gives way backward, 1 for forward. Angles are those of the plane of a leg, so that straight down is half a turn.
fn over_ground(angle: f32, from: f32, long: f32, way: f32) -> f32 {
    if long <= 0.0 || from + long * angle.cos() >= 0.0 {
        return angle;
    }
    let level = (-from / long).clamp(-1.0, 1.0).acos();
    // The nearest such angle on that side.
    let to = if way < 0.0 { -level } else { level };
    angle + turn(angle, to)
}

/// A leg of two pieces that must reach so far: how far it does, and the angle of the upper piece. `side` is 1 for an elbow, which
/// points back, and -1 for a knee.
fn bent(way: Vec2, upper: f32, lower: f32, side: f32, leg: f32) -> (f32, f32) {
    let d = way.length().clamp((upper - lower).abs() + 0.02 * leg, (upper + lower) * 0.9995);
    let angle = ((upper * upper + d * d - lower * lower) / (2.0 * upper * d)).clamp(-1.0, 1.0).acos();
    (d, way.to_angle() + side * angle)
}

/// One gait: when in the round each foot comes down, how much of the round it stays, how the body goes with it.
/// Shares of a round and of the leg's length; radians.
#[derive(Clone, Copy, Debug)]
struct Gait {
    down: [f32; 4],
    stays: f32,
    lift: f32,
    /// How far wrist and hock fold.
    fold: f32,
    /// Up and down once and twice in a round, the rocking of the body, and the bending of the back.
    once: f32,
    twice: f32,
    rock: f32,
    spine: f32,
    nods: f32,
}
const WALK: Gait =
    Gait { down: [0.25, 0.75, 1.0, 0.5], stays: 0.63, lift: 0.1, fold: 0.75, once: 0.0, twice: 0.01, rock: 0.0, spine: 0.0, nods: 0.06 };
const TROT: Gait =
    Gait { down: [0.5, 1.0, 1.0, 0.5], stays: 0.42, lift: 0.17, fold: 1.1, once: 0.0, twice: 0.035, rock: 0.0, spine: 0.0, nods: 0.02 };
const PACE: Gait =
    Gait { down: [0.08, 0.58, 1.0, 0.5], stays: 0.5, lift: 0.13, fold: 0.9, once: 0.0, twice: 0.02, rock: 0.02, spine: 0.0, nods: 0.08 };
const AMBLE: Gait = Gait { stays: 0.52, lift: 0.13, twice: 0.012, nods: 0.08, ..WALK };
const CANTER: Gait =
    Gait { down: [0.1, 0.8, 0.8, 0.5], stays: 0.34, lift: 0.22, fold: 1.3, once: 0.05, twice: 0.0, rock: 0.08, spine: 0.1, nods: 0.12 };
const GALLOP: Gait = Gait {
    down: [0.05, 0.93, 0.62, 0.5],
    stays: 0.25,
    lift: 0.26,
    fold: 1.55,
    once: 0.07,
    twice: 0.0,
    rock: 0.09,
    spine: 0.16,
    nods: 0.18,
};
const BOUND: Gait =
    Gait { down: [0.06, 0.98, 0.58, 0.5], stays: 0.21, lift: 0.24, fold: 1.4, once: 0.09, twice: 0.0, rock: 0.12, spine: 0.5, nods: 0.1 };

impl Gait {
    fn mix(self, to: Gait, t: f32) -> Gait {
        let m = |a: f32, b: f32| a + (b - a) * t;
        Gait {
            down: [0, 1, 2, 3].map(|i| m(self.down[i], to.down[i])),
            stays: m(self.stays, to.stays),
            lift: m(self.lift, to.lift),
            fold: m(self.fold, to.fold),
            once: m(self.once, to.once),
            twice: m(self.twice, to.twice),
            rock: m(self.rock, to.rock),
            spine: m(self.spine, to.spine),
            nods: m(self.nods, to.nods),
        }
    }
    /// The gait that fits a speed: animals of all sizes change it at the same Froude number.
    fn at(feet: Feet, leg: f32, speed: f32) -> Gait {
        let f = speed * speed / (9.8 * leg);
        let steps: &[(f32, Gait)] = match feet {
            Feet::Heavy => &[(0.45, AMBLE)],
            Feet::Pacing => &[(0.4, PACE), (2.4, GALLOP)],
            Feet::Paw => &[(0.5, TROT), (2.2, CANTER), (4.2, BOUND)],
            _ => &[(0.5, TROT), (2.3, CANTER), (4.6, GALLOP)],
        };
        steps.iter().fold(WALK, |g, (from, next)| g.mix(*next, soft(from * 0.8, from * 1.25, f)))
    }
}

/// How fast (m/s) an animal of this leg length walks, trots, canters and gallops in comfort.
pub fn speeds(leg: f32) -> [f32; 4] {
    [0.15, 1.1, 3.0, 8.0].map(|froude: f32| (froude * 9.8 * leg).sqrt())
}

/// Places in the plane of a leg are (y, z), so that a turn about x is a turn of the plane.
fn spun(v: Vec2, a: f32) -> Vec2 {
    Vec2::from_angle(a).rotate(v)
}

#[derive(Clone, Copy)]
enum Leg {
    /// The foot stands here, and the part below the wrist is turned by so much.
    Foot(Vec2, f32),
    /// The wrist or hock is here.
    Wrist(Vec2, f32),
    /// Turned at the three joints.
    Loose([f32; 3]),
}

enum Neck {
    /// Turned at the root and in the middle, and the head against the ground.
    Turned(f32, f32, f32),
    /// The muzzle at this height, the face so far below level.
    To(f32, f32),
}

pub(crate) fn pose(r: &Rig, m: &Model, b: &Beast, pose: Pose, time: f32, t: &mut Turns) {
    let at = |j: usize| Vec2::new(m.joints[j].place.y, m.joints[j].place.z);
    let body = at(BODY);
    let leg = m.build.leg;
    let paws = r.feet == Feet::Paw;
    // The body: moved, its nose turned down, the hind part turned against it, laid on its side.
    let (mut shift, mut tip, mut rump, mut side) = (Vec2::ZERO, 0.0f32, 0.0f32, 0.0f32);
    let mut legs = [0, 1, 2, 3].map(|i| Leg::Foot(Vec2::new(0.0, r.ground[i]), 0.0));
    let neck;
    let mut open = 0.0;
    let mut look = b.look;
    let speed = b.pace / b.size;
    let hip = |i: usize, shift: Vec2, tip: f32, rump: f32| {
        let top = at(UPPER + i);
        if i < 2 {
            body + shift + spun(top - body, tip)
        } else {
            let loin = body + shift + spun(at(RUMP) - body, tip);
            loin + spun(top - at(RUMP), tip + rump)
        }
    };

    let breath = (time * 1.6).sin();
    let mut tail = (0.0, 0.0);
    match pose {
        Pose::Sit if paws || r.feet == Feet::Heavy => {
            // Sinks behind until the seat is on the ground, and rises in front until the front legs are straight.
            let (seat, front) = (Vec2::new(r.under, at(UPPER + 2).y - 0.06 * leg), at(UPPER));
            let place = |tip: f32| {
                let s = spun(seat - body, tip);
                let shift = Vec2::new(0.02 * leg - body.x - s.x, 0.0);
                (shift, body.x + shift.x + spun(front - body, tip).x)
            };
            let (mut low, mut high) = (-1.1, 0.0);
            for _ in 0..9 {
                let mid = (low + high) / 2.0;
                if place(mid).1 > front.x * 0.98 { low = mid } else { high = mid }
            }
            tip = high;
            shift = place(tip).0;
            for (i, l) in legs.iter_mut().enumerate() {
                let h = hip(i, shift, tip, 0.0);
                *l = if i < 2 {
                    Leg::Foot(Vec2::new(0.0, h.y + 0.02 * leg), 0.0)
                } else {
                    Leg::Wrist(Vec2::new(r.foot, h.y - 0.02 * leg), -1.45)
                };
            }
            neck = Neck::Turned(-tip * 0.45, -tip * 0.2, 0.0);
            tail = (-tip * 0.2 - 0.25, 0.0);
        }
        Pose::Lie | Pose::Sleep | Pose::Sit => {
            shift.x = -r.under + 0.02 * leg;
            for (i, l) in legs.iter_mut().enumerate() {
                let h = hip(i, shift, 0.0, 0.0);
                *l = match (i < 2, paws) {
                    (true, true) => {
                        // The elbow on the ground behind the shoulder, and from there the arm lies forward.
                        let (upper, arm) = (at(UPPER + i).distance(at(LOWER + i)), at(LOWER + i).distance(at(FOOT + i)));
                        let (drop, rise) = (h.x - r.elbow, r.elbow - r.foot);
                        let ahead = if upper > drop.abs() && arm > rise.abs() {
                            (arm * arm - rise * rise).sqrt() - (upper * upper - drop * drop).sqrt()
                        } else {
                            0.4 * leg
                        };
                        Leg::Wrist(Vec2::new(r.foot, h.y + ahead), -1.5)
                    }
                    (true, false) => Leg::Wrist(Vec2::new(r.foot, h.y + 0.34 * leg), 1.5),
                    (false, _) => {
                        // Long legs under a slim body: the knee lies on the ground, not in it, and the shank lies back from there.
                        let (thigh, shank) = (at(UPPER + i).distance(at(LOWER + i)), at(LOWER + i).distance(at(FOOT + i)));
                        let usual = Vec2::new(r.foot, h.y - 0.12 * leg);
                        let (_, knee) = bent(usual - h, thigh, shank, -1.0, leg);
                        let (drop, rise) = (h.x - r.knee, r.knee - r.foot);
                        let sinks = h.x + knee.cos() * thigh < r.knee && thigh > drop.abs() && shank > rise.abs();
                        let back = (thigh * thigh - drop * drop).max(0.0).sqrt() - (shank * shank - rise * rise).max(0.0).sqrt();
                        Leg::Wrist(if sinks { Vec2::new(r.foot, h.y + back) } else { usual }, -1.5)
                    }
                };
            }
            let droop = if r.wags { -0.5 } else { 0.0 };
            tail = (droop, droop * 0.6);
            if pose == Pose::Sleep {
                // Tusks and great ears need room under the head.
                neck = Neck::To(r.foot * 1.3 + if r.trunk { 0.2 * leg } else { 0.0 }, 0.12);
                look = 0.35;
            } else {
                neck = Neck::Turned(-0.05 + 0.015 * breath, 0.0, 0.0);
            }
        }
        Pose::Rear | Pose::Display if r.feet != Feet::Pacing => {
            tip = -0.95;
            rump = 0.15;
            let foot = r.ground[2];
            let h = hip(2, Vec2::ZERO, tip, rump);
            shift = Vec2::new(at(UPPER + 2).x * 0.94 - h.x, foot + 0.06 * leg - h.y);
            for (i, l) in legs.iter_mut().enumerate().take(2) {
                let h = hip(i, shift, tip, rump);
                let beat = 0.13 * (time * 6.0 + i as f32 * 2.4).sin();
                let from = if paws { spun(Vec2::new(-0.5, 0.22 + beat), tip * 0.35) } else { Vec2::new(-0.12 + beat, 0.42) };
                *l = Leg::Wrist(h + from * leg, if paws { -0.6 } else { 0.95 + beat * 2.0 });
            }
            neck = Neck::Turned(0.35, 0.2, if paws { 0.0 } else { 0.25 });
            tail = (0.4, 0.0);
            open = if paws { 0.4 } else { 0.12 };
        }
        Pose::Buck => {
            tip = 0.42;
            rump = 0.12;
            let h = hip(0, Vec2::ZERO, tip, rump);
            shift = Vec2::new(at(UPPER).x * 0.96 - h.x, r.ground[0] - h.y);
            for (i, l) in legs.iter_mut().enumerate().skip(2) {
                let h = hip(i, shift, tip, rump);
                *l = Leg::Wrist(h + Vec2::new(-0.12, -0.62) * leg, 1.25);
            }
            neck = Neck::Turned(0.5, 0.2, 0.3);
            tail = (0.8, 0.0);
        }
        Pose::Limp => {
            side = FRAC_PI_2;
            shift.x = r.wide - body.x;
            legs = [[-0.35, 0.3, 0.25], [-0.1, 0.15, 0.3], [0.25, -0.1, 0.2], [0.05, 0.05, 0.1]].map(Leg::Loose);
            neck = Neck::Turned(0.12, 0.1, 0.1);
            // The head lies on the ground too, and not in it.
            let (root, top, poll) = (at(NECK), at(NECK_TOP), at(HEAD));
            let falls = 0.35 * root.distance(top) + 0.7 * top.distance(poll) + poll.distance(r.muzzle);
            look = -((r.wide - r.cheek) / falls).clamp(0.0, 0.5);
            tail = (-0.2, -0.1);
        }
        _ => {
            let swims = pose == Pose::Swim;
            let (g, round, stride) = if swims {
                (TROT, time * 1.1, leg * 0.9)
            } else {
                (Gait::at(r.feet, leg, speed), b.phase / TAU, if speed > 0.02 { stride(leg, speed) } else { 0.0 })
            };
            let goes = soft(0.03, 0.35, speed / leg.sqrt());
            let on = if swims { 1.0 } else { goes };
            let quick = soft(2.0, 5.0, speed * speed / (9.8 * leg));
            if swims {
                shift.x = -(m.build.high - 0.1 * leg);
                tip = -0.12;
            } else {
                let turn = TAU * round;
                shift.x =
                    leg * goes * (g.once * (turn - 0.4 * TAU).cos() + g.twice * (2.0 * (turn - 0.46 * TAU)).cos() - 0.015 - 0.03 * quick);
                tip = -goes * g.rock * (turn - 0.75 * TAU).cos();
                rump = -goes * g.spine * (turn - 0.42 * TAU).cos();
            }
            for (i, l) in legs.iter_mut().enumerate() {
                let u = (round - g.down[i]).rem_euclid(1.0);
                let sweep = (g.stays * stride).min(1.25 * leg);
                let stand = Vec2::new(0.0, r.ground[i]) + if swims { Vec2::new(shift.x, 0.0) } else { Vec2::ZERO };
                let (z, up, fold) = if u < g.stays {
                    (0.5 - u / g.stays, 0.0, 0.0)
                } else {
                    let s = (u - g.stays) / (1.0 - g.stays);
                    let arc = (s * TAU * 0.5).sin();
                    (soft(0.0, 1.0, s) - 0.5, arc, arc * (1.25 - 0.6 * s))
                };
                let z = z * sweep;
                // At a slow walk the feet are hardly lifted.
                let some = on * (0.45 + 0.55 * soft(0.0, 0.5, speed * speed / (9.8 * leg)).max(f32::from(u8::from(swims))));
                let turn = -0.75 * (z / leg).atan() + fold * some * if i < 2 { g.fold } else { g.fold * 0.75 };
                *l = Leg::Foot(stand + Vec2::new(up * g.lift * leg * some, z), turn);
            }
            let bob = goes * g.nods * if g.once > 0.03 { (TAU * (round - 0.3)).cos() } else { (2.0 * TAU * (round - 0.1)).cos() };
            neck = match pose {
                Pose::Graze if !r.trunk => {
                    look += 0.22 * (time * 0.31).sin();
                    open = 0.1 * (time * 5.2).sin().max(0.0);
                    Neck::To(0.02 + 0.03 * leg * (time * 0.9).sin().max(0.0), 1.05)
                }
                Pose::Low if !r.trunk => Neck::To(0.03 * leg, 0.8),
                Pose::Browse => Neck::Turned(-0.45 + 0.05 * (time * 0.8).sin(), -0.1, -0.45),
                Pose::Call => {
                    open = 0.14 + 0.36 * (time * if paws { 7.0 } else { 2.2 }).sin().abs();
                    if paws { Neck::Turned(-0.15, 0.0, -0.1) } else { Neck::Turned(0.25, -0.1, -0.35) }
                }
                Pose::Swim => Neck::Turned(-0.15, 0.0, -0.1),
                // In a run the neck goes forward.
                _ => {
                    Neck::Turned(0.02 * breath + bob + 0.38 * quick * if paws { 1.2 } else { 1.0 }, 0.08 * quick, 0.05 * bob - 0.15 * quick)
                }
            };
            tail.0 = 0.45 * quick * if paws { 0.7 } else { 1.0 };
        }
    }

    // The neck. If the ground is too far for it, the front goes down as well.
    let (root, top, poll) = (at(NECK), at(NECK_TOP), at(HEAD));
    let rest = (r.muzzle - poll).to_angle();
    let (n, n_top, face) = match neck {
        Neck::Turned(a, b, face) => (tip + a, tip + a + b, face),
        Neck::To(height, face) => {
            let turned = Vec2::new(-face.sin(), face.cos()).to_angle() - rest;
            let reach = |shift: Vec2, tip: f32, a: f32| {
                let base = body + shift + spun(root - body, tip);
                (base + spun(top - root, tip + a) + spun(poll - top, tip + a * 1.3) + spun(r.muzzle - poll, turned)).x
            };
            let hind = at(UPPER + 2);
            let down = |tip: f32| (hind - body) - spun(hind - body, tip);
            let lowest = 1.9;
            let first = shift;
            while reach(shift, tip, lowest) > height && tip < 0.45 {
                tip += 0.05;
                shift = first + down(tip);
            }
            let (mut low, mut high) = (-1.2, lowest);
            for _ in 0..10 {
                let mid = (low + high) / 2.0;
                if reach(shift, tip, mid) > height { low = mid } else { high = mid }
            }
            (tip + low, tip + low * 1.3, turned)
        }
    };
    let bend = |part: f32| sway(look * part);
    t.shift = Vec3::new(0.0, shift.x, shift.y);
    t.set(BODY, tilt(side) * nod(tip));
    t.set(RUMP, nod(rump));
    t.set(NECK, bend(0.35) * nod(n - tip));
    t.set(NECK_TOP, bend(0.35) * nod(n_top - n));
    t.set(HEAD, bend(0.3) * nod(face - if side == 0.0 { n_top } else { 0.0 }));
    t.set(JAW, nod(open));

    // Tail and ears.
    let much = b.tail.max(if pose == Pose::Limp { 0.0 } else { 0.05 }) * f32::from(u8::from(pose != Pose::Limp));
    let (fast, wide) = if r.wags { (3.0 + 7.0 * b.tail, 0.75) } else { (2.1, 0.6) };
    let wag = much * wide * (time * fast).sin();
    let (mut hangs, mut ends) = (tail.0 - tip * 0.6, tail.1);
    if side == 0.0 && pose != Pose::Swim {
        // A long one lies on the ground behind who lies down.
        let piece = at(TAIL_END) - at(TAIL);
        let (rest, long, hips) = (piece.to_angle(), piece.length(), tip + rump);
        let thick = r.foot * 0.5;
        let loin = body + shift + spun(at(RUMP) - body, tip);
        let from = loin.x + spun(at(TAIL) - at(RUMP), hips).x - thick;
        let first = over_ground(rest + hips + hangs, from, long, -1.0);
        let second = over_ground(first + ends, from + long * first.cos(), long * 1.1, -1.0);
        (hangs, ends) = (first - rest - hips, second - first);
    }
    t.set(TAIL, sway(wag) * nod(hangs));
    t.set(TAIL_END, sway(wag * 1.2) * nod(ends));
    for i in 0..2 {
        // Now and then one twitches.
        let flick = ((time * 0.7 + i as f32 * 2.1).sin() * 9.0 - 8.0).max(0.0) * (time * 31.0).sin();
        let back = if matches!(pose, Pose::Rear | Pose::Buck) { -0.7 } else { 0.0 };
        // Hanging ears lie beside a head that lies on the ground.
        let aside = if r.hangs && pose == Pose::Sleep { [1.1, -1.1][i] } else { 0.0 };
        t.set(EARS + i, tilt(aside) * nod(back) * sway(0.35 * flick));
    }
    if r.trunk {
        let slow = |k: usize| 0.1 * (time * 1.1 - k as f32 * 0.8).sin();
        // Over level ground it hangs down whatever the head does; a hand's end that rolls in.
        let each = match pose {
            Pose::Graze | Pose::Low => [0.12, 0.1, -0.35, -0.9],
            Pose::Call | Pose::Rear | Pose::Display => [-1.2, -0.5, -0.5, -0.3],
            Pose::Browse => [-0.9, -0.55, -0.4, 0.6],
            Pose::Limp => [0.0, 0.1, 0.2, 0.2],
            _ => [0.05, -0.04, -0.12, -0.3],
        };
        let nose = body + shift + spun(root - body, tip) + spun(top - root, n) + spun(poll - top, n_top);
        let mut from = nose.x + spun(at(TRUNK) - poll, face).x;
        // From straight down; what does not find room lies forward on the ground.
        let (mut sum, mut last) = (0.0, face);
        for (k, a) in each.into_iter().enumerate() {
            sum += a + slow(k);
            let thick = r.hose[1] * (1.0 - 0.155 * k as f32);
            let is = if side == 0.0 { over_ground(PI + sum, from - thick, r.hose[0], 1.0) - PI } else { sum };
            t.set(TRUNK + k, nod(is - last));
            from -= r.hose[0] * is.cos();
            last = is;
        }
    }

    // The legs: from the hip to where the foot must be.
    for (i, l) in legs.into_iter().enumerate() {
        let (up, mid, low) = (at(UPPER + i), at(LOWER + i), at(FOOT + i));
        let from = if i < 2 { tip } else { tip + rump };
        let (wrist, foot) = match l {
            Leg::Loose([a, b, c]) => {
                t.set(UPPER + i, nod(a));
                t.set(LOWER + i, nod(b));
                t.set(FOOT + i, nod(c));
                continue;
            }
            Leg::Foot(at, a) => (at + spun(low - Vec2::new(0.0, r.ground[i]), a), a),
            Leg::Wrist(at, a) => (at, a),
        };
        let h = hip(i, shift, tip, rump);
        let (a, c) = (up.distance(mid), mid.distance(low));
        let way = wrist - h;
        // Elbows point back, knees forward.
        let (d, knee) = bent(way, a, c, if i < 2 { 1.0 } else { -1.0 }, leg);
        let end = h + way.normalize_or(Vec2::NEG_X) * d;
        let one = turn((mid - up).to_angle(), knee);
        let two = turn((low - mid).to_angle(), (end - h - Vec2::from_angle(knee) * a).to_angle());
        t.set(UPPER + i, nod(one - from));
        t.set(LOWER + i, nod(two - one));
        t.set(FOOT + i, nod(foot - two));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{luck::Luck, pose::Posed};

    #[test]
    fn a_foot_that_carries_stays_where_it_is() {
        // Every gait of a horse: a foot on the ground moves back under it as fast as it goes forward.
        let m = FourLegs::hoofed(1.55).model();
        let mut posed = Posed::default();
        for speed in [1.2, 3.4, 5.6, 9.5] {
            let mut b = Beast::new(Vec3::ZERO, 0.0, &mut Luck(1));
            (b.size, b.beat, b.pace, b.phase) = (1.0, 0.0, speed, 0.0);
            b.velocity = Vec3::Z * speed;
            let dt = 0.004;
            let mut before: Option<Vec3> = None;
            let mut still = 0;
            for _ in 0..500 {
                b.at.z += speed * dt;
                b.phase += speed * dt / stride(m.build.leg, speed) * TAU;
                posed.set(&m, &b, 0.0, |_| {});
                let foot = posed.point(&m, FOOT, Vec3::new(m.joints[FOOT].place.x, 0.0, m.joints[FOOT].place.z));
                if let Some(was) = before
                    && was.y < 0.004
                    && foot.y < 0.004
                {
                    assert!((foot.z - was.z).abs() < 0.45 * speed * dt, "slides at {speed}: {}", foot.z - was.z);
                    still += 1;
                }
                before = Some(foot);
            }
            assert!(still > 40, "never stands at {speed}: {still}");
        }
    }
}
