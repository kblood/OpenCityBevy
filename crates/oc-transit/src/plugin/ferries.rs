//! The ferry near the player: a real boat with a skipper, which the water moves. The skipper only says where to.

use super::*;
use crate::{
    ferry::{DECK, FARE, LANDINGS, Landing, MODEL, PACE, PAINT, Trip},
    in_picture, minutes,
    wants::Steer,
    yaw_of,
};
use oc_contract::{Action, Keeper, Motion, Role};

/// It has a body within this range of the player, and loses it beyond the second.
const COMES: f32 = 260.0;
const GOES: f32 = 330.0;
const REPLACED: f64 = 180.0;
/// The water's own prompt lets one aboard within this of the hull.
const STEP: f32 = 1.7;

/// Along the shore, towards the next landing.
fn heading(trip: &Trip) -> f32 {
    yaw_of(LANDINGS[trip.to()].berth - LANDINGS[trip.from()].berth)
}
/// How far somebody is from the hull. It is much longer than wide.
fn gap(boat: &Body, at: Vec3) -> f32 {
    let (to, way) = (flat(at) - flat(boat.at), crate::ahead(boat.yaw));
    let out = Vec2::new(to.perp_dot(way).abs() - boat.half.x, to.dot(way).abs() - boat.half.z);
    out.max(Vec2::ZERO).length()
}

/// The round: near the player the boat is made, crewed and steered.
pub(super) fn sail(
    (clock, view): (Res<Clock>, Eye),
    mut office: ResMut<Office>,
    mut commands: Commands,
    mut out: Out,
    boats: Query<(&Body, &Vehicle, Option<&Steer>), Without<Person>>,
    people: Query<Has<Dead>, With<Person>>,
) {
    let p = &mut *office;
    let (now, f) = (clock.seconds, &mut p.ferry);
    let Some(me) = p.me.filter(|_| !p.routes.is_empty()) else { return };
    if now < f.away {
        return;
    }
    f.trip.pass(clock.dt, f.boat.is_some());
    let here = flat(me.at);
    let unseen = |at: Vec2, reach: f32| !in_picture(view.eye, view.forward, at, reach);
    let Some(mut boat) = f.boat else {
        let (at, far) = (f.trip.place(), f.trip.place().distance(here));
        if far < COMES && (far > 200.0 || unseen(at, 240.0) || f.called && far > 45.0) {
            p.count += 1;
            f.called = false;
            let (car, skipper) = (commands.spawn_empty().id(), commands.spawn_empty().id());
            let (at, yaw) = (Vec3::new(at.x, DECK, at.y), heading(&f.trip));
            out.make_car.write(MakeCar {
                entity: car,
                owner: TRANSIT,
                model: MODEL.into(),
                paint: PAINT,
                keeper: Keeper::Civilian,
                at,
                yaw,
                motion: Motion::Guided,
            });
            out.make_person.write(MakePerson { entity: skipper, owner: TRANSIT, role: Role::Civilian, seed: 0xfe88 + p.count, at, yaw });
            f.boat = Some(Boat { car, skipper, since: now, crewed: false });
        }
        return;
    };
    let age = now - boat.since;
    let aboard = me.seat.is_some_and(|s| s.0 == boat.car);
    let Ok((body, vehicle, steer)) = boats.get(boat.car) else {
        if age > 3.0 {
            commands.entity(boat.skipper).try_despawn();
            f.boat = None;
        }
        return;
    };
    let sits = vehicle.seats[0] == Some(boat.skipper);
    boat.crewed |= sits;
    f.boat = Some(boat);
    if !sits {
        if !boat.crewed && age < 6.0 {
            out.get_in.write(GetIn { who: boat.skipper, car: boat.car, seat: 0, force: false });
            return;
        }
        // Taken, or its skipper is dead or in the water.
        commands.entity(boat.car).try_remove::<Steer>();
        out.release.write(Release { entity: boat.car, to: "core" });
        p.leaving.push((boat.skipper, now + 3.0));
        if boat.crewed && aboard && people.get(boat.skipper).is_ok_and(|dead| !dead) {
            out.say("Skipper", "That is the ferry! People wait for that!");
        }
        (f.boat, f.away) = (None, now + REPLACED);
        return;
    }
    let at = flat(body.at);
    let far = at.distance(here);
    if !aboard && far > GOES && (far > 450.0 || unseen(at, 460.0)) {
        commands.entity(boat.car).try_despawn();
        commands.entity(boat.skipper).try_despawn();
        f.boat = None;
        return;
    }
    if f.trip.lies() {
        if steer.is_some() {
            commands.entity(boat.car).try_remove::<Steer>();
        }
        return;
    }
    let to = &LANDINGS[f.trip.to()];
    if at.distance(to.berth) < 4.5 && body.velocity.length() < 1.0 {
        f.trip.arrive();
        if aboard {
            out.notice(format!("{} · F  GET OFF", to.name.to_uppercase()));
        }
        return;
    }
    if f.trip.late() && (aboard || unseen(at, 300.0) && unseen(to.berth, 200.0)) {
        // Something held it for minutes. It is there now.
        moor(f, boat.car, &mut out);
        return;
    }
    let want = Steer { to: to.berth, pace: PACE, stop: 2.0 };
    if steer != Some(&want) {
        commands.entity(boat.car).try_insert(want);
    }
}

