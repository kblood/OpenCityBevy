//! The contract's dice, for the rules that do not know the contract.

/// SplitMix64.
#[derive(Clone, Copy, Debug)]
pub struct Dice(pub u64);
impl Dice {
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
    pub fn chance(&mut self, share: f32) -> bool {
        self.unit() < share
    }
    /// A place in a list of `n`; 0 for an empty one.
    pub fn below(&mut self, n: usize) -> usize {
        self.roll() as usize % n.max(1)
    }
    /// Whole dollars, both ends possible.
    pub fn dollars(&mut self, low: i64, high: i64) -> i64 {
        low + i64::from(self.roll()) % (high - low + 1).max(1)
    }
}
