//! What this crate offers and needs beyond `oc-contract`, and who answers it.

use crate::{games::Part, kit::Tool, locks};
use bevy::prelude::*;

/// How a car is guarded, and what is left of it. **Core** puts it on every parked car of somebody else's as it appears; this crate
/// keeps it after that. A car without one opens and starts as it always did. Beside it stands `oc_contract::Unstarted` until this crate
/// has the engine running.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct Guarded(pub locks::Guard);

/// Where the player's hands are at a car of somebody else's. **Core** writes it every frame.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct AtLock(pub Option<At>);
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct At {
    pub car: Entity,
    pub place: Place,
    /// The handle of the door, or the lock at the wheel, in the world.
    pub at: Vec3,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Door,
    Wheel,
}

/// What is in the hands of whoever works at something, for the picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Gear {
    Bar,
    Pick,
    Reader,
    Cutters,
    Drill,
}
impl Gear {
    pub const ALL: [Gear; 5] = [Gear::Bar, Gear::Pick, Gear::Reader, Gear::Cutters, Gear::Drill];
}

/// What the player is at. Written by this crate every frame.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Working {
    /// The hands are busy with a lock, so not free for a weapon.
    pub tool: Option<Tool>,
    pub place: Option<Place>,
    /// They are working right now, and not only waiting there: whoever looks sees it.
    pub at_it: bool,
    /// How far the arm is raised for the blow or the hand pulls at the handle, 0 to 1.
    pub raised: f32,
    /// What they work with at something that is no car. **Core** writes it from the robberies.
    pub gear: Option<Gear>,
    /// The board for the HUD: empty means none.
    pub title: String,
    pub hint: String,
    pub parts: Vec<Part>,
}

/// Something was done to a car. **Core** makes the noise, breaks the glass, and tells whoever was near.
#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub struct Done {
    pub car: Entity,
    pub at: Vec3,
    pub what: What,
    /// It woke the alarm.
    pub alarm: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    /// The window is gone, and the door open.
    Smashed,
    /// The door is open, and all is well.
    Opened,
    /// The handle was pulled, and the door is locked.
    Tried,
    /// The engine runs.
    Started { forced: bool },
    /// The engine coughs under the loud way.
    Coughs,
    /// The player steps back from the door.
    LeftIt,
}

/// Nothing is locked: cars open and start as they did before there was this crate. Only for the play scripts that are not about it.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NoGuards(pub bool);

/// A tool from the workshop, already paid for. Anybody may write it, **this crate answers it**.
#[derive(Message, Clone, Copy, Debug)]
pub struct Bought(pub Tool);

/// The tracker of this car tells where it is. **The police** answer, by way of core: they look for the car, not for a face.
#[derive(Message, Clone, Copy, Debug)]
pub struct Traced {
    pub car: Entity,
}

/// How easy the player wants it. **Core** writes it from the settings.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Easier(pub crate::games::Ease);

/// The hands of a play script: it plays by itself, with this tool. Never in the game.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rehearsal(pub Option<Tool>);
