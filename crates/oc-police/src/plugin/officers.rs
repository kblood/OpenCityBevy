//! Officers on foot: warn, chase, take cover, shoot, cuff, search, and get back into the car.

use super::{Arrest, Aside, CarSeen, Cop, Duty, Mark, Out, Police, Unit, boats::Aboard, doors, junction, line, storeys, talk};
use crate::{
    Plan, ahead,
    course::Stage,
    crimes::Offence,
    fire, flat, force, hide, nav,
    officer::{self, Cuffs, Sense, Struggle},
    perch::{self, CLIMBS, SCENE, Step, UP},
    places::REACH,
    right,
    sight::glance,
    wanted::OFFICER_CALL,
    wants::{AtDoor, Cuffed, HoldDoor, Kneels, PlayerHeld, station},
    wrap, yaw_of,
};
use bevy::prelude::*;
use oc_city::collide::World as Solids;
use oc_contract::{
    Act, Action, Attack, Body, Clock, Cue, Dead, Focus, GetIn, GetOut, GiveWeapon, Player, Pressed, Prompt, Role, Seated, Setback,
    Teleport, Town, Walk,
};

/// Ways that may be searched in one frame, for all officers together.
const PLANS: u32 = 2;
/// Seconds between two shouts of the whole force.
const SHOUT_GAP: f64 = 1.5;
/// To somebody who gave up where nobody gets at them.
const COME_DOWN: &str = "Come down slowly! Hands where I can see them!";
const COVER_REACH: f32 = 14.0;
const DOOR: f32 = 1.84;
/// Officers at a roadblock stay behind it until the suspect is this near, or slow and near.
const POST: (f32, f32, f32) = (22.0, 45.0, 4.0);
/// The gun, and the chest it is aimed at, over the feet.
const GUN: f32 = 1.4;
const CHEST: f32 = 1.2;
/// Seconds until an officer without a clear line looks for one again, and until they give up a place they do not get to.
const LOOK_AGAIN: f64 = 0.7;
const ASIDE: f64 = 3.0;
/// They look for a new place once the suspect is this far from where they were.
const MOVED: f32 = 8.0;
/// Officers this near go to the place where the suspect was seen to hide.
const SEEKS: f32 = 60.0;
/// Below somebody out of reach: they stand back between these, best at the last, and this far from each other.
const RING: (f32, f32, f32) = (3.5, 6.0, 4.5);
const ABREAST: f32 = 2.0;
/// So many go right up to somebody they arrest. The others stop this near, and step back when they are nearer than the second.
const HANDS_ON: usize = 2;
const CROWD: (f32, f32) = (3.5, 2.4);
/// Officers who stand leave each other and the dog this much room.
const ROOM: f32 = 1.5;
/// No second try with the cuffs for this long after one failed.
const REGRAB: f64 = 3.0;
/// After the hospital or the station, before the police say or offer anything again.
const QUIET: f64 = 3.0;
/// So far away the player hears what officers call to somebody else.
const EARSHOT: f32 = 30.0;
/// So far from a car on fire they still call to whoever sits in it.
const CALLS: f32 = 14.0;
/// Seconds without an answer to `Cuffed` before the police finish it themselves.
pub const ALONE: f64 = 10.0;

/// Whom an officer is after, as they see it.
struct Target {
    who: Entity,
    at: Vec3,
    velocity: Vec2,
    car: Option<Plan>,
    /// The same car, boat or aircraft.
    ride: Option<Entity>,
    sees: bool,
    armed: bool,
    aiming: bool,
    fighting: bool,
    gave_up: bool,
    stars: u8,
    hostile: bool,
}

/// Whoever is down behind a door is drawn so, and a bullet finds them there.
pub fn crouch(mut commands: Commands, mut cops: Query<(Entity, &Body, &mut Cop, Has<Dead>, Has<AtDoor>)>) {
    for (who, body, mut cop, dead, had) in &mut cops {
        let there = !dead && cop.behind.is_some_and(|b| b.there(flat(body.at)));
        if there && !had {
            commands.entity(who).try_insert(AtDoor);
        } else if had && !there {
            commands.entity(who).try_remove::<AtDoor>();
        }
        let low = cop.ducks && !dead;
        if low != cop.low {
            cop.low = low;
            if low {
                commands.entity(who).try_insert(Kneels);
            } else {
                commands.entity(who).try_remove::<Kneels>();
            }
        }
    }
}

/// Cars that stand, or nearly: whoever walks goes round them.
pub fn outlines(cars: &[CarSeen]) -> Vec<Plan> {
    cars.iter().filter(|c| c.velocity.length() < 3.0).map(|c| c.plan).collect()
}

