//! Police cars: who sends them, where they drive, when the crew gets out, and when they go away.

use super::{CAR, CarSeen, Cop, Duty, Out, POLICE, Police, Unit, junction, make_unit, tactics, vacant};
use crate::{
    Plan,
    course::{Deed, Stage},
    drive::{self, Order},
    flat, force, park, right,
    roads::Path,
    turn::{Around, Coming},
    wanted::State,
    wants::{Overturned, StopLine, StopLines, station},
};
use bevy::prelude::*;
use oc_city::collide::World as Solids;
use oc_contract::{
    Alarm, AlarmKind, Body, Clock, Dead, Keeper, Motion, Owner, Pedals, Pitch, PlayGroup, Role, Seated, Town, Turf, Vehicle, View,
};

const PATROLS: usize = 2;
/// How far a car may be from the lane it drives on and still be on it.
const ROAD_REACH: f32 = 9.0;
/// Speed a car loses per metre of climb, as traffic does: flat roads cost nothing.
const CLIMB: f32 = 4.9;
/// The speed after a step, given the speed before it and the one `drive::roll` gives: uphill the car gains less,
/// because the climb takes off part of its acceleration. Braking, cruising, the flat and downhill are as `roll` has them.
pub fn climbed(before: f32, rolled: f32, grade: f32, dt: f32) -> f32 {
    let gain = rolled - before;
    if gain <= 0.0 || grade <= 0.0 { rolled } else { before + (gain - CLIMB * grade * dt).max(0.0) }
}
/// The road under a car, or the ground beside it where there is no road: the same rule as traffic's `road_floor`.
fn road_floor(road: f32, ground: f32) -> f32 {
    if road == 0.0 { ground } else { road.max(ground) }
}
const PATROL_AGAIN: f64 = 20.0;
/// A patrol that lost its officers is missed this long.
const PATROL_LOST: f64 = 180.0;
/// Patrols this near are sent instead of a new car.
const LEND: f32 = 150.0;
/// Seconds between two looks for a car for somebody who is on foot to the station.
const AGAIN: f64 = 10.0;
/// Speeds: patrol, to a report, after somebody, searching.
const PACE: [f32; 4] = [9.0, 17.0, 24.0, 10.0];
/// The crew gets out this near.
const ARRIVE: f32 = 22.0;
/// And stops the car this far from the suspect.
pub const STAND_OFF: f32 = 11.0;
/// A driver who gets this far away is followed by car again.
const FOLLOW_BY_CAR: f32 = 34.0;
const REPLAN: f64 = 1.2;
/// A crew on somebody else's case stands this long in a queue that it cannot get past, before it counts as stuck once more.
const IN_LINE: f32 = 8.0;
/// Such a crew does not turn round where somebody stands this near in the other lane, ahead of it or behind, and so far to the side.
const NO_TURN: (f32, [f32; 2]) = (11.0, [1.8, 8.0]);
/// Whoever is further than this from the middle of a lane is parked, and slower than the second stands in a queue.
const IN_LANE: (f32, f32) = (1.5, 3.0);
/// Seconds it looks for a way on after that.
const ONWARD: f64 = 20.0;
/// Seconds a car on its round waits behind the player's car, and behind anybody else who drives.
const QUEUES: (f32, f32) = (8.0, 30.0);
/// And behind a car that somebody left in the lane, until nobody comes on the other side.
const LEFT: f32 = 15.0;
/// It stops so much further behind that one than behind others, with room to turn out.
const TO_PASS: f32 = 6.5;
/// Seconds it takes to get past, for those who come towards it.
const PASSES: f32 = 4.5;
/// And at a green light while the junction is full.
const HELD: f32 = 12.0;
/// And for whoever has just driven past.
const REPLAN_PASSED: f64 = 0.25;
/// Within this the car is a real one that bumps, not one on a rail.
const REAL_WITHIN: f32 = 40.0;
const SEARCH_ON_FOOT: f64 = 25.0;
const SIREN_REACH: f32 = 120.0;
/// Whoever comes after it while it backs off before them is nearer than this.
const COMES: f32 = 24.0;
/// They stop at most this far before the place they would like, and look again after this long when all is full.
pub const FURTHER_OUT: f32 = 90.0;
const PARK_AGAIN: f64 = 0.5;
/// Whoever waits outside the army's fight stays where they are until their place is this far off.
const WAIT_NEAR: f32 = 45.0;
/// Without a place there they try this much further out each time, up to the second.
const FURTHER: (f32, f32) = (20.0, 80.0);
/// A car on a call is taken back this far from the player.
const FAR: f32 = 700.0;
/// With somebody in the back it drives as far as this from the station, and then round there until nobody looks.
const HOME: f32 = 60.0;
/// An officer who died lies there for so many seconds when nobody looks: an ambulance may need over two minutes to them. Of more than so
/// many, and as far from the player as this, they go after the shorter time.
const LAIN: (f64, f64) = (30.0, 180.0);
const BODIES: usize = 6;
const NO_HELP: f32 = 110.0;

/// Whether an officer with no car walks off on his own: not a dead one, not one busy with somebody, and not one the laundry raid owns
/// (its wished officer has no car of his own, but is the raid's until the arrest is over).
pub(crate) fn walks_off(dead: bool, carless: bool, works: bool, raid: bool, stars: u8, unseen_far: bool) -> bool {
    !dead && carless && !works && !raid && (stars == 0 || unseen_far)
}

