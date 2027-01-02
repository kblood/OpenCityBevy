//! A guest's city before it joins is one of its own: the same cars, patrols, buses and passers-by in the same places as the host's, from the same
//! seed. Left there they would stand inside the host's and block the street, so they are cleared as the guest comes, before any of
//! them has been sent. The screen jumps to the host's side just after. Both happen behind a dark screen, which lifts when the
//! host's street has had a moment to arrive.
//!
//! A guest who comes wanted keeps its stars: its own machine runs the police that hunt it, so their cars stay, and once it has
//! been put down beside the host they are told where it is.

use bevy::prelude::*;
use oc_contract::{Cast, Owner, Person, Player, Role, Seated, Vehicle, Wanted};
use oc_net::{mirrors::MirrorsSystems, seam::Side};
use oc_police::wants::Spotted;

/// So long after coming a guest follows the host, whatever the list of friends says: the host has not seen where it stands yet.
const SETTLES: f32 = 3.0;
/// So long of that the screen is dark, and so long of it the dark lifts.
const DARK: f32 = 1.5;
const LIFTS: f32 = 0.5;

/// The seconds a guest has still to count as one who has only just come.
#[derive(Resource, Default)]
pub struct Newcomer(f32);
impl Newcomer {
    pub fn follows(&self, side: Side) -> bool {
        matches!(side, Side::Guest(_)) && self.0 > 0.0
    }
    /// How dark the screen is, 0 to 1.
    pub fn dark(&self) -> f32 {
        ((self.0 - (SETTLES - DARK)) / LIFTS).clamp(0.0, 1.0)
    }
    /// The count starts again: when the guest comes, and when it is put down beside the host.
    pub(super) fn begin(&mut self) {
        self.0 = SETTLES;
    }
}

pub struct NewcomerPlugin;

impl Plugin for NewcomerPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Newcomer>().add_message::<Spotted>();
        app.add_systems(Update, clear_own_street.before(MirrorsSystems));
    }
}

type Cars<'w, 's> = Query<'w, 's, (Entity, &'static Vehicle, &'static Owner), Without<Cast>>;

/// Takes away the traffic, the patrols, the buses and the passers-by that this machine made while it was alone.
fn clear_own_street(
    mut commands: Commands,
    side: Res<Side>,
    time: Res<Time<Real>>,
    mut newcomer: ResMut<Newcomer>,
    mut was: Local<bool>,
    cars: Cars,
    people: Query<(Entity, &Person, &Owner), (Without<Seated>, Without<Cast>, Without<Player>)>,
    players: Query<(), With<Player>>,
    wanted: Option<Res<Wanted>>,
    mut spotted: MessageWriter<Spotted>,
) {
    let hunted = wanted.is_some_and(|w| w.stars > 0);
    // The host has put it down somewhere else than where the police last saw it.
    if newcomer.0 > 0.0 && newcomer.0 <= time.delta_secs() && hunted {
        spotted.write(Spotted);
    }
    newcomer.0 = (newcomer.0 - time.delta_secs()).max(0.0);
    let guest = matches!(*side, Side::Guest(_));
    let came = guest && !*was;
    *was = guest;
    if !came {
        return;
    }
    newcomer.begin();
    for (car, vehicle, owner) in &cars {
        let riders = || vehicle.seats.iter().flatten().copied();
        // The patrols and the buses of the city too, which the host has its own of. Those parked at the station stand in nobody's way.
        let made_here = match owner.0 {
            "traffic" => true,
            "police" => vehicle.seats[0].is_some() && !hunted,
            "transit" => vehicle.model == "city_bus",
            _ => false,
        };
        if !made_here || riders().any(|r| players.contains(r)) {
            continue;
        }
        for entity in riders().chain([car]) {
            commands.entity(entity).try_despawn();
        }
    }
    for (entity, person, owner) in &people {
        if owner.0 == "people" && person.role == Role::Civilian {
            commands.entity(entity).try_despawn();
        }
    }
}
