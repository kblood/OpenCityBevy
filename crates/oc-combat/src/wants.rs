//! What this crate needs that the contract does not have yet. Each says who should answer or write it.

use crate::pickups::Loot;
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

/// The police have cuffed the player. Written by the police system; this crate answers with the way to the station and `Setback`.
#[derive(Message, Clone, Copy, Debug)]
pub struct Cuffed {
    pub who: Entity,
}

/// Turn the player's view by this much, in radians: recoil, and aim help on a pad. Answered by core, which owns the camera.
#[derive(Message, Clone, Copy, Debug)]
pub struct TurnView {
    /// To the left.
    pub yaw: f32,
    /// Up.
    pub pitch: f32,
}

/// The player's help with aiming, 0 to 1 each. Written by the settings: `pull` should be 0 with a mouse and about 0.6 with a pad.
#[derive(Resource, Clone, Copy, Debug)]
pub struct AimHelp {
    /// Bends shots that pass near somebody. 0 turns it off.
    pub magnet: f32,
    /// Draws the view to a target while aiming.
    pub pull: f32,
}
impl Default for AimHelp {
    fn default() -> Self {
        AimHelp { magnet: 0.35, pull: 0.0 }
    }
}

/// The weapon id a person has in hand, empty for bare hands. Written here on everybody; for figures (draw it) and sound (which shot a
/// `Fired` was).
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Wields(pub &'static str);

/// How dark the screen is while the player is taken to the hospital or the station, 0 to 1, with a word on it. Drawn by the HUD.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Blackout {
    pub dark: f32,
    pub text: &'static str,
}

/// The player is behind cover. Written here, `None` otherwise; core may bring the camera closer and to the side they look out of.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct InCover(pub Option<CoverView>);
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CoverView {
    /// Out of the wall.
    pub normal: Vec2,
    pub low: bool,
    /// 0 hidden to 1 looking out.
    pub out: f32,
}

/// On a small thing on the ground that the player picks up by walking over it. Drawn by the figures system from `Transform`: a
/// roll of notes, a box of rounds, a vest, a weapon.
#[derive(Component, Clone, Debug)]
pub struct Pickup {
    pub loot: Loot,
    /// When it goes away. `None` stays.
    pub until: Option<f64>,
}
