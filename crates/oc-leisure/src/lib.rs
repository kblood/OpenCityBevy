//! Things to do for fun: fishing, basketball shots, an arcade cabinet, an air-gun range, mini golf, tennis, pool, darts,
//! games at a table and a mug pushed along one.
//!
//! Every game is plain rules here, stepped with the player's [`Keys`] and a seeded [`Chance`]; `plugin` places them in the city, and
//! lends them the keys, the camera and the purse.

pub mod arcade;
pub mod build;
pub mod courier;
pub mod darts;
pub mod fish;
pub mod font;
pub mod golf;
pub mod hoops;
pub mod lights;
pub mod mugs;
pub mod places;
#[cfg(feature = "game")]
pub mod plugin;
pub mod pool;
pub mod range;
pub mod records;
pub mod sea;
pub mod tables;
pub mod tennis;
pub mod toss;
#[cfg(feature = "game")]
pub mod wants;

use glam::{Vec2, Vec3};

/// What the player does in a game this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Keys {
    /// The main key: charge, reel, fire.
    pub main: bool,
    /// Pressed this very frame.
    pub main_now: bool,
    /// The second key: steady the gun.
    pub steady: bool,
    /// The third key, this very frame: let a fish go.
    pub other_now: bool,
    /// x to the right, y forward.
    pub step: Vec2,
    /// Where the player looks, as `atan2(x, z)`.
    pub aim: f32,
}

/// Small seeded chance: the same seed gives the same game.
#[derive(Clone, Copy, Debug)]
pub struct Chance(pub u64);
impl Chance {
    pub fn roll(&mut self) -> u32 {
        // SplitMix64.
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 32) as u32
    }
    /// From 0 up to, but not including, 1.
    pub fn unit(&mut self) -> f32 {
        (self.roll() >> 8) as f32 / (1u32 << 24) as f32
    }
    pub fn between(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.unit()
    }
}

/// Power by holding the main key: it grows to 1, falls back to 0 and grows again until the key is let go.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Charge {
    held: Option<f32>,
}
impl Charge {
    /// `rise` is the time from 0 to 1. Gives the power once, when the key is let go.
    pub fn step(&mut self, keys: &Keys, rise: f32, dt: f32) -> Option<f32> {
        match self.held {
            None if keys.main_now => {
                self.held = Some(0.0);
                None
            }
            None => None,
            Some(t) if keys.main => {
                self.held = Some((t + dt / rise) % 2.0);
                None
            }
            Some(_) => {
                let power = self.power();
                self.held = None;
                Some(power)
            }
        }
    }
    pub fn power(&self) -> f32 {
        self.held.map_or(0.0, |t| if t > 1.0 { 2.0 - t } else { t })
    }
    pub fn on(&self) -> bool {
        self.held.is_some()
    }
}

pub(crate) fn flat(v: Vec3) -> Vec2 {
    Vec2::new(v.x, v.z)
}
/// The direction of a yaw on the ground.
pub fn ahead(yaw: f32) -> Vec2 {
    Vec2::new(yaw.sin(), yaw.cos())
}
/// The yaw of a direction on the ground.
pub fn yaw_of(way: Vec2) -> f32 {
    way.x.atan2(way.y)
}
/// The shortest turn from one yaw to another.
pub fn turn_to(from: f32, to: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    (to - from + PI).rem_euclid(TAU) - PI
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn power_comes_once_and_yaws_agree_with_ways() {
        let mut c = Charge::default();
        let press = Keys { main: true, main_now: true, ..Default::default() };
        let hold = Keys { main: true, ..Default::default() };
        assert_eq!(c.step(&hold, 1.0, 0.1), None, "a key held from before does not start it");
        assert!(!c.on());
        c.step(&press, 1.0, 0.1);
        for _ in 0..5 {
            c.step(&hold, 1.0, 0.1);
        }
        assert!((c.power() - 0.5).abs() < 1e-3);
        for _ in 0..10 {
            c.step(&hold, 1.0, 0.1);
        }
        assert!((c.power() - 0.5).abs() < 1e-3, "on the way down again");
        let let_go = c.step(&Keys::default(), 1.0, 0.1);
        assert!(let_go.is_some_and(|p| (p - 0.5).abs() < 1e-3));
        assert_eq!(c.step(&Keys::default(), 1.0, 0.1), None);
        for yaw in [-3.0f32, -1.0, 0.0, 0.5, 2.0] {
            assert!((yaw_of(ahead(yaw)) - yaw).abs() < 1e-5);
        }
        assert!((turn_to(3.0, -3.0) - (std::f32::consts::TAU - 6.0)).abs() < 1e-5);
    }
}
