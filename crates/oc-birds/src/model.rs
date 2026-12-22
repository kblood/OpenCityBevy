//! The shapes. A bird is written down as a few measures, and is built from them out of tapered bars and thin leaves on joints.
//! It stands and looks along +z, with its left at +x and its feet at the origin.

use crate::kinds::Kind;
use glam::{Vec2, Vec3, Vec3A};

// The joints: 0 body, 1 neck, 2 and 3 inner wings, 4 and 5 outer wings, 6 tail, 7 the folded wings, 8 and 9 legs, 10 head.
pub const JOINTS: usize = 11;
pub const BODY: usize = 0;
pub const NECK: usize = 1;
pub const WING: usize = 2;
pub const HAND: usize = 4;
pub const TAIL: usize = 6;
pub const FOLDED: usize = 7;
pub const LEG: usize = 8;
pub const HEAD: usize = 10;

/// Colours: back, breast, belly, head, wing, wing tip, bill, legs.
type Coat = [u32; 8];

/// Something more on the head (seen from its middle) or on the body (seen from its middle): a bar, with its own colour. What does
/// not lie on the middle line is there twice.
struct More(usize, [f32; 3], [f32; 2], [f32; 3], [f32; 2], u32);

struct Build {
    leg: f32,
    /// Half width and half height of the body, its length, and how upright it is carried.
    half: [f32; 2],
    long: f32,
    tilt: f32,
    /// From the breast up and ahead to the head; its half width; the head's half size.
    neck: [f32; 2],
    thick: f32,
    skull: f32,
    /// Length, half width, half height, and how far the point hangs.
    bill: [f32; 4],
    /// Where the wing ends, its half width at the body and at the end, how far the end lies back, and whether it ends in fingers.
    span: f32,
    chord: f32,
    tip: f32,
    sweep: f32,
    fingers: bool,
    /// Length and half width at the end.
    tail: [f32; 2],
    more: &'static [More],
    coats: &'static [Coat],
}

const DARK: u32 = 0x17171a;

const PLAIN: Build = Build {
    leg: 0.045,
    half: [0.045, 0.045],
    long: 0.14,
    tilt: 0.4,
    neck: [0.036, 0.024],
    thick: 0.032,
    skull: 0.031,
    bill: [0.026, 0.011, 0.01, 0.002],
    span: 0.17,
    chord: 0.046,
    tip: 0.022,
    sweep: 0.03,
    fingers: false,
    tail: [0.08, 0.02],
    more: &[],
    coats: &[],
};

