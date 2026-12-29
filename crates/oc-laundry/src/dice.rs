//! A small seeded generator. The same seed gives the same days, so a saved game and a test replay the same.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dice(pub u64);

impl Dice {
    /// SplitMix64.
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// True with `pct` chances in 100. Always uses one number, so the days stay in step.
    pub fn percent(&mut self, pct: u32) -> bool {
        self.next_u64() % 100 < u64::from(pct)
    }
}
