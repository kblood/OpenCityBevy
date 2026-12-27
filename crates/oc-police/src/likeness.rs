//! How well somebody fits a description of clothes. A new jacket helps a little, new clothes from head to foot a lot, and who was
//! only ever seen with a mask on has no face anybody could know again.

/// What a witness remembers of somebody on foot. Colours are `0xrrggbb`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Clothes {
    /// Of whatever covers the chest, with a number for its cut.
    pub top: (u32, u8),
    pub legs: (u32, u8),
    /// The hat, or else the hair.
    pub head: (u32, u8),
    pub masked: bool,
}

/// Shares of the top, the legs and the head.
const SHARES: [f32; 3] = [0.45, 0.25, 0.30];
/// From here on somebody is taken for the one described.
pub const FITS: f32 = 0.5;

/// At a glance: dark blue is dark blue.
fn same(a: (u32, u8), b: (u32, u8)) -> f32 {
    let far = [16, 8, 0].into_iter().any(|s| (a.0 >> s & 255).abs_diff(b.0 >> s & 255) > 44);
    match (far, a.1 == b.1) {
        (false, true) => 1.0,
        (false, false) => 0.6,
        (true, true) => 0.2,
        (true, false) => 0.0,
    }
}

impl Clothes {
    /// Whether the top, the legs and the head are still, each by itself, as described.
    pub fn parts_like(&self, told: &Clothes) -> [bool; 3] {
        [(self.top, told.top), (self.legs, told.legs), (self.head, told.head)].map(|(a, b)| same(a, b) > FITS)
    }
    /// 1 for the same clothes, 0 for nothing alike. A mask on or off changes nothing here.
    pub fn like(&self, other: &Clothes) -> f32 {
        let parts = [(self.top, other.top), (self.legs, other.legs), (self.head, other.head)];
        parts.into_iter().zip(SHARES).map(|((a, b), share)| same(a, b) * share).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_new_piece_is_not_enough_but_two_are() {
        let old = Clothes { top: (0xd98a2b, 3), legs: (0x35496b, 0), head: (0x3a2a22, 0), masked: false };
        assert!(old.like(&old) > 0.99);
        let jacket = Clothes { top: (0x2c323c, 1), ..old };
        assert!((FITS..0.8).contains(&jacket.like(&old)), "{}", jacket.like(&old));
        let hat = Clothes { head: (0xe9e2cf, 9), ..jacket };
        assert!(hat.like(&old) < FITS);
        assert_eq!(jacket.parts_like(&old), [false, true, true]);
        // Another shirt in the same blue fools nobody.
        assert!(Clothes { top: (0xcf8230, 1), ..old }.like(&old) > 0.8);
    }
}