pub fn dispatch(
    mut commands: Commands,
    clock: Res<Clock>,
    town: Res<Town>,
    (view, turf, group): (Option<Res<View>>, Option<Res<Turf>>, Option<Res<PlayGroup>>),
    mut police: ResMut<Police>,
    mut out: Out,
    mut units: Query<(Entity, &Body, &mut Unit, &Vehicle, &Owner, Has<Overturned>)>,
    mut cops: Query<(Entity, &Body, &mut Cop, Has<Dead>, Option<&Seated>)>,
) {
    let p = &mut *police;
    let now = clock.seconds;
    let Some(mark) = p.mark.clone() else { return };
    let here = flat(mark.at);
    let (eye, forward) = view.map_or((mark.at, Vec3::Z), |v| (v.eye, v.forward));
    // A friend as near as the picture reaches may be looking, whatever this camera does.
    let friend = |at: Vec2, far: f32| Turf::friend_within(turf.as_deref(), at, far.max(240.0));
    let unseen = |at: Vec2, far: f32| at.distance(here) > far && !force::in_picture(eye, forward, at, 240.0) && !friend(at, far);
    let stars = p.level.stars();
    let (mut live, mut patrols) = (0u32, 0);
    let mut lend: Option<(f32, Entity)> = None;
    let hunted = p.level.last_known().map_or(here, flat);
    let mut gone: Vec<Entity> = vec![];
    for (car, body, mut unit, vehicle, owner, lies) in &mut units {
        let at = flat(body.at);
        if owner.0 != POLICE {
            // Somebody else's now, for example parked in a garage.
            commands.entity(car).remove::<Unit>();
            continue;
        }
        let working = unit.crew.iter().filter(|c| p.alive(**c)).count();
        let driver = vehicle.seats[0];
        let stolen = driver.is_some_and(|d| p.person(d).is_none_or(|f| f.role != Role::Officer));
        let gone_for_good = stolen || working == 0 || vehicle.shape <= 0.05 || vehicle.on_fire;
        if unit.duty == Duty::Lost {
            unit.tipped &= !gone_for_good;
            if unit.tipped && !lies {
                // On its wheels again, with the people who came in it.
                let hunt = stars > 0 && p.busted.is_none();
                (unit.duty, unit.out) = if hunt { (Duty::Respond, true) } else { (Duty::Leave, false) };
                (unit.tipped, unit.since, unit.left_at, unit.planned_at, unit.park) = (false, now, at.distance(hunted), 0.0, None);
                unit.go.set(Path::default());
            }
        } else if gone_for_good || lies {
            (unit.tipped, unit.search) = (!gone_for_good, None);
            if matches!(unit.duty, Duty::Patrol | Duty::Case(_) | Duty::Fetch(_) | Duty::Haul(_) | Duty::Stop) {
                p.next_patrol = now + PATROL_LOST;
            }
            (unit.duty, unit.since, unit.out) = (Duty::Lost, now, true);
        }
        // No stars: a leaving car goes back on patrol before it is looked at for removal, so that a patrol is never taken back as a leaver.
        if unit.duty == Duty::Leave && stars == 0 && p.busted.is_none() {
            unit.out = false;
            if patrols < PATROLS {
                unit.duty = Duty::Patrol;
                if unit.handed_at.is_some() {
                    info!(
                        "{now:.1} police car {} goes back on patrol at {:.0},{:.0} (no stars, {patrols} patrols)",
                        unit.number, at.x, at.y
                    );
                }
            }
        }
        // Out of the way as soon as nobody looks.
        let far = match unit.duty {
            Duty::Patrol => 260.0,
            Duty::Leave | Duty::Haul(_) => 110.0,
            Duty::Lost => 150.0,
            _ => FAR,
        };
        let stuck = unit.go.hopeless() && !unit.out && unit.duty != Duty::Lost;
        // Nobody drives it out of the junction, or it goes home anyway.
        let shuts = matches!(unit.duty, Duty::Lost | Duty::Leave) && unit.stand.seconds > junction::TOO_LONG;
        if unseen(at, if stuck || shuts { 60.0 } else { far }) && driver != Some(mark.who) {
            let why = if stuck { ", stuck" } else { "" };
            info!(
                "{now:.1} a police car {} is taken back at {at:.0}, {:.0} m from the player: {:?}{why}",
                unit.number,
                at.distance(here),
                unit.duty
            );
            // Whoever only drove away from them has not beaten them.
            if unit.duty == Duty::Respond && (stuck || working == unit.crew.len()) {
                p.force.back();
            }
            commands.entity(car).try_despawn();
            if let Duty::Haul(who) = unit.duty {
                // At the station.
                p.cases.retain(|c| c.who != who);
                commands.entity(who).try_despawn();
            }
            // Its people inside go too; those outside are looked after below.
            gone.extend(unit.crew.iter().filter(|c| p.person(**c).is_some_and(|f| f.car == Some(car))));
            continue;
        }
        if let Duty::Case(who) | Duty::Fetch(who) | Duty::Haul(who) = unit.duty {
            // Back to the round once it is over, or once they sit in another car.
            let case = p.cases.iter().find(|c| c.who == who);
            if case.is_none_or(|c| c.course.as_ref().is_some_and(|k| k.rides() && k.car != car)) {
                (unit.duty, unit.out, unit.since) = (Duty::Patrol, false, now);
            }
        }
        if unit.duty == Duty::Patrol && stars > 0 && unit.eye.knows && p.busted.is_none() {
            // They have seen the suspect themselves.
            (unit.duty, unit.since) = (Duty::Respond, now);
            p.force.sent(now);
        }
        if unit.duty == Duty::Respond && (stars == 0 || p.busted.is_some()) {
            (unit.duty, unit.since, unit.search) = (Duty::Leave, now, None);
            unit.out = p.busted.is_some();
        }
        if let Some(from) = unit.handed_at {
            if !unit.handed_20 && now - unit.handed_since >= 20.0 {
                unit.handed_20 = true;
                info!(
                    "{now:.1} police car {} has gone {:.0} m in its first 20 s, from {:.0},{:.0}",
                    unit.number,
                    at.distance(from),
                    from.x,
                    from.y
                );
            }
            if at.distance(from) >= 60.0 {
                info!(
                    "{now:.1} police car {} has come 60 m from its hand-over at {:.0},{:.0}, now at {:.0},{:.0}",
                    unit.number, from.x, from.y, at.x, at.y
                );
                unit.handed_at = None;
            }
        }
        // Logging only: a car handed over by the raid and standing still says what it is doing, for the raid's stop checks.
        if unit.handed_since > 0.0 && unit.speed >= 0.5 && !unit.moved_logged && now - unit.handed_since < 120.0 {
            unit.moved_logged = true;
            info!(
                "{now:.1} police car {} moves off, {:.1} s after its hand-over at {:.0},{:.0}",
                unit.number,
                now - unit.handed_since,
                at.x,
                at.y
            );
        }
        if now - unit.handed_since < 60.0 && unit.handed_since > 0.0 && unit.speed < 0.5 && now - unit.stood_log >= 2.0 {
            unit.stood_log = now;
            let from = match unit.handed_at {
                Some(h) => format!("{:.0} m from its hand-over", at.distance(h)),
                None => "past 60 m from its hand-over".to_string(),
            };
            info!(
                "{now:.1} police car {} stands still {from}: duty {:?}, out {}, speed {:.2} m/s, path s {:.1}, in line {}, patience {:.1} s, held at a light {:.1} s, junction {:.1} s",
                unit.number, unit.duty, unit.out, unit.speed, unit.go.s, unit.go.in_line, unit.go.patience, unit.held, unit.stand.seconds
            );
        }
        match unit.duty {
            Duty::Respond => live += 1,
            Duty::Patrol | Duty::Leave => {
                patrols += usize::from(unit.duty == Duty::Patrol);
                let d = at.distance(hunted);
                if !unit.out && d < LEND && lend.is_none_or(|l| d < l.0) {
                    lend = Some((d, car));
                }
            }
            Duty::Stop | Duty::Haul(_) => patrols += 1,
            _ => {}
        }
    }
    let mut spare = cops.iter().filter(|c| c.3).count().saturating_sub(BODIES);
    for (who, body, mut cop, dead, seated) in &mut cops {
        // Medics may have brought them round.
        cop.dead_since = dead.then(|| cop.dead_since.unwrap_or(now));
        let carless = units.get(cop.unit).map_or(true, |u| u.2.duty == Duty::Lost && !u.2.tipped);
        let at = flat(body.at);
        let long = if spare > 0 || at.distance(here) > NO_HELP { LAIN.0 } else { LAIN.1 };
        let lies = cop.dead_since.is_some_and(|t| now - t > long);
        // Whoever has somebody in hand stays until that is over, also without a car.
        let works = p.engaged(who) || p.contact(who);
        let left = walks_off(dead, carless, works, cop.raid, stars, unseen(at, FAR));
        if seated.is_none() && (lies || left) && unseen(at, 60.0) || gone.contains(&who) {
            spare = spare.saturating_sub(usize::from(dead));
            commands.entity(who).try_despawn();
        }
    }
    if p.roads.edges.is_empty() {
        return;
    }
    // Too far from the player a new car would be taken back at once.
    let near = hunted.distance(here) < FAR - 200.0;
    if p.busted.is_none() && p.force.step(now, stars, live) && near && now >= p.next_try {
        if let Some((_, car)) = lend
            && let Ok((_, _, mut unit, ..)) = units.get_mut(car)
        {
            (unit.duty, unit.since) = (Duty::Respond, now);
            p.force.sent(now);
        } else {
            let mut dice = p.dice;
            let usable = |at, yaw| force::hold_back(&p.fronts, at, at).is_none() && vacant(&p.cars, &town.solids, eye, forward, at, yaw);
            let place = force::entry(&p.roads, hunted, usable, || dice.unit());
            p.dice = dice;
            if let Some((at, yaw)) = place {
                make_unit(&mut commands, &mut out, p, at, yaw, Duty::Respond, force::crew(stars), false, None, now);
                p.force.sent(now);
            } else {
                p.next_try = now + 1.0;
            }
        }
    }
    // One patrol leaves its round for a criminal.
    let waits = p.cases.iter().filter(|c| c.course.is_none() && c.deed.crime());
    let free = waits.map(|c| (c.who, flat(c.at))).find(|(who, _)| !units.iter().any(|u| u.2.duty == Duty::Case(*who)));
    if let Some((who, at)) = free
        && stars == 0
    {
        let near = units.iter().filter(|u| u.2.duty == Duty::Patrol).map(|u| (flat(u.1.at).distance(at), u.0));
        let near = near.filter(|n| n.0 < LEND).min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, car)) = near
            && let Ok((_, body, mut unit, ..)) = units.get_mut(car)
        {
            info!("{now:.1} a patrol at {:.0} leaves its round for a criminal at {at:.0}", flat(body.at));
            (unit.duty, unit.since) = (Duty::Case(who), now);
        }
    }
    // And another car comes for somebody in handcuffs who has none to sit in.
    for i in 0..p.cases.len() {
        let (who, at) = (p.cases[i].who, flat(p.cases[i].at));
        let wanted = |c: &&super::course::Course| (c.stage == Stage::Waits || c.on_foot()) && now >= c.fetch_at;
        let Some(c) = p.cases[i].course.as_ref().filter(wanted) else { continue };
        // To those who walk to the station only one that is free after all.
        let on_foot = c.on_foot();
        if c.fetch.is_some_and(|f| units.get(f).is_ok_and(|u| u.2.duty == Duty::Fetch(who))) {
            continue;
        }
        let empty = |v: &Vehicle| v.model == CAR && v.seats[2].is_none() && v.seats[3].is_none();
        let near = units.iter().filter(|u| u.2.duty == Duty::Patrol && !u.2.out && empty(u.3)).map(|u| (flat(u.1.at).distance(at), u.0));
        let near = near.filter(|n| n.0 < LEND).min_by(|a, b| a.0.total_cmp(&b.0)).map(|n| n.1);
        let comes = if let Some(car) = near {
            units.get_mut(car).ok().map(|(_, body, mut unit, ..)| {
                (unit.duty, unit.since, unit.planned_at) = (Duty::Fetch(who), now, 0.0);
                (car, flat(body.at))
            })
        } else if on_foot {
            None
        } else {
            let mut dice = p.dice;
            let usable = |at, yaw| vacant(&p.cars, &town.solids, eye, forward, at, yaw);
            let place = force::entry(&p.roads, at, usable, || dice.unit());
            p.dice = dice;
            place.map(|(at, yaw)| (make_unit(&mut commands, &mut out, p, at, yaw, Duty::Fetch(who), 2, false, None, now), at))
        };
        if let Some(c) = &mut p.cases[i].course {
            let from = comes.map(|(car, from)| (car, format!("one at {from:.0}, {:.0} m away", from.distance(at))));
            if from.is_some() || c.fetch_at == 0.0 {
                let what = from.as_ref().map_or("none is free", |f| f.1.as_str());
                info!("{now:.1} a car is sent for somebody in handcuffs at {at:.0}: {what}");
            }
            (c.fetch, c.fetch_at) = (comes.map(|f| f.0), now + if on_foot { AGAIN } else { 3.0 });
        }
    }
    if patrols < PATROLS && stars == 0 && now >= p.next_patrol {
        p.next_patrol = now + PATROL_AGAIN;
        let mut dice = p.dice;
        // Only a patrol asks the turf: whoever is hunted gets their own police, wherever friends are.
        let ours = |at: Vec2| PlayGroup::fills_flat(group.as_deref(), turf.as_deref(), at);
        let usable = |at, yaw| ours(at) && vacant(&p.cars, &town.solids, eye, forward, at, yaw);
        let place = force::entry(&p.roads, here, usable, || dice.unit());
        p.dice = dice;
        if let Some((at, yaw)) = place {
            make_unit(&mut commands, &mut out, p, at, yaw, Duty::Patrol, 2, false, None, now);
        }
    }
}

