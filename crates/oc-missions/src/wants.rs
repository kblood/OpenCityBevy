//! What this crate needs that `oc-contract` does not have yet, and who should answer it. The game works without the answers, only
//! poorer: no police in the missions that call them, no real fire.

use bevy::prelude::*;

/// The player is wanted with this many stars now, without a witness, because the story says so; 0 ends the search and drops every
/// report. **The police answer.** The same need as the economy's `ClearWanted`: core may join the two.
#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub struct SetWanted {
    pub stars: u8,
    /// Where the police start to look.
    pub at: Vec3,
}

/// Set this car on fire. **Vehicles answer** (`Vehicle.on_fire`). It blows up after `seconds` unless somebody puts it out.
#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub struct Ignite {
    pub car: Entity,
    pub seconds: f32,
}

/// Water on a car: its fire is out when this has come for about two seconds. **Vehicles answer.** Sent each frame that a hose is on
/// it. `out` is true when the fire is to be out at once.
#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub struct Douse {
    pub car: Entity,
    pub seconds: f32,
    pub out: bool,
}

/// The street of the race that is on, from behind the grid to past the last gate; `None` without a race. **Traffic stays out of it.**
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct RaceStreet(pub Option<(Vec2, Vec2)>);

/// Rings on the ground to draw this frame: where missions start, goals, race gates and stops for a fare. Written by this crate;
/// **core draws them** (a flat ring or a pillar of light in the retro style). They are not solid.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Rings(pub Vec<Ring>);
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ring {
    pub at: Vec3,
    pub radius: f32,
    /// `0xrrggbb`
    pub colour: u32,
}
