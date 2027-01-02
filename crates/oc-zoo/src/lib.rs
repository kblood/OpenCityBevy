//! The zoo north of the city. Plain rules without the game engine; [`plugin`] joins them to it.
//!
//! [`layout`] is the plan of the ground, [`build`] what stands on it. [`beasts`] are the animals and their habits, [`model`] and
//! [`pose`] their shapes. [`people`] are visitors and keepers, [`day`] the opening hours and feeding times, and [`tasks`] what the
//! player can do: ticket, photo round, feeding round, and the morning on which the gates stood open.

pub mod batch;
pub mod beasts;
pub mod build;
pub mod day;
pub mod kind;
pub mod lamps;
pub mod layout;
pub mod model;
pub mod people;
pub mod pose;
pub mod shape;
pub mod street;
pub mod tasks;
pub mod wants;
pub mod zoo;

#[cfg(feature = "game")]
pub mod plugin;
#[cfg(test)]
mod tests;

use glam::{Vec2, Vec3};
use std::f32::consts::{PI, TAU};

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
    /// From 0 up to, but not including, `n`; 0 when there is nothing to choose from.
    pub fn below(&mut self, n: usize) -> usize {
        ((self.unit() * n as f32) as usize).min(n.saturating_sub(1))
    }
}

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
/// Nearer by at most `most`.
pub fn toward(from: f32, to: f32, most: f32) -> f32 {
    from + (to - from).clamp(-most, most)
}
