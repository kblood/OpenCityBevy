//! The trace: a meter that rises while the player is connected, jumps on each wrong arrow, and falls back while not. At the top the
//! target has traced the player.

use crate::target::LEVELS;
use serde::{Deserialize, Serialize};

pub const FULL: f32 = 100.0;
/// What is left when the trace is cleared by the player's leaving, per second.
const FALL: f32 = 4.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Trace {
    pub value: f32,
}

/// Per second while connected: 8 at the easiest, 20 at the hardest.
pub fn rise_per_second(level: u8) -> f32 {
    [8.0, 12.0, 16.0, 20.0][level.clamp(1, LEVELS) as usize - 1]
}

/// The jump for a wrong arrow: 15 at the easiest, 30 at the hardest.
pub fn jump(level: u8) -> f32 {
    15.0 + 5.0 * (level.clamp(1, LEVELS) as f32 - 1.0)
}

impl Trace {
    /// Connected for `dt` seconds.
    pub fn connected(&mut self, level: u8, dt: f32) {
        self.value = (self.value + rise_per_second(level) * dt.max(0.0)).min(FULL);
    }

    /// A wrong arrow.
    pub fn miss(&mut self, level: u8) {
        self.value = (self.value + jump(level)).min(FULL);
    }

    /// Not connected for `dt` seconds: the trace goes back down.
    pub fn quiet(&mut self, dt: f32) {
        self.value = (self.value - FALL * dt.max(0.0)).max(0.0);
    }

    pub fn traced(&self) -> bool {
        self.value >= FULL
    }

    /// 0 to 1, for the meter on the screen.
    pub fn share(&self) -> f32 {
        self.value / FULL
    }
}
