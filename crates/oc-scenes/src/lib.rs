//! Sequences: short films in the live 3D city, told by data files (`assets/scenes/*.json`). See `docs/SEQUENCES.md`.
//!
//! The game stands still while one plays, so whether it was watched, skipped or switched off makes no difference to the world.
//! Everything here is worked out from the seconds since it began: the same second gives the same picture.

pub mod crowd;
pub mod film;
pub mod live;
pub mod reel;
pub mod scene;
pub mod track;

#[cfg(feature = "game")]
pub mod plugin;
#[cfg(feature = "game")]
pub mod wants;

/// Our own random numbers: the same seed, the same crowd.
pub(crate) struct Dice(pub u64);
impl Dice {
    pub fn roll(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
    /// 0 to 1.
    pub fn unit(&mut self) -> f32 {
        (self.roll() >> 40) as f32 / (1u64 << 24) as f32
    }
    pub fn between(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.unit()
    }
}
