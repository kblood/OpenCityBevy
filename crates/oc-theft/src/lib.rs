//! Other people's cars: how each is guarded, the tools that get one past it, and the small games of hand that the tools are.

pub mod games;
pub mod kit;
pub mod locks;
#[cfg(feature = "game")]
pub mod plugin;
#[cfg(feature = "game")]
pub mod wants;

/// Chances that a seed gives, always the same ones.
#[derive(Clone, Copy, Debug, Default)]
pub struct Dice(pub u32);
impl Dice {
    pub fn roll(&mut self) -> u32 {
        // Splitmix, cut to 32 bits.
        self.0 = self.0.wrapping_add(0x9e37_79b9);
        let mut z = self.0;
        z = (z ^ (z >> 16)).wrapping_mul(0x85eb_ca6b);
        z = (z ^ (z >> 13)).wrapping_mul(0xc2b2_ae35);
        z ^ (z >> 16)
    }
    /// 0 to 1.
    pub fn share(&mut self) -> f32 {
        (self.roll() >> 8) as f32 / 16_777_216.0
    }
    pub fn between(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.share()
    }
}
