//! The helicopter in the game: when it comes, what its crew says and does, and what happens when somebody shoots at it.

use super::{Mark, Out, POLICE, Police};
use crate::{
    ahead,
    crimes::Offence,
    flat,
    force::{hold_back, in_picture},
    heli::{self, Gun, Gunner, Heli, Hit, State, Sweep, Task, compass},
    over_water, right,
    sight::{Eye, Sighting},
    wanted::OFFICER_CALL,
    wants::{Helicopter, HitCar, PAD, SendAir},
    yaw_of,
};
use bevy::prelude::*;
use oc_contract::{Aircraft, Alarm, AlarmKind, Body, Clock, Fired, Fx, Harm, Held, Hurt, Owner, Rocket, Role, Rotorcraft, Town, View};

/// Seconds between two calls over the loudspeaker, and between two reports to the cars.
const HAIL: f64 = 12.0;
const REPORT: f64 = 14.0;
/// What a round does to somebody on foot, and to a car.
const ROUND: (f32, f32) = (7.0, 4.0);
/// Nobody else may be this near the target.
const BESIDE: f32 = 3.0;
/// A wreck lies this long before it may be taken away.
const WRECK: f32 = 45.0;
/// From the pad if nobody looks there; else it comes from this far outside.
const FROM_AFAR: f32 = 340.0;
/// One that a story calls comes from this far, and one that flies already is good enough within it.
const FROM_NEAR: f32 = 200.0;
const CRASH_REACH: f32 = 6.0;

/// The helicopter's own state.
#[derive(Component)]
pub struct Pilot {
    pub heli: Heli,
    pub eye: Sighting,
    pub clear: bool,
    pub look_at: f64,
    sweep: Sweep,
    gunner: Gunner,
    /// A story called it.
    called: bool,
    /// Whether the crew had the suspect in view a moment ago.
    had: bool,
    next_hail: f64,
    next_report: f64,
    next_puff: f64,
}

/// What is in the way at a point, from above.
fn roof(town: &Town, p: Vec2) -> f32 {
    // It floats down to the water, not to the bottom.
    town.solids.ground(p, 400.0, 2.0).max(crate::SEA)
}

/// The same with the trees, for whoever flies on.
fn over(town: &Town, p: Vec2) -> f32 {
    roof(town, p).max(town.solids.treetop(p, 2.0))
}

fn manner(mark: &Mark) -> &'static str {
    match () {
        _ if mark.flies && mark.car.is_some() => "in the air",
        _ if mark.swims && mark.car.is_some() => "in a boat",
        _ if mark.swims => "in the water",
        _ if mark.car.is_some() => "in a car",
        _ => "on foot",
    }
}

