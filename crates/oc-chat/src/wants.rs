//! What this crate needs to be told, and what it asks for. Core copies both from and to the crowd and the HUD.

pub use crate::talk::{Kind, Place, Stranger, Tip};
use bevy::prelude::*;

/// Somebody of the crowd.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Someone {
    pub who: Entity,
    pub is: Stranger,
}

/// The people round the player, as the **crowd** sees them each frame. All of it empty while the player is not on foot.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Street {
    /// Whom the player stands before and could talk to.
    pub facing: Option<Someone>,
    /// Who stands and listens to the player, after [`Order::Listen`].
    pub listens: Option<Entity>,
    /// Two who talk with each other within hearing.
    pub pair: Option<(Someone, Someone)>,
    /// Whom the player walks close behind.
    pub ahead: Option<Someone>,
}

/// What one may ask the way to, and what people know. **Core** fills it from the shops, the garages and the hideouts.
#[derive(Resource, Clone, Debug, Default)]
pub struct Known {
    pub places: Vec<Place>,
    pub tips: Vec<Tip>,
}

/// What somebody of the crowd is to do. Answered by the **crowd**, which leaves out whoever has something better to do by now.
#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub struct Bid {
    pub who: Entity,
    pub order: Order,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Order {
    /// Stand and look at the player for so many seconds.
    Listen(f32),
    Leave,
    StepBack,
    Flee,
    ComeAt,
}

/// A place for the player's map. Answered by the **HUD** with its marker and the route.
#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub struct MarkMap(pub Vec2);