pub fn act(
    clock: Res<Clock>,
    town: Res<Town>,
    mut police: ResMut<Police>,
    mut out: Out,
    units: Query<&Unit>,
    // In a boat there is only their seat.
    mut cops: Query<
        (Entity, &Body, &mut Cop, &mut Walk, &mut Act, Option<&Seated>, Has<oc_contract::PaidOff>),
        (Without<Dead>, Without<Aboard>),
    >,
    mut fallen: Query<&mut Walk, (With<Cop>, With<Dead>)>,
) {
    fallen.iter_mut().for_each(|mut walk| *walk = Walk::default());
    let p = &mut *police;
    let (now, dt) = (clock.seconds, clock.dt);
    let stars = p.level.stars();
    let mut plans = PLANS;
    p.asides = cops.iter().filter_map(|c| Some((c.0, c.2.aside?.to))).collect();
    let outlines = outlines(&p.cars);
    seekers(
        p,
        cops.iter().filter(|c| c.5.is_none() && now >= c.2.down_until && c.2.post.is_none()).map(|c| (c.2, flat(c.1.at))),
        &units,
        now,
    );
    perched(p, &mut out, cops.iter().filter(|c| c.5.is_none() && now >= c.2.down_until).map(|c| (c.0, c.1.at)).collect(), now);
    for (me, body, mut cop, mut walk, mut act, seated, paid) in &mut cops {
        let cop = &mut *cop;
        let at = flat(body.at);
        let unit = units.get(cop.unit).ok();
        let duty = unit.map_or(Duty::Lost, |u| u.duty);
        // One of them drives the car out of a junction, unless they are busy with the suspect.
        let moves = unit.is_some_and(|u| {
            let first = u.stand.leaves.is_some() && u.crew.iter().find(|c| p.alive(**c)) == Some(&me);
            first && !junction::fights(p, duty, at, junction::BUSY, now) && !p.contact(me)
        });
        let outside = unit.is_none_or(|u| u.out) && !moves || duty == Duty::Lost;
        *walk = Walk::default();
        cop.ducks = false;
        let on_foot = |who: &Entity| p.person(*who).is_some_and(|f| !f.dead && f.car.is_none());
        cop.paired = unit.is_some_and(|u| u.crew.iter().any(|c| *c != me && on_foot(c)));
        let wants = if stars >= 3 && cop.number.is_multiple_of(2) { "shotgun" } else { "pistol" };
        if cop.weapon != wants && (cop.weapon.is_empty() || wants == "shotgun") {
            cop.weapon = wants;
            out.give.write(GiveWeapon { who: me, weapon: wants.into(), rounds: 240 });
        }
        if let Some(seated) = seated {
            if outside && now >= cop.ask_at {
                // One after the other.
                cop.ask_at = now + 0.8 + 0.4 * cop.seat as f64;
                if unit.is_none_or(|u| now - u.since > 0.35 * cop.seat as f64) || seated.car != cop.unit {
                    out.get_out.write(GetOut { who: me, dive: false });
                    cop.brain = officer::Brain::default();
                }
            }
            continue;
        }
        if now < cop.down_until {
            *act = Act::Flinch;
            continue;
        }
        if p.arrest.is_some_and(|a| a.by == me) {
            // Busy with the cuffs; `cuff` watches over it.
            *act = Act::Talk;
            walk.face = p.mark.as_ref().map(|m| yaw_of(flat(m.at) - at));
            continue;
        }
        if p.busted.is_some() && !matches!(duty, Duty::Case(_)) {
            *act = Act::Move;
            walk.face = p.mark.as_ref().map(|m| yaw_of(flat(m.at) - at));
            continue;
        }
        if let Some(to) = from_fire(p, &town.solids, &outlines, body) {
            *act = Act::Move;
            (cop.aside, cop.goal) = (None, None);
            go(&town.solids, &outlines, body, cop, &mut walk, to, officer::RUN, now, dt, &mut plans);
            // Whoever is in it is not left to burn without a word.
            let theirs = p.mark.as_ref().and_then(|m| p.car(m.car?)).is_some_and(|c| c.burns && c.plan.at.distance(at) < CALLS);
            if stars > 0 && theirs && now >= p.next_shout {
                p.next_shout = now + SHOUT_GAP;
                out.order(officer::BURNS);
            }
            continue;
        }
        if !moves && p.engaged(me) {
            // `course::step` says what they do.
            continue;
        }
        // Who still gets in goes on to their corner, or the door would not shut.
        if let Some(door) = p.storeys.shut_in(body.at).filter(|_| cop.lift.is_none()) {
            *act = Act::Move;
            walk.face = Some(yaw_of(door - at));
            continue;
        }
        if let Some(rides) = cop.lift {
            *act = Act::Move;
            (cop.aside, cop.goal, cop.behind) = (None, None, None);
            storeys::walk(&p.storeys, rides, &town.solids, &outlines, body, cop, &mut walk, now, dt, &mut plans);
            continue;
        }
        if !outside {
            *act = Act::Move;
            board(p, &town.solids, &outlines, me, body, cop, &mut walk, &mut out, now, dt, &mut plans, unit);
            continue;
        }
        if paid && stars == 0 {
            // Paid off: no chase for what was done before. Without a car to go back to, they walk off, away from the player.
            *act = Act::Move;
            (cop.aside, cop.goal) = (None, None);
            if let Some(spot) = p.mark.as_ref().map(|m| flat(m.at))
                && let Some(to) = force::make_way(
                    &p.fronts,
                    at,
                    spot,
                    |q| nav::stands(&town.solids, body.at.y, q, &outlines),
                    |q| nav::clear(&town.solids, body.at, q, &outlines),
                )
                && go(&town.solids, &outlines, body, cop, &mut walk, to, officer::RUN, now, dt, &mut plans)
            {
                *walk = Walk { face: Some(yaw_of(spot - at)), ..Walk::default() };
            }
            continue;
        }
        if duty == Duty::Stop {
            *act = Act::Move;
            talk_at_window(p, &town.solids, &outlines, me, body, cop, &mut walk, &mut act, now, dt, &mut plans, unit);
            continue;
        }
        // Whoever has no car to leave in gets out of the soldiers' line of fire on foot.
        if matches!(duty, Duty::Lost | Duty::Block)
            && let Some(spot) = p.mark.as_ref().map(|m| flat(m.at))
            && let Some(to) = force::make_way(
                &p.fronts,
                at,
                spot,
                |q| nav::stands(&town.solids, body.at.y, q, &outlines),
                |q| nav::clear(&town.solids, body.at, q, &outlines),
            )
        {
            *act = Act::Move;
            (cop.aside, cop.goal) = (None, None);
            if go(&town.solids, &outlines, body, cop, &mut walk, to, officer::RUN, now, dt, &mut plans) {
                *walk = Walk { face: Some(yaw_of(spot - at)), ..Walk::default() };
            }
            continue;
        }
        if let Duty::Case(who) = duty
            && stars == 0
            && let Some(case) = p.cases.iter().find(|c| c.who == who)
            && case.course.as_ref().map_or(!case.deed.crime(), |c| c.stage != Stage::Fight)
        {
            // Others have it in hand.
            *act = Act::Move;
            walk.face = Some(yaw_of(flat(case.at) - at));
            continue;
        }
        let target = match duty {
            Duty::Case(who) if stars == 0 => criminal(p, &town.solids, body, who, now),
            _ => suspect(p, cop, now),
        };
        let Some(t) = target else {
            *act = Act::Move;
            search(p, &town.solids, &outlines, body, cop, &mut walk, now, dt, &mut plans, unit);
            continue;
        };
        engage(p, &town.solids, &outlines, me, body, cop, &mut walk, &mut act, &mut out, now, dt, &mut plans, &t);
    }
}

/// Where to run from a car that burns near by: straight away from it, or as nearly so as there is a way.
pub fn from_fire(p: &Police, solids: &Solids, cars: &[Plan], body: &Body) -> Option<Vec2> {
    let at = flat(body.at);
    let fire = p.cars.iter().filter(|c| c.burns && c.plan.at.distance(at) < officer::FIRE_RANGE).map(|c| c.plan.at);
    let fire = fire.min_by(|a, b| a.distance_squared(at).total_cmp(&b.distance_squared(at)))?;
    let away = yaw_of((at - fire).normalize_or(Vec2::Y));
    let to = |turn: f32| at + ahead(away + turn) * (officer::FIRE_RANGE + 2.0 - at.distance(fire)).max(3.0);
    let open = |q: &Vec2| nav::stands(solids, body.at.y, *q, cars) && nav::clear(solids, body.at, *q, cars);
    Some([0.0, 0.5, -0.5, 1.0, -1.0, 1.5, -1.5].map(to).into_iter().find(open).unwrap_or(to(0.0)))
}

