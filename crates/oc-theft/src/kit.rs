//! The thief's tools and the steady hand that comes with practice.

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub const BAR: i64 = 30;
pub const PICKS: i64 = 18;
pub const PICKS_IN_A_PACK: u8 = 3;
pub const MOST_PICKS: u8 = 9;
pub const READER: i64 = 240;
/// Different cars opened and started by hand until the hand is steadier.
pub const STEPS: [usize; 2] = [5, 15];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tool {
    /// The bare fist through the window.
    Blow,
    Bar,
    Pick,
    Reader,
}
impl Tool {
    pub const ALL: [Tool; 4] = [Tool::Bar, Tool::Pick, Tool::Reader, Tool::Blow];
    pub fn name(self) -> &'static str {
        match self {
            Tool::Blow => "Break the window",
            Tool::Bar => "Flat bar",
            Tool::Pick => "Lock pick",
            Tool::Reader => "Key reader",
        }
    }
    /// Whether it does anything to a lock of this grade.
    pub fn fits(self, grade: u8) -> bool {
        match self {
            Tool::Blow => true,
            Tool::Bar | Tool::Pick => grade <= 2,
            Tool::Reader => grade >= 3,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kit {
    pub bar: bool,
    pub picks: u8,
    /// Hard twists that the pick in use has had.
    pub bent: u8,
    pub reader: bool,
    /// The cars opened and started without a key or a blow.
    pub practised: BTreeSet<u32>,
}
impl Kit {
    pub fn has(&self, tool: Tool) -> bool {
        match tool {
            Tool::Blow => true,
            Tool::Bar => self.bar,
            Tool::Pick => self.picks > 0,
            Tool::Reader => self.reader,
        }
    }
    /// Why one more of it is not sold.
    pub fn refusal(&self, tool: Tool) -> Option<&'static str> {
        match tool {
            Tool::Bar if self.bar => Some("You already have one"),
            Tool::Reader if self.reader => Some("You already have one"),
            Tool::Pick if self.picks + PICKS_IN_A_PACK > MOST_PICKS => Some("Your pocket is full of them"),
            Tool::Blow => Some("Not for sale"),
            _ => None,
        }
    }
    pub fn buy(&mut self, tool: Tool) {
        match tool {
            Tool::Bar => self.bar = true,
            Tool::Reader => self.reader = true,
            Tool::Pick => self.picks = (self.picks + PICKS_IN_A_PACK).min(MOST_PICKS),
            Tool::Blow => {}
        }
    }
    /// The pick was twisted too hard. Whether it broke.
    pub fn twist(&mut self) -> bool {
        self.bent += 1;
        let broke = self.bent >= 2;
        if broke {
            (self.bent, self.picks) = (0, self.picks.saturating_sub(1));
        }
        broke
    }
    /// How much wider the hand hits than on the first day.
    pub fn hand(&self) -> f32 {
        1.0 + 0.1 * STEPS.iter().filter(|s| self.practised.len() >= **s).count() as f32
    }
    /// A car was opened and started by hand. What there is to say of it, if the car is a new one.
    pub fn practise(&mut self, car: u32) -> Option<String> {
        if self.practised.len() >= STEPS[1] || !self.practised.insert(car) {
            return None;
        }
        let n = self.practised.len();
        Some(match STEPS.iter().find(|s| n <= **s) {
            Some(s) if n == *s => "A steadier hand".into(),
            Some(s) => format!("{n} of {s} · a steadier hand soon"),
            None => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn five_and_fifteen_different_cars_make_a_steadier_hand() {
        let mut k = Kit::default();
        assert_eq!(k.practise(1).as_deref(), Some("1 of 5 · a steadier hand soon"));
        assert_eq!(k.practise(1), None, "the same car");
        (2..5).for_each(|n| _ = k.practise(n));
        assert_eq!((k.hand(), k.practise(5).as_deref()), (1.0, Some("A steadier hand")));
        assert_eq!(k.practise(6).as_deref(), Some("6 of 15 · a steadier hand soon"));
        (7..40).for_each(|n| _ = k.practise(n));
        assert_eq!((k.hand(), k.practised.len()), (1.2, 15));
    }

    #[test]
    fn a_pick_breaks_at_the_second_twist_and_the_wear_goes_with_it() {
        let mut k = Kit::default();
        assert!(!k.has(Tool::Pick) && k.has(Tool::Blow));
        k.buy(Tool::Pick);
        assert!(!k.twist());
        let saved: Kit = serde_json::from_str(&serde_json::to_string(&k).unwrap()).unwrap();
        assert_eq!(saved, k);
        assert!(k.twist() && (k.picks, k.bent) == (2, 0));
        k.buy(Tool::Pick);
        k.buy(Tool::Pick);
        assert!(k.picks == 8 && k.refusal(Tool::Pick).is_some());
    }
}
