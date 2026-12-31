//! Work as a bus driver: the buses that stand ready, the clerk at the depot, and a shift from its first stop to its last.

use super::*;
use crate::{
    bus::{FRONT_DOOR, HALF, MODEL},
    depot::{CLERK, CLERK_NAME, CLERK_YAW, PLACES, STANDS, Stand},
    from_frame, in_picture,
    lines::FARE,
    right,
    shift::{self, Mood, Ride},
    wants::{Aim, Shows},
    yaw_of,
};
use oc_contract::{Action, AlarmKind, Crash, Keeper, Motion, Owner, Role, Walk, Wanted};

/// A bus that was taken from its stand is replaced after so long.
const REFILL: f64 = 240.0;
/// The line's own bus comes back so long after a shift.
const BACK: f64 = 60.0;
/// They appear in this range, and never before the player's eyes.
const NEAR: Range<f32> = 24.0..190.0;
/// So often everybody may get off in the middle of the road before the control room has had enough.
const WALKOUTS: u8 = 2;
/// The seats of the passengers, the last ones first.
const SEATS: [u8; 3] = [3, 2, 1];

#[derive(Default)]
pub(super) struct Duty {
    /// The bus at each stand, and since when.
    pub(super) parked: [Option<(Entity, f64)>; PLACES],
    pub(super) refill: [f64; PLACES],
    /// Buses that somebody took from a stand, and their lines: one can work in them.
    pub(super) known: Vec<(Entity, usize)>,
    pub(super) clerk: Option<(Entity, f64)>,
    /// Nobody stands there until then.
    pub(super) shut: f64,
    pub(super) asked: usize,
    /// The player wants to be shown the way to a bus.
    pub(super) guide: bool,
    pub(super) shift: Option<Shift>,
}

pub(super) struct Shift {
    pub(super) line: usize,
    /// The bus of the fleet that this one replaces.
    pub(super) coach: usize,
    pub(super) car: Entity,
    pub(super) since: f64,
    pub(super) next: usize,
    pub(super) served: usize,
    /// Stops on time and without a complaint.
    pub(super) clean: usize,
    pub(super) earned: i64,
    pub(super) due: Option<f64>,
    pub(super) open: Option<Open>,
    pub(super) riders: Vec<Rider>,
    /// Who waits at the next stop, once they are there.
    pub(super) folk: Vec<Waiter>,
    pub(super) called: bool,
    pub(super) ride: Ride,
    /// Everybody wants to get off as soon as it stands.
    pub(super) fled: bool,
    pub(super) walkouts: u8,
    /// The player has ended it on the phone.
    pub(super) quit: bool,
}
/// The doors are open.
pub(super) struct Open {
    since: f64,
    late: f32,
    /// When the next passenger may go through the door.
    next: f64,
}

/// No other car stands in this place, and nobody on foot.
fn free(others: &[(Entity, Other)], stand: &Stand) -> bool {
    let way = crate::ahead(stand.yaw);
    others.iter().all(|(_, o)| {
        let off = o.at - stand.at;
        off.perp_dot(way).abs() > HALF.x + o.half.x + 0.2 || off.dot(way).abs() > HALF.z + o.half.y + 0.4
    })
}

/// Lets somebody walk to a place and look at the road there. True once they have come so near.
fn go(walk: &mut Walk, from: Vec2, to: Vec2, near: f32, face: f32) -> bool {
    let way = to - from;
    let there = way.length() < near;
    *walk = Walk { way: if there { Vec2::ZERO } else { way.normalize_or_zero() }, speed: 1.6, face: there.then_some(face), jump: false };
    there
}