/// One officer goes to the window of the driver they stopped, or to the driver, and the other waits behind that car at the kerb.
fn talk_at_window(
    p: &mut Police,
    solids: &Solids,
    cars: &[Plan],
    me: Entity,
    body: &Body,
    cop: &mut Cop,
    walk: &mut Walk,
    act: &mut Act,
    now: f64,
    dt: f32,
    plans: &mut u32,
    unit: Option<&Unit>,
) {
    let (Some(mark), Some(unit)) = (p.mark.as_ref(), unit) else { return };
    let at = flat(body.at);
    let driver = flat(mark.at);
    let speaks = unit.crew.iter().find(|c| p.alive(**c)) == Some(&me);
    let car = mark.car.and_then(|c| p.car(c)).map(|c| c.plan);
    let to = match car {
        Some(car) => {
            let beside = |side: f32, along: f32| car.at + right(car.yaw) * side * (car.half.x + 0.7) + ahead(car.yaw) * along;
            // The driver sits on the left; where that is walled in, they come from the other side.
            let places = if speaks { [beside(-1.0, 0.3), beside(1.0, 0.3)] } else { [1.0, -1.0].map(|s| beside(s, -car.half.y)) };
            places.into_iter().find(|q| nav::stands(solids, body.at.y, *q, cars)).unwrap_or(places[0])
        }
        None => driver + (at - driver).normalize_or(Vec2::Y) * if speaks { 1.3 } else { 3.0 },
    };
    let there = at.distance(to) < 1.0;
    if !there {
        go(solids, cars, body, cop, walk, to, officer::DRAWN_WALK, now, dt, plans);
        return;
    }
    walk.face = Some(yaw_of(car.map_or(driver, |c| c.at) - at));
    if speaks {
        *act = Act::Talk;
        p.stops.met = true;
    }
}

/// The two nearest of the officers on foot who are after the player go where somebody saw the player hide.
fn seekers<'a>(p: &mut Police, on_foot: impl Iterator<Item = (&'a Cop, Vec2)>, units: &Query<&Unit>, now: f64) {
    p.hiding.seekers = [0; 2];
    let Some(spot) = p.hiding.spot(p.level.last_known(), now) else { return };
    // Whoever has no car any more is after the player too.
    let free = |unit: Entity| units.get(unit).ok().is_none_or(|u| u.duty == Duty::Lost || u.duty == Duty::Respond && u.out);
    let far = on_foot.filter(|(cop, _)| free(cop.unit)).map(|(cop, at)| (at.distance(flat(spot.at)), cop.number));
    let mut near: Vec<(f32, u32)> = far.filter(|c| c.0 < SEEKS).collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (seeker, (_, number)) in p.hiding.seekers.iter_mut().zip(near) {
        *seeker = number;
    }
}

/// Goes to that place, in at the door if it is in a house, and looks round there.
fn seek(
    hiding: &mut hide::Hiding,
    spot: &hide::Spot,
    solids: &Solids,
    cars: &[Plan],
    body: &Body,
    cop: &mut Cop,
    walk: &mut Walk,
    now: f64,
    dt: f32,
    plans: &mut u32,
) {
    let (at, place) = (flat(body.at), flat(spot.at));
    // What they looked for before does not matter any more.
    cop.goal = None;
    let inside = spot.house.filter(|h| h.holds(at));
    let near = at.distance(place) < hide::THERE && (spot.house.is_none() || inside.is_some());
    hiding.reached |= near;
    let to = match inside.filter(|_| hiding.reached).map(|h| h.corner(cop.number, now)) {
        Some(corner) if nav::stands(solids, body.at.y, corner, cars) => corner,
        // There is something in that corner.
        Some(_) => at,
        None if near => at,
        None => hide::way_in(at, spot, |q| nav::clear(solids, body.at, q, cars)),
    };
    let speed = if inside.is_some() { officer::SEARCH_WALK } else { officer::RUN };
    if go(solids, cars, body, cop, walk, to, speed, now, dt, plans) {
        *walk = Walk { face: Some(glance(body.yaw, now, cop.number)), ..Walk::default() };
    }
}

/// What the officers on foot in `near` do about a suspect who stands out of their reach. Whoever is armed is met as always.
fn perched(p: &mut Police, out: &mut Out, mut near: Vec<(Entity, Vec3)>, now: f64) {
    if p.level.stars() > 0 && !p.level.identified() {
        // Out of sight for a moment.
        return;
    }
    let calm = p.level.stars() > 0 && p.arrest.is_none() && p.busted.is_none() && now >= p.quiet_until && now - p.shot_at > 3.0;
    let stands = |m: &&Mark| calm && !m.dead && m.car.is_none() && (!m.armed || m.gave_up) && !m.flies && !m.swims && !m.dives;
    let mark = p.mark.as_ref().filter(stands).filter(|m| !force::embattled(&p.fronts, flat(m.at))).map(|m| (m.at, m.gave_up));
    let far = |c: &(Entity, Vec3)| mark.map_or(f32::INFINITY, |m| flat(m.0).distance(flat(c.1)));
    near.retain(|c| far(c) < SCENE);
    // Where a lift goes nobody is out of reach.
    let up = mark.filter(|_| p.storeys.wants.is_none_or(|w| w.1 == 0)).and_then(|(at, _)| {
        let high = near.iter().map(|c| at.y - c.1.y).min_by(f32::total_cmp)?;
        (high > UP).then_some((flat(at), high))
    });
    let help = p.perch.step(up, mark.is_some_and(|m| m.1), now);
    let climbs = p.perch.now() == Step::Climb;
    p.climber = near.iter().copied().min_by(|a, b| far(a).total_cmp(&far(b))).filter(|_| climbs).map(|c| c.0);
    if help && p.force.help(now) {
        out.radio("Suspect is out of reach. Another unit is on its way.");
    }
}

