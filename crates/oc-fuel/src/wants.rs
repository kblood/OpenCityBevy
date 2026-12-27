//! What this crate needs or offers beyond `oc-contract`, and who answers it. All of it may be missing: the game then works, only
//! poorer.

pub use crate::stations::Block;
use bevy::prelude::*;

/// Whether cars need fuel at all. **Core** copies it from the settings.
#[derive(Resource, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Uses(pub bool);
impl Default for Uses {
    fn default() -> Uses {
        Uses(true)
    }
}

/// How full the tank of what the player drives is, 0 to 1; `None` when it has none, or nobody drives. Written here, **the HUD** shows
/// it through core.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Gauge(pub Option<f32>);

/// The player pours a can into a tank: how far they are, 0 to 1. Written here, **the HUD** shows it as a bar through core.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Pouring(pub Option<f32>);

/// What is wrong with a car that a filling station can put right. **Core** puts it on the cars from the vehicles.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct Ails {
    /// 0 good to 1 dead.
    pub engine: f32,
    pub flats: u8,
}
/// The player has mended the engine and the tyres of this one; dents, glass and paint stay as they are. **Core** answers.
#[derive(Message, Clone, Copy, Debug)]
pub struct Mend(pub Entity);
/// The player works on a car, crouching beside it: how far they are, 0 to 1. Written here, **core** shows it.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Fixing(pub Option<f32>);

/// The player has a full can with them, on foot. Written here; **the figures** put it into their hands through core.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Can(pub bool);

/// On a car that is number N of the player's own: its tank is remembered and saved. **Core** copies it from the economy.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Own(pub u32);
/// The numbers of all cars the player has, those in a garage too. **Core** copies them from the economy.
#[derive(Resource, Clone, Debug, Default, PartialEq, Eq)]
pub struct Fleet(pub Vec<u32>);

/// The racks with the cans, and soot. **Core answers** as it does for the economy's message of the same name.
#[derive(Message, Clone, Debug)]
pub struct Blocks {
    pub key: String,
    pub blocks: Vec<Block>,
}

/// A pump blows up. **The vehicles answer**, through core, as they do for a car: what it hurts, breaks and lights is theirs.
#[derive(Message, Clone, Copy, Debug)]
pub struct Blast {
    pub at: Vec3,
    pub by: Option<Entity>,
    pub size: f32,
}
/// Something has blown up: every blast of the vehicles, these pumps' own too. **Core** copies them here.
#[derive(Message, Clone, Copy, Debug)]
pub struct Boom {
    pub at: Vec3,
    pub by: Option<Entity>,
    pub size: f32,
}
/// The ground burns there, from a bottle. **Core** copies it from the fights.
#[derive(Message, Clone, Copy, Debug)]
pub struct Flames(pub Vec3);
