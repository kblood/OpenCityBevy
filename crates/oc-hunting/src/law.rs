//! The licence: who has one, for what, and how it is lost. Time is counted in days of the game, with the hour as a fraction.

use crate::kinds::{GAME, place};
use std::mem::{Discriminant, discriminant};

pub const FEE: i64 = 120;
pub const LASTS: f64 = 7.0;
/// Nobody may pay for longer than this ahead.
const AHEAD: f64 = 14.0;
/// For something protected: the licence is gone for so many days, and this is the fine.
pub const BAN: f64 = 3.0;
pub const FINE: i64 = 250;
/// For one too many.
pub const OVER: i64 = 60;
/// One mistake is one mistake, however many shots it had; another kind of mistake is another one.
const SAME: f64 = 10.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Law {
    /// The licence is good until then.
    pub until: f64,
    /// No new one before then.
    pub banned: f64,
    /// Shot today, by the places in [`GAME`], and which day that is.
    pub today: [u32; GAME.len()],
    pub day: u32,
    /// When the last mistake was, in seconds of play, and what it was.
    pub(crate) fined: Option<(f64, Discriminant<Verdict>)>,
}

/// What a shot at an animal means.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Fair,
    /// Without a licence.
    Poached,
    /// The limit of the day was reached already: it costs a fine as soon as anybody tells the police.
    OneTooMany,
    /// Protected: whoever has a licence loses it as soon as anybody tells the police.
    Protected {
        licensed: bool,
    },
    /// The same mistake still.
    Known,
}

impl Law {
    pub fn licensed(&self, now: f64) -> bool {
        now < self.until
    }
    pub fn banned(&self, now: f64) -> bool {
        now < self.banned
    }
    /// Buys a week, or another one behind the present one. False when there is nothing to buy.
    pub fn renew(&mut self, now: f64) -> bool {
        if self.banned(now) || self.until + LASTS > now + AHEAD + 0.5 {
            return false;
        }
        self.until = self.until.max(now) + LASTS;
        true
    }
    pub fn dawn(&mut self, day: u32) {
        if self.day != day {
            (self.day, self.today) = (day, [0; GAME.len()]);
        }
    }
    pub fn left(&self, kind: usize) -> u32 {
        GAME[kind].limit.saturating_sub(self.today[kind])
    }

    /// `wanted`: this very animal is somebody's order, and does not count.
    pub fn judge(&mut self, kind: &str, wanted: bool, now: f64, seconds: f64) -> Verdict {
        let verdict = match place(kind) {
            Some(_) if !self.licensed(now) => Verdict::Poached,
            Some(k) if wanted || self.left(k) > 0 => return Verdict::Fair,
            Some(_) => Verdict::OneTooMany,
            None => Verdict::Protected { licensed: self.licensed(now) },
        };
        // The clock may have been set back by another game.
        if self.fined.is_some_and(|f| f.1 == discriminant(&verdict) && (0.0..SAME).contains(&(seconds - f.0))) {
            return Verdict::Known;
        }
        self.fined = Some((seconds, discriminant(&verdict)));
        verdict
    }
    /// Somebody has seen what was shot at.
    pub fn lose(&mut self, now: f64) {
        (self.until, self.banned) = (0.0, now + BAN);
    }
    pub fn count(&mut self, kind: usize) {
        self.today[kind] += 1;
    }
}
