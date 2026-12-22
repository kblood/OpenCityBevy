//! Aircraft: their solids in the city, their riders and sounds, and the instruments in the HUD. The camera asks for itself, see
//! [`Game::look`], and the skins and the material come from the stage.

use super::solids::edit;
use crate::{cab::deck, game::Game};
use bevy::prelude::*;
use oc_air::{
    flight::Craft,
    places::SPOTS,
    plugin::{Aircraft, Hangar},
    spec::{IDS, Kind},
    wants::{self as air, AirSolid, CameraWish, Drone, Engine, FlightNow, Gauge, Rider},
};
use oc_contract::{Act, Keeper, Seated, Town, Vehicle};
use oc_figures::wants::{Perch, Rides};
use oc_hud::wants::{Flight, Instruments};
use oc_sky::wants::Beacons;
use oc_sound::wants::Hum;
use oc_water::wants::Swimmer;

/// The airfield and the pads join the city once; parked aircraft come and go.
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

/// The runway's and the pads' lamps are seen from far away.
pub fn lamps(mut beacons: ResMut<Beacons>) {
    beacons.0.extend(air::lamps());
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
    game: Option<Res<Game>>,
    mut aboard: Query<(Entity, &Rider, Option<&mut Rides>, Option<&Seated>)>,
    crafts: Query<&Aircraft>,
    mut left: RemovedComponents<Rider>,
    others: Query<(), Without<Rider>>,
) {
    // Whoever looks out of their own eyes sees the stick or the yoke that is drawn for them, and their hands on it.
    let pilot = game.filter(|g| g.eye.own.is_some_and(|o| o.seat.is_some())).map(|g| g.me);
    for (who, r, rides, seated) in &mut aboard {
        let flies = seated.filter(|s| s.seat == 0 && pilot == Some(who)).and_then(|s| crafts.get(s.car).ok());
        let hands = flies.map_or(r.hands, |a| deck::hands(a.kind, &a.moving).map(|h| r.hip + r.turn * h));
        let now = Rides { pose: Perch::Sit, seat: r.hip, turn: r.turn, hands, feet: r.feet, torso_lean: r.lean };
        match rides {
            Some(mut old) => *old = now,
            // Whoever climbed in from the water swims no more.
            None => _ = commands.entity(who).try_insert(now).try_remove::<Swimmer>(),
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
        let now = Hum { sound: d.sound, volume: d.volume, pitch: d.pitch };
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

/// For tests and scripts: takes somebody out of the aircraft they are in, which is gone, and with an `id` puts them at the controls
/// of a new one, flying at `speed`. A helicopter hovers at 0; on the ground its rotor turns.
pub fn aloft(world: &mut World, who: Entity, id: &str, at: Vec3, yaw: f32, speed: f32) -> Option<Entity> {
    if let Some(old) = world.get::<Seated>(who).map(|s| s.car).filter(|c| world.get::<Aircraft>(*c).is_some()) {
        world.entity_mut(who).remove::<(Seated, Rider)>();
        world.entity_mut(old).despawn();
    }
    let hangar = world.resource::<Hangar>().clone();
    let Some(kind) = IDS.iter().position(|i| *i == id) else {
        world.entity_mut(who).insert(Act::Move);
        return None;
    };
    let craft = Craft::flying(&hangar.0[kind].spec, at, yaw, speed);
    let paint = SPOTS.iter().find(|s| s.model == id).map_or(0xffffff, |s| s.paint);
    let car = world.spawn(Aircraft::new(kind, craft).bundle(&hangar, paint, Keeper::Player)).id();
    if let Some(mut vehicle) = world.get_mut::<Vehicle>(car) {
        vehicle.seats[0] = Some(who);
    }
    world.entity_mut(who).insert((Seated { car, seat: 0 }, Act::Sit));
    Some(car)
}

#[cfg(test)]
mod tests {
    use bevy::math::Vec2;

    #[test]
    fn everybody_knows_the_same_aircraft() {
        assert_eq!(crate::join::copter::AIRCRAFT, oc_air::spec::IDS);
        assert!(oc_air::spec::IDS.iter().all(|id| oc_missions::sea::is_aircraft(id)));
    }

    #[test]
    fn the_army_drives_in_through_the_airfields_gate() {
        let mut world = crate::collide::World::from_boxes(oc_air::places::solids().collect());
        crate::join::water::shore(&mut world);
        let (from, to) = (Vec2::new(-600.0, 2.0), Vec2::new(-820.0, 10.0));
        let mut way = oc_army::open::across(&world, from, to);
        assert!(way.last().unwrap().distance(to) < 8.0, "{way:?}");
        way.insert(0, from);
        // Where it crosses the line of the fence.
        let leg = way.windows(2).find(|l| l[1].x < -740.0).unwrap();
        let z = leg[0].lerp(leg[1], (leg[0].x + 740.0) / (leg[0].x - leg[1].x)).y;
        assert!(z.abs() < 6.0, "through the fence at {z}: {way:?}");
    }

    #[test]
    fn every_sound_of_the_aircraft_exists() {
        for name in ["rotor", "propeller", "stall", "splash", "metal_light", "door", "hit_blunt"] {
            assert!(oc_sound::table::find(name).is_some(), "{name}");
        }
    }
}
