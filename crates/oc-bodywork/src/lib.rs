//! What a car's body does besides driving: its doors, bonnet and boot open, come loose and tear off ([`cut`], [`swing`]), the boot
//! holds things ([`boot`]), and the whole car can fall on its side or roof ([`tip`]), show what is under it ([`underside`]) and be
//! pushed upright again ([`rescue`]).
//!
//! All of these are plain rules. [`plugin`] joins them to the game through `oc-contract` and [`wants`].
//!
//! The vehicle's own frame: +z forward, +x **left**, y from the road.

pub mod boot;
pub mod cut;
pub mod rescue;
pub mod roof;
pub mod swing;
pub mod tip;
pub mod underside;

#[cfg(feature = "game")]
pub mod plugin;
#[cfg(feature = "game")]
pub mod wants;

/// Doors by seat (0 front left, 1 front right, 2 and 3 behind them), then these.
pub const SLOTS: usize = 7;
pub const BONNET: usize = 4;
/// The lid or tailgate; on vans and lorries the left one of two doors.
pub const BOOT: usize = 5;
pub const BOOT_RIGHT: usize = 6;

/// A number from 0 up to 1 that is always the same for the same car and purpose.
pub fn chance(seed: u64, salt: u64) -> f32 {
    let mut z = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ salt.wrapping_mul(0xD1B5_4A32_D192_ED03);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
}
