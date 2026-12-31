//! The ferries near the player: real boats with a skipper, which the water moves. The skipper only says where to.

use super::*;
use crate::{
    ferry::{DECK, FERRIES, LANDINGS, Landing, MODEL, PAINT, Trip, serves},
    in_picture, minutes,
    wants::Steer,
    yaw_of,
};
use oc_contract::{Action, Keeper, Motion, Role, Wanted};

/// It has a body within this range of the player, and loses it beyond the second.
const COMES: f32 = 260.0;
const GOES: f32 = 330.0;
/// So near a landing one waits for it, and it neither appears nor vanishes there.
const WAITS: f32 = 12.0;
/// Nobody waits for one that is no farther off than this.
const AWAY: f32 = 60.0;
const REPLACED: f64 = 180.0;
/// The water's own prompt lets one aboard within this of the hull.
const STEP: f32 = 1.7;

/// Towards the next landing, which is along its stage.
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
    turf: Option<Res<Turf>>,
    boats: Boats,
    people: Query<Has<Dead>, With<Person>>,
) {
    let p = &mut *office;
    let Some(me) = p.me.filter(|_| !p.routes.is_empty()) else { return };
    for which in 0..FERRIES.len() {
        let mut f = std::mem::take(&mut p.ferries[which]);
        one(which, &mut f, p, me, (&clock, &view, turf.as_deref()), &mut commands, &mut out, &boats, &people);
        p.ferries[which] = f;
    }
}

type Boats<'w, 's, 'a> = Query<'w, 's, (&'a Body, &'a Vehicle, Option<&'a Steer>), Without<Person>>;

#[allow(clippy::too_many_arguments)]
fn one(
    which: usize,
    f: &mut Ferry,
    p: &mut Office,
    me: Me,
    (clock, view, turf): (&Clock, &View, Option<&Turf>),
    commands: &mut Commands,
    out: &mut Out,
    boats: &Boats,
    people: &Query<Has<Dead>, With<Person>>,
) {
    let now = clock.seconds;
    if now < f.away {
        return;
    }
    let lay = f.trip.lies();
    f.trip.pass(clock.dt, f.boat.is_some());
    let here = flat(me.at);
    let unseen = |at: Vec2, reach: f32| !in_picture(view.eye, view.forward, at, reach);
    let Some(mut boat) = f.boat else {
        let (landing, off) = Landing::of(which, here);
        let bound = if f.trip.lies() { f.trip.from() } else { f.trip.to() };
        if off < WAITS && bound == landing {
            // It cannot appear before their eyes, and one that only the timetable knows takes nobody along: it comes from farther out.
            for _ in 0..400 {
                let (at, far) = (f.trip.place(), f.trip.place().distance(here));
                if far > 200.0 || far > 100.0 && unseen(at, 240.0) || f.called && far > 45.0 {
                    break;
                }
                f.trip.back(0.5);
            }
        }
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
            (f.boat, f.paid) = (None, false);
        }
        return;
    };
    let dead = people.get(boat.skipper).is_ok_and(|dead| dead);
    let sits = vehicle.seats[0] == Some(boat.skipper) && !dead;
    boat.crewed |= sits;
    f.boat = Some(boat);
    if !sits {
        if !boat.crewed && !dead && age < 6.0 {
            out.get_in.write(GetIn { who: boat.skipper, car: boat.car, seat: 0, force: false });
            return;
        }
        // Taken, or its skipper is dead or in the water.
        commands.entity(boat.car).try_remove::<Steer>();
        out.release.write(Release { entity: boat.car, to: "core" });
        p.leaving.push((boat.skipper, now, now + 600.0));
        if dead {
            // A dead hand at the helm would hold the boat to its course.
            out.get_out.write(GetOut { who: boat.skipper, dive: false });
        } else if boat.crewed && aboard {
            out.say("Skipper", "That is the ferry! People wait for that!");
        }
        (f.boat, f.paid, f.away) = (None, false, now + REPLACED);
        return;
    }
    let at = flat(body.at);
    let far = at.distance(here);
    if !aboard && far > GOES && (far > 450.0 || unseen(at, 460.0)) && !Turf::friend_within(turf, at, 450.0) {
        commands.entity(boat.car).try_despawn();
        commands.entity(boat.skipper).try_despawn();
        f.boat = None;
        return;
    }
    if f.trip.lies() {
        // The skipper holds it at the berth: without a word from here it would drift off with the last push of its engine.
        hold(which, commands, boat.car, steer, LANDINGS[f.trip.from()].berth);
        return;
    }
    if lay {
        out.sound("ferry_horn", Some(body.at), 1.0, 1.0);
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
        moor(f, boat.car, out);
        return;
    }
    f.trip.measure(at.distance(to.berth), crate::wrap(body.yaw - yaw_of(to.berth - at)));
    hold(which, commands, boat.car, steer, f.trip.course(at));
}

