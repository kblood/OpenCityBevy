//! Vehicles of a hunt: who is sent, where they drive, when the crew gets out, and when they go home.

use super::{ARMY, Army, Doing, Out, Parked, Ride, Trooper, dark, make_ride, vacant};
use crate::{
    ahead,
    drive::{self, Order},
    facts::Kind,
    flat, heli,
    hunt::{self, PLAN, Task},
    open, right,
    roads::Path,
    wants::{HuntEvent, Shove},
};
use bevy::prelude::*;
use oc_city::collide::{Contact, World as Solids, rects};
use oc_contract::{
    Alarm, AlarmKind, Body, Clock, Dead, Keeper, Motion, Notice, Owner, Pedals, Release, Role, Seated, Town, Turf, Vehicle, View, Wanted,
};

/// Seconds a group tries to come before the rest of it stays at home.
const TRIES: f64 = 45.0;
/// A column starts at least this far from the player, and rather about that far when it is not the depot.
const START: (f32, f32) = (160.0, 280.0);
/// The crew of a truck gets out this near a player who does not drive off, and gets back in when they are this far.
const DISMOUNT: f32 = 46.0;
const REMOUNT: f32 = 95.0;
/// After getting out farther away than that, once the player is so much farther still.
const FARTHER: f32 = 40.0;
/// Whoever is farther from every road than this is reached across open ground.
const OFF_ROAD: f32 = 70.0;
/// Where the way ends and it has stood for so many seconds, the crew walks this far.
const WAITS: f64 = 5.0;
const WALKS: f32 = 260.0;
/// Seconds a knocked vehicle rolls at most. Far from the player core does not move it at all, and it would never come to rest.
const KNOCKED: f64 = 4.0;
/// In a jam it does so already within `ENDED`, after so many seconds.
const JAMMED: f32 = 20.0;
/// After so long in a jam it pushes the cars before it aside, for a while, at a walk. Slower than the knock from which core makes a
/// crash of it.
const PATIENCE: f32 = 6.0;
const TRACKED_PATIENCE: f32 = 2.5;
const PUSHES: f64 = 6.0;
const PUSH_PACE: f32 = 1.9;
const PUSH: f32 = 2.6;
const PUSH_AGAIN: f64 = 0.2;
/// Where not even that helps; far from the player no car moves.
const GIVES_UP: f32 = 45.0;
/// It never drives deeper than this into another car.
const DENT: f32 = 0.25;
const ENDED: f32 = 130.0;
const REPLAN: f64 = 1.4;
/// Going round a queue it turns back into its lane when that is free so far ahead.
const QUEUE: f32 = 13.0;
const SIREN_REACH: f32 = 110.0;

/// How far a vehicle stays from the player.
fn stand_off(kind: Kind) -> f32 {
    match kind {
        Kind::Scout => 26.0,
        Kind::Tracked => 48.0,
        _ => 38.0,
    }
}

