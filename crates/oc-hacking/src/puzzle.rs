//! The short puzzle of a connection: a run of arrows, read off the screen, pressed in order while the world goes on. Harder by level:
//! more steps in less time. Never the same arrow twice in a row, which is hard to see. Deterministic from a seed.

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

/// Seconds the whole run may take, by level: 10 at the easiest, 4 at the hardest.
pub fn limit(level: u8) -> f32 {
    [10.0, 8.0, 6.0, 4.0][level.clamp(1, LEVELS) as usize - 1]
}

/// How many arrows, by level: 3 at the easiest, 6 at the hardest.
pub fn length(level: u8) -> usize {
    level.clamp(1, LEVELS) as usize + 2
}

/// The run as it is now.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Puzzle {
    steps: Vec<Arrow>,
    done: usize,
    left: f32,
    limit: f32,
    /// Wrong arrows so far.
    pub misses: u32,
}

/// What a press did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reply {
    /// The right arrow: the next one is up.
    Step,
    /// The last arrow was right: the connection is made.
    Done,
    /// The wrong arrow: the trace jumps and the same step stays up.
    Miss,
}

impl Puzzle {
    /// A run for `level`, from `seed`.
    pub fn new(level: u8, seed: u64) -> Puzzle {
        let mut rng = Seeds(seed);
        let mut steps: Vec<Arrow> = Vec::with_capacity(length(level));
        while steps.len() < length(level) {
            let next = Arrow::ALL[rng.pick(4)];
            if steps.last() != Some(&next) {
                steps.push(next);
            }
        }
        let limit = limit(level);
        Puzzle { steps, done: 0, left: limit, limit, misses: 0 }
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
    /// Seconds left, and the whole time.
    pub fn left(&self) -> f32 {
        self.left
    }
    pub fn limit(&self) -> f32 {
        self.limit
    }

    /// Presses an arrow.
    pub fn press(&mut self, arrow: Arrow) -> Reply {
        match self.next() {
            Some(want) if want == arrow => {
                self.done += 1;
                if self.done() { Reply::Done } else { Reply::Step }
            }
            _ => {
                self.misses += 1;
                Reply::Miss
            }
        }
    }

    /// Time goes on. Returns true when it has run out.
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
