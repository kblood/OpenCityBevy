//! The lamps out here. Core gives the nearest ones to the shader, as it does with those of the hideouts.

use crate::places::PLACES;
use glam::{Vec3, Vec4};
use std::sync::LazyLock;

/// Where each bulb is, and how far it lights the ground.
pub static LAMPS: LazyLock<Vec<Vec4>> = LazyLock::new(|| PLACES.iter().flat_map(|p| p.lamps.iter().copied()).collect());

/// Nobody in the city sees any of them.
pub fn near(eye: Vec3) -> impl Iterator<Item = Vec4> {
    let out = eye.z < -480.0 || eye.x > 750.0;
    let lamps: &'static [Vec4] = if out { &LAMPS } else { &[] };
    lamps.iter().copied()
}

/// The light of the lighthouse goes round once in so many seconds, and shines two opposite ways.
const ROUND: f64 = 8.0;
/// The glass is so wide, and its beams are seen so far.
pub const GLASS: f32 = 1.5;
pub const BEAM: f32 = 130.0;

/// Where its two beams go.
pub fn beams(seconds: f64) -> [Vec3; 2] {
    let yaw = ((seconds / ROUND).fract() * std::f64::consts::TAU) as f32;
    let way = Vec3::new(yaw.sin(), 0.0, yaw.cos());
    [way, -way]
}
