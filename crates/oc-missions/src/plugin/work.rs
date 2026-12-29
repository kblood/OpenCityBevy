//! Paid work between missions: the taxi shift, street races, and the ambulance and fire runs with the vehicles at their depots.

use super::{
    Desk,
    cast::{Job, NewCar, NewPerson},
    colour,
    stage::{GOAL, Hero, Stage},
};
use crate::{
    drive::Driver,
    emergency::{self, Service},
    map::{Settlement, heading, settlement_at},
    phone::Order,
    race::{self, GATES, Race},
    taxi::{self, Shift},
    wants::{Douse, FareDone, Ignite},
};
use bevy::prelude::*;
use oc_city::export::City;
use oc_contract::*;
use std::sync::Arc;

pub enum Work {
    Taxi { shift: Shift, car: Entity },
    Race { race: Race, car: Option<Entity>, made: bool },
    Service { run: emergency::Run, car: Entity, name: String, puff: f32 },
}
impl Work {
    /// What was paid to enter, while it is not decided yet. A saved game knows nothing of the race, so it gives this back.
    pub fn staked(&self) -> i64 {
        match self {
            Work::Race { race, .. } if matches!(race.stage, race::Stage::Count(_) | race::Stage::Racing) => race.course.fee,
            _ => 0,
        }
    }
    pub fn name(&self) -> &str {
        match self {
            Work::Taxi { .. } => "the taxi shift",
            Work::Race { race, .. } => &race.course.name,
            Work::Service { name, .. } => name,
        }
    }
}

/// How near the player must be for a depot's vehicle to stand there.
const NEAR: f32 = 95.0;
const FAR: f32 = 150.0;
/// A knock harder than this spills the passenger's coffee.
const BUMP: f32 = 3.0;

pub fn order(desk: &mut Desk, st: &mut Stage, hero: &Hero, order: &Order) {
    match order {
        Order::TaxiShift => {
            if let Some(car) = hero.wheel() {
                // Only the fares of the town the shift begins in.
                let town = settlement_at(hero.at());
                let fares = desk.fares.iter().filter(|f| settlement_at(f.pickup) == town).cloned().collect();
                desk.work = Some(Work::Taxi { shift: Shift::new(fares), car });
                st.answer("Taxi shift", true);
            }
        }
        Order::Race(n) => {
            let Some(course) = desk.jobs.races.get(*n) else {
                return st.answer("The race is off tonight.", false);
            };
            if race_town(desk, course) != Some(settlement_at(hero.at())) {
                return st.answer("That race is held in the other town.", false);
            }
            match Race::new(course.clone(), &desk.map) {
                Some(race) => desk.work = Some(Work::Race { race, car: None, made: false }),
                None => st.answer("The race is off tonight.", false),
            }
        }
        Order::Service(service) => desk.sent = desk.jobs.depots.iter().position(|d| d.service == *service),
        Order::StopWork => {
            if desk.work.is_some() {
                st.answer("You called it a day.", false);
            }
            stop(desk, st, "");
        }
        _ => {}
    }
}

/// The one way out of side work.
pub fn stop(desk: &mut Desk, st: &mut Stage, why: &str) {
    if desk.work.take().is_some() {
        if !why.is_empty() {
            st.tell(why, false);
        }
        desk.troupe.dismiss(Job::Work, st.now());
    }
}

pub fn think(desk: &mut Desk, st: &mut Stage, hero: &Hero) {
    depots(desk, st, hero);
    if desk.work.is_some() && (hero.dead || desk.heard.setback.is_some()) {
        stop(desk, st, "The work is over for today.");
    }
    let Some(work) = desk.work.take() else { return };
    // Each puts itself back while it goes on.
    match work {
        Work::Taxi { shift, car } => taxi(desk, st, hero, shift, car),
        Work::Race { race, car, made } => race_on(desk, st, hero, race, car, made),
        Work::Service { run, car, name, puff } => service(desk, st, hero, run, car, name, puff),
    }
    if desk.work.is_none() {
        desk.troupe.dismiss(Job::Work, st.now());
    }
}

// ---- taxi ---------------------------------------------------------------------------------------------------------------

/// Who hails for the nth fare, after so many others in a row.
fn face(n: usize, streak: u32) -> u32 {
    (n as u32).wrapping_mul(7919).wrapping_add(streak)
}

