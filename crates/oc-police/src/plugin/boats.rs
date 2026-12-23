//! The police on the bay: a patrol boat comes for whoever is wanted out there. It hails them, stays beside them, shoots only
//! after that, and hauls out of the water whoever lets it come close.
//!
//! The boats themselves are the water's: this says where to go with [`Course`] and who sits where. What an officer in a seat
//! shoots at is decided where it is for police cars; [`Holds`] keeps the crew from it until they have warned.

use super::{Arrest, Cop, Mark, Out, POLICE, Police};
use crate::{
    Plan, SEA, ahead, flat, force, officer,
    sight::{Eye, Sighting},
    wanted::State,
    wants::{Course, Holds},
    yaw_of,
};
use bevy::prelude::*;
use oc_city::collide::{QUAY, World as Solids};
use oc_contract::{
    Alarm, AlarmKind, Body, Clock, Cue, GetIn, GetOut, GiveWeapon, Keeper, MakeCar, MakePerson, Motion, Owner, Role, Town, Vehicle, View,
};
use std::f32::consts::TAU;

const BOAT: &str = "harbour_patrol";
/// White: the blue stripe is in the picture.
const PAINT: u32 = 0xdfe5ea;
const FROM_STARS: u8 = 2;
/// Seconds from the call to the boat, and to the next one after that.
const CALL: f64 = 8.0;
const AGAIN: f64 = 40.0;
/// It begins this far away, where nobody looks.
const AFAR: [f32; 3] = [190.0, 250.0, 320.0];
/// The bay is at least this deep there, and it is seen from this far.
const DEEP: f32 = SEA - 2.5;
const IN_VIEW: f32 = 700.0;
/// The one at the helm, and two on the open deck behind. Nobody is ever added.
const SEATS: [u8; 3] = [0, 2, 3];
/// So long they may take to sit down.
const SETTLES: f64 = 5.0;
/// Seconds from the first hail to the first shot, and between two hails.
const WARNING: f64 = 4.0;
const HAIL: (f32, f64) = (85.0, 11.0);
/// How near its middle comes to a swimmer, who is not run over, to the hull of a boat or a seaplane that lies still, and to
/// whoever is under way.
const BESIDE: (f32, f32, f32) = (8.0, 7.0, 15.0);
/// From the hull to somebody they can take hold of, how slow both have to be, and how long it takes.
const REACH: f32 = 6.0;
const SLOW: f32 = 3.5;
const HAUL: f64 = 1.5;
/// From the cuffs to the seat in the wheelhouse.
const LIFT: f64 = 0.5;
const BENCH: u8 = 1;
/// Somebody farther inland is no longer theirs.
const INLAND: f32 = 70.0;

/// Boats at the same time, and in the whole hunt.
fn boats_for(stars: u8) -> (usize, u32) {
    match stars {
        0..FROM_STARS => (0, 0),
        FROM_STARS..=3 => (1, 2),
        _ => (2, 4),
    }
}

/// On officers who came in a boat, as long as it is theirs. On foot they are like all others.
#[derive(Component)]
pub struct Aboard;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Task {
    Hunt,
    Leave,
    /// Nobody left aboard, sunk or stolen.
    Adrift,
}

/// On a patrol boat of the hunt.
#[derive(Component)]
pub struct Launch {
    pub number: u32,
    crew: Vec<Entity>,
    task: Task,
    since: f64,
    pub eye: Sighting,
    pub clear: bool,
    pub look_at: f64,
    /// Since when the suspect was warned.
    warned: Option<f64>,
    next_hail: f64,
    /// Where it searches, and until when.
    search: Option<(Vec2, f64)>,
    /// Since when the suspect is in reach.
    beside: Option<f64>,
    ask_at: f64,
    noise_at: f64,
}
impl Launch {
    pub fn manned(&self, p: &Police, me: Entity) -> bool {
        self.crew.iter().any(|c| p.person(*c).is_some_and(|f| !f.dead && f.car == Some(me)))
    }
    pub fn hunts(&self) -> bool {
        self.task == Task::Hunt
    }
}

/// Down at the water: in it, on a boat, on a pontoon or on the beach.
pub(super) fn at_sea(at: Vec3) -> bool {
    at.x > QUAY && at.y < SEA / 2.0
}

