//! Their shapes. [`alligator`], [`crocodile`] and [`hatchling`] are there for other crates too: a zoo, a sign, a show case.

use glam::{Vec2, Vec3};
use oc_beasts::{
    Beast, Bird, Build, Coat, Ears, Feet, FourLegs, Long, Model, Part, Pattern, Plumage, Pose, Region, Tail, Turns,
    long::joint::{HEAD, HOOD, JAW, LEGS, PIECES},
    nod, ring,
    shape::{Joint, shade},
};
use std::f32::consts::FRAC_PI_2;

/// The lengths the models are made in; a longer or shorter animal is drawn at another size.
pub const LENGTH: f32 = 2.6;
pub const GIANT: f32 = 4.6;
pub const YOUNG: f32 = 0.34;

/// Where the eyes sit, for the joint [`HEAD`]: beside the middle, over the head's joint, and before it, as shares of the head.
const EYE: Vec3 = Vec3::new(0.27, 0.62, 0.34);

fn head_of(l: &Long) -> Vec3 {
    Vec3::new(l.head[1], l.head[2], l.head[0])
}

/// Where the eyes are in the standing model, a little out of the skin: where a lamp finds them.
pub fn eyes(l: &Long, m: &Model) -> [Vec3; 2] {
    [1.0, -1.0].map(|x| m.joints[HEAD].place + EYE * head_of(l) * Vec3::new(x, 1.32, 1.06))
}

/// What a floating one shows: eyes and nostrils on knobs above the flat head. Without them the water would cover all of it.
fn knobs(m: &mut Model, l: &Long, teeth: bool) {
    let (base, head) = (m.joints[HEAD].place, head_of(l));
    let coat = l.coat;
    let r = head.y * 0.24;
    let brow = |x: f32| base + EYE * head * Vec3::new(x, 1.0, 1.0);
    // Two thin points, for a tooth: narrow at the tip, seen from both sides.
    let tooth = |p: &mut Part, root: Vec3, tip: Vec3| {
        let t = Vec3::Z * head.y * 0.09;
        p.leaf([root - t, root + t, tip, tip], 0xe9e2c9);
    };
    m.near(HEAD, |p: &mut Part| {
        let nose = base + Vec3::new(0.0, head.y * 0.2, head.z * 0.94);
        p.bar(nose - Vec3::Z * r, [r * 1.3, r * 0.5], nose + Vec3::Z * r, [r * 1.1, r * 0.7], shade(coat.over, 0.75));
        for x in [1.0, -1.0] {
            let at = brow(x);
            p.bar(at - Vec3::Z * r * 1.8, [r * 0.7, r * 0.6], at + Vec3::Z * r * 1.3, [r, r], shade(coat.over, 0.85));
            let at = at + Vec3::new(x * r * 0.75, r * 0.1, r * 0.4);
            p.bar(at - Vec3::Z * r * 0.6, [r * 0.45; 2], at + Vec3::Z * r * 0.6, [r * 0.45; 2], coat.eye);
            // Teeth along the upper lip; a crocodile shows more of them with its mouth shut.
            for i in 0..if teeth { 5 } else { 3 } {
                let z = head.z * (0.5 + 0.1 * i as f32);
                let wide = head.x * 0.5 * (1.0 - (1.0 - l.snout) * ((z / head.z - 0.45) / 0.27).clamp(0.0, 1.0)) * 0.97;
                let root = base + Vec3::new(x * wide, -head.y * if teeth { 0.12 } else { 0.2 }, z);
                tooth(p, root, root - Vec3::Y * head.y * 0.22);
            }
        }
    });
    // From far away the brows are two small slopes: more would be too many points.
    m.far(HEAD, |p: &mut Part| {
        for x in [1.0, -1.0] {
            let (at, up, side) = (brow(x), Vec3::Y * r, Vec3::X * r);
            let (front, back) = (at + Vec3::Z * r * 1.4, at - Vec3::Z * r * 1.8);
            p.face([front - side - up, front + side - up, at + side + up, at - side + up], coat.eye);
            p.face([at - side + up, at + side + up, back + side - up, back - side - up], shade(coat.over, 0.85));
        }
    });
    m.near(JAW, |p: &mut Part| {
        for x in [1.0, -1.0] {
            for i in 0..3 {
                let root = base + Vec3::new(x * head.x * 0.36 * l.snout, -head.y * 0.2, head.z * (0.58 + 0.13 * i as f32));
                tooth(p, root, root + Vec3::Y * head.y * 0.2);
            }
        }
    });
}

