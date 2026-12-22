//! Aircraft: their solids in the city, their riders and sounds, and the instruments in the HUD. The camera asks for itself, see
//! [`Game::look`], and the skins and the material come from the stage.

use super::solids::edit;
use crate::game::Game;
use bevy::prelude::*;
use oc_air::{
    spec::Kind,
    wants::{self as air, AirSolid, CameraWish, Drone, Engine, FlightNow, Gauge, Rider},
};
use oc_contract::Town;
use oc_figures::wants::{Perch, Rides};
use oc_hud::wants::{Flight, Instruments};
use oc_sound::{table, wants::Hum};

/// The airfield, the pads and the dock join the city once; parked aircraft come and go.
pub fn solids(town: Option<ResMut<Town>>, game: Option<ResMut<Game>>, mut news: MessageReader<AirSolid>, mut built: Local<bool>) {
    let (Some(mut town), Some(mut game)) = (town, game) else { return };
    if *built && news.is_empty() {
        return;
    }
    edit(&mut town, &mut game, |world| {
        if !std::mem::replace(&mut *built, true) {
            world.add(air::solids());
        }
        for n in news.read() {
            match n.solid {
                Some(solid) => world.put(n.key, solid),
                None => world.remove(n.key),
            }
        }
    });
}

/// The camera's wish, before core places the camera.
pub fn camera(wish: Res<CameraWish>, game: Option<ResMut<Game>>) {
    if let Some(mut game) = game
        && game.flight != wish.0
    {
        game.flight = wish.0;
    }
}

pub fn riders(
    mut commands: Commands,
    mut aboard: Query<(Entity, &Rider, Option<&mut Rides>)>,
    mut left: RemovedComponents<Rider>,
    others: Query<(), Without<Rider>>,
) {
    for (who, r, rides) in &mut aboard {
        let now = Rides { pose: Perch::Sit, seat: r.hip, turn: r.turn, hands: r.hands, feet: r.feet, torso_lean: r.lean };
        match rides {
            Some(mut old) => *old = now,
            None => _ = commands.entity(who).try_insert(now),
        }
    }
    for who in left.read().filter(|e| others.contains(*e)) {
        commands.entity(who).try_remove::<Rides>();
    }
}

pub fn hums(
    mut commands: Commands,
    mut engines: Query<(Entity, &Drone, Option<&mut Hum>), Changed<Drone>>,
    mut off: RemovedComponents<Drone>,
    others: Query<(), Without<Drone>>,
) {
    for (who, d, hum) in &mut engines {
        // Until there is a propeller, a fast rotor will do.
        let (sound, pitch) = if table::find(d.sound).is_some() { (d.sound, d.pitch) } else { ("rotor", d.pitch * 2.4) };
        let now = Hum { sound, volume: d.volume, pitch };
        match hum {
            Some(mut old) => *old = now,
            None => _ = commands.entity(who).try_insert(now),
        }
    }
    for who in off.read().filter(|e| others.contains(*e)) {
        commands.entity(who).try_remove::<Hum>();
    }
}

/// What the pilot must know now, the worst first, and whether it is in red.
fn word(g: &Gauge) -> (&'static str, bool) {
    match g.engine {
        _ if g.kind.is_none() => ("", false),
        _ if g.fire => ("FIRE", true),
        _ if g.stall => ("STALL", true),
        Engine::Dead => ("ENGINE DEAD", true),
        Engine::Rough => ("ENGINE ROUGH", true),
        Engine::Off => ("ENGINE OFF", false),
        Engine::Starting if g.kind == Some(Kind::Heli) => ("ROTOR SLOW", false),
        _ if g.flaps > 0.05 => ("FLAPS", false),
        _ => ("", false),
    }
}

pub fn instruments(now: Res<FlightNow>, mut hud: ResMut<Flight>) {
    let shown = now.0.as_ref().map(|g| {
        let (word, alarm) = word(g);
        Instruments { height: g.height, climb: g.climb, heading: g.heading, power: g.kind.map(|_| g.lever), word, alarm }
    });
    hud.set_if_neq(Flight(shown));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_skins_are_in_the_order_the_aircraft_expect() {
        assert_eq!(crate::join::copter::AIRCRAFT, oc_air::spec::IDS);
    }

    #[test]
    fn every_sound_of_the_aircraft_exists_or_has_a_stand_in() {
        for name in ["rotor", "splash", "metal_light", "door", "hit_blunt", "denied"] {
            assert!(table::find(name).is_some(), "{name}");
        }
    }
}
