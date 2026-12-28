//! Messages between the crowd and other systems that the contract does not have yet.

use crate::lights::Lamp;
pub use crate::{
    meet::{How, Met, Nearby},
    temper::Sort,
};
use bevy::prelude::*;
use oc_contract::Crime;
use std::collections::BTreeMap;

/// Somebody saw a crime and is phoning about it. Written by the crowd; **the police lane answers it** and decides what it
/// leads to. The crime becomes a report `calls_in_seconds` from now, unless [`CallStopped`] with the same `who` comes first.
#[derive(Message, Clone, Copy, Debug)]
pub struct Witnessed {
    /// The caller.
    pub who: Entity,
    pub crime: Crime,
    /// Time to get away, dial and explain. 0 when the call has been made.
    pub calls_in_seconds: f32,
}

/// The caller died, was hurt or fled too far before the call was over. Written by the crowd; **the police lane** drops the
/// pending [`Witnessed`] of `who`.
#[derive(Message, Clone, Copy, Debug)]
pub struct CallStopped {
    pub who: Entity,
}

/// What the walk signals show, by junction id (`graph.json`): for people walking along x, then along z. Written by traffic, or
/// by core from traffic's signals, each frame before `Phase::Think`'s people. A signalled junction that is not listed runs on
/// this crate's own cycle, which the cars know nothing about.
#[derive(Resource, Clone, Debug, Default)]
pub struct WalkLights(pub BTreeMap<String, [Lamp; 2]>);

/// The player goes about with a hidden face: people step aside and look. **The wardrobe writes it**, by way of core.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Masked(pub bool);

/// On a car whose doors or boot stand open: metres they reach out over its sides to the right and left, and behind it. The crowd walks
/// round them. **Core writes it.**
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct Opened {
    pub right: f32,
    pub left: f32,
    pub behind: f32,
}

/// Somebody presses the button at a signalled crossing. Written by the crowd, **answered by traffic** with a walk signal.
#[derive(Message, Clone, Debug)]
pub struct CrossingCall {
    pub junction: String,
    /// 0 to walk along x, 1 along z.
    pub axis: usize,
}

/// Whoever is released to the crowd in the same frame, or was in the last one, walks on in peace instead of running away. Written by
/// whoever had them, **this crate answers it**.
#[derive(Message, Clone, Copy, Debug)]
pub struct StrollOn {
    pub who: Entity,
}

/// On a mugger whom another system has taken over: so much of what they carry was the player's. **Core** gives it back when the police
/// arrest them.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct StolenCash(pub i64);

/// Something is or will be pulled tight between these two points: whoever of the crowd is there steps aside, as before a car that
/// blows its horn. About once a second is often enough. Anybody may write it, **this crate answers it**.
#[derive(Message, Clone, Copy, Debug)]
pub struct StepAside {
    pub from: Vec3,
    pub to: Vec3,
}

/// Money falls to the ground; the player picks it up by walking over it. Anybody may write it, **this crate answers it**.
#[derive(Message, Clone, Copy, Debug)]
pub struct DropCash {
    pub at: Vec3,
    pub amount: i64,
}

/// Who is beside the player: to talk to, to overhear, to walk behind. Written by the crowd each frame in `Phase::Think`.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Meeting(pub Nearby);

/// The player has talked with one of the crowd, or followed them. Whoever leads the talk writes it, **this crate answers it**.
#[derive(Message, Clone, Copy, Debug)]
pub struct Treat {
    pub who: Entity,
    pub how: How,
}