pub fn alligator_measures() -> Long {
    let l = LENGTH;
    Long {
        wide: l * 0.17,
        head: [l * 0.2, l * 0.128, l * 0.062],
        snout: 0.95,
        ridge: l * 0.017,
        coat: Coat { eye: 0xc7b24a, ..Coat::plain(0x2c3226, 0x3a402c, 0xa79d78) },
        legs: l * 0.066,
        belly: 0.44,
        ..Long::crocodile(l)
    }
}
pub fn crocodile_measures() -> Long {
    let l = LENGTH;
    Long {
        wide: l * 0.145,
        head: [l * 0.225, l * 0.1, l * 0.058],
        snout: 0.46,
        ridge: l * 0.015,
        coat: Coat { eye: 0xd8cf8a, ..Coat::plain(0x82805a, 0x97936a, 0xd6cda6) },
        legs: l * 0.066,
        belly: 0.44,
        ..Long::crocodile(l)
    }
}
pub fn giant_measures() -> Long {
    let l = GIANT;
    Long {
        wide: l * 0.185,
        neck: 0.82,
        head: [l * 0.205, l * 0.14, l * 0.066],
        snout: 1.0,
        ridge: l * 0.021,
        coat: Coat {
            eye: 0xc7b24a,
            mark: 0x3d4628,
            pattern: Pattern::Patches { share: 0.34, size: 0.6 },
            ..Coat::plain(0x20241c, 0x2c3022, 0x8d8566)
        },
        legs: l * 0.066,
        belly: 0.44,
        ..Long::crocodile(l)
    }
}
pub fn hatchling_measures() -> Long {
    let l = YOUNG;
    Long {
        head: [l * 0.21, l * 0.13, l * 0.085],
        snout: 0.9,
        ridge: 0.0,
        coat: Coat {
            mark: 0xc9ac48,
            eye: 0xe0c860,
            pattern: Pattern::Stripes { every: 0.055, share: 0.32 },
            ..Coat::plain(0x343a28, 0x424930, 0xb5a97c)
        },
        legs: l * 0.066,
        belly: 0.44,
        ..Long::crocodile(l)
    }
}

/// The middle piece of the body; the neck is as many joints further on.
const HALF: usize = PIECES / 2;
/// Inside the mouth.
const PINK: u32 = 0x9c5654;

/// Half the width and half the height at a place from the neck (0) to the end of the tail (1), as the kit has it.
fn thick(l: &Long, t: f32) -> Vec2 {
    let k = if t < l.belly {
        l.neck + (1.0 - l.neck) * (t / l.belly * FRAC_PI_2).sin()
    } else {
        1.0 + (l.tail - 1.0) * ((t - l.belly) / (1.0 - l.belly)).powf(1.25)
    };
    Vec2::new(l.wide * k, l.wide * l.flat * k) * 0.5
}