/// Puts a bus at every stand near the player, and the clerk before the hut.
pub(super) fn stands(
    (clock, view, pressed, turf): (Res<Clock>, Eye, Res<Pressed>, Option<Res<Turf>>),
    mut office: ResMut<Office>,
    mut commands: Commands,
    mut prompt: Offers,
    mut out: Out,
    cars: Query<(&Body, &Vehicle, &Owner), Without<Person>>,
    mut folk: Query<(&Body, &mut Walk, &Owner, Has<Dead>), With<Person>>,
) {
    let now = clock.seconds;
    let Office { duty, others, me, routes, .. } = &mut *office;
    let Some(me) = me.filter(|_| !routes.is_empty()) else { return };
    let here = flat(me.at);
    let unseen = |at: Vec2, reach: f32| !in_picture(view.eye, view.forward, at, reach);
    let friend = |at: Vec2| Turf::friend_within(turf.as_deref(), at, GOES + 130.0);
    let gone = |at: Vec2| at.distance(here) > GOES && (unseen(at, 400.0) || at.distance(here) > GOES + 130.0) && !friend(at);
    duty.known.retain(|k| cars.contains(k.0));
    for (n, stand) in STANDS.iter().enumerate() {
        let Some((car, since)) = duty.parked[n] else {
            if now >= duty.refill[n] && NEAR.contains(&stand.at.distance(here)) && unseen(stand.at, 150.0) && free(others, stand) {
                let car = commands.spawn(Shows(LINES[stand.line].number)).id();
                out.make_car.write(MakeCar {
                    entity: car,
                    owner: TRANSIT,
                    model: MODEL.into(),
                    paint: LINES[stand.line].colour,
                    keeper: Keeper::Nobody,
                    at: Vec3::new(stand.at.x, 0.0, stand.at.y),
                    yaw: stand.yaw,
                    motion: Motion::Still,
                });
                duty.parked[n] = Some((car, now));
            }
            continue;
        };
        let Ok((body, vehicle, owner)) = cars.get(car) else {
            if now - since > 3.0 {
                duty.parked[n] = None;
            }
            continue;
        };
        if owner.0 != TRANSIT {
            duty.known.push((car, stand.line));
            (duty.parked[n], duty.refill[n]) = (None, now + REFILL);
        } else if flat(body.at).distance(stand.at) > 3.0 || vehicle.shape < 0.5 || vehicle.on_fire {
            // Rammed out of its place, or burnt out: it is one of the city's wrecks now.
            out.release.write(Release { entity: car, to: "core" });
            (duty.parked[n], duty.refill[n]) = (None, now + REFILL);
        } else if gone(stand.at) {
            commands.entity(car).try_despawn();
            duty.parked[n] = None;
        }
    }

    let Some((who, since)) = duty.clerk else {
        if now >= duty.shut && NEAR.contains(&CLERK.distance(here)) && unseen(CLERK, 110.0) {
            let who = commands.spawn_empty().id();
            let at = Vec3::new(CLERK.x, 0.0, CLERK.y);
            out.make_person.write(MakePerson { entity: who, owner: TRANSIT, role: Role::Civilian, seed: 0xc1e4, at, yaw: CLERK_YAW });
            duty.clerk = Some((who, now));
        }
        return;
    };
    let Ok((body, mut walk, owner, dead)) = folk.get_mut(who) else {
        if now - since > 3.0 {
            duty.clerk = None;
        }
        return;
    };
    if dead || owner.0 != TRANSIT {
        if dead && owner.0 == TRANSIT {
            out.release.write(Release { entity: who, to: "core" });
        }
        (duty.clerk, duty.shut) = (None, now + 600.0);
        return;
    }
    if gone(CLERK) {
        commands.entity(who).try_despawn();
        duty.clerk = None;
        return;
    }
    let at = flat(body.at);
    let asks = me.walks() && at.distance(here) < 2.6 && (body.at.y - me.at.y).abs() < 1.2;
    go(&mut walk, at, CLERK, 0.5, if asks { yaw_of(here - at) } else { CLERK_YAW });
    if asks && press(&mut prompt, 22, "E  ASK ABOUT DRIVING A BUS", pressed.now(Action::Interact)) {
        let text = shift::CLERK_SAYS[duty.asked % shift::CLERK_SAYS.len()].into();
        out.say.write(Say { who: CLERK_NAME.into(), text, seconds: 4.5, kind: Spoken::Street });
        duty.asked += 1;
    }
}

