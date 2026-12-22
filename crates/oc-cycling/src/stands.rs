//! Where the stands are, what they are built of, and which bicycles stand there on a day.

use glam::{Vec2, Vec3};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stand {
    pub id: &'static str,
    /// The middle, x and z.
    pub at: [f32; 2],
    /// The way the bicycles look.
    pub yaw: f32,
    /// Two of them are for everybody; without this all are somebody's.
    pub hire: bool,
}
const fn hire(id: &'static str, x: f32, z: f32) -> Stand {
    Stand { id, at: [x, z], yaw: 0.0, hire: true }
}
/// On pavements and squares with nothing in the way, each with a street lamp near it. The first is round the corner from the start.
pub const STANDS: [Stand; 6] = [
    hire("start", 237.0, 264.5),
    hire("quayside", 556.0, 367.5),
    hire("midrise", -311.0, 304.5),
    hire("marsh-hen", -229.0, -311.5),
    hire("boardwalk", 585.5, 157.0),
    Stand { id: "alderbank", at: [259.0, -289.0], yaw: 0.0, hire: false },
];

/// Half of the ground a stand takes: across, and along the bicycles.
pub const HALF: Vec2 = Vec2::new(2.4, 1.1);
/// The places, metres across from the middle. Wide enough apart to get on from the left with a bicycle on either side.
pub const SLOTS: [f32; 3] = [-1.6, 0.0, 1.6];
/// Each hoop stands so far to the right of its bicycle.
const HOOP: f32 = -0.42;

impl Stand {
    /// A point of the stand: `across` to the left, `along` ahead.
    pub fn point(&self, across: f32, along: f32) -> Vec2 {
        let (sin, cos) = self.yaw.sin_cos();
        Vec2::from(self.at) + Vec2::new(cos, -sin) * across + Vec2::new(sin, cos) * along
    }
}

// ---- the bicycles -------------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bicycle {
    pub model: &'static str,
    /// 0xRRGGBB.
    pub paint: u32,
    /// Somebody's: taking it is a theft.
    pub private: bool,
}
/// The colour of those for everybody, and of their sign.
pub const GREEN: u32 = 0x2f8f5b;
const PAINTS: [u32; 5] = [0xc8402f, 0x3d6fb0, 0xd9a02c, 0x3a3f46, 0xe0ddd0];

/// The same for the same place and day.
fn pick(stand: usize, slot: usize, day: u32) -> usize {
    let mut h = (stand as u32 * 31 + slot as u32 * 7 + 1).wrapping_mul(0x9e37_79b1) ^ day.wrapping_mul(0x85eb_ca6b);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    (h ^ (h >> 13)) as usize
}

/// What stands at the three places on a day. There is always one to ride; the second green one is out now and then, but not at the
/// start.
pub fn filled(stand: usize, day: u32) -> [Option<Bicycle>; 3] {
    let public = Bicycle { model: "tallow_city", paint: GREEN, private: false };
    let own = |model, slot| Bicycle { model, paint: PAINTS[pick(stand, slot, day) % PAINTS.len()], private: true };
    if !STANDS[stand].hire {
        return [Some(own("tallow_city", 0)), None, Some(own("tallow_sprint", 2))];
    }
    let second = stand == 0 || !pick(stand, 1, day).is_multiple_of(4);
    [Some(public), second.then_some(public), Some(own("tallow_sprint", 2))]
}

// ---- what is built ------------------------------------------------------------------------------------------------------

/// The same fields as the economy's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Block {
    pub centre: Vec3,
    pub size: Vec3,
    pub yaw: f32,
    /// 0xRRGGBB.
    pub colour: u32,
    pub solid: bool,
}
const STEEL: u32 = 0xa9b1b6;
const WHITE: u32 = 0xf2f2ea;
/// The sign: where its post stands and where the middle of its panel is, across; and how high that is.
const POST: f32 = -2.3;
const PANEL: (f32, f32) = (-2.14, 2.25);
/// A bicycle of bars on the sign, seen from the front: across, up, width and height, from the middle of the panel.
const PICTURE: [[f32; 4]; 14] = [
    [0.13, -0.01, 0.15, 0.025],
    [0.13, -0.135, 0.15, 0.025],
    [0.0675, -0.0725, 0.025, 0.15],
    [0.1925, -0.0725, 0.025, 0.15],
    [-0.13, -0.01, 0.15, 0.025],
    [-0.13, -0.135, 0.15, 0.025],
    [-0.0675, -0.0725, 0.025, 0.15],
    [-0.1925, -0.0725, 0.025, 0.15],
    [0.0, 0.055, 0.24, 0.025],
    [0.0, -0.0725, 0.13, 0.025],
    [0.11, 0.05, 0.025, 0.14],
    [-0.11, 0.035, 0.025, 0.1],
    [0.11, 0.125, 0.1, 0.025],
    [-0.11, 0.095, 0.08, 0.025],
];

/// The hoops, and for the green ones a sign with a bicycle on it and a green field, with the ground at `y`.
pub fn blocks(stand: &Stand, y: f32) -> Vec<Block> {
    let mut all = Vec::with_capacity(26);
    let mut put = |across: f32, up: f32, along: f32, size: [f32; 3], colour: u32, solid: bool| {
        let p = stand.point(across, along);
        all.push(Block { centre: Vec3::new(p.x, y + up, p.y), size: size.into(), yaw: stand.yaw, colour, solid });
    };
    for slot in SLOTS {
        for along in [-0.35, 0.35] {
            put(slot + HOOP, 0.4, along, [0.05, 0.8, 0.05], STEEL, true);
        }
        put(slot + HOOP, 0.825, 0.0, [0.05, 0.05, 0.75], STEEL, true);
    }
    if stand.hire {
        put(0.0, 0.0, 0.0, [4.5, 0.02, 2.1], GREEN, false);
        put(POST, 1.27, 0.0, [0.08, 2.54, 0.08], STEEL, true);
        put(PANEL.0, PANEL.1, 0.0, [0.5, 0.5, 0.1], GREEN, true);
        for [across, up, wide, high] in PICTURE {
            put(PANEL.0 + across, PANEL.1 + up, 0.0, [wide, high, 0.13], WHITE, false);
        }
    }
    all
}
