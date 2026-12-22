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

/// The light of the lighthouse goes round: seen from one side it flashes for this part of its turn.
pub fn flashes(seconds: f64) -> bool {
    (seconds / 4.0).fract() < 0.22
}