/// Seconds in which a car on a call has to get this much nearer, or its crew goes on by foot.
const HELD_FAST: (f64, f32) = (20.0, 12.0);

/// How near a crew has come by car, and when it last got on. In a full street a car may push to and fro for minutes.
#[derive(Clone, Copy, Debug, Default)]
pub struct Onset {
    nearest: f32,
    at: f64,
    /// The place it goes to.
    to: Vec2,
}
impl Onset {
    /// Whether it does not get on. `far` is how far it still has to go to `to`.
    pub fn held(&mut self, far: f32, to: Vec2, now: f64) -> bool {
        if self.at == 0.0 || to.distance(self.to) > 25.0 || far < self.nearest - HELD_FAST.1 {
            *self = Onset { nearest: far, at: now, to };
        }
        now - self.at > HELD_FAST.0
    }
}

/// Where a unit wants to be, and what it is after there.
struct Errand {
    at: Vec2,
    /// The suspect is known to be there.
    known: bool,
    drives: bool,
    speed: f32,
    /// Get out and look around on foot there.
    walk: bool,
    pace: f32,
}
impl Errand {
    /// Not into the army's fight: wait at its edge, in the car.
    fn outside(self, fronts: &[(Vec2, f32)], at: Vec2, more: f32) -> Errand {
        match force::hold_further(fronts, at, self.at, more) {
            Some(edge) => Errand { at: edge, known: false, drives: false, speed: 0.0, walk: false, pace: PACE[1] },
            None => self,
        }
    }
}

fn errand(p: &mut Police, unit: &mut Unit, at: Vec2, now: f64) -> Option<Errand> {
    match unit.duty {
        Duty::Respond => {
            let mark = p.mark.as_ref()?;
            if p.level.identified() {
                unit.search = None;
                let speed = mark.velocity.length();
                let far = at.distance(flat(mark.at));
                // The crew up there tells every other car where to cut them off.
                let cuts = p.from_above && unit.number.is_multiple_of(2) && far > 60.0 && speed > 5.0;
                // Others wait ahead, where the suspect will come by.
                if let Some(post) = p.tactics.pack.post(unit, at, flat(mark.at), false).filter(|_| !cuts) {
                    return Some(Errand { at: post, known: false, drives: false, speed: 0.0, walk: false, pace: PACE[2] });
                }
                let there = flat(mark.at) + if cuts { mark.velocity * (far / 18.0).clamp(2.0, 8.0) } else { Vec2::ZERO };
                return Some(Errand { at: there, known: true, drives: mark.car.is_some(), speed, walk: true, pace: PACE[2] });
            }
            let lead = flat(p.level.last_known()?);
            let report = p.level.state() == State::Reported;
            // The crew may come on foot from further out.
            if at.distance(lead) < 25.0 || unit.out && (now - unit.since) as f32 * 4.0 > at.distance(lead) {
                p.level.on_scene();
            }
            if let Some(post) = p.tactics.pack.post(unit, at, lead, true).filter(|_| !report) {
                return Some(Errand { at: post, known: false, drives: false, speed: 0.0, walk: false, pace: PACE[2] });
            }
            // Whoever drove off is followed on that road, not looked for on foot where they were.
            if let Some(there) = p.tactics.pack.trail() {
                unit.search = Some((there, now));
                return Some(Errand { at: there, known: false, drives: true, speed: PACE[3], walk: false, pace: PACE[2] });
            }
            if report || unit.search.is_none() {
                return Some(Errand { at: lead, known: false, drives: false, speed: 0.0, walk: true, pace: PACE[1] });
            }
            // After a look round there each unit searches its own part of the area.
            let (middle, radius) = p.level.area()?;
            // With enough of them one drives round in the ring outside, in case the suspect got that far.
            let rounds = force::units(p.level.stars()) >= 4 && unit.number % 4 == 2;
            // Every other unit walks at its place, the rest keep driving.
            let walk = unit.number % 2 == 1;
            let wide = p.level.wide().unwrap_or(radius);
            // Once the area has moved, the old places are of no use.
            let gone = |spot: Vec2| spot.distance(middle) > wide;
            let done = unit.search.is_none_or(|(spot, until)| now > until || gone(spot) || (!walk && at.distance(spot) < 14.0));
            if done && !unit.out {
                let angle = unit.number as f32 * 2.4 + p.dice.between(-0.6, 0.6);
                let out = if rounds { p.dice.between(radius * 1.05, wide * 0.95) } else { radius * p.dice.between(0.25, 0.95) };
                // Round and round out there, not to and fro at one end of it.
                let angle = if rounds { crate::yaw_of(at - middle) + 0.9 } else { angle };
                let spot = middle + crate::ahead(angle) * out;
                unit.search = Some((spot, now + 40.0));
            }
            let (spot, _) = unit.search?;
            Some(Errand { at: spot, known: false, drives: false, speed: 0.0, walk, pace: PACE[3] })
        }
        Duty::Case(who) => {
            let case = p.cases.iter().find(|c| c.who == who)?;
            let there = p.person(who)?;
            // Whom they only speak to they have before them.
            let seen = now - case.seen_at < 1.0 || !case.deed.crime() || case.course.is_some();
            let place = if seen { there.at } else { case.at };
            Some(Errand {
                at: flat(place),
                known: seen,
                drives: there.car.is_some(),
                speed: there.velocity.length(),
                walk: true,
                pace: if case.deed == Deed::Small { PACE[0] } else { PACE[1] },
            })
        }
        Duty::Fetch(who) => {
            let at = flat(p.person(who)?.at);
            Some(Errand { at, known: false, drives: false, speed: 0.0, walk: false, pace: PACE[1] })
        }
        Duty::Haul(_) => {
            let at = Some(flat(station(Vec3::new(at.x, 0.0, at.y)).0)).filter(|s| s.distance(at) > HOME)?;
            Some(Errand { at, known: false, drives: false, speed: 0.0, walk: false, pace: PACE[0] + 2.0 })
        }
        Duty::Stop => {
            let mark = p.mark.as_ref()?;
            let halted = p.stops.halted();
            let speed = if halted.is_some() { 0.0 } else { mark.velocity.length() };
            let place = halted.unwrap_or(flat(mark.at));
            Some(Errand { at: place, known: true, drives: mark.car.is_some(), speed, walk: halted.is_some(), pace: PACE[2] })
        }
        _ => None,
    }
}

