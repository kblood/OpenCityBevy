//! The roadblock, the depot, the guns on vehicles, the helicopter, smoke, and the marks on the map.

use super::{
    ARMY, Army, Boom, Doing, GUARDS, Out, Parked, Ride, Standing, Team, Trooper, hindrance, make_ride, make_soldier, piece,
    soldiers::round_ends,
};
use crate::{
    ahead, block,
    depot::{self, News, RESTOCK},
    facts::{Kind, PAINT},
    flat,
    guns::{self, Shell},
    heli::{self, Cue, Heli, Stage},
    squad::{Cry, SMOKE_RADIUS, SMOKE_TIME, WARNED},
    uniform,
    wants::{ArmyVehicle, Blast, Block, ClosedLanes, DepotEvent, DepotRules, Gunship, SetStars, SmokeCloud, Smokes},
};
use bevy::prelude::*;
use oc_city::collide::World as Solids;
use oc_contract::Cue as Voice;
use oc_contract::{
    Alarm, AlarmKind, Blip, BlipIcon, Blips, Body, Clock, Crash, Dead, Fx, Keeper, MakeCar, Motion, Notice, Owner, Release, Town, Turf,
    Vehicle, View,
};

/// What one round of the helicopter does to the player.
const AIR_ROUND: f32 = 9.0;
/// The barrier of the gate opens for army vehicles this near, and breaks when hit this hard.
const OPENS: f32 = 17.0;
const BREAKS: f32 = 4.0;
const UNDER: f32 = 5.0;
/// Seconds until the rotor of the helicopter turns at full speed.
const SPIN_UP: f32 = 4.0;

fn level(p: Vec2) -> Vec3 {
    Vec3::new(p.x, 0.0, p.y)
}

// ---- roadblock ----------------------------------------------------------------------------------------------------------

/// Metres a roadblock keeps off the army's own way to the player.
const ASIDE: f32 = 30.0;

/// Puts a roadblock on a road away from the player, or says why there is no place for it now.
pub fn block_road(
    commands: &mut Commands,
    out: &mut Out,
    p: &mut Army,
    solids: &Solids,
    view: (Vec3, Vec3),
    trucks: &[(Kind, u8)],
    now: f64,
) -> Result<(), String> {
    let heading = (p.going.length() > 3.0).then(|| crate::yaw_of(p.going));
    let why = std::cell::RefCell::new(std::collections::BTreeMap::<&str, u32>::new());
    let usable = |b: &block::Block| {
        let truck = b.trucks.iter().find_map(|(at, yaw)| hindrance(p, solids, view, *at, *yaw, Kind::Truck));
        let car = || p.cars.iter().any(|c| b.barriers.iter().any(|q| c.plan.holds(q.0, 1.6))).then_some("cars");
        let not = truck.or_else(car);
        not.inspect(|w| *why.borrow_mut().entry(*w).or_default() += 1).is_none()
    };
    // Not where the tanks and the next trucks come along, unless no other place is free: they would stand before it too.
    let start = p.depot.start;
    let comes = p.has_depot.then(|| super::vehicles::way(p, solids, start.at, start.yaw, flat(p.spot))).flatten();
    let aside = |b: &block::Block| comes.as_ref().is_none_or(|w| w.nearest(b.at).1 > ASIDE);
    let plan = block::plan(&p.roads, flat(p.spot), heading, |b| aside(b) && usable(b));
    let plan = plan.or_else(|_| block::plan(&p.roads, flat(p.spot), heading, usable));
    let mut plan = plan.map_err(|all| format!("{all} places near {:.0}, not free: {:?}", flat(p.spot), why.borrow()))?;
    // A tree or a lamp on the median closes its place by itself.
    let half = Vec2::new(block::BARRIER.x, block::BARRIER.z) / 2.0;
    plan.barriers.retain(|(at, yaw)| solids.rect_contact(*at, ahead(*yaw), half, 0.35, 1.5).is_none());
    p.next_team += 1;
    let team = p.next_team;
    p.teams.insert(team, Team { squad: crate::squad::Squad::new(1), jobs: vec![] });
    for (i, ((at, yaw), (kind, crew))) in plan.trucks.iter().zip(trucks).enumerate() {
        make_ride(commands, out, p, *kind, *crew, *at, *yaw, team, &plan.posts[i * 2..i * 2 + 2], now);
    }
    let concrete = |(at, yaw): &(Vec2, f32)| Block {
        centre: Vec3::new(at.x, block::BARRIER.y / 2.0, at.y),
        size: block::BARRIER,
        yaw: *yaw,
        colour: 0xA9A69A,
        solid: true,
    };
    out.blocks("shutter/block", plan.barriers.iter().map(concrete));
    p.block = Some(Standing { plan, since: now });
    Ok(())
}

