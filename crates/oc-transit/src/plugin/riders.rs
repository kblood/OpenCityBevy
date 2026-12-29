//! Other passengers: a few wait at the stop near the player, get on and take a seat, and get off two stops on.

use super::*;
use crate::{bus::FRONT_DOOR, from_frame, in_picture, right, roads::DWELL, yaw_of};
use oc_contract::{AlarmKind, Role, Turf, Walk};

/// Pavement.
pub(super) const KERB: f32 = 0.16;
/// The seats they take. The one beside the door is the player's.
const SEATS: [u8; 2] = [3, 2];

/// Who waits at the stop near the player, and how they get aboard.
pub(super) fn queue(
    (clock, view, turf): (Res<Clock>, Eye, Option<Res<Turf>>),
    mut office: ResMut<Office>,
    mut commands: Commands,
    mut out: Out,
    mut folk: Query<(&Body, &mut Walk, Has<Dead>), With<Person>>,
    cars: Query<(&Body, &Vehicle), Without<Person>>,
) {
    let (now, p) = (clock.seconds, &mut *office);
    let Some(me) = p.me.filter(|_| !p.routes.is_empty()) else { return };
    let here = flat(me.at);
    let q = &mut p.queue;
    q.folk.retain(|w| match folk.get(w.who) {
        Ok((.., true)) => {
            out.release.write(Release { entity: w.who, to: "core" });
            false
        }
        Ok(_) => true,
        Err(_) => now - w.since < 2.0,
    });
    let unseen = |at: Vec2, reach: f32| !in_picture(view.eye, view.forward, at, reach);
    let Some(place) = q.place else {
        let (near, far) = Place::nearest(here);
        // At work in a bus the player has a queue of their own at every stop.
        if now >= q.next
            && p.duty.shift.is_none()
            && (30.0..120.0).contains(&far)
            && unseen(near.stop().shelter, 90.0)
            && Turf::fills_flat(turf.as_deref(), near.stop().shelter)
        {
            p.count += 1;
            let seed = 0x5709 + p.count;
            let awake = (6.0..23.0).contains(&clock.hour);
            let stop = near.stop();
            q.place = Some(near);
            q.next = now + 90.0;
            for n in 0..if awake { (chance(seed, 3) * 3.0) as usize } else { 0 } {
                let (who, at) = (commands.spawn_empty().id(), stop.queue(n));
                let make = MakePerson {
                    entity: who,
                    owner: TRANSIT,
                    role: Role::Civilian,
                    seed: seed * 7 + n as u32,
                    at: Vec3::new(at.x, KERB, at.y),
                    yaw: yaw_of(stop.way),
                };
                out.make_person.write(make);
                q.folk.push(Waiter { who, boards: None, since: now });
            }
        }
        return;
    };
    let stop = place.stop();
    let far = stop.shelter.distance(here);
    if far > 140.0 && (far > 220.0 || unseen(stop.shelter, 400.0)) || q.folk.is_empty() && now >= q.next {
        for w in q.folk.drain(..) {
            commands.entity(w.who).try_despawn();
        }
        q.place = None;
        return;
    }
    // Seats for those who wait, in whichever bus stands here.
    for (n, coach) in p.fleet.iter().enumerate() {
        let Some(real) = &coach.real else { continue };
        let halted = coach.run.halted(&p.routes[coach.run.line]).map(|s| LINES[coach.run.line].stops[s].shelter);
        let Ok((_, vehicle)) = cars.get(real.car) else { continue };
        // First everybody gets off.
        let busy = p.aisles.contains(&real.car) && now >= real.door + 0.5
            || real.riders.iter().any(|r| Some(r.to) == coach.run.halted(&p.routes[coach.run.line]));
        if busy || halted != Some(stop.shelter) || real.robbed > 0.0 || vehicle.seats[0] != Some(real.driver) {
            continue;
        }
        for seat in SEATS {
            let taken = vehicle.seats[seat as usize].is_some()
                || real.riders.iter().any(|r| r.seat == seat)
                || q.folk.iter().any(|w| w.boards == Some((n, seat)));
            if !taken && let Some(w) = q.folk.iter_mut().find(|w| w.boards.is_none()) {
                w.boards = Some((n, seat));
            }
        }
    }
    let road = yaw_of(-right(yaw_of(stop.way)));
    let mut n = 0;
    q.folk.retain_mut(|w| {
        let Ok((body, mut walk, _)) = folk.get_mut(w.who) else { return true };
        let at = flat(body.at);
        let slot = stop.queue(n);
        n += 1;
        let mut go = |to: Vec2, near: f32| {
            let way = to - at;
            let there = way.length() < near;
            *walk = Walk {
                way: if there { Vec2::ZERO } else { way.normalize_or_zero() },
                speed: 1.6,
                face: there.then_some(road),
                jump: false,
            };
            there
        };
        let bus = w.boards.and_then(|(n, seat)| {
            let c = &mut p.fleet[n];
            let real = c.real.as_mut().filter(|_| c.run.stands > 0.0)?;
            Some((cars.get(real.car).ok()?, real, seat, c.run))
        });
        let Some(((body, vehicle), real, seat, run)) = bus else {
            w.boards = None;
            go(slot, 0.45);
            return true;
        };
        real.hold = true;
        if !go(flat(from_frame(body.at, body.yaw, FRONT_DOOR)), 0.95) {
            return true;
        }
        if vehicle.seats[seat as usize].is_some() {
            // Somebody else sat down there meanwhile.
            w.boards = None;
            return true;
        }
        if now < real.door {
            return true;
        }
        // From here core walks them to the seat.
        real.door = now + APART;
        *walk = Walk::default();
        out.get_in.write(GetIn { who: w.who, car: real.car, seat, force: false });
        let stops = LINES[run.line].stops.len();
        let at = run.halted(&p.routes[run.line]).unwrap_or(0);
        real.riders.push(Rider { who: w.who, seat, to: (at + 2) % stops, since: now });
        // The next ones come after a while.
        q.next = now + 80.0;
        false
    });
}

