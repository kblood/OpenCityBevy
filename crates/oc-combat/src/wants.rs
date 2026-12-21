//! Messages this crate sends that the contract does not have yet. Each says who should answer it.

use bevy::prelude::*;

/// A bullet or a swing hit a car. Answered by the vehicles system: it wears the car, breaks glass, starts a fire.
#[derive(Message, Clone, Copy, Debug)]
pub struct ShotCar {
    pub car: Entity,
    pub by: Option<Entity>,
    /// What the same hit would do to a person's chest.
    pub amount: f32,
    pub at: Vec3,
    /// The direction the bullet flew, length 1.
    pub way: Vec3,
}