pub fn helicopter(
    mut commands: Commands,
    clock: Res<Clock>,
    town: Res<Town>,
    view: Option<Res<View>>,
    asked: Res<SendAir>,
    mut police: ResMut<Police>,
    mut out: Out,
    mut helis: Query<(Entity, &mut Body, &mut Pilot, &mut Helicopter)>,
) {
    let p = &mut *police;
    p.air_came &= asked.0.is_some();
    let Some(mark) = p.mark.clone() else { return };
    let (now, dt) = (clock.seconds, clock.dt);
    let here = flat(mark.at);
    let (eye, forward) = view.map_or((mark.at, Vec3::Z), |v| (v.eye, v.forward));
    let unseen = |q: Vec2| q.distance(here) > 70.0 && !in_picture(eye, forward, q, 600.0);
    let stars = if p.busted.is_some() { 0 } else { p.level.stars() };
    let pad = Vec3::new(PAD.0.x, town.solids.ground(PAD.0, 400.0, 0.0), PAD.0.y);
    let call = asked.0.filter(|_| stars >= heli::FROM_STARS);
    let mut flying = false;
    for (it, mut body, mut pilot, mut shown) in &mut helis {
        let pilot = &mut *pilot;
        let was = pilot.heli.state;
        if let Some(call) = call
            && !p.air_came
            && matches!(was, State::Flying | State::Landed)
        {
            let q = flat(body.at);
            if pilot.heli.fit() && (q.distance(call.at) < FROM_NEAR || !unseen(q)) {
                (p.air_came, pilot.called, pilot.next_report) = (true, true, now);
            } else if unseen(q) {
                // At the other end of the city: another one is nearer.
                commands.entity(it).try_despawn();
                continue;
            }
        }
        // It came for the story and goes with it.
        let done = pilot.called && asked.0.is_none();
        pilot.heli.called = pilot.called && !done;
        // Where the story sends it, until its crew sees for itself.
        let sent = call.filter(|_| pilot.called);
        let sent = sent.map(|c| Task::Follow { at: Vec3::new(c.at.x, roof(&town, c.at), c.at.y), velocity: c.velocity });
        let lead = p.level.last_known().filter(|_| stars > 0 && !done);
        let task = lead.map(|lead| match (p.level.area(), sent) {
            _ if p.level.identified() => Task::Follow { at: mark.at, velocity: mark.velocity },
            (_, Some(sent)) => sent,
            // Just gone: the light stays there for a moment.
            (Some((_, reach)), _) if !pilot.eye.knows => {
                let mut dice = p.dice;
                let from = (flat(lead), p.level.heading());
                let (at, yaw) = pilot.sweep.step(dt, &p.roads, flat(body.at), from, reach, |n| dice.roll() as usize % n);
                p.dice = dice;
                Task::Search { at, yaw }
            }
            _ => Task::Follow { at: lead, velocity: Vec2::ZERO },
        });
        pilot.heli.step(dt, stars, task, pad, |q| roof(&town, q), |q| over(&town, q));
        let h = pilot.heli;
        *body = Body { at: h.at, yaw: h.yaw, velocity: h.velocity, half: body.half };
        let (turns, wreck) = (matches!(h.state, State::Flying | State::Falling(_)), matches!(h.state, State::Down(_)));
        let sees = h.works() && pilot.clear && pilot.eye.knows;
        shown.set_if_neq(Helicopter { beam: h.beam, lit: h.lit, pitch: h.pitch, roll: h.roll, turns, wreck, sees });
        flying |= matches!(h.state, State::Flying | State::Landed);
        smoke(pilot, &mut out, now);
        match h.state {
            State::Down(_) if was != h.state && matches!(was, State::Falling(_)) => crash(p, it, h.at, &mut out),
            State::Landed if unseen(flat(h.at)) => commands.entity(it).try_despawn(),
            State::Down(t) if t > WRECK && unseen(flat(h.at)) || h.at.y < -7.0 => commands.entity(it).try_despawn(),
            _ => {}
        }
        if h.works() {
            crew(p, pilot, it, &mark, stars, &mut out, now);
        } else {
            pilot.had = false;
        }
    }
    // One at a time, and only so many in a hunt.
    let called = call.is_some() && !p.air_came;
    if stars < heli::FROM_STARS || flying || !called && (p.helis >= heli::PER_HUNT || p.level.last_known().is_none()) {
        p.heli_at = None;
        return;
    }
    if !called {
        if p.heli_at.is_none() {
            out.radio("Air unit requested.");
        }
        let due = *p.heli_at.get_or_insert(now + if p.helis == 0 { heli::CALL } else { heli::AGAIN });
        if now < due {
            return;
        }
    }
    let mut h = if !called && unseen(PAD.0) {
        Heli::on_pad(pad, PAD.1)
    } else {
        // Behind the player's back, far outside.
        let from = yaw_of(-flat(forward)) + p.dice.between(-0.5, 0.5);
        let q = here + ahead(from) * if called { FROM_NEAR } else { FROM_AFAR };
        Heli::new(Vec3::new(q.x, roof(&town, q).max(heli::ALTITUDE) + 25.0, q.y), from + std::f32::consts::PI)
    };
    p.heli_at = None;
    if called {
        // It has been under way for a while, and is not one of those that a hunt has anyway.
        let way = ahead(h.yaw) * 30.0;
        (p.air_came, h.velocity) = (true, Vec3::new(way.x, 0.0, way.y));
    } else {
        p.helis += 1;
    }
    let body = Body { at: h.at, yaw: h.yaw, velocity: Vec3::ZERO, half: Vec3::new(0.9, 1.4, 4.0) };
    let pilot = Pilot {
        heli: h,
        eye: Sighting::new(Eye::Air),
        clear: false,
        look_at: 0.0,
        sweep: Sweep::default(),
        gunner: Gunner::default(),
        called,
        had: false,
        next_hail: 0.0,
        next_report: 0.0,
        next_puff: 0.0,
    };
    commands.spawn((body, Owner(POLICE), pilot, Helicopter { beam: h.at, turns: true, ..Helicopter::default() }));
    out.air("Air unit is on its way.");
}

fn smoke(pilot: &mut Pilot, out: &mut Out, now: f64) {
    let h = &pilot.heli;
    let falls = matches!(h.state, State::Falling(_));
    let smokes = match h.state {
        State::Down(t) => t < WRECK && !over_water(flat(h.at)),
        State::Landed => false,
        _ => h.health < heli::HEALTH * heli::SMOKES,
    };
    if !smokes || now < pilot.next_puff {
        return;
    }
    let share = h.health / heli::HEALTH;
    pilot.next_puff = now + if falls { 0.08 } else { 0.2 + 0.2 * share as f64 };
    let at = h.at + Vec3::Y * 1.1;
    out.fx(Fx::Smoke, at, Vec3::Y, 1.6 - share);
    if falls {
        out.fx(Fx::Flame, at, Vec3::Y, 0.8);
    }
}