/// Whether the next car in the way of one on its round was left there, by an ambulance crew for example.
fn left_there(p: &Police, me: Entity, body: &Body, unit: &Unit) -> bool {
    let (at, nose) = (flat(body.at), crate::ahead(body.yaw));
    let far = |c: &CarSeen| (c.plan.at - at).dot(nose);
    let on = |d: f32| unit.go.path.sample((unit.go.s + d).min(unit.go.path.length())).0;
    let there = p.cars.iter().filter(|c| c.who != me && (2.0..30.0).contains(&far(c)) && c.plan.holds(on(far(c)), 1.1));
    there.min_by(|a, b| far(a).total_cmp(&far(b))).is_some_and(|c| c.empty && c.velocity.length() < 0.3)
}

/// How far ahead a car stands or creeps at the kerb to let us by, when the road beside it is free. `lines` are given for a car on
/// its round: that one goes past whatever was left there, but not into a junction, past people in the road, or before somebody who
/// comes from behind.
fn pulled_over(
    p: &Police,
    solids: &Solids,
    me: Entity,
    body: &Body,
    unit: &Unit,
    mark: Option<Entity>,
    lines: Option<&[StopLine]>,
) -> Option<f32> {
    let at = flat(body.at);
    let nose = crate::ahead(body.yaw);
    let place = |d: f32, side: f32| {
        let (on, yaw) = unit.go.path.sample((unit.go.s + d).min(unit.go.path.length()));
        on + right(yaw) * side
    };
    let far = |c: &CarSeen| (c.plan.at - at).dot(nose);
    let round = lines.is_some();
    let (from, seconds, back) = if round { (20.0, PASSES, -4) } else { (40.0, 3.0, 1) };
    let lets = |c: &CarSeen| if round { c.empty } else { c.keeper == Keeper::Civilian };
    let there = p.cars.iter().filter(|c| c.who != me && Some(c.who) != mark && lets(c));
    let slow = there.filter(|c| c.velocity.length() < 3.0 && (8.0..from).contains(&far(c)));
    let first = slow.filter(|c| c.plan.holds(place(far(c), 0.0), 1.1)).min_by(|a, b| far(a).total_cmp(&far(b)))?;
    let mut last = far(first);
    if round {
        // With another one right behind it there is no room to come back in between. Those who queue there drive on soon.
        let next = |last: f32, c: &CarSeen| {
            c.velocity.length() < 0.3 && (last + 0.5..last + 14.0).contains(&far(c)) && c.plan.holds(place(far(c), 0.0), 1.1)
        };
        while let Some(c) = p.cars.iter().find(|c| c.who != me && next(last, c)) {
            if !c.empty || last > 40.0 {
                return None;
            }
            last = far(c);
        }
    }
    let beside = last + 14.0;
    if let Some(lines) = lines {
        let ahead = |l: &StopLine| (l.at - at).dot(nose);
        let line = lines.iter().any(|l| (0.0..beside).contains(&ahead(l)) && place(ahead(l), 0.0).distance(l.at) < 2.2);
        let mut way = (1..).map(|n| n as f32 * 1.5).take_while(|d| *d < beside);
        let walks = |q: Vec2| p.folk.iter().any(|f| f.car.is_none() && !f.dead && flat(f.at).distance(q) < 1.5);
        if line || way.any(|d| walks(place(d, -2.7))) {
            return None;
        }
    }
    // Those who come towards us need twice as much room.
    let free = p.cars.iter().filter(|c| c.who != me && c.who != first.who).all(|c| {
        let reach = beside + (-c.velocity.dot(nose)).max(0.0) * seconds;
        (back..).map(|n| n as f32 * 3.0).take_while(|d| *d < reach).all(|d| !c.plan.holds(place(d, -2.7), 1.1))
    });
    let (low, high) = (body.at.y + 0.4, body.at.y + 1.4);
    let open = |d: &f32| solids.slide(place(*d, -2.7), 0.9, low, high).1.is_none();
    (free && (1..).map(|n| n as f32 * 1.8).take_while(|d| *d < beside).all(|d| open(&d))).then_some(last)
}

/// Whether somebody comes towards this car in the other lane, too near to go round something there.
fn towards(p: &Police, me: Entity, unit: &Unit) -> bool {
    let go = &unit.go;
    p.cars.iter().filter(|c| c.who != me && !c.empty && c.keeper != Keeper::Nobody).any(|c| {
        let reach = drive::PASS_LENGTH + c.velocity.length() * PASSES;
        (0..).map(|n| n as f32 * 3.0).take_while(|d| *d < reach.min(go.left())).any(|d| {
            let (on, yaw) = go.path.sample(go.s + d);
            crate::ahead(c.plan.yaw).dot(crate::ahead(yaw)) < -0.5 && c.plan.holds(on - right(yaw) * drive::PASS, 1.1)
        })
    })
}

/// Whether somebody stands nose to nose with this car, or comes after it while it backs off. Not the suspect: them it does not let by.
pub fn nose_to_nose(p: &Police, me: Entity, at: Vec2, nose: Vec2, suspects_car: Option<Entity>) -> bool {
    p.cars.iter().any(|c| {
        let to = c.plan.at - at;
        let before = (1.0..COMES).contains(&to.dot(nose)) && to.perp_dot(nose).abs() < 2.5;
        c.who != me && Some(c.who) != suspects_car && !c.empty && before && crate::ahead(c.plan.yaw).dot(nose) < -0.5
    })
}

/// How far the way ahead is free, along the path the car is about to take, and which car stands or drives there.
fn room<'a>(p: &'a Police, solids: &Solids, me: Entity, body: &Body, unit: &Unit, ram: Option<Entity>) -> (f32, Option<&'a CarSeen>) {
    let (at, half) = (flat(body.at), body.half.z);
    let nose = crate::ahead(body.yaw);
    let reach = (8.0 + unit.speed.abs() * 2.2).min(45.0);
    let around = reach + 8.0;
    let cars: Vec<_> = p.cars.iter().filter(|c| c.who != me && Some(c.who) != ram && c.plan.at.distance(at) < around).collect();
    let folk: Vec<_> = p.folk.iter().filter(|f| f.car.is_none() && !f.dead && flat(f.at).distance(at) < around).collect();
    let mut d = half + 0.6;
    while d < reach + half {
        let (on, yaw) = unit.go.path.sample((unit.go.s + d).min(unit.go.path.length()));
        let q = (at + nose * d).lerp(on + right(yaw) * (unit.go.side + unit.go.pull(unit.go.s + d)), (d / drive::OUT).min(1.0));
        // Whoever drives on ahead of us leaves room.
        if let Some(c) = cars.iter().find(|c| c.plan.holds(q, 1.1)) {
            return (d - half + c.velocity.dot(nose).max(0.0) * 0.9, Some(c));
        }
        if folk.iter().any(|f| flat(f.at).distance(q) < 1.5) || solids.slide(q, 0.9, body.at.y + 0.4, body.at.y + 1.4).1.is_some() {
            return (d - half, None);
        }
        d += 1.8;
    }
    (reach, None)
}

/// How far a car on its round may go before a line at the lights: where it is red, and where there is no room in the junction.
fn line(p: &Police, lines: &[StopLine], me: Entity, body: &Body, unit: &mut Unit, dt: f32) -> Option<f32> {
    let (at, nose, half) = (flat(body.at), crate::ahead(body.yaw), body.half.z);
    let on = |d: f32| unit.go.path.sample((unit.go.s + d).min(unit.go.path.length())).0;
    let far = |l: &StopLine| l.at.distance(at) - half;
    let next = lines.iter().filter(|l| l.at.distance_squared(at) < 40.0 * 40.0 && (l.at - at).dot(nose) > half - 0.5);
    let next = next.filter(|l| on(far(l) + half).distance(l.at) < 2.2).min_by(|a, b| far(a).total_cmp(&far(b)));
    let Some(l) = next else {
        unit.held = 0.0;
        return None;
    };
    // A little before it. One that can no longer stop goes on.
    let far = far(l);
    let stops = unit.speed * unit.speed < 2.0 * 6.0 * far.max(0.1);
    if !l.green {
        unit.held = 0.0;
        return stops.then_some(far + 2.0);
    }
    let shut = far < 12.0 && {
        let stand: Vec<_> = p.cars.iter().filter(|c| c.who != me && c.velocity.length() < 1.0 && c.plan.at.distance(l.at) < 34.0).collect();
        (2..=9).map(|n| on(half + far + 3.0 * n as f32)).any(|q| stand.iter().any(|c| c.plan.holds(q, 0.8)))
    };
    unit.held = if shut && unit.speed < 0.5 { unit.held + dt } else { unit.held };
    (shut && stops && unit.held < HELD).then_some(far + 2.0)
}

