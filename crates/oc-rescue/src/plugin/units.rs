//! Our vehicles: who is sent, where they drive and stop, and when they are gone again.

use super::{Duty, Hand, Job, Out, RESCUE, Rescue, Unit, VEHICLES, Work, drop_work, haul, make_unit, passers, unhook};
use crate::{
    Plan,
    calls::Need,
    drive::{self, Order},
    flat, park, right, roads,
    roads::Path,
    service::{self, BOARDS, LEAVES},
    trailer,
    wants::{Bar, Overturned, RescueVehicle},
    wants::{Lifts, Loads},
};
use bevy::prelude::*;
use oc_city::collide::World as Solids;
use oc_contract::{Alarm, AlarmKind, Body, Clock, Keeper, Motion, Owner, Pedals, Release, Role, Seated, Town, Turf, Vehicle, View};

/// Never more than this about, also counting stolen and broken ones.
const MOST: usize = 4;
const REPLAN: f64 = 1.5;
/// They begin to work on foot when they stand this near, or this near if they cannot get on.
const ARRIVE: f32 = 26.0;
const AT_BEST: f32 = 72.0;
/// The truck has to stand this near to what it takes along.
const TOWS: f32 = haul::REACH - 0.5;
/// It looks for a place from which the winch can pull with so much room to spare.
const SPARE: f32 = 0.15;
/// Where there is no such place before the car, it looks so far beyond it, and stops so far before the end of that way.
const BEYOND: f32 = 22.0;
const TO_ITS_END: f32 = 3.0;
/// Medics run as far as this when their ambulance has tried it on both sides, or has stood in a queue for so many seconds.
const RUNS: f32 = 120.0;
const LONG_QUEUE: f32 = 18.0;
/// Whoever has further than this back to the vehicle is waited for.
const LONG_WAY: f32 = 40.0;
/// Seconds they wait for people who stand on the road before they look for a way round them.
const PEDESTRIANS: f32 = 10.0;
/// After so many seconds in a queue they get out and run, if it is not too far.
const QUEUES: f32 = 12.0;
/// An ambulance that gets no further leaves the road to the others before its crew gets out, if it can within so many seconds. It looks
/// for a place so far ahead of where it has backed to, and drives there slowly.
const ASIDE: f64 = 14.0;
const ASIDE_WITHIN: (f32, f32) = (2.0, 24.0);
const ASIDE_PACE: f32 = 6.0;
/// In a junction nobody gets out: it drives on into the next lane, and has so long for it. Only then its crew has waited enough.
const CROSSES: f64 = 30.0;
const CROSSES_WITHIN: f32 = 40.0;
/// Stuck again and again they look for the way anew, and give up only after so many seconds under way.
const GIVES_UP: f32 = 60.0;
/// After every so many seconds of standing on the way there, the log says what is ahead.
const STOOD: f32 = 5.0;
/// And after so many seconds in which it got no further than so many metres.
const LEG: (f32, f32) = (10.0, 60.0);
/// A car across the road gets room to turn for so many seconds. Then it is something to get past.
const TURNS: f32 = 20.0;
/// One that stands beside its lane gets it, too, but only after so long: most of them drive on by themselves.
const BESIDE: f32 = 10.0;
/// And one that is only in the way of its nose, as in a bend, so long to drive on.
const LETS: f32 = 6.0;
/// It looks so far ahead for the side with room, or whether its own lane is free again, and wants so much more room there.
const FREE: f32 = 14.0;
const MORE: f32 = 3.0;
/// So many places are looked at for a new vehicle until there is one from which it need not turn round first, and it remembers so many
/// that were shut.
const PLACES: usize = 4;
const SIREN_REACH: f32 = 110.0;
/// They stop at most this far before the place they would like, and look again after this long when all is full.
const FURTHER_OUT: f32 = 60.0;
const PARK_AGAIN: f64 = 0.5;
/// m/s on the way home, and with somebody or something aboard.
const HOME: f32 = 10.0;
/// A crew that was attacked does not wait longer than this for those who are not in yet.
const FLEES: f64 = 5.0;
/// A vehicle that was given up is ours for so long. After that it is a car like others, which a tow truck takes out of the way.
const OURS: f64 = 8.0;
/// They go when they are this far from the player and not in the picture; after a long time this is enough.
const GONE: f32 = 70.0;
const SOON: f32 = 28.0;