fn taxi(desk: &mut Desk, st: &mut Stage, hero: &Hero, mut shift: Shift, car: Entity) {
    let rider = desk.troupe.get(Job::Work, "rider").map(|e| (e.entity, e.there));
    let sight = taxi::Sight {
        dt: st.dt(),
        car: hero.pose,
        driving: hero.wheel() == Some(car),
        wrecked: st.shape(car) <= 0.0,
        rider_well: rider.is_some_and(|(e, there)| !there || !st.is_dead(e)),
        rider_in: rider.is_some_and(|(e, _)| st.seat(e).is_some_and(|s| s.car == car)),
        bumped: desk.heard.bumps.iter().any(|(c, speed)| *c == car && *speed > BUMP),
    };
    match shift.step(sight) {
        Some(taxi::Event::Fare(n)) => {
            let fare = &shift.fares[n];
            let seed = face(n, shift.streak);
            let new = NewPerson {
                id: "rider",
                role: Role::Story,
                seed,
                at: fare.hailer,
                height: None,
                yaw: heading(fare.pickup - fare.hailer),
                weapon: None,
            };
            desk.troupe.person(Job::Work, new, st);
            st.play("notice");
        }
        Some(taxi::Event::Board) => {
            if let Some(e) = desk.troupe.get_mut(Job::Work, "rider") {
                e.seat = Some((car, 2));
            }
        }
        Some(taxi::Event::Ride) => {
            let to = shift.now().map(|f| f.to.clone()).unwrap_or_default();
            st.speak("Passenger", &format!("{to}, please. Quick and clean, and it is worth your while."));
        }
        Some(taxi::Event::Paid(price)) => {
            st.give(price.all(), "Taxi fare");
            let tip = if price.tip > 0 { format!(", ${} of it a tip", price.tip) } else { String::new() };
            st.tell(format!("Fare ${}{tip}", price.all()), false);
            desk.troupe.dismiss(Job::Work, st.now());
            st.fare.write(FareDone { seed: face(shift.fare, shift.streak - 1) });
        }
        Some(taxi::Event::Over(why)) => {
            st.tell(format!("{why} You earned ${}.", shift.earned), true);
            return;
        }
        None => {}
    }

    if let Some(e) = desk.troupe.get_mut(Job::Work, "rider")
        && e.seat.is_none()
        && let Some(at) = st.at(e.entity)
    {
        e.stand(st, heading(hero.at() - at), Act::Talk);
    }
    *st.goal = Goal { text: shift.text(), seconds_left: shift.seconds_left(), count: None };
    match (shift.stage, shift.now()) {
        (taxi::Stage::Pickup, Some(fare)) => st.mark(fare.pickup, 5.0),
        (taxi::Stage::Ride, Some(fare)) => st.mark(fare.drop, 5.0),
        _ => {}
    }
    desk.work = Some(Work::Taxi { shift, car });
}

// ---- races --------------------------------------------------------------------------------------------------------------

