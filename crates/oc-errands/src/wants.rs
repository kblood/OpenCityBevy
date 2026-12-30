//! What this crate offers and needs beyond `oc-contract`, and who answers it. The game works without the answers, only poorer.

pub use crate::{life::Quests, people::Looks as Wear, phone::Page};
use bevy::prelude::*;

/// What the missions say of our quests, and whether something is on. **Core writes it** from the missions.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Story {
    pub quests: Quests,
    /// The mission that is on, and its goal, counted from 0.
    pub playing: Option<(String, usize)>,
}

/// Somebody has asked for it, and the player said yes. `who` stands there and is released to the missions in this frame. **The
/// missions answer** (their `Begin`), and give them back when their part is over.
#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub struct Begin {
    pub quest: &'static str,
    pub who: Entity,
}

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
/// What stands there because of a quest. **Core answers** as it does for the economy's message of the same name; all keys begin with
/// `errands/loot/`, for they come and go.
#[derive(Message, Clone, Debug)]
pub struct Blocks {
    pub key: String,
    pub blocks: Vec<Block>,
}

/// What one of ours wears. **Figures** dress them so.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Looks(pub Wear);

/// A small light over whoever has something to ask, near the player. **Core draws it** with the missions' rings.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Marks(pub Vec<Vec3>);

/// What the player's friends are good for, all the time. **Core tells** the water (`lungs`: twice as long under water) and the economy
/// (`rebate`: so many of a hundred back at every counter).
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Gifts {
    pub lungs: bool,
    pub rebate: i64,
}

/// Somebody does the player a good turn at this moment. **Core answers**.
#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub enum Favoured {
    /// Two stars at most go away.
    Calm,
    /// This car is as new.
    Mend(Entity),
    /// So many hours pass.
    Hours(f32),
}

/// A place for the player's map. **The HUD answers** with its marker and the route.
#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub struct MarkMap(pub Vec2);

/// Our row on the phone's first page. **Core** puts it there.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct PhoneRow {
    pub right: String,
    pub note: String,
}
/// The player chose our row. **Core sends it**.
#[derive(Message, Clone, Copy, Debug)]
pub struct OpenPhone;
/// Our page is shut: back to the phone's first one. **Core** passes it on.
#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub struct ToPhone;

/// Who the player is talking with now, if anybody: the figure of that person looks at the player while the talk goes on.
/// **Errands write it** from their talk; the game's figures read it.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Talking(pub Option<Entity>);