pub fn command(
    mut commands: Commands,
    clock: Res<Clock>,
    town: Res<Town>,
    (view, turf): (Option<Res<View>>, Option<Res<Turf>>),
    wanted: Option<Res<Wanted>>,
    mut army: ResMut<Army>,
    mut out: Out,
    mut rides: Query<(Entity, &Body, &mut Ride, &mut Vehicle, &mut Motion, &Owner)>,
    mut troops: Query<(Entity, &Body, &mut Trooper, Has<Dead>, Option<&Seated>)>,
    mut ships: Query<&mut super::extras::Ship>,
) {
    let p = &mut *army;
    let now = clock.seconds;
    let Some(mark) = p.mark else { return };
    let here = flat(mark.at);
    let view = view.map_or((mark.at, Vec3::Z), |v| (v.eye, v.forward));
    // A friend as near as the picture reaches may be looking, whatever this camera does.
    let friend = |at: Vec2, far: f32| Turf::friend_within(turf.as_deref(), at, far.max(240.0));
    let unseen = |at: Vec2, far: f32| at.distance(here) > far && !crate::in_picture(view.0, view.1, at, 240.0) && !friend(at, far);
    let mut left = ships.iter().filter(|s| s.0.flies()).count() as u32;
    let mut gone: Vec<Entity> = vec![];
    for (car, body, mut ride, mut vehicle, mut motion, owner) in &mut rides {
        if owner.0 != ARMY {
            commands.entity(car).remove::<Ride>();
            continue;
        }
        let at = flat(body.at);
        let driver = vehicle.seats[0];
        let stolen = driver.is_some_and(|d| p.person(d).is_none_or(|f| f.role != Role::Officer));
        let working = ride.crew.iter().any(|c| p.alive(*c));
        if stolen || !working || vehicle.shape <= 0.05 || vehicle.on_fire {
            // Left behind: anybody may take it.
            if !stolen {
                vehicle.keeper = Keeper::Nobody;
                *motion = if ride.speed.abs() < 0.5 { Motion::Still } else { Motion::Free };
            }
            out.release.write(Release { entity: car, to: "core" });
            commands.entity(car).remove::<Ride>();
            continue;
        }
        let home = ride.doing == Doing::Home;
        let stuck = (ride.go.hopeless() || ride.go.jammed > GIVES_UP) && !ride.out;
        if (home || stuck) && unseen(at, if stuck { 70.0 } else { 110.0 }) {
            commands.entity(car).try_despawn();
            // Its people inside go too; those outside are looked after below.
            gone.extend(ride.crew.iter().filter(|c| p.person(**c).is_some_and(|f| f.car == Some(car))));
            continue;
        }
        if !p.hunt.on() && !home {
            (ride.doing, ride.out, ride.since, ride.stands) = (Doing::Home, false, now, false);
            ride.go.set(Path::default());
        }
        left += 1;
    }
    for (who, body, mut trooper, dead, seated) in &mut troops {
        if dead {
            trooper.dead_since.get_or_insert(now);
        }
        let lies = trooper.dead_since.is_some_and(|t| now - t > 40.0);
        let carless = trooper.ride.is_none_or(|r| rides.get(r).is_err());
        let off = trooper.guard.is_none() && !dead && carless && !p.hunt.on();
        // Whoever fell in a seat goes from there once the vehicle is left behind: core keeps a vehicle as long as somebody sits in it.
        if gone.contains(&who) || (seated.is_none() || carless) && (lies || off) && unseen(flat(body.at), 60.0) {
            commands.entity(who).try_despawn();
        } else if !dead && trooper.guard.is_none() {
            left += 1;
        }
    }

    let stars = if mark.dead { 0 } else { wanted.as_ref().map_or(0, |w| w.stars) };
    if let Some(w) = wanted.as_ref().filter(|w| w.seen && p.hunt.active()) {
        // The police share what they see.
        p.sighted(&super::Mark { at: w.last_known.unwrap_or(mark.at), ..mark }, now);
    }
    let missing = p.unseen(now);
    let Some(order) = p.hunt.step(now, clock.dt, stars, missing, left) else { return };
    match order {
        hunt::Order::Warn => {
            p.sighted(&mark, now);
            p.column = (0, None);
            // A team from a previous hunt still matters if any of its own soldiers remain.
            p.teams.retain(|id, _| *id == super::GUARDS || troops.iter().any(|(_, _, t, ..)| t.team == *id));
            out.radio(hunt::WARNING);
            out.notice.write(Notice { text: "THE ARMY IS COMING".into(), big: true, answer: false });
            out.more.hunt.write(HuntEvent::Began);
        }
        hunt::Order::Send(g) if now >= p.next_try => {
            p.next_try = now + 0.6;
            let group = &PLAN[g];
            let since = *p.column.1.get_or_insert(now);
            match group.task {
                Task::Chase => {
                    let (kind, crew) = group.vehicles[p.column.0];
                    if let Some((at, yaw)) = start(p, &town.solids, view, here, kind) {
                        p.next_team += 1;
                        let team = p.next_team;
                        p.teams.insert(team, super::Team { squad: crate::squad::Squad::new(2), jobs: vec![] });
                        make_ride(&mut commands, &mut out, p, kind, crew, at, yaw, team, &[], now);
                        if p.column.0 == 0 {
                            out.radio(group.words);
                        }
                        p.column.0 += 1;
                    }
                    if p.column.0 == group.vehicles.len() || now - since > TRIES {
                        p.hunt.sent();
                        p.column = (0, None);
                    }
                }
                Task::Block => {
                    // A roadblock is of no use against somebody out on the water.
                    let wet = p.spot.y < crate::SEA / 2.0;
                    let set = if wet {
                        Err("the player is in the water".into())
                    } else {
                        super::extras::block_road(&mut commands, &mut out, p, &town.solids, view, group.vehicles, now)
                    };
                    match set {
                        Ok(()) => out.radio(group.words),
                        Err(why) if now - since > if wet { TRIES / 4.0 } else { TRIES } => info!("no roadblock in this hunt: {why}"),
                        Err(_) => return,
                    }
                    p.hunt.sent();
                    p.column = (0, None);
                }
                Task::Fly => {
                    super::extras::take_off(&mut commands, p, &town.solids, view, here);
                    out.radio(group.words);
                    p.hunt.count(0);
                    p.hunt.sent();
                    p.column = (0, None);
                }
            }
        }
        hunt::Order::Send(_) => {}
        hunt::Order::Withdraw(why) => {
            let text = match why {
                hunt::Why::FewerStars => "The Coastal Reserve is pulling out of the city.",
                hunt::Why::Lost => "The Coastal Reserve has lost the trail and is heading back.",
            };
            out.radio(text);
            out.more.hunt.write(HuntEvent::Withdraws);
            ships.iter_mut().for_each(|mut s| s.0.leave());
        }
        hunt::Order::Return => {
            for (_, _, mut ride, ..) in &mut rides {
                (ride.doing, ride.since) = (Doing::Fight, now);
                ride.go.set(Path::default());
            }
            ships.iter_mut().for_each(|mut s| s.0.back());
        }
        hunt::Order::End => {
            out.more.hunt.write(HuntEvent::Over);
        }
    }
}