/// Sends vehicles, and takes them away when nobody looks.
pub fn dispatch(
    mut commands: Commands,
    clock: Res<Clock>,
    town: Res<Town>,
    (view, turf): (Option<Res<View>>, Option<Res<Turf>>),
    mut rescue: ResMut<Rescue>,
    mut out: Out,
    mut units: Query<(Entity, &Body, &mut Unit, &Vehicle, &Owner, Has<Overturned>)>,
    mut hands: Query<(Entity, &Body, &mut Hand, Option<&Seated>)>,
    things: Query<&Body, Without<Hand>>,
) {
    let r = &mut *rescue;
    let now = clock.seconds;
    let Some(here) = r.player().map(|p| p.at) else { return };
    let (eye, forward) = view.map_or((here, Vec3::Z), |v| (v.eye, v.forward));
    // A friend as near as the picture reaches may be looking, whatever this camera does.
    let friend = |at: Vec2, far: f32| Turf::friend_within(turf.as_deref(), at, far.max(240.0));
    let unseen = |at: Vec2, far: f32| at.distance(flat(here)) > far && !roads::in_picture(eye, forward, at, 240.0) && !friend(at, far);
    // Who is about, and whether they only drive home: those hold nobody up.
    let mut about: Vec<(Need, bool)> = vec![];
    r.out = 0;
    let mut gone: Vec<Entity> = vec![];
    for (car, body, mut unit, vehicle, owner, lies) in &mut units {
        let unit = &mut *unit;
        let at = flat(body.at);
        let ours = owner.0 == RESCUE;
        let driver = vehicle.seats[0];
        let stolen = !ours || driver.is_some_and(|d| !unit.crew.contains(&d));
        let broken = lies || vehicle.shape <= 0.05 || vehicle.on_fire;
        let nobody = !unit.crew.iter().any(|c| r.alive(*c)) && now - unit.since > 1.0;
        let shot = driver.is_some_and(|d| r.person(d).is_some_and(|f| f.dead));
        if unit.duty != Duty::Lost && (stolen || broken || nobody || shot) {
            if stolen && let Some(who) = unit.crew.iter().find(|c| r.alive(**c)) {
                let near = r.person(*who).is_some_and(|f| f.at.distance(here) < 30.0);
                let text = match unit.kind.need {
                    Need::Medic => "Hey! People need that ambulance!",
                    Need::Fire => "Hey! That is our engine!",
                    Need::Tow => "Hey! Bring my truck back!",
                };
                if near {
                    out.says(crew_name(unit.kind.need), text);
                }
            }
            lose(&mut commands, &mut out, r, unit, now);
        }
        r.out += 1;
        if unit.duty == Duty::Lost && !ours && (driver.is_none() || unit.tow.is_none()) {
            // Whoever took it has it. What hung on it stays where they left it.
            unhook(&mut commands, &mut out, r, unit);
            passers::sum_up(unit, now);
            commands.entity(car).remove::<(Unit, RescueVehicle)>();
            continue;
        }
        let age = now - unit.since;
        let far = match unit.duty {
            Duty::Leave if age > LEAVES || unit.go.hopeless() => Some(SOON),
            Duty::Leave => Some(GONE),
            Duty::Lost if ours && age > OURS => Some(SOON),
            _ => None,
        };
        let strangers = vehicle.seats.iter().flatten().any(|s| !unit.crew.contains(s));
        if far.is_some_and(|far| unseen(at, far)) && !strangers {
            if let Some(kit) = unit.kit.take() {
                kit.away(&mut commands);
            }
            if let Some(tow) = unit.tow.take() {
                commands.entity(tow.cable).try_despawn();
                commands.entity(tow.car).try_despawn();
            }
            passers::sum_up(unit, now);
            commands.entity(car).try_despawn();
            // Whoever is inside goes too; those outside are looked after below.
            gone.extend(vehicle.seats.iter().flatten());
            continue;
        }
        if unit.duty == Duty::Lost && age > OURS && !strangers && !unit.crew.iter().any(|c| r.alive(*c) && rides(r, *c, car)) {
            unhook(&mut commands, &mut out, r, unit);
            passers::sum_up(unit, now);
            commands.entity(car).remove::<(Unit, RescueVehicle)>().insert(Motion::Free);
            out.release.write(Release { entity: car, to: VEHICLES });
            r.left.push(car);
            continue;
        }
        if unit.duty != Duty::Lost {
            about.push((unit.kind.need, unit.duty == Duty::Leave));
        }
    }
    let (cars, folk) = (&r.cars, &r.folk);
    r.left.retain(|left| {
        // Somebody drives it now, or the truck has it.
        let Some(c) = cars.iter().find(|c| c.who == *left && matches!(c.owner, RESCUE | VEHICLES)) else { return false };
        let inside = folk.iter().filter(|f| f.car == Some(c.who));
        if c.owner != VEHICLES || !unseen(c.plan.at, SOON) || inside.clone().any(|f| !f.dead) {
            return true;
        }
        gone.extend(inside.map(|f| f.who));
        commands.entity(c.who).try_despawn();
        false
    });
    for (who, body, mut hand, seated) in &mut hands {
        if let Some(f) = r.person(who) {
            // Another crew may have brought them round.
            hand.dead_since = f.dead.then(|| hand.dead_since.unwrap_or(now));
        }
        let stray = units.get(hand.unit).map_or(true, |u| u.2.duty == Duty::Lost || !u.2.crew.contains(&who));
        let lies = hand.dead_since.is_some_and(|t| now - t > 40.0);
        let goes = seated.is_none() && (lies || stray && hand.dead_since.is_none()) && unseen(flat(body.at), 30.0);
        if goes || gone.contains(&who) {
            commands.entity(who).try_despawn();
        }
    }
    r.litter.retain(|thing| {
        let Ok(body) = things.get(*thing) else { return false };
        // Nobody lifts anybody onto it any more, or pushes it into the ambulance.
        commands.entity(*thing).try_remove::<(Lifts, Loads)>();
        let goes = unseen(flat(body.at), 20.0);
        if goes {
            commands.entity(*thing).try_despawn();
        }
        !goes
    });
    // Nor does a car stand in the road for ever because no truck can take it.
    let left: Vec<u64> = r.calls.stay_behind(now).filter(|i| unseen(flat(i.1), SOON)).map(|i| i.0).collect();
    for c in r.cars.iter().filter(|c| c.empty && left.contains(&c.who.to_bits()) && !units.contains(c.who)) {
        commands.entity(c.who).try_despawn();
    }

    if r.roads.edges.is_empty() || r.out >= MOST {
        return;
    }
    for need in Need::ALL {
        let count = |home: bool| about.iter().filter(|a| **a == (need, home)).count();
        if !r.service.may(need, count(false), count(true), now) {
            continue;
        }
        let Some((what, at)) = r.calls.next_where(need, |at| Turf::fills(turf.as_deref(), at)).map(|i| (i.what, i.at)) else { continue };
        let Some(who) = Entity::try_from_bits(what) else { continue };
        let kind = service::kind(need);
        let mut dice = r.dice;
        let usable = |p: Vec2, yaw: f32| {
            !roads::in_picture(eye, forward, p, 110.0)
                && r.danger.at(p).is_none()
                && r.cars.iter().all(|c| c.plan.at.distance(p) > 10.0)
                && town.solids.rect_contact(p, crate::ahead(yaw), kind.half + 0.1, 0.35, 1.5).is_none()
        };
        // To turn round in a street full of parked cars takes longer than any way round.
        let mut turns: Vec<Vec2> = vec![];
        let mut place = None;
        for _ in 0..PLACES {
            let other = |p: Vec2, yaw: f32| turns.iter().all(|q| q.distance(p) > 12.0) && usable(p, yaw);
            let Some((p, yaw)) = roads::entry(&r.roads, flat(at), other, || dice.unit()) else { break };
            let on = r.roads.way(p, yaw, flat(at)).is_none_or(|w| (w.sample(8.0).1 - yaw).cos() > 0.0);
            if on || place.is_none() {
                place = Some((p, yaw));
            }
            if on {
                break;
            }
            turns.push(p);
        }
        r.dice = dice;
        match place {
            Some((p, yaw)) => {
                let since = r.calls.find(what, need).map_or(0.0, |i| now - i.since);
                info!("{now:.1} {} sent from {p:.0} to {:.0}, {since:.0} s after it began", kind.model, flat(at));
                r.calls.take(what, need);
                make_unit(&mut commands, &mut out, r, kind, p, yaw, Job { who, at }, now);
            }
            None => r.service.later(need, now),
        }
        // One at a time.
        return;
    }
}

/// Whether they sit in this vehicle.
fn rides(r: &Rescue, who: Entity, car: Entity) -> bool {
    r.person(who).is_some_and(|f| f.car == Some(car))
}

/// Somebody attacks the crew: whatever they were doing is over, and they get away. Others come for the patient.
fn flee(commands: &mut Commands, out: &mut Out, r: &mut Rescue, unit: &mut Unit, now: f64) {
    unit.flees = true;
    info!("{now:.1} {} gives up what it was sent for: its crew is attacked", unit.kind.model);
    let near = |f: &super::Folk| !f.dead && r.player().is_some_and(|p| p.at.distance(f.at) < 30.0);
    if unit.crew.iter().filter_map(|c| r.person(*c)).any(near) {
        out.says(crew_name(unit.kind.need), "We are being attacked! Away from here!");
    }
    match unit.duty {
        Duty::Go => leave(r, unit, now),
        Duty::Work | Duty::Pack => {
            drop_work(commands, out, r, unit);
            if let Some(job) = unit.job.take() {
                r.calls.give_up(job.who.to_bits(), unit.kind.need);
            }
            unit.set(Duty::Pack, now);
        }
        Duty::Leave | Duty::Lost => {}
    }
}

pub fn crew_name(need: Need) -> &'static str {
    match need {
        Need::Medic => "Medic",
        Need::Fire => "Firefighter",
        Need::Tow => "Tow driver",
    }
}

