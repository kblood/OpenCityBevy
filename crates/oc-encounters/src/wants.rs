//! What this crate offers and needs beyond `oc-contract`, and who answers it. The game works without the answers, only poorer.

use bevy::prelude::*;

/// One box of [`Blocks`], with the same fields as the economy's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Block {
    pub centre: Vec3,
    pub size: Vec3,
    pub yaw: f32,
    /// 0xRRGGBB
    pub colour: u32,
    pub solid: bool,
}
/// A stall, a table with cups, a parcel. **Core answers** as it does for the economy's message of the same name: draw the boxes, make
/// the solid ones solid; the same key again replaces them, and an empty list takes them away. All keys begin with
/// `encounters/loot/`, for they change all the time.
#[derive(Message, Clone, Debug)]
pub struct Blocks {
    pub key: &'static str,
    pub blocks: Vec<Block>,
}

/// What somebody of a scene wears. **Figures** dress them so; without it a guard looks like anybody.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Looks {
    pub top: u32,
    pub legs: u32,
    pub hat: Option<u32>,
}

/// Somebody rang the police and gave them a picture of the player. **Police answers** with one star, if there is none.
#[derive(Message, Clone, Copy, Debug)]
pub struct Reported;

/// Begin this scene near the player as soon as there is a place for it, whatever the hour: for tests and for missions. **This
/// crate answers** with [`EncounterNews`]. A scene that is on is called off.
#[derive(Message, Clone, Debug)]
pub struct StartTale {
    /// Such as `purse`: [`Tale::id`](crate::tale::Tale::id).
    pub id: String,
}

/// Somebody got out of the player's taxi, with this face. Now and then their bag did not. **Core sends it** after a fare is paid.
#[derive(Message, Clone, Copy, Debug)]
pub struct Forgot {
    pub seed: u32,
}

/// A scene began or ended. Written by this crate.
#[derive(Message, Clone, Debug, PartialEq)]
pub struct EncounterNews {
    pub id: &'static str,
    /// Where it began.
    pub at: Vec3,
    /// How it went, such as `gave it back`; `None` when it begins.
    pub ended: Option<&'static str>,
}