/// Goes to the wall below `there` and up it, as anybody does who jumps in front of one.
fn climb(solids: &Solids, cars: &[Plan], body: &Body, cop: &mut Cop, walk: &mut Walk, there: Vec2, now: f64, dt: f32, plans: &mut u32) {
    let at = flat(body.at);
    let way = (there - at).normalize_or(Vec2::Y);
    let wall = [0.45, 0.6, 0.75].iter().any(|d| {
        let q = at + way * *d;
        solids.ground(q, body.at.y + CLIMBS.1, 0.05) > body.at.y + CLIMBS.0 || cars.iter().any(|c| c.holds(q, 0.0) && c.holds(there, 0.3))
    });
    if wall {
        // Only when they face it, or it would be a hop.
        let faces = wrap(yaw_of(way) - body.yaw).abs() < 0.3;
        *walk = Walk { way, speed: officer::SEARCH_WALK, face: Some(yaw_of(way)), jump: faces };
        return;
    }
    walk.face = None;
    go(solids, cars, body, cop, walk, there, officer::RUN, now, dt, plans);
    if walk.way == Vec2::ZERO {
        // As near as the ground leads: the last bit straight to the wall.
        (walk.way, walk.speed) = (way, officer::SEARCH_WALK);
    }
}

/// The player, when the police know where they are and this officer can take part.
fn suspect(p: &Police, cop: &Cop, now: f64) -> Option<Target> {
    let mark = p.mark.as_ref().filter(|m| !m.dead)?;
    if p.level.stars() == 0 || !p.level.identified() || now < p.quiet_until {
        return None;
    }
    Some(Target {
        who: mark.who,
        at: mark.at,
        velocity: mark.velocity,
        // A boat or an aircraft is no car, but one has to get out of it as well.
        car: mark.car.map(|c| p.car(c).map_or(Plan { at: flat(mark.at), yaw: 0.0, half: Vec2::splat(1.2) }, |c| c.plan)),
        ride: mark.car,
        sees: cop.eye.sees,
        armed: mark.armed,
        aiming: mark.aiming,
        fighting: now - p.shot_at < 3.0,
        gave_up: mark.gave_up,
        stars: p.level.stars(),
        hostile: p.hostile,
    })
}

fn criminal(p: &mut Police, solids: &Solids, body: &Body, who: Entity, now: f64) -> Option<Target> {
    let there = *p.person(who)?;
    let car = there.car.and_then(|c| p.car(c)).map(|c| c.plan);
    let case = p.cases.iter_mut().find(|c| c.who == who)?;
    let near = body.at.distance(there.at) < 60.0;
    let sees = near && line(solids, body.at + Vec3::Y * 1.6, there.at + Vec3::Y * 1.2);
    if sees {
        (case.at, case.seen_at) = (there.at, now);
    } else if now - case.seen_at > 3.0 {
        return None;
    }
    let fighting = now - case.shot_at < 5.0;
    // An armed criminal is met like somebody with three stars once they shoot.
    let stars = if fighting {
        3
    } else if case.armed {
        2
    } else {
        1
    };
    let (velocity, ride, armed) = (there.velocity, there.car, case.armed && fighting);
    Some(Target { who, at: there.at, velocity, car, ride, sees, armed, aiming: false, fighting, gave_up: false, stars, hostile: false })
}

/// Walks to `to` and says whether it is there.
pub fn go(
    solids: &Solids,
    cars: &[Plan],
    body: &Body,
    cop: &mut Cop,
    walk: &mut Walk,
    to: Vec2,
    speed: f32,
    now: f64,
    dt: f32,
    plans: &mut u32,
) -> bool {
    // Nobody swims after anybody: along the shore.
    let to = solids.ashore(to);
    let way = cop.walker.way(solids, cars, body.at, to, now, dt, plans);
    (walk.way, walk.speed) = (way, speed);
    flat(body.at).distance(to) < 0.6
}

/// Back into the car. A seat whose officer fell is left empty, but somebody has to drive.
fn board(
    p: &Police,
    solids: &Solids,
    cars: &[Plan],
    me: Entity,
    body: &Body,
    cop: &mut Cop,
    walk: &mut Walk,
    out: &mut Out,
    now: f64,
    dt: f32,
    plans: &mut u32,
    unit: Option<&Unit>,
) {
    let (Some(unit), Some(car)) = (unit, p.car(cop.unit)) else { return };
    let first = unit.crew.iter().find(|c| p.alive(**c));
    if first == Some(&me) {
        cop.seat = 0;
    }
    // The driver's door is on the left.
    let side = if cop.seat.is_multiple_of(2) { -DOOR } else { DOOR };
    let along = if cop.seat < 2 { 0.4 } else { -0.8 };
    let door = car.plan.at + right(car.plan.yaw) * side + ahead(car.plan.yaw) * along;
    let there = flat(body.at).distance(door) < 1.3;
    if there {
        walk.face = Some(yaw_of(car.plan.at - flat(body.at)));
        if now >= cop.ask_at {
            cop.ask_at = now + 1.0;
            // Never by force: core takes a car away from its owner when somebody takes the wheel by force.
            out.get_in.write(GetIn { who: me, car: cop.unit, seat: cop.seat, force: false });
        }
    } else {
        go(solids, cars, body, cop, walk, door, officer::RUN, now, dt, plans);
    }
}