/// A free place out on the bay, on the side of the harbour, where it is not seen to appear.
fn berth(p: &mut Police, solids: &Solids, (eye, forward): (Vec3, Vec3), here: Vec2) -> Option<Vec2> {
    const HARBOUR: Vec2 = Vec2::new(640.0, 415.0);
    let bed = solids.shore?.bed;
    let first = p.dice.between(0.0, TAU);
    let spots = (0..72).map(|i| here + ahead(first + i as f32 * TAU / 24.0) * AFAR[i / 24]);
    let free = |q: &Vec2| {
        (QUAY + 75.0..1200.0).contains(&q.x)
            && q.y.abs() < 940.0
            && [-15.0, 0.0, 15.0].iter().all(|d| bed(*q + Vec2::X * *d) < DEEP)
            && !force::in_picture(eye, forward, *q, IN_VIEW)
            && p.cars.iter().all(|c| c.plan.at.distance(*q) > 25.0)
    };
    spots.filter(free).min_by(|a, b| a.distance(HARBOUR).total_cmp(&b.distance(HARBOUR)))
}

fn put_out(commands: &mut Commands, out: &mut Out, p: &mut Police, at: Vec2, here: Vec2, now: f64) {
    let boat = commands.spawn_empty().id();
    let (yaw, place) = (yaw_of(here - at), Vec3::new(at.x, SEA, at.y));
    let (keeper, motion) = (Keeper::Police, Motion::Guided);
    out.make_car.write(MakeCar { entity: boat, owner: POLICE, model: BOAT.into(), paint: PAINT, keeper, at: place, yaw, motion });
    p.units += 1;
    let number = p.units;
    let crew = SEATS.map(|seat| {
        let who = commands.spawn_empty().id();
        p.count += 1;
        out.make_person.write(MakePerson { entity: who, owner: POLICE, role: Role::Officer, seed: p.dice.roll(), at: place, yaw });
        commands.entity(who).try_insert((Cop::new(p.count, boat, seat, None), Aboard, Holds));
        who
    });
    commands.entity(boat).try_insert((
        Launch {
            number,
            crew: crew.to_vec(),
            task: Task::Hunt,
            since: now,
            eye: Sighting::new(Eye::Deck),
            clear: false,
            look_at: 0.0,
            warned: None,
            next_hail: 0.0,
            search: None,
            beside: None,
            ask_at: 0.0,
            noise_at: 0.0,
        },
        Course { to: here, pace: 1.0, stop: BESIDE.2 },
    ));
}

