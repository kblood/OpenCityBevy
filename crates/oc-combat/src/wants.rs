//! What this crate needs that the contract does not have yet. Each says who should answer or write it.

use crate::{aim::Help, pickups::Loot};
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

/// The player's help with aiming. Written by the settings: `magnet` 0 turns the bending of shots off; `pull` should be 0 with a
/// mouse and about 0.6 with a pad.
#[derive(Resource, Clone, Copy, Debug)]
pub struct AimHelp(pub Help);
impl Default for AimHelp {
    fn default() -> Self {
        AimHelp(Help { magnet: 0.35, pull: 0.0 })
    }
}

/// The weapon id a person has in hand, empty for bare hands. Written here on everybody; for figures (draw it) and sound (which shot a
/// `Fired` was).
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Wields(pub &'static str);

/// On somebody who carries a box, drags a body or swims: the weapon is put away until it is gone, and no gun, blow, block or
/// cover on foot. Written by core.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HandsFull;

/// The story has taken the player's weapons, or their will to use them: nothing is drawn and no blow starts, on foot or in a car.
/// What they own stays theirs. Written by core.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Unarmed(pub bool);

/// How dark the screen is while the player is taken to the hospital or the station, 0 to 1, with a word on it. Drawn by the HUD.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Blackout {
    pub dark: f32,
    pub text: &'static str,
}

/// On everybody in a car whose gun is out of the window. Written here, and taken away again. `Act` is then `Aim`, `Fire` or `Reload`
/// instead of `Sit`.
/// - **Core**: while the player has it, do not swing the camera back behind the car.
/// - **Figures**: lean out and hold the arm along `way`; without it the hands stay on the wheel.
/// - **HUD**: `Held::aiming` shows the crosshair as on foot. Its bindings have aim and fire for the car already; `Reload`,
///   `NextWeapon` and `LastWeapon` should count in a car too. Until then an empty gun is loaded by itself.
///
/// People in cars shoot when somebody sends the contract's `Attack` for them, as on foot. **Police, people and missions** decide that
/// with `driveby::answer`, or core does it for them, as crates do not know each other.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct CarAim {
    /// The gun, in the world.
    pub from: Vec3,
    /// Where it points, length 1.
    pub way: Vec3,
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
    /// Along the wall: the way they look out, or went last.
    pub towards: Vec2,
    /// They look round an edge and not over the wall.
    pub round: bool,
}

/// On a small thing on the ground that the player picks up by walking over it. Drawn by the figures system from `Transform`: a
/// roll of notes, a box of rounds, a vest, a weapon.
#[derive(Component, Clone, Debug)]
pub struct Pickup {
    pub loot: Loot,
    /// When it goes away. `None` stays.
    pub until: Option<f64>,
}

/// The player gave themselves up: they keep their weapons and pay half the bail. **Core** copies it from the police.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Lenient(pub bool);