fn race_on(desk: &mut Desk, st: &mut Stage, hero: &Hero, mut race: Race, mut car: Option<Entity>, mut made: bool) {
    if race.stage == race::Stage::ToGrid {
        car = hero.wheel();
        if st.wanted.stars > 0 {
            st.tell("The race is off: police.", true);
            return;
        }
    }
    // The rivals are there before the player can see the line.
    if !made && hero.off(race.start) < 170.0 {
        made = true;
        for (n, rival) in race.course.rivals.iter().enumerate().take(2) {
            let (at, yaw) = (race.stand(n), heading(race.way));
            let id = format!("rival{n}");
            let new =
                NewCar { id: &id, model: &rival.model, paint: colour(&rival.paint), keeper: Keeper::Story, at, yaw, motion: Motion::Free };
            let entity = desk.troupe.car(Job::Work, new, st);
            let driver = format!("driver{n}");
            let new = NewPerson { id: &driver, role: Role::Story, seed: rival.seed, at, height: None, yaw, weapon: None };
            desk.troupe.person(Job::Work, new, st);
            desk.troupe.list.last_mut().expect("just made").seat = Some((entity, 0));
            desk.troupe.get_mut(Job::Work, &id).expect("just made").driver = Driver::new(race.line(n));
        }
    }
    let rivals = [0, 1].map(|n| {
        let car = desk.troupe.get(Job::Work, &format!("rival{n}"))?;
        st.at(car.entity)
    });
    let sight = race::Sight {
        dt: st.dt(),
        car: hero.pose,
        driving: car.is_some() && hero.wheel() == car,
        wrecked: car.is_some_and(|c| st.shape(c) <= 0.0),
        rivals,
    };
    match race.step(sight) {
        Some(race::Event::Lined) => {
            if st.wallet.cash < race.course.fee {
                st.answer(format!("The fee is ${}. Come back with money.", race.course.fee), true);
                return;
            }
            st.give(-race.course.fee, format!("{} entry", race.course.name));
        }
        Some(race::Event::Count(n)) => {
            st.tell(n.to_string(), true);
            st.play("tick");
        }
        Some(race::Event::Go) => {
            st.tell("GO", true);
            st.play("notice");
        }
        Some(race::Event::Gate(_)) => st.play("checkpoint"),
        Some(race::Event::Finished(place)) => {
            if place == 1 {
                st.give(race.course.prize, race.course.name.clone());
                st.tell(format!("You won {} - ${}", race.course.name, race.course.prize), true);
                st.play("mission_passed");
            } else {
                st.tell(format!("{} place. Only the first is paid.", ["", "First", "Second", "Third"][place.min(3)]), true);
            }
            return;
        }
        Some(race::Event::Over(why)) => {
            st.tell(why, true);
            return;
        }
        None => {}
    }

    let limit = desk.map.lane(&race.course.lane).map_or(11.2, |l| desk.map.lanes[l].limit);
    for (n, rival) in race.course.rivals.iter().enumerate().take(2) {
        if let Some(e) = desk.troupe.get_mut(Job::Work, &format!("rival{n}")).filter(|e| e.there) {
            if race.stage == race::Stage::Racing {
                e.rushes = true;
                e.follow(st, limit * rival.pace, true);
            } else {
                e.brake(st);
            }
        }
    }
    let place = race.place(hero.at(), rivals) as u32;
    let racing = race.stage == race::Stage::Racing;
    let left = racing.then_some((120.0 - race.spent).max(0.0));
    *st.goal = Goal { text: race.text(), seconds_left: left, count: racing.then_some((place, 3)) };
    if race.stage == race::Stage::ToGrid {
        st.mark(race.grid, 2.5);
    } else {
        for n in race.gate..GATES.len() {
            st.ring(race.gate_at(n), 4.6, GOAL);
        }
        st.blip("goal", race.gate_at(race.gate), BlipIcon::Goal, true);
    }
    desk.work = Some(Work::Race { race, car, made });
}

// ---- ambulance and fire runs --------------------------------------------------------------------------------------------

/// The town a race is held in: the one where its lane begins.
fn race_town(desk: &Desk, course: &race::Course) -> Option<Settlement> {
    let lane = desk.map.lane(&course.lane)?;
    Some(settlement_at(desk.map.lanes[lane].point(4.0).0))
}

/// Where a depot's vehicle stands in `town`: the kerb nearest its anchor, or in Larkhaven nearest its point.
pub(super) fn stand(desk: &Desk, city: &City, town: Settlement, n: usize) -> Option<(Vec2, f32)> {
    let depot = &desk.jobs.depots[n];
    let anchor = match town {
        Settlement::PortWren => desk.map.anchors.get(&depot.at)?.at(),
        Settlement::Larkhaven => Vec2::from(depot.larkhaven?),
    };
    let strips = city.parking.iter().filter(|p| p.length > 8.0).map(|p| {
        let (a, b) = (Vec2::from(p.from), Vec2::from(p.to));
        let way = (b - a).normalize_or(Vec2::Y);
        (a + way * (anchor - a).dot(way).clamp(4.0, (a.distance(b) - 4.0).max(4.0)), way)
    });
    let lane = |p: Vec2| desk.map.nearest_lane(p, None);
    let best = strips.min_by(|a, b| a.0.distance(anchor).total_cmp(&b.0.distance(anchor))).filter(|(p, _)| p.distance(anchor) < 60.0);
    match best {
        // It points the way the traffic beside it goes.
        Some((at, way)) => Some((at, heading(lane(at).map_or(way, |s| s.way)))),
        None => lane(anchor).map(|s| (emergency::beside(&s), heading(s.way))),
    }
}