/// Looks round where the suspect was, or stands by the car.
fn search(
    p: &mut Police,
    solids: &Solids,
    cars: &[Plan],
    body: &Body,
    cop: &mut Cop,
    walk: &mut Walk,
    now: f64,
    dt: f32,
    plans: &mut u32,
    unit: Option<&Unit>,
) {
    let at = flat(body.at);
    if let Some(post) = cop.post {
        if go(solids, cars, body, cop, walk, post, officer::DRAWN_WALK, now, dt, plans) {
            let near = |b: &&super::Standing| b.plan.at.distance(at);
            let to = p.blocks.iter().min_by(|a, b| near(a).total_cmp(&near(b))).map(|b| b.plan.yaw + std::f32::consts::PI);
            *walk = Walk { face: to, ..Walk::default() };
        }
        return;
    }
    if p.hiding.after(cop.number)
        && let Some(spot) = p.hiding.spot(p.level.last_known(), now)
    {
        seek(&mut p.hiding, &spot, solids, cars, body, cop, walk, now, dt, plans);
        return;
    }
    let middle = match unit.map(|u| u.duty) {
        Some(Duty::Case(who)) => p.cases.iter().find(|c| c.who == who).map(|c| flat(c.at)),
        _ => {
            // Whose car could not get on has the longer way before them.
            let reach = unit.map_or(0.0, |u| u.left_at + 10.0).max(60.0);
            let lead = p.level.last_known().map(flat).filter(|l| l.distance(at) < reach || solids.car_stop(*l).is_some());
            // The crew's own part of the area, once they have one, if that is nearer.
            let own = unit.and_then(|u| u.search).map(|s| s.0).filter(|_| !p.level.identified());
            match (lead, own) {
                (Some(l), Some(o)) => Some(if o.distance(at) < l.distance(at) { o } else { l }),
                (l, o) => l.or(o),
            }
        }
    };
    let Some(middle) = middle else {
        // Nothing to look for: a stray officer walks off along the street.
        walk.face = Some(glance(body.yaw, now, cop.number));
        if let Some(car) = unit.filter(|u| u.tipped).and_then(|_| p.car(cop.unit)) {
            // Theirs only fell over. They go and stay beside it, and set it upright.
            let (to, reach) = (at - car.plan.at, car.plan.half.length() + 1.5);
            if to.length() > reach + 1.0 {
                let beside = car.plan.at + to.normalize_or(Vec2::Y) * reach;
                walk.face = None;
                go(solids, cars, body, cop, walk, beside, 1.8, now, dt, plans);
            }
            return;
        }
        if unit.is_none_or(|u| u.duty == Duty::Lost) {
            let from = p.mark.as_ref().map_or(at, |m| flat(m.at));
            go(solids, cars, body, cop, walk, at + (at - from).normalize_or(Vec2::Y) * 20.0, 1.4, now, dt, plans);
            walk.face = None;
        }
        return;
    };
    let far = if p.tactics.beat.has(cop.number) { REACH + 2.0 } else { 16.0 };
    let stale = cop.goal.is_none_or(|(g, until)| now > until || g.distance(middle) > far);
    if stale {
        let angle = cop.number as f32 * 2.4 + p.dice.between(-1.0, 1.0);
        // First straight to the place, then round it.
        let out = if at.distance(middle) > 16.0 { 1.0 + (cop.number % 4) as f32 } else { p.dice.between(4.0, 14.0) };
        cop.goal = Some((middle + ahead(angle) * out, now + 9.0));
        // Then into the alleys, behind the bins and the parked cars.
        if at.distance(middle) < 40.0
            && let Some(place) = p.tactics.place(solids, &p.cars, cop.number, body.at, middle, now)
        {
            cop.goal = Some((place, now + 14.0));
        }
    }
    let Some((goal, _)) = cop.goal else { return };
    let speed = if at.distance(middle) > 16.0 { officer::RUN } else { officer::SEARCH_WALK };
    if go(solids, cars, body, cop, walk, goal, speed, now, dt, plans) {
        *walk = Walk { face: Some(glance(body.yaw, now, cop.number)), ..Walk::default() };
        if p.tactics.beat.looks(cop.number, goal, now) {
            cop.goal = Some((goal, now + 2.5));
        }
    }
}

/// The nearest place behind a car, as seen from the suspect.
fn cover(p: &Police, solids: &Solids, feet: Vec3, from: Vec2, target: &Target) -> Option<Vec2> {
    let usable = |c: &&CarSeen| {
        c.velocity.length() < 0.5 && c.plan.at.distance(from) < COVER_REACH && target.car.is_none_or(|t| t.at.distance(c.plan.at) > 1.0)
    };
    let threat = flat(target.at);
    let mut best: Option<(f32, Vec2)> = None;
    for c in p.cars.iter().filter(usable) {
        let (side, front) = (right(c.plan.yaw) * (c.plan.half.x + 0.6), ahead(c.plan.yaw) * c.plan.half.y);
        // Beside the wheels, where the engine and the boot stop most, and one can look over.
        for spot in [side + front * 0.6, side - front * 0.6, -side + front * 0.6, -side - front * 0.6] {
            let q = c.plan.at + spot;
            let d = q.distance(from);
            let taken = p
                .folk
                .iter()
                .any(|f| f.role == Role::Officer && f.car.is_none() && flat(f.at).distance(q) < 0.8 && f.at.distance(feet) > 0.8);
            if c.plan.cuts(q, threat, 0.0)
                && q.distance(threat) > 6.0
                && !taken
                && best.is_none_or(|b| d < b.0)
                && nav::stands(solids, feet.y, q, &[])
            {
                best = Some((d, q));
            }
        }
    }
    best.map(|b| b.1)
}

/// Whether somebody who stands at `feet` can shoot at the target: no car stops the shot, and nobody else is near the line.
fn free_line(p: &Police, me: Entity, feet: Vec3, t: &Target, skill: f32) -> bool {
    let (gun, chest) = (feet + Vec3::Y * GUN, t.at + Vec3::Y * CHEST);
    let cone = officer::scatter(feet.distance(t.at), t.velocity.length(), skill);
    // Whoever sits in the suspect's own car cannot be told apart from them.
    let others = p.folk.iter().filter(|f| f.who != me && f.who != t.who && !f.dead && (f.car.is_none() || f.car != t.ride));
    fire::clear(gun, chest, others.map(|f| (f.at + Vec3::Y * GUN, f.velocity)), cone)
        && !p.cars.iter().any(|c| Some(c.who) != t.ride && fire::stops(&c.plan, c.y, c.high, gun, chest))
}

/// The nearest place to the side from which `me` has a clear line, `far` metres from the target.
fn step_aside(p: &Police, solids: &Solids, cars: &[Plan], me: Entity, body: &Body, cop: &Cop, t: &Target, far: f32) -> Option<Vec2> {
    let there = flat(t.at);
    let skill = cop.brain.skill(far, t.velocity.length());
    let good = |q: Vec2| {
        let feet = Vec3::new(q.x, body.at.y, q.y);
        let mut mates = p.folk.iter().filter(|f| f.who != me && !f.dead && f.car.is_none());
        nav::stands(solids, body.at.y, q, cars)
            && mates.all(|f| flat(f.at).distance(q) > 1.2)
            && p.asides.iter().all(|a| a.0 == me || a.1.distance(q) > 1.2)
            && free_line(p, me, feet, t, skill)
            && line(solids, feet + Vec3::Y * GUN, t.at + Vec3::Y * CHEST)
    };
    // Rather not before the gun of a colleague further back.
    let gunners = || p.folk.iter().filter(|f| f.who != me && f.role == Role::Officer && !f.dead && f.car.is_none());
    let in_the_way = |q: Vec2| {
        gunners().any(|f| {
            let (from, way) = (q - flat(f.at), there - flat(f.at));
            let along = from.dot(way.normalize_or_zero());
            way.length() < officer::SIGHT && along > 0.0 && along < way.length() && (from.length_squared() - along * along) < 1.5
        })
    };
    let odd = !cop.number.is_multiple_of(2);
    let at = flat(body.at);
    fire::aside(at, there, far, odd, |q| !in_the_way(q) && good(q)).or_else(|| fire::aside(at, there, far, odd, good))
}