/// Offers a shift to whoever sits at the wheel of a bus from a stand, and answers the phone.
pub(super) fn begin(
    (clock, pressed, wanted, elsewhere): (Res<Clock>, Res<Pressed>, Res<Wanted>, Res<Elsewhere>),
    mut office: ResMut<Office>,
    mut prompt: Offers,
    mut out: Out,
    mut asks: MessageReader<AskWork>,
    cars: Query<&Body, With<Vehicle>>,
) {
    let asked = asks.read().count() % 2 == 1;
    let (now, p) = (clock.seconds, &mut *office);
    let Some(me) = p.me.filter(|_| !p.routes.is_empty()) else { return };
    if let Some(shift) = &mut p.duty.shift {
        shift.quit |= asked;
        return;
    }
    if asked {
        p.duty.guide = !p.duty.guide;
        if p.duty.guide {
            out.answer("A BUS STANDS READY · FOLLOW THE MAP");
        }
    }
    let Some((car, 0)) = me.seat else { return };
    let Some(line) = p.duty.known.iter().find(|k| k.0 == car).map(|k| k.1) else { return };
    p.duty.guide = false;
    let Ok(body) = cars.get(car) else { return };
    if !me.free || body.velocity.length() > 1.5 {
        return;
    }
    let number = LINES[line].number;
    if wanted.stars > 0 {
        prompt.offer(6, "NO SHIFT WITH THE POLICE AFTER YOU");
        return;
    }
    if elsewhere.0 {
        prompt.offer(6, "NO SHIFT WHILE YOU HAVE OTHER WORK");
        return;
    }
    if !press(&mut prompt, 24, format!("E  START A SHIFT ON LINE {number}"), pressed.now(Action::Interact)) {
        return;
    }
    // One without a body goes first, and then the one that is farthest away.
    let at = flat(body.at);
    let far = |c: &Coach| {
        let there = Rig::new(&p.routes[line], c.run.s).pose().0.distance(at);
        if c.real.is_none() { there + 1e5 } else { there }
    };
    let ours = p.fleet.iter().enumerate().filter(|c| c.1.run.line == line).map(|(n, c)| (n, far(c)));
    let Some((coach, _)) = ours.max_by(|a, b| a.1.total_cmp(&b.1)) else { return };
    p.fleet[coach].off = true;
    let next = shift::first_stop(line, at, body.yaw);
    p.duty.shift = Some(Shift {
        line,
        coach,
        car,
        since: now,
        next,
        served: 0,
        clean: 0,
        earned: 0,
        due: None,
        open: None,
        riders: vec![],
        folk: vec![],
        called: false,
        ride: Ride::default(),
        fled: false,
        walkouts: 0,
        quit: false,
    });
    out.sound("bus_bell", None, 1.0, 1.0);
    out.answer(format!("LINE {number} · FIRST STOP {}", LINES[line].stops[next].name.to_uppercase()));
    out.notice("STOP BESIDE THE SHELTER · BE ON TIME, AND EASY ON THE BRAKES");
}

/// Ends a shift: whoever is aboard gets off as soon as it stands, and the line has its own bus again.
fn finish(p: &mut Office, shift: Shift, now: f64, why: &str, done: bool, out: &mut Out) {
    p.leaving.extend(shift.riders.iter().map(|r| (r.who, now, now + 600.0)));
    out.release.write_batch(shift.folk.iter().map(|w| Release { entity: w.who, to: "people" }));
    let coach = &mut p.fleet[shift.coach];
    (coach.off, coach.away) = (false, now + BACK);
    if coach.real.is_none() {
        (coach.run.s, coach.run.stands) = (p.routes[shift.line].stops[shift.next], 0.0);
    }
    let stops = if shift.served == 1 { "STOP" } else { "STOPS" };
    out.notice.write(Notice { text: format!("{why} · {} {stops} · ${}", shift.served, shift.earned), big: done, answer: !done });
}

/// The way to the nearest stand.
fn way_there(me: &Me) -> Aim {
    let (stand, far) = depot::nearest(flat(me.at));
    let s = &STANDS[stand];
    let place = if stand < depot::BAYS { " at the depot" } else { "" };
    let text = format!("Take the bus of line {}{place}, {:.0} m", LINES[s.line].number, (far / 10.0).round() * 10.0);
    Aim { text, at: Vec3::new(s.at.x, 0.0, s.at.y), left: None, count: None }
}

