//! Horses: a stable out of town, horses in three builds and eight coats, riding, a race, a jumping course and a trail.
//!
//! A horse is one of the contract's vehicles: seats, pedals, keeper and the requests to get on and off are those of a car or a
//! boat, so police, missions, doors and saves need to know nothing new. The rules are plain and run in fixed steps: the same seed
//! and the same reins give the same ride. Nobody earns anything by hurting a horse: it bolts, or lies stunned and gets up again.

pub mod batch;
pub mod breed;
pub mod course;
pub mod mind;
pub mod model;
pub mod places;
#[cfg(feature = "game")]
pub mod plugin;
pub mod pose;
pub mod ride;
pub mod stable;
pub mod wants;

#[cfg(test)]
mod tests;

use glam::{Vec2, Vec3};
use std::f32::consts::{PI, TAU};

pub fn flat(v: Vec3) -> Vec2 {
    Vec2::new(v.x, v.z)
}
pub fn lift(v: Vec2, y: f32) -> Vec3 {
    Vec3::new(v.x, y, v.y)
}
/// The way of a yaw, on the ground.
pub fn ahead(yaw: f32) -> Vec2 {
    Vec2::new(yaw.sin(), yaw.cos())
}
pub fn yaw_of(way: Vec2) -> f32 {
    way.x.atan2(way.y)
}
/// To the left of a way.
pub fn left(way: Vec2) -> Vec2 {
    Vec2::new(way.y, -way.x)
}
/// The shortest turn from one yaw to another, to the left above zero.
pub fn turn(from: f32, to: f32) -> f32 {
    (to - from + PI).rem_euclid(TAU) - PI
}

/// Small seeded chance.
#[derive(Clone, Copy, Debug)]
pub struct Luck(pub u64);
impl Luck {
    pub fn unit(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 40) as f32 / (1u32 << 24) as f32
    }
    pub fn between(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.unit()
    }
}