/// Stolen, wrecked or without a crew. Somebody else may be sent to where it was needed.
fn lose(commands: &mut Commands, out: &mut Out, r: &mut Rescue, unit: &mut Unit, now: f64) {
    drop_work(commands, out, r, unit);
    if let Some(job) = unit.job.take() {
        r.calls.give_up(job.who.to_bits(), unit.kind.need);
    }
    r.service.back(unit.kind.need, true, now);
    unit.set(Duty::Lost, now);
}

/// Nothing more to do here, or no way to do it.
fn leave(r: &mut Rescue, unit: &mut Unit, now: f64) {
    if let Some(job) = unit.job.take() {
        r.calls.give_up(job.who.to_bits(), unit.kind.need);
    }
    (unit.park, unit.waits, unit.aside) = (None, false, None);
    unit.shut.clear();
    unit.beyond = false;
    unit.go.set(Path::default());
    unit.go.fresh();
    r.service.back(unit.kind.need, unit.flees, now);
    unit.set(Duty::Leave, now);
}

/// How far ahead a car stands or creeps at the kerb to let us by, and on which side the road is free there, for [`drive::Follower::overtake`].
fn pulled_over(r: &Rescue, solids: &Solids, me: Entity, body: &Body, unit: &Unit) -> Option<(f32, f32)> {
    let at = flat(body.at);
    let nose = crate::ahead(body.yaw);
    let place = |d: f32| unit.go.path.sample((unit.go.s + d).min(unit.go.path.length())).0;
    let other = |c: &&super::CarSeen| c.who != me && unit.tow.as_ref().is_none_or(|t| t.car != c.who);
    let far = |c: &super::CarSeen| (c.plan.at - at).dot(nose);
    let there = r.cars.iter().filter(other).filter(|c| c.keeper == Keeper::Civilian && c.velocity.length() < 3.0);
    let slow = there.filter(|c| (8.0..40.0).contains(&far(c)) && c.plan.holds(place(far(c)), 1.1) && !across(unit, c, far(c)));
    let first = slow.min_by(|a, b| far(a).total_cmp(&far(b)))?;
    let beside = far(first) + 14.0;
    let left = open_beside(r, solids, me, body, unit, first.who, -2.7, beside).then_some(-0.85);
    left.or_else(|| between(r, solids, me, body, unit, beside)).map(|side| (far(first), side))
}

/// Whether there is room in the middle of the road, between those who have pulled over on both sides.
fn between(r: &Rescue, solids: &Solids, me: Entity, body: &Body, unit: &Unit, until: f32) -> Option<f32> {
    open_beside(r, solids, me, body, unit, me, -drive::PASS * drive::MIDDLE, until).then_some(-drive::MIDDLE)
}

/// Whether the road is free so far ahead, this much to the right of the path: no car, nobody on foot, no wall and no pavement. `first`
/// is the one to get past.
fn open_beside(r: &Rescue, solids: &Solids, me: Entity, body: &Body, unit: &Unit, first: Entity, side: f32, until: f32) -> bool {
    let (at, nose) = (flat(body.at), crate::ahead(body.yaw));
    let both = |d: f32| {
        let (on, yaw) = unit.go.path.sample((unit.go.s + d).min(unit.go.path.length()));
        (on, on + right(yaw) * side)
    };
    let place = |d: f32| both(d).1;
    let mine = |c: Entity| c == me || c == first || unit.tow.as_ref().is_some_and(|t| t.car == c);
    // Those who come towards us need twice as much room.
    let free = r.cars.iter().filter(|c| !mine(c.who) && c.plan.at.distance(at) < 80.0).all(|c| {
        let reach = until + (-c.velocity.dot(nose)).max(0.0) * 3.0;
        (1..).map(|n| n as f32 * 3.0).take_while(|d| *d < reach).all(|d| !c.plan.holds(place(d), 1.1))
    });
    let (low, high) = (body.at.y + 0.4, body.at.y + 1.4);
    let folk: Vec<Vec2> = r.folk.iter().filter(|f| f.car.is_none()).map(|f| flat(f.at)).filter(|p| p.distance(at) < until + 6.0).collect();
    let floor = |p: Vec2| solids.ground(p, body.at.y + 0.6, 0.0);
    free && (1..).map(|n| n as f32 * 1.8).take_while(|d| *d < until).all(|d| {
        let (on, p) = both(d);
        folk.iter().all(|f| f.distance(p) > 1.7) && floor(p) < floor(on) + 0.08 && solids.slide(p, 0.9, low, high).1.is_none()
    })
}

/// Whether the road is free so far ahead on the left, and on the right.
fn sides(r: &Rescue, solids: &Solids, me: Entity, body: &Body, unit: &Unit, past: Entity, until: f32) -> [bool; 2] {
    [-2.7, 2.7].map(|side| open_beside(r, solids, me, body, unit, past, side, until))
}
/// The side that is free, if it is only one: 1 on the right, -1 on the left, else 0.
fn only(sides: [bool; 2]) -> f32 {
    match sides {
        [true, false] => -1.0,
        [false, true] => 1.0,
        _ => 0.0,
    }
}
/// The same for the road so far ahead.
pub(super) fn only_side(r: &Rescue, solids: &Solids, me: Entity, body: &Body, unit: &Unit, past: Entity, until: f32) -> f32 {
    only(sides(r, solids, me, body, unit, past, until))
}

/// Whether its own lane is free, for one that drives or stands beside it: nothing stands there, also not right beside it.
fn own_lane(r: &Rescue, solids: &Solids, me: Entity, body: &Body, unit: &Unit) -> bool {
    in_lane(r, me, body, unit, (-6.0, FREE)).is_none() && open_beside(r, solids, me, body, unit, me, 0.0, FREE)
}
/// It is about to drive up to something beside its lane, and in the lane there is more room: whatever it went round is gone or behind.
fn goes_back(r: &Rescue, solids: &Solids, me: Entity, body: &Body, unit: &mut Unit) -> bool {
    if in_lane(r, me, body, unit, (-6.0, FREE)).is_some() {
        return false;
    }
    let beside = room(r, solids, me, body, unit).0;
    if beside >= FREE - body.half.z {
        return false;
    }
    let side = std::mem::take(&mut unit.go.side);
    let own = room(r, solids, me, body, unit).0;
    unit.go.side = side;
    own > beside + MORE
}

/// The nearest car that stands or creeps on our way between `from` and `to` metres ahead, and how far ahead it is.
fn in_lane<'a>(r: &'a Rescue, me: Entity, body: &Body, unit: &Unit, reach: (f32, f32)) -> Option<(&'a super::CarSeen, f32)> {
    on_our_way(r, me, body, unit, reach, 3.0)
}

