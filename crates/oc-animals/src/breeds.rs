//! The breeds of dogs and cats, drawn with the kit for animals. The measures of most are those of our own `creature-kit`.
//! [`Creature::coat`](crate::creature::Creature) is the number of the breed.

use crate::creature::{Creature, Kind, Pose};
use glam::Vec3;
use oc_beasts::{
    Coat, Ears, FourLegs, Mane, Model, Pattern, Tail,
    four::joint::{FOOT, HEAD, TAIL_END},
    shape::ring,
};
use std::sync::LazyLock;

pub struct Breed {
    /// As a list shows it.
    pub name: &'static str,
    pub model: Model,
    /// How high it barks: 1 is a dog of middle size.
    pub voice: f32,
    /// Metres a second as fast as it can.
    pub runs: f32,
}
impl Breed {
    /// How it goes with a body of this height.
    fn new(name: &'static str, shape: FourLegs, runs: f32) -> Breed {
        Breed { name, model: shape.model(), voice: (0.52 / shape.withers).powf(0.45).clamp(0.75, 1.5), runs }
    }
    /// What tells it from another from afar: height, length, height of the back, legs, and width, in metres.
    pub fn outline(&self) -> [f32; 5] {
        let m = &self.model;
        let points = m.near.iter().flat_map(|p| p.verts.iter().map(|v| Vec3::from(v.at) + m.joints[p.joint].place));
        let (low, high) = points.fold((Vec3::MAX, Vec3::MIN), |(low, high), p| (low.min(p), high.max(p)));
        [high.y - low.y, high.z - low.z, m.build.high, m.build.leg, high.x - low.x]
    }
    /// How different two of them look; under 0.12 one takes them for the same.
    pub fn differs(&self, other: &Breed) -> f32 {
        let (a, b) = (self.outline(), other.outline());
        (0..5).map(|k| ((a[k] - b[k]) / a[k].max(b[k])).abs()).sum()
    }
}

pub fn dogs() -> &'static [Breed] {
    static ALL: LazyLock<Vec<Breed>> = LazyLock::new(make_dogs);
    &ALL
}
pub fn cats() -> &'static [Breed] {
    static ALL: LazyLock<Vec<Breed>> = LazyLock::new(make_cats);
    &ALL
}
/// The breed of a dog or a cat; nothing for the others.
pub fn of(kind: Kind, coat: u8) -> Option<&'static Breed> {
    let all = match kind {
        Kind::Dog => dogs(),
        Kind::Cat => cats(),
        _ => return None,
    };
    all.get(usize::from(coat) % all.len())
}
/// How many coats a kind has.
pub fn coats(kind: Kind) -> usize {
    match kind {
        Kind::Dog => dogs().len(),
        Kind::Cat => cats().len(),
        _ => 4,
    }
}

/// The same pose in the kit's words.
pub fn pose(c: &Creature) -> oc_beasts::Pose {
    use oc_beasts::Pose as Kit;
    match c.pose {
        Pose::Sit => Kit::Sit,
        Pose::Lie => Kit::Lie,
        Pose::Low => Kit::Low,
        Pose::Call => Kit::Call,
        Pose::Limp => Kit::Limp,
        Pose::Swim => Kit::Swim,
        _ => Kit::Stand,
    }
}

const WHITE: u32 = 0xefebe2;

fn make_dogs() -> Vec<Breed> {
    let new = Breed::new;
    vec![
        new("TERRIER", terrier(), 7.0),
        new("BEAGLE", beagle(), 7.4),
        new("COLLIE", collie(), 8.6),
        new("LABRADOR", labrador(), 7.8),
        new("SHEPHERD", shepherd(), 8.4),
        new("HUSKY", husky(), 8.4),
        new("DACHSHUND", dachshund(), 5.0),
        new("GREYHOUND", greyhound(), 12.0),
        clipped(new("POODLE", poodle(), 7.8)),
        new("BULLDOG", bulldog(), 5.6),
        new("CORGI", corgi(), 6.0),
        new("GREAT DANE", dane(), 9.0),
        new("MONGREL", mongrel(), 7.6),
    ]
}