pub fn boats(
    mut commands: Commands,
    clock: Res<Clock>,
    town: Res<Town>,
    view: Option<Res<View>>,
    mut police: ResMut<Police>,
    mut out: Out,
    mut boats: Query<(Entity, &Body, &mut Launch, &mut Vehicle, &Owner, Option<&mut Course>)>,
    mut cops: Query<(&mut Cop, Has<Holds>), With<Aboard>>,
) {
    let p = &mut *police;
    p.alongside = false;
    let Some(mark) = p.mark.clone() else { return };
    let (now, here) = (clock.seconds, flat(mark.at));
    let view = view.map_or((mark.at, Vec3::Z), |v| (v.eye, v.forward));
    let unseen = |at: Vec2| at.distance(here) > 150.0 && !force::in_picture(view.0, view.1, at, IN_VIEW);
    let stars = if p.busted.is_some() || mark.dead { 0 } else { p.level.stars() };
    let known = p.level.identified();
    let lead = if known { Some(mark.at) } else { p.level.last_known() }.filter(|l| stars > 0 && l.x > QUAY - INLAND);
    let mut out_there = 0;
    for (me, body, mut boat, mut vehicle, owner, course) in &mut boats {
        let boat = &mut *boat;
        let at = flat(body.at);
        if owner.0 != POLICE {
            commands.entity(me).try_remove::<(Launch, Course)>();
            on_their_own(&mut commands, &boat.crew);
            continue;
        }
        let age = now - boat.since;
        let alive: Vec<Entity> = boat.crew.iter().copied().filter(|c| p.alive(*c)).collect();
        let sits = |c: Entity| p.person(c).is_some_and(|f| f.car == Some(me));
        let driver = vehicle.seats[0];
        let stolen = driver.is_some_and(|d| p.person(d).is_none_or(|f| f.role != Role::Officer));
        let lost = age > SETTLES && !alive.iter().any(|c| sits(*c));
        if boat.task != Task::Adrift && (stolen || lost || vehicle.shape <= 0.05) {
            boat.task = Task::Adrift;
            vehicle.siren = false;
            commands.entity(me).try_remove::<Course>();
            // Whoever is left swims ashore and is an officer like all others there.
            on_their_own(&mut commands, &alive);
        }
        let idle = boat.task != Task::Hunt;
        if idle && unseen(at) && mark.car != Some(me) {
            commands.entity(me).try_despawn();
            boat.crew.iter().filter(|c| sits(**c)).for_each(|c| commands.entity(*c).try_despawn());
            continue;
        }
        if boat.task == Task::Adrift {
            continue;
        }
        let caught = p.busted.is_some_and(|t| now - t > LIFT) && p.arrest.is_some_and(|a| boat.crew.contains(&a.by) && sits(a.by));
        if caught && mark.car.is_none() {
            out.get_in.write(GetIn { who: mark.who, car: me, seat: BENCH, force: false });
        }
        boat.task = if lead.is_some() { Task::Hunt } else { Task::Leave };
        out_there += usize::from(boat.hunts());

        // To their seats, and somebody else to the helm when the one there fell.
        if now >= boat.ask_at {
            boat.ask_at = now + 0.4;
            let helm = driver.is_some_and(|d| p.alive(d)) || age < SETTLES;
            let mut heir = alive.iter().copied().find(|c| !helm && sits(*c));
            for who in &alive {
                let Ok((mut cop, _)) = cops.get_mut(*who) else { continue };
                if heir.take_if(|h| *h == *who).is_some() {
                    cop.seat = 0;
                    out.get_in.write(GetIn { who: *who, car: me, seat: 0, force: true });
                } else if !sits(*who) && age < SETTLES {
                    out.get_in.write(GetIn { who: *who, car: me, seat: cop.seat, force: false });
                } else if cop.weapon.is_empty() {
                    cop.weapon = "pistol";
                    out.give.write(GiveWeapon { who: *who, weapon: "pistol".into(), rounds: 240 });
                }
            }
        }

        let gap = {
            let hull = Plan { at, yaw: body.yaw, half: Vec2::new(body.half.x, body.half.z) };
            let gap = (hull.local(here).abs() - hull.half).max(Vec2::ZERO).length();
            // The suspect's own boat reaches out towards them.
            gap - mark.car.and_then(|c| p.car(c)).map_or(0.0, |c| reaches(&c.plan, at))
        };
        let sees = boat.eye.sees && boat.eye.knows && stars > 0;
        hail(p, boat, &mark, stars, sees && at.distance(here) < HAIL.0, &mut out, now);
        let slow = mark.velocity.distance(flat(body.velocity)) < SLOW;
        let reach = gap < REACH && slow && (mark.at.y - body.at.y).abs() < 2.5 && !mark.dives && sees;
        p.alongside |= gap < REACH + 1.5 && !mark.dives && stars > 0;
        // Nobody reaches over the side to somebody with a gun in their hand.
        let calm = mark.gave_up || !mark.aiming && now - p.shot_at > 4.0;
        boat.beside = if reach && calm { boat.beside.or(Some(now)) } else { None };
        if boat.beside.is_some_and(|t| now - t > HAUL) {
            haul(p, boat, &alive, me, &mark, &mut out, now);
        }
        for who in &alive {
            let holds = !sees || boat.warned.is_none_or(|t| now - t < WARNING);
            match cops.get(*who) {
                Ok((_, false)) if holds => _ = commands.entity(*who).try_insert(Holds),
                Ok((_, true)) if !holds => _ = commands.entity(*who).try_remove::<Holds>(),
                _ => {}
            }
        }

        let (siren, lights) = (boat.hunts(), crate::sight::dark(clock.hour) > 0.3);
        if (vehicle.siren, vehicle.lights) != (siren, lights) {
            (vehicle.siren, vehicle.lights) = (siren, lights);
        }
        if siren && now >= boat.noise_at {
            boat.noise_at = now + 1.0;
            out.alarm.write(Alarm { at: body.at, kind: AlarmKind::Siren, by: Some(me), reach: 160.0 });
        }
        let Some(mut course) = course else { continue };
        let next = match lead {
            // Out of sight.
            None => Course { to: at + (at - here).normalize_or(Vec2::X) * 250.0, pace: 0.6, stop: 10.0 },
            Some(lead) => follow(p, boat, &mark, at, flat(lead), known, now),
        };
        // Not into the army's fight: wait at its edge.
        let to = force::hold_back(&p.fronts, at, next.to).unwrap_or(next.to);
        course.set_if_neq(Course { to, ..next });
    }

    let (most, in_all) = boats_for(stars);
    if lead.is_none() || out_there >= most || p.boats >= in_all {
        p.boat_at = None;
        return;
    }
    if !at_sea(mark.at) {
        return;
    }
    if p.boat_at.is_none() && p.boats == 0 {
        out.radio("Suspect on the water. Patrol boat requested.");
    }
    if now < *p.boat_at.get_or_insert(now + if p.boats == 0 { CALL } else { AGAIN }) {
        return;
    }
    // Wherever the camera turns, soon there is a place.
    let Some(at) = berth(p, &town.solids, view, here) else { return };
    (p.boats, p.boat_at) = (p.boats + 1, None);
    put_out(&mut commands, &mut out, p, at, here, now);
}