/// The same for all that are slower than `slow`.
fn on_our_way<'a>(
    r: &'a Rescue,
    me: Entity,
    body: &Body,
    unit: &Unit,
    (from, to): (f32, f32),
    slow: f32,
) -> Option<(&'a super::CarSeen, f32)> {
    let (at, nose) = (flat(body.at), crate::ahead(body.yaw));
    let place = |d: f32| unit.go.path.sample((unit.go.s + d).clamp(0.0, unit.go.path.length())).0;
    let mine = |c: Entity| c == me || unit.tow.as_ref().is_some_and(|t| t.car == c);
    let others = r.cars.iter().filter(|c| !mine(c.who) && c.velocity.length() < slow && c.plan.at.distance(at) < to + 2.0);
    let ahead = others.map(|c| (c, (c.plan.at - at).dot(nose))).filter(|(_, far)| (from..to).contains(far));
    ahead.filter(|(c, far)| c.plan.holds(place(*far), 1.1)).min_by(|a, b| a.1.total_cmp(&b.1))
}

/// Whether a car so far ahead stands across our way: it turns round in the road, or was pushed there.
fn across(unit: &Unit, c: &super::CarSeen, far: f32) -> bool {
    let (_, yaw) = unit.go.path.sample((unit.go.s + far).min(unit.go.path.length()));
    crate::wrap(c.plan.yaw - yaw).cos().abs() < 0.9
}

/// Whether it drives on in a while, as far as anyone can tell.
fn drives_on(c: &super::CarSeen) -> bool {
    c.keeper == Keeper::Civilian && !c.wreck && !c.lies && (c.owner == "traffic" || !c.empty)
}

/// Whether what it stands behind is a queue it has to wait in, whether that needs our room to turn, on which side there is room to get
/// past, and whether only its own lane is left.
fn stands_behind(r: &Rescue, solids: &Solids, me: Entity, body: &Body, unit: &Unit) -> (bool, bool, f32, bool) {
    // One across the road it still minds after it has backed off from it.
    let first = in_lane(r, me, body, unit, (0.0, body.half.z + 18.0)).map(|(c, far)| (c, far, across(unit, c, far)));
    let near = |far: f32| far < body.half.z + 12.0;
    let Some((first, far, turns)) = first.filter(|(_, far, turns)| *turns || unit.go.gives || near(*far)) else {
        if crossed(r, me, body, unit) {
            return (true, false, 0.0, false);
        }
        let (far, what) = room(r, solids, me, body, unit);
        let until = far + body.half.z + 4.0;
        if let Some(Held::Car(c)) = what {
            // It stands beside the lane. That is no reason to drive up to the parked cars on the other side.
            let sides = sides(r, solids, me, body, unit, me, until.max(FREE));
            let waits = drives_on(c) && unit.stood < LETS && !unit.go.tried();
            return (waits, false, only(sides), sides == [false; 2]);
        }
        // Whoever stands on the road or walks across it is gone in a moment.
        let waits = matches!(what, Some(Held::Somebody { stands: true })) && unit.stood < PEDESTRIANS;
        return (waits, false, only_side(r, solids, me, body, unit, me, until), false);
    };
    // One across the road takes up the room beside it, too.
    let past = if turns { me } else { first.who };
    let open = [-1.0, 1.0].into_iter().find(|s| open_beside(r, solids, me, body, unit, past, s * 2.7, far + 12.0));
    let open = open.or_else(|| between(r, solids, me, body, unit, far + 12.0));
    let queue = drives_on(first) && open.is_none() && !(turns && unit.stood > TURNS);
    // To the left of its lane: it was passing something, cannot go on, and has to back up to where it turned out.
    let beside = || {
        let (s, _) = unit.go.path.project(first.plan.at, unit.go.s, unit.go.s + far + 10.0);
        let (p, along) = unit.go.path.sample(s);
        (first.plan.at - p).dot(crate::right(along)) < -0.6
    };
    // Not to the side where the parked cars stand, if there is room on the other one at least beside it.
    let side = open.unwrap_or_else(|| only_side(r, solids, me, body, unit, past, far + 2.0));
    (queue, queue && (turns || unit.stood > BESIDE && beside()), side, false)
}

/// Whether cars drive across right before it. That is no reason to back off: it waits for a gap.
fn crossed(r: &Rescue, me: Entity, body: &Body, unit: &Unit) -> bool {
    let place = |d: f32| unit.go.path.sample((unit.go.s + d).min(unit.go.path.length())).0;
    let moving = |c: &&super::CarSeen| c.who != me && unit.tow.as_ref().is_none_or(|t| t.car != c.who) && c.velocity.length() >= 3.0;
    let mut near = r.cars.iter().filter(moving).filter(|c| c.plan.at.distance(flat(body.at)) < body.half.z + 16.0);
    near.any(|c| (0..6).any(|n| c.plan.holds(place(body.half.z + 0.6 + 1.8 * n as f32), 1.2)))
}

/// What keeps it from driving on, for the log.
fn held_by(r: &Rescue, solids: &Solids, me: Entity, body: &Body, unit: &Unit) -> String {
    if unit.go.backing() || unit.go.side != 0.0 {
        let what = match room(r, solids, me, body, unit) {
            (far, Some(Held::Car(c))) => format!("{:?} of {} {far:.0} m ahead at {:.0}", c.keeper, c.owner, c.plan.at),
            (far, Some(Held::Somebody { stands })) => {
                format!("somebody {far:.0} m ahead who {}", if stands { "is on foot" } else { "lies there" })
            }
            (far, Some(Held::Wall)) => format!("something solid {far:.0} m ahead"),
            (_, None) => "nothing near any more".into(),
        };
        if unit.go.side == 0.0 {
            return format!("it backs off in its own lane, before it {what}");
        }
        let side = if unit.go.side < 0.0 { "on the left" } else { "on the right" };
        return format!("it tries to get round something {side}, before it {what}");
    }
    if let Some((c, far)) = in_lane(r, me, body, unit, (0.0, body.half.z + 12.0)) {
        let what = if unit.go.queue { "a queue" } else { "a car" };
        let how = if across(unit, c, far) { " across the road" } else { "" };
        return format!("{what}: {:?} of {} {far:.0} m ahead{how}, {:.1} m/s", c.keeper, c.owner, c.velocity.length());
    }
    if let Some((c, far)) = on_our_way(r, me, body, unit, (0.0, 40.0), 30.0) {
        return format!("behind {:?} of {} {far:.0} m ahead, {:.1} m/s", c.keeper, c.owner, c.velocity.length());
    }
    if crossed(r, me, body, unit) { "cars that cross".into() } else { "something else".into() }
}

/// What the free way ends at.
enum Held<'a> {
    Car(&'a super::CarSeen),
    Somebody { stands: bool },
    Wall,
}