/// Who is where they wanted to go gets off, and the bus waits for everybody who is on their feet in it.
pub(super) fn aboard(clock: Res<Clock>, mut office: ResMut<Office>, cars: Query<&Vehicle>, mut out: Out) {
    let (now, p) = (clock.seconds, &mut *office);
    for coach in &mut p.fleet {
        let Some(real) = &mut coach.real else { continue };
        let run = &coach.run;
        let Ok(vehicle) = cars.get(real.car) else { continue };
        let sits = |r: &Rider| vehicle.seats[r.seat as usize] == Some(r.who);
        real.hold |= p.aisles.contains(&real.car) || real.riders.iter().any(|r| !sits(r));
        let Some(halted) = run.halted(&p.routes[run.line]).filter(|_| run.stands < DWELL - 1.2) else { continue };
        // Once out of the seat they are no riders any more.
        if let Some(r) = real.riders.iter().find(|r| r.to == halted && sits(r)) {
            real.hold = true;
            if now >= real.door {
                real.door = now + APART;
                out.get_out.write(GetOut { who: r.who, dive: false });
            }
        }
    }
}

/// At shots nobody waits for a bus, and no bus waits for anybody. Nor does the queue stand by when somebody is struck in it.
pub(super) fn hear(clock: Res<Clock>, mut office: ResMut<Office>, mut alarms: MessageReader<Alarm>, mut release: MessageWriter<Release>) {
    for a in alarms.read() {
        let (at, p) = (flat(a.at), &mut *office);
        let loud = matches!(a.kind, AlarmKind::Gunshot | AlarmKind::Blast);
        if !loud && !matches!(a.kind, AlarmKind::Fight | AlarmKind::Body) {
            continue;
        }
        let reach = if loud { 45.0 } else { 14.0 };
        if p.queue.place.is_some_and(|q| q.stop().shelter.distance(at) < reach) && !p.queue.folk.is_empty() {
            // They run like everybody else in the street.
            release.write_batch(p.queue.folk.drain(..).map(|w| Release { entity: w.who, to: "people" }));
            p.queue.next = clock.seconds + 120.0;
        }
        for coach in p.fleet.iter_mut().filter(|c| loud && c.real.as_ref().is_some_and(|r| r.rig.pose().0.distance(at) < 45.0)) {
            coach.run.stands = coach.run.stands.min(0.3);
        }
    }
}
