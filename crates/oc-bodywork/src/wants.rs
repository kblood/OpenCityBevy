//! What this crate offers and needs beyond `oc-contract`, and who answers it. Core moves and draws the cars, so core knows how one
//! lies and shows what [`Panels`] says.

use crate::{SLOTS, cut::Plan, swing::Swings, tip::Lie};
use bevy::prelude::*;
use std::{collections::HashMap, sync::Arc};

/// What E does behind a car and beside one that lies. It runs before `Phase::Think`, where others listen to that key, and takes
/// the press away from them. It gives way to a higher prompt.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct AtCar;

// ---- written by core ----------------------------------------------------------------------------------------------------

/// Where the bodies open, by model id. A vehicle that is not here has nothing to open.
#[derive(Resource, Clone, Default)]
pub struct Shapes(pub HashMap<String, Shape>);
#[derive(Clone)]
pub struct Shape {
    pub plan: Arc<Plan>,
    /// The z of the car's middle in the mesh. `Body::at` is there.
    pub middle: f32,
    pub kilograms: f32,
}

/// On a car whose sides were hit hard enough for this crate: wear of front, rear, left, right and top. Taken away by a repair.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct Bruises(pub [f32; 5]);

/// Individual locks and hinges broken by direct hits, by panel slot.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[component(storage = "SparseSet")]
pub struct Hinges {
    pub loose: u8,
    pub torn: u8,
}

/// On a car that lies on its side or roof, as long as it does.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct Lying {
    pub lie: Lie,
    /// It has come to rest.
    pub still: bool,
    /// 1 when its roof points to its left, -1 to its right: people push there.
    pub side: f32,
    /// Half of what it covers on the ground: across and along.
    pub half: Vec2,
}

/// This car is the player's own number N, and its boot is saved.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Owned(pub u32);
/// The number of every car that is the player's by right: what lies in the boot of one lies in the boots of all. A stolen one that
/// is kept has its own number and its own boot.
pub const SHARED: u32 = 0;
/// All numbers the player owns, also of cars that are not in the street now.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Fleet(pub Vec<u32>);

/// Boxes of goods: in the player's arms, and in cars.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Boxes {
    pub carried: Option<(String, i64)>,
    pub stowed: Vec<(Entity, String, i64)>,
}

/// Places where E does something else, and how far round them: nobody opens a boot there. Core writes them once.
#[derive(Resource, Clone, Debug, Default)]
pub struct KeptClear(pub Vec<(Vec2, f32)>);

// ---- answered here ------------------------------------------------------------------------------------------------------

/// Hold a door, the bonnet or the boot open for so long.
#[derive(Message, Clone, Copy, Debug)]
pub struct OpenPanel {
    pub car: Entity,
    /// See [`crate::SLOTS`].
    pub slot: usize,
    pub seconds: f32,
}

// ---- written here, answered by core -------------------------------------------------------------------------------------

/// On a car while anything about its doors differs from a new one's. Core draws it.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Panels {
    pub all: Swings,
    /// Parts already shed, including four pieces of trim after the hinged panels.
    pub gone: u16,
    pub(crate) speed: Vec3,
}
impl Panels {
    /// Parts missing from a car returning from the garage have already fallen off.
    pub fn returned(gone: u16) -> Self {
        Self { gone, ..Self::default() }
    }

    /// Which ones do not lie in their frames.
    pub fn shows(&self) -> [bool; SLOTS] {
        self.all.map(|s| s.shows())
    }
}

/// People push this car back on its wheels, in this frame: radians a second.
#[derive(Message, Clone, Copy, Debug)]
pub struct Heave {
    pub car: Entity,
    pub rate: f32,
}
/// Nobody looks: put it on its wheels.
#[derive(Message, Clone, Copy, Debug)]
pub struct Upright(pub Entity);
/// Its petrol burns.
#[derive(Message, Clone, Copy, Debug)]
pub struct Catch(pub Entity);

/// Boxes that change their place. Core passes it on to whoever keeps them.
#[derive(Message, Clone, Debug, PartialEq)]
pub enum Haul {
    /// Out of the player's arms.
    Into(Entity),
    /// The last one put in, into the player's empty arms.
    OutOf(Entity),
    /// A new one, in this car or in the player's arms.
    New { car: Option<Entity>, name: String, worth: i64 },
    /// All that lie in one car, into another; without one they are gone.
    Over { from: Entity, to: Option<Entity> },
}