/// Closes its lanes, and takes it away when it is of no more use.
pub fn roadblock(
    clock: Res<Clock>,
    view: Option<Res<View>>,
    mut army: ResMut<Army>,
    mut out: Out,
    mut lanes: ResMut<ClosedLanes>,
    mut rides: Query<&mut Ride>,
) {
    let p = &mut *army;
    let Some(mark) = p.mark else { return };
    let Some(b) = &p.block else {
        if !lanes.0.is_empty() {
            lanes.0.clear();
        }
        return;
    };
    if lanes.0.is_empty() {
        lanes.0.extend(b.plan.lanes.iter().cloned());
    }
    let here = flat(mark.at);
    let view = view.map_or((mark.at, Vec3::Z), |v| (v.eye, v.forward));
    let over = !p.hunt.on() || clock.seconds - b.since > block::LIFETIME || b.plan.past(flat(p.spot)) > block::PASSED;
    if over && rides.iter().any(|r| r.stands) {
        // The crews get in: after the player, or home.
        for mut ride in rides.iter_mut().filter(|r| r.stands) {
            (ride.stands, ride.out, ride.since) = (false, false, clock.seconds);
        }
    }
    if over && b.plan.at.distance(here) > 90.0 && !crate::in_picture(view.0, view.1, b.plan.at, 240.0) {
        out.blocks("shutter/block", std::iter::empty());
        p.block = None;
    }
}

// ---- depot --------------------------------------------------------------------------------------------------------------