/// Where the next vehicle sets out: in the depot, or at the edge of the city, always out of sight.
fn start(p: &Army, solids: &Solids, view: (Vec3, Vec3), here: Vec2, kind: Kind) -> Option<(Vec2, f32)> {
    let free = |at: Vec2, yaw: f32| at.distance(here) > START.0 && vacant(p, solids, view, at, yaw, kind);
    let depot = (p.depot.start.at, p.depot.start.yaw);
    if p.has_depot && !p.watch.alarm && free(depot.0, depot.1) {
        return Some(depot);
    }
    let mut ways = p.roads.ways_in();
    let off = |w: &(Vec2, f32)| (w.0.distance(here) - START.1).abs();
    ways.sort_by(|a, b| off(a).total_cmp(&off(b)));
    ways.into_iter().find(|w| free(w.0, w.1))
}

/// The way for a vehicle, out of the depot first if it is in there.
pub(super) fn way(p: &Army, solids: &Solids, at: Vec2, yaw: f32, to: Vec2) -> Option<Path> {
    // To somebody out on the water it goes as far as the shore.
    let to = solids.keep_wheels(to, 4.0);
    if !p.has_depot || p.depot.off(at) > 1.0 {
        let off = |q: Vec2| p.roads.nearest(q, None, true).map_or(0.0, |s| s.off);
        let (here, there) = (off(at) > OFF_ROAD / 2.0, off(to) > OFF_ROAD);
        if here && there {
            return Some(Path::new([at].into_iter().chain(open::across(solids, at, to))));
        }
        let road = p.roads.way(at, yaw, to)?;
        let (first, last) = (road.points().get(1).copied().unwrap_or(at), road.end()?);
        let lead = if here { open::across(solids, at, first) } else { vec![] };
        let tail = if there { open::across(solids, last, to) } else { vec![] };
        return Some(Path::new([at].into_iter().chain(lead).chain(road.points().iter().skip(1).copied()).chain(tail)));
    }
    let first = p.depot.way_out(at);
    let last = first[3];
    let rest = p.roads.way(last, crate::yaw_of(last - first[2]), to)?;
    Some(Path::new(first.into_iter().chain(rest.points().iter().copied())))
}

/// How deep a vehicle that stands `far` metres ahead of its place is in another one.
fn deep(at: Vec2, yaw: f32, half: Vec2, far: f32, other: (Vec2, f32, Vec2)) -> Option<Contact> {
    let (f, g) = (ahead(yaw), ahead(other.1));
    let side = |f: Vec2| Vec2::new(f.y, -f.x);
    rects((at + f * far, side(f), f, half), (other.0, side(g), g, other.2))
}