/// How far the way ahead is free, along the path it is about to take, and what is there.
fn room<'a>(r: &'a Rescue, solids: &Solids, me: Entity, body: &Body, unit: &Unit) -> (f32, Option<Held<'a>>) {
    room_within(r, solids, me, body, unit, (8.0 + unit.speed.abs() * 2.2).min(45.0))
}
/// The same as far as `reach`.
fn room_within<'a>(r: &'a Rescue, solids: &Solids, me: Entity, body: &Body, unit: &Unit, reach: f32) -> (f32, Option<Held<'a>>) {
    let (at, half) = (flat(body.at), body.half.z);
    let nose = crate::ahead(body.yaw);
    let around = reach + 8.0;
    let mine = |c: Entity| c == me || unit.tow.as_ref().is_some_and(|t| t.car == c);
    let cars: Vec<_> = r.cars.iter().filter(|c| !mine(c.who) && c.plan.at.distance(at) < around).collect();
    let folk: Vec<_> = r.folk.iter().filter(|f| f.car.is_none() && flat(f.at).distance(at) < around).collect();
    let mut d = half + 0.6;
    while d < reach + half {
        let (on, yaw) = unit.go.path.sample((unit.go.s + d).min(unit.go.path.length()));
        let q = (at + nose * d).lerp(on + right(yaw) * (unit.go.side + unit.go.pull(unit.go.s + d)), (d / 9.0).min(1.0));
        // Whoever drives on ahead of us leaves room.
        for c in &cars {
            if c.plan.holds(q, 1.2) {
                return (d - half + c.velocity.dot(nose).max(0.0) * 0.9, Some(Held::Car(c)));
            }
        }
        // Nor over those who lie in the road.
        let near = |f: &&&super::Folk| flat(f.at).distance(q) < 1.7;
        if let Some(first) = folk.iter().find(near) {
            let lies = |f: &super::Folk| f.dead || f.limp;
            return (d - half, Some(Held::Somebody { stands: !lies(first) && !folk.iter().filter(near).any(|f| lies(f)) }));
        }
        if solids.slide(q, 0.9, body.at.y + 0.4, body.at.y + 1.4).1.is_some() {
            return (d - half, Some(Held::Wall));
        }
        d += 1.8;
    }
    (reach, None)
}

/// The place at the kerb, near to where it cannot get on, at which others get past it best. Those who drive on in a moment shut no lane.
fn stop_here(r: &Rescue, solids: &Solids, me: Entity, body: &Body, unit: &Unit, crossing: bool) -> Option<park::Place> {
    let (path, half, at) = (&unit.go.path, unit.kind.half, flat(body.at));
    let near = r.cars.iter().filter(|c| c.who != me && c.plan.at.distance(at) < 50.0);
    let standing: Vec<park::Stands> = near.map(|c| park::Stands { car: c.plan, stays: false }).collect();
    let usable = |car: &Plan| {
        r.folk.iter().all(|f| f.car.is_some() || !car.holds(flat(f.at), 0.6))
            && solids.rect_contact(car.at, crate::ahead(car.yaw), half * 0.97, body.at.y + 0.35, body.at.y + 1.4).is_none()
    };
    let (from, to) = (ASIDE_WITHIN.0, if crossing { CROSSES_WITHIN } else { ASIDE_WITHIN.1 });
    let last = (unit.go.s + room_within(r, solids, me, body, unit, to).0 - 2.5).min(path.length());
    let lanes = r.roads.around(at, 60.0);
    let find = |well: u8| {
        let good = |car: &Plan| park::passable(car, &lanes) >= well && usable(car);
        park::find(path, (unit.go.s + from, last), half, &lanes, &r.strips, &standing, good)
    };
    // Out of a junction it looks for a good one, not for the first beyond it.
    find(2).or_else(|| find(1)).or_else(|| if crossing { None } else { find(0) })
}

/// Finds a place to stop on its path, at best `short` metres before the end.
fn stop_at(
    r: &Rescue,
    solids: &Solids,
    me: Entity,
    body: &Body,
    unit: &Unit,
    short: f32,
    places: &[(Entity, Plan)],
) -> Option<park::Place> {
    let (path, half) = (&unit.go.path, unit.kind.half);
    let end = path.end()?;
    // Not what it can no longer brake for.
    let first = unit.go.s + unit.speed * unit.speed / 9.0 + 2.0;
    let best = path.length() - short;
    let last = if unit.waits { best.max(first).min(path.length()) } else { best };
    let mine = |c: Entity| c == me || unit.tow.as_ref().is_some_and(|t| t.car == c);
    let standing = r.cars.iter().filter(|c| !mine(c.who) && c.velocity.length() < 0.5 && c.plan.at.distance(end) < FURTHER_OUT + 40.0);
    let standing = standing.map(|c| park::Stands { car: c.plan, stays: c.keeper != Keeper::Civilian || c.owner == RESCUE });
    let promised = places.iter().filter(|q| q.0 != me).map(|q| park::Stands { car: q.1, stays: true });
    let standing: Vec<park::Stands> = standing.chain(promised).collect();
    // A crew walks the rest of the way, a cable does not.
    let hooks = unit.job.filter(|_| unit.kind.need == Need::Tow && !unit.waits).map(|j| flat(j.at));
    let tows = unit.job.filter(|_| hooks.is_some()).and_then(|j| r.car(j.who));
    let usable = |car: &Plan| {
        !r.held.holds(car.at)
            && r.danger.at(car.at).is_none()
            && hooks.is_none_or(|q| car.at.distance(q) < TOWS - 1.0)
            // Not on somebody who lies or kneels there.
            && r.folk.iter().all(|f| !f.dead && !r.asked(f.who) || !car.holds(flat(f.at), 0.6))
            && solids.rect_contact(car.at, crate::ahead(car.yaw), half * 0.97, body.at.y + 0.35, body.at.y + 1.4).is_none()
            // Not where trees or parked cars leave no room to pull it out.
            && tows.is_none_or(|t| haul::winch(r, solids, car, t, Some(me), SPARE).is_some())
    };
    let lanes = r.roads.around(end, FURTHER_OUT + 20.0);
    let out = if hooks.is_some() { TOWS } else { FURTHER_OUT };
    park::find(path, (first.max(last - out), last), half, &lanes, &r.strips, &standing, usable)
}