/// The shift itself: people, doors, the timetable, how the ride feels, and the pay.
pub(super) fn work(
    (clock, view, pressed, wanted, elsewhere): (Res<Clock>, Eye, Res<Pressed>, Res<Wanted>, Res<Elsewhere>),
    mut office: ResMut<Office>,
    mut commands: Commands,
    mut prompt: Offers,
    mut out: Out,
    mut crashes: MessageReader<Crash>,
    cars: Query<(&Body, &Vehicle), Without<Person>>,
    mut people: Query<(&Body, &mut Walk, &Person, Has<Seated>, Has<Dead>)>,
    (mut goal, mut work): (ResMut<WorkGoal>, ResMut<Work>),
) {
    let (now, p) = (clock.seconds, &mut *office);
    let hits: Vec<Crash> = crashes.read().copied().collect();
    let Some(me) = p.me else { return };
    let Some(mut shift) = p.duty.shift.take() else {
        let guide = p.duty.guide;
        goal.set_if_neq(WorkGoal(guide.then(|| way_there(&me))));
        let (right, note) = match guide {
            true => ("On the map", "Take the mark off the map again."),
            false => ("", "Drive one of the lines. The map shows where a bus stands ready."),
        };
        if work.on || work.note != note {
            *work = Work { on: false, right: right.into(), note: note.into() };
        }
        return;
    };
    let line = &LINES[shift.line];
    let broken = cars.get(shift.car).map_or(true, |c| c.1.shape < 0.3 || c.1.on_fire);
    let over = match () {
        () if me.seat != Some((shift.car, 0)) => "YOU LEFT THE BUS",
        () if broken => "THIS BUS GOES NO FARTHER",
        () if wanted.stars > 0 => "NO SHIFT WITH THE POLICE AFTER YOU",
        () if elsewhere.0 => "SHIFT OVER FOR OTHER WORK",
        () if shift.quit => "SHIFT OVER",
        () => "",
    };
    if !over.is_empty() {
        return finish(p, shift, now, over, false, &mut out);
    }
    let Ok((body, vehicle)) = cars.get(shift.car) else { return };
    let (middle, speed) = (flat(body.at), body.velocity.length());
    let stop = &line.stops[shift.next];
    // Stops still to come, this one with them.
    let left = line.stops.len() - shift.served;
    let far = shift::spot(stop).distance(middle);
    let tap = pressed.now(Action::Interact) && now - shift.since > 0.3;

    // Pulled out, or thrown out by somebody else: they go their own way.
    let seats = vehicle.seats;
    shift.riders.retain(|r| {
        let there = r.there(&seats, now);
        if !there {
            p.leaving.push((r.who, now, now));
        }
        there
    });

    // How it feels.
    for c in hits.iter().filter(|c| c.car == shift.car || c.other == Some(shift.car)) {
        shift.ride.jolt(c.speed);
    }
    let mood = shift.ride.feel(flat(body.velocity), clock.dt);
    if !shift.riders.is_empty() {
        if mood == Mood::Grumbles {
            let seed = people.get(shift.riders[0].who).map_or(0, |p| p.2.seed);
            out.say("Passenger", shift::grumble(chance(seed, now as u32)));
        } else if mood == Mood::Leaves && !shift.fled {
            shift.fled = true;
            out.say("Passenger", "Stop! Stop the bus! We are getting off!");
        }
    }
    if shift.fled && speed < 0.8 {
        shift.fled = false;
        shift.walkouts += 1;
        shift.ride.leg();
        p.leaving.extend(shift.riders.drain(..).map(|r| (r.who, now, now + 600.0)));
        out.sound("bus_door", Some(body.at), 1.0, 1.0);
        if shift.walkouts >= WALKOUTS {
            return finish(p, shift, now, "YOU ARE OFF THE LINE", false, &mut out);
        }
        out.notice("EVERYBODY GOT OFF · ONCE MORE, AND THE SHIFT IS OVER");
    }

    // People come to the next stop before the player sees it.
    let waits_there = p.queue.place.is_some_and(|q| q.stop().shelter == stop.shelter);
    let hidden = !in_picture(view.eye, view.forward, stop.shelter, 90.0);
    if !shift.called && far < 150.0 && (waits_there || hidden) {
        shift.called = true;
        if waits_there {
            shift.folk.extend(p.queue.folk.drain(..).map(|w| Waiter { boards: None, ..w }));
            (p.queue.place, p.queue.next) = (None, now + 90.0);
        }
        if shift.folk.is_empty() && hidden && left > 1 {
            p.count += 1;
            let seed = 0x5b1f7 + p.count;
            for n in 0..shift::waiting(clock.hour, chance(seed, 1)) {
                let (who, at) = (commands.spawn_empty().id(), stop.queue(n));
                out.make_person.write(MakePerson {
                    entity: who,
                    owner: TRANSIT,
                    role: Role::Civilian,
                    seed: seed * 7 + n as u32,
                    at: Vec3::new(at.x, riders::KERB, at.y),
                    yaw: yaw_of(stop.way),
                });
                shift.folk.push(Waiter { who, boards: None, since: now });
            }
        }
    }
    shift.folk.retain(|w| match people.get(w.who) {
        Ok((.., true)) => {
            out.release.write(Release { entity: w.who, to: "core" });
            false
        }
        Ok(_) => true,
        Err(_) => now - w.since < 2.0,
    });

    // The doors. `shuts` says whether the player drives off with them open.
    let mut shuts = None;
    let on_foot = p.aisles.contains(&shift.car);
    let gets_off = |r: &Rider| r.to == shift.next || left == 1;
    if let Some(open) = &mut shift.open {
        let next = shift.riders.iter().find(|r| gets_off(r));
        if speed > 1.2 {
            shuts = Some(true);
        } else if let Some(r) = next {
            if now >= open.next {
                // Core walks them out. As soon as they have left the seat they are no riders any more.
                out.get_out.write(GetOut { who: r.who, dive: false });
                open.next = now + APART;
            }
        } else if !on_foot && now - open.since > 2.0 && me.free && press(&mut prompt, 24, "E  CLOSE THE DOORS", tap) {
            shuts = Some(false);
        }
    } else if speed < 0.5 && me.free {
        if shift::at_stop(stop, middle, body.yaw) {
            if press(&mut prompt, 24, "E  OPEN THE DOORS", tap) {
                let late = shift::late(shift.due, now);
                shift.open = Some(Open { since: now, late, next: now + 0.8 });
                out.sound("bus_door", Some(body.at), 1.0, 1.0);
                let when = if late <= shift::GRACE { "ON TIME".into() } else { format!("{late:.0} S LATE") };
                out.answer(format!("{} · {when}", stop.name.to_uppercase()));
            }
        } else if far < 22.0 {
            prompt.offer(6, "CLOSER TO THE SHELTER, ALONG THE KERB");
        }
    }

    // Whoever waits gets on once the others are out, and pays.
    let boarding = shift.open.is_some() && shuts.is_none() && left > 1 && !shift.riders.iter().any(gets_off);
    // Nobody goes in while the last ones are still on their way out.
    let out_first = on_foot && shift.riders.iter().all(|r| people.get(r.who).is_ok_and(|q| q.3));
    for seat in SEATS.into_iter().filter(|_| boarding) {
        let taken = vehicle.seats[seat as usize].is_some()
            || shift.riders.iter().any(|r| r.seat == seat)
            || shift.folk.iter().any(|w| w.boards.is_some_and(|b| b.1 == seat));
        if !taken && let Some(w) = shift.folk.iter_mut().find(|w| w.boards.is_none()) {
            w.boards = Some((shift.coach, seat));
        }
    }
    let (road, door) = (yaw_of(-right(yaw_of(stop.way))), flat(from_frame(body.at, body.yaw, FRONT_DOOR)));
    let mut n = 0;
    shift.folk.retain_mut(|w| {
        let Ok((at, mut walk, person, ..)) = people.get_mut(w.who) else { return true };
        let slot = stop.queue(n);
        n += 1;
        w.boards = w.boards.filter(|_| boarding);
        let Some((_, seat)) = w.boards else {
            go(&mut walk, flat(at.at), slot, 0.45, road);
            return true;
        };
        if !go(&mut walk, flat(at.at), door, 0.95, road) {
            return true;
        }
        let Some(open) = shift.open.as_mut().filter(|o| now >= o.next && !out_first) else { return true };
        open.next = now + APART;
        *walk = Walk::default();
        out.get_in.write(GetIn { who: w.who, car: shift.car, seat, force: false });
        let on = shift::rides(left - 1, chance(person.seed, shift.served as u32));
        shift.riders.push(Rider { who: w.who, seat, to: (shift.next + on) % line.stops.len(), since: now });
        shift.earned += FARE;
        out.pay.write(Pay { amount: FARE, why: "Bus fare".into() });
        false
    });

    let after = (shift.next + 1) % line.stops.len();
    if let Some(careless) = shuts
        && let Some(open) = shift.open.take()
    {
        out.sound("bus_door", Some(body.at), 1.0, 1.0);
        let (on_time, soft) = (open.late <= shift::GRACE, shift.ride.soft() && !careless);
        if careless && !shift.riders.is_empty() {
            out.say("Passenger", "The doors! Close the doors!");
        }
        let pay = shift::pay(on_time, soft);
        shift.earned += pay;
        shift.served += 1;
        shift.clean += usize::from(on_time && soft);
        out.pay.write(Pay { amount: pay, why: format!("Line {}", line.number) });
        // Whoever did not get out in time does so at the next stop.
        shift.riders.iter_mut().filter(|r| r.to == shift.next).for_each(|r| r.to = after);
        // Whoever did not get on waits for the next bus, or walks.
        out.release.write_batch(shift.folk.drain(..).map(|w| Release { entity: w.who, to: "people" }));
        let route = &p.routes[shift.line];
        shift.due = Some(shift::next_due(shift.due, now, route.on(route.stops[shift.next], route.stops[after])));
        (shift.next, shift.called) = (after, false);
        shift.ride.leg();
        if shift.served == line.stops.len() {
            if shift.clean == shift.served {
                shift.earned += shift::BONUS;
                out.pay.write(Pay { amount: shift::BONUS, why: "A perfect shift".into() });
            }
            let how = if shift.clean == shift.served { "PERFECT SHIFT" } else { "SHIFT DONE" };
            return finish(p, shift, now, how, true, &mut out);
        }
        let mut text = format!("+${pay}");
        for (is, what) in [(on_time, " · ON TIME"), (soft, " · SOFT RIDE")] {
            if is {
                text += what;
            }
        }
        out.answer(text);
    }

    let stop = &line.stops[shift.next];
    let spot = shift::spot(stop);
    let late = shift::late(shift.due, now);
    let mut text = format!("Line {}: ", line.number);
    if shift.open.is_some() {
        text += &format!("{}, doors open", stop.name);
        let come = shift.folk.iter().filter(|w| w.boards.is_some()).count();
        if come > 0 {
            text += &format!(", {come} getting on");
        }
    } else {
        let last = if shift.served + 1 == line.stops.len() { "last stop " } else { "" };
        text += &format!("{last}{}, {:.0} m", stop.name, (spot.distance(middle) / 10.0).round() * 10.0);
        if late >= 1.0 {
            text += &format!(", {late:.0} s late");
        }
    }
    let count = Some((shift.served as u32, line.stops.len() as u32));
    let left = shift.due.map(|_| -late).filter(|l| *l > 0.0 && shift.open.is_none());
    goal.set_if_neq(WorkGoal(Some(Aim { text, at: Vec3::new(spot.x, 0.0, spot.y), left, count })));
    if !work.on {
        let note = "End the shift. What you have earned is yours.".into();
        *work = Work { on: true, right: format!("End line {}", line.number), note };
    }
    p.duty.shift = Some(shift);
}

