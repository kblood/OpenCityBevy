//! Cameras of places and corners: a picture from where each one hangs, turned by the player, put on loop, and wiped. A camera keeps
//! footage of the player only while it is not on loop, and the police get their looks from footage only. A member of staff who
//! watches the screens notices a loop after a while.

use serde::{Deserialize, Serialize};
use std::f32::consts::TAU;

/// Seconds a loop is watched by staff before it is noticed.
pub const NOTICE: f32 = 45.0;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Camera {
    pub id: u32,
    pub place: Option<u32>,
    /// The cameras of one system are stepped through in turn: a shop's, a bank's, a crossing's.
    pub system: u32,
    /// Where it hangs, in metres: x, height, z.
    pub at: [f32; 3],
    /// Where it looks, in radians, from the north and round.
    pub yaw: f32,
    pub looped: bool,
    /// Seconds of the player on tape since the last wipe.
    pub kept: f32,
    /// Seconds staff have watched it on loop.
    pub suspicion: f32,
    /// Whether the loop has been noticed; then it is noticed once.
    pub noticed: bool,
}

/// What a frame of watching did, for the game to answer once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Notice {
    /// Staff have seen the loop: a guard goes to look.
    Loop,
}

impl Camera {
    pub fn new(id: u32, place: Option<u32>, system: u32, at: [f32; 3], yaw: f32) -> Camera {
        Camera { id, place, system, at, yaw: yaw.rem_euclid(TAU), looped: false, kept: 0.0, suspicion: 0.0, noticed: false }
    }

    /// Turns the camera, in radians.
    pub fn turn(&mut self, by: f32) {
        self.yaw = (self.yaw + by).rem_euclid(TAU);
    }

    pub fn loop_on(&mut self) {
        self.looped = true;
    }

    /// Back to live: the loop is gone, and so is the staff's doubt.
    pub fn loop_off(&mut self) {
        self.looped = false;
        self.suspicion = 0.0;
        self.noticed = false;
    }

    /// Wipes the footage. Returns the seconds of the player that were on it.
    pub fn wipe(&mut self) -> f32 {
        std::mem::take(&mut self.kept)
    }

    /// A frame: the player is in the picture (`sees`), and staff watch the screens (`staff`). Returns a notice once, when a loop is seen.
    pub fn record(&mut self, dt: f32, sees: bool, staff: bool) -> Option<Notice> {
        let dt = dt.max(0.0);
        if !self.looped {
            if sees {
                self.kept += dt;
            }
            return None;
        }
        if staff {
            self.suspicion += dt;
        }
        if self.suspicion >= NOTICE && !self.noticed {
            self.noticed = true;
            return Some(Notice::Loop);
        }
        None
    }

    /// Whether the police can get a look at the player from this camera: footage is kept, and it is not on loop.
    pub fn has_looks(&self) -> bool {
        !self.looped && self.kept > 0.0
    }
}

/// The next camera in the same system after `current`, in list order and round again, that `reachable` says is in reach.
/// `None` when there is no other.
pub fn next_in(cameras: &[Camera], current: u32, reachable: impl Fn(&Camera) -> bool) -> Option<u32> {
    let start = cameras.iter().position(|c| c.id == current)?;
    let system = cameras[start].system;
    let n = cameras.len();
    (1..n).map(|step| &cameras[(start + step) % n]).find(|c| c.system == system && c.id != current && reachable(c)).map(|c| c.id)
}
