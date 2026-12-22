//! Public transport: three bus lines, a hanging tram over the wide east-west road, and a small ferry across the bay.
//!
//! All of them run all day by plain rules. A bus far from the player is a number that moves along its line; it becomes a real bus
//! with a driver when it comes near. The tram is a function of its own clock, and the ferry is a real boat with a skipper.
//!
//! The player can also drive a bus as work, from the depot by Lake Road or from a stand in the street.
//!
//! Everything but `plugin` and `wants` is plain rules without an engine: metres, seconds, `yaw = atan2(x, z)`, and points on the
//! ground as `Vec2(x, z)`. The lines are made up, like the stops' names.

pub mod bus;
pub mod depot;
pub mod ferry;
pub mod lines;
pub mod numbers;
pub mod path;
pub mod roads;
pub mod shift;
pub mod tram;

#[cfg(feature = "game")]
pub mod plugin;
#[cfg(feature = "game")]
pub mod wants;

use glam::{Vec2, Vec3};

pub fn flat(p: Vec3) -> Vec2 {
    Vec2::new(p.x, p.z)
}
pub fn ahead(yaw: f32) -> Vec2 {
    Vec2::new(yaw.sin(), yaw.cos())
}
pub fn right(yaw: f32) -> Vec2 {
    Vec2::new(-yaw.cos(), yaw.sin())
}
pub fn yaw_of(way: Vec2) -> f32 {
    way.x.atan2(way.y)
}
/// The same angle between minus pi and pi.
pub fn wrap(angle: f32) -> f32 {
    angle.sin().atan2(angle.cos())
}
/// A point in a vehicle's own frame (+x left, y up, +z ahead) in the world.
pub fn from_frame(at: Vec3, yaw: f32, p: Vec3) -> Vec3 {
    let side = right(yaw) * -p.x + ahead(yaw) * p.z;
    at + Vec3::new(side.x, p.y, side.y)
}

/// Whether the camera could see something appear at `p`.
pub fn in_picture(eye: Vec3, forward: Vec3, p: Vec2, reach: f32) -> bool {
    let (to, look) = (p - flat(eye), flat(forward));
    let far = to.length();
    far < 14.0 || (far < reach && to.dot(look) > far * look.length() * 0.42)
}

/// A number from 0 to 1 that is always the same for the same `seed` and `n`.
pub fn chance(seed: u32, n: u32) -> f32 {
    let mut x = ((seed as u64) << 32) | n as u64;
    x = (x ^ (x >> 30)).wrapping_add(0x9e37_79b9_7f4a_7c15).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    ((x ^ (x >> 31)) >> 40) as f32 / (1u64 << 24) as f32
}

/// "NOW", "1 MIN", "4 MIN".
pub fn minutes(seconds: f32) -> String {
    match (seconds / 60.0).ceil() as u32 {
        _ if seconds < 12.0 => "NOW".into(),
        n => format!("{n} MIN"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chance_is_fair_and_minutes_are_never_too_early() {
        let all: Vec<f32> = (0..400).map(|n| chance(7, n)).collect();
        let mean = all.iter().sum::<f32>() / 400.0;
        assert!((0.42..0.58).contains(&mean), "{mean}");
        assert!(all.iter().all(|v| (0.0..1.0).contains(v)));
        assert_eq!(chance(7, 3), all[3]);
        assert_ne!(chance(8, 3), all[3]);
        assert_eq!((minutes(5.0), minutes(30.0), minutes(61.0)), ("NOW".into(), "1 MIN".into(), "2 MIN".into()));
    }
}