pub fn depot(
    mut commands: Commands,
    clock: Res<Clock>,
    (view, turf): (Option<Res<View>>, Option<Res<Turf>>),
    rules: Res<DepotRules>,
    mut army: ResMut<Army>,
    mut out: Out,
    mut crashes: MessageReader<Crash>,
    parked: Query<(Entity, &Body, &Vehicle, &Parked, &Owner)>,
    guards: Query<(Entity, &Body, &Trooper, Has<Dead>)>,
    rides: Query<&Body, With<Ride>>,
) {
    let p = &mut *army;
    let now = clock.seconds;
    let gate = p.depot.gate;
    let rammed = crashes.read().any(|c| c.speed > BREAKS && flat(c.at).distance(gate) < 6.5);
    if !p.has_depot {
        return;
    }
    // The barrier.
    p.boom = match p.boom {
        Boom::Broken { until } if now < until => p.boom,
        _ if rammed && p.boom == Boom::Shut => {
            out.noise("metal_medium", Vec3::new(gate.x, 1.0, gate.y));
            out.effect(Fx::Dust, Vec3::new(gate.x, 0.8, gate.y), Vec3::Y, 1.5);
            Boom::Broken { until: now + RESTOCK }
        }
        _ if p.watch.welcome() || rides.iter().any(|b| flat(b.at).distance(gate) < OPENS) => Boom::Open { until: now + 3.0 },
        // It never comes down on the player's car.
        Boom::Open { until } if now < until || p.mark.is_some_and(|m| flat(m.at).distance(gate) < UNDER) => p.boom,
        _ => Boom::Shut,
    };
    let shut = p.boom == Boom::Shut;
    if p.boom_drawn != Some(shut) {
        p.boom_drawn = Some(shut);
        out.blocks("shutter/boom", p.depot.boom.iter().filter(|_| shut).map(piece));
    }

    let Some(mark) = p.mark else { return };
    let here = flat(mark.at);
    let view = view.map_or((mark.at, Vec3::Z), |v| (v.eye, v.forward));
    let off = p.depot.middle().distance(here);
    if !p.stocked && off < depot::NEAR.0 {
        let hidden = |at: Vec2| at.distance(here) > 60.0 && !crate::in_picture(view.0, view.1, at, 240.0);
        let mut points = p.depot.bays.iter().map(|b| b.at).chain(p.depot.guards.iter().map(|g| g[0]));
        if (points.all(hidden) || off > 250.0) && Turf::fills_flat(turf.as_deref(), p.depot.middle()) {
            stock(&mut commands, &mut out, p, now);
        }
    } else if p.stocked && off > depot::NEAR.1 && !Turf::friend_within(turf.as_deref(), p.depot.middle(), depot::NEAR.1) {
        p.stocked = false;
        parked.iter().filter(|c| c.4.0 == ARMY).for_each(|c| commands.entity(c.0).try_despawn());
        guards.iter().filter(|g| g.2.guard.is_some()).for_each(|g| commands.entity(g.0).try_despawn());
    }

    p.watch.rules(rules.quiet, rules.guests);
    let mut took = None;
    for (car, _, vehicle, bay, owner) in &parked {
        // Core takes a vehicle over as soon as the player opens its door, so whose it is says nothing yet.
        if vehicle.seats[0] == Some(mark.who) {
            took = Some((car, bay));
        } else if owner.0 != ARMY && vehicle.seats[0].is_some() {
            commands.entity(car).remove::<Parked>();
        }
    }
    let mut seen = false;
    for (_, body, t, dead) in &guards {
        let Some(i) = t.guard else { continue };
        if dead && p.fell[i] < t.dead_since.unwrap_or(now) {
            p.fell[i] = now;
            // Also one who made no sound: a guest who does that is none.
            p.noise |= rules.guests;
        }
        // Outside the fence they talk to whoever comes near; inside they have to see somebody.
        seen |= !dead && (t.sees || p.depot.off(here) >= 0.0 && flat(body.at).distance(here) < 16.0);
    }
    let seen = seen && !mark.dead;
    let notice = depot::Notice { now, at: here, seen, noise: std::mem::take(&mut p.noise), took: took.map(|t| t.0.to_bits()) };
    let siren = Vec3::new(p.depot.middle().x, 6.0, p.depot.middle().y);
    let guard = || {
        let up = guards.iter().filter(|g| g.2.guard.is_some() && !g.3).map(|g| (g.0, flat(g.1.at).distance(here)));
        up.min_by(|a, b| a.1.total_cmp(&b.1)).map(|g| g.0)
    };
    for news in p.watch.step(&p.depot, &notice) {
        match news {
            News::Call => {
                out.warn("Guard", "Coastal Reserve ground. Turn round and walk away.");
                out.voice(guard(), Voice::MoveAlong);
            }
            News::Entered => {
                out.more.depot.write(DepotEvent::Entered);
            }
            News::Alarm(stars) => {
                p.sighted(&mark, now);
                out.more.stars.write(SetStars { stars });
                out.more.depot.write(DepotEvent::Alarm);
                out.say("Guard", "Intruder in the depot! Alarm!");
                out.voice(guard(), Voice::Threat);
                out.notice.write(Notice { text: "MILITARY AREA".into(), big: false, answer: false });
                out.alarm.write(Alarm { at: siren, kind: AlarmKind::Siren, by: None, reach: 150.0 });
                out.noise("scanner", siren);
            }
            News::Stolen(_) => {
                let Some((car, bay)) = took else { continue };
                p.taken[bay.bay] = now;
                commands.entity(car).remove::<Parked>();
                out.more.depot.write(DepotEvent::Stolen { car, model: bay.model });
                out.release.write(Release { entity: car, to: "core" });
            }
            News::Away(car) => {
                out.more.depot.write(DepotEvent::Away { car: Entity::from_bits(car) });
            }
        }
    }
}

