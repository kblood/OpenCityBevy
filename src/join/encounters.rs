//! The small events of the street: their people wear what they want them to, and the police hear of whoever rings them. Their stalls
//! and parcels are built in [`super::solids`] and [`super::shapes`].

use crate::core::Between;
use bevy::{math::Vec2, prelude::*};
use oc_encounters::{
    show::Lay,
    wants::{Forgot, Looks, Reported},
};
use oc_figures::wants::Colours;
use oc_hud::wants::Marker;
use oc_missions::wants::FareDone;
use oc_police::wants::SetStars;
use oc_transit::wants::Departures;

pub struct EncountersJoin;
impl Plugin for EncountersJoin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (clothes, calls, forgets, lay).in_set(Between::Begin));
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

fn forgets(mut paid: MessageReader<FareDone>, mut forgot: MessageWriter<Forgot>) {
    forgot.write_batch(paid.read().map(|f| Forgot { seed: f.seed }));
}

/// What the people of the street know about the city.
fn lay(marker: Res<Marker>, ferry: Res<Departures>, mut lay: ResMut<Lay>) {
    if lay.workshops.is_empty() {
        lay.workshops = oc_economy::respray::all().iter().map(|w| Vec2::from(w.bay.at)).collect();
    }
    lay.marker = marker.0;
    // Market Pier and Harbor Pier.
    (lay.leaves, lay.round) = ([ferry.leaves[0], ferry.leaves[1]], ferry.round);
}

#[cfg(test)]
mod tests {
    use bevy::math::{Vec2, Vec3Swizzles};
    use oc_encounters::place::{CLEAR, owners};

    #[test]
    fn the_band_goes_to_the_real_quays() {
        for (ours, real) in oc_encounters::place::QUAYS.into_iter().zip(&oc_transit::ferry::LANDINGS) {
            assert_eq!(ours, real.stage, "{}", real.name);
        }
    }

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