fn crash(p: &Police, it: Entity, at: Vec3, out: &mut Out) {
    if over_water(flat(at)) {
        out.fx(Fx::Splash, at, Vec3::Y, 2.0);
        return;
    }
    out.fx(Fx::Blast, at, Vec3::Y, 1.0);
    out.fx(Fx::Dust, at, Vec3::Y, 2.0);
    out.alarm.write(Alarm { at, kind: AlarmKind::Crash, by: Some(it), reach: 150.0 });
    for f in p.folk.iter().filter(|f| !f.dead) {
        let way = f.at - at;
        if way.length() < CRASH_REACH {
            let amount = 60.0 * (1.0 - way.length() / CRASH_REACH) + 10.0;
            let push = way.normalize_or(Vec3::Y) * 4.0;
            out.hurt.write(Hurt { who: f.who, by: None, amount, how: Harm::Blast, at: f.at, push });
        }
    }
}

/// What the crew says to the cars and to the suspect, and the gunner.
fn crew(p: &mut Police, pilot: &mut Pilot, me: Entity, mark: &Mark, stars: u8, out: &mut Out, now: f64) {
    let sees = p.from_above;
    let calm = mark.gave_up || p.arrest.is_some();
    if sees && now >= pilot.next_report {
        pilot.next_report = now + REPORT;
        let heading = p.level.heading().filter(|_| mark.velocity.length() > 2.0).map(|h| format!(", heading {}", compass(h)));
        out.air(format!("Suspect in sight, {}{}.", manner(mark), heading.unwrap_or_default()));
        pilot.next_hail = pilot.next_hail.max(now + 3.0);
    } else if pilot.had && !pilot.eye.knows {
        let place = if super::boats::at_sea(mark.at) { "bay" } else { "streets" };
        out.air(format!("Lost sight of the suspect. Searching the {place}."));
        pilot.next_report = now + 1.0;
    }
    pilot.had = pilot.eye.knows;
    let target = mark.at + Vec3::Y * 0.9;
    let far = pilot.heli.at.distance(target);
    let mut others = p.folk.iter().filter(|f| f.who != mark.who && !f.dead && (f.car.is_none() || f.car != mark.car));
    let clear = far < 95.0 && others.all(|f| f.at.distance(mark.at) > BESIDE);
    let burns = mark.car.and_then(|c| p.car(c)).is_some_and(|c| c.burns);
    let may = stars >= heli::GUNS_FROM && !calm && !burns && hold_back(&p.fronts, flat(pilot.heli.at), flat(mark.at)).is_none();
    match pilot.gunner.think(now, may, sees, clear) {
        Gun::Warn => {
            pilot.next_hail = now + HAIL;
            out.hail("Stop now, or we will open fire!");
        }
        Gun::Fire => shoot(p, pilot, me, mark, target, far, out),
        _ if sees && !calm && now >= pilot.next_hail => {
            pilot.next_hail = now + HAIL;
            out.hail(match () {
                _ if mark.car.is_none() => "This is the police! Stay where you are and raise your hands!",
                _ if mark.flies => "This is the police! Land your aircraft now!",
                _ if mark.swims => "This is the police! Stop your boat!",
                _ => "This is the police! Stop the vehicle and get out!",
            });
        }
        _ => {}
    }
}

fn shoot(p: &mut Police, pilot: &Pilot, me: Entity, mark: &Mark, target: Vec3, far: f32, out: &mut Out) {
    // From the side that faces them, outside the glass.
    let h = &pilot.heli;
    let side = right(h.yaw) * if right(h.yaw).dot(flat(mark.at - h.at)) < 0.0 { -1.1 } else { 1.1 } - ahead(h.yaw) * 0.5;
    let from = h.at + Vec3::new(side.x, 0.0, side.y);
    let speed = (mark.velocity - flat(pilot.heli.velocity)).length().min(mark.velocity.length());
    let hits = p.dice.unit() < heli::chance(far, speed);
    let to = if hits {
        target
    } else {
        // Beside them, into the ground.
        let off = ahead(p.dice.between(-3.1, 3.1)) * p.dice.between(1.2, 2.6);
        mark.at + Vec3::new(off.x, 0.0, off.y)
    };
    let way = to - from;
    let push = way.normalize_or(Vec3::NEG_Y);
    match mark.car {
        _ if !hits => out.fx(if mark.swims { Fx::Splash } else { Fx::Dust }, to, Vec3::Y, 0.4),
        Some(car) => {
            out.hit_car.write(HitCar { car, by: me, amount: ROUND.1, at: to, way: push });
            out.fx(Fx::Spark, to, -push, 0.6);
        }
        None => {
            out.hurt.write(Hurt { who: mark.who, by: Some(me), amount: ROUND.0, how: Harm::Shot, at: to, push });
        }
    }
    out.fired.write(Fired { by: me, from, to, hit: hits.then_some(mark.car.unwrap_or(mark.who)) });
    out.fx(Fx::Muzzle, from, push, 1.0);
    out.fx(Fx::Tracer, from, way, 1.0);
    out.alarm.write(Alarm { at: from, kind: AlarmKind::Gunshot, by: Some(me), reach: 150.0 });
}

