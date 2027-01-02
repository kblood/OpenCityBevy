//! The buses near the player: they get a body and a driver, drive, and let the player ride, wait, skip ahead, or empty the fare box.

use super::*;
use crate::{
    ahead,
    bus::{self, FRONT_DOOR, HALF, MIDDLE_DOOR, MODEL, TO_DRIVER},
    from_frame, in_picture,
    lines::{FARE, sign, takings},
    minutes,
    roads::DWELL,
    wants::Shows,
};
use oc_contract::{AlarmKind, CrimeKind, Held, Keeper, Motion, Owner, Pedals, PlayGroup, Role, Turf, Wallet, Wanted};

/// A bus at a stop waits no longer than this for people who come running, and for those who walk to their seats and out.
const PATIENT: f32 = 24.0;
/// Whoever is this near to a shelter waits there: they read its board, and get on the bus that has halted.
const AT_SHELTER: f32 = 5.5;
/// Out of service for so long after a theft or a wreck.
const REPLACED: f64 = 120.0;
const FARE_BOX_REFILL: f64 = 240.0;
/// So near a friend who plays along, nothing is taken away, stuck or not.
const WATCHED: f32 = 90.0;

/// Drives the far buses, gives the near ones a body and takes it away again, and notices when one is not ours any more.
pub(super) fn dispatch(
    (clock, view, turf, group): (Res<Clock>, Eye, Option<Res<Turf>>, Option<Res<PlayGroup>>),
    mut office: ResMut<Office>,
    mut commands: Commands,
    mut out: Out,
    mut cars: Query<(&Body, &Vehicle, &mut Motion, &mut Pedals, &Owner), Without<Person>>,
    mut people: Query<(Has<Dead>, Option<&Seated>, &mut Act), With<Person>>,
) {
    let (now, dt) = (clock.seconds, clock.dt);
    let Some(me) = office.me else { return };
    let mut bodies = office.fleet.iter().filter(|c| c.real.is_some()).count();
    let p = &mut *office;
    for (n, coach) in p.fleet.iter_mut().enumerate() {
        if coach.empty && now >= coach.refill_at {
            coach.empty = false;
        }
        let route = &p.routes[coach.run.line];
        let Some(real) = &mut coach.real else {
            if now < coach.away || coach.off {
                continue;
            }
            let far = |s: f32| Rig::new(route, s).pose().0.distance(flat(me.at));
            let fits = |s: f32| {
                let (at, far) = (Rig::new(route, s).pose().0, far(s));
                let hidden = coach.called && far > 50.0 || !in_picture(view.eye, view.forward, at, 150.0);
                COMES.contains(&far) && hidden && vacant(&p.others, at) && PlayGroup::fills_flat(group.as_deref(), turf.as_deref(), at)
            };
            // Near the player it cannot appear before their eyes, and must not stand there as a ghost for as long as they look:
            // then it comes from farther back on its line. A bus they wait for comes in any case.
            let tries = if far(coach.run.s) < COMES.start + 40.0 { 21 } else { 1 };
            let room = bodies < BODIES + usize::from(coach.called);
            let Some(back) = (0..tries).map(|n| n as f32 * 10.0).find(|back| room && fits(coach.run.s - back)) else {
                coach.run.pass(route, dt);
                continue;
            };
            if back > 0.0 {
                (coach.run.s, coach.run.stands) = ((coach.run.s - back).rem_euclid(route.length()), 0.0);
            }
            let rig = Rig::new(route, coach.run.s);
            let (at, yaw) = rig.pose();
            bodies += 1;
            p.count += 1;
            coach.called = false;
            let line = &LINES[coach.run.line];
            let (car, driver) = (commands.spawn_empty().id(), commands.spawn_empty().id());
            let place = Vec3::new(at.x, 0.0, at.y);
            commands.entity(car).insert(Shows(line.number));
            out.make_car.write(MakeCar {
                entity: car,
                owner: TRANSIT,
                model: MODEL.into(),
                paint: line.colour,
                keeper: Keeper::Civilian,
                at: place,
                yaw,
                motion: Motion::Guided,
            });
            let somebody =
                |seed: u32| MakePerson { entity: Entity::PLACEHOLDER, owner: TRANSIT, role: Role::Civilian, seed, at: place, yaw };
            out.make_person.write(MakePerson { entity: driver, ..somebody(coach.seed) });
            // By day somebody is often aboard already.
            let seed = coach.seed.wrapping_add(p.count);
            let riders = if chance(seed, 1) < 0.6 && clock.hour > 6.0 {
                let who = commands.spawn_empty().id();
                out.make_person.write(MakePerson { entity: who, ..somebody(seed) });
                let (next, _) = route.next_stop(coach.run.s);
                vec![Rider { who, seat: 3, to: (next + 1) % route.stops.len(), since: now }]
            } else {
                vec![]
            };
            coach.real = Some(Real {
                car,
                driver,
                rig,
                y: 0.0,
                since: now,
                riders,
                stuck: 0.0,
                calm: 0.0,
                held: 0.0,
                hold: false,
                door: 0.0,
                pays: None,
                robbed: 0.0,
            });
            continue;
        };
        let age = now - real.since;
        let aboard = me.seat.is_some_and(|s| s.0 == real.car);
        real.hold = false;
        let mut lost = false;
        match cars.get_mut(real.car) {
            // Core has not made it yet, or somebody has cleared it away.
            Err(_) => lost = age > 3.0,
            Ok((body, vehicle, mut motion, mut pedals, owner)) => {
                let driver = people.get_mut(real.driver);
                let sits = vehicle.seats[0] == Some(real.driver);
                lost |= owner.0 != TRANSIT
                    || driver.as_ref().is_ok_and(|d| d.0)
                    || age > 4.0 && !sits
                    || vehicle.shape < 0.3
                    || vehicle.on_fire;
                if !sits && !lost && driver.as_ref().is_ok_and(|d| d.1.is_none()) {
                    out.get_in.write(GetIn { who: real.driver, car: real.car, seat: 0, force: false });
                }
                if real.robbed > 0.0 {
                    if sits
                        && !lost
                        && let Ok((_, _, mut act)) = driver
                        && matches!(*act, Act::Sit | Act::HandsUp)
                    {
                        act.set_if_neq(if now < real.robbed { Act::HandsUp } else { Act::Sit });
                    }
                    if now >= real.robbed {
                        real.robbed = 0.0;
                    }
                }
                for r in real.riders.iter().filter(|r| age < 4.0 && vehicle.seats[r.seat as usize].is_none()) {
                    out.get_in.write(GetIn { who: r.who, car: real.car, seat: r.seat, force: false });
                }
                if age > 5.0 {
                    let seats = vehicle.seats;
                    real.riders.retain(|r| {
                        let there = r.there(&seats, now);
                        if !there {
                            // Got off, pulled out, or never got in: from now on they go their own way.
                            p.leaving.push((r.who, now, now));
                        }
                        there
                    });
                }
                if lost && owner.0 == TRANSIT {
                    // Nobody guides it any more. It rolls out.
                    motion.set_if_neq(Motion::Free);
                    *pedals = Pedals { drive: 0.0, steer: 0.0, handbrake: true };
                }
                if *motion != Motion::Guided && !lost {
                    // A knock: it rolls out with the brakes on, and then drives on if it still can.
                    *pedals = Pedals { drive: 0.0, steer: 0.0, handbrake: true };
                    real.calm = if body.velocity.length() < 0.4 { real.calm + dt } else { 0.0 };
                    if real.calm > 1.6 {
                        let (rig, s) = Rig::resume(route, coach.run.s, flat(body.at), body.yaw);
                        lost = rig.off_line() > 5.0 || crate::wrap(rig.pose().1 - route.place(s).1).abs() > 1.0;
                        if !lost {
                            (real.rig, real.calm, real.stuck) = (rig, 0.0, 0.0);
                            coach.run.s = s;
                            *pedals = Pedals::default();
                            *motion = Motion::Guided;
                        }
                    }
                }
            }
        }
        if lost {
            if let Some(real) = coach.real.take() {
                if cars.get(real.car).is_ok_and(|c| c.4.0 == TRANSIT) {
                    out.release.write(Release { entity: real.car, to: "core" });
                    if aboard {
                        out.notice("THIS BUS GOES NO FARTHER");
                    }
                } else if me.seat.is_some_and(|s| s == (real.car, 0)) {
                    out.say("Driver", "Hey! That is a bus, not a taxi!");
                }
                // A thief gets the time to pull the driver out. Everybody else goes as soon as they can.
                let robbed = cars.get(real.car).is_ok_and(|c| c.4.0 != TRANSIT);
                p.leaving.push((real.driver, if robbed { now + 5.0 } else { now }, now + 600.0));
                p.leaving.extend(real.riders.iter().map(|r| (r.who, now, now + 600.0)));
            }
            // Another bus and another driver take its place.
            (coach.away, coach.empty, coach.seed) = (now + REPLACED, false, coach.seed ^ 0x5eed);
            p.queue.folk.iter_mut().filter(|w| w.boards.is_some_and(|b| b.0 == n)).for_each(|w| w.boards = None);
            continue;
        }
        let (at, _) = real.rig.pose();
        let far = at.distance(flat(me.at));
        let unseen = !in_picture(view.eye, view.forward, at, 400.0) || far > GOES + 130.0;
        let blocked = real.stuck > 25.0 && far > 25.0;
        let replaced = coach.off && far > 60.0;
        // A friend who plays along may be looking at it, however far this player is.
        let friend = |reach: f32| Turf::friend_within(turf.as_deref(), at, reach);
        if !aboard && unseen && age > 4.0 && (far > GOES && !friend(GOES) || (blocked || replaced) && !friend(WATCHED)) {
            for who in [real.car, real.driver].into_iter().chain(real.riders.iter().map(|r| r.who)) {
                commands.entity(who).try_despawn();
            }
            if blocked {
                coach.run.s = (coach.run.s + 40.0).rem_euclid(route.length());
            }
            coach.real = None;
            bodies -= 1;
        }
    }
}

