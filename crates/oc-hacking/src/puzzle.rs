//! The short puzzle of a connection: a run of arrows, pressed in order while the world goes on. The next arrow is shown, and it is
//! pressed within a time (1.5 seconds by default, set in the settings); a late or wrong arrow is a slip. Harder by level: more
//! arrows. Never the same arrow twice in a row, which is hard to see. Deterministic from a seed.

use crate::target::LEVELS;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Arrow {
    Up,
    Down,
    Left,
    Right,
}
impl Arrow {
    pub const ALL: [Arrow; 4] = [Arrow::Up, Arrow::Down, Arrow::Left, Arrow::Right];
}

/// Seconds to press each arrow, by default: the same at every level. The settings change it.
pub const KEY: f32 = 1.5;

/// How many arrows, by level: 3 at the easiest, 6 at the hardest.
pub fn length(level: u8) -> usize {
    level.clamp(1, LEVELS) as usize + 2
}

/// The run as it is now.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Puzzle {
    steps: Vec<Arrow>,
    done: usize,
    /// Seconds left for the arrow that is up.
    left: f32,
    /// Seconds for each arrow; `f32::INFINITY` is no limit.
    limit: f32,
    /// Wrong or late arrows so far.
    pub misses: u32,
}

/// What a press did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reply {
    /// The right arrow: the next one is up.
    Step,
    /// The last arrow was right: the connection is made.
    Done,
    /// The wrong or late arrow: the trace jumps and the same step stays up. A late one begins its time again.
    Miss,
}

impl Puzzle {
    /// A run for `level`, from `seed`, with [`KEY`] seconds for each arrow.
    pub fn new(level: u8, seed: u64) -> Puzzle {
        let mut rng = Seeds(seed);
        let mut steps: Vec<Arrow> = Vec::with_capacity(length(level));
        while steps.len() < length(level) {
            let next = Arrow::ALL[rng.pick(4)];
            if steps.last() != Some(&next) {
                steps.push(next);
            }
        }
        Puzzle { steps, done: 0, left: KEY, limit: KEY, misses: 0 }
    }

    /// The same run, with `secs` for each arrow.
    pub fn with_limit(mut self, secs: f32) -> Puzzle {
        self.set_limit(secs);
        self
    }

    /// Changes the time for each arrow. A new time starts the arrow that is up again with it; the same time changes nothing, so
    /// the settings can be copied every frame.
    pub fn set_limit(&mut self, secs: f32) {
        if secs != self.limit {
            (self.limit, self.left) = (secs, secs);
        }
    }

    pub fn steps(&self) -> &[Arrow] {
        &self.steps
    }
    /// The arrow that is up, if the run is not over.
    pub fn next(&self) -> Option<Arrow> {
        self.steps.get(self.done).copied()
    }
    pub fn done(&self) -> bool {
        self.done >= self.steps.len()
    }
    /// Seconds left for the arrow that is up.
    pub fn left(&self) -> f32 {
        self.left
    }
    /// Seconds for each arrow.
    pub fn limit(&self) -> f32 {
        self.limit
    }

    /// Presses an arrow.
    pub fn press(&mut self, arrow: Arrow) -> Reply {
        match self.next() {
            Some(want) if want == arrow => {
                self.done += 1;
                self.left = self.limit;
                if self.done() { Reply::Done } else { Reply::Step }
            }
            _ => {
                self.misses += 1;
                Reply::Miss
            }
        }
    }

    /// The time for the arrow that is up has run out: a slip. The same arrow stays up, and its time begins again.
    pub fn late(&mut self) -> Reply {
        self.misses += 1;
        self.left = self.limit;
        Reply::Miss
    }

    /// Time goes on. Returns true when the arrow that is up has run out of time; see [`Puzzle::late`].
    pub fn tick(&mut self, dt: f32) -> bool {
        self.left = (self.left - dt.max(0.0)).max(0.0);
        self.left <= 0.0 && !self.done()
    }
}

/// SplitMix64, as the other crates use it: small, and the same run from the same seed.
struct Seeds(u64);
impl Seeds {
    fn roll(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn pick(&mut self, n: usize) -> usize {
        (self.roll() % n as u64) as usize
    }
}

impl Puzzle {
    /// How many arrows have been pressed right so far.
    pub fn progress(&self) -> usize {
        self.done
    }
}