/// Guards and vehicles, but for those who fell or were taken lately.
fn stock(commands: &mut Commands, out: &mut Out, p: &mut Army, now: f64) {
    p.stocked = true;
    for (i, bay) in p.depot.bays.clone().iter().enumerate() {
        if now - p.taken[i] < RESTOCK {
            continue;
        }
        let kind = depot::kind(bay);
        let facts = kind.facts();
        let car = commands.spawn_empty().id();
        out.make_car.write(MakeCar {
            entity: car,
            owner: ARMY,
            model: facts.id.into(),
            paint: PAINT,
            keeper: Keeper::Nobody,
            at: Vec3::new(bay.at.x, 0.0, bay.at.y),
            yaw: bay.yaw,
            motion: Motion::Still,
        });
        commands
            .entity(car)
            .try_insert((Parked { bay: i, model: facts.id }, ArmyVehicle { kind, yaw: 0.0, pitch: 0.0, armour: facts.armour }));
    }
    for (i, round) in p.depot.guards.clone().iter().enumerate() {
        if now - p.fell[i] >= RESTOCK {
            let yaw = -std::f32::consts::FRAC_PI_2;
            make_soldier(commands, out, p, round[0], yaw, GUARDS, uniform::GUARD, |t| t.guard = Some(i));
        }
    }
}

// ---- guns on vehicles ---------------------------------------------------------------------------------------------------

pub fn gunners(
    clock: Res<Clock>,
    town: Res<Town>,
    mut army: ResMut<Army>,
    mut out: Out,
    mut rides: Query<(Entity, &Body, &mut Ride, &mut ArmyVehicle)>,
) {
    let p = &mut *army;
    let (now, dt) = (clock.seconds, clock.dt);
    let Some(mark) = p.mark else { return };
    let trail = p.unseen(now);
    for (me, body, mut ride, mut shown) in &mut rides {
        let ride = &mut *ride;
        let Some(gun) = ride.kind.facts().turret else { continue };
        // The driver cannot do both.
        let gunner = ride.crew.iter().skip(1).copied().find(|c| p.person(*c).is_some_and(|f| !f.dead && f.car == Some(me)));
        let on = p.hunt.on() && ride.doing == Doing::Fight && !mark.dead && gunner.is_some();
        let target = match () {
            _ if !on => None,
            _ if ride.sees => Some(mark.chest()),
            _ if trail < 4.0 => Some(p.spot + Vec3::Y),
            _ => None,
        };
        let ahead_of = body.at + Vec3::Y * gun.gun.y + level(ahead(body.yaw) * 40.0);
        let off = ride.aim.turn(&gun, body.at, body.yaw, target.unwrap_or(ahead_of), dt);
        let next = ArmyVehicle { yaw: ride.aim.yaw, pitch: ride.aim.pitch, ..*shown };
        shown.set_if_neq(next);
        let (Some(target), Some(gunner)) = (target, gunner) else {
            ride.cannon.step(now, None, false, false);
            if trail > 20.0 {
                ride.warned = None;
            }
            continue;
        };
        let far = body.at.distance(target);
        if ride.warned.is_none() && ride.sees && far < 80.0 {
            ride.warned = Some(now);
            out.cry(p, Some(gunner), Cry::Warn, now);
        }
        let may = ride.warned.is_some_and(|t| now - t > WARNED) && !mark.gave_up;
        let (from, way) = ride.aim.muzzle(&gun, body.at, body.yaw);
        if ride.kind == Kind::Tracked {
            // Where a shell would end now, which is not always at the target.
            let marks = p.targets(me);
            let lands = |to: Vec3| guns::trace(&town.solids, &marks, from, (to - from).normalize_or(way), 140.0).0;
            let safe = may && {
                let end = lands(mark.at + Vec3::Y * 0.4);
                let lonely = |at: Vec2| p.others(me).all(|o| o.distance(at) > guns::SHELL_CLEAR);
                end.distance(mark.at) < guns::SHELL_OFF && far > guns::SHELL_NEAR && lonely(flat(mark.at)) && lonely(flat(end))
            };
            match ride.cannon.step(now, ride.sees.then_some(mark.at), off < 0.12, safe) {
                Some(Shell::Announce) => {
                    out.warn("Loudspeaker", "Main gun! Everybody down!");
                    out.noise("reload_in", from);
                }
                Some(Shell::Fire(to)) => {
                    let line = (to + Vec3::Y * 0.4 - from).normalize_or(way);
                    let end = lands(to + Vec3::Y * 0.4);
                    out.effect(Fx::Muzzle, from, line, 5.0);
                    out.effect(Fx::Smoke, from, line, 2.0);
                    out.effect(Fx::Tracer, from, end - from, 2.0);
                    out.noise("cannon", from);
                    out.alarm.write(Alarm { at: from, kind: AlarmKind::Gunshot, by: Some(me), reach: 160.0 });
                    out.more.blast.write(Blast { at: end, by: Some(gunner), size: guns::SHELL });
                }
                None => {}
            }
            continue;
        }
        let clear = p.free_line(me, flat(from), flat(target), 0.9, 0.04);
        if ride.bursts.step(now, may && clear && off < 0.07 && (4.0..guns::RANGE).contains(&far)) {
            // At a place nobody shows up any more it only keeps heads down.
            let wide = if ride.sees { 0.024 } else { 0.06 };
            let jitter = Vec3::new(p.dice.between(-wide, wide), p.dice.between(-wide, wide) * 0.7, p.dice.between(-wide, wide));
            let line = (way + jitter).normalize_or(way);
            let (end, hit) = guns::trace(&town.solids, &p.targets(me), from, line, guns::RANGE);
            if hit.is_some_and(|w| w != mark.who && p.person(w).is_some()) {
                // Somebody far down the street: the gunner lets go for a moment.
                continue;
            }
            round_ends(p, &mut out, gunner, from, end, hit, guns::ROUND_PLAYER);
            out.alarm.write(Alarm { at: from, kind: AlarmKind::Gunshot, by: Some(gunner), reach: 90.0 });
        }
    }
}