/// These officers go on without a boat.
fn on_their_own(commands: &mut Commands, crew: &[Entity]) {
    for who in crew {
        commands.entity(*who).try_remove::<(Aboard, Holds)>();
    }
}

/// From the middle of a hull to its edge towards `at`.
fn reaches(hull: &Plan, at: Vec2) -> f32 {
    let way = hull.local(at).abs();
    let share = (hull.half / way.max(Vec2::splat(1e-3))).min_element().min(1.0);
    way.length() * share
}

/// Where to go after somebody who is, or was, at `lead`.
fn follow(p: &mut Police, boat: &mut Launch, mark: &Mark, at: Vec2, lead: Vec2, known: bool, now: f64) -> Course {
    let far = at.distance(lead);
    if known {
        boat.search = None;
        if mark.car.is_none() {
            return Course { to: lead, pace: if far > 50.0 { 1.0 } else { 0.3 }, stop: BESIDE.0 };
        }
        // To where they will be.
        let to = lead + mark.velocity * (far / 20.0).min(3.0);
        // Alongside when they stop.
        let long = mark.car.and_then(|c| p.car(c)).map_or(0.0, |c| c.plan.half.max_element());
        let stop = if mark.velocity.length() < 1.5 { BESIDE.1 + long } else { BESIDE.2 };
        return Course { to, pace: 1.0, stop };
    }
    if far < 40.0 {
        p.level.on_scene();
    }
    if p.hiding.spot(p.level.last_known(), now).is_some() {
        // Somebody saw them go under: first to that place.
        boat.search = None;
        return Course { to: lead, pace: if far > 50.0 { 0.8 } else { 0.3 }, stop: BESIDE.0 };
    }
    let area = p.level.area().filter(|_| p.level.state() != State::Reported);
    let Some((middle, radius)) = area else { return Course { to: lead, pace: 0.8, stop: BESIDE.2 } };
    if boat.search.is_none_or(|(spot, until)| now > until || at.distance(spot) < 20.0) {
        let spot = middle + ahead(p.dice.between(0.0, TAU)) * radius * p.dice.between(0.2, 0.9);
        boat.search = Some((Vec2::new(spot.x.max(QUAY + 30.0), spot.y), now + 14.0));
    }
    Course { to: boat.search.map_or(lead, |s| s.0), pace: 0.45, stop: 12.0 }
}

/// Over the loudspeaker. The first hail is the warning.
fn hail(p: &Police, boat: &mut Launch, mark: &Mark, stars: u8, hears: bool, out: &mut Out, now: f64) {
    if !hears || now < boat.next_hail || p.arrest.is_some() || now < p.quiet_until {
        return;
    }
    boat.next_hail = now + HAIL.1;
    boat.warned.get_or_insert(now);
    out.loud(match () {
        _ if mark.gave_up => "Stay where you are. We are coming alongside.",
        _ if mark.car.is_none() && stars < 3 => "This is the police! Stay where you are, we will take you aboard!",
        _ if mark.car.is_none() => "This is the police! Swim to the boat, or we open fire!",
        _ if stars < 3 => "This is the police! Stop your engine and wait for us!",
        _ => "This is the police! Stop your engine, or we open fire!",
    });
}

/// Out of their boat first, then over the side and into the cuffs. Breaking free works as on land.
fn haul(p: &mut Police, boat: &mut Launch, alive: &[Entity], me: Entity, mark: &Mark, out: &mut Out, now: f64) {
    if mark.car.is_some() {
        boat.beside = Some(now);
        out.get_out.write(GetOut { who: mark.who, dive: false });
        return;
    }
    // Whoever is at the helm stays there while there is somebody else.
    let hand = alive.iter().rev().copied().find(|c| p.person(*c).is_some_and(|f| f.car == Some(me)));
    let Some(by) = hand.filter(|_| p.arrest.is_none() && now >= p.no_grab_until) else { return };
    p.arrest = Some(Arrest { by, struggle: officer::Struggle::default() });
    out.shout("Got you! Hands behind your back!");
    out.voice(by, Cue::Arrest);
}