fn build(kind: Kind) -> Build {
    match kind {
        Kind::Sparrow => Build {
            // A pale cheek and a dark bib.
            more: &[
                More(HEAD, [0.027, -0.006, -0.012], [0.008, 0.013], [0.027, -0.006, 0.014], [0.008, 0.011], 0xd8d0c2),
                More(HEAD, [0.0, -0.018, 0.012], [0.016, 0.012], [0.0, -0.045, 0.006], [0.02, 0.011], 0x2b2522),
            ],
            coats: &[
                [0x7a5236, 0xa79a8a, 0xc9c0b2, 0x6f4a33, 0x5d3f2b, 0x3a2a20, 0x3a332d, 0x8a6a55],
                [0x8a6a4c, 0xb5a68f, 0xd0c7b6, 0x8a7358, 0x6d523a, 0x46362a, 0x8a7a5c, 0x8a6a55],
            ],
            ..PLAIN
        },
        Kind::Cardinal => Build {
            tilt: 0.55,
            long: 0.15,
            tail: [0.12, 0.022],
            // The crest and the black mask.
            more: &[
                More(HEAD, [0.0, 0.025, 0.005], [0.018, 0.018], [0.0, 0.068, -0.034], [0.004, 0.004], 0xd42a22),
                More(HEAD, [0.0, -0.006, 0.02], [0.026, 0.018], [0.0, -0.006, 0.035], [0.02, 0.016], DARK),
            ],
            bill: [0.028, 0.015, 0.015, 0.004],
            coats: &[
                [0xb8241f, 0xd8322a, 0xd8322a, 0xd42a22, 0xa3211e, 0x6d2220, 0xe88a3a, 0x7a4a3a],
                [0xc22a24, 0xdc3a30, 0xdc3a30, 0xd42a22, 0xab2621, 0x732522, 0xe88a3a, 0x7a4a3a],
            ],
            ..PLAIN
        },
        Kind::Jay => Build {
            long: 0.16,
            tail: [0.13, 0.024],
            // The crest, a black necklace and white on the wings.
            more: &[
                More(HEAD, [0.0, 0.024, 0.004], [0.018, 0.016], [0.0, 0.058, -0.036], [0.005, 0.004], 0x3b78c8),
                More(HEAD, [0.024, -0.01, 0.0], [0.01, 0.018], [0.024, -0.01, 0.024], [0.01, 0.016], 0xe9ecee),
                More(BODY, [0.05, 0.012, -0.03], [0.006, 0.006], [0.044, 0.004, -0.075], [0.006, 0.006], 0xf2f4f6),
            ],
            coats: &[[0x3f7fcf, 0xd3d8dc, 0xe9ecee, 0x3b78c8, 0x2f69bd, 0x1c3f7c, 0x24262b, 0x33343a]],
            ..PLAIN
        },
        Kind::Crow => Build {
            leg: 0.1,
            half: [0.078, 0.08],
            long: 0.27,
            tilt: 0.35,
            neck: [0.06, 0.06],
            thick: 0.052,
            skull: 0.048,
            bill: [0.075, 0.014, 0.019, 0.012],
            span: 0.5,
            chord: 0.115,
            tip: 0.07,
            sweep: 0.05,
            fingers: true,
            tail: [0.17, 0.06],
            // A blue shine on the back.
            more: &[More(BODY, [0.0, 0.074, -0.06], [0.03, 0.008], [0.0, 0.08, 0.05], [0.03, 0.008], 0x39405a)],
            coats: &[[0x1d1f27, 0x1a1b21, 0x16171c, 0x20222b, 0x15161b, 0x0d0e11, 0x101114, 0x141519]],
        },
        Kind::Hawk => Build {
            leg: 0.1,
            half: [0.085, 0.09],
            long: 0.3,
            tilt: 0.85,
            neck: [0.055, 0.03],
            thick: 0.06,
            skull: 0.052,
            bill: [0.036, 0.013, 0.018, 0.024],
            span: 0.62,
            chord: 0.135,
            tip: 0.08,
            sweep: 0.03,
            fingers: true,
            tail: [0.19, 0.095],
            // A brown belt over the pale belly.
            more: &[More(BODY, [0.0, -0.01, 0.02], [0.088, 0.088], [0.0, -0.012, -0.03], [0.084, 0.085], 0x9a7a58)],
            coats: &[
                [0x6b4a30, 0xe2d2b4, 0xe8dcc4, 0x5f4029, 0x5a3d28, 0xb0532e, 0x33302c, 0xe0b53a],
                [0x5c422e, 0xd9c6a4, 0xe2d5ba, 0x523925, 0x4c3423, 0xa84d2a, 0x33302c, 0xe0b53a],
            ],
        },
        Kind::Parrot => Build {
            leg: 0.045,
            half: [0.052, 0.055],
            long: 0.19,
            tilt: 0.7,
            neck: [0.04, 0.026],
            thick: 0.045,
            skull: 0.043,
            bill: [0.03, 0.015, 0.02, 0.03],
            span: 0.29,
            chord: 0.062,
            tip: 0.02,
            sweep: 0.08,
            tail: [0.23, 0.014],
            more: &[More(HEAD, [0.0, 0.004, 0.018], [0.036, 0.034], [0.0, -0.004, 0.044], [0.028, 0.03], 0xb9bcae)],
            coats: &[
                [0x3fae3c, 0x8fd06a, 0xb9e07c, 0x46b542, 0x2f9634, 0x2b5fae, 0xe8a26a, 0x9a8a80],
                [0x4aba40, 0x9ad872, 0xc4e684, 0x50be48, 0x36a038, 0x2f64b4, 0xe8a26a, 0x9a8a80],
            ],
            ..PLAIN
        },
        Kind::Duck => Build {
            leg: 0.07,
            half: [0.105, 0.085],
            long: 0.33,
            tilt: 0.04,
            neck: [0.13, 0.055],
            thick: 0.036,
            skull: 0.044,
            bill: [0.075, 0.022, 0.01, 0.012],
            span: 0.46,
            chord: 0.088,
            tip: 0.028,
            sweep: 0.06,
            fingers: false,
            tail: [0.08, 0.04],
            // A blue mirror on the wing.
            more: &[More(BODY, [0.1, 0.03, -0.06], [0.008, 0.018], [0.09, 0.03, -0.12], [0.008, 0.016], 0x3a62c0)],
            coats: &[
                [0x8a7a66, 0x6b3f2a, 0xc9c2b4, 0x1f7a4c, 0x7a6d5e, 0x4a4038, 0xe0b53a, 0xe07a2c],
                [0x7d6246, 0x92744f, 0xb59a70, 0x8b6f4c, 0x6a5139, 0x47372a, 0xc87f35, 0xe07a2c],
                [0x94846e, 0x733f28, 0xd0c9bb, 0x237f56, 0x807263, 0x4a4038, 0xe0b53a, 0xe07a2c],
            ],
        },
        Kind::Duckling => Build {
            leg: 0.03,
            half: [0.048, 0.043],
            long: 0.12,
            tilt: 0.1,
            neck: [0.045, 0.022],
            thick: 0.026,
            skull: 0.032,
            bill: [0.026, 0.013, 0.007, 0.003],
            span: 0.09,
            chord: 0.03,
            tip: 0.02,
            sweep: 0.01,
            tail: [0.02, 0.012],
            more: &[More(HEAD, [0.0, 0.03, -0.02], [0.016, 0.006], [0.0, 0.03, 0.02], [0.012, 0.006], 0x6b5230)],
            coats: &[[0x7d6234, 0xe8c552, 0xf0d468, 0xe8c552, 0x8a6c38, 0x6b5230, 0x55483a, 0x6b5a40]],
            ..PLAIN
        },
        Kind::Swan => Build {
            leg: 0.13,
            half: [0.18, 0.16],
            long: 0.72,
            tilt: 0.08,
            neck: [0.56, 0.1],
            thick: 0.045,
            skull: 0.055,
            bill: [0.12, 0.024, 0.022, 0.045],
            span: 1.15,
            chord: 0.2,
            tip: 0.09,
            sweep: 0.12,
            fingers: false,
            tail: [0.14, 0.08],
            // The black knob over the bill, and the wings a little raised.
            more: &[
                More(HEAD, [0.0, 0.026, 0.05], [0.018, 0.018], [0.0, 0.02, 0.08], [0.012, 0.012], DARK),
                More(BODY, [0.12, 0.13, 0.12], [0.05, 0.05], [0.06, 0.2, -0.28], [0.035, 0.03], 0xffffff),
            ],
            coats: &[[0xf4f5f2, 0xf0f1ee, 0xdfe2e2, 0xf6f6f2, 0xf8f8f6, 0xeceeec, 0xe0742c, 0x2b2b2d]],
        },
        Kind::Sandpiper => Build {
            leg: 0.085,
            half: [0.042, 0.04],
            long: 0.13,
            tilt: 0.12,
            neck: [0.042, 0.03],
            thick: 0.022,
            skull: 0.026,
            bill: [0.055, 0.005, 0.005, 0.008],
            span: 0.21,
            chord: 0.042,
            tip: 0.014,
            sweep: 0.05,
            tail: [0.045, 0.018],
            coats: &[
                [0xa9a08e, 0xf0eee8, 0xf6f5f1, 0xb3aa98, 0x8f8574, 0x4a4338, 0x201e1c, 0x24221f],
                [0xb4a68c, 0xefece4, 0xf6f5f1, 0xbdaf96, 0x97896f, 0x50483a, 0x201e1c, 0x24221f],
            ],
            ..PLAIN
        },
        Kind::Cormorant => Build {
            leg: 0.1,
            half: [0.1, 0.1],
            long: 0.42,
            tilt: 0.85,
            neck: [0.24, 0.05],
            thick: 0.036,
            skull: 0.038,
            bill: [0.09, 0.01, 0.011, 0.01],
            span: 0.68,
            chord: 0.12,
            tip: 0.06,
            sweep: 0.05,
            fingers: false,
            tail: [0.17, 0.05],
            // The orange throat.
            more: &[More(HEAD, [0.0, -0.022, 0.012], [0.026, 0.02], [0.0, -0.014, 0.062], [0.012, 0.012], 0xe8902e)],
            coats: &[[0x23262a, 0x1c1e22, 0x1c1e22, 0x202226, 0x33342f, 0x141518, 0x8a7a5c, 0x141518]],
        },
        Kind::Osprey => Build {
            leg: 0.12,
            half: [0.09, 0.095],
            long: 0.35,
            tilt: 0.8,
            neck: [0.065, 0.04],
            thick: 0.055,
            skull: 0.053,
            bill: [0.036, 0.012, 0.018, 0.026],
            span: 0.85,
            chord: 0.125,
            tip: 0.075,
            sweep: 0.12,
            fingers: true,
            tail: [0.18, 0.085],
            // The dark stripe through the eye.
            more: &[More(HEAD, [0.05, 0.004, -0.055], [0.008, 0.017], [0.05, 0.004, 0.045], [0.008, 0.012], 0x3a2b20)],
            coats: &[[0x4f3a2a, 0xf3f1ea, 0xf6f5f0, 0xf4f3ee, 0x4a3627, 0x2c211a, 0x26262a, 0xb9c4c4]],
        },
        Kind::Vulture => Build {
            leg: 0.13,
            half: [0.12, 0.12],
            long: 0.4,
            tilt: 0.65,
            neck: [0.035, 0.1],
            thick: 0.045,
            skull: 0.036,
            bill: [0.05, 0.012, 0.016, 0.022],
            span: 0.95,
            chord: 0.2,
            tip: 0.14,
            sweep: 0.02,
            fingers: true,
            tail: [0.2, 0.09],
            // A dark ruff.
            more: &[More(BODY, [0.0, 0.11, 0.11], [0.085, 0.08], [0.0, 0.14, 0.18], [0.058, 0.054], 0x2a211c)],
            coats: &[[0x35291f, 0x2d231b, 0x2a211a, 0xb8443a, 0x33281f, 0x1d1713, 0xe6dcc4, 0xb5a596]],
        },
        Kind::Owl => Build {
            leg: 0.06,
            half: [0.105, 0.105],
            long: 0.24,
            tilt: 1.25,
            neck: [0.07, 0.02],
            thick: 0.085,
            skull: 0.078,
            bill: [0.022, 0.01, 0.018, 0.026],
            span: 0.56,
            chord: 0.13,
            tip: 0.1,
            sweep: 0.02,
            fingers: false,
            tail: [0.1, 0.06],
            // Two pale discs, two yellow eyes and the tufts.
            more: &[
                More(HEAD, [0.04, 0.0, 0.08], [0.036, 0.05], [0.04, 0.0, 0.094], [0.032, 0.044], 0xd9c39a),
                More(HEAD, [0.038, 0.012, 0.094], [0.018, 0.018], [0.038, 0.012, 0.101], [0.018, 0.018], 0xf2c230),
                More(HEAD, [0.038, 0.012, 0.101], [0.008, 0.009], [0.038, 0.012, 0.104], [0.008, 0.009], DARK),
                More(HEAD, [0.055, 0.07, 0.03], [0.018, 0.016], [0.07, 0.135, 0.02], [0.004, 0.004], 0x5a4630),
            ],
            coats: &[[0x7a6042, 0xb89a6c, 0xcbb48c, 0x86694a, 0x6a5238, 0x4a3a2a, 0x2c2a28, 0xa89878]],
        },
        Kind::Spoonbill => Build {
            leg: 0.36,
            half: [0.105, 0.1],
            long: 0.38,
            tilt: 0.3,
            neck: [0.29, 0.13],
            thick: 0.03,
            skull: 0.036,
            bill: [0.15, 0.014, 0.009, 0.05],
            span: 0.64,
            chord: 0.13,
            tip: 0.07,
            sweep: 0.05,
            fingers: false,
            tail: [0.1, 0.05],
            // The spoon, and a stripe of deep pink on the shoulder.
            more: &[
                More(HEAD, [0.0, -0.05, 0.175], [0.018, 0.007], [0.0, -0.062, 0.235], [0.036, 0.006], 0x9aa79a),
                More(BODY, [0.096, 0.05, 0.08], [0.014, 0.022], [0.09, 0.03, -0.08], [0.012, 0.018], 0xd42a62),
            ],
            coats: &[
                [0xf0a0b0, 0xf6dfe0, 0xf4b4c0, 0xc9cbb0, 0xf08ca4, 0xe8688c, 0x8f9a8c, 0xc04a5a],
                [0xf4b0bc, 0xf8e6e6, 0xf6c2ca, 0xced0b8, 0xf29aae, 0xea7696, 0x8f9a8c, 0xc04a5a],
            ],
        },
        Kind::Egret => Build {
            leg: 0.42,
            half: [0.082, 0.082],
            long: 0.36,
            tilt: 0.38,
            neck: [0.42, 0.1],
            thick: 0.025,
            skull: 0.032,
            bill: [0.14, 0.01, 0.011, 0.012],
            span: 0.66,
            chord: 0.14,
            tip: 0.08,
            sweep: 0.03,
            fingers: false,
            tail: [0.09, 0.045],
            more: &[],
            coats: &[[0xf7f8f4, 0xf4f5f1, 0xe6e9e8, 0xf8f8f4, 0xfafaf7, 0xf0f1ee, 0xeab02c, 0x1c1c1e]],
        },
        Kind::Hummingbird => Build {
            leg: 0.014,
            half: [0.024, 0.025],
            long: 0.075,
            tilt: 0.75,
            neck: [0.022, 0.014],
            thick: 0.02,
            skull: 0.023,
            bill: [0.055, 0.0035, 0.0035, 0.0],
            span: 0.1,
            chord: 0.022,
            tip: 0.008,
            sweep: 0.02,
            tail: [0.04, 0.016],
            // A throat that shines.
            more: &[More(HEAD, [0.0, -0.014, 0.004], [0.02, 0.012], [0.0, -0.03, 0.002], [0.016, 0.012], 0xe0265a)],
            coats: &[
                [0x2f9a5c, 0xd8dcd4, 0xe4e6e0, 0x2f9a5c, 0x4a4f58, 0x35383f, 0x1c1c1e, 0x33302c],
                [0x38a86a, 0xd8dcd4, 0xe4e6e0, 0x38a86a, 0x4a4f58, 0x35383f, 0x1c1c1e, 0x33302c],
            ],
            ..PLAIN
        },
        Kind::Bat => Build {
            leg: 0.0,
            half: [0.032, 0.03],
            long: 0.09,
            tilt: 0.0,
            neck: [0.01, 0.02],
            thick: 0.024,
            skull: 0.027,
            bill: [0.012, 0.01, 0.01, 0.002],
            span: 0.27,
            chord: 0.07,
            tip: 0.012,
            sweep: 0.05,
            tail: [0.03, 0.012],
            // Ears.
            more: &[More(HEAD, [0.015, 0.018, 0.0], [0.011, 0.007], [0.02, 0.058, -0.002], [0.003, 0.003], 0x4a3a32)],
            coats: &[[0x4a3a32, 0x5a473c, 0x5a473c, 0x4a3a32, 0x2e2622, 0x2a2320, 0x2a2320, 0x2a2320]],
            ..PLAIN
        },
        Kind::Starling => Build {
            long: 0.14,
            tilt: 0.45,
            bill: [0.036, 0.008, 0.007, 0.004],
            span: 0.19,
            chord: 0.05,
            tip: 0.01,
            sweep: 0.05,
            tail: [0.05, 0.022],
            more: &[More(BODY, [0.03, 0.02, 0.01], [0.006, 0.006], [0.03, 0.01, -0.03], [0.005, 0.005], 0xb9b08c)],
            coats: &[
                [0x2a2c38, 0x2b3a3c, 0x26262e, 0x33294a, 0x35302c, 0x241f1d, 0xe0b53a, 0x9a5a44],
                [0x302f3e, 0x2c3f42, 0x2a2a33, 0x3a2e52, 0x3a342f, 0x241f1d, 0xe0b53a, 0x9a5a44],
            ],
            ..PLAIN
        },
        Kind::Goose => Build {
            leg: 0.13,
            half: [0.135, 0.12],
            long: 0.52,
            tilt: 0.1,
            neck: [0.29, 0.12],
            thick: 0.042,
            skull: 0.05,
            bill: [0.07, 0.022, 0.018, 0.016],
            span: 0.88,
            chord: 0.15,
            tip: 0.06,
            sweep: 0.12,
            fingers: false,
            tail: [0.12, 0.07],
            // The white cheek.
            more: &[More(HEAD, [0.047, -0.014, -0.02], [0.008, 0.026], [0.047, -0.014, 0.016], [0.008, 0.02], 0xf2f0ea)],
            coats: &[[0x7a6a56, 0xc2b196, 0xe2dccd, 0x1b1a19, 0x6b5c4a, 0x3a3128, 0x1b1a19, 0x1f1e1d]],
        },
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Vert {
    pub at: Vec3A,
    pub normal: Vec3A,
    pub colour: [u8; 4],
}

/// What hangs stiffly on one joint. Its places are seen from the joint. Every four points are a face.
#[derive(Clone, Debug, Default)]
pub struct Part {
    pub joint: usize,
    pub verts: Vec<Vert>,
}

#[derive(Clone, Debug, Default)]
pub struct Model {
    /// Parent and place of each joint in the resting bird.
    pub bones: [(usize, Vec3); JOINTS],
    /// The middle of the body, how upright it is carried, and how steeply the neck goes up.
    pub middle: Vec3,
    pub tilt: f32,
    pub rise: f32,
    /// Length of the neck and of the legs, and half the height of the body.
    pub neck: f32,
    pub leg: f32,
    pub half: f32,
    pub near: Vec<Part>,
    pub far: Vec<Part>,
}

fn rgb(hex: u32) -> [u8; 4] {
    [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8, 0]
}

impl Part {
    /// A face in the order that looks outward; one without a size is left out.
    pub fn face(&mut self, corners: [Vec3; 4], colour: u32) {
        let [a, b, c, d] = corners;
        let normal = (c - a).cross(d - b);
        if normal.length_squared() > 1e-14 {
            let normal = Vec3A::from(normal.normalize());
            self.verts.extend(corners.map(|p| Vert { at: p.into(), normal, colour: rgb(colour) }));
        }
    }

    /// A tapered bar from one end to the other. Its ends are cut straight across the axis it mostly runs along, so that the next
    /// bar fits on without a gap; what is above is its upper side.
    pub fn bar(&mut self, a: Vec3, half_a: Vec2, b: Vec3, half_b: Vec2, [over, side, under]: [u32; 3]) {
        self.shell(a, half_a, b, half_b, [over, side, under], true);
    }
    /// Only the upper and the lower side of one: enough for a wing or a tail.
    pub fn leaf(&mut self, a: Vec3, wide_a: f32, b: Vec3, wide_b: f32, over: u32, under: u32) {
        let thin = 0.004;
        self.shell(a, Vec2::new(wide_a, thin), b, Vec2::new(wide_b, thin), [over, over, under], false);
    }

    fn shell(&mut self, a: Vec3, half_a: Vec2, b: Vec3, half_b: Vec2, [over, side, under]: [u32; 3], closed: bool) {
        let way = b - a;
        let size = way.abs();
        let (axis, wide) = if size.y > size.x.max(size.z) {
            (Vec3::Y * way.y.signum(), Vec3::X)
        } else if size.x > size.z {
            (Vec3::X * way.x.signum(), Vec3::NEG_Z * way.x.signum())
        } else {
            (Vec3::Z * way.z.signum(), Vec3::X * way.z.signum())
        };
        let high = axis.cross(wide);
        let low = |x: f32, y: f32| a + wide * half_a.x * x + high * half_a.y * y;
        let far = |x: f32, y: f32| b + wide * half_b.x * x + high * half_b.y * y;
        self.face([low(-1.0, 1.0), far(-1.0, 1.0), far(1.0, 1.0), low(1.0, 1.0)], over);
        self.face([low(-1.0, -1.0), low(1.0, -1.0), far(1.0, -1.0), far(-1.0, -1.0)], under);
        if closed {
            self.face([low(1.0, -1.0), low(1.0, 1.0), far(1.0, 1.0), far(1.0, -1.0)], side);
            self.face([low(-1.0, -1.0), far(-1.0, -1.0), far(-1.0, 1.0), low(-1.0, 1.0)], side);
            self.face([far(-1.0, -1.0), far(1.0, -1.0), far(1.0, 1.0), far(-1.0, 1.0)], side);
            self.face([low(-1.0, -1.0), low(-1.0, 1.0), low(1.0, 1.0), low(1.0, -1.0)], side);
        }
    }
}

/// Collects bars by their joints, and does everything beside the middle twice.
struct Maker {
    bones: [(usize, Vec3); JOINTS],
    parts: Vec<Part>,
}
impl Maker {
    fn each(&mut self, joint: usize, a: Vec3, b: Vec3, draw: impl Fn(&mut Part, Vec3, Vec3)) {
        let sides: &[f32] = if a.x + b.x > 1e-4 { &[1.0, -1.0] } else { &[1.0] };
        for &side in sides {
            let paired = matches!(joint, 2..=5 | 8 | 9);
            let joint = if side < 0.0 && paired { joint ^ 1 } else { joint };
            let k = self.parts.iter().position(|p| p.joint == joint).unwrap_or_else(|| {
                self.parts.push(Part { joint, verts: Vec::new() });
                self.parts.len() - 1
            });
            let place = |p: Vec3| Vec3::new(p.x * side, p.y, p.z) - self.bones[joint].1;
            draw(&mut self.parts[k], place(a), place(b));
        }
    }
    fn bar(&mut self, joint: usize, a: Vec3, half_a: [f32; 2], b: Vec3, half_b: [f32; 2], paint: [u32; 3]) {
        self.each(joint, a, b, |part, a, b| part.bar(a, half_a.into(), b, half_b.into(), paint));
    }
    fn leaf(&mut self, joint: usize, a: Vec3, wide_a: f32, b: Vec3, wide_b: f32, over: u32, under: u32) {
        self.each(joint, a, b, |part, a, b| part.leaf(a, wide_a, b, wide_b, over, under));
    }
}

impl Model {
    pub fn new(kind: Kind, number: u8) -> Model {
        let b = build(kind);
        let [back, front, belly, head, wing, tip, bill, legs] = b.coats[usize::from(number) % b.coats.len()];
        let ([wide, tall], v) = (b.half, Vec3::new);
        let middle = v(0.0, b.leg + tall * 0.95, 0.0);
        // Along the body, and out of its back.
        let (way, up) = (v(0.0, b.tilt.sin(), b.tilt.cos()), v(0.0, b.tilt.cos(), -b.tilt.sin()));
        let along = |ahead: f32, high: f32, aside: f32| middle + way * ahead + up * high + Vec3::X * aside;
        let breast = along(b.long * 0.42, tall * 0.25, 0.0);
        let top = breast + v(0.0, b.neck[0], b.neck[1]);
        let shoulder = along(b.long * 0.16, tall * 0.55, wide * 0.6);
        let elbow = shoulder + v((b.span - shoulder.x) * 0.45, 0.0, 0.01);
        let rump = along(-b.long * 0.46, tall * 0.25, 0.0);
        let hip = v(wide * 0.45, b.leg + tall * 0.3, 0.0);
        let other = |p: Vec3| v(-p.x, p.y, p.z);
        let bones = [
            (0, Vec3::ZERO),
            (0, breast),
            (0, shoulder),
            (0, other(shoulder)),
            (2, elbow),
            (3, other(elbow)),
            (0, rump),
            (0, Vec3::ZERO),
            (0, hip),
            (0, other(hip)),
            (1, top),
        ];

        let mut m = Maker { bones, parts: Vec::new() };
        // The body: a rump that tapers, and the breast.
        m.bar(BODY, along(-b.long * 0.5, tall * 0.2, 0.0), [wide * 0.4, tall * 0.35], middle, [wide, tall], [back, back, belly]);
        let chest = along(b.long * 0.5, tall * 0.15, 0.0);
        m.bar(BODY, middle, [wide, tall], chest, [wide * 0.6, tall * 0.62], [back, front, front]);
        // The neck; a long one in two pieces, so that it bends.
        let neck = [head, head, head];
        let foot = breast - way * b.long * 0.08;
        if b.neck[0] > 0.2 {
            let bend = breast + v(0.0, b.neck[0] * 0.5, b.neck[1] * 0.15);
            m.bar(NECK, foot, [b.thick * 1.5; 2], bend, [b.thick; 2], neck);
            m.bar(NECK, bend, [b.thick; 2], top, [b.thick * 0.9; 2], neck);
        } else {
            m.bar(NECK, foot, [b.thick * 1.25; 2], top, [b.thick; 2], neck);
        }
        // The head, two eyes and the bill.
        let s = b.skull;
        m.bar(HEAD, top - Vec3::Z * s, [s * 0.8; 2], top, [s; 2], [head; 3]);
        m.bar(HEAD, top, [s; 2], top + Vec3::Z * s, [s * 0.7; 2], [head; 3]);
        if kind != Kind::Owl {
            let eye = top + v(s * 0.93, s * 0.2, s * 0.35);
            m.bar(HEAD, eye - Vec3::Z * s * 0.16, [s * 0.12, s * 0.2], eye + Vec3::Z * s * 0.16, [s * 0.12, s * 0.2], [DARK; 3]);
        }
        let [long, broad, high, hangs] = b.bill;
        let root = top + v(0.0, -s * 0.12, s * 0.8);
        m.bar(HEAD, root, [broad, high], root + v(0.0, -hangs, long), [broad * 0.5, high * 0.3], [bill; 3]);
        // Wings that are out.
        let hand = v(b.span, shoulder.y, shoulder.z - b.sweep);
        m.leaf(WING, shoulder, b.chord, elbow, b.chord * 0.95, wing, belly);
        if b.fingers {
            let palm = elbow.lerp(hand, 0.68);
            m.leaf(HAND, elbow, b.chord * 0.95, palm, b.tip * 1.1, wing, belly);
            for k in [-1.0, 0.0, 1.0] {
                let from = palm + v(0.0, 0.0, k * b.tip * 0.72);
                let to = hand + v(-0.03 * k * k, 0.0, k * b.tip * 1.35);
                m.leaf(HAND, from, b.tip * 0.34, to, b.tip * 0.16, tip, tip);
            }
        } else {
            let wrist = elbow.lerp(hand, 0.5);
            m.leaf(HAND, elbow, b.chord * 0.95, wrist, (b.chord + b.tip) * 0.45, wing, belly);
            m.leaf(HAND, wrist, (b.chord + b.tip) * 0.45, hand, b.tip, tip, tip);
        }
        // Wings along the sides, their points over the tail.
        let (fold, end) = (along(b.long * 0.28, tall * 0.2, wide * 0.92), along(-b.long * 0.5 - b.tail[0] * 0.3, tall * 0.35, wide * 0.3));
        let rear = fold.lerp(end, 0.62);
        m.bar(FOLDED, fold, [wide * 0.2, tall * 0.55], rear, [wide * 0.2, tall * 0.5], [wing; 3]);
        m.bar(FOLDED, rear, [wide * 0.2, tall * 0.45], end, [wide * 0.12, tall * 0.14], [tip; 3]);
        let fan = rump - way * b.tail[0];
        m.leaf(TAIL, rump, b.tail[1] * 0.6, fan, b.tail[1], if kind == Kind::Hawk { tip } else { back }, belly);
        if b.leg > 0.01 {
            let thin = (0.055 * b.leg.sqrt() * 0.5).clamp(0.004, 0.013);
            let ankle = v(hip.x, 0.0, 0.0);
            m.bar(LEG, hip, [thin * 1.5; 2], ankle, [thin; 2], [legs; 3]);
            let web = matches!(kind, Kind::Duck | Kind::Duckling | Kind::Swan | Kind::Goose | Kind::Cormorant);
            let (toes, broad) = ((b.leg * 0.35).clamp(0.02, 0.09), if web { 3.2 } else { 2.0 });
            m.bar(LEG, ankle + v(0.0, 0.006, -toes * 0.4), [thin, 0.005], ankle + v(0.0, 0.005, toes), [thin * broad, 0.004], [legs; 3]);
        }
        for More(joint, a, half_a, b, half_b, colour) in b.more {
            let from = if *joint == HEAD { top } else { middle };
            m.bar(*joint, from + Vec3::from(*a), *half_a, from + Vec3::from(*b), *half_b, [*colour; 3]);
        }
        let near = std::mem::take(&mut m.parts);

        // From far away: a body with a head, and each wing one leaf.
        let small = b.span < 0.35;
        m.bar(
            BODY,
            along(-b.long * 0.55, tall * 0.2, 0.0),
            [wide * 0.5, tall * 0.4],
            chest,
            [wide * 0.85, tall * 0.85],
            [back, back, belly],
        );
        if b.neck[0] > 0.2 {
            m.bar(NECK, breast, [b.thick * 1.3; 2], top, [b.thick * 1.1; 2], [head; 3]);
        }
        let nose = if small { root + Vec3::Z * s * 0.4 } else { root + v(0.0, -hangs, long) };
        m.bar(HEAD, top - Vec3::Z * s, [s; 2], nose, [s * 0.4; 2], [head; 3]);
        if small {
            m.leaf(WING, shoulder, b.chord, hand, b.tip * 1.5, wing, belly);
        } else {
            m.leaf(WING, shoulder, b.chord, elbow, b.chord * 0.95, wing, belly);
            m.leaf(HAND, elbow, b.chord * 0.95, hand, b.tip * 1.1, tip, tip);
            m.leaf(TAIL, rump, b.tail[1] * 0.6, fan, b.tail[1], back, belly);
        }
        if b.leg > 0.2 {
            m.bar(LEG, hip, [0.012; 2], v(hip.x, 0.0, 0.0), [0.012; 2], [legs; 3]);
        }
        let rise = b.neck[0].atan2(b.neck[1]);
        let neck = b.neck[0].hypot(b.neck[1]);
        Model { bones, middle, tilt: b.tilt, rise, neck, leg: b.leg, half: tall, near, far: m.parts }
    }
}

/// A fish across the claws, seen from between them.
pub fn fish() -> Part {
    let mut part = Part::default();
    let (v, paint) = (Vec3::new, [0x6f8790, 0xa9bcc2, 0xe2e8e8]);
    part.bar(v(0.0, -0.05, -0.12), Vec2::new(0.01, 0.02), v(0.0, -0.05, 0.03), Vec2::new(0.024, 0.045), paint);
    part.bar(v(0.0, -0.05, 0.03), Vec2::new(0.024, 0.045), v(0.0, -0.05, 0.16), Vec2::new(0.01, 0.014), paint);
    part.bar(v(0.0, -0.05, -0.17), Vec2::new(0.006, 0.05), v(0.0, -0.05, -0.12), Vec2::new(0.006, 0.014), paint);
    part
}

/// What crows leave round a bin, seen from its foot.
pub fn litter() -> Part {
    let mut part = Part::default();
    let bits = [
        (0.62, 0.2, 0.09, 0.05, 0xe6e0d2),
        (-0.5, 0.55, 0.07, 0.07, 0xc9402f),
        (0.35, -0.6, 0.11, 0.04, 0xd8b36a),
        (-0.75, -0.2, 0.05, 0.08, 0xe6e0d2),
        (0.1, 0.85, 0.06, 0.05, 0x8a6342),
        (-0.2, -0.9, 0.08, 0.06, 0xf0ede4),
    ];
    for (x, z, wide, long, colour) in bits {
        let from = Vec3::new(x, 0.012, z - long);
        part.bar(from, Vec2::new(wide, 0.012), from + Vec3::Z * long * 2.0, Vec2::new(wide * 0.8, 0.008), [colour; 3]);
    }
    part
}

/// How high the flowers of a tub are, and how wide the tub is.
pub const TUB: (f32, f32) = (0.92, 0.62);

/// A tub of red and yellow flowers, seen from its foot.
pub fn tub() -> Part {
    let mut part = Part::default();
    let wide = TUB.1 / 2.0;
    let (clay, soil) = (0x9a5a3c, 0x3f2e22);
    part.bar(Vec3::ZERO, Vec2::splat(wide * 0.78), Vec3::Y * 0.46, Vec2::splat(wide), [clay; 3]);
    part.bar(Vec3::Y * 0.46, Vec2::splat(wide * 0.88), Vec3::Y * 0.48, Vec2::splat(wide * 0.88), [soil; 3]);
    for i in 0..9 {
        let turn = i as f32 * 2.4;
        let out = wide * 0.95 * ((i as f32 + 0.5) / 9.0).sqrt();
        let foot = Vec3::new(turn.sin() * out * 0.7, 0.46, turn.cos() * out * 0.7);
        let top = Vec3::new(turn.sin() * out, TUB.0 - 0.14 - 0.018 * i as f32, turn.cos() * out);
        part.bar(foot, Vec2::splat(0.012), top, Vec2::splat(0.01), [0x4a7a3a; 3]);
        part.bar(foot, Vec2::splat(0.05), foot.lerp(top, 0.7), Vec2::splat(0.02), [0x568a40; 3]);
        let bloom = [0xd8323a, 0xf0b82c, 0xe8608a][i % 3];
        part.bar(top, Vec2::splat(0.03), top + Vec3::Y * 0.05, Vec2::splat(0.062), [bloom, bloom, 0x9a2a30]);
        part.bar(top + Vec3::Y * 0.05, Vec2::splat(0.02), top + Vec3::Y * 0.062, Vec2::splat(0.018), [0xf6e08a; 3]);
    }
    part
}

/// The birdwatcher's telescope on its three legs; it looks along +z.
pub fn telescope() -> Part {
    let mut part = Part::default();
    let (wood, brass, black) = (0x6b4a30, 0xc09a4a, 0x26262a);
    let head = Vec3::Y * 1.3;
    for turn in [0.0f32, 2.1, 4.2] {
        let foot = Vec3::new(turn.sin() * 0.38, 0.0, turn.cos() * 0.38);
        part.bar(foot, Vec2::splat(0.022), head, Vec2::splat(0.022), [wood; 3]);
    }
    part.bar(head - Vec3::Y * 0.05, Vec2::splat(0.05), head + Vec3::Y * 0.06, Vec2::splat(0.045), [brass; 3]);
    let (rear, front) = (head + Vec3::new(0.0, 0.06, -0.3), head + Vec3::new(0.0, 0.16, 0.34));
    part.bar(rear, Vec2::splat(0.032), rear.lerp(front, 0.3), Vec2::splat(0.036), [black; 3]);
    part.bar(rear.lerp(front, 0.3), Vec2::splat(0.045), front, Vec2::splat(0.055), [brass; 3]);
    part.bar(front, Vec2::splat(0.062), front + Vec3::new(0.0, 0.007, 0.05), Vec2::splat(0.062), [black; 3]);
    part
}

/// Foot, width and height of the birdwatcher's board.
pub const BOARD: (f32, f32, f32) = (1.0, 0.96, 0.7);

/// The board on its two posts, with a swan on it; it looks along +z.
pub fn board() -> Part {
    let mut part = Part::default();
    let (foot, wide, high) = BOARD;
    for x in [-0.4, 0.4] {
        let at = Vec3::new(x, 0.0, -0.03);
        part.bar(at, Vec2::splat(0.035), at + Vec3::Y * (foot + high * 0.9), Vec2::splat(0.035), [0x6b4a30; 3]);
    }
    let middle = Vec3::Y * (foot + high / 2.0);
    let mut plate = |x: f32, y: f32, w: f32, h: f32, z: f32, colour: u32| {
        let from = middle + Vec3::new(x, y, z);
        part.bar(from, Vec2::new(w, h), from + Vec3::Z * 0.012, Vec2::new(w, h), [colour; 3]);
    };
    plate(0.0, 0.0, wide / 2.0, high / 2.0, 0.005, 0x5a3f2a);
    plate(0.0, 0.0, wide / 2.0 - 0.03, high / 2.0 - 0.03, 0.012, 0x2f6b52);
    // The water, the swan, its neck, head and bill.
    plate(0.0, -0.24, 0.38, 0.018, 0.02, 0x8fc4d8);
    for (x, y, w, h) in [
        (-0.06, -0.14, 0.19, 0.075),
        (-0.2, -0.04, 0.09, 0.05),
        (0.13, 0.0, 0.028, 0.13),
        (0.1, 0.14, 0.05, 0.028),
        (0.04, 0.1, 0.022, 0.04),
    ] {
        plate(x, y, w, h, 0.02, 0xf4f5f2);
    }
    plate(-0.005, 0.085, 0.03, 0.014, 0.022, 0xe0742c);
    part
}