/// An officer's own voice for what they shout at a suspect.
fn aloud(me: Entity, line: &str, out: &mut Out) {
    let what = match line {
        "Drop the weapon!" => Cue::Drop,
        "Get on the ground!" => Cue::Ground,
        "Out of the car! Hands where I can see them!" | COME_DOWN => Cue::Hands,
        // To the others, and no recording says it.
        "Open fire!" | officer::BURNS => return,
        _ => Cue::Stop,
    };
    out.voice(me, what);
}

fn engage(
    p: &mut Police,
    solids: &Solids,
    cars: &[Plan],
    me: Entity,
    body: &Body,
    cop: &mut Cop,
    walk: &mut Walk,
    act: &mut Act,
    out: &mut Out,
    now: f64,
    dt: f32,
    plans: &mut u32,
    t: &Target,
) {
    let at = flat(body.at);
    let there = flat(t.at);
    // To the side of the car when they sit in one.
    let distance = t.car.map_or(at.distance(there), |c| {
        let q = c.local(at);
        (q.abs() - c.half).max(Vec2::ZERO).length() + 0.35
    });
    // Nobody reaches somebody in the air or on a roof.
    let up = t.at.y - body.at.y;
    let distance = reach_distance(distance, up);
    let speed = t.velocity.length();
    let sees = t.sees && distance <= officer::SIGHT + 15.0;
    let sense = Sense {
        now,
        stars: t.stars,
        hostile: t.hostile,
        distance,
        sees,
        clear_shot: sees && distance <= officer::SIGHT && free_line(p, me, body.at, t, cop.brain.skill(distance, speed)),
        armed: t.armed,
        aiming: t.aiming,
        fighting: t.fighting,
        driving: t.car.is_some(),
        speed,
        gave_up: t.gave_up,
        burns: t.ride.and_then(|c| p.car(c)).is_some_and(|c| c.burns),
        ..Sense::default()
    };
    // From so many stars on the crew stays behind the doors of its car.
    let wary = t.stars >= doors::STARS && !t.gave_up;
    let old = cop.behind.filter(|_| now < cop.waits);
    cop.behind = match () {
        _ if !wary || cop.aside.is_some() => None,
        _ if sees => doors::shield(p, solids, me, body.at, cop, t.at),
        // Out of sight for a moment: nobody runs out from behind it at once.
        _ => old,
    };
    if sees && cop.behind.is_some() {
        cop.waits = now + doors::WAITS;
    }
    let threat = t.armed || t.fighting || t.hostile;
    let there_now = cop.behind.is_some_and(|b| b.there(at));
    cop.ducks = there_now && threat && (cop.brain.reloading(now) || doors::down(cop.number, now));
    let covers = cop.behind.is_some() && cop.seat == 0 && cop.paired;
    let sense = Sense { ducks: cop.ducks, covers, ..sense };
    let mut plan = cop.brain.think(&sense);
    if t.gave_up && t.car.is_none() && perch::comes_down(body.at, t.at) {
        // To stay up there is the one thing that does not help.
        plan.shout = plan.shout.map(|_| COME_DOWN);
    }
    if let Some(case) = p.cases.iter_mut().find(|c| c.who == t.who) {
        // Each thing once, and only for a player who stands near.
        if let Some(line) = plan.shout.filter(|l| *l != case.told) {
            case.told = line;
            if p.mark.as_ref().is_some_and(|m| m.at.distance(body.at) < EARSHOT) {
                out.order_crook(line);
                aloud(me, line, out);
            }
        }
    } else if let Some(line) = plan.shout
        && now >= p.next_shout
    {
        p.next_shout = now + SHOUT_GAP;
        out.order(line);
        aloud(me, line, out);
    }
    let to_target = yaw_of(there - at);
    let high = if t.car.is_some() { 0.9 } else { 1.15 };
    let pitch = (t.at.y + high - body.at.y - 1.45).atan2(at.distance(there).max(0.5));
    if plan.fire {
        out.attack.write(Attack { who: me, target: t.at + Vec3::Y * high, skill: cop.brain.skill(distance, speed) });
    }
    *act = match () {
        _ if cop.ducks && !cop.brain.reloading(now) => Act::Move,
        _ if plan.fire => Act::Fire(pitch),
        _ if cop.brain.reloading(now) => Act::Reload,
        _ if plan.aim => Act::Aim(pitch),
        _ => Act::Move,
    };
    if plan.aim || distance < 10.0 && sees {
        walk.face = Some(to_target);
    }
    if (plan.grab || plan.close_to == Some(0.0)) && distance < CROWD.0 && crowded(p, me, body.at, t) {
        let off = at - there;
        if off.length() < CROWD.1 {
            (walk.way, walk.speed) = (off.normalize_or(Vec2::Y), 1.2);
        } else {
            apart(p, me, at, walk);
        }
        return;
    }
    // The cuffs would not hold somebody that much higher up.
    if plan.grab && (t.car.is_some() || perch::holds(body.at, t.at)) {
        grab(p, me, t, out, cop, now);
        return;
    }
    let below = matches!(p.perch.now(), Step::Stun | Step::Climb) && p.mark.as_ref().is_some_and(|m| m.who == t.who);
    if below && !plan.fire && !plan.blocked {
        if p.climber == Some(me) {
            climb(solids, cars, body, cop, walk, there, now, dt, plans);
            return;
        }
        // From right below nobody has a clear line, nor beside a colleague.
        let mates = p.folk.iter().filter(|f| f.who != me && f.role == Role::Officer && !f.dead && f.car.is_none());
        let crowded = mates.map(|f| flat(f.at).distance(at)).any(|d| d < ABREAST);
        if crowded || !(RING.0..RING.1).contains(&at.distance(there)) {
            let turn = if !crowded {
                0.0
            } else if cop.number.is_multiple_of(2) {
                0.6
            } else {
                -0.6
            };
            let goal = there + ahead(yaw_of((at - there).normalize_or(Vec2::Y)) + turn) * RING.2;
            finish(solids, cars, body, cop, walk, goal, t, &plan, now, dt, plans);
        }
        return;
    }
    // A clear line comes before cover and the post.
    let blocked = plan.blocked && distance <= officer::SIGHT;
    let stays = |a: &Aside| plan.aim && a.from.distance(there) < MOVED && (blocked || plan.close_to.is_none());
    cop.aside = cop.aside.filter(stays);
    let tried = cop.aside.is_none_or(|a| at.distance(a.to) < 0.7 || now - a.since > ASIDE);
    if blocked && tried && now >= cop.aside_at {
        cop.aside_at = now + LOOK_AGAIN;
        // Whoever wants to get nearer does so on the way.
        let far = at.distance(there) * if plan.close_to.is_some() { 0.85 } else { 1.0 };
        cop.aside = step_aside(p, solids, cars, me, body, cop, t, far).map(|to| Aside { to, from: there, since: now });
        p.asides.retain(|a| a.0 != me);
        p.asides.extend(cop.aside.map(|a| (me, a.to)));
    }
    if let Some(aside) = cop.aside {
        finish(solids, cars, body, cop, walk, aside.to, t, &plan, now, dt, plans);
        return;
    }
    if let Some(post) = cop.post.filter(|_| !blocked) {
        if distance > POST.0 && !(distance < POST.1 && speed < POST.2) {
            let face = walk.face;
            if go(solids, cars, body, cop, walk, post, officer::DRAWN_WALK, now, dt, plans) {
                *walk = Walk::default();
            }
            walk.face = face.or(Some(to_target));
            return;
        }
        cop.post = None;
    }
    let from_target = (at - there).normalize_or(Vec2::Y);
    let fan = |degrees: f32| {
        let a = yaw_of(from_target) + degrees.to_radians();
        ahead(a)
    };
    let waits = !sees && cop.behind.is_some();
    if let Some(b) = cop.behind.filter(|b| (plan.cover || waits) && b.holds(at)) {
        out.hold_door.write(HoldDoor { car: b.car, side: b.side });
    }
    let hidden = (plan.cover || waits).then(|| cop.behind.map(|b| b.to).or_else(|| cover(p, solids, body.at, at, t))).flatten();
    let goal = match plan.close_to {
        _ if hidden.is_some() => hidden,
        _ if blocked => {
            // No place near by: far round whoever is in the way, and back if that does not help either.
            let turn = cop.number as u64 + (now / 5.0) as u64;
            let side = if turn.is_multiple_of(2) { 40.0 } else { -40.0 };
            Some(there + fan(side) * (at.distance(there) * 0.85).max(5.0))
        }
        None => None,
        Some(close) => {
            // Each comes from a side of their own.
            let spread = if distance > 7.0 { ((cop.number % 5) as f32 - 2.0) * 16.0 } else { 0.0 };
            let reach = match t.car {
                Some(c) if close == 0.0 => {
                    let side = c.local(at).x.signum();
                    return finish(solids, cars, body, cop, walk, c.at + right(c.yaw) * side * (c.half.x + 0.75), t, &plan, now, dt, plans);
                }
                _ => close.max(0.85),
            };
            Some(there + fan(spread) * reach)
        }
    };
    if let Some(goal) = goal {
        finish(solids, cars, body, cop, walk, goal, t, &plan, now, dt, plans);
    } else {
        apart(p, me, at, walk);
    }
}