// ---- helicopter ---------------------------------------------------------------------------------------------------------

/// The helicopter's own state.
#[derive(Component)]
pub struct Ship(pub Heli, Option<f64>, f64);

/// Off the pad of the depot when nobody is near to see it appear, else in from outside.
pub fn take_off(commands: &mut Commands, p: &mut Army, solids: &Solids, view: (Vec3, Vec3), here: Vec2) {
    let pad = p.depot.pad;
    let goal = flat(p.spot);
    let hidden = pad.distance(here) > 200.0 && !crate::in_picture(view.0, view.1, pad, 300.0);
    let at = if p.has_depot && hidden && !p.watch.alarm {
        Vec3::new(pad.x, 0.0, pad.y)
    } else {
        // Behind the camera, wherever they look for the player, and never in a tower.
        let back = -flat(view.1).normalize_or(Vec2::Y);
        let q = here + back * heli::COMES_FROM;
        Vec3::new(q.x, solids.ground(q, 500.0, 6.0).max(60.0) + 25.0, q.y)
    };
    let h = Heli::new(at, goal);
    let body = Body { at: h.at, yaw: h.yaw, velocity: Vec3::ZERO, half: Vec3::new(1.4, 1.6, 5.0) };
    commands.spawn((body, Owner(ARMY), Ship(h, None, 0.0), Gunship { rotor: if at.y > 1.0 { 1.0 } else { 0.0 }, ..Gunship::default() }));
}