/// Shots and explosions that hit the helicopter.
pub fn hits(
    clock: Res<Clock>,
    town: Res<Town>,
    held: Option<Res<Held>>,
    mut police: ResMut<Police>,
    mut news: ParamSet<(MessageReader<Fired>, MessageReader<Alarm>, Out, MessageReader<Rocket>)>,
    mut helis: Query<(Entity, &mut Pilot)>,
    mut aircraft: ResMut<Aircraft>,
) {
    let p = &mut *police;
    let now = clock.seconds;
    let shots: Vec<Fired> = news.p0().read().copied().collect();
    let blasts: Vec<Alarm> = news.p1().read().filter(|a| a.kind == AlarmKind::Blast).copied().collect();
    let rockets: Vec<Rocket> = news.p3().read().copied().collect();
    // What the rockets in the air may steer for: the helicopters that still fly.
    aircraft.0 = helis
        .iter()
        .filter(|(_, p)| matches!(p.heli.state, State::Flying))
        .map(|(_, p)| Rotorcraft { at: p.heli.at, velocity: p.heli.velocity, hull: p.heli.hull() })
        .collect();
    let Some(mark) = p.mark.clone() else { return };
    let mut out = news.p2();
    for (it, mut pilot) in &mut helis {
        let h = pilot.heli;
        let mut taken: Vec<(Entity, f32)> = vec![];
        for shot in shots.iter().filter(|s| s.by != it && h.touched(s.from, s.to)) {
            // Never by their own people.
            if p.person(shot.by).is_none_or(|f| f.role == Role::Officer) {
                continue;
            }
            let weapon = held.as_ref().filter(|_| shot.by == mark.who).map_or("", |h| h.weapon.as_str());
            let Some(amount) = heli::round_harm(weapon) else { continue };
            out.fx(Fx::Spark, h.at + (shot.from - h.at).normalize_or(Vec3::NEG_Y) * 1.1, Vec3::NEG_Y, 0.8);
            taken.push((shot.by, amount));
        }
        // A rocket that flies through the hull brings it down in one go, whoever fired it (never by their own people).
        for rocket in rockets.iter().filter(|r| r.by != it && h.touched(r.from, r.to)) {
            if p.person(rocket.by).is_none_or(|f| f.role == Role::Officer) {
                continue;
            }
            out.fx(Fx::Spark, h.at + (rocket.from - h.at).normalize_or(Vec3::NEG_Y) * 1.1, Vec3::NEG_Y, 0.8);
            taken.push((rocket.by, heli::HEALTH));
        }
        for blast in blasts.iter().filter(|b| b.at.distance(h.at) < 12.0) {
            let by = match blast.by {
                Some(car) if Some(car) == mark.car => mark.who,
                other => other.unwrap_or(it),
            };
            taken.push((by, heli::HEALTH * (1.2 - blast.at.distance(h.at) / 12.0)));
        }
        for (by, amount) in taken {
            let hit = pilot.heli.hit(amount);
            match hit {
                Hit::None => continue,
                Hit::Holds => {}
                Hit::DrivenOff => out.air("We are hit! Returning to base."),
                Hit::Down => {
                    let people: Vec<Vec2> = p.folk.iter().filter(|f| !f.dead).map(|f| flat(f.at)).collect();
                    pilot.heli.state = State::Falling(heli::landing(h.at, &people, |q| over(&town, q)));
                    out.air("Mayday, mayday! We are going down!");
                }
            }
            if by == mark.who {
                p.hostile = true;
                let what = if hit == Hit::Down { Offence::OfficerKilled } else { Offence::OfficerHurt };
                let act = p.level.commit(what, now);
                p.level.call(it.to_bits(), act, what, mark.at, now, OFFICER_CALL, true, &mark.suspect());
            }
        }
    }
}