/// What each vehicle does next, and how it drives there.
pub fn plan(
    mut commands: Commands,
    clock: Res<Clock>,
    town: Res<Town>,
    mut rescue: ResMut<Rescue>,
    mut out: Out,
    mut units: Query<(Entity, &Body, &mut Unit, &mut Vehicle, &mut Motion, &mut Pedals, &Owner)>,
) {
    let r = &mut *rescue;
    let (now, dt) = (clock.seconds, clock.dt);
    let dark = !(7.0..19.0).contains(&clock.hour);
    let parked_at = |u: &Unit| (u.duty == Duty::Go).then(|| u.park.map(|q| q.car)).flatten();
    let mut places: Vec<(Entity, Plan)> = units.iter().filter_map(|u| Some((u.0, parked_at(u.2)?))).collect();
    for (car, body, mut unit, mut vehicle, mut motion, mut pedals, owner) in &mut units {
        let unit = &mut *unit;
        let at = flat(body.at);
        let rolling = flat(body.velocity).dot(crate::ahead(body.yaw));
        if *motion == Motion::Free {
            unit.speed = rolling;
        }
        if unit.duty == Duty::Lost {
            unit.order = Order::default();
            // Whoever stole it drives it. With nobody alive at the wheel, or its own driver, it stops.
            if owner.0 == RESCUE {
                vehicle.siren = false;
                if vehicle.seats[0].is_none_or(|d| !r.alive(d) || unit.crew.contains(&d)) {
                    *pedals = Pedals { handbrake: true, ..Pedals::default() };
                }
            }
            continue;
        }
        if !unit.flees && r.threat(car, now).is_some() {
            flee(&mut commands, &mut out, r, unit, now);
        }
        let boards = if unit.flees { FLEES } else { BOARDS };
        let need = unit.kind.need;
        if let Some(job) = &mut unit.job
            && let Some(i) = r.calls.find(job.who.to_bits(), need)
        {
            job.at = i.at;
        }
        // Medics walk in where no street leads; hoses and hooks do not reach that far.
        let kerb = |to: Vec3| town.solids.car_stop(flat(to)).filter(|_| need == Need::Medic).unwrap_or(flat(to));
        let danger = unit.job.and_then(|j| r.danger.wait_for(at, flat(j.at)));
        let aboard = unit.crew.iter().filter(|c| r.alive(**c)).all(|c| r.person(*c).is_some_and(|f| f.car == Some(car)));
        let driver = vehicle.seats[0].is_some_and(|d| r.alive(d) && unit.crew.contains(&d));
        let crossing = unit.aside.is_some() && {
            let van = Plan { at, yaw: body.yaw, half: unit.kind.half };
            park::crossing(&van, &r.roads.around(at, 12.0))
        };
        if crossing && !unit.crosses && unit.aside.is_some_and(|since| now - since > 0.5) {
            // It backs off from whatever it is stuck behind, but not into the junction.
            unit.go.backed();
        }
        unit.crosses |= crossing;
        match unit.duty {
            Duty::Go => {
                if !aboard && now - unit.since > BOARDS {
                    // Somebody cannot get back: on without them, if there is a driver.
                    unit.crew.retain(|c| r.person(*c).is_some_and(|f| f.car == Some(car)));
                }
                let gone = unit.job.is_none_or(|j| r.calls.find(j.who.to_bits(), need).is_none());
                unit.waits = danger.is_some();
                unit.aside = unit.aside.filter(|_| !unit.waits);
                let time = if unit.waits && unit.parked() { &mut unit.watch.waited } else { &mut unit.watch.driven };
                *time += dt;
                if gone || unit.watch.over() {
                    let why = if gone { "what it was sent for is gone" } else { "it takes too long" };
                    info!("{now:.1} {} turns back at {at:.0}: {why}", unit.kind.model);
                    leave(r, unit, now);
                } else if let Some(job) = unit.job
                    && !unit.waits
                {
                    let far = at.distance(kerb(job.at));
                    // The truck has to stand beside what it takes along.
                    let (near, on_foot) = if need == Need::Tow { (TOWS, TOWS) } else { (ARRIVE, AT_BEST) };
                    // At its place at the kerb; or as near as it gets.
                    let ended =
                        unit.go.path.length() > 0.0 && unit.go.left() < 4.0 + if unit.beyond { TO_ITS_END } else { unit.kind.short };
                    let there = match unit.park {
                        Some(_) => unit.parked() && far < on_foot,
                        None => ended && far < near,
                    };
                    let short_of_it =
                        need == Need::Tow && !unit.beyond && unit.go.path.end().is_some_and(|q| q.distance(flat(job.at)) > TOWS - 0.5);
                    let stays = unit.go.better_on_foot() || unit.go.queued > QUEUES;
                    // Medics run further; but whoever has to come along lies on a stretcher, and that is not pushed so far.
                    let afar = need == Need::Medic
                        && at.distance(flat(job.at)) < RUNS
                        && r.person(job.who).is_some_and(|f| f.role != Role::Criminal)
                        && (unit.go.better_on_foot() || unit.go.queued > LONG_QUEUE);
                    let stuck = unit.go.tried() && far < near || stays && far < on_foot || afar;
                    // The truck has only got there when it can pull from where it stands.
                    let stands = unit.speed.abs() < 0.8 && aboard;
                    let truck = Plan { at, yaw: body.yaw, half: unit.kind.half };
                    let pulls = need != Need::Tow || !(stands && (there || stuck)) || haul::pulls(r, &town.solids, car, &truck, job.who);
                    let (there, stuck) = (there && pulls, stuck && pulls);
                    let no_room = !pulls && (ended || unit.parked()) || unit.beyond && ended && far >= near;
                    // It has tried to get to the kerb: it is there, nobody finds a place, or that takes too long.
                    let time = if unit.crosses { CROSSES } else { ASIDE };
                    let tried = unit.aside.is_some_and(|since| {
                        let nowhere = unit.park.is_none() && !unit.go.backing() && unit.park_at > since;
                        unit.parked() || !crossing && (nowhere || unit.go.tried()) || now - since > time
                    });
                    if unit.speed.abs() < 0.8 && aboard && (tried || unit.aside.is_none() && (there || stuck && need != Need::Medic)) {
                        unit.go.fresh();
                        unit.on_foot = unit.aside.take().is_some();
                        unit.set(Duty::Work, now);
                    } else if unit.aside.is_some() {
                        // On its way there.
                    } else if unit.speed.abs() < 0.8 && stuck && aboard {
                        let why = held_by(r, &town.solids, car, body, unit);
                        info!("{now:.1} {} gets no further at {at:.0}, {far:.0} m from there, and pulls over: {why}", unit.kind.model);
                        unit.go.give_up();
                        (unit.aside, unit.crosses, unit.park, unit.park_at) = (Some(now), false, None, now);
                    } else if short_of_it && ended && unit.speed.abs() < 0.8 {
                        info!("{now:.1} no street leads near enough to the car at {:.0} for the tow truck", flat(job.at));
                        r.calls.give_up_for_good(job.who.to_bits(), need);
                        leave(r, unit, now);
                    } else if no_room && stands {
                        let on = if unit.beyond { "gives up on" } else { "drives on to the other side of" };
                        info!("{now:.1} the tow truck at {at:.0} finds no room to pull and {on} the car at {:.0}", flat(job.at));
                        if unit.beyond {
                            leave(r, unit, now);
                        } else {
                            unit.goes_beyond();
                        }
                    } else if unit.go.hopeless() && unit.watch.driven > GIVES_UP {
                        leave(r, unit, now);
                    } else if unit.go.hopeless() && !unit.go.backing() {
                        let why = held_by(r, &town.solids, car, body, unit);
                        info!("{now:.1} {} is stuck at {at:.0}, {far:.0} m from there, and looks for another way: {why}", unit.kind.model);
                        if unit.shut.len() == PLACES {
                            unit.shut.remove(0);
                        }
                        // It has backed off from there.
                        unit.shut.push(at + crate::ahead(body.yaw) * (body.half.z + 12.0));
                        unit.go.set(Path::default());
                        unit.go.fresh();
                    }
                }
            }
            Duty::Work => {
                unit.watch.worked += dt;
                // Somebody on the stretcher is brought in first.
                let holds = matches!(&unit.work, Work::Care(c) if c.holds());
                let over = unit.watch.over();
                if (danger.is_some() || r.danger.at(at).is_some()) && !holds || over {
                    if danger.is_some() && !over {
                        out.says(crew_name(need), "Shots! Back, everybody back!");
                    }
                    drop_work(&mut commands, &mut out, r, unit);
                    unit.set(Duty::Pack, now);
                }
            }
            Duty::Pack => {
                // Whoever still walks back from such a place is waited for.
                let far = |p: Vec2| p.distance(at) > LONG_WAY || town.solids.car_stop(p).is_some();
                let walks = |c: &Entity| r.person(*c).is_some_and(|f| !f.dead && f.car != Some(car) && far(flat(f.at)));
                if !unit.flees && unit.crew.iter().any(walks) && unit.watch.walks(dt) {
                    unit.since = now;
                }
                let waited = now - unit.since;
                if aboard && driver || waited > boards && driver {
                    let more = unit.job.is_some() && !unit.watch.over();
                    unit.crew.retain(|c| r.person(*c).is_some_and(|f| f.car == Some(car)));
                    if more {
                        unit.set(Duty::Go, now);
                    } else {
                        leave(r, unit, now);
                    }
                    (unit.park, unit.planned_at) = (None, 0.0);
                    unit.go.set(Path::default());
                } else if waited > 2.0 * BOARDS {
                    // Nobody comes back to the wheel.
                    lose(&mut commands, &mut out, r, unit, now);
                    continue;
                }
            }
            Duty::Leave | Duty::Lost => {}
        }

        let out_there = matches!(unit.duty, Duty::Work | Duty::Pack);
        vehicle.siren = unit.duty == Duty::Go && !(unit.waits && unit.parked()) || unit.duty == Duty::Work && now - unit.since < 4.0;
        vehicle.lights = dark || unit.duty != Duty::Leave;
        vehicle.blinker = if out_there || unit.waits && unit.parked() { 2 } else { 0 };
        if vehicle.siren && unit.duty == Duty::Go && now >= unit.noise_at {
            unit.noise_at = now + 1.0;
            out.alarm.write(Alarm { at: body.at, kind: AlarmKind::Siren, by: Some(car), reach: SIREN_REACH });
        }
        if out_there || !driver || !(aboard || now - unit.since > boards) {
            unit.order = Order::default();
            *pedals = Pedals { handbrake: true, ..Pedals::default() };
            let stands = unit.speed.abs() < 0.3 && flat(body.velocity).length() < 0.3;
            // Nobody at the wheel: for the others it is an empty car, not one with a driver.
            let want = if out_there { Motion::Still } else { Motion::Guided };
            if stands && *motion != want && *motion != Motion::Still {
                (*motion, unit.speed) = (want, 0.0);
            }
            continue;
        }

        // On the road.
        let (pace, short) = if unit.duty == Duty::Go
            && let Some(job) = unit.job
        {
            let goal = danger.unwrap_or(kerb(job.at));
            let moved = unit.goal.distance(goal) > 6.0 || unit.go.path.length() == 0.0;
            let stays = unit.waits && unit.parked() && r.danger.at(at).is_none();
            if moved && !stays && unit.aside.is_none() && now - unit.planned_at > REPLAN && !unit.go.backing() {
                (unit.goal, unit.planned_at) = (goal, now + (unit.number % 5) as f64 * 0.05);
                let way = if unit.beyond {
                    r.roads.way_beyond(at, body.yaw, goal, &unit.shut, BEYOND)
                } else {
                    r.roads.way_past(at, body.yaw, goal, &unit.shut)
                };
                if let Some(way) = way {
                    unit.go.set(way);
                    unit.park = None;
                }
            }
            let beside = unit.go.path.end().map_or(0.0, |q| q.distance(goal));
            let short = match (unit.waits, unit.beyond) {
                (true, _) => 1.0,
                (_, true) => TO_ITS_END,
                _ => (unit.kind.short - beside * 0.5).max(3.0),
            };
            let taken = |q: &park::Place| {
                r.cars.iter().any(|c| c.who != car && c.velocity.length() < 0.3 && park::meets(&q.car, &c.plan, 0.3, 0.3))
            };
            unit.park = unit.park.filter(|q| unit.parked() || !taken(q));
            let aside = unit.aside.is_some();
            if unit.park.is_none() && now >= unit.park_at && unit.go.path.length() > 0.0 && !(aside && unit.go.backing()) {
                unit.park_at = now + PARK_AGAIN;
                unit.park = if aside {
                    let place = stop_here(r, &town.solids, car, body, unit, crossing);
                    if place.is_some() && crossing {
                        // What it tried in the junction does not count beyond it.
                        unit.go.fresh();
                    }
                    place
                } else {
                    stop_at(r, &town.solids, car, body, unit, short, &places)
                };
            }
            places.retain(|q| q.0 != car);
            places.extend(unit.park.map(|q| (car, q.car)));
            unit.go.kerb = unit.park.map(|q| (q.s, q.side));
            let pace = if aside { ASIDE_PACE } else { unit.kind.pace };
            (pace, unit.park.map_or(short, |q| unit.go.path.length() - q.s))
        } else {
            (unit.park, unit.go.kerb) = (None, None);
            if unit.go.left() < 20.0 && now - unit.planned_at > REPLAN {
                unit.planned_at = now;
                let mut dice = r.dice;
                if let Some(way) = r.roads.wander(at, body.yaw, 300.0, |n| dice.roll() as usize % n) {
                    unit.go.set(way);
                }
                r.dice = dice;
            }
            (
                if unit.tow.is_some() {
                    HOME * 0.7
                } else if unit.flees {
                    unit.kind.pace
                } else {
                    HOME
                },
                0.0,
            )
        };
        if vehicle.siren
            && unit.go.side == 0.0
            && !unit.go.backing()
            && unit.aside.is_none()
            && let Some((far, side)) = pulled_over(r, &town.solids, car, body, unit)
        {
            unit.go.overtake(far, side);
        }
        if unit.go.side != 0.0 && unit.go.tried() && !unit.go.backing() && goes_back(r, &town.solids, car, body, unit) {
            unit.go.side = 0.0;
        }
        // One it gives room to it minds until that is gone, also while it backs off and rolls.
        let slow = unit.duty == Duty::Go && unit.aside.is_none() && (unit.speed.abs() < 0.8 || unit.go.gives) && unit.go.side == 0.0;
        if !unit.go.backing() || !slow {
            (unit.go.queue, unit.go.gives, unit.go.open, unit.go.own) =
                if slow { stands_behind(r, &town.solids, car, body, unit) } else { (false, false, 0.0, false) };
            // It is stuck beside something: the next try goes to its own lane or to the other side, if that is free.
            if unit.duty == Duty::Go && unit.speed.abs() < 0.8 && unit.go.side != 0.0 && !unit.go.backing() {
                let until = room(r, &town.solids, car, body, unit).0 + body.half.z + 4.0;
                unit.go.open = only_side(r, &town.solids, car, body, unit, car, until);
                unit.go.own = own_lane(r, &town.solids, car, body, unit);
            }
        }
        if unit.go.side != 0.0 && in_lane(r, car, body, unit, (-6.0, 18.0)).is_some() {
            unit.go.stay_beside();
        }
        let free = room(r, &town.solids, car, body, unit).0;
        // Without a place at the kerb it does not drive on either, unless it is in a junction.
        let lost = unit.aside.is_some() && unit.park.is_none() && !unit.go.backing() && !crossing;
        let stands = (unit.parked() || lost) && unit.duty == Duty::Go;
        unit.order = if stands { Order::default() } else { unit.go.steer(at, body.yaw, unit.speed, pace, short, free, dt) };
        if unit.duty == Duty::Go && !stands && !unit.waits {
            let was = unit.stood;
            unit.stood = if unit.speed.abs() > 4.0 { 0.0 } else { was + if unit.speed.abs() < 0.8 { dt } else { 0.0 } };
            if (unit.stood / STOOD).floor() > (was / STOOD).floor() {
                let far = unit.job.map_or(0.0, |j| at.distance(flat(j.at)));
                let why = held_by(r, &town.solids, car, body, unit);
                info!("{now:.1} {} has stood {:.0} s at {at:.0}, {far:.0} m from there: {why}", unit.kind.model, unit.stood);
            }
            unit.leg = (unit.leg.0 + dt, unit.leg.1 + unit.speed.abs() * dt);
            if unit.leg.0 >= LEG.0 {
                if unit.leg.1 < LEG.1 && unit.stood < STOOD {
                    let why = held_by(r, &town.solids, car, body, unit);
                    info!("{now:.1} {} got on only {:.0} m in {:.0} s, to {at:.0}: {why}", unit.kind.model, unit.leg.1, unit.leg.0);
                }
                unit.leg = (0.0, 0.0);
            }
        }
        if unit.go.backing() && (unit.tow.is_some() || blocked(r, &town.solids, car, body)) {
            unit.order.speed = 0.0;
            if unit.aside.is_some() {
                unit.go.backed();
            }
        }
        match *motion {
            Motion::Still => (*motion, unit.speed) = (Motion::Guided, 0.0),
            Motion::Free => {
                if unit.free_since == f64::NEG_INFINITY {
                    // A hard knock did it.
                    unit.free_since = now;
                }
                let sideways = flat(body.velocity).dot(right(body.yaw)).abs();
                if now - unit.free_since > 2.0 && sideways < 0.8 {
                    (*motion, unit.free_since) = (Motion::Guided, f64::NEG_INFINITY);
                }
            }
            Motion::Guided => {}
        }
        *pedals = if *motion == Motion::Free {
            let (drive, steer) = drive::pedals(unit.order, unit.speed);
            Pedals { drive, steer, handbrake: false }
        } else {
            Pedals::default()
        };
    }
}

