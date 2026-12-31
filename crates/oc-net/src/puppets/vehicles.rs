//! What a puppet vehicle looks and sounds like, as its keeper says. Wheels, steering and lean come from how it moves (core does that
//! for every `Guided` car).

use super::{Follow, Mirror, NET};
use crate::mirrors::Marked;
use bevy::prelude::*;
use oc_contract::*;
use std::collections::HashMap;

/// So long a car that somebody here went for, and did not take, is left to them before it follows its keeper again.
const LET_BE: f32 = 8.0;

type Shown = (Entity, &'static Follow, &'static mut Vehicle, &'static mut Owner, Has<OffRoad>, Option<&'static Marked>);

pub(super) fn dress(
    mut commands: Commands,
    time: Res<Time<Real>>,
    mirrors: Query<Mirror>,
    mut cars: Query<Shown>,
    players: Query<(), With<Player>>,
    mut taken: Local<HashMap<Entity, f32>>,
) {
    taken.retain(|e, _| cars.contains(*e));
    for (entity, follow, mut car, mut owner, off_road, marked) in &mut cars {
        // Core takes the owner away from a car somebody here goes for. It is theirs while they are at it.
        if owner.0 != NET {
            let since = taken.entry(entity).or_default();
            *since += time.delta_secs();
            let driven = car.seats[0].is_some_and(|who| players.contains(who));
            if !driven && car.seats[0].is_none() && *since > LET_BE {
                owner.0 = NET;
            }
        } else {
            taken.remove(&entity);
        }
        if owner.0 != NET {
            continue;
        }
        let Some(shown) = mirrors.get(follow.mirror).ok().and_then(|m| m.5) else { continue };
        macro_rules! keep {
            ($($field:ident),*) => {$(
                if car.$field != shown.$field {
                    car.$field = Clone::clone(&shown.$field);
                }
            )*};
        }
        keep!(model, paint, keeper, shape, on_fire, lights, siren, horn, blinker);
        if let Some(marks) = shown.marks.as_deref()
            && marked.is_none_or(|m| m.0 != *marks)
        {
            commands.entity(entity).try_insert(Marked(marks.clone()));
        }
        match shown.off_road {
            Some(kind) => _ = commands.entity(entity).try_insert(kind),
            None if off_road => _ = commands.entity(entity).try_remove::<OffRoad>(),
            None => {}
        }
    }
}
