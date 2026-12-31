//! Time of day, weather, signs, signal lamps, short effects and the far view.
//!
//! Plain rules, without Bevy: [`look`] turns an hour and the air into colours, [`weather`] plans the air by a seed, [`fx`] keeps
//! the pooled sprites, [`snow`] the tracks in it, [`signs`] and [`signals`] place boards and lamps, [`far`] is what stands beyond the
//! streets, [`art`] draws every texture. `plugin` (feature `game`) only joins them to the contract; [`wants`] says what core has to do.

pub mod art;
pub mod far;
pub mod fx;
pub mod look;
pub mod mesh;
pub mod roads;
pub mod season;
pub mod signals;
pub mod signs;
pub mod snow;
pub mod wants;
pub mod weather;

#[cfg(feature = "game")]
pub mod plugin;
#[cfg(test)]
mod tests;

/// Small seeded chance (SplitMix64), so that weather and signs can be repeated.
#[derive(Clone, Copy, Debug)]
pub struct Roll(pub u64);
impl Roll {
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
    /// -1 to 1.
    pub fn both(&mut self) -> f32 {
        self.between(-1.0, 1.0)
    }
}
