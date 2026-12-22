//! Seeded chance: the same seed gives the same city.

/// SplitMix64.
#[derive(Clone, Copy, Debug)]
pub struct Luck(pub u64);

impl Luck {
    /// One stream for each combination of numbers.
    pub fn of(parts: &[u64]) -> Luck {
        let mut luck = Luck(0x51_7C_C1_B7);
        for part in parts {
            luck.0 ^= part.wrapping_mul(0xD6E8_FEB8_6659_FD93);
            luck.0 = u64::from(luck.roll()) << 32 | u64::from(luck.roll());
        }
        luck
    }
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
    /// From 0 up to, but not including, `n`; 0 for none.
    pub fn below(&mut self, n: usize) -> usize {
        ((self.unit() * n as f32) as usize).min(n.saturating_sub(1))
    }
}