/// How long a car on its round waits behind what stands before it: a car with a driver that goes the same way is a queue, and in a
/// junction also the one in its way, `stops`, that turns or crosses. To go round that one would lead into those who come from the
/// other side.
fn before(p: &Police, me: Entity, body: &Body, stops: Option<&CarSeen>) -> f32 {
    let (at, nose) = (flat(body.at), crate::ahead(body.yaw));
    let ahead = |c: &&CarSeen| {
        let to = c.plan.at - at;
        c.who != me && (2.0..14.0).contains(&to.dot(nose)) && to.perp_dot(nose).abs() < 1.8
    };
    let first = p.cars.iter().filter(ahead).min_by(|a, b| a.plan.at.distance_squared(at).total_cmp(&b.plan.at.distance_squared(at)));
    match stops.or(first) {
        Some(c) if c.empty => LEFT,
        Some(c) if c.keeper == Keeper::Nobody || crate::ahead(c.plan.yaw).dot(nose) < if stops.is_some() { -0.5 } else { 0.5 } => 0.0,
        Some(c) if c.keeper == Keeper::Player => QUEUES.0,
        Some(_) => QUEUES.1,
        None => 0.0,
    }
}

/// For the log: what a crew does not get past.
pub fn stands_there(p: &Police, me: Entity, at: Vec2, nose: Vec2) -> String {
    let far = |c: &CarSeen| (c.plan.at - at).dot(nose);
    let ahead = p.cars.iter().filter(|c| c.who != me && (1.0..14.0).contains(&far(c)) && (c.plan.at - at).perp_dot(nose).abs() < 4.0);
    let first = ahead.min_by(|a, b| far(a).total_cmp(&far(b)));
    first.map_or("no car, a wall or somebody on foot".into(), |c| {
        let beside = (c.plan.at - at).dot(crate::right(crate::yaw_of(nose)));
        let turned = crate::ahead(c.plan.yaw).dot(nose);
        format!("{:?} {:.0} m ahead, {beside:.1} m to the right, heading {turned:.1}, {:.0} m/s", c.keeper, far(c), c.velocity.length())
    })
}

/// Whether the other lane is full where that car would turn round, so that it would only stand across the street.
fn no_room_to_turn(p: &Police, me: Entity, car: &Plan) -> bool {
    p.cars.iter().any(|c| {
        let to = car.local(c.plan.at).abs();
        let there = to.y < NO_TURN.0 && (NO_TURN.1[0]..NO_TURN.1[1]).contains(&to.x);
        c.who != me && there && c.velocity.length() < IN_LANE.1 && !p.roads.near(c.plan.at, IN_LANE.0).is_empty()
    })
}

/// Turns the car round in the road if its path goes back the way it came from. After the player they try it anywhere; others drive on to
/// the next junction when there is no room.
fn turn_round(p: &Police, solids: &Solids, me: Entity, body: &Body, unit: &mut Unit, now: f64, dt: f32) -> Option<Order> {
    if !unit.go.has_to_turn(body.yaw) {
        return None;
    }
    let car = Plan { at: flat(body.at), yaw: body.yaw, half: Vec2::new(body.half.x, body.half.z) };
    // Out of a junction any way will do, also a turn that leads nowhere at first.
    let leaves = unit.stand.leaves.is_some();
    let clears = leaves && unit.stand.inside(&p.roads, &car);
    let calm = matches!(unit.duty, Duty::Case(_) | Duty::Fetch(_) | Duty::Haul(_)) && !clears && now >= unit.onward;
    let drives_on = |unit: &mut Unit, why: &str| {
        info!("{now:.1} a police car does not turn round at {:.0}, {why}: {:?}", car.at, unit.duty);
        unit.go.set(Path::default());
        (unit.onward, unit.planned_at, unit.park) = (now + ONWARD, 0.0, None);
        unit.stand.choose_again();
        Some(Order::default())
    };
    if calm && !unit.go.turning() && no_room_to_turn(p, me, &car) {
        if matches!(unit.duty, Duty::Case(_)) && !leaves && unit.goal.distance(car.at) < ARRIVE && unit.speed > 0.5 {
            // So near they stop and walk.
            unit.park = None;
            return Some(Order::default());
        }
        return drives_on(unit, "the other lane is full");
    }
    let near = |q: Vec2| q.distance(car.at) < 24.0;
    let others = p.cars.iter().filter(|c| c.who != me && near(c.plan.at));
    // Whoever drives is soon a bit further on.
    let soon = |c: &CarSeen| Plan { at: c.plan.at + c.velocity * 0.7, ..c.plan };
    let around = Around {
        cars: others.flat_map(|c| [Some(c.plan), (c.velocity.length() > 1.0).then(|| soon(c))]).flatten().collect(),
        folk: p.folk.iter().filter(|f| f.car.is_none()).map(|f| flat(f.at)).filter(|q| near(*q)).collect(),
        lanes: p.roads.near(car.at, 14.0),
        wall: |c: &Plan| {
            solids.rect_contact(c.at, crate::ahead(c.yaw), c.half, body.at.y + 0.35, body.at.y + 1.4).is_some()
                || solids.keep_wheels(c.at, c.half.y).distance(c.at) > 0.01
        },
        coming: p.mark.as_ref().and_then(|m| p.car(m.car?)).and_then(|c| Coming::new(&c.plan, c.velocity)),
    };
    let order = unit.go.turn_round(&car, unit.speed, &around, dt);
    if calm && order.is_none() && unit.go.gave_up() {
        return drives_on(unit, "it did not work");
    }
    order
}

/// Finds a place for the car to stop on its path, at best `short` metres before the end.
fn stop_at(
    p: &Police,
    solids: &Solids,
    me: Entity,
    body: &Body,
    unit: &Unit,
    short: f32,
    waits: bool,
    places: &[(Entity, Plan)],
) -> Option<park::Place> {
    let path = &unit.go.path;
    // Not what it can no longer brake for.
    let first = unit.go.s + unit.speed * unit.speed / 9.0 + 2.0;
    let best = path.length() - short;
    let last = if waits { best.max(first).min(path.length()) } else { best };
    place_on(p, solids, me, body, path, (first.max(last - FURTHER_OUT), last), places, |_| true)
}

/// The same between two points on a path, for a place that is `fine` too.
pub fn place_on(
    p: &Police,
    solids: &Solids,
    me: Entity,
    body: &Body,
    path: &Path,
    between: (f32, f32),
    places: &[(Entity, Plan)],
    fine: impl Fn(&Plan) -> bool,
) -> Option<park::Place> {
    let (end, half) = (path.end()?, Vec2::new(body.half.x, body.half.z));
    // Whoever still drives counts where they are going to stop.
    let on_its_way = |c: &CarSeen| places.iter().any(|q| q.0 == c.who && q.1.at.distance(c.plan.at) > 4.0);
    let standing = p.cars.iter().filter(|c| c.who != me && c.velocity.length() < 0.5 && !on_its_way(c));
    let standing = standing.map(|c| park::Stands { car: c.plan, stays: c.keeper != Keeper::Civilian });
    let promised = places.iter().filter(|q| q.0 != me).map(|q| park::Stands { car: q.1, stays: true });
    let near = |c: &park::Stands| c.car.at.distance(end) < FURTHER_OUT + 40.0;
    let standing: Vec<park::Stands> = standing.chain(promised).filter(near).collect();
    let usable = |car: &Plan| {
        !p.held.holds(car.at)
            && p.fronts.iter().all(|(c, r)| c.distance(car.at) > r + 4.0)
            && solids.rect_contact(car.at, crate::ahead(car.yaw), half * 0.95, body.at.y + 0.35, body.at.y + 1.4).is_none()
            && fine(car)
    };
    let lanes = p.roads.around(end, FURTHER_OUT + 20.0);
    park::find(path, between, half, &lanes, &p.strips, &standing, usable)
}