pub fn helicopter(
    mut commands: Commands,
    clock: Res<Clock>,
    town: Res<Town>,
    view: Option<Res<View>>,
    mut army: ResMut<Army>,
    mut out: Out,
    mut ships: Query<(Entity, &mut Body, &mut Ship, &mut Gunship)>,
) {
    let p = &mut *army;
    let (now, dt) = (clock.seconds, clock.dt);
    let hurt = std::mem::take(&mut p.heli_hurt);
    let Some(mark) = p.mark else { return };
    let goal = flat(p.spot);
    let gun = Kind::Heli.facts().turret;
    for (me, mut body, mut ship, mut shown) in &mut ships {
        if let Some(down) = ship.1 {
            // The wreck lies there until nobody looks.
            let view = view.as_ref().map_or((mark.at, Vec3::Z), |v| (v.eye, v.forward));
            let at = flat(body.at);
            if now - down > 60.0 && at.distance(flat(mark.at)) > 150.0 && !crate::in_picture(view.0, view.1, at, 260.0) {
                out.blocks("shutter/wreck", std::iter::empty());
                commands.entity(me).try_despawn();
            }
            continue;
        }
        let h = &mut ship.0;
        h.hurt(hurt);
        if !p.hunt.on() {
            h.leave();
        }
        if h.gone() {
            commands.entity(me).try_despawn();
            continue;
        }
        let way = match h.stage {
            Stage::Pass { way, .. } => way,
            _ => (goal - flat(h.at)).normalize_or(Vec2::Y),
        };
        let line = match h.stage {
            Stage::Pass { spot, .. } => spot,
            _ => goal,
        };
        let lonely = guns::clear_of(line - way * 18.0, line, p.others(me), 3.0, 0.02);
        let open = lonely && !mark.gave_up && !mark.dead;
        let seen = heli_sees(p, &town.solids, h.at, &mark, now) || p.unseen(now) < 2.0;
        let mut dice = p.dice;
        let cue = h.step(now, dt, &town.solids, goal, seen, open, || dice.unit());
        p.dice = dice;
        let from = h.at + Vec3::Y * 0.6 + level(ahead(h.yaw) * 3.0);
        match cue {
            Some(Cue::Warn) => {
                out.warn("Loudspeaker", "This is the Coastal Reserve. Drop your weapon and lie down, or we open fire!");
                out.voice(Some(me), Voice::LastWarning);
                super::soldiers::clear_street(p, &mut out, None, goal, now);
            }
            Some(Cue::Attack) => {
                out.warn("Loudspeaker", "Attack run! Clear the street!");
                super::soldiers::clear_street(p, &mut out, None, goal, now);
            }
            Some(Cue::Round(to)) => {
                let to = Vec3::new(to.x, p.spot.y + 0.1, to.y);
                let line = (to - from).normalize_or(Vec3::NEG_Y);
                let (end, hit) = guns::trace(&town.solids, &p.targets(me), from, line, 160.0);
                round_ends(p, &mut out, me, from, end, hit, AIR_ROUND);
                out.alarm.write(Alarm { at: end, kind: AlarmKind::Gunshot, by: Some(me), reach: 90.0 });
            }
            Some(Cue::Falls) => {
                out.radio("The army helicopter is hit. It is going down!");
                out.noise("explosion", h.at);
            }
            Some(Cue::Splash) => {
                out.effect(Fx::Splash, h.at.with_y(crate::SEA), Vec3::Y, 3.0);
            }
            Some(Cue::Crash) => {
                if h.at.y > crate::SEA - 0.5 {
                    out.more.blast.write(Blast { at: h.at + Vec3::Y * 0.5, by: None, size: 1.5 });
                    out.effect(Fx::Blast, h.at, Vec3::Y, 2.0);
                }
                // The wreck is drawn from the model; this makes it solid.
                let nose = ahead(h.yaw);
                let solid = |along: f32, size: Vec3| Block {
                    centre: h.at + Vec3::new(nose.x * along, size.y / 2.0, nose.y * along),
                    size,
                    yaw: h.yaw,
                    colour: 0x2B2A26,
                    solid: true,
                };
                out.blocks("shutter/wreck", [solid(0.2, Vec3::new(1.3, 1.5, 5.4)), solid(-4.5, Vec3::new(0.4, 0.9, 4.0))].into_iter());
            }
            None => {}
        }
        let low = h.health < heli::HEALTH * heli::SMOKES;
        *body = Body { at: h.at, yaw: h.yaw, velocity: h.velocity, half: body.half };
        let down = h.stage == Stage::Down;
        // On the pad it has to spin up.
        let rotor = if down { 0.0 } else { (shown.rotor + dt / SPIN_UP).min(1.0) };
        let mut next = Gunship { nose: h.nose, bank: h.bank, rotor, smoking: low, wreck: down, ..*shown };
        if let Some(gun) = gun {
            let mut aim = guns::Aim { yaw: shown.gun_yaw, pitch: shown.gun_pitch };
            aim.turn(&gun, body.at, body.yaw, p.spot, dt);
            (next.gun_yaw, next.gun_pitch) = (aim.yaw, aim.pitch);
        }
        shown.set_if_neq(next);
        if down {
            ship.1 = Some(now);
        } else if low && body.at.y > crate::SEA && now >= ship.2 {
            ship.2 = now + 0.25;
            out.effect(Fx::Smoke, body.at + Vec3::Y * 2.2, Vec3::Y, 1.2);
        }
    }
}