fn finish(
    solids: &Solids,
    cars: &[Plan],
    body: &Body,
    cop: &mut Cop,
    walk: &mut Walk,
    goal: Vec2,
    t: &Target,
    plan: &officer::Plan,
    now: f64,
    dt: f32,
    plans: &mut u32,
) {
    let slow = plan.aim && t.velocity.length() < 3.0 && flat(body.at).distance(flat(t.at)) < 25.0 && !plan.cover;
    let pace = if slow { officer::DRAWN_WALK } else { officer::RUN };
    let face = walk.face;
    if go(solids, cars, body, cop, walk, goal, pace, now, dt, plans) && plan.cover {
        *walk = Walk::default();
    }
    walk.face = face;
}

/// Whether enough others already have their hands on the suspect on foot. With the dog there one is enough.
fn crowded(p: &Police, me: Entity, at: Vec3, t: &Target) -> bool {
    let hunted = p.mark.as_ref().is_some_and(|m| m.who == t.who);
    if !hunted || t.car.is_some() || p.perch.now() != Step::Order || p.arrest.is_some_and(|a| a.by == me) {
        return false;
    }
    let most = if p.arrest.is_some() || p.tactics.dog.holds() { 1 } else { HANDS_ON };
    let mine = at.distance(t.at);
    let others = p.folk.iter().filter(|f| f.who != me && f.role == Role::Officer && !f.dead && f.car.is_none());
    others.filter(|f| perch::holds(f.at, t.at) && f.at.distance(t.at) < mine).count() >= most
}

/// Standing officers do not stand in each other, nor in the dog.
fn apart(p: &Police, me: Entity, at: Vec2, walk: &mut Walk) {
    let others = p.folk.iter().filter(|f| f.who != me && f.role == Role::Officer && !f.dead && f.car.is_none());
    let near = others.map(|f| flat(f.at)).chain(p.tactics.dog.at()).map(|q| at - q).filter(|d| d.length() < ROOM);
    let push: Vec2 = near.map(|d| d.normalize_or(Vec2::X)).sum();
    if push.length() > 0.1 {
        (walk.way, walk.speed) = (push.normalize(), 1.2);
    }
}

/// Within reach: out of the car first, then the cuffs. Somebody else than the player gets them in `course::step`.
fn grab(p: &mut Police, me: Entity, t: &Target, out: &mut Out, cop: &mut Cop, now: f64) {
    if t.car.is_some() {
        let theirs = p.mark.as_ref().is_some_and(|m| m.who == t.who);
        if now >= cop.ask_at && !(theirs && p.hands_off) {
            cop.ask_at = now + 1.2;
            out.get_out.write(GetOut { who: t.who, dive: false });
        }
    } else if p.mark.as_ref().is_some_and(|m| m.who == t.who) && p.arrest.is_none() && now >= p.no_grab_until {
        p.arrest = Some(Arrest { by: me, struggle: Struggle::default() });
        out.shout("Hands behind your back!");
        out.voice(me, Cue::Arrest);
    }
}