/// Puts the boat to the landing it is bound for.
fn moor(f: &mut Ferry, car: Entity, out: &mut Out) {
    let (berth, yaw) = (LANDINGS[f.trip.to()].berth, heading(&f.trip));
    out.teleport.write(Teleport { who: car, at: Vec3::new(berth.x, DECK, berth.y), yaw });
    f.trip.arrive();
}

/// What the player can do on a landing and aboard.
pub(super) fn tickets(
    (clock, pressed): (Res<Clock>, Res<Pressed>),
    mut office: ResMut<Office>,
    mut prompt: Offers,
    boats: Query<&Body, Without<Person>>,
    mut out: Out,
) {
    let p = &mut *office;
    let f = &mut p.ferry;
    let Some(me) = p.me.filter(|m| m.free && !p.routes.is_empty() && m.at.x > 600.0) else { return };
    let tap = pressed.now(Action::Interact);
    let to = LANDINGS[f.trip.to()].name.to_uppercase();
    let ours = f.boat.filter(|b| b.crewed);
    if let Some(boat) = ours.filter(|b| me.seat.is_some_and(|s| s.0 == b.car && s.1 != 0)) {
        if f.trip.lies() {
            prompt.offer(24, format!("{} · F  GET OFF · NEXT {to}", LANDINGS[f.trip.from()].name.to_uppercase()));
        } else {
            prompt.offer(24, format!("FERRY TO {to} · E  SKIP TO IT"));
            if tap {
                moor(f, boat.car, &mut out);
                out.notice(format!("{to} · F  GET OFF"));
            }
        }
        return;
    }
    let (landing, far) = Landing::near(flat(me.at));
    if !me.walks() || far > 7.0 || (me.at.y - DECK).abs() > 1.6 {
        return;
    }
    if f.trip.lies()
        && f.trip.from() == landing
        && let Some(boat) = ours
        && let Ok(body) = boats.get(boat.car)
    {
        let gap = gap(body, me.at);
        if gap < STEP + 1.0 {
            // Close to the hull the water answers E itself.
            prompt.offer(24, format!("E  FERRY TO {to} - ${FARE} · F  TAKE THE BOAT"));
            if tap && gap > STEP - 0.5 {
                out.get_in.write(GetIn { who: me.who, car: boat.car, seat: 2, force: false });
            }
        } else {
            prompt.offer(6, format!("FERRY TO {to} · IT LIES HERE NOW"));
        }
        // It does not leave under their nose.
        f.trip.stands = f.trip.stands.max(2.5);
        return;
    }
    let name = LANDINGS[landing].name.to_uppercase();
    if clock.seconds < f.away {
        prompt.offer(6, format!("{name} · NO FERRY FOR NOW"));
        return;
    }
    let seconds = f.trip.eta(landing);
    let can_wait = seconds > 25.0 && f.boat.is_none();
    prompt.offer(6, format!("{name} · FERRY {}{}", minutes(seconds), if can_wait { " · E  WAIT" } else { "" }));
    if tap && can_wait {
        f.called = true;
        for _ in 0..1000 {
            if f.trip.eta(landing) <= 14.0 {
                break;
            }
            f.trip.pass(0.5, false);
        }
    }
}

/// The fare, once a ride, and a dry place to get off.
pub(super) fn hear(
    mut office: ResMut<Office>,
    wallet: Res<oc_contract::Wallet>,
    mut on: MessageReader<GotIn>,
    mut off: MessageReader<GotOut>,
    mut out: Out,
) {
    let p = &mut *office;
    let (Some(me), Some(boat)) = (p.me, p.ferry.boat.filter(|b| b.crewed)) else {
        on.clear();
        off.clear();
        return;
    };
    for _ in on.read().filter(|g| g.who == me.who && g.car == boat.car && g.seat != 0) {
        if !std::mem::replace(&mut p.ferry.paid, true) {
            if wallet.cash >= FARE {
                out.fare(FARE, "Ferry");
            } else {
                out.say("Skipper", "Pay me next time, then.");
            }
        }
    }
    for _ in off.read().filter(|g| g.who == me.who && g.car == boat.car) {
        p.ferry.paid = false;
        let (landing, far) = Landing::near(flat(me.at));
        if far < 13.0 {
            out.teleport.write(Teleport { who: me.who, at: LANDINGS[landing].deck(), yaw: -std::f32::consts::FRAC_PI_2 });
        }
    }
}
