//! The kinds of animals on the farm, and what is known of each before it does anything.

use glam::{Vec2, Vec3};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Cow,
    Calf,
    Bull,
    Sheep,
    Goat,
    Pig,
    Donkey,
    Dog,
    Cat,
    Hen,
    Rooster,
    Duck,
    Goose,
}

/// Size, pace and how far it is drawn.
#[derive(Clone, Copy, Debug)]
pub struct Facts {
    pub name: &'static str,
    /// Half width, height and half length, for solid backs, shots and shadows.
    pub half: Vec3,
    /// Metres a second.
    pub walk: f32,
    pub run: f32,
    /// Metres that a full turn of the legs brings at a walk.
    pub stride: f32,
    /// From where on the plain shape is enough, and how far it is drawn at all.
    pub far: f32,
    pub most: f32,
}
const fn facts(name: &'static str, half: [f32; 3], [walk, run, stride]: [f32; 3], [far, most]: [f32; 2]) -> Facts {
    Facts { name, half: Vec3::from_array(half), walk, run, stride, far, most }
}

impl Kind {
    pub const ALL: [Kind; 13] = [
        Kind::Cow,
        Kind::Calf,
        Kind::Bull,
        Kind::Sheep,
        Kind::Goat,
        Kind::Pig,
        Kind::Donkey,
        Kind::Dog,
        Kind::Cat,
        Kind::Hen,
        Kind::Rooster,
        Kind::Duck,
        Kind::Goose,
    ];
    pub fn facts(self) -> &'static Facts {
        const TABLE: [Facts; 13] = [
            facts("cow", [0.4, 1.5, 1.05], [0.9, 4.6, 1.5], [45.0, 230.0]),
            facts("calf", [0.24, 0.95, 0.6], [0.9, 5.0, 0.9], [34.0, 170.0]),
            facts("bull", [0.48, 1.6, 1.2], [0.9, 8.5, 1.6], [45.0, 230.0]),
            facts("sheep", [0.32, 0.9, 0.58], [0.8, 5.2, 0.8], [34.0, 180.0]),
            facts("goat", [0.2, 0.9, 0.5], [0.9, 5.4, 0.8], [30.0, 160.0]),
            facts("pig", [0.27, 0.75, 0.62], [0.7, 4.2, 0.7], [30.0, 160.0]),
            facts("donkey", [0.28, 1.35, 0.78], [1.0, 6.5, 1.3], [40.0, 200.0]),
            facts("dog", [0.17, 0.62, 0.42], [1.4, 8.0, 0.8], [28.0, 130.0]),
            facts("cat", [0.09, 0.32, 0.24], [0.8, 5.5, 0.4], [18.0, 70.0]),
            facts("hen", [0.12, 0.42, 0.17], [0.6, 3.2, 0.26], [18.0, 85.0]),
            facts("rooster", [0.13, 0.55, 0.2], [0.7, 3.6, 0.3], [20.0, 95.0]),
            facts("duck", [0.12, 0.38, 0.22], [0.45, 2.4, 0.24], [18.0, 85.0]),
            facts("goose", [0.18, 0.85, 0.36], [0.7, 4.4, 0.4], [26.0, 120.0]),
        ];
        &TABLE[self as usize]
    }
    pub fn name(self) -> &'static str {
        self.facts().name
    }
    pub fn is_bird(self) -> bool {
        matches!(self, Kind::Hen | Kind::Rooster | Kind::Duck | Kind::Goose)
    }
    /// Heavy enough to stop somebody.
    pub fn is_big(self) -> bool {
        !self.is_bird() && !matches!(self, Kind::Dog | Kind::Cat)
    }
    /// How much room it keeps from its own kind.
    pub fn room(self) -> f32 {
        let half = self.facts().half;
        (half.x + half.z) * 0.62
    }
}

/// An animal as it is drawn. All that changes is eased by whoever moves it, so that nothing jumps.
#[derive(Clone, Copy, Debug)]
pub struct Figure {
    pub kind: Kind,
    /// 0 to 2.
    pub coat: u8,
    pub size: f32,
    pub at: Vec3,
    pub yaw: f32,
    /// Metres a second, and how far the legs have come, in radians.
    pub speed: f32,
    pub phase: f32,
    /// Each 0 to 1: the head at the ground, lying, fallen, wings out, on the water.
    pub down: f32,
    pub rest: f32,
    pub fall: f32,
    pub flap: f32,
    pub float: f32,
    /// A hoof scrapes the ground.
    pub paws: bool,
    /// The head turned, to the left.
    pub look: f32,
    /// Moves its small movements against those of the others.
    pub seed: f32,
}
impl Figure {
    pub fn new(kind: Kind, coat: u8, at: Vec3, yaw: f32) -> Figure {
        Figure {
            kind,
            coat,
            size: 1.0,
            at,
            yaw,
            speed: 0.0,
            phase: 0.0,
            down: 0.0,
            rest: 0.0,
            fall: 0.0,
            flap: 0.0,
            float: 0.0,
            paws: false,
            look: 0.0,
            seed: 0.0,
        }
    }
}

pub fn flat(v: Vec3) -> Vec2 {
    Vec2::new(v.x, v.z)
}
pub fn lift(v: Vec2, y: f32) -> Vec3 {
    Vec3::new(v.x, y, v.y)
}
pub fn ahead(yaw: f32) -> Vec2 {
    Vec2::new(yaw.sin(), yaw.cos())
}
/// The nearest way from one direction to another.
pub fn turn(from: f32, to: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    (to - from + PI).rem_euclid(TAU) - PI
}

/// Small seeded chance (SplitMix64, the numbers of `oc_contract::Dice`, which the plain rules do not see).
#[derive(Clone, Copy, Debug)]
pub struct Luck(pub u64);
impl Luck {
    pub fn roll(&mut self) -> u32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 32) as u32
    }
    /// From 0 up to, but not including, 1.
    pub fn unit(&mut self) -> f32 {
        (self.roll() >> 8) as f32 / (1u32 << 24) as f32
    }
    pub fn between(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.unit()
    }
    pub fn within(&mut self, low: Vec2, high: Vec2) -> Vec2 {
        Vec2::new(self.between(low.x, high.x), self.between(low.y, high.y))
    }
}
