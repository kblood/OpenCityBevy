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

#[cfg(test)]
mod tests {
    use bevy::math::{Vec2, Vec3Swizzles};
    use oc_encounters::place::{CLEAR, owners};

    /// Where something else is marked nothing begins, and these places are always the same.
    #[test]
    fn whoever_misses_a_boat_stands_clear_of_every_mark_on_the_quay() {
        let mut marks: Vec<(String, Vec2)> = oc_leisure::places::marks().into_iter().map(|(id, p)| (id, p.xz())).collect();
        marks.push(("odile".into(), oc_finds::crickets::ODILE_AT.0.xz()));
        marks.extend(oc_finds::trials::COURSES.iter().map(|c| (c.name.into(), c.start().xz())));
        marks.extend(oc_citylife::places::STALLS.iter().map(|s| (s.id.into(), s.counter)));
        marks.extend(oc_errands::people::PEOPLE.iter().flat_map(|p| p.spots().map(move |s| (p.id.into(), Vec2::from(s.at)))));
        for at in owners() {
            let near = marks.iter().find(|m| m.1.distance(at) < CLEAR);
            assert!(near.is_none(), "the owner at {at} stands beside {near:?}");
        }
    }
}
