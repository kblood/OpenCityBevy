//! Ways and chance: small things everything here counts with.

use glam::{Vec2, Vec3};
use std::f32::consts::{PI, TAU};

pub fn flat(v: Vec3) -> Vec2 {
    Vec2::new(v.x, v.z)
}
pub fn lift(p: Vec2, y: f32) -> Vec3 {
    Vec3::new(p.x, y, p.y)
}
/// The way a yaw looks.
pub fn ahead(yaw: f32) -> Vec2 {
    Vec2::new(yaw.sin(), yaw.cos())
}
/// To the left of a way.
pub fn left(way: Vec2) -> Vec2 {
    Vec2::new(way.y, -way.x)
}
pub fn yaw_of(way: Vec2) -> f32 {
    way.x.atan2(way.y)
}
/// The shorter turn from one yaw to another.
pub fn turn(from: f32, to: f32) -> f32 {
    (to - from + PI).rem_euclid(TAU) - PI
}

/// On the map north is up, towards smaller z.
pub fn compass(way: Vec2) -> &'static str {
    const NAMES: [&str; 8] = ["north", "north-east", "east", "south-east", "south", "south-west", "west", "north-west"];
    let eighth = way.x.atan2(-way.y) / TAU * 8.0;
    NAMES[eighth.round().rem_euclid(8.0) as usize % 8]
}

/// Whether an hour is between two others, also over midnight.
pub fn between(hour: f32, from: f32, to: f32) -> bool {
    if from <= to { (from..to).contains(&hour) } else { hour >= from || hour < to }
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
    pub fn below(&mut self, n: usize) -> usize {
        ((self.unit() * n as f32) as usize).min(n.saturating_sub(1))
    }
}
