//! Money, shops, garages and saves.
//!
//! The rules are plain Rust and know nothing of Bevy. `plugin` joins them to the game.

pub mod backroom;
pub mod buildings;
pub mod craft;
pub mod dealer;
pub mod dialog;
pub mod estate;
pub mod garage;
pub mod goods;
pub mod house;
pub mod money;
pub mod parking;
pub mod places;
pub mod pocket;
pub mod respray;
pub mod robbery;
pub mod save;
pub mod shelves;
pub mod shops;
pub mod strongbox;
#[cfg(feature = "game")]
pub mod wants;

#[cfg(feature = "game")]
pub mod plugin;
#[cfg(test)]
mod tests;

/// A repeatable number from 0 up to, but not including, 1. The same seed, item and purpose always give the same one.
pub fn chance(seed: u32, item: u32, purpose: u32) -> f32 {
    let mut h = seed ^ 2_166_136_261;
    for part in [item, purpose, 0x5bd1_e995] {
        for byte in part.to_le_bytes() {
            h = (h ^ byte as u32).wrapping_mul(16_777_619);
        }
    }
    h ^= h >> 15;
    h = h.wrapping_mul(2_246_822_507);
    h ^= h >> 13;
    h = h.wrapping_mul(3_266_489_909);
    h ^= h >> 16;
    (h >> 8) as f32 / (1u32 << 24) as f32
}

/// The same, between two values.
pub fn between(seed: u32, item: u32, purpose: u32, low: f32, high: f32) -> f32 {
    low + (high - low) * chance(seed, item, purpose)
}