fn terrier() -> FourLegs {
    let coat = Coat {
        mark: 0xa0622f,
        pattern: Pattern::Own(|p| p.z > 0.17 && p.y > 0.24 || p.z < -0.05 && p.y > 0.2),
        ears: 0x8a5228,
        blaze: 0xf6f3ec,
        ..Coat::plain(0xf0ece4, 0xe8e2d6, 0xd2cabb)
    };
    FourLegs {
        length: 0.31,
        chest: [0.12, 0.145],
        waist: [0.105, 0.12],
        hips: [0.115, 0.125],
        head: [0.135, 0.078, 0.08],
        muzzle: [0.45, 0.044, 0.044],
        ears: Ears::Tipped,
        ear: [0.058, 0.042],
        tail_size: [0.12, 0.024],
        tail_up: 1.15,
        coat,
        ..FourLegs::pawed(0.28)
    }
}
fn beagle() -> FourLegs {
    let coat = Coat {
        mark: 0x201b19,
        pattern: Pattern::Saddle { low: 0.55 },
        legs: WHITE,
        muzzle: WHITE,
        blaze: WHITE,
        ears: 0x7e4720,
        tail: 0x3a2a20,
        ..Coat::plain(0xa8662e, 0x9e5e2a, WHITE)
    };
    FourLegs {
        length: 0.43,
        chest: [0.165, 0.195],
        legs: [0.055, 0.04, 0.052],
        head: [0.17, 0.1, 0.1],
        muzzle: [0.46, 0.058, 0.06],
        ears: Ears::Hang,
        ear: [0.125, 0.08],
        tail_size: [0.25, 0.032],
        tail_up: 1.05,
        coat,
        ..FourLegs::pawed(0.37)
    }
}
fn collie() -> FourLegs {
    let coat = Coat { legs: WHITE, muzzle: WHITE, blaze: WHITE, mane: WHITE, tail: 0x1f1c1b, ..Coat::plain(0x201d1c, 0x262221, WHITE) };
    FourLegs {
        length: 0.6,
        chest: [0.19, 0.25],
        wool: 0.022,
        mane: Mane::Bib(0.07),
        head: [0.21, 0.105, 0.105],
        muzzle: [0.5, 0.05, 0.052],
        ears: Ears::Tipped,
        ear: [0.09, 0.062],
        tail: Tail::Bush,
        tail_size: [0.42, 0.115],
        tail_up: -0.6,
        coat,
        ..FourLegs::pawed(0.53)
    }
}
fn labrador() -> FourLegs {
    FourLegs {
        length: 0.62,
        chest: [0.235, 0.285],
        waist: [0.21, 0.235],
        legs: [0.08, 0.055, 0.075],
        head: [0.235, 0.14, 0.14],
        muzzle: [0.46, 0.08, 0.082],
        ears: Ears::Hang,
        ear: [0.11, 0.085],
        tail_size: [0.38, 0.06],
        tail_up: 0.05,
        coat: Coat { ears: 0xb98d4f, muzzle: 0xcda366, ..Coat::plain(0xd8b27a, 0xd0a86c, 0xe2c698) },
        ..FourLegs::pawed(0.56)
    }
}
fn shepherd() -> FourLegs {
    let coat = Coat {
        mark: 0x1f1a18,
        pattern: Pattern::Saddle { low: 0.42 },
        muzzle: 0x2c2320,
        ears: 0x4a3524,
        tail: 0x3a2c22,
        ..Coat::plain(0xb07a42, 0xa8723c, 0xc09a68)
    };
    FourLegs {
        croup: 0.56,
        length: 0.72,
        chest: [0.215, 0.29],
        neck_up: 0.85,
        head: [0.25, 0.125, 0.125],
        muzzle: [0.5, 0.066, 0.066],
        ears: Ears::Up,
        ear: [0.13, 0.078],
        tail: Tail::Bush,
        tail_size: [0.44, 0.1],
        tail_up: -1.0,
        coat,
        ..FourLegs::pawed(0.62)
    }
}
fn husky() -> FourLegs {
    let coat = Coat {
        legs: 0xe6e3da,
        muzzle: 0xe6e3da,
        mane: 0xe6e3da,
        ears: 0x3a3b3f,
        eye: 0x6fa3cc,
        tail: 0x8b8c90,
        ..Coat::plain(0x4a4b50, 0x6a6b70, 0xeeece8)
    };
    FourLegs {
        length: 0.6,
        chest: [0.2, 0.26],
        wool: 0.028,
        mane: Mane::Bib(0.06),
        head: [0.21, 0.13, 0.125],
        muzzle: [0.45, 0.066, 0.064],
        ears: Ears::Up,
        ear: [0.085, 0.068],
        tail: Tail::Curl,
        tail_size: [0.44, 0.1],
        coat,
        ..FourLegs::pawed(0.57)
    }
}
fn dachshund() -> FourLegs {
    FourLegs {
        croup: 0.235,
        length: 0.47,
        chest: [0.135, 0.145],
        waist: [0.12, 0.125],
        hips: [0.125, 0.13],
        neck: [0.11, 0.105, 0.08],
        head: [0.175, 0.078, 0.082],
        muzzle: [0.54, 0.042, 0.042],
        legs: [0.044, 0.036, 0.046],
        thigh: 0.085,
        ears: Ears::Hang,
        ear: [0.095, 0.062],
        tail_size: [0.23, 0.024],
        tail_up: 0.25,
        coat: Coat { ears: 0x6b3216, ..Coat::plain(0x9a4a22, 0x8e4420, 0xa65c34) },
        ..FourLegs::pawed(0.24)
    }
}
fn greyhound() -> FourLegs {
    FourLegs {
        croup: 0.7,
        length: 0.74,
        chest: [0.17, 0.32],
        waist: [0.12, 0.165],
        hips: [0.155, 0.22],
        neck: [0.3, 0.16, 0.11],
        neck_up: 1.0,
        head: [0.28, 0.098, 0.105],
        muzzle: [0.56, 0.048, 0.052],
        legs: [0.055, 0.034, 0.055],
        thigh: 0.18,
        ears: Ears::Tipped,
        ear: [0.07, 0.042],
        tail_size: [0.5, 0.026],
        tail_up: -1.0,
        coat: Coat { muzzle: 0x6e7278, ..Coat::plain(0x8e9298, 0x868a90, 0xa9adb1) },
        ..FourLegs::pawed(0.7)
    }
}
fn poodle() -> FourLegs {
    let hair = 0xe3d6c4;
    FourLegs {
        length: 0.52,
        chest: [0.16, 0.2],
        waist: [0.12, 0.14],
        hips: [0.13, 0.15],
        wool: 0.035,
        neck: [0.2, 0.15, 0.12],
        neck_up: 1.15,
        head: [0.215, 0.088, 0.095],
        muzzle: [0.56, 0.046, 0.048],
        legs: [0.05, 0.034, 0.045],
        thigh: 0.13,
        ears: Ears::Hang,
        ear: [0.15, 0.1],
        tail_size: [0.2, 0.024],
        tail_up: 1.25,
        coat: Coat { ears: 0xd6c6b0, ..Coat::plain(hair, 0xd9cab6, 0xc6b69f) },
        ..FourLegs::pawed(0.55)
    }
}
/// The balls of hair on its head, its feet and its tail.
fn clipped(mut poodle: Breed) -> Breed {
    let m = &mut poodle.model;
    let mut ball = |joint: usize, off: Vec3, r: f32| {
        let at = m.joints[joint].place + off;
        let half = |by: f32| [r * by, r * by];
        let up = |by: f32| at + Vec3::Y * r * by;
        let rings = [ring(up(-0.95), half(0.45)), ring(up(-0.4), half(1.0)), ring(up(0.4), half(1.0)), ring(up(0.95), half(0.45))];
        let hair = [0xe9ddcc, 0xddcfbb, 0xc6b69f];
        m.near(joint, |part| part.loft(&rings, 6, hair));
        // Those of the feet are too small to be seen from far away.
        if !(FOOT..FOOT + 4).contains(&joint) {
            m.far(joint, |part| part.loft(&rings, 6, hair));
        }
    };
    ball(HEAD, Vec3::new(0.0, 0.07, 0.03), 0.07);
    ball(TAIL_END, Vec3::new(0.0, 0.1, -0.02), 0.05);
    (0..4).for_each(|i| ball(FOOT + i, Vec3::new(0.0, -0.035, 0.0), 0.04));
    poodle
}
fn bulldog() -> FourLegs {
    let coat = Coat {
        mark: 0xb98148,
        pattern: Pattern::Patches { share: 0.5, size: 0.24 },
        seed: 3,
        muzzle: 0xd9cfc2,
        ears: 0xb07a42,
        ..Coat::plain(0xe9e2d6, 0xe2dacc, 0xcfc5b4)
    };
    FourLegs {
        croup: 0.37,
        length: 0.42,
        chest: [0.27, 0.23],
        waist: [0.2, 0.18],
        hips: [0.19, 0.18],
        neck: [0.075, 0.2, 0.18],
        neck_up: 0.5,
        head: [0.175, 0.185, 0.17],
        muzzle: [0.26, 0.135, 0.11],
        face: 0.05,
        legs: [0.08, 0.062, 0.078],
        thigh: 0.13,
        ears: Ears::Tipped,
        ear: [0.05, 0.05],
        tail_size: [0.05, 0.034],
        coat,
        ..FourLegs::pawed(0.36)
    }
}
fn corgi() -> FourLegs {
    let coat = Coat { legs: WHITE, muzzle: WHITE, blaze: WHITE, mane: WHITE, ears: 0xb06a2e, ..Coat::plain(0xc47f3c, 0xbb7634, WHITE) };
    FourLegs {
        croup: 0.285,
        length: 0.48,
        chest: [0.15, 0.17],
        waist: [0.14, 0.15],
        hips: [0.15, 0.155],
        wool: 0.012,
        neck: [0.1, 0.13, 0.1],
        mane: Mane::Bib(0.04),
        head: [0.165, 0.105, 0.1],
        muzzle: [0.46, 0.046, 0.046],
        legs: [0.05, 0.04, 0.052],
        thigh: 0.1,
        ears: Ears::Up,
        ear: [0.1, 0.07],
        tail_size: [0.04, 0.045],
        coat,
        ..FourLegs::pawed(0.29)
    }
}
fn dane() -> FourLegs {
    let coat = Coat {
        mark: 0x232127,
        pattern: Pattern::Patches { share: 0.34, size: 0.27 },
        seed: 8,
        ears: 0x232127,
        muzzle: 0xcfcac2,
        ..Coat::plain(0xe4e1da, 0xdcd8d0, 0xc6c1b8)
    };
    FourLegs {
        length: 0.82,
        chest: [0.24, 0.37],
        waist: [0.19, 0.25],
        hips: [0.21, 0.27],
        neck: [0.32, 0.23, 0.17],
        neck_up: 0.98,
        head: [0.34, 0.14, 0.16],
        muzzle: [0.52, 0.094, 0.11],
        ears: Ears::Hang,
        ear: [0.1, 0.08],
        tail_size: [0.52, 0.04],
        tail_up: -1.05,
        coat,
        ..FourLegs::pawed(0.8)
    }
}
fn mongrel() -> FourLegs {
    let coat = Coat {
        mark: 0x6a5a48,
        pattern: Pattern::Mottled,
        seed: 5,
        muzzle: 0xb9a88c,
        mane: 0xb9a88c,
        ..Coat::plain(0x8c7a60, 0x84725a, 0xa8977c)
    };
    FourLegs {
        length: 0.48,
        chest: [0.15, 0.2],
        wool: 0.022,
        mane: Mane::Bib(0.05),
        head: [0.19, 0.1, 0.105],
        muzzle: [0.42, 0.072, 0.07],
        ears: Ears::Tipped,
        ear: [0.08, 0.055],
        tail: Tail::Bush,
        tail_size: [0.28, 0.07],
        tail_up: 0.85,
        coat,
        ..FourLegs::pawed(0.43)
    }
}

