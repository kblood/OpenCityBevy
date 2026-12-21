//! What the police learn: crimes seen, calls, noises, and who is in sight.

use super::{Air, Case, Cop, Duty, Mark, Out, Police, Tip, Unit, line};
use crate::{
    crimes::Offence,
    flat,
    sight::{Eye, Hint, Sighting, hears},
    wanted::OFFICER_CALL,
    wants::{CallerScared, ClearStars, Report, ReportStopped, SetStars},
};
use bevy::{ecs::system::SystemParam, prelude::*};
use oc_city::collide::World as Solids;
use oc_contract::{
    Action, Alarm, AlarmKind, Body, Clock, Crime, CrimeKind, Dead, Fired, Focus, Pressed, Prompt, Restored, Role, Seated, Setback, Town,
    View, Wanted,
};

/// Criminals chased at the same time, and how long one stays hunted unseen.
const CASES: usize = 2;
const CASE_LOST: f64 = 25.0;
/// Interact stops a call within this distance; a gun aimed past the caller this near does from further away.
const STOP_REACH: f32 = 4.0;
const GUN_REACH: (f32, f32) = (15.0, 0.85);

pub fn offence(kind: CrimeKind) -> Offence {
    match kind {
        CrimeKind::CarTheft => Offence::CarTheft,
        CrimeKind::CarJacking => Offence::CarJacking,
        CrimeKind::Assault => Offence::Assault,
        CrimeKind::Murder => Offence::Murder,
        CrimeKind::OfficerHurt => Offence::OfficerHurt,
        CrimeKind::OfficerKilled => Offence::OfficerKilled,
        CrimeKind::ShotFired => Offence::ShotFired,
        CrimeKind::WeaponShown => Offence::WeaponShown,
        CrimeKind::HitAndRun => Offence::HitAndRun,
        CrimeKind::Robbery => Offence::Robbery,
        CrimeKind::Damage => Offence::Damage,
        CrimeKind::Burglary => Offence::Burglary,
    }
}

/// The player can stop somebody who is calling: go there and take the phone, or point a gun at them.
pub fn callers(
    pressed: Option<Res<Pressed>>,
    view: Option<Res<View>>,
    prompt: Option<ResMut<Prompt>>,
    mut police: ResMut<Police>,
    mut out: Out,
) {
    let p = &mut *police;
    let calls: Vec<u64> = p.level.calls().iter().filter(|c| !c.official).map(|c| c.who).collect();
    let Some(mark) = p.mark.clone() else { return };
    let playing = pressed.as_ref().is_some_and(|k| k.focus == Focus::Game);
    let mut near = false;
    for bits in calls {
        let caller = p.folk.iter().find(|f| f.who.to_bits() == bits).copied();
        let Some(caller) = caller.filter(|c| !c.dead) else {
            p.level.stop(bits);
            continue;
        };
        let far = caller.at.distance(mark.at);
        let beside = mark.car.is_none() && far < STOP_REACH;
        near |= beside;
        let threatened = mark.aiming
            && far < GUN_REACH.0
            && view.as_ref().is_some_and(|v| {
                let to = caller.at + Vec3::Y * 1.2 - v.eye;
                let along = to.dot(v.forward);
                along > 0.0 && (to - v.forward * along).length() < GUN_REACH.1
            });
        if threatened || (beside && playing && pressed.as_ref().is_some_and(|k| k.now(Action::Interact))) {
            p.level.stop(bits);
            out.scared.write(CallerScared { who: caller.who });
        }
    }
    if near && let Some(mut prompt) = prompt {
        prompt.offer(7, "E  STOP THE CALL");
    }
}

struct Gaze {
    from: Vec3,
    yaw: f32,
    range: f32,
}

/// One look at the player. Walls are only tried now and then.
fn gaze(
    eye: &mut Sighting,
    clear: &mut bool,
    look_at: &mut f64,
    g: Gaze,
    mark: &Mark,
    solids: &Solids,
    hint: Hint,
    now: f64,
    dt: f32,
    number: u32,
) {
    let target = mark.at + Vec3::Y * 1.2;
    let field = eye.eye.field(flat(g.from), g.yaw, flat(target), g.range, eye.alert(now)) || hint.lit && g.from.distance(target) < 140.0;
    if field && now >= *look_at {
        *look_at = now + 0.15 + (number % 6) as f64 * 0.01;
        *clear = line(solids, g.from, target);
    } else if !field {
        *clear = false;
    }
    eye.step(dt, g.from.distance(target), g.range, field && *clear, hint);
}

