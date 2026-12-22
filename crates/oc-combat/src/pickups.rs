//! What the dead drop, and what lies about: money, rounds, armour and weapons.

use glam::Vec3;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Loot {
    Cash(i64),
    /// This many rounds for each gun carried, 0 for a magazine.
    Rounds(u32),
    Armour,
    Weapon(String, u32),
}

/// Dropped things are gone after this, once nobody looks at them.
pub const SECONDS: f64 = 35.0;
/// More dropped things than this, and the oldest goes.
pub const MOST: usize = 20;

/// Whether the player might see a small thing on the ground go.
pub fn watched(eye: Vec3, forward: Vec3, at: Vec3) -> bool {
    let to = at - eye;
    let far = to.length();
    far < 6.0 || far < 45.0 && to.dot(forward) > far * 0.4
}

pub fn in_reach(feet: Vec3, at: Vec3) -> bool {
    (at.x - feet.x).hypot(at.z - feet.z) <= 1.0 && (at.y - feet.y).abs() <= 1.4
}

/// What somebody had on them. `chance` is from 0 to 1.
pub fn purse(usual: f32, chance: f32) -> i64 {
    ((usual * (0.6 + 0.8 * chance)).round() as i64).max(1)
}

/// Beside the body, not on top of what lies there already.
pub fn beside(feet: Vec3, n: usize) -> Vec3 {
    let (sin, cos) = (n as f32 * 2.4).sin_cos();
    feet + Vec3::new(sin, 0.0, cos) * 0.55
}