/// The handcuffs on the player, and giving up.
pub fn cuff(
    clock: Res<Clock>,
    pressed: Option<Res<Pressed>>,
    prompt: Option<ResMut<Prompt>>,
    mut police: ResMut<Police>,
    mut held: ResMut<PlayerHeld>,
    mut out: Out,
    mut cops: Query<(&Body, &mut Cop, Option<&Seated>), Without<Dead>>,
) {
    let p = &mut *police;
    let now = clock.seconds;
    let mut next = PlayerHeld { by: None, hands_up: p.surrender };
    let Some(mark) = p.mark.clone().filter(|m| !m.dead) else {
        (p.arrest, p.surrender, p.quiet_until) = (None, false, now + QUIET);
        held.set_if_neq(PlayerHeld::default());
        return;
    };
    if let Some(since) = p.busted {
        p.quiet_until = now + QUIET;
        next.by = p.arrest.map(|a| a.by).or(Some(mark.who));
        if now - since > ALONE {
            // Nobody answered: do it here.
            let (at, yaw) = station(mark.at);
            out.teleport.write(Teleport { who: mark.who, at, yaw });
            out.setback.write(Setback { arrested: true });
            p.stand_down();
        }
        held.set_if_neq(next);
        return;
    }
    let playing = pressed.as_ref().filter(|k| k.focus == Focus::Game);
    let Some(mut arrest) = p.arrest else {
        let near = |(b, c, s): (&Body, &Cop, Option<&Seated>)| s.is_none() && c.eye.sees && b.at.distance(mark.at) < 14.0;
        // The police wait outside while soldiers fight, but they come for somebody who gives up to the army.
        let soldiers = now < p.told_until && force::hold_back(&p.fronts, flat(mark.at), flat(mark.at)).is_some();
        if p.level.stars() > 0
            && now >= p.quiet_until
            && !p.talk.goes_on(now)
            && mark.car.is_none()
            && !p.surrender
            && !p.tactics.dog.holds()
            && (p.alongside || soldiers || cops.iter().any(near))
        {
            if let Some(mut prompt) = prompt {
                prompt.offer(talk::GIVE_UP, "E  GIVE UP");
            }
            // Beside a caller the same key stops the call.
            let caller = |c: &crate::wanted::Call| p.folk.iter().any(|f| f.who.to_bits() == c.who && f.at.distance(mark.at) < 4.5);
            let calling = p.level.calls().iter().any(|c| !c.official && caller(c));
            if playing.is_some_and(|k| k.now(Action::Interact)) && p.talk.gives_up(now) && !calling {
                p.surrender = true;
            }
        }
        held.set_if_neq(next);
        return;
    };
    // Over the side of a boat they reach farther.
    let holds = |b: &Body, sits: bool| if sits { p.alongside } else { perch::holds(b.at, mark.at) };
    let officer = cops.get_mut(arrest.by).ok().filter(|(b, c, s)| now >= c.down_until && holds(b, s.is_some()));
    let Some((body, mut cop, _)) = officer.filter(|_| mark.car.is_none() && p.level.stars() > 0) else {
        p.arrest = None;
        held.set_if_neq(next);
        return;
    };
    next.by = Some(arrest.by);
    let keys = [Action::Interact, Action::Jump, Action::EnterCar];
    let presses = playing.filter(|_| !p.surrender).map_or(0, |k| k.just.iter().filter(|a| keys.contains(a)).count() as u32);
    if !p.surrender
        && let Some(mut prompt) = prompt
    {
        prompt.offer(90, format!("PRESS E FAST TO BREAK FREE  {:.0} %", (arrest.struggle.free * 100.0).min(99.0)));
    }
    match arrest.struggle.step(clock.dt, presses) {
        Cuffs::Going => p.arrest = Some(arrest),
        Cuffs::Broken => {
            cop.down_until = now + officer::SHOVED;
            (p.arrest, p.descent, p.no_grab_until, next.by) = (None, None, now + REGRAB, None);
            let act = p.level.commit(Offence::Resisting, now);
            p.level.call(arrest.by.to_bits(), act, Offence::Resisting, mark.at, now, OFFICER_CALL, true, &mark.suspect());
            out.shout("Resisting arrest!");
            out.noise("body", body.at);
        }
        Cuffs::Closed => {
            p.arrest = Some(arrest);
            p.busted = Some(now);
            out.cuffed.write(Cuffed { who: mark.who });
            out.notice.write(oc_contract::Notice { text: "BUSTED".into(), big: true, answer: false });
            out.noise("cuffs", mark.at);
        }
    }
    held.set_if_neq(next);
}

/// The player's own body while it is held.
pub fn pose(police: Res<Police>, mut shown: Local<bool>, mut player: Query<&mut Act, With<Player>>) {
    let want = match () {
        _ if police.busted.is_some() => Some(Act::Cuffed),
        _ if police.surrender || police.arrest.is_some() => Some(Act::HandsUp),
        _ => None,
    };
    for mut act in &mut player {
        if let Some(want) = want {
            act.set_if_neq(want);
        } else if *shown {
            *act = Act::Move;
        }
    }
    *shown = want.is_some();
}

/// How far a grab or a shot has to go between an officer and somebody: a body more than 3 m above or below the
/// officer is not reached from the ground, so the height adds to the distance; a deck or a roof is out of reach.
pub fn reach_distance(planar: f32, up: f32) -> f32 {
    if up.abs() > 3.0 { planar.hypot(up) } else { planar }
}

/// A paid officer goes back to their car: it is taken out of the chase, so its crew get in and it drives off (see `act`).
/// Once the player has a star again, the officer is no longer paid off and goes on as any other.
pub fn paid_off(
    mut bribed: MessageReader<oc_contract::Bribed>,
    clock: Res<Clock>,
    police: Res<Police>,
    mut commands: Commands,
    cops: Query<&Cop>,
    mut units: Query<&mut Unit>,
    paid: Query<Entity, With<oc_contract::PaidOff>>,
) {
    if police.level.stars() > 0 {
        for who in &paid {
            commands.entity(who).try_remove::<oc_contract::PaidOff>();
        }
    }
    for b in bribed.read() {
        let Ok(cop) = cops.get(b.who) else { continue };
        commands.entity(b.who).try_insert(oc_contract::PaidOff);
        if let Ok(mut unit) = units.get_mut(cop.unit)
            && !matches!(unit.duty, Duty::Haul(_) | Duty::Lost)
        {
            (unit.duty, unit.out, unit.since, unit.search) = (Duty::Leave, false, clock.seconds, None);
        }
    }
}

#[cfg(test)]
mod reach_tests {
    use super::reach_distance;

    #[test]
    fn a_deck_above_the_road_is_out_of_reach_from_below_and_the_road_beside_it_is_not() {
        // On the bridge deck six metres up: planar 0, still far out of a grab's 1.25 m.
        assert!(reach_distance(0.0, 6.0) > 5.9);
        // Beneath it, on the road: the same plan point, no height apart.
        assert_eq!(reach_distance(0.0, 0.0), 0.0);
        // Just under the deck, on a ramp of two metres: the plan distance counts as before.
        assert_eq!(reach_distance(1.0, 2.0), 1.0);
        // From above, on the deck, to the road beside the bridge: the same rule works the other way.
        assert!((reach_distance(1.0, -6.0) - 6.08).abs() < 0.01);
    }
}