/// Officers look for the player.
pub fn look(
    air: Air,
    town: Res<Town>,
    mut police: ResMut<Police>,
    mut wanted: ResMut<Wanted>,
    mut units: Query<(&Body, &mut Unit)>,
    mut cops: Query<(&Body, &mut Cop, Has<Dead>, Option<&Seated>)>,
    helis: Query<(&Body, &super::extras::Pilot)>,
) {
    let p = &mut *police;
    let (now, dt) = (air.clock.seconds, air.clock.dt);
    let Some(mark) = p.mark.clone().filter(|m| !m.dead) else {
        wanted.seen = false;
        return;
    };
    let suspect = mark.suspect();
    let spot = flat(mark.at);
    let lit = helis.iter().any(|(b, h)| h.0.lights(spot) && line(&town.solids, b.at - Vec3::Y, mark.at + Vec3::Y * 1.2));
    let hint =
        Hint { fits: p.level.stars() > 0 && p.level.in_area(mark.at) && p.level.fits(&suspect), shooting: now - p.shot_at < 0.6, lit };
    let (mut seen, mut knows) = (lit, lit);
    for (body, mut cop, dead, seated) in &mut cops {
        if dead || seated.is_some() || now < cop.down_until {
            cop.eye.forget();
            continue;
        }
        let cop = &mut *cop;
        let g = Gaze { from: body.at + Vec3::Y * 1.6, yaw: body.yaw, range: air.range(Eye::Foot) };
        gaze(&mut cop.eye, &mut cop.clear, &mut cop.look_at, g, &mark, &town.solids, hint, now, dt, cop.number);
        seen |= cop.eye.sees;
        knows |= cop.eye.knows && cop.eye.sees;
    }
    for (body, mut unit) in &mut units {
        let manned = unit.crew.iter().any(|c| p.folk.iter().any(|f| f.who == *c && !f.dead && f.car.is_some()));
        if !manned || matches!(unit.duty, Duty::Lost) {
            unit.eye.forget();
            continue;
        }
        let unit = &mut *unit;
        let g = Gaze { from: body.at + Vec3::Y * 1.35, yaw: body.yaw, range: air.range(Eye::Car) };
        gaze(&mut unit.eye, &mut unit.clear, &mut unit.look_at, g, &mark, &town.solids, hint, now, dt, unit.number);
        seen |= unit.eye.sees;
        knows |= unit.eye.knows && unit.eye.sees;
    }
    if knows && p.busted.is_none() {
        p.level.identify(&suspect, now);
    }
    wanted.seen = seen;
}

/// Calls land, stars rise, the search goes on or ends.
pub fn tick(clock: Res<Clock>, mut police: ResMut<Police>, mut wanted: ResMut<Wanted>, mut out: Out) {
    let p = &mut *police;
    let now = clock.seconds;
    let suspect = p.mark.as_ref().map(Mark::suspect).unwrap_or_default();
    if p.busted.is_none() {
        let before = p.level.stars();
        let learned = p.level.tick(now, clock.dt, &suspect);
        let stars = p.level.stars();
        if stars > 0
            && let Some(worst) = learned.iter().max_by(|a, b| a.heat().total_cmp(&b.heat()))
            && (stars > before || p.next_shout < now)
        {
            p.next_shout = now + 4.0;
            out.radio(worst.radio(stars));
        }
        if before > 0 && stars == 0 {
            p.stand_down();
            out.radio("Suspect lost. All units, resume patrol.");
        }
    }
    let mut landed = vec![];
    p.tips.retain(|t| {
        let lands = t.lands <= now;
        if lands {
            landed.push(t.crime);
        }
        !lands
    });
    landed.iter().for_each(|c| open_case(p, c, now));
    let folk = &p.folk;
    p.cases.retain(|c| now - c.seen_at < CASE_LOST && folk.iter().any(|f| f.who == c.who && !f.dead));
    let next = Wanted { stars: p.level.stars(), seen: wanted.seen, last_known: p.level.last_known(), cooling: p.level.cooling() };
    wanted.set_if_neq(next);
}

fn open_case(p: &mut Police, crime: &Crime, now: f64) {
    let armed = offence(crime.kind).armed();
    if let Some(case) = p.cases.iter_mut().find(|c| c.who == crime.by) {
        (case.at, case.seen_at, case.armed) = (crime.at, now, case.armed || armed);
    } else if p.cases.len() < CASES {
        let shot_at = if armed { now } else { f64::NEG_INFINITY };
        p.cases.push(Case { who: crime.by, armed, at: crime.at, seen_at: now, shot_at, cuffs: None });
    }
}

/// Everything that happened this frame.
#[derive(SystemParam)]
pub struct News<'w, 's> {
    crimes: MessageReader<'w, 's, Crime>,
    reports: MessageReader<'w, 's, Report>,
    stopped: MessageReader<'w, 's, ReportStopped>,
    clear: MessageReader<'w, 's, ClearStars>,
    set: MessageReader<'w, 's, SetStars>,
    fired: MessageReader<'w, 's, Fired>,
    alarms: MessageReader<'w, 's, Alarm>,
    setback: MessageReader<'w, 's, Setback>,
    restored: MessageReader<'w, 's, Restored>,
}

