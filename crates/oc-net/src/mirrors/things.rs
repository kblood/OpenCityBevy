//! The mirrors of things that are neither people nor vehicles: stretchers, hoses, and later bags. Who makes such a thing writes a
//! [`Thing`] on it; on the others' machines the puppets part writes the same on a puppet, and they draw it from that.

use crate::protocol::{Bond, ShownThing, ShownTie, ThingKind};
use bevy::prelude::*;
use oc_figures::looks::Looks;

/// On the game's entity of a thing the others are to see.
#[derive(Component, Clone, Debug, PartialEq)]
pub struct Thing {
    /// Where it is seen, which is not always where its body is.
    pub at: Vec3,
    pub yaw: f32,
    pub kind: ThingKind,
    pub tie: Option<Tie>,
}

/// [`ShownTie`] with this machine's own entity in it.
#[derive(Clone, Debug, PartialEq)]
pub struct Tie {
    pub bond: Bond,
    pub who: Option<Entity>,
    pub share: u8,
    pub looks: Option<Looks>,
}

/// What goes to the others. `was` is what was told before: whoever has been taken onto the thing is gone here by now, and
/// their number is still the one to tell.
pub(super) fn shown(thing: &Thing, number: impl Fn(Entity) -> Option<crate::protocol::NetId>, was: Option<&ShownThing>) -> ShownThing {
    let tie = thing.tie.as_ref().map(|tie| {
        let before = was.and_then(|w| w.tie.as_ref()).filter(|_| tie.share >= ShownTie::WHOLE).and_then(|t| t.who);
        ShownTie { bond: tie.bond, who: tie.who.and_then(&number).or(before), share: tie.share, looks: tie.looks.map(Box::new) }
    });
    ShownThing { kind: thing.kind.clone(), tie }
}

/// Seconds between two tellings of a thing: a hose and its water are many pieces that change all the time.
pub(super) fn every(kind: &ThingKind) -> f64 {
    match kind {
        ThingKind::Bar { .. } => 0.2,
        _ => 0.1,
    }
}

/// A change that cannot wait: somebody is on it now, or the water is turned on or off.
pub(super) fn urgent(was: &ShownThing, now: &ShownThing) -> bool {
    let whole = |t: &ShownThing| t.tie.as_ref().is_some_and(|t| t.share >= ShownTie::WHOLE);
    std::mem::discriminant(&was.kind) != std::mem::discriminant(&now.kind)
        || whole(was) != whole(now)
        || matches!((&was.kind, &now.kind), (ThingKind::Nozzle { open: a, .. }, ThingKind::Nozzle { open: b, .. }) if a != b)
}
