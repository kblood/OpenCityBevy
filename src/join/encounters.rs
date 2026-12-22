//! The small events of the street: their people wear what they want them to, and the police hear of whoever rings them. Their stalls
//! and parcels are built in [`super::solids`] and [`super::shapes`].

use crate::core::Between;
use bevy::prelude::*;
use oc_encounters::wants::{Looks, Reported};
use oc_figures::wants::Colours;
use oc_police::wants::SetStars;

pub struct EncountersJoin;
impl Plugin for EncountersJoin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (clothes, calls).in_set(Between::Begin));
    }
}

fn clothes(mut commands: Commands, new: Query<(Entity, &Looks), Added<Looks>>) {
    for (e, l) in &new {
        commands.entity(e).try_insert(Colours { top: l.top, legs: l.legs, hat: l.hat });
    }
}

fn calls(mut rang: MessageReader<Reported>, mut set: MessageWriter<SetStars>) {
    set.write_batch(rang.read().map(|_| SetStars { stars: 1 }));
}
