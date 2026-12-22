//! Fights: who in a car fires back, and how the player stands behind cover.

use crate::car::left;
use bevy::{platform::collections::HashMap, prelude::*};
use oc_combat::{
    driveby::{self, Duel, Reply, Seat, Temper},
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

/// Officers and armed drivers in cars shoot at whoever shoots at them, and officers at three stars without waiting for that.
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
        if !under_fire && (wanted.stars < 3 || holds.contains(who)) {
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
            clear: !people.iter().any(in_line),
            under_fire,
            seed: person.seed,
        };
        // Those who flee are frightened by the traffic itself.
        if let Reply::Fire { skill } = driveby::answer(&duel, now) {
            attack.write(Attack { who, target: to, skill });
        }
    }
}

/// Behind cover the player's figure ducks, and leans to the side it looks out of.
pub fn behind_cover(mut commands: Commands, cover: Res<InCover>, mut player: Query<(Entity, &Body, Option<&mut Stance>), With<Player>>) {
    let Ok((me, body, stance)) = player.single_mut() else { return };
    let new = cover.0.map(|c| {
        let side = left(body.yaw).dot(c.towards);
        Stance { crouch: c.low && c.out < 0.5, lean: if c.round { side * c.out } else { 0.0 } }
    });
    match (stance, new) {
        (Some(mut old), Some(new)) => _ = old.set_if_neq(new),
        (None, Some(new)) => _ = commands.entity(me).try_insert(new),
        (Some(_), None) => _ = commands.entity(me).try_remove::<Stance>(),
        (None, None) => {}
    }
}
