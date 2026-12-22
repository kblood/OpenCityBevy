//! What the player hears of others' talks, and people who notice that somebody walks behind them.

use crate::lines::OVERHEARD;

/// Seconds between two turns of a talk, and before the next talk is listened to.
const TURN: f64 = 3.2;
const REST: (f64, f64) = (35.0, 25.0);

/// Two people who talk beside the player. One talk at a time.
#[derive(Clone, Debug, Default)]
pub struct Ear {
    talk: Option<Talk>,
    /// Not before this.
    next: f64,
    count: u32,
    /// Where in the list this game began: by the first pair.
    first: Option<u32>,
}
#[derive(Clone, Copy, Debug)]
struct Talk {
    pair: (u64, u64),
    lines: &'static [&'static str],
    turn: usize,
    at: f64,
}
impl Ear {
    /// `near` is the pair the player stands by now, with a seed of theirs. Returns whose turn it is (0 or 1) and the words.
    pub fn step(&mut self, now: f64, near: Option<((u64, u64), u32)>) -> Option<(usize, &'static str)> {
        if let Some(t) = &mut self.talk {
            // Whoever walks on does not hear the rest.
            if near.map(|n| n.0) != Some(t.pair) || t.turn >= t.lines.len() {
                (self.talk, self.next) = (None, now + REST.0 + REST.1 * f64::from(self.count % 3) / 2.0);
                return None;
            }
            if now < t.at {
                return None;
            }
            let said = (t.turn % 2, t.lines[t.turn]);
            (t.turn, t.at) = (t.turn + 1, now + TURN);
            return Some(said);
        }
        let (pair, seed) = near.filter(|_| now >= self.next)?;
        // One after the other from anywhere in the list, so that none comes twice before all have come.
        let first = *self.first.get_or_insert(seed);
        let lines = OVERHEARD[(first as usize % OVERHEARD.len() + self.count as usize * 7) % OVERHEARD.len()];
        self.count += 1;
        self.talk = Some(Talk { pair, lines, turn: 0, at: now + 0.8 });
        None
    }
}

/// Seconds behind somebody until they turn round, and until they have had enough.
pub const FIRST: f32 = 6.0;
pub const LAST: f32 = 13.0;
/// Seconds it takes them to forget it, for each second it went on.
const FORGET: f32 = 1.5;

/// The one the player walks behind.
#[derive(Clone, Copy, Debug, Default)]
pub struct Shadow {
    who: u64,
    seconds: f32,
    asked: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Notices {
    /// Asks what this is about.
    First,
    /// Runs, or turns on the player.
    Last,
}
impl Shadow {
    pub fn step(&mut self, dt: f32, ahead: Option<u64>) -> Option<Notices> {
        match ahead {
            Some(who) if who == self.who => self.seconds += dt,
            // Somebody else steps in between for a moment.
            _ if self.seconds > 0.0 => {
                self.seconds -= dt * FORGET;
                return None;
            }
            Some(who) => *self = Shadow { who, ..Shadow::default() },
            None => return None,
        }
        if self.seconds >= LAST {
            *self = Shadow::default();
            return Some(Notices::Last);
        }
        if self.seconds >= FIRST && !self.asked {
            self.asked = true;
            return Some(Notices::First);
        }
        None
    }
}
