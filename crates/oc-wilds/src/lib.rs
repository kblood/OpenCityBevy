//! What stands outside the city: a wetland with a village on stilts, a boardwalk and a shut-down camp, and three islands in the
//! bay. The ground itself, the road and the piers are numbers in [`oc_city::outland`], because everybody asks about ground.
//!
//! The rules are plain Rust and know nothing of Bevy: [`places`] says what is built, [`land`] and [`plants`] what the country looks
//! like, [`rim`] is the wood where it ends, [`pieces`] cuts all of it into meshes with distance steps, [`people`] says who lives here.
//! `plugin` joins them to the game.

pub mod lamps;
pub mod land;
pub mod people;
pub mod pieces;
pub mod places;
pub mod plants;
#[cfg(feature = "game")]
pub mod plugin;
pub mod rim;
pub mod shape;
pub mod spots;

#[cfg(test)]
mod tests;

use glam::{Vec2, Vec3};

pub fn flat(p: Vec3) -> Vec2 {
    Vec2::new(p.x, p.z)
}

/// Bare ground out here: the wetland, an island, or the open country.
pub fn ground(p: Vec2) -> f32 {
    use oc_city::outland::{isle, lay, marsh};
    if marsh(p) {
        lay(p)
    } else if p.x > 700.0 {
        isle(p)
    } else {
        0.0
    }
}

/// A small chance from three whole numbers, 0 up to 1, always the same.
pub(crate) fn chance(a: i32, b: i32, c: i32) -> f32 {
    let mut h = (a as u32).wrapping_mul(0x9E37_79B1) ^ (b as u32).wrapping_mul(0x85EB_CA77) ^ (c as u32).wrapping_mul(0xC2B2_AE3D);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    ((h ^ (h >> 15)) >> 8) as f32 / (1u32 << 24) as f32
}