/// How far the way ahead is free, along the path the vehicle is about to take or `side` metres to the right of it. What it can push
/// aside does not count.
fn room(p: &Army, solids: &Solids, me: Entity, body: &Body, ride: &Ride, side: f32, pushes: impl Fn(Entity) -> bool) -> f32 {
    let (at, half) = (flat(body.at), body.half.z);
    let nose = ahead(body.yaw);
    let reach = (9.0 + ride.speed.abs() * 2.4).min(45.0);
    let around = reach + 9.0;
    let wide = body.half.x;
    let cars: Vec<_> = p.cars.iter().filter(|c| c.who != me && c.plan.at.distance(at) < around && !pushes(c.who)).collect();
    let folk: Vec<_> = p.folk.iter().filter(|f| f.car.is_none() && !f.dead && flat(f.at).distance(at) < around).collect();
    let mut d = half + 0.6;
    while d < reach + half {
        let (on, yaw) = ride.go.path.sample((ride.go.s + d).min(ride.go.path.length()));
        let q = (at + nose * d).lerp(on + right(yaw) * side, (d / 9.0).min(1.0));
        // Whoever drives on ahead of us leaves room.
        if let Some(c) = cars.iter().find(|c| c.plan.holds(q, wide)) {
            return d - half + c.velocity.dot(nose).max(0.0) * 0.9;
        }
        if folk.iter().any(|f| flat(f.at).distance(q) < wide + 0.5)
            || solids.slide(q, wide * 0.85, body.at.y + 0.4, body.at.y + 1.4).1.is_some()
        {
            return d - half;
        }
        d += 1.8;
    }
    reach
}

/// Whether something stands right behind the vehicle.
fn behind(p: &Army, solids: &Solids, me: Entity, body: &Body) -> bool {
    let q = flat(body.at) - ahead(body.yaw) * (body.half.z + 1.0);
    p.cars.iter().any(|c| c.who != me && c.plan.holds(q, body.half.x))
        || p.folk.iter().any(|f| f.car.is_none() && !f.dead && flat(f.at).distance(q) < 1.6)
        || solids.slide(q, 1.0, body.at.y + 0.4, body.at.y + 1.4).1.is_some()
}

