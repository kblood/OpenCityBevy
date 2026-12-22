//! Messages between the crowd and other systems that the contract does not have yet.

use crate::lights::Lamp;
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

/// Somebody presses the button at a signalled crossing. Written by the crowd, **answered by traffic** with a walk signal.
#[derive(Message, Clone, Debug)]
pub struct CrossingCall {
    pub junction: String,
    /// 0 to walk along x, 1 along z.
    pub axis: usize,
}

/// Money falls to the ground; the player picks it up by walking over it. Anybody may write it, **this crate answers it**.
#[derive(Message, Clone, Copy, Debug)]
pub struct DropCash {
    pub at: Vec3,
    pub amount: i64,
}

/// On somebody who holds up the phone to film an accident; their `Act` is `CallPhone` meanwhile. Written by the crowd; **figures** may
/// show a raised phone instead of one at the ear.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Films;