/// A cat of this height; its back is long and its legs are thin.
fn cat(h: f32) -> FourLegs {
    FourLegs {
        croup: h * 1.02,
        length: h * 1.32,
        chest: [h * 0.42, h * 0.46],
        waist: [h * 0.4, h * 0.42],
        hips: [h * 0.42, h * 0.45],
        neck: [h * 0.26, h * 0.32, h * 0.26],
        neck_up: 0.65,
        head: [h * 0.4, h * 0.34, h * 0.32],
        muzzle: [0.25, h * 0.17, h * 0.15],
        face: 0.1,
        legs: [h * 0.14, h * 0.1, h * 0.135],
        thigh: h * 0.3,
        ear: [h * 0.2, h * 0.17],
        tail_size: [h * 1.12, h * 0.105],
        tail_up: 0.3,
        ..FourLegs::pawed(h)
    }
}

fn make_cats() -> Vec<Breed> {
    let slim = FourLegs {
        length: 0.33,
        chest: [0.084, 0.1],
        waist: [0.076, 0.088],
        hips: [0.085, 0.1],
        neck: [0.09, 0.07, 0.056],
        neck_up: 0.9,
        head: [0.115, 0.072, 0.068],
        muzzle: [0.36, 0.036, 0.034],
        legs: [0.03, 0.021, 0.031],
        ear: [0.068, 0.052],
        tail_size: [0.34, 0.018],
        tail_up: 0.5,
        coat: Coat {
            legs: 0x3a2a22,
            muzzle: 0x3a2a22,
            ears: 0x35261f,
            tail: 0x35261f,
            eye: 0x4f8fd0,
            ..Coat::plain(0xe0d0b0, 0xdac8a6, 0xe8dcc4)
        },
        ..cat(0.265)
    };
    let longhair = FourLegs {
        length: 0.29,
        chest: [0.1, 0.105],
        waist: [0.1, 0.1],
        hips: [0.105, 0.105],
        wool: 0.03,
        neck: [0.045, 0.09, 0.085],
        mane: Mane::Bib(0.05),
        head: [0.09, 0.105, 0.095],
        muzzle: [0.13, 0.05, 0.04],
        legs: [0.05, 0.042, 0.05],
        ear: [0.034, 0.038],
        tail: Tail::Bush,
        tail_size: [0.23, 0.09],
        tail_up: 0.15,
        coat: Coat { eye: 0xc87a1c, tail: 0xe2cfae, mane: 0xf2eadc, ears: 0xd6bf98, ..Coat::plain(0xebddc4, 0xe4d3b6, 0xd8c6a8) },
        ..cat(0.22)
    };
    let forest = FourLegs {
        length: 0.43,
        chest: [0.115, 0.13],
        wool: 0.02,
        mane: Mane::Bib(0.06),
        ear: [0.072, 0.052],
        tail: Tail::Bush,
        tail_size: [0.4, 0.105],
        tail_up: 0.55,
        coat: Coat {
            mark: 0x3c2f24,
            pattern: Pattern::Stripes { every: 0.105, share: 0.42 },
            mane: 0xd2c4aa,
            muzzle: 0xd2c4aa,
            tail: 0x4e3d2d,
            eye: 0xa8b840,
            ..Coat::plain(0x806a50, 0x86705a, 0xcdbfa6)
        },
        ..cat(0.32)
    };
    let bobtail = FourLegs {
        withers: 0.235,
        croup: 0.268,
        length: 0.29,
        tail_size: [0.035, 0.044],
        coat: Coat {
            mark: 0xc0712f,
            pattern: Pattern::Patches { share: 0.45, size: 0.11 },
            seed: 6,
            ears: 0x2b2421,
            tail: 0x2b2421,
            eye: 0xb9a02c,
            ..Coat::plain(0xefe9de, 0xe9e2d5, 0xd8d0c0)
        },
        ..cat(0.24)
    };
    let short = FourLegs {
        length: 0.32,
        croup: 0.178,
        chest: [0.104, 0.105],
        waist: [0.098, 0.098],
        hips: [0.104, 0.104],
        neck: [0.06, 0.078, 0.064],
        head: [0.1, 0.085, 0.078],
        muzzle: [0.25, 0.042, 0.037],
        legs: [0.036, 0.028, 0.036],
        thigh: 0.066,
        ear: [0.048, 0.042],
        tail_size: [0.26, 0.026],
        tail_up: 1.15,
        coat: Coat { legs: WHITE, muzzle: WHITE, eye: 0x9fc04a, ..Coat::plain(0x1f1d1e, 0x242122, WHITE) },
        ..cat(0.17)
    };
    let bare = FourLegs {
        length: 0.31,
        chest: [0.092, 0.115],
        waist: [0.09, 0.11],
        hips: [0.09, 0.105],
        neck: [0.085, 0.066, 0.052],
        neck_up: 0.95,
        head: [0.105, 0.076, 0.07],
        muzzle: [0.28, 0.042, 0.036],
        legs: [0.03, 0.021, 0.032],
        ear: [0.085, 0.066],
        tail_size: [0.29, 0.013],
        tail_up: 0.75,
        coat: Coat { eye: 0x7fb0a0, ears: 0xd8a08e, ..Coat::plain(0xcfa593, 0xc79b89, 0xb98d7c) },
        ..cat(0.255)
    };
    let tabby = FourLegs {
        coat: Coat {
            mark: 0x36322f,
            pattern: Pattern::Stripes { every: 0.07, share: 0.42 },
            eye: 0xa9bf3c,
            tail: 0x5b5650,
            muzzle: 0xcfc8bc,
            ..Coat::plain(0x8b8781, 0x8f8a84, 0xc8c1b6)
        },
        ..cat(0.24)
    };
    let tom = FourLegs {
        length: 0.36,
        chest: [0.125, 0.135],
        waist: [0.12, 0.125],
        neck: [0.05, 0.1, 0.09],
        head: [0.108, 0.105, 0.092],
        legs: [0.044, 0.034, 0.044],
        tail_size: [0.25, 0.036],
        tail_up: -0.3,
        coat: Coat { eye: 0xe0b43a, muzzle: 0xe0a058, ..Coat::plain(0xc47a3a, 0xbd7234, 0xe2bd8c) },
        ..cat(0.255)
    };
    let all = [
        ("TABBY", tabby),
        ("SIAMESE", slim),
        ("LONGHAIR", longhair),
        ("FOREST CAT", forest),
        ("BOBTAIL", bobtail),
        ("SHORTLEG", short),
        ("BARE CAT", bare),
        ("GINGER TOM", tom),
    ];
    all.map(|(name, shape)| Breed::new(name, shape, 8.4)).into()
}