/// How far the police hear something.
fn reach(kind: AlarmKind) -> f32 {
    match kind {
        AlarmKind::Gunshot => 150.0,
        AlarmKind::Blast => 200.0,
        AlarmKind::Crash => 70.0,
        AlarmKind::Horn => 45.0,
        _ => 0.0,
    }
}

pub fn hear(
    air: Air,
    town: Res<Town>,
    mut police: ResMut<Police>,
    mut news: News,
    mut units: Query<&mut Unit>,
    mut cops: Query<(Entity, &Body, &mut Cop, Has<Dead>, Option<&Seated>)>,
) {
    let p = &mut *police;
    let now = air.clock.seconds;
    let Some(mark) = p.mark.clone() else { return };
    let suspect = mark.suspect();
    for shot in news.fired.read() {
        if shot.by == mark.who {
            p.shot_at = now;
        } else if let Some(case) = p.cases.iter_mut().find(|c| c.who == shot.by) {
            case.shot_at = now;
        }
    }
    for crime in news.crimes.read() {
        let by_player = crime.by == mark.who;
        let Some(culprit) = p.person(crime.by).copied() else { continue };
        if !by_player && culprit.role != Role::Criminal {
            continue;
        }
        let what = offence(crime.kind);
        let act = if by_player { p.level.commit(what, now) } else { 0 };
        let mut told = 0;
        for (who, body, mut cop, dead, seated) in &mut cops {
            if dead || told >= 2 {
                continue;
            }
            let (eye, up) = if seated.is_some() { (Eye::Car, 1.35) } else { (Eye::Foot, 1.6) };
            let from = body.at + Vec3::Y * up;
            // Whoever is hurt knows it without looking.
            let sees = crime.victim == Some(who)
                || eye.field(flat(from), body.yaw, flat(culprit.at), air.range(eye), cop.eye.alert(now))
                    && line(&town.solids, from, culprit.at + Vec3::Y * 1.2);
            if !sees {
                continue;
            }
            told += 1;
            if by_player {
                p.level.call(who.to_bits(), act, what, crime.at, now, OFFICER_CALL, true, &suspect);
                cop.eye.witness();
            }
        }
        if told > 0 && !by_player {
            open_case(p, crime, now);
        }
        if told > 0 && by_player && (what == Offence::OfficerKilled || what == Offence::OfficerHurt && mark.armed) {
            p.hostile = true;
        }
    }
    for report in news.reports.read() {
        if report.crime.by == mark.who {
            let what = offence(report.crime.kind);
            let act = p.level.act_of(what, now);
            p.level.call(report.who.to_bits(), act, what, report.crime.at, now, report.calls_in_seconds as f64, false, &suspect);
        } else if p.person(report.crime.by).is_some_and(|f| f.role == Role::Criminal) && p.tips.len() < 8 {
            p.tips.push(Tip { who: report.who, crime: report.crime, lands: now + report.calls_in_seconds as f64 });
        }
    }
    for stop in news.stopped.read() {
        p.level.stop(stop.who.to_bits());
        p.tips.retain(|t| t.who != stop.who);
    }
    for alarm in news.alarms.read() {
        let far = if alarm.reach > 0.0 { reach(alarm.kind).min(alarm.reach) } else { reach(alarm.kind) };
        if far <= 0.0 {
            continue;
        }
        let from_player = alarm.by == Some(mark.who) || alarm.by.is_some() && alarm.by == mark.car;
        let mut heard = false;
        for (_, body, mut cop, dead, _) in &mut cops {
            let distance = body.at.distance(alarm.at);
            if dead || distance > far || !hears(far, distance, line(&town.solids, body.at + Vec3::Y * 1.6, alarm.at + Vec3::Y)) {
                continue;
            }
            cop.eye.hear(now);
            if let Ok(mut unit) = units.get_mut(cop.unit) {
                unit.eye.hear(now);
            }
            heard = true;
        }
        if heard && from_player {
            p.level.heard(alarm.at, now);
        }
    }
    for set in news.set.read() {
        p.level.at_least(set.stars.min(5), mark.at, now);
    }
    let cleared = news.clear.read().count() > 0;
    // Back at the hospital or the station, or an older game: nobody remembers.
    let afresh = news.setback.read().count() + news.restored.read().count() > 0;
    if cleared || afresh {
        p.stand_down();
    }
    if afresh {
        p.cases.clear();
        p.tips.clear();
        cops.iter_mut().for_each(|(_, _, mut cop, ..)| cop.goal = None);
    }
}