/// Flatter than this they look into trees and under roofs, and see nothing. Rise per metre.
const STEEP: f32 = 0.3;
const GLIMPSE: f64 = 0.7;

/// The crew looks down: roofs, water and smoke hide the player.
pub(super) fn heli_sees(p: &mut Army, solids: &Solids, at: Vec3, mark: &super::Mark, now: f64) -> bool {
    let steep = at.y - mark.at.y > flat(at).distance(flat(mark.at)) * STEEP;
    let hidden = mark.hides.under_water || mark.hides.indoors;
    let view =
        p.hunt.on() && !mark.dead && !hidden && steep && at.distance(mark.at) < 130.0 && p.sight(solids, at + Vec3::Y * 0.8, mark.chest());
    p.ship_since = if view { p.ship_since.or(Some(now)) } else { None };
    // A glimpse between two roofs is not enough.
    let sees = p.ship_since.is_some_and(|t| now - t > GLIMPSE);
    if sees {
        p.ship_saw = now;
        p.sighted(mark, now);
    }
    sees
}

// ---- smoke and map ------------------------------------------------------------------------------------------------------

pub fn smoke(
    mut commands: Commands,
    clock: Res<Clock>,
    mut army: ResMut<Army>,
    mut out: Out,
    mut puff: Local<f64>,
    mut clouds: Query<(Entity, &Body, &mut SmokeCloud)>,
    others: Res<Smokes>,
) {
    let p = &mut *army;
    if others.is_changed() {
        p.haze.clone_from(&others.0);
    }
    let now = clock.seconds;
    for s in &mut p.smokes {
        let age = (now - s.1) as f32;
        s.2 = SMOKE_RADIUS * (age / 2.5).min(1.0) * ((SMOKE_TIME as f32 - age) / 2.0).clamp(0.0, 1.0);
        if !clouds.iter().any(|c| c.1.at == s.0) {
            let body = Body { at: s.0, ..Body::default() };
            commands.spawn((body, Owner(ARMY), SmokeCloud { size: s.2 }));
        }
    }
    p.smokes.retain(|s| now - s.1 < SMOKE_TIME);
    for (it, body, mut cloud) in &mut clouds {
        match p.smokes.iter().find(|s| s.0 == body.at) {
            Some(s) => {
                cloud.set_if_neq(SmokeCloud { size: s.2 });
            }
            None => commands.entity(it).try_despawn(),
        }
    }
    if now >= *puff && !p.smokes.is_empty() {
        *puff = now + 0.12;
        for i in 0..p.smokes.len() {
            let (at, _, size) = p.smokes[i];
            let off = ahead(p.dice.between(-3.1, 3.1)) * p.dice.between(0.0, size * 0.8);
            // Many small puffs: those are pale, and one from 0.8 on is black like burning oil.
            let from = at + Vec3::new(off.x, p.dice.between(0.3, 1.8), off.y);
            out.effect(Fx::Smoke, from, Vec3::Y * 0.6, (size * 0.6).clamp(0.4, 0.78));
        }
    }
}

/// Vehicles and the helicopter on the map while they hunt.
pub fn blips(army: Res<Army>, blips: Option<ResMut<Blips>>, rides: Query<(Entity, &Body, &Ride)>, ships: Query<(&Body, &Gunship)>) {
    let Some(mut blips) = blips else { return };
    blips.0.retain(|key, _| !key.starts_with("army:"));
    let Some(mark) = army.mark else { return };
    if !army.hunt.active() {
        return;
    }
    let mut put = |key: String, at: Vec3| blips.0.insert(format!("army:{key}"), Blip { at, icon: BlipIcon::Enemy, far: false });
    for (car, body, _) in rides.iter().filter(|r| r.1.at.distance(mark.at) < 260.0) {
        put(format!("car:{}", car.to_bits()), body.at);
    }
    for (body, _) in ships.iter().filter(|s| !s.1.wreck) {
        put("air".into(), body.at.with_y(0.0));
    }
}