fn id(service: Service) -> &'static str {
    match service {
        Service::Medic => "ambulance",
        Service::Fire => "fire truck",
    }
}

/// Where a patient is taken in `town`: beside the street nearest the hospital.
fn hospital_for(desk: &Desk, town: Settlement) -> Option<Vec2> {
    let at = match town {
        Settlement::PortWren => desk.map.anchors.get("hospital-1")?.at(),
        Settlement::Larkhaven => Vec2::from(desk.jobs.larkhaven_hospital?),
    };
    Some(desk.map.nearest_lane(at, None).map_or(at, |s| emergency::beside(&s)))
}

/// Keeps the ambulance and the fire truck at their places while the player is about, and starts a run from inside one.
/// The vehicles are those of the town the player is in: work begun there stays there.
fn depots(desk: &mut Desk, st: &mut Stage, hero: &Hero) {
    if desk.stands.as_ref().is_none_or(|(city, _)| !Arc::ptr_eq(city, &st.town.city)) {
        let all = (0..desk.jobs.depots.len()).map(|n| Settlement::ALL.map(|t| stand(desk, &st.town.city, t, n))).collect();
        desk.stands = Some((st.town.city.clone(), all));
    }
    let town = settlement_at(hero.at());
    for n in 0..desk.jobs.depots.len() {
        let Some((at, yaw)) = desk.stands.as_ref().and_then(|s| s.1.get(n)?[town.index()]) else { continue };
        let depot = desk.jobs.depots[n].clone();
        let id = id(depot.service);
        let off = hero.off(at);
        let car = desk.troupe.get(Job::Depot, id).map(|e| (e.entity, e.there));
        if let Some((car, there)) = car {
            let inside = hero.car == Some(car);
            let gone = there && !inside && st.at(car).is_some_and(|p| hero.off(p) > FAR);
            if gone || (there && !inside && st.shape(car) <= 0.0) {
                desk.troupe.dismiss_one(Job::Depot, id, st.now());
            }
        } else if off < NEAR && (off > 40.0 || !st.sees(at) || desk.sent == Some(n)) {
            let place = desk.troupe.make_room(&desk.map, at, yaw, st);
            let new = NewCar {
                id,
                model: &depot.model,
                paint: colour(&depot.paint),
                keeper: Keeper::Nobody,
                at: place,
                yaw,
                motion: Motion::Still,
            };
            desk.troupe.car(Job::Depot, new, st);
        }

        let busy = desk.work.is_some() || desk.story.is_some() || desk.replay.is_some();
        let sent = desk.sent == Some(n);
        if busy {
            desk.sent = None;
        } else if let Some((car, true)) = car
            && hero.wheel() == Some(car)
        {
            let ready = if st.wanted.stars > 0 {
                st.prompt.offer(28, format!("{} waits until you lose the police", depot.name));
                false
            } else {
                sent || st.offer(28, &format!("Start {}", depot.name))
            };
            if ready {
                desk.sent = None;
                let sites = emergency::sites(&desk.map, at);
                let hospital = hospital_for(desk, town).unwrap_or(at);
                let run = emergency::Run::new(depot.service, sites, hospital);
                st.tell(depot.name.clone(), true);
                desk.work = Some(Work::Service { run, car, name: depot.name.clone(), puff: 0.0 });
            }
        } else if sent {
            let to = car.and_then(|(c, _)| st.at(c)).unwrap_or(at);
            st.mark(to, 3.0);
            st.goal.text = format!("{}: get into the {id} in {}", depot.name, desk.map.district(to));
        }
    }
}