/// Whether something stands or lies right behind the vehicle.
fn blocked(r: &Rescue, solids: &Solids, me: Entity, body: &Body) -> bool {
    let q = flat(body.at) - crate::ahead(body.yaw) * (body.half.z + 1.0);
    r.cars.iter().any(|c| c.who != me && c.plan.holds(q, 0.9))
        || r.folk.iter().any(|f| f.car.is_none() && flat(f.at).distance(q) < 1.6)
        || solids.slide(q, 0.8, body.at.y + 0.4, body.at.y + 1.4).1.is_some()
}

/// Moves the vehicles that follow their path, and what they tow.
pub fn roll(
    clock: Res<Clock>,
    town: Res<Town>,
    mut units: Query<(&mut Body, &mut Unit, &Motion)>,
    mut towed: Query<(&mut Body, &mut Motion), Without<Unit>>,
    mut cables: Query<&mut Bar>,
) {
    let dt = clock.dt;
    if dt <= 0.0 {
        return;
    }
    for (mut body, mut unit, motion) in &mut units {
        let unit = &mut *unit;
        if *motion == Motion::Guided {
            step(&town.solids, &mut body, unit, dt);
        }
        let Some(tow) = &mut unit.tow else { continue };
        let Ok((mut car, mut how)) = towed.get_mut(tow.car) else { continue };
        if *how != Motion::Guided {
            *how = Motion::Guided;
        }
        let truck = Plan { at: flat(body.at), yaw: body.yaw, half: Vec2::new(body.half.x, body.half.z) };
        let was = Plan { at: flat(car.at), yaw: car.yaw, half: Vec2::new(car.half.x, car.half.z) };
        let now = if tow.settled {
            trailer::follow(&was, trailer::hook(&truck), tow.nose())
        } else if tow.held {
            was
        } else if !tow.winch.way.is_empty() {
            tow.end = tow.winch.step(tow.end, trailer::WINCH * dt);
            trailer::follow(&was, tow.end, tow.winch.nose)
        } else {
            let (now, there) = trailer::settle(&was, &truck, tow.nose(), dt);
            tow.settled = there;
            now
        };
        let v = (now.at - was.at) / dt;
        let velocity = Vec3::new(v.x, 0.0, v.y);
        // It may have arrived and still have to turn.
        let turns = crate::wrap(now.yaw - car.yaw).abs() > 1e-5;
        if car.velocity != velocity || velocity != Vec3::ZERO || turns {
            car.velocity = velocity;
            car.at = super::upon(&town.solids, now.at, car.at.y);
            car.yaw = now.yaw;
        }
        if let Ok(mut cable) = cables.get_mut(tow.cable) {
            // From the tip of the crane to the nearer end, and to the hook once it hangs there.
            let [tip, to] = haul::cable(body.at, &truck, &now, car.at.y, tow.settled.then(|| tow.nose()));
            if (cable.from, cable.to) != (tip, to) {
                (cable.from, cable.to) = (tip, to);
            }
        }
    }
}