/// Writes where the buses are.
pub(super) fn drive(
    clock: Res<Clock>,
    town: Res<Town>,
    lights: Res<Lights>,
    mut office: ResMut<Office>,
    mut cars: Query<(&mut Body, &mut Vehicle, &Motion), Without<Person>>,
    mut out: Out,
    mut near: Local<Vec<Other>>,
) {
    let dt = clock.dt.min(0.1);
    if dt <= 0.0 {
        return;
    }
    let p = &mut *office;
    let dark = !(6.8..19.0).contains(&clock.hour);
    for coach in &mut p.fleet {
        let (route, run) = (&p.routes[coach.run.line], &mut coach.run);
        let Some(real) = &mut coach.real else { continue };
        let Ok((mut body, mut vehicle, Motion::Guided)) = cars.get_mut(real.car) else { continue };
        let me = p.me.filter(|m| m.seat.is_some_and(|s| s.0 == real.car));
        near.clear();
        let from = flat(body.at);
        near.extend(p.others.iter().filter(|(who, o)| *who != real.car && o.at.distance_squared(from) < 6400.0).map(|o| o.1));
        near.extend(p.barriers.iter().filter(|o| o.at.distance_squared(from) < 6400.0));
        let mut blinker = 0;
        if run.stands > 0.0 {
            real.rig.speed = 0.0;
            if real.hold && real.held < PATIENT {
                real.held += dt;
                run.stands = run.stands.max(1.2);
            }
            run.stands -= dt;
            blinker = if run.stands < 2.5 { -1 } else { 2 };
            if run.stands <= 0.0 {
                run.leave(route);
                out.sound("bus_door", Some(body.at), 1.0, 1.0);
                if me.is_some() {
                    let (stop, _) = route.next_stop(run.s);
                    out.notice(format!("NEXT STOP: {}", LINES[run.line].stops[stop].name.to_uppercase()));
                    out.sound("bus_bell", None, 1.0, 1.0);
                }
            }
        } else if vehicle.seats[0] == Some(real.driver) {
            let (stop, slow, there) = bus::at_stop(route, run.s);
            if there {
                (run.s, run.stands, real.held, real.stuck) = (route.stops[stop], DWELL, 0.0, 0.0);
                out.sound("bus_door", Some(body.at), 1.0, 1.0);
                if me.is_some() {
                    out.notice(format!("{} · F  GET OFF", LINES[run.line].stops[stop].name.to_uppercase()));
                }
            } else {
                let lamp = |g: &crate::roads::Gate| lights.lamps.get(g.lights).map(|l| l[g.approach]);
                let (gate, waits) = bus::at_gate(route, run.s, &real.rig, &near, lamp);
                real.rig.waited = if waits { real.rig.waited + dt } else { 0.0 };
                let free = bus::before(route, run.s, real.rig.speed, &near);
                let (at, yaw) = real.rig.pose();
                let want = route.pace(run.s).min(slow).min(gate).min(free).min(bus::give_way(at, yaw, &near));
                run.s = real.rig.step(route, run.s, want, dt);
                // Within three metres of a line that holds it, `gate` is at most 3.1: then it is not stuck, it waits.
                real.stuck = if real.rig.speed < 0.2 && free < 0.5 && gate > 3.1 { real.stuck + dt } else { 0.0 };
                let (gate, far) = route.next_gate(run.s).map_or((crate::roads::Turn::Straight, f32::MAX), |(g, far)| (g.turn, far));
                blinker = match gate {
                    _ if route.on(run.s, route.stops[stop]) < 30.0 => 1,
                    crate::roads::Turn::Left if far < 35.0 => -1,
                    crate::roads::Turn::Right if far < 35.0 => 1,
                    _ => 0,
                };
            }
        }
        let (at, yaw) = real.rig.pose();
        real.y = town.solids.ground(at, real.y + 0.6, 0.0);
        let way = ahead(yaw) * real.rig.speed;
        (body.at, body.yaw, body.velocity) = (Vec3::new(at.x, real.y, at.y), yaw, Vec3::new(way.x, 0.0, way.y));
        // It hoots at what stands in its way: after eight seconds, and then now and again.
        let horn = real.stuck > 8.0 && real.stuck % 9.0 > 8.3;
        if (vehicle.horn, vehicle.lights, vehicle.blinker) != (horn, dark, blinker) {
            (vehicle.horn, vehicle.lights, vehicle.blinker) = (horn, dark, blinker);
        }
    }
}

