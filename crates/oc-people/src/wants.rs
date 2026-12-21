//! Messages between the crowd and other systems that the contract does not have yet.

use bevy::prelude::*;
use oc_contract::Crime;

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