/// The kit's lizards stand on posts in the middle of the body. These have the tail and the chin as low as the belly, short bent
/// legs far apart, the hind ones the thicker, and a mouth of their own.
fn low_slung(m: &mut Model, l: &Long) {
    let (trunk, high, y) = (l.length - l.head[0], l.wide * l.flat, m.joints[0].place.y);
    let drop = |t: f32| (high * 0.5 - thick(l, t.clamp(0.0, 1.0)).y) * 0.6;
    for p in m.near.iter_mut().chain(&mut m.far).filter(|p| p.joint < PIECES) {
        let z = m.joints[p.joint].place.z;
        p.verts.iter_mut().for_each(|v| v.at.y -= drop(0.5 - (z + v.at.z) / trunk));
    }
    for j in [HEAD, JAW, HOOD] {
        m.joints[j].place.y -= drop(0.0);
    }
    let own = |p: &Part| p.joint != JAW && p.joint < LEGS;
    m.near.retain(own);
    m.far.retain(own);

    let (base, head, coat) = (m.joints[HEAD].place, head_of(l), l.coat);
    let inside = move |x: f32, y: f32, z: f32| base + Vec3::new(x, y, z) * head;
    let jaw = |p: &mut Part, top: u32| {
        let skin = |_: Vec3, n: Vec3| if n.y > 0.5 { top } else { shade(coat.side, if n.y > -0.5 { 0.8 } else { 1.0 }) };
        let (back, tip) = ([head.x * 0.4, head.y * 0.16], [head.x * 0.36 * l.snout, head.y * 0.1]);
        p.bar(inside(0.0, -0.32, 0.02), back, inside(0.0, -0.32, 0.96), tip, skin);
    };
    let (wide, narrow) = (0.33, 0.3 * l.snout);
    m.far(JAW, |p: &mut Part| jaw(p, PINK));
    m.near(JAW, |p: &mut Part| {
        jaw(p, shade(coat.side, 0.8));
        let (a, b) = ((-0.15, 0.05), (-0.21, 0.94));
        p.face([inside(-wide, a.0, a.1), inside(-narrow, b.0, b.1), inside(narrow, b.0, b.1), inside(wide, a.0, a.1)], PINK);
    });
    m.near(HEAD, |p: &mut Part| {
        let (a, b) = ((-0.46, 0.3), (-0.29, 0.96));
        let roof = [inside(wide, a.0, a.1), inside(narrow, b.0, b.1), inside(-narrow, b.0, b.1), inside(-wide, a.0, a.1)];
        p.face(roof, shade(PINK, 0.85));
    });

    // So far out that the feet are on the ground when the belly is, with the legs drawn up as the kit does it.
    let (clear, hip) = (y - high * 0.5, y - high * 0.16);
    let out = (clear - 0.1 * hip) / 0.435 * 1.22;
    for i in 0..4 {
        let (hind, x) = (i > 1, if i % 2 == 0 { 1.0 } else { -1.0 });
        let t = if hind { 0.54 } else { 0.17 };
        let piece = (t * PIECES as f32) as usize;
        let from = Vec3::new(x * thick(l, t).x * 0.85, hip, trunk * (0.5 - t));
        m.joints[LEGS + i] = Joint { parent: if piece <= HALF { HALF - piece } else { piece }, place: from };
        let r = l.leg_thick * if hind { 0.62 } else { 0.48 };
        let knee = from + Vec3::new(x * 0.95, 0.12, if hind { 0.55 } else { -0.45 }) * out;
        let foot = Vec3::new(from.x + x * out * 1.12, 0.0, knee.z + out * if hind { -0.5 } else { 0.55 });
        let toes = foot + Vec3::new(x * 1.4, 0.25, if hind { 3.4 } else { 2.6 }) * r;
        m.both(LEGS + i, |p: &mut Part| {
            p.bar(from, [r * 1.5, r * 1.2], knee, [r * 0.95; 2], coat.on(Region::Thigh));
            p.bar(knee + Vec3::Y * r * 0.5, [r * 0.9; 2], foot + Vec3::Y * r * 0.5, [r * 0.65; 2], coat.on(Region::Leg));
            let heel = foot + Vec3::new(0.0, 0.35, -0.8) * r;
            p.bar(heel, [r * 0.7, r * 0.35], toes, [r * if hind { 1.6 } else { 1.5 }, r * 0.22], coat.on(Region::Leg));
        });
    }
}

/// What the kit's poses do not do: a resting one has its chin on the ground, and one that warns throws its head up. The lower jaw
/// stays nearly level then. `open` is from 0 to 1.
pub fn mouth(t: &mut Turns, b: &Beast, open: f32) {
    let rest = if b.pose == Pose::Lie { b.changed() * (1.0 - open) } else { 0.0 };
    t.more(HALF - 1, nod(0.04 * rest));
    t.more(HALF, nod(0.08 * rest - 0.13 * open));
    t.more(HEAD, nod(-0.12 * rest - 0.5 * open));
    t.more(JAW, nod(0.58 * open));
}

fn made(l: &Long, teeth: bool) -> Model {
    let mut m = l.model();
    low_slung(&mut m, l);
    knobs(&mut m, l, teeth);
    m
}
/// Broad dark snout; 2.6 m long at size 1.
pub fn alligator() -> Model {
    made(&alligator_measures(), false)
}
/// Paler, with a narrow snout; 2.6 m long at size 1.
pub fn crocodile() -> Model {
    made(&crocodile_measures(), true)
}
/// The old one: 4.6 m long at size 1.
pub fn giant() -> Model {
    made(&giant_measures(), false)
}
/// As long as a hand and a half, with yellow bands.
pub fn hatchling() -> Model {
    made(&hatchling_measures(), false)
}

/// Tape round a shut snout: for the joint [`HEAD`], counted from that joint.
pub fn tape() -> Part {
    let head = head_of(&alligator_measures());
    let mut p = Part::default();
    for z in [0.62, 0.78] {
        let at = Vec3::new(0.0, -head.y * 0.14, head.z * z);
        p.bar(at - Vec3::Z * 0.028, [head.x * 0.55, head.y * 0.52], at + Vec3::Z * 0.028, [head.x * 0.55, head.y * 0.5], 0xb9bcc0);
    }
    p
}

fn thing(wide: f32, high: f32) -> Model {
    let mut build = Build::of(Feet::None, wide, wide, high, 0.01);
    (build.near, build.seen) = (45.0, 130.0);
    Model::new(build, Vec3::ZERO)
}

