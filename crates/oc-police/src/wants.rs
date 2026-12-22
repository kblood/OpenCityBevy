//! What this crate needs or offers that `oc-contract` does not have yet, and who answers it.

use crate::shapes;
use bevy::prelude::*;
use oc_contract::Crime;
use std::collections::HashSet;

/// Somebody who saw a crime is telling the police and will be done in `calls_in_seconds`. **This crate answers.** Core turns the
/// `Witnessed` of the people and the economy crates into this.
#[derive(Message, Clone, Copy, Debug)]
pub struct Report {
    pub who: Entity,
    pub crime: Crime,
    pub calls_in_seconds: f32,
}

/// The caller was hurt or fled before the call was over. **This crate answers.** Core turns the `CallStopped` of people into this. The crowd shows the prompt and the mark on the map for it.
#[derive(Message, Clone, Copy, Debug)]
pub struct ReportStopped {
    pub who: Entity,
}

/// All stars, calls and searches end now. **This crate answers.** Core turns the `ClearWanted` of the economy (respray) into this.
#[derive(Message, Clone, Copy, Debug, Default)]
pub struct ClearStars;

/// At least this many stars, with the police on their way to the player. **This crate answers.** Missions send it.
#[derive(Message, Clone, Copy, Debug)]
pub struct SetStars {
    pub stars: u8,
}

/// The handcuffs are on the player. **Combat answers** (its message of the same name) with the way to the station and `Setback`.
/// If no `Setback` comes within ten seconds, this crate sends it and moves the player to [`STATION`] itself.
#[derive(Message, Clone, Copy, Debug)]
pub struct Cuffed {
    pub who: Entity,
}

/// A criminal was cuffed, for whoever wants to know (missions, HUD). This crate has already taken them over with `Release`: they
/// stand in cuffs and are gone once nobody looks.
#[derive(Message, Clone, Copy, Debug)]
pub struct Arrested {
    pub who: Entity,
    pub by: Entity,
}

/// This car drove over a spike strip: its tyres are flat. **Vehicles answer** with less grip and speed. Sent once for each car.
#[derive(Message, Clone, Copy, Debug)]
pub struct Spiked {
    pub car: Entity,
}

/// What the police do to the player's own body. **Core reads it**: while `by` is set the player cannot walk, turn or get into a
/// car; while `hands_up` is set core leaves the player's `Act` alone, which is written here in `React`.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlayerHeld {
    /// The officer who is putting the cuffs on.
    pub by: Option<Entity>,
    pub hands_up: bool,
}

/// What the player may know of the police's work. Written here in `Phase::Show`. **The HUD** fills its eye and its bars with it.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Watch {
    /// How sure the surest officer is of having found the suspect, 0 to 1.
    pub sure: f32,
    /// How wide they search, in metres. 0 when nobody does.
    pub radius: f32,
    /// A witness near the player is telling them: how far the call is, 0 to 1.
    pub call: Option<f32>,
    /// The player works at getting out of the cuffs, 0 to 1.
    pub free: Option<f32>,
}

/// Lanes (ids in graph.json) closed by a roadblock. **Traffic reads it** and sends no cars there.
#[derive(Resource, Clone, Debug, Default)]
pub struct RedLanes(pub HashSet<String>);

/// The police helicopter, next to its `Body` (the middle of the cabin). **Core draws it** from [`shapes::HELICOPTER`],
/// [`shapes::ROTOR`] and [`shapes::TAIL`], with a cone of light from it to `beam` while `lit`. **Sound** hums `rotor` on it.
#[derive(Component, Clone, Copy, Debug)]
pub struct Helicopter {
    /// Where the light falls on the ground.
    pub beam: Vec3,
    pub lit: bool,
}
impl Helicopter {
    /// The turn of the big rotor at a time, in radians.
    pub fn rotor(seconds: f64) -> f32 {
        ((seconds * 34.0) % std::f64::consts::TAU) as f32
    }
}

/// A spike strip on the road, next to its `Body`. **Core draws it** from [`shapes::strip`]. It is flat, so it is not a solid.
#[derive(Component, Clone, Debug)]
pub struct SpikeStrip {
    pub shape: Vec<shapes::Block>,
}

/// In front of the police station downtown, where somebody arrested comes out, and the heading there.
pub const STATION: (Vec3, f32) = (Vec3::new(227.72, 0.16, 137.64), std::f32::consts::PI);