pub fn plan(
    clock: Res<Clock>,
    town: Res<Town>,
    mut police: ResMut<Police>,
    lines: Res<StopLines>,
    view: Option<Res<View>>,
    mut out: Out,
    mut units: Query<(Entity, &mut Body, &mut Unit, &mut Vehicle, &mut Motion, &mut Pedals)>,
) {
    let p = &mut *police;
    let (now, dt) = (clock.seconds, clock.dt);
    let dark = crate::sight::dark(clock.hour) > 0.3;
    let camera = view.map_or((p.mark.as_ref().map_or(Vec3::ZERO, |m| m.at), Vec3::Z), |v| (v.eye, v.forward));
    let going = units.iter().filter(|u| !u.2.out || u.2.stand.leaves.is_some());
    let mut places: Vec<(Entity, Plan)> = going.filter_map(|u| Some((u.0, u.2.park?.car))).collect();
    for (car, mut place, mut unit, mut vehicle, mut motion, mut pedals) in &mut units {
        let unit = &mut *unit;
        let body = &*place;
        let at = flat(body.at);
        let nose = crate::ahead(body.yaw);
        let rolling = flat(body.velocity).dot(nose);
        if *motion == Motion::Free {
            unit.speed = rolling;
        }
        if matches!(unit.duty, Duty::Lost | Duty::Block) {
            (vehicle.siren, vehicle.blinker) = (false, 0);
            vehicle.lights = dark && unit.duty == Duty::Block;
            unit.stand.leaves = None;
            if unit.duty == Duty::Lost {
                junction::watch(p, unit, &junction::outline(body), false, now, dt);
            }
            // Whoever stole it drives it. With nobody alive at the wheel it stops.
            unit.order = Order::default();
            if unit.tipped || vehicle.seats[0].is_none_or(|d| !p.alive(d)) {
                *pedals = Pedals { handbrake: true, ..Pedals::default() };
            }
            continue;
        }
        let goal = errand(p, unit, at, now);
        let waits = goal.as_ref().is_some_and(|e| force::hold_back(&p.fronts, at, e.at).is_some());
        if !waits {
            unit.further = 0.0;
        }
        let goal = goal.map(|e| e.outside(&p.fronts, at, unit.further));
        // Behind a hedge the street ends before the place, and the rest is a longer walk.
        let stop = goal.as_ref().filter(|e| !e.drives || e.speed < 1.2).and_then(|e| Some((town.solids.car_stop(e.at)?, e.at)));
        let on_foot = SEARCH_ON_FOOT + stop.map_or(0.0, |(stop, there)| stop.distance(there) as f64 / 2.0);
        let goal = goal.map(|e| Errand { at: stop.map_or(e.at, |s| s.0), ..e });
        // Whether officers of this car talk to somebody already, and about what.
        let case = if let Duty::Case(who) = unit.duty { p.cases.iter().find(|c| c.who == who) } else { None };
        let (deed, held) = (case.map(|c| c.deed), case.is_some_and(|c| c.course.is_some()));
        let theirs = case.filter(|_| deed == Some(Deed::Driving)).and_then(|c| p.person(c.who)?.car);
        let suspects_car = theirs.or(p.mark.as_ref().and_then(|m| m.car));
        // It stands where somebody in handcuffs can be led to it, and stays there.
        let comes = |unit: &Unit, p: &Police| {
            matches!(unit.duty, Duty::Fetch(_)) && goal.as_ref().is_some_and(|e| unit.collects(p, car, &junction::outline(body), e.at))
        };
        let mut collects = comes(unit, p);
        // In and out.
        let stopped = unit.speed.abs() < 3.2;
        let ended = unit.go.left() < STAND_OFF + 3.0 && unit.go.path.length() > 0.0;
        let parked = unit.parked();
        let aboard = unit.crew.iter().filter(|c| p.alive(**c)).all(|c| p.person(*c).is_some_and(|f| f.car == Some(car)));
        let me = junction::outline(body);
        let ready = unit.out || aboard && (parked || ended || unit.go.path.length() == 0.0);
        // Whoever still waits for others to drive on does not shut the street, they do.
        let shut =
            (unit.out || unit.stand.leaves.is_some() || aboard && (parked || ended)) && unit.stand.shuts(p, car, unit.duty, &me, now);
        junction::watch(p, unit, &me, shut, now, dt);
        let late = unit.stand.seconds
            > match &goal {
                _ if ready => junction::STOPPED,
                Some(e) if e.known => junction::IN_CHASE,
                Some(_) => junction::HELD_UP,
                None => junction::QUEUES,
            };
        if junction::fights(p, unit.duty, at, junction::BUSY, now) {
            unit.stand.leaves = None;
        } else if late && (unit.out || aboard) && unit.stand.leaves.is_none() {
            let what = if unit.stand.inside(&p.roads, &me) { "leaves the junction" } else { "does not shut the street" };
            info!("{now:.1} a police car {what} at {at:.0}: {:?}, crew {}", unit.duty, if unit.out { "out" } else { "in" });
            junction::leave(unit, now);
            if !unit.out {
                unit.go.set(Path::default());
                unit.park = None;
            }
        }
        if *motion == Motion::Guided
            && let Some(q) = junction::put_aside(p, &town.solids, car, body, unit, camera, &places, now)
        {
            info!("{now:.1} a police car that stood in a junction at {at:.0} is put aside at {:.0}, unseen", q.at);
            let y = town.solids.ground(q.at, body.at.y + 0.6, 0.0);
            (place.at, place.yaw, place.velocity) = (Vec3::new(q.at.x, y, q.at.y), q.yaw, Vec3::ZERO);
            (unit.speed, unit.order, unit.park, unit.planned_at) = (0.0, Order::default(), None, 0.0);
            unit.go.set(Path::default());
            unit.go.fresh();
            unit.stand = junction::Stand::default();
            places.retain(|p| p.0 != car);
            places.push((car, q));
            continue;
        }
        let leaves = unit.stand.leaves;
        if leaves.is_some() && junction::is_out(p, unit, &me, shut) {
            unit.stand = junction::Stand::default();
            collects = comes(unit, p);
            let there = goal.as_ref().filter(|e| e.walk && (!e.drives || e.speed < 1.2) && at.distance(e.at) < 120.0);
            if unit.out {
                // The driver goes back to the others.
            } else if let Some(e) = there {
                (unit.out, unit.since, unit.left_at) = (true, now, at.distance(e.at));
                unit.go.fresh();
                if let Some(s) = &mut unit.search {
                    s.1 = now + on_foot;
                }
            } else if !collects {
                unit.go.set(Path::default());
                (unit.park, unit.planned_at) = (None, 0.0);
            }
        } else if let Some(e) = &goal {
            let far = at.distance(e.at);
            let halts = !e.drives || e.speed < 1.2;
            let held_fast = !unit.out && e.walk && halts && unit.onset.held(far, e.at, now);
            if !unit.out {
                let near = far < if e.known && now - unit.since > 5.0 { 32.0 } else { ARRIVE };
                // Not in the middle of the road, unless there is no getting on.
                // A place from before the suspect went elsewhere, or the army left, does not count.
                let there = match unit.park {
                    // First out of the junction, but not for ever.
                    _ if leaves.is_some() => leaves.is_some_and(|t| now - t > junction::NO_WAY),
                    Some(_) => parked && unit.goal.distance(e.at) < 12.0 || near && unit.go.tried(),
                    None => near || ended,
                };
                let gets_out = stopped && halts && e.walk && far < 120.0 && (there || held_fast || unit.go.hopeless() && leaves.is_none());
                let shuts = gets_out && leaves.is_none() && (p.roads.junction(&me) || junction::shuts(p, car, unit.duty, &me));
                if shuts && !held_fast && !junction::fights(p, unit.duty, at, junction::SCENE, now) {
                    info!("{now:.1} a crew does not get out at {at:.0}, where its car is in everybody's way: {:?}", unit.duty);
                    junction::leave(unit, now);
                    unit.go.set(Path::default());
                    unit.park = None;
                } else if gets_out {
                    if held_fast {
                        info!("{now:.1} a crew that does not get on goes the last {far:.0} m from {at:.0} by foot: {:?}", unit.duty);
                    }
                    unit.onset = Onset::default();
                    (unit.out, unit.since, unit.left_at) = (true, now, far);
                    unit.go.fresh();
                    if let Some(s) = &mut unit.search {
                        s.1 = now + on_foot + f64::from(far) / 4.0;
                    }
                }
            } else {
                let on_foot = on_foot + f64::from(unit.left_at) / 4.0;
                let away = e.drives && e.speed > 4.0 && far > FOLLOW_BY_CAR;
                let done = !e.known && unit.search.is_some_and(|s| now > s.1) || !e.known && now - unit.since > on_foot;
                // Whoever has a case in hand sees it through on foot. And while somebody drives the car out of the way, nobody calls them
                // back to it: it would stand and wait for the others right there.
                let rests = leaves.is_none_or(|t| now - t > junction::NO_WAY) && !p.storeys.busy.contains(&car);
                if rests && now - unit.since > 3.0 && !held && (away || far > (unit.left_at + 30.0).max(70.0) || done || waits) {
                    (unit.out, unit.since) = (false, now);
                    unit.go.set(Path::default());
                    unit.park = None;
                    if done {
                        // Another place next, not the same again.
                        unit.search = Some((at, now - 1.0));
                    }
                }
            }
        }
        let leaves = unit.stand.leaves;
        let driver = vehicle.seats[0].is_some_and(|d| p.alive(d) && unit.crew.contains(&d));
        if !unit.out && aboard && unit.speed.abs() < 1.0 && vehicle.seats[0].is_some_and(|d| !p.alive(d)) {
            // The driver fell. The others get out, and one of them takes the wheel.
            (unit.out, unit.since) = (true, now);
        } else if unit.out && goal.is_none() && p.busted.is_none() && now - unit.since > 3.0 {
            (unit.out, unit.since) = (false, now);
        }
        // Somebody who cannot get back is left behind after a while, but not one who is nearly there after a long walk.
        let comes_back = |c: &Entity| p.person(*c).is_some_and(|f| !f.dead && f.car != Some(car) && flat(f.at).distance(at) < 25.0);
        let patience = if unit.duty == Duty::Patrol && unit.crew.iter().any(comes_back) { 60.0 } else { 14.0 };
        let drives = driver && (!unit.out && (aboard || now - unit.since > patience) || unit.out && leaves.is_some());
        let after = unit.duty == Duty::Respond || !held && deed.is_some_and(|d| d != Deed::Small);
        vehicle.siren = after && !p.tactics.crews.quiet(car) && (!unit.out || p.level.stars() >= 3 && now - unit.since < 6.0);
        let signals = unit.duty == Duty::Stop && p.stops.halted().is_none();
        vehicle.siren |= signals;
        // Behind a driver who has stopped they warn the others.
        let behind = unit.duty == Duty::Stop && !signals || held && deed == Some(Deed::Driving);
        // Going round something it shows the others on which side, from when it backs off for that.
        vehicle.blinker = match unit.go.side {
            _ if behind => 2,
            side if side == 0.0 || !drives => 0,
            side => side.signum() as i8,
        };
        vehicle.lights = dark;
        // Whoever waits at the side does not stop the traffic.
        if vehicle.siren && !(waits && parked) && now >= unit.noise_at {
            unit.noise_at = now + 1.0;
            out.alarm.write(Alarm { at: body.at, kind: AlarmKind::Siren, by: Some(car), reach: SIREN_REACH });
        }
        if !drives {
            unit.order = Order::default();
            unit.planned_at = 0.0;
            *pedals = Pedals { handbrake: true, ..Pedals::default() };
            if *motion == Motion::Free && flat(body.velocity).length() < 0.3 {
                (*motion, unit.speed) = (Motion::Guided, 0.0);
            }
            continue;
        }
        if leaves.is_some() {
            junction::drive_out(p, &town.solids, car, body, unit, &places, now);
            places.retain(|q| q.0 != car);
            places.extend(unit.park.map(|q| (car, q.car)));
        }
        let lost = leaves.is_none() && unit.go.behind(at, body.yaw);
        let (pace, short) = match &goal {
            _ if leaves.is_some() => (junction::PACE, unit.park.map_or(1.0, |q| unit.go.path.length() - q.s)),
            Some(e) => {
                let moved = unit.goal.distance(e.at) > 6.0 || unit.go.left() < 3.0 || unit.go.path.length() == 0.0 || lost;
                let outside = p.fronts.iter().all(|(c, r)| c.distance(at) > *r);
                let stays = waits && parked && outside && at.distance(e.at) < WAIT_NEAR || collects;
                let passed = e.known && e.drives && e.speed > 3.0 && at.distance(e.at) < REAL_WITHIN && unit.go.passed(at, body.yaw, e.at);
                let again = if passed { REPLAN_PASSED } else { REPLAN };
                if moved && !stays && now - unit.planned_at > again && !unit.go.backing() {
                    (unit.goal, unit.planned_at) = (e.at, now + (unit.number % 5) as f64 * 0.05);
                    // In its own lane, not in the one it backed off in.
                    let onward = now < unit.onward || lost;
                    let way = if onward { p.roads.way_onward(at, body.yaw, e.at) } else { p.roads.way(at, body.yaw, e.at) };
                    if let Some(way) = way {
                        unit.go.set(way);
                        if lost {
                            unit.go.look_again();
                        }
                        unit.park = None;
                        // Whoever stays in the car there does not stop in a junction.
                        let beside = unit.go.path.end().map_or(0.0, |q| q.distance(e.at));
                        let short = if e.drives && e.speed > 3.0 { 0.0 } else { (STAND_OFF - beside).max(1.0) };
                        let shuts = |more: &f32| {
                            let (at, yaw) = unit.go.path.sample(unit.go.path.length() - short - more);
                            !e.known && !e.walk && p.roads.junction(&Plan { at, yaw, ..me })
                        };
                        let most = (unit.go.path.length() - short).max(0.0);
                        let steps = (0..=10).map(|n| n as f32 * 3.0);
                        unit.earlier = steps.take_while(|m| *m <= most).find(|m| !shuts(m)).unwrap_or(0.0);
                    }
                }
                let beside = unit.go.path.end().map_or(0.0, |q| q.distance(e.at));
                let short = if e.drives && e.speed > 3.0 { 0.0 } else { (STAND_OFF - beside).max(1.0) } + unit.earlier;
                // To the side of the road, unless the suspect drives on or it only looks round.
                let stops = (!e.drives || e.speed < 1.2) && (e.walk || waits || matches!(unit.duty, Duty::Fetch(_)));
                let taken = |q: &park::Place| {
                    p.cars.iter().any(|c| c.who != car && c.velocity.length() < 0.3 && park::meets(&q.car, &c.plan, 0.3, 0.3))
                };
                unit.park = unit.park.filter(|q| stops && (unit.parked() || !taken(q)));
                if stops && !collects && unit.park.is_none() && now >= unit.park_at && unit.go.path.length() > 0.0 {
                    unit.park_at = now + PARK_AGAIN;
                    unit.park = stop_at(p, &town.solids, car, body, unit, short, waits, &places);
                    if waits && unit.park.is_none() && unit.speed < 1.0 {
                        unit.further = (unit.further + FURTHER.0).min(FURTHER.1);
                    }
                }
                places.retain(|q| q.0 != car);
                places.extend(unit.park.map(|q| (car, q.car)));
                unit.go.kerb = unit.park.map(|q| (q.s, q.side));
                (e.pace, unit.park.map_or(short, |q| unit.go.path.length() - q.s))
            }
            None => {
                (unit.park, unit.go.kerb, unit.earlier) = (None, None, 0.0);
                if (unit.go.left() < 20.0 || lost) && now - unit.planned_at > REPLAN {
                    unit.planned_at = now;
                    let mut dice = p.dice;
                    if let Some(way) = p.roads.wander(at, body.yaw, 260.0, |n| dice.roll() as usize % n) {
                        unit.go.set(way);
                        if lost {
                            unit.go.look_again();
                        }
                    }
                    p.dice = dice;
                }
                (PACE[0], 0.0)
            }
        };
        // From three stars they do not mind a bump from behind. Into the side of somebody who drives past it would come unwarned.
        let in_front = |c: &CarSeen| me.local(c.plan.at).y > me.half.y + park::reach(&c.plan, me.yaw).y - 1.0;
        let ram = suspects_car.filter(|c| unit.duty == Duty::Respond && p.level.stars() >= 3 && p.car(*c).is_some_and(in_front));
        let round = (goal.is_none() || matches!(unit.duty, Duty::Haul(_))) && leaves.is_none();
        let left = round && unit.go.side == 0.0 && left_there(p, car, body, unit);
        if (vehicle.siren || left)
            && unit.go.side == 0.0
            && !unit.go.backing()
            && !unit.go.turning()
            && let Some(far) = pulled_over(p, &town.solids, car, body, unit, suspects_car, left.then_some(&lines.0[..]))
        {
            unit.go.overtake(far);
        }
        unit.order = if unit.parked() || collects && leaves.is_none() {
            Order::default()
        } else if let Some(order) = turn_round(p, &town.solids, car, body, unit, now, dt) {
            order
        } else {
            let (mut free, first) = room(p, &town.solids, car, body, unit, ram);
            // On its round it drives like everybody else.
            unit.go.patience = 0.0;
            if round {
                let line = line(p, &lines.0, car, body, unit, dt);
                unit.go.patience = if line.is_some_and(|l| l <= free) {
                    f32::INFINITY
                } else if left {
                    LEFT
                } else {
                    before(p, car, body, first.filter(|_| unit.stand.inside(&p.roads, &me)))
                };
                free = free.min(line.unwrap_or(free));
                if left && unit.go.side == 0.0 {
                    free -= TO_PASS;
                }
            }
            // Behind a queue with others beside it there is nothing to back out for, not even with a siren. In a junction it is in
            // everybody's way, so there it does not wait.
            let call = matches!(unit.duty, Duty::Case(_) | Duty::Fetch(_)) && leaves.is_none() && !unit.stand.inside(&p.roads, &me);
            unit.go.in_line = call && unit.speed.abs() < 0.6 && free < 4.0 && before(p, car, body, None) > 0.0 && {
                let (low, high) = (body.at.y + 0.4, body.at.y + 1.4);
                let stands = |q: Vec2| p.cars.iter().any(|c| c.who != car && c.plan.holds(q, 1.1));
                // In the other lane it is not in the queue but in the way.
                !unit.go.astray(at) && !unit.go.may_pass(|q| stands(q) || town.solids.slide(q, 0.9, low, high).1.is_some())
            };
            if unit.go.in_line {
                unit.go.patience = IN_LINE;
            }
            let backs = unit.go.backing();
            let order = unit.go.steer(at, body.yaw, unit.speed, pace, short, free, dt);
            if after && !backs && unit.go.backing() {
                info!("{now:.1} a crew on a call backs off at {at:.0}, {free:.1} m free: {}", stands_there(p, car, at, nose));
            }
            order
        };
        let (low, high) = (body.at.y + 0.4, body.at.y + 1.4);
        let taken = |q: Vec2| {
            p.cars.iter().any(|c| c.who != car && c.velocity.length() < 1.0 && c.plan.holds(q, 1.1))
                || town.solids.slide(q, 0.9, low, high).1.is_some()
        };
        // Without a siren nobody makes way for it, so it does not go round into those who come towards it.
        if (unit.go.choose_side(at, body.yaw, taken) || lost) && !vehicle.siren && unit.go.side < 0.0 && towards(p, car, unit) {
            unit.go.side = 0.0;
        }
        unit.go.come_back(|q| taken(q) || p.folk.iter().any(|f| f.car.is_none() && !f.dead && flat(f.at).distance(q) < 1.5));
        if unit.go.backing() && blocked(p, &town.solids, car, body, -1.0) {
            unit.order.speed = 0.0;
        } else if unit.go.backing() && nose_to_nose(p, car, at, nose, suspects_car) {
            unit.go.back_to_its_lane(at, taken);
        }
        // Close to a driving suspect the car obeys only its pedals; further off it follows the path.
        let chase = unit.duty != Duty::Stop
            && deed != Some(Deed::Driving)
            && leaves.is_none()
            && goal.as_ref().is_some_and(|e| e.known && e.drives && at.distance(e.at) < REAL_WITHIN);
        match *motion {
            Motion::Guided if chase => (*motion, unit.free_since) = (Motion::Free, now),
            Motion::Still => *motion = Motion::Guided,
            Motion::Free => {
                if unit.free_since == f64::NEG_INFINITY {
                    // A hard knock did it.
                    unit.free_since = now;
                }
                let sideways = flat(body.velocity).dot(right(body.yaw)).abs();
                if !chase && now - unit.free_since > 2.0 && sideways < 0.8 {
                    (*motion, unit.free_since) = (Motion::Guided, f64::NEG_INFINITY);
                }
            }
            _ => {}
        }
        if chase && *motion == Motion::Free && !unit.go.backing() && !unit.go.turning() {
            unit.order = tactics::cars::box_in(p, &town.solids, car, body, unit).unwrap_or(unit.order);
        }
        *pedals = if *motion == Motion::Free {
            let press = if unit.go.turning() { drive::firm_pedals } else { drive::pedals };
            let (drive, steer) = press(unit.order, unit.speed);
            Pedals { drive, steer, handbrake: false }
        } else {
            Pedals::default()
        };
    }
}