pub fn plan(
    clock: Res<Clock>,
    town: Res<Town>,
    army: Res<Army>,
    (mut alarm, mut shove): (MessageWriter<Alarm>, MessageWriter<Shove>),
    mut rides: Query<(Entity, &Body, &mut Ride, &mut Vehicle, &mut Motion, &mut Pedals), Without<Parked>>,
) {
    let p = &*army;
    let (now, dt) = (clock.seconds, clock.dt);
    let Some(mark) = p.mark else { return };
    let spot = flat(p.spot);
    let flees = mark.car.is_some() && p.going.length() > 6.0;
    let trail = p.unseen(now);
    // Nobody pushes the player, nor a vehicle of their own that is on its way or stands in a roadblock.
    let firm: Vec<Entity> = rides.iter().filter(|r| !r.2.out || r.2.stands).map(|r| r.0).chain(mark.car).collect();
    for (car, body, mut ride, mut vehicle, mut motion, mut pedals) in &mut rides {
        let ride = &mut *ride;
        let at = flat(body.at);
        let far = at.distance(spot);
        let fights = ride.doing == Doing::Fight;
        vehicle.lights = dark(&clock) > 0.3;
        vehicle.horn = false;
        let aboard = ride.crew.iter().filter(|c| p.alive(**c)).all(|c| p.person(*c).is_some_and(|f| f.car == Some(car)));
        let driver = vehicle.seats[0].is_some_and(|d| p.alive(d) && ride.crew.contains(&d));
        let ended = ride.go.left() < 8.0 && ride.go.path.length() > 0.0;
        if ride.go.left() < 8.0 && ride.speed.abs() < 0.5 {
            ride.ended_at.get_or_insert(now);
        } else {
            ride.ended_at = None;
        }
        let mut halt = false;
        if fights && !ride.out {
            let near = far < DISMOUNT && !flees
                || ended && far < ENDED && trail > 3.0
                || far < WALKS && ride.ended_at.is_some_and(|t| now - t > WAITS);
            let lost_driver = aboard && vehicle.seats[0].is_none_or(|d| !p.alive(d));
            halt = ride.kind == Kind::Truck && near
                || (ride.go.hopeless() || ride.kind == Kind::Truck && ride.go.jammed > JAMMED) && far < ENDED
                || lost_driver;
            if halt && ride.speed.abs() < 1.0 && now - ride.since > 2.0 {
                (ride.out, ride.since, ride.left_at) = (true, now, far);
                ride.go.fresh();
            }
            halt |= ride.sees && far < stand_off(ride.kind) + 2.0;
        } else if fights && !ride.stands && ride.kind == Kind::Truck && far > REMOUNT.max(ride.left_at + FARTHER) && now - ride.since > 6.0
        {
            (ride.out, ride.since) = (false, now);
            ride.go.set(Path::default());
        }
        // Somebody who cannot get back is left behind after a while.
        let drives = driver && !ride.out && (aboard || now - ride.since > 16.0);
        if *motion == Motion::Free {
            // A hard knock. It stands still first, and then goes on.
            *pedals = Pedals { handbrake: true, ..Pedals::default() };
            (ride.order, ride.speed) = (Order::default(), 0.0);
            if body.velocity.length() < 0.5 || now - *ride.knocked.get_or_insert(now) > KNOCKED {
                *motion = Motion::Guided;
            }
            continue;
        }
        ride.knocked = None;
        *pedals = Pedals { handbrake: !drives, ..Pedals::default() };
        if !drives {
            ride.order = Order::default();
            ride.planned_at = 0.0;
            continue;
        }
        if *motion == Motion::Still {
            *motion = Motion::Guided;
        }
        let goal = if fights {
            // Without a trail each looks round in its own part.
            let wide = if trail > 12.0 { 45.0 } else { 0.0 };
            spot + ahead(ride.number as f32 * 2.4 + (now / 20.0).floor() as f32) * wide
        } else if ride.go.left() < 3.0 || ride.go.path.length() == 0.0 {
            home(p, at, flat(mark.at))
        } else {
            ride.goal
        };
        let moved = ride.goal.distance(goal) > 7.0 || ride.go.left() < 3.0 || ride.go.path.length() == 0.0;
        if moved && now - ride.planned_at > REPLAN && !ride.go.backing() {
            (ride.goal, ride.planned_at) = (goal, now + (ride.number % 5) as f64 * 0.06);
            if let Some(way) = way(p, &town.solids, at, body.yaw, goal) {
                ride.go.set(way);
            }
        }
        let beside = ride.go.path.end().map_or(0.0, |q| q.distance(goal));
        let short = if fights { (stand_off(ride.kind) - beside).max(1.0) } else { 1.0 };
        let patience = if ride.kind == Kind::Tracked { TRACKED_PATIENCE } else { PATIENCE };
        if ride.go.jammed > patience {
            ride.push_until = now + PUSHES;
        }
        let pushes = now < ride.push_until;
        let light = |c: Entity| pushes && !firm.contains(&c);
        let free = room(p, &town.solids, car, body, ride, ride.go.side, light);
        if ride.go.side != 0.0 && room(p, &town.solids, car, body, ride, 0.0, light) < QUEUE {
            ride.go.stay_out();
        }
        let mut pace = if halt { 0.0 } else { ride.kind.facts().pace * if fights { 1.0 } else { 0.8 } };
        if pushes && !halt && !ride.go.backing() {
            let half = Vec2::new(body.half.x, body.half.z);
            for c in p.cars.iter().filter(|c| c.who != car && light(c.who) && c.plan.at.distance(at) < 14.0) {
                let other = (c.plan.at, c.plan.yaw, c.plan.half);
                if deep(at, body.yaw, half, 3.5, other).is_none() {
                    continue;
                }
                pace = pace.min(PUSH_PACE);
                if deep(at, body.yaw, half, 0.7, other).is_some() && now - ride.pushed_at > PUSH_AGAIN {
                    // On, and to the side on which more of it stands.
                    let beside = (c.plan.at - at).dot(right(body.yaw));
                    let way = (ahead(body.yaw) + right(body.yaw) * if beside < 0.0 { -0.8 } else { 0.8 }).normalize();
                    let change = way * (PUSH - c.velocity.dot(way)).max(0.0);
                    shove.write(Shove { car: c.who, change: Vec3::new(change.x, 0.0, change.y) });
                }
            }
            if now - ride.pushed_at > PUSH_AGAIN {
                ride.pushed_at = now;
            }
        }
        ride.order = if halt { Order::default() } else { ride.go.steer(at, body.yaw, ride.speed, pace, short, free, dt) };
        if ride.go.backing() && behind(p, &town.solids, car, body) {
            ride.order.speed = 0.0;
        }
        if ride.speed > 2.0 && now >= ride.noise_at {
            // Traffic makes room for them as for a siren.
            ride.noise_at = now + 1.0;
            alarm.write(Alarm { at: body.at, kind: AlarmKind::Siren, by: Some(car), reach: SIREN_REACH });
        }
        vehicle.horn = !halt && free < 9.0 && now % 2.0 < 0.5;
    }
}