fn service(desk: &mut Desk, st: &mut Stage, hero: &Hero, mut run: emergency::Run, car: Entity, name: String, mut puff: f32) {
    let patient = desk.troupe.get(Job::Work, "patient").map(|e| (e.entity, e.there));
    let wreck = desk.troupe.get(Job::Work, "burning").map(|e| (e.entity, e.there));
    let well = match run.service {
        Service::Medic => patient.is_some_and(|(e, there)| !there || !st.is_dead(e)),
        Service::Fire => wreck.is_some_and(|(e, there)| !there || st.shape(e) > 0.0),
    };
    let sight = emergency::Sight {
        dt: st.dt(),
        at: hero.at(),
        speed: hero.pose.speed,
        driving: hero.wheel() == Some(car),
        wrecked: st.shape(car) <= 0.0,
        well,
    };
    let event = run.step(sight);
    match event {
        Some(emergency::Event::Call) => {
            let spot = desk.map.nearest_lane(run.site, None);
            let yaw = spot.map_or(0.0, |s| heading(s.way));
            // What was left of the last call goes first.
            desk.troupe.dismiss(Job::Work, st.now());
            if run.service == Service::Medic {
                // On the pavement beside the stop.
                let out = spot.map_or(Vec2::ZERO, |s| (run.site - s.at).normalize_or_zero() * 3.0);
                let new = NewPerson {
                    id: "patient",
                    role: Role::Story,
                    seed: 900 + run.level,
                    at: run.site + out,
                    height: None,
                    yaw,
                    weapon: None,
                };
                desk.troupe.person(Job::Work, new, st);
            } else {
                let model = ["mote_hatch", "linden_saloon", "vireo_coupe"][run.level as usize % 3];
                let at = desk.troupe.make_room(&desk.map, run.site, yaw, st);
                run.site = at;
                let new = NewCar { id: "burning", model, paint: 0x6b_70_78, keeper: Keeper::Story, at, yaw, motion: Motion::Still };
                desk.troupe.car(Job::Work, new, st);
            }
            st.play("notice");
        }
        Some(emergency::Event::Ignite) => {
            if let Some((car, _)) = wreck {
                // The clock runs out first, then it blows up.
                st.ignite.write(Ignite { car, seconds: emergency::FIRE_SECONDS + 1.5 });
            }
        }
        Some(emergency::Event::Loaded) => {
            if let Some(e) = desk.troupe.get_mut(Job::Work, "patient") {
                e.seat = Some((car, 2));
            }
            st.speak("Patient", "Not too fast. No, wait. Faster.");
        }
        Some(emergency::Event::Done(pay)) => {
            if let Some((car, _)) = wreck {
                st.douse.write(Douse { car, seconds: 0.0, out: true });
            }
            st.give(pay, name.clone());
            st.tell(format!("Call {} done - ${pay}", run.level), false);
            desk.troupe.dismiss(Job::Work, st.now());
        }
        Some(emergency::Event::Over(why)) => {
            st.tell(format!("{why} You earned ${}.", run.earned), true);
            return;
        }
        Some(emergency::Event::Spray) | None => {}
    }

    if let Some(e) = desk.troupe.get_mut(Job::Work, "patient")
        && e.seat.is_none()
        && let Some(at) = st.at(e.entity)
    {
        e.stand(st, heading(hero.at() - at), Act::Cower);
    }
    // Fire and water, a puff at a time.
    puff += st.dt();
    if puff > 0.12 {
        puff = 0.0;
        if let Some(emergency::Event::Spray) = event
            && let Some((wreck, _)) = wreck
        {
            hose(st, car, wreck, 0.12);
        }
        if run.service == Service::Fire && run.is_burning() {
            let at = st.ground(run.site) + Vec3::Y * 0.9;
            st.effect.write(Effect { kind: Fx::Flame, at, way: Vec3::Y, size: 1.2 });
            st.effect.write(Effect { kind: Fx::Smoke, at: at + Vec3::Y, way: Vec3::Y, size: 1.6 });
        }
    }
    *st.goal = Goal { text: run.text(), seconds_left: run.seconds_left(), count: None };
    if let Some(at) = run.goal() {
        st.mark(at, 5.0);
    }
    desk.work = Some(Work::Service { run, car, name, puff });
}

/// Water from a truck's roof onto a burning car.
pub fn hose(st: &mut Stage, truck: Entity, wreck: Entity, seconds: f32) {
    let (Some(from), Some(to)) = (st.at(truck), st.at(wreck)) else { return };
    let (from, to) = (st.ground(from) + Vec3::Y * 2.9, st.ground(to) + Vec3::Y * 0.8);
    st.effect.write(Effect { kind: Fx::Splash, at: to, way: (from - to).normalize_or(Vec3::Y), size: 1.4 });
    st.effect.write(Effect { kind: Fx::Splash, at: from.lerp(to, 0.5) + Vec3::Y * 0.8, way: to - from, size: 0.6 });
    st.douse.write(Douse { car: wreck, seconds, out: false });
}
