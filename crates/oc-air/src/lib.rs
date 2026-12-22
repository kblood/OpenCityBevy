//! Helicopters, planes and seaplanes, and the places they fly from.
//!
//! Plain rules live here and need no Bevy: [`spec`] knows the seven aircraft, [`flight`] moves them, [`pilot`] flies a helicopter
//! for others (the police use it), [`land`] knows floors and water, [`places`] the airfield, the pads and the dock,
//! [`traffic`] the visitors, [`shape`] what is drawn, [`damage`] what blows do. The game's side is `plugin` (feature `game`); what
//! others have to do for it stands in [`wants`].
//!
//! Frame: right-handed, y up, metres, `yaw = atan2(x, z)`, +z ahead, +x left.

pub mod chute;
pub mod controls;
pub mod damage;
pub mod flight;
pub mod land;
pub mod pilot;
pub mod places;
#[cfg(feature = "game")]
pub mod plugin;
pub mod shape;
pub mod spec;
pub mod traffic;
pub mod wants;

use glam::{Vec2, Vec3};

/// The fixed step of all rules here, the same as the cars'.
pub const STEP: f32 = 1.0 / 120.0;
pub const GRAVITY: f32 = 9.81;

pub fn flat(p: Vec3) -> Vec2 {
    Vec2::new(p.x, p.z)
}

/// The way a yaw looks, seen from above as (x, z).
pub fn ahead(yaw: f32) -> Vec2 {
    Vec2::new(yaw.sin(), yaw.cos())
}

/// The shortest turn from one yaw to another.
pub fn turn_between(from: f32, to: f32) -> f32 {
    let d = (to - from).rem_euclid(std::f32::consts::TAU);
    if d > std::f32::consts::PI { d - std::f32::consts::TAU } else { d }
}