/// The way in that is farthest from the player and not too far from here.
fn home(p: &Army, at: Vec2, player: Vec2) -> Vec2 {
    let good = |q: Vec2| q.distance(player) - q.distance(at) * 0.7;
    let ways = p.roads.ways_in().into_iter().map(|w| w.0);
    ways.max_by(|a, b| good(*a).total_cmp(&good(*b))).unwrap_or(at + (at - player).normalize_or(Vec2::Y) * heli::COMES_FROM)
}

/// Moves the vehicles along their path.
pub fn roll(
    clock: Res<Clock>,
    town: Res<Town>,
    mut rides: Query<(&mut Body, &mut Ride, &Motion)>,
    others: Query<&Body, (With<Vehicle>, Without<Ride>)>,
) {
    let dt = clock.dt;
    for (mut body, mut ride, motion) in &mut rides {
        if *motion != Motion::Guided || dt <= 0.0 {
            continue;
        }
        if ride.speed == 0.0 && ride.order.speed == 0.0 {
            if body.velocity != Vec3::ZERO {
                body.velocity = Vec3::ZERO;
            }
            continue;
        }
        let from = flat(body.at);
        let (at, yaw, speed) = drive::roll(from, body.yaw, ride.speed, ride.order, ride.go.drive.accel, dt);
        let half = Vec2::new(body.half.x, body.half.z) * 0.95;
        let wall = |at: Vec2, yaw: f32| town.solids.rect_contact(at, ahead(yaw), half, body.at.y + 0.4, body.at.y + 1.4);
        let turns = body.yaw;
        // Also a corner that swings into something while it turns.
        if let Some(hit) = wall(at, yaw)
            && ((at - from).dot(hit.normal) < 0.0 || hit.depth > wall(from, turns).map_or(0.0, |w| w.depth) + 1e-3)
        {
            // Into a wall: stand, push clear of it, and try another way.
            let clear = from + hit.normal * hit.depth.min(0.1);
            (body.at.x, body.at.z, body.velocity) = (clear.x, clear.y, Vec3::ZERO);
            ride.speed = 0.0;
            if !ride.go.backing() {
                ride.go.pass();
            }
            continue;
        }
        let into = |at: Vec2, yaw: f32| {
            let near = others.iter().filter(|o| flat(o.at).distance(from) < 12.0);
            let depths = near.filter_map(|o| Some(deep(at, yaw, half, 0.0, (flat(o.at), o.yaw, Vec2::new(o.half.x, o.half.z)))?.depth));
            depths.fold(0.0, f32::max)
        };
        let dent = into(at, yaw);
        if dent > DENT && dent > into(from, turns) + 1e-3 {
            // Metal is as solid as a wall.
            (body.velocity, ride.speed) = (Vec3::ZERO, 0.0);
            if !ride.go.backing() && clock.seconds >= ride.push_until {
                ride.go.pass();
            }
            continue;
        }
        ride.speed = speed;
        let y = town.solids.ground(at, body.at.y + 0.6, 0.0);
        let v = (at - from) / dt;
        body.velocity = Vec3::new(v.x, 0.0, v.y);
        body.at = Vec3::new(at.x, y, at.y);
        body.yaw = yaw;
    }
}
