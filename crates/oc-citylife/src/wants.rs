//! What this crate offers and needs beyond `oc-contract`, and who answers it. Everything may be missing: then the places are only
//! poorer.

use crate::shapes::Set;
use bevy::prelude::*;
use oc_contract::Crime;

pub use crate::poses::{Gear, Posture};

/// Everything that stands at the places. **Written here** once a city is there, and `up` again when something is set up or taken
/// away. **Core** draws it and makes its solid parts stand in the way.
#[derive(Resource, Clone, Debug, Default)]
pub struct Built {
    pub sets: Vec<Set>,
    /// Which of the sets stand now, in the same order.
    pub up: Vec<bool>,
}

/// On an entity with a `Transform` that shows one thing: a broom in somebody's hands, a ball, the wheel. **Core** draws it.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Thing(pub Gear);

/// Lamps that burn now near the player. **Core** adds them to the other lamps that light the ground.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Lamps(pub Vec<Lamp>);
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lamp {
    pub at: Vec3,
    pub reach: f32,
    /// `0xrrggbb`
    pub colour: u32,
}

/// The stalls that are open, by the ids of their shops. **Core** copies them to the economy's `Stalls`, which sells there.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Stalls(pub Vec<&'static str>);

/// Music or a fire, on an entity with a `Body` that exists only while it can be heard. **Core** copies it to sound's `Hum`.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct Music {
    pub sound: &'static str,
    pub volume: f32,
}

/// What somebody wears at work, for the figures' `Colours`: top, legs and cap as `0xrrggbb`. **Core** copies it.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Outfit(pub u32, pub u32, pub u32);

/// Carries a box in both arms, of this size and colour. **Core** copies it to the figures' `Carries`.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct Load {
    pub size: Vec3,
    pub colour: u32,
}

/// Goes into the water because they like it. **Core** puts the water's `Bather` on them.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Bathes;

/// The player rides on the wheel: where they are, for the camera. **Core** looks at them from outside while it is something.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Rider(pub Option<Seat>);
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seat {
    pub at: Vec3,
    pub yaw: f32,
    pub velocity: Vec3,
}

/// Somebody who comes along with the player on foot, and would ride on the wheel with them. **Core** writes it.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Company(pub Option<Entity>);
/// What becomes of them at the wheel. **Written here.**
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Shared {
    /// The wheel waits for them there. **Core** has them walk up to it.
    pub goes: Option<Vec2>,
    /// They climb in, ride or climb out: that is ours alone.
    pub aboard: Option<Entity>,
    /// The two are over the city.
    pub high: bool,
}

/// The radio tells what goes on. **Core** copies it to sound's `RadioNews`.
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub struct News {
    pub station: &'static str,
    pub text: &'static str,
}

/// One who was called out of the street's crowd is given back to it in peace, together with a `Release`. **Core** tells the crowd,
/// which otherwise has them run away.
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Return {
    pub who: Entity,
}

/// One of our people saw a crime and phones about it; [`CallStopped`] when it does not come to that. **Core** copies both to the
/// police, as those of the crowd.
#[derive(Message, Clone, Copy, Debug)]
pub struct Witnessed {
    pub who: Entity,
    pub crime: Crime,
    pub calls_in_seconds: f32,
}
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub struct CallStopped {
    pub who: Entity,
}

/// The tennis courts near the player, for whoever would like to play there. **Written here**, and **core** tells the games for fun.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Courts(pub Vec<Open>);
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Open {
    pub id: usize,
    /// The middle, on the ground, and which way the side of the second player is.
    pub at: Vec3,
    pub yaw: f32,
    /// The two who play now.
    pub players: Option<[Entity; 2]>,
}
/// The player has taken over a side of one of them. **Core** writes it while they play.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Joined(pub Option<Match>);
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Match {
    /// Which court, and whose side is the player's now: that one makes room and looks on.
    pub id: usize,
    pub side: u8,
    /// The player brought somebody to play against: both make room.
    pub both: bool,
    /// Where the other one runs, and how fast.
    pub goal: Vec2,
    pub pace: f32,
    /// Their arm, from -1 far back over 0 at the ball to 1.
    pub arm: Option<f32>,
}

/// A shell of the fireworks, or its spark on the way up when `size` is under 0.3. **Core** copies it to the sky's `Firework`.
#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub struct Shell {
    pub at: Vec3,
    pub colour: u32,
    pub size: f32,
}
