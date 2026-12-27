//! Fights: who in a car fires back, and how the player stands behind cover.

use crate::car::left;
use bevy::{platform::collections::HashMap, prelude::*};
use oc_combat::{
    driveby::{self, Duel, Reply, Seat, Temper},
    trace,
    wants::{InCover, Wields},
    weapons,
};
use oc_contract::*;
use oc_figures::wants::Stance;
use oc_police::wants::{Holds, PlayerHeld};

/// People in cars make up their minds this often.
const EVERY: f64 = 0.2;
/// They stay angry at whoever shot at the car this long.
const REMEMBERS: f64 = 3.0;
/// A bullet passing the middle of the car this near was meant for it.
const NEAR_MISS: f32 = 2.5;
/// Nobody shoots with somebody else this near the line.
const LINE: f32 = 0.7;

/// How near the line from `a` to `b` passes `p`.
fn beside(a: Vec3, b: Vec3, p: Vec3) -> f32 {
    let way = b - a;
    let t = ((p - a).dot(way) / way.length_squared().max(1e-6)).clamp(0.0, 1.0);
    (a + way * t).distance(p)
}

type Folk = (Entity, &'static Person, &'static Body, &'static Health, Option<&'static Seated>, Option<&'static Wields>, Has<Dead>);

/// Officers and armed drivers in cars shoot at whoever shoots at them, and officers at three stars without waiting for that, as
/// long as the police see the player.
pub fn fire_back(
    clock: Res<Clock>,
    town: Res<Town>,
    wanted: Res<Wanted>,
    held: Option<Res<PlayerHeld>>,
    mut fired: MessageReader<Fired>,
    mut grudges: Local<HashMap<Entity, (Entity, f64)>>,
    mut next: Local<f64>,
    people: Query<Folk>,
    players: Query<Entity, With<Player>>,
    holds: Query<(), With<Holds>>,
    cars: Query<(Entity, &Body), (With<Vehicle>, Without<Person>)>,
    mut attack: MessageWriter<Attack>,
) {
    let now = clock.seconds;
    for f in fired.read() {
        let own = people.get(f.by).ok().and_then(|p| p.4).map(|s| s.car);
        for (car, body) in &cars {
            let hit = f.hit.is_some_and(|h| h == car || people.get(h).is_ok_and(|p| p.4.is_some_and(|s| s.car == car)));
            if own != Some(car) && (hit || beside(f.from, f.to, body.at + Vec3::Y * 0.8) < NEAR_MISS) {
                grudges.insert(car, (f.by, now + REMEMBERS));
            }
        }
    }
    // A new game or an old one may set the clock back.
    if now < *next && *next - now <= EVERY {
        return;
    }
    *next = now + EVERY;
    grudges.retain(|_, g| now < g.1);
    let player = players.single().ok();
    let given_up = held.is_some_and(|h| h.hands_up || h.by.is_some());
    for (who, person, body, health, seated, wields, dead) in &people {
        let Some(seated) = seated.filter(|_| !dead && person.role != Role::Player) else { continue };
        let officer = person.role == Role::Officer;
        let grudge = grudges.get(&seated.car).map(|g| g.0);
        let foe = if officer { player.filter(|_| wanted.stars > 0 && !given_up) } else { grudge };
        let Some(foe) = foe.filter(|f| *f != who) else { continue };
        let under_fire = grudge == Some(foe);
        if !under_fire && (wanted.stars < 3 || !wanted.seen || holds.contains(who)) {
            continue;
        }
        let (Ok((_, _, foe_body, _, foe_seat, _, false)), Ok((_, car))) = (people.get(foe), cars.get(seated.car)) else { continue };
        if foe_seat.is_some_and(|s| s.car == seated.car) {
            continue;
        }
        let along = (body.at - car.at).dot(Quat::from_rotation_y(car.yaw) * Vec3::Z).clamp(-car.half.z, car.half.z);
        let seat = Seat { at: car.at, yaw: car.yaw, half: car.half, seat: seated.seat, along };
        let chest = |b: &Body, sits: bool| b.at + Vec3::Y * if sits { 0.7 } else { 1.2 };
        let (from, to) = (seat.muzzle(), chest(foe_body, foe_seat.is_some()));
        let way = to - from;
        if way.length_squared() > 45.0 * 45.0 {
            continue;
        }
        let in_line = |p: (Entity, &Person, &Body, &Health, Option<&Seated>, Option<&Wields>, bool)| {
            let together = p.4.is_some_and(|s| s.car == seated.car || foe_seat.is_some_and(|f| f.car == s.car));
            p.0 != foe && !together && !p.6 && beside(from, to, chest(p.2, p.4.is_some())) < LINE
        };
        // The bullets stop at other vehicles, so nobody aims at one for minutes.
        let past_cars = || {
            let (own, theirs) = (seated.car, foe_seat.map(|s| s.car));
            let others = cars.iter().filter(|c| c.0 != own && Some(c.0) != theirs);
            let mut metal = others.map(|(id, b)| trace::Car { id, at: b.at, yaw: b.yaw, half: b.half, doors: Default::default() });
            let (dir, far) = (way.normalize_or_zero(), way.length());
            !metal.any(|c| c.reach(from, dir).is_some_and(|d| d < far))
        };
        let duel = Duel {
            temper: if officer {
                Temper::Police { stars: wanted.stars }
            } else {
                Temper::Armed { nerve: (person.seed % 101) as f32 / 100.0 }
            },
            seat,
            speed: car.velocity.length(),
            alone: !people.iter().any(|p| p.0 != who && !p.6 && p.4.is_some_and(|s| s.car == seated.car)),
            // Everybody in uniform has a pistol, also while it is put away.
            armed: officer || wields.and_then(|w| weapons::find(w.0)).is_some_and(|w| w.one_handed()),
            health: health.now / health.full.max(1.0),
            foe: to,
            sees: town.solids.sweep(from, way.normalize_or_zero(), way.length(), 0.03) > way.length() - 0.4,
            clear: !people.iter().any(in_line) && past_cars(),
            under_fire,
            seed: person.seed,
        };
        // Those who flee are frightened by the traffic itself.
        if let Reply::Fire { skill } = driveby::answer(&duel, now) {
            attack.write(Attack { who, target: to, skill });
        }
    }
}

/// Behind cover the player's figure ducks, and leans to the side it looks out of. It crouches at a car it works on, too.
pub fn behind_cover(
    mut commands: Commands,
    cover: Res<InCover>,
    fixing: Res<oc_fuel::wants::Fixing>,
    mut player: Query<(Entity, &Body, Option<&mut Stance>), With<Player>>,
) {
    let Ok((me, body, stance)) = player.single_mut() else { return };
    let new = cover.0.map(|c| {
        let side = left(body.yaw).dot(c.towards);
        Stance { crouch: c.low && c.out < 0.5, lean: if c.round { side * c.out } else { 0.0 } }
    });
    let new = new.or(fixing.0.map(|_| Stance { crouch: true, lean: 0.0 }));
    match (stance, new) {
        (Some(mut old), Some(new)) => _ = old.set_if_neq(new),
        (None, Some(new)) => _ = commands.entity(me).try_insert(new),
        (Some(_), None) => _ = commands.entity(me).try_remove::<Stance>(),
        (None, None) => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oc_city::{collide::World as Solids, export::City};
    use std::sync::Arc;

    #[test]
    fn officers_in_a_car_open_fire_only_on_somebody_the_police_see() {
        let mut app = App::new();
        app.add_message::<Fired>().add_message::<Attack>().add_systems(Update, fire_back);
        let city = City { tiles: vec![], parking: vec![], spawn: [0.0; 3], spawn_yaw: 0.0 };
        app.insert_resource(Town { city: Arc::new(city), solids: Arc::new(Solids::from_boxes(vec![])), folder: "".into() });
        let health = Health { now: 100.0, full: 100.0, armour: 0.0 };
        let body = |z: f32, half: Vec3| Body { at: Vec3::Z * z, half, ..default() };
        let person = |role: Role| (Person { role, seed: 1 }, health);
        let man = Vec3::new(0.3, 0.9, 0.3);
        app.world_mut().spawn((Player, person(Role::Player), body(15.0, man)));
        let car = app.world_mut().spawn((Vehicle::default(), body(0.0, Vec3::new(1.0, 0.75, 2.1)))).id();
        app.world_mut().spawn((person(Role::Officer), body(0.0, man), Seated { car, seat: 1 }));
        for (i, (stars, seen, shoots)) in [(3, false, false), (2, true, false), (3, true, true)].into_iter().enumerate() {
            app.insert_resource(Clock { seconds: 1.0 + i as f64, dt: 0.02, ..default() });
            app.insert_resource(Wanted { stars, seen, ..default() });
            app.update();
            let orders = app.world_mut().resource_mut::<Messages<Attack>>().drain().count();
            assert_eq!(orders > 0, shoots, "{stars} stars, seen: {seen}");
        }
        // Another car between them: over its bonnet, but not through its windows, nor through a van.
        let across = std::f32::consts::FRAC_PI_2;
        let other = app.world_mut().spawn((Vehicle::default(), Body { yaw: across, ..body(8.0, Vec3::ONE) })).id();
        for (i, (x, high, shoots)) in [(0.0, 1.5, false), (1.5, 1.5, true), (1.5, 2.6, false)].into_iter().enumerate() {
            let mut car = app.world_mut().get_mut::<Body>(other).unwrap();
            (car.at.x, car.half) = (x, Vec3::new(0.9, high / 2.0, 2.2));
            // One order at a time: they shoot in a rhythm of their own.
            let mut orders = 0;
            for step in 0..20 {
                let seconds = 10.0 * (i + 1) as f64 + step as f64 * 0.25;
                app.insert_resource(Clock { seconds, dt: 0.02, ..default() });
                app.update();
                orders += app.world_mut().resource_mut::<Messages<Attack>>().drain().count();
            }
            assert_eq!(orders > 0, shoots, "{high} m high, {x} m to the side");
        }
    }
}