/// Where a bus's front door, its middle door and its driver are.
pub(super) fn doors(body: &Body) -> [Vec2; 3] {
    [FRONT_DOOR, MIDDLE_DOOR, TO_DRIVER].map(|p| flat(from_frame(body.at, body.yaw, p)))
}

/// What the player can do at a stop, at a bus's door and inside.
pub(super) fn tickets(
    (clock, pressed, view, wanted, wallet, held): (Res<Clock>, Res<Pressed>, Eye, Res<Wanted>, Res<Wallet>, Res<Held>),
    mut office: ResMut<Office>,
    mut prompt: Offers,
    cars: Query<(&Body, &Vehicle, &Motion), Without<Person>>,
    mut out: Out,
) {
    let Some(me) = office.me.filter(|m| m.free) else { return };
    if office.routes.is_empty() || office.hangs.is_some() {
        return;
    }
    let (now, tap, here) = (clock.seconds, pressed.now(oc_contract::Action::Interact), flat(me.at));
    let p = &mut *office;
    for coach in &mut p.fleet {
        let (route, run) = (&p.routes[coach.run.line], &mut coach.run);
        let line = &LINES[run.line];
        let Some(real) = &mut coach.real else { continue };
        let Ok((body, vehicle, Motion::Guided)) = cars.get(real.car) else { continue };
        if let Some(until) = real.pays {
            if me.seat.is_some_and(|s| s.0 == real.car) {
                real.pays = None;
                out.fare(FARE, "Bus fare");
                run.stands = run.stands.min(3.0);
            } else if now < until {
                // On the way through the bus.
                real.hold = true;
                return;
            } else {
                real.pays = None;
            }
        }
        if me.seat.is_some_and(|s| s.0 == real.car && s.1 != 0) {
            let halted = run.halted(route);
            let (next, far) = route.next_stop(if halted.is_some() { run.s + 1.0 } else { run.s });
            let name = line.stops[next].name.to_uppercase();
            let off = if halted.is_some() { " · F  GET OFF" } else { "" };
            // With the police after them it would be a way to vanish.
            let skip = if wanted.stars == 0 { " · E  SKIP TO IT" } else { "" };
            let taken = press(&mut prompt, 21, format!("LINE {} · NEXT {name}{skip}{off}", line.number), tap);
            if taken && wanted.stars == 0 && far > 12.0 {
                // The way there is over at once. If the stop is taken, the bus comes up behind.
                let spot = [0.0, 13.0, 26.0, 39.0].into_iter().map(|back| route.stops[next] - back).find(|s| {
                    let at = Rig::new(route, *s).pose().0;
                    p.others.iter().all(|(who, o)| *who == real.car || o.person || o.at.distance(at) > HALF.z + 3.0)
                });
                let s = spot.unwrap_or(route.stops[next] - 52.0).rem_euclid(route.length());
                (run.s, real.stuck, real.held) = (s, 0.0, 0.0);
                run.stands = if s == route.stops[next] { DWELL } else { 0.0 };
                real.rig = Rig::new(route, s);
                let (at, yaw) = real.rig.pose();
                out.teleport.write(Teleport { who: real.car, at: Vec3::new(at.x, 0.0, at.y), yaw });
                out.answer(format!("{name}{}", if run.stands > 0.0 { " · F  GET OFF" } else { "" }));
                out.sound("bus_bell", None, 1.0, 1.0);
            }
            return;
        }
        if me.seat.is_none() && within(body, me.at) {
            // On their way out.
            return;
        }
        if !me.walks() || body.at.distance_squared(me.at) > 144.0 || (body.at.y - me.at.y).abs() > 1.2 || real.rig.speed > 0.5 {
            continue;
        }
        let [front, middle, driver] = doors(body).map(|d| d.distance(here));
        let ready = vehicle.seats[0] == Some(real.driver);
        if ready && !coach.empty && held.aiming && !held.weapon.is_empty() && driver < 6.5 {
            let to = from_frame(body.at, body.yaw, TO_DRIVER) + Vec3::Y * 1.2 - view.eye;
            if to.normalize_or_zero().dot(view.forward) > 0.94 {
                if press(&mut prompt, 25, "E  DEMAND THE FARE BOX", tap) {
                    real.robbed = now + 9.0;
                    coach.empty = true;
                    coach.refill_at = now + FARE_BOX_REFILL;
                    // The driver's hands are not at the wheel.
                    run.stands = run.stands.max(9.0);
                    let at = body.at;
                    out.pay.write(Pay { amount: takings(coach.seed), why: "Fare box".into() });
                    out.sound("cash", None, 0.8, 0.9);
                    out.say("Driver", "Take it. It is all coins, but take it!");
                    out.crime.write(Crime { kind: CrimeKind::Robbery, by: me.who, victim: Some(real.driver), at });
                    out.alarm.write(Alarm { at: at + Vec3::Y * 1.5, kind: AlarmKind::WeaponDrawn, by: Some(me.who), reach: 25.0 });
                }
                return;
            }
        }
        let halted = run.halted(route).map(|s| &line.stops[s]);
        let waits = halted.is_some_and(|s| s.shelter.distance(here) < AT_SHELTER);
        if front.min(middle) > 3.2 && !waits || run.stands <= 0.0 || !ready {
            continue;
        }
        // The driver sees somebody at the door or beside the shelter.
        real.hold = true;
        // From beside the shelter F does not reach the bus.
        let take = if front < 2.4 || middle < 1.4 { " · F  TAKE THE BUS" } else { "" };
        let text: String = match () {
            () if real.robbed > 0.0 => format!("THE DRIVER WILL NOT LET YOU ON{take}"),
            () if wanted.stars > 0 => format!("NO RIDE WITH THE POLICE AFTER YOU{take}"),
            () if wallet.funds() < FARE => format!("LINE {} · THE FARE IS ${FARE}", line.number),
            () => format!("E  RIDE LINE {} - ${FARE}{take}", sign(run.line, halted.map_or("", |s| s.toward))),
        };
        if press(&mut prompt, 21, text, tap)
            && real.robbed == 0.0
            && wanted.stars == 0
            && wallet.funds() >= FARE
            && vehicle.seats[1].is_none()
        {
            // They pay once they sit.
            out.get_in.write(GetIn { who: me.who, car: real.car, seat: 1, force: false });
            real.pays = Some(now + SITS);
        }
        return;
    }
    // At the shelter: what comes, and when.
    let (place, far) = Place::nearest(here);
    if far > 30.0 || !me.walks() || me.at.y > 2.0 {
        return;
    }
    if !p.told {
        p.told = true;
        out.notice("BUSES STOP HERE · THE MAP SHOWS THE LINES");
    }
    if far >= AT_SHELTER {
        return;
    }
    let (fleet, routes) = (&mut p.fleet, &p.routes);
    let mut due: Vec<(f32, Place)> = place
        .shared()
        .filter_map(|q| {
            let of_line = fleet.iter().filter(|c| c.run.line == q.line && now >= c.away && !c.off);
            of_line.map(|c| (c.run.eta(&routes[q.line], q.stop), q)).min_by(|a, b| a.0.total_cmp(&b.0))
        })
        .collect();
    due.sort_by(|a, b| a.0.total_cmp(&b.0));
    let Some(&(soon, first)) = due.first() else {
        prompt.offer(6, "NO BUS FOR NOW");
        return;
    };
    let mut board: Vec<String> = due.iter().map(|(t, q)| format!("{}  {}", sign(q.line, q.stop().toward), minutes(*t))).collect();
    // The next one may be in the street already, on its way to somewhere else first. Then another of its line comes.
    let route = &routes[first.line];
    let spare = fleet
        .iter_mut()
        .filter(|c| soon > 25.0 && c.run.line == first.line && c.real.is_none() && now >= c.away && !c.off)
        .min_by(|a, b| a.run.eta(route, first.stop).total_cmp(&b.run.eta(route, first.stop)));
    // Behind the bus that it is about, and before the others, which can go where there is no room for all.
    if spare.is_some() {
        board.insert(1, "E  WAIT".into());
    }
    if press(&mut prompt, 6, board.join(" · "), tap)
        && let Some(coach) = spare
    {
        (coach.run.s, coach.run.stands, coach.called) = ((route.stops[first.stop] - 130.0).rem_euclid(route.length()), 0.0, true);
        out.answer("YOU WAIT FOR THE BUS");
    }
}