/// Whether something stands right before (1) or behind (-1) the car.
fn blocked(p: &Police, solids: &Solids, me: Entity, body: &Body, way: f32) -> bool {
    let q = flat(body.at) + crate::ahead(body.yaw) * way * (body.half.z + 1.0);
    p.cars.iter().any(|c| c.who != me && c.plan.holds(q, 0.9))
        || p.folk.iter().any(|f| f.car.is_none() && !f.dead && flat(f.at).distance(q) < 1.4)
        || solids.slide(q, 0.8, body.at.y + 0.4, body.at.y + 1.4).1.is_some()
}

/// Moves the cars that follow their path.
pub fn roll(
    clock: Res<Clock>,
    town: Res<Town>,
    police: Res<Police>,
    mut units: Query<(&mut Body, &mut Unit, &Motion, Option<&mut Pitch>)>,
) {
    let dt = clock.dt;
    for (mut body, mut unit, motion, pitch) in &mut units {
        if *motion != Motion::Guided || dt <= 0.0 {
            continue;
        }
        if unit.speed == 0.0 && unit.order.speed == 0.0 {
            if body.velocity != Vec3::ZERO {
                body.velocity = Vec3::ZERO;
            }
            continue;
        }
        let from = flat(body.at);
        let (at, yaw, speed) = drive::roll(from, body.yaw, unit.speed, unit.order, dt);
        // It slides along the edge of the quay like any other car; straight at it, the edge is a wall.
        let kept = town.solids.keep_wheels(at, body.half.z);
        let edge = kept.distance(from) < 0.3 * at.distance(from);
        let at = kept;
        let half = Vec2::new(body.half.x, body.half.z) * 0.95;
        let touch = |at: Vec2, yaw: f32| town.solids.rect_contact(at, crate::ahead(yaw), half, body.at.y + 0.35, body.at.y + 1.4);
        let deeper = |depth: f32| touch(from, body.yaw).is_none_or(|h| h.depth < depth - 1e-3);
        let wall = touch(at, yaw).filter(|hit| (at - from).dot(hit.normal) < 0.0 || deeper(hit.depth));
        if let Some(push) = wall.map(|hit| hit.normal * hit.depth.min(0.1)).or(edge.then_some(Vec2::ZERO)) {
            // Into a wall, or the tail swings against a post: stand, push clear of it, and try another way.
            let clear = from + push;
            (body.at.x, body.at.z, body.velocity) = (clear.x, clear.y, Vec3::ZERO);
            unit.speed = 0.0;
            unit.go.touched();
            continue;
        }
        let (road, grade) = police.roads.road_at(at, body.at.y, ROAD_REACH);
        if let Some(mut pitch) = pitch {
            pitch.0 = grade.atan();
        }
        unit.speed = climbed(unit.speed, speed, grade, dt);
        let y = road_floor(road, town.solids.ground(at, body.at.y + 0.6, 0.0));
        let v = (at - from) / dt;
        body.velocity = Vec3::new(v.x, 0.0, v.y);
        body.at = Vec3::new(at.x, y, at.y);
        body.yaw = yaw;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_crew_that_pushes_to_and_fro_gets_out_and_one_that_gets_on_does_not() {
        let to = Vec2::new(100.0, 0.0);
        let mut on = Onset::default();
        // A slow queue still gets there.
        assert!((0..120).all(|s| !on.held(200.0 - s as f32, to, 10.0 + f64::from(s))));
        // To and fro on the same ten metres.
        let mut on = Onset::default();
        let held = (0..60).find(|s| on.held(60.0 + (s % 10) as f32, to, 10.0 + f64::from(*s)));
        assert!(held.is_some_and(|s| (20..25).contains(&s)), "{held:?}");
        // Sent somewhere else it begins anew.
        assert!(!on.held(60.0, to + 80.0, 90.0));
    }

    #[test]
    fn a_wished_officer_with_no_car_is_not_walked_off_by_the_clean_up_but_an_ordinary_one_is() {
        // Laundry's wished officer: no car of his own, the player far away, nobody looking, no stars.
        assert!(!walks_off(false, true, false, true, 0, true), "the raid owns him: he stays");
        // An ordinary officer with no car, in the same place, goes as before.
        assert!(walks_off(false, true, false, false, 0, true), "an ordinary carless officer goes");
        // Dead, busy, or with a car: none of them is walked off here.
        assert!(!walks_off(true, true, false, false, 0, true));
        assert!(!walks_off(false, true, true, false, 0, true));
        assert!(!walks_off(false, false, false, false, 0, true));
    }
}

#[cfg(test)]
mod climb_tests {
    use super::climbed;

    #[test]
    fn uphill_a_police_car_gains_less_speed_and_downhill_or_on_the_flat_it_gains_the_same() {
        // Accelerating by 0.1 m/s on the flat; uphill the climb takes 4.9 × 0.08 × 0.05 s off that.
        let flat = climbed(5.0, 5.1, 0.0, 0.05);
        let uphill = climbed(5.0, 5.1, 0.08, 0.05);
        assert!((flat - 5.1).abs() < 1e-6);
        assert!((uphill - (5.0 + 0.1 - 4.9 * 0.08 * 0.05)).abs() < 1e-6, "{uphill}");
        assert_eq!(climbed(5.0, 5.1, -0.08, 0.05), 5.1);
        // Braking is as it was, even uphill; a climb never makes a car go backwards.
        assert_eq!(climbed(5.0, 4.9, 0.08, 0.05), 4.9);
        assert_eq!(climbed(0.0, 0.0, 1.0, 0.05), 0.0);
    }
}