/// A heap of rotting reeds as high as a table, warm enough to hatch eggs.
pub fn nest() -> Model {
    let mut m = thing(2.4, 0.7);
    let reeds = |at: Vec3, n: Vec3| {
        let k = ((at.x * 7.3).sin() + (at.z * 6.1 + at.y * 9.0).cos()) * 0.12 + n.y * 0.12;
        shade(0x7a6a3e, 0.88 + k)
    };
    let rings = [
        ring([0.0, -0.25, 0.0], [1.35, 1.25]),
        ring([0.05, 0.22, 0.0], [1.05, 1.0]),
        ring([0.0, 0.5, 0.04], [0.66, 0.6]),
        ring([0.0, 0.66, 0.0], [0.24, 0.24]),
    ];
    m.far(0, |p| p.loft(&rings, 6, reeds));
    m.near(0, |p| {
        p.loft(&rings, 8, reeds);
        // Stalks that stick out all round.
        for i in 0..18 {
            let a = i as f32 * 2.4;
            let (r, y) = (0.55 + 0.4 * ((i * 7 % 5) as f32 / 5.0), 0.5 - 0.42 * ((i * 7 % 5) as f32 / 5.0));
            let foot = Vec3::new(a.sin() * r, y, a.cos() * r);
            let tip = foot + Vec3::new(a.sin() * 0.3, 0.12 + 0.05 * (i % 3) as f32, a.cos() * 0.3);
            p.bar(foot - (tip - foot) * 0.5, [0.022; 2], tip, [0.012; 2], if i % 3 == 0 { 0x5e6b34 } else { 0x9a8850 });
        }
    });
    m
}

/// Bottom of a warning board, its width and its height.
pub const BOARD: (f32, f32, f32) = (1.1, 0.95, 0.68);

/// Yellow, with a head that has more teeth than any real one.
pub fn board() -> Model {
    let mut m = thing(1.0, 1.8);
    let (foot, wide, high) = BOARD;
    let front = |x: f32, y: f32, z: f32| Vec3::new(x * wide, foot + y * high, 0.03 + z);
    m.both(0, |p: &mut Part| {
        p.bar([0.0, -0.4, 0.0], [0.05; 2], [0.0, foot + 0.1, 0.0], [0.05; 2], 0x6b5a44);
        p.bar([0.0, foot, 0.0], [wide / 2.0, 0.025], [0.0, foot + high, 0.0], [wide / 2.0, 0.025], 0xe0b23a);
        let mut flat = |a: (f32, f32), b: (f32, f32), z: f32, colour: u32| {
            p.face([front(a.0, a.1, z), front(b.0, a.1, z), front(b.0, b.1, z), front(a.0, b.1, z)], colour);
        };
        // Its left on the reader's right: both jaws, the eye, the water.
        flat((-0.4, 0.56), (0.22, 0.72), 0.002, 0x24221f);
        flat((0.1, 0.3), (0.42, 0.84), 0.002, 0x24221f);
        flat((-0.4, 0.3), (0.22, 0.4), 0.002, 0x24221f);
        flat((0.2, 0.7), (0.27, 0.77), 0.004, 0xe0b23a);
        flat((-0.44, 0.1), (0.44, 0.17), 0.002, 0x24221f);
        for i in 0..5 {
            let x = -0.38 + 0.1 * i as f32;
            flat((x, 0.48), (x + 0.045, 0.56), 0.003, 0xf2ead2);
        }
    });
    m
}

/// White, long legs: they stand in the reeds until something under them moves.
pub fn egret() -> Model {
    Bird { plumage: Plumage { beak: 0xe0a83a, legs: 0x35322c, ..Plumage::plain(0xeeece4, 0xf5f3ec) }, ..Bird::wader(0.38) }.model()
}
pub fn duck() -> Model {
    Bird { plumage: Plumage { head: 0x1f5a3a, neck: 0x1f5a3a, ..Bird::waterfowl(0.34).plumage }, ..Bird::waterfowl(0.34) }.model()
}
pub fn boar() -> Model {
    FourLegs {
        chest: [0.3, 0.42],
        waist: [0.3, 0.38],
        hips: [0.24, 0.32],
        length: 0.85,
        neck: [0.24, 0.3, 0.24],
        neck_up: 0.0,
        head: [0.38, 0.17, 0.19],
        face: 0.45,
        ears: Ears::Up,
        ear: [0.09, 0.07],
        tail: Tail::Tuft,
        tail_size: [0.25, 0.02],
        tail_up: -1.0,
        coat: Coat { pattern: Pattern::Mottled, ..Coat::plain(0x3a3029, 0x44392f, 0x2f2822) },
        ..FourLegs::hoofed(0.62)
    }
    .model()
}
