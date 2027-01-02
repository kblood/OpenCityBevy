//! What a puppet thing is: the [`Thing`] on it says what its keeper's mirror says, with this machine's own entities in it.

use super::{Follow, Mirror, Puppet};
use crate::{
    mirrors::{Known, Thing, Tie},
    protocol::{Bond, NetId, ShownThing, ShownTie},
};
use bevy::prelude::*;
use oc_contract::Body;
use std::collections::HashSet;

/// Half a metre all round will do: nothing walks into a thing of another machine's.
pub(super) fn body(at: Vec3, yaw: f32) -> Body {
    Body { at, yaw, velocity: Vec3::ZERO, half: Vec3::splat(0.5) }
}

/// Who lies on a thing altogether, by their numbers.
pub(super) fn taken<'a>(things: impl Iterator<Item = &'a ShownThing>) -> HashSet<NetId> {
    things.filter_map(|t| t.tie.as_ref()).filter(|t| t.bond == Bond::Lies && t.share >= ShownTie::WHOLE).filter_map(|t| t.who).collect()
}

pub(super) fn dress(
    mut commands: Commands,
    known: Res<Known>,
    mirrors: Query<Mirror>,
    things: Query<(Entity, &Follow, &Body, Option<&Thing>), With<Puppet>>,
) {
    for (entity, follow, body, was) in &things {
        let Some(shown) = mirrors.get(follow.mirror).ok().and_then(|m| m.7) else { continue };
        let tie = shown.tie.as_ref().map(|t| Tie {
            bond: t.bond,
            who: t.who.and_then(|id| known.entity(id)),
            share: t.share,
            looks: t.looks.as_deref().copied(),
        });
        let now = Thing { at: body.at, yaw: body.yaw, kind: shown.kind.clone(), tie };
        if was != Some(&now) {
            commands.entity(entity).try_insert(now);
        }
    }
}
