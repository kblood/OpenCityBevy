//! What this crate needs that the contract does not have, and what it offers. **Core** joins all of it in `join/finds.rs`; without
//! that the game still works, only without pictures, throws and slow motion.
//!
//! The ramps' and the cart's solids are [`crate::ramps::solids`], once for each new city; their parts, to draw, are
//! `Ramp::parts` and [`crate::ramps::cart`]; the lamps on them are `Ramp::lamps`.

use crate::book::Missions;
use bevy::prelude::*;

/// What only others know. **Core** writes it at the start of a frame.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Facts {
    /// The player is in the water.
    pub swims: bool,
    /// How far the story is. It need only be right while a menu is open.
    pub missions: Missions,
}

/// Throw this car up into the air at once, in m/s. **Core** hands it to whoever moves cars.
#[derive(Message, Clone, Copy, Debug)]
pub struct Launch {
    pub car: Entity,
    pub up: f32,
}

/// Odile's car is the player's now. **Core** puts it among the cars they own, or it would be gone as soon as they turn their back.
#[derive(Message, Clone, Copy, Debug)]
pub struct Given(pub Entity);

/// How fast the game's time runs, 1 as always. **Core** sets it on the engine's clock.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct Pace(pub f32);
impl Default for Pace {
    fn default() -> Pace {
        Pace(1.0)
    }
}

/// While it is `Some`, look at this car from the side, along `yaw`. **Core** moves the camera.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Beside(pub Option<(Entity, f32)>);

/// A ring to go through.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gate {
    pub at: Vec3,
    pub yaw: f32,
    pub radius: f32,
    /// It hangs in the air like a hoop, rather than lying on the ground or the water.
    pub hoop: bool,
    pub colour: u32,
}
/// So many at most.
pub const GATES: usize = 3;
pub const CRICKETS: usize = 4;

/// What there is to see just now. **Core** draws it: the crickets with a glint of light now and then.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Scene {
    /// Their numbers.
    pub crickets: Vec<usize>,
    pub gates: Vec<Gate>,
    /// A time trial is on.
    pub trial: bool,
    /// The cones of the driving yard while it is near: where, and which way one lies that was knocked over.
    pub cones: Vec<(Vec3, Option<f32>)>,
    /// The small cases on the sea bed that a diver is after.
    pub cases: Vec<Vec3>,
}

/// The lines of the statistics page, new whenever a menu opens. **Core** hands them to the HUD.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Page(pub Vec<(String, String)>);