/// At shots nobody waits for a bus, and the clerk leaves.
pub(super) fn hear(clock: Res<Clock>, mut office: ResMut<Office>, mut alarms: MessageReader<Alarm>, mut release: MessageWriter<Release>) {
    for a in alarms.read().filter(|a| matches!(a.kind, AlarmKind::Gunshot | AlarmKind::Blast)) {
        let (at, duty) = (flat(a.at), &mut office.duty);
        if let Some((who, _)) = duty.clerk.filter(|_| CLERK.distance(at) < 45.0) {
            release.write(Release { entity: who, to: "people" });
            (duty.clerk, duty.shut) = (None, clock.seconds + 300.0);
        }
        if let Some(shift) = &mut duty.shift
            && LINES[shift.line].stops[shift.next].shelter.distance(at) < 45.0
        {
            release.write_batch(shift.folk.drain(..).map(|w| Release { entity: w.who, to: "people" }));
        }
    }
}

/// The nearest stand is on the small map while the player does not work.
pub(super) fn mark(office: Res<Office>, mut blips: ResMut<Blips>) {
    const KEY: &str = "transit/work";
    let idle = office.me.filter(|_| !office.routes.is_empty() && office.duty.shift.is_none());
    let near = idle.map(|m| depot::nearest(flat(m.at))).filter(|n| n.1 < 400.0).map(|n| STANDS[n.0].at);
    match near.map(|at| Vec3::new(at.x, 0.0, at.y)) {
        Some(at) if blips.0.get(KEY).is_none_or(|b| b.at != at) => {
            blips.0.insert(KEY.into(), Blip { at, icon: BlipIcon::Work, far: false });
        }
        None if blips.0.contains_key(KEY) => _ = blips.0.remove(KEY),
        _ => {}
    }
}