/// Tells the skipper where the boat belongs.
fn hold(which: usize, commands: &mut Commands, boat: Entity, now: Option<&Steer>, to: Vec2) {
    let want = Steer { to, pace: FERRIES[which].pace, stop: 2.0 };
    if now != Some(&want) {
        commands.entity(boat).try_insert(want);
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
    (clock, pressed, wanted): (Res<Clock>, Res<Pressed>, Res<Wanted>),
    mut office: ResMut<Office>,
    mut prompt: Offers,
    boats: Query<(&Body, &Vehicle), Without<Person>>,
    mut out: Out,
) {
    let p = &mut *office;
    let Some(me) = p.me.filter(|m| m.free && !p.routes.is_empty() && m.at.x > 600.0) else { return };
    let (landing, far) = Landing::near(flat(me.at));
    // The one they sit in, or else the one that calls here.
    let sits = |f: &Ferry| f.boat.is_some_and(|b| me.seat.is_some_and(|s| s.0 == b.car));
    let which = p.ferries.iter().position(sits).unwrap_or(serves(landing));
    let (f, fare) = (&mut p.ferries[which], FERRIES[which].fare);
    let tap = pressed.now(Action::Interact);
    let to = LANDINGS[f.trip.to()].name.to_uppercase();
    let ours = f.boat.filter(|b| b.crewed);
    if let Some(boat) = ours.filter(|b| me.seat.is_some_and(|s| s.0 == b.car && s.1 != 0)) {
        if f.trip.lies() {
            prompt.offer(24, format!("{} · F  GET OFF · NEXT {to}", LANDINGS[f.trip.from()].name.to_uppercase()));
        } else {
            // With the police after them it would be a way to vanish.
            let skip = if wanted.stars == 0 { " · E  SKIP TO IT" } else { "" };
            if press(&mut prompt, 24, format!("FERRY TO {to}{skip}"), tap) && wanted.stars == 0 {
                moor(f, boat.car, &mut out);
                out.answer(format!("{to} · F  GET OFF"));
            }
        }
        return;
    }
    if !me.walks() || far > 7.0 || (me.at.y - DECK).abs() > 1.6 {
        return;
    }
    let on_stage = LANDINGS[landing].on_stage(flat(me.at));
    if f.trip.lies()
        && f.trip.from() == landing
        && let Some(boat) = ours
        && let Ok((body, vehicle)) = boats.get(boat.car)
    {
        let gap = gap(body, me.at);
        if on_stage && gap < STEP + 1.0 {
            let text = if wanted.stars == 0 {
                format!("E  FERRY TO {to} - ${fare} · F  TAKE THE BOAT")
            } else {
                "NO RIDE WITH THE POLICE AFTER YOU · F  TAKE THE BOAT".into()
            };
            if press(&mut prompt, 24, text, tap)
                && wanted.stars == 0
                && let Some(seat) = (1..vehicle.seats.len()).find(|s| vehicle.seats[*s].is_none())
            {
                out.get_in.write(GetIn { who: me.who, car: boat.car, seat: seat as u8, force: false });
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
    // The real boat is out of the way too once it has left.
    let away = |b: Boat| b.crewed && boats.get(b.car).is_ok_and(|(body, _)| flat(body.at).distance(flat(me.at)) > AWAY);
    let can_wait = on_stage && seconds > 25.0 && f.boat.is_none_or(away);
    let text = format!("{name} · FERRY {}{}", minutes(seconds), if can_wait { " · E  WAIT" } else { "" });
    if press(&mut prompt, 6, text, tap) && can_wait {
        for _ in 0..1000 {
            f.trip.pass(0.5, false);
            if f.trip.eta(landing) <= 16.0 {
                break;
            }
        }
        match f.boat {
            Some(boat) => {
                let at = f.trip.place();
                out.teleport.write(Teleport { who: boat.car, at: Vec3::new(at.x, DECK, at.y), yaw: heading(&f.trip) });
            }
            None => f.called = true,
        }
    }
}

/// The fare, once a ride. Off the boat they walk by themselves: that is the water's.
pub(super) fn hear(
    mut office: ResMut<Office>,
    wallet: Res<oc_contract::Wallet>,
    mut on: MessageReader<GotIn>,
    mut off: MessageReader<GotOut>,
    mut out: Out,
) {
    let p = &mut *office;
    let Some(me) = p.me else {
        on.clear();
        off.clear();
        return;
    };
    let ours = |car: Entity| p.ferries.iter().position(|f| f.boat.is_some_and(|b| b.crewed && b.car == car));
    let mine: Vec<usize> = on.read().filter(|g| g.who == me.who && g.seat != 0).filter_map(|g| ours(g.car)).collect();
    let left: Vec<usize> = off.read().filter(|g| g.who == me.who).filter_map(|g| ours(g.car)).collect();
    for which in mine {
        if !std::mem::replace(&mut p.ferries[which].paid, true) {
            let fare = FERRIES[which].fare;
            if wallet.funds() >= fare {
                out.fare(fare, "Ferry");
            } else {
                out.say("Skipper", "Pay me next time, then.");
            }
        }
    }
    for which in left {
        p.ferries[which].paid = false;
    }
}
