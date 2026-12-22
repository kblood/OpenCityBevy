//! Shells from a rack on the mole, one after another, until the time is up.

use crate::hours::share;
use glam::{Vec2, Vec3};

/// The rack, out on the mole and away from everybody.
pub const RACK: Vec2 = Vec2::new(630.5, -150.0);
/// Seconds between two shells.
pub const EVERY: f32 = 0.9;
/// Seconds a shell climbs.
pub const CLIMB: f32 = 1.5;
/// At most so many in the air.
pub const FLYING: usize = 5;
/// Nobody farther away sees or hears it.
pub const REACH: f32 = 1200.0;

const COLOURS: [u32; 7] = [0xff5a4a, 0xffc24a, 0x6ee07a, 0x62b8ff, 0xd98bff, 0xfff0d0, 0xff8ac0];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shell {
    pub from: Vec3,
    pub to: Vec3,
    pub colour: u32,
    /// As in the sky's own message: 1 is about 45 metres across.
    pub size: f32,
}

/// Shell number `k` of that evening; `foot` is the top of the rack.
pub fn shell(day: u32, k: u64, foot: Vec3) -> Shell {
    let dice = |salt: u64| share(&[91, day as u64, k, salt]);
    let to = foot + Vec3::new(dice(1) * 50.0 - 18.0, 70.0 + dice(2) * 40.0, dice(3) * 50.0 - 25.0);
    let colour = COLOURS[(dice(4) * COLOURS.len() as f32) as usize];
    // Every eighth is a big one.
    let size = if k % 8 == 7 { 1.8 } else { 0.8 + dice(5) * 0.5 };
    Shell { from: foot, to, colour, size }
}

impl Shell {
    /// Where it is `t` seconds after it left: fast at first, almost still at the top.
    pub fn at(&self, t: f32) -> Vec3 {
        let left = (1.0 - t / CLIMB).clamp(0.0, 1.0);
        self.from.lerp(self.to, 1.0 - left * left)
    }
}