/// One step of a vehicle on its path.
fn step(solids: &Solids, body: &mut Mut<Body>, unit: &mut Unit, dt: f32) {
    if unit.speed == 0.0 && unit.order.speed == 0.0 {
        if body.velocity != Vec3::ZERO {
            body.velocity = Vec3::ZERO;
        }
        return;
    }
    let from = flat(body.at);
    let (at, yaw, speed) = drive::roll(from, body.yaw, unit.speed, unit.order, dt);
    let kept = solids.keep_wheels(at, body.half.z);
    let edge = kept.distance(from) < 0.3 * at.distance(from);
    let at = kept;
    let half = Vec2::new(body.half.x, body.half.z) * 0.95;
    let touch = |at: Vec2, yaw: f32| solids.rect_contact(at, crate::ahead(yaw), half, body.at.y + 0.35, body.at.y + 1.4);
    let deeper = |depth: f32| touch(from, body.yaw).is_none_or(|h| h.depth < depth - 1e-3);
    let wall = touch(at, yaw).filter(|hit| (at - from).dot(hit.normal) < 0.0 || deeper(hit.depth));
    if let Some(push) = wall.map(|hit| hit.normal * hit.depth.min(0.1)).or(edge.then_some(Vec2::ZERO)) {
        // Into a wall, or the tail swings against a post: stand, push clear of it, and try another way.
        let clear = from + push;
        (body.at.x, body.at.z, body.velocity) = (clear.x, clear.y, Vec3::ZERO);
        unit.speed = 0.0;
        if !unit.go.backing() {
            unit.go.pass();
        }
        return;
    }
    unit.speed = speed;
    let y = solids.ground(at, body.at.y + 0.6, 0.0);
    let v = (at - from) / dt;
    body.velocity = Vec3::new(v.x, 0.0, v.y);
    body.at = Vec3::new(at.x, y, at.y);
    body.yaw = yaw;
}
