//! What the police learn: crimes seen, calls, noises, and who is in sight.

use super::{Air, Case, Cop, Duty, Mark, Out, Police, Tip, Unit, boats::Launch, line, tactics::torchlit};
use crate::{
    course::Deed,
    crimes::{Loot, Offence},
    dog, flat, hide,
    sight::{Eye, Hint, Sighting, hears},
    wanted::{CarLook, OFFICER_CALL},
    wants::{self, ClearStars, Report, ReportStopped, SetStars},
};
use bevy::{ecs::system::SystemParam, prelude::*};
use oc_city::collide::{World as Solids, clouded};
use oc_contract::{
    Alarm, AlarmKind, Body, Clock, Crime, CrimeKind, Dead, Fired, OffRoad, Owner, Restored, Role, Say, Seated, Setback, Spoken, Town, Turf,
    Vehicle, Wanted,
};

/// Criminals chased at the same time, and how long one stays hunted unseen.
pub(super) const CASES: usize = 3;
const CASE_LOST: f64 = 25.0;
/// With friends in the town the patrols have others' criminals to see to as well, and a crime waits longer for one.
const CASE_WAITS: f64 = 90.0;

/// An officer this near takes the player's horn for meant.
const HONKED: f32 = 25.0;
/// Horns that follow each other this closely count together, so many of them are too many, and then it is quiet for a while.
const HONKS_WITHIN: f64 = 6.0;
const TOO_MANY: u32 = 3;
const SAID_FOR: f64 = 9.0;

/// How much the horn has got on an officer's nerves. It never gets worse than a word.
#[derive(Clone, Copy, Debug, Default)]
pub struct Honks {
    count: u32,
    last: f64,
    said: u32,
    quiet_until: f64,
}
impl Honks {
    /// One more. Gives what the officer says to it, if anything.
    pub fn blow(&mut self, now: f64) -> Option<&'static str> {
        self.count = if self.count > 0 && now - self.last < HONKS_WITHIN { self.count + 1 } else { 1 };
        self.last = now;
        if self.count < TOO_MANY || now < self.quiet_until {
            return None;
        }
        let lines = [
            "Yes. That is a horn. Now leave it alone!",
            "I can hear you. So can the whole street!",
            "Once more, and I take that horn home with me!",
        ];
        let line = lines[self.said as usize % lines.len()];
        (self.count, self.quiet_until, self.said) = (0, now + SAID_FOR, self.said + 1);
        Some(line)
    }
}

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
        CrimeKind::Shoplifting => Offence::Shoplifting,
    }
}

/// A bicycle weighs less than a car.
fn stolen(what: Offence, loot: Loot) -> Offence {
    if what == Offence::CarTheft && loot == Loot::Bicycle { Offence::CycleTheft } else { what }
}

/// A caller who is dead or gone says no more. The crowd itself lets the player stop a call, and sends `CallStopped`.
pub fn callers(mut police: ResMut<Police>) {
    let p = &mut *police;
    let cut: Vec<u64> =
        p.level.calls().iter().map(|c| c.who).filter(|who| !p.folk.iter().any(|f| f.who.to_bits() == *who && !f.dead)).collect();
    for who in cut {
        p.level.stop(who);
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
    (solids, smokes): (&Solids, &[(Vec3, f32)]),
    hint: Hint,
    now: f64,
    dt: f32,
    number: u32,
) {
    let target = mark.at + Vec3::Y * 1.2;
    // Somebody high up in an aircraft is as far away as that.
    let far = g.from.distance(target);
    let looks = far < g.range.max(12.0) && eye.eye.field(flat(g.from), g.yaw, flat(target), g.range, eye.alert(now));
    let hidden = mark.dives && far > hide::UNDER;
    let field = !hidden && (looks || hint.lit && far < 140.0);
    if field && now >= *look_at {
        *look_at = now + 0.15 + (number % 6) as f64 * 0.01;
        *clear = line(solids, g.from, target) && !clouded(smokes, g.from, target);
    } else if !field {
        *clear = false;
    }
    eye.step(dt, far, g.range, field && *clear, hint);
}

/// So long somebody who told us still sees them; a bit more than the pause between two messages.
const TOLD: f64 = 1.3;
/// So near a dog knows where the suspect goes: as far as it is let go, and a bit more.
const NOSE: f32 = dog::LETS_GO + 5.0;

/// Officers look for the player.
pub fn look(
    air: Air,
    town: Res<Town>,
    mut police: ResMut<Police>,
    mut wanted: ResMut<Wanted>,
    mut units: Query<(&Body, &mut Unit)>,
    mut cops: Query<(&Body, &mut Cop, Has<Dead>, Option<&Seated>)>,
    mut helis: Query<(&Body, &mut super::air::Pilot)>,
    mut boats: Query<(Entity, &Body, &mut Launch)>,
    dogs: Query<&Body, With<wants::Dog>>,
    mut told: MessageReader<wants::Spotted>,
    unseen: Res<wants::Unseen>,
) {
    let p = &mut *police;
    let (now, dt) = (air.clock.seconds, air.clock.dt);
    if unseen.0 {
        told.clear();
        cops.iter_mut().for_each(|mut c| c.1.eye.forget());
        units.iter_mut().for_each(|mut u| u.1.eye.forget());
        boats.iter_mut().for_each(|mut b| b.2.eye.forget());
        helis.iter_mut().for_each(|mut h| h.1.eye.forget());
        (wanted.seen, p.from_above, p.told_until) = (false, false, now);
        return;
    }
    if told.read().count() > 0 {
        p.told_until = now + TOLD;
    }
    let Some(mark) = p.mark.clone().filter(|m| !m.dead) else {
        (wanted.seen, p.from_above) = (false, false);
        return;
    };
    let mut suspect = mark.suspect();
    let looks_right = p.level.fits(&suspect) && p.tactics.known(now);
    // Whoever comes past in the ring round the area knows them as well. They look for a driver where that road leads too.
    let expected = p.level.in_wide(mark.at) || p.tactics.pack.trail().is_some_and(|q| q.distance(flat(mark.at)) < 60.0);
    let fits = p.level.stars() > 0 && expected && looks_right;
    let mut hint = Hint {
        fits,
        shooting: now - p.shot_at < 0.6,
        lit: false,
        unlike: 1.0 - p.level.likeness(&suspect),
        faceless: p.level.faceless(&suspect),
    };
    let hides = mark.dives || mark.indoors;
    let smells = |b: &Body| b.at.distance(mark.at) < NOSE && line(&town.solids, b.at + Vec3::Y * 0.6, mark.at + Vec3::Y);
    if p.hiding.goes(hides) && p.busted.is_none() && (p.level.identified() || wanted.seen && fits || dogs.iter().any(smells)) {
        // Somebody saw them go there. That is where they search now, and nobody has to see them again for it.
        p.hiding.seen(mark.at, mark.house, now);
        p.level.went_in(mark.at, now);
    }
    if hides {
        // From there nobody runs on along the street.
        suspect.heading = None;
    }
    // Nobody sees somebody under water from afar, soldiers neither.
    let told = now < p.told_until && p.level.stars() > 0 && !mark.dives;
    let (mut seen, mut knows) = (told, told);
    p.from_above = false;
    // Whoever has a lamp burning is as easy to see as by day.
    let dark = if mark.shines { 0.0 } else { crate::sight::dark(air.clock.hour) };
    for (body, mut pilot) in &mut helis {
        let pilot = &mut *pilot;
        let from = body.at - Vec3::Y;
        let target = mark.at + Vec3::Y * 1.2;
        // In its light the night does not matter.
        let in_light = pilot.heli.lights(mark.at);
        let range = air.range_at(Eye::Air, if in_light { 0.0 } else { dark });
        let far = from.distance(target);
        let field = pilot.heli.works() && !mark.dives && !mark.indoors && far <= range;
        if field && now >= pilot.look_at {
            pilot.look_at = now + 0.15;
            pilot.clear = line(&town.solids, from, target) && p.crowns.clear(from, target) && !clouded(&p.smokes, from, target);
        } else if !field {
            pilot.clear = false;
        }
        if !pilot.clear && !looks_right || !pilot.heli.works() {
            // They changed cars where nobody saw it.
            pilot.eye.forget();
        }
        hint.lit = in_light && pilot.clear && looks_right;
        pilot.eye.step(dt, far, range, pilot.clear, hint);
        p.from_above = pilot.clear && pilot.eye.knows;
        seen |= pilot.clear && (pilot.eye.knows || fits);
        knows |= p.from_above;
    }
    for (body, mut cop, dead, seated) in &mut cops {
        if dead || seated.is_some() || now < cop.down_until {
            cop.eye.forget();
            continue;
        }
        let cop = &mut *cop;
        let g = Gaze { from: body.at + Vec3::Y * 1.6, yaw: body.yaw, range: air.range_at(Eye::Foot, torchlit(body, &mark, dark)) };
        let hint = p.tactics.hint(hint, body.at, now);
        gaze(&mut cop.eye, &mut cop.clear, &mut cop.look_at, g, &mark, (&town.solids, &p.smokes), hint, now, dt, cop.number);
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
        let g = Gaze { from: body.at + Vec3::Y * 1.35, yaw: body.yaw, range: air.range_at(Eye::Car, dark) };
        let hint = p.tactics.hint(hint, body.at, now);
        gaze(&mut unit.eye, &mut unit.clear, &mut unit.look_at, g, &mark, (&town.solids, &p.smokes), hint, now, dt, unit.number);
        seen |= unit.eye.sees;
        if unit.eye.knows && unit.eye.sees {
            knows = true;
            // They look after somebody who drives past them.
            unit.eye.hear(now);
        }
    }
    for (me, body, mut boat) in &mut boats {
        let boat = &mut *boat;
        if !boat.manned(p, me) {
            boat.eye.forget();
            continue;
        }
        let g = Gaze { from: body.at + Vec3::Y * 2.2, yaw: body.yaw, range: air.range_at(Eye::Deck, dark) };
        let hint = p.tactics.hint(hint, body.at, now);
        gaze(&mut boat.eye, &mut boat.clear, &mut boat.look_at, g, &mark, (&town.solids, &p.smokes), hint, now, dt, boat.number);
        seen |= boat.eye.sees;
        knows |= boat.eye.knows && boat.eye.sees;
    }
    if knows && p.busted.is_none() {
        if hides {
            p.hiding.seen(mark.at, mark.house, now);
        }
        p.level.identify(&suspect, now);
    }
    wanted.seen = seen;
}

/// From here the player can still reach a caller in time.
const HEARD: f32 = 45.0;

/// What the HUD shows of all this.
pub fn tell(
    clock: Res<Clock>,
    police: Res<Police>,
    units: Query<&Unit>,
    cops: Query<&Cop, Without<Dead>>,
    boats: Query<&Launch>,
    mut watch: ResMut<wants::Watch>,
) {
    let mut next = wants::Watch::default();
    if let Some(mark) = police.mark.as_ref().filter(|m| !m.dead) {
        if police.level.stars() > 0 {
            let crews = units.iter().map(|u| u.eye.sure).chain(boats.iter().map(|b| b.eye.sure));
            next.sure = cops.iter().map(|c| c.eye.sure).chain(crews).fold(0.0, f32::max);
            (next.middle, next.radius) = police.level.area().unwrap_or_default();
            next.wide = police.level.wide().unwrap_or(0.0);
        }
        let near = |who: u64| police.folk.iter().any(|f| f.who.to_bits() == who && !f.dead && f.at.distance(mark.at) < HEARD);
        let calls = police.level.calls().iter().filter(|c| !c.official && near(c.who));
        next.call = calls.map(|c| c.progress(clock.seconds)).max_by(f32::total_cmp);
        next.free = police.arrest.filter(|_| !police.surrender && police.busted.is_none()).map(|a| a.struggle.free.clamp(0.0, 1.0));
    }
    watch.set_if_neq(next);
}

/// Calls land, stars rise, the search goes on or ends.
pub fn tick(
    (clock, turf): (Res<Clock>, Option<Res<Turf>>),
    mut police: ResMut<Police>,
    mut wanted: ResMut<Wanted>,
    mut car_only: ResMut<wants::CarOnly>,
    mut out: Out,
) {
    let p = &mut *police;
    let now = clock.seconds;
    let suspect = p.mark.as_ref().map(Mark::suspect).unwrap_or_default();
    if p.busted.is_none() {
        let before = p.level.stars();
        out.learned.write_batch(p.level.landing(now).map(|began| wants::Learned { began }));
        let learned = p.level.tick(now, clock.dt, &suspect);
        let stars = p.level.stars();
        if stars > 0
            && let Some(worst) = learned.iter().max_by(|a, b| a.heat().total_cmp(&b.heat()))
            && (stars > before || p.next_shout < now)
        {
            p.next_shout = now + 4.0;
            out.radio(worst.radio(stars, p.loot));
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
            landed.push((t.crime, t.done));
        }
        !lands
    });
    landed.iter().for_each(|(crime, done)| open_case(p, crime, *done, false, now));
    // Once an officer is there `course::step` ends it. Before that the player comes first.
    let ordinary = p.level.stars() == 0;
    let (folk, closed) = (&p.folk, &mut p.closed);
    p.cases.retain(|c| {
        let lost = if turf.is_some() && c.deed.crime() { CASE_WAITS } else { CASE_LOST };
        let fresh = ordinary && now - c.seen_at < lost && folk.iter().any(|f| f.who == c.who && !f.dead);
        let goes_on = c.course.is_some() || fresh;
        if !goes_on {
            closed.push((c.who, now));
        }
        goes_on
    });
    closed.retain(|c| folk.iter().any(|f| f.who == c.0));
    if let Some(paid) = wanted.squared_at {
        p.level.square(paid);
    }
    let next = Wanted {
        stars: p.level.stars(),
        seen: wanted.seen,
        last_known: p.level.last_known(),
        cooling: p.level.cooling(),
        squared_at: wanted.squared_at,
    };
    wanted.set_if_neq(next);
    car_only.set_if_neq(wants::CarOnly(p.level.only_car()));
}

/// A crime that the police learn of now and that was `done` then. Two people call about each, one later than the other: the second call
/// opens nothing about somebody who is in custody, or whose case ended since, and brings nobody back to a place they have left.
fn open_case(p: &mut Police, crime: &Crime, done: f64, saw: bool, now: f64) {
    if p.closed.iter().any(|c| c.0 == crime.by && done <= c.1) {
        return;
    }
    let what = offence(crime.kind);
    let (armed, deed) = (what.armed(), Deed::of(what));
    if let Some(case) = p.cases.iter_mut().find(|c| c.who == crime.by) {
        if case.course.is_some() {
            return;
        }
        (case.armed, case.saw, case.deed) = (case.armed || armed, case.saw || saw, case.deed.max(deed));
        if done > case.seen_at {
            (case.at, case.seen_at) = (crime.at, now);
        }
    } else if p.cases.len() < CASES {
        // A robber has only shown the gun.
        let shot_at = if armed && what != Offence::Robbery { now } else { f64::NEG_INFINITY };
        p.cases.push(Case { armed, shot_at, ..Case::new(crime.by, deed, saw, crime.at, now) });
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
    traced: MessageReader<'w, 's, wants::Traced>,
    decoy: MessageReader<'w, 's, wants::Decoy>,
    pictured: MessageReader<'w, 's, wants::Pictured>,
    bodies: Query<'w, 's, &'static Body, With<Vehicle>>,
    fired: MessageReader<'w, 's, Fired>,
    alarms: MessageReader<'w, 's, Alarm>,
    setback: MessageReader<'w, 's, Setback>,
    restored: MessageReader<'w, 's, Restored>,
    seats: Query<'w, 's, &'static Seated>,
    off_road: Query<'w, 's, &'static OffRoad>,
    vehicles: Query<'w, 's, &'static Vehicle>,
    owners: Query<'w, 's, &'static Owner>,
    say: MessageWriter<'w, Say>,
}

/// An officer looks up for a stolen bicycle only this near, as a share of how far they see.
const TRIFLE: f32 = 0.4;

/// Whether the police deal with something that somebody else than the player did: criminals, and passers-by who go for each other.
fn ours(p: &Police, owners: &Query<&Owner>, crime: &Crime, culprit: Role) -> bool {
    let fight = || {
        matches!(crime.kind, CrimeKind::Assault | CrimeKind::Murder)
            && crime.victim.and_then(|v| p.person(v)).is_some_and(|f| f.role == Role::Civilian)
            && owners.get(crime.by).is_ok_and(|o| o.0 == "people")
    };
    culprit == Role::Criminal || culprit == Role::Civilian && fight()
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
        if !by_player && !ours(p, &news.owners, crime, culprit.role) {
            continue;
        }
        let mut what = offence(crime.kind);
        if by_player && matches!(what, Offence::CarTheft | Offence::CarJacking) {
            let car = news.seats.get(crime.by).ok().map(|s| s.car);
            p.loot = match car.and_then(|c| news.off_road.get(c).ok()) {
                Some(OffRoad::Boat) => Loot::Boat,
                Some(OffRoad::Aircraft) => Loot::Aircraft,
                Some(OffRoad::Horse) => Loot::Horse,
                None if car.and_then(|c| news.vehicles.get(c).ok()).is_some_and(Vehicle::pedalled) => Loot::Bicycle,
                None => Loot::Car,
            };
            what = stolen(what, p.loot);
        }
        let far = if what == Offence::CycleTheft { TRIFLE } else { 1.0 };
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
                || eye.field(flat(from), body.yaw, flat(culprit.at), air.range(eye) * far, cop.eye.alert(now))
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
            open_case(p, crime, now, true, now);
        }
        if told > 0 && by_player && (what == Offence::OfficerKilled || what == Offence::OfficerHurt && mark.armed) {
            p.hostile = true;
        }
    }
    for report in news.reports.read() {
        if report.crime.by == mark.who {
            let what = stolen(offence(report.crime.kind), p.loot);
            let act = p.level.act_of(what, now);
            p.level.call(report.who.to_bits(), act, what, report.crime.at, now, report.calls_in_seconds as f64, false, &suspect);
        } else if p.person(report.crime.by).is_some_and(|f| ours(p, &news.owners, &report.crime, f.role)) && p.tips.len() < 8 {
            p.tips.push(Tip { who: report.who, crime: report.crime, done: now, lands: now + report.calls_in_seconds as f64 });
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
        let (mut heard, mut annoyed) = (false, false);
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
            annoyed |= alarm.kind == AlarmKind::Horn && distance < HONKED && now >= cop.down_until;
        }
        // On an ordinary day: in a hunt they have other things to say. It is a nuisance, not a crime, and a bicycle's bell is neither.
        let ordinary = p.level.stars() == 0 && p.busted.is_none() && now >= p.quiet_until;
        if annoyed
            && ordinary
            && from_player
            && alarm.by == mark.car
            && !alarm.by.and_then(|c| news.vehicles.get(c).ok()).is_some_and(Vehicle::pedalled)
            && let Some(line) = p.honks.blow(now)
        {
            news.say.write(Say { who: "Officer".into(), text: line.into(), seconds: 2.5, kind: Spoken::Street });
        }
        if heard && from_player {
            p.level.heard(alarm.at, now);
        }
    }
    for t in news.traced.read() {
        let (Ok(v), Ok(body)) = (news.vehicles.get(t.car), news.bodies.get(t.car)) else { continue };
        let look = CarLook { model: v.model.clone(), paint: v.paint };
        if p.busted.is_none() && p.level.stars() == 0 && t.driven {
            p.loot = Loot::Car;
        }
        if p.busted.is_none() {
            p.level.traced(look, body.at, t.driven, now);
        }
    }
    for d in news.decoy.read() {
        if p.busted.is_none() {
            p.level.lured(d.0, now);
        }
    }
    for set in news.set.read() {
        p.level.at_least(set.stars.min(5), mark.at, now);
    }
    for wants::Pictured(wears) in news.pictured.read() {
        p.level.pictured(*wears);
    }
    let cleared = news.clear.read().count() > 0;
    // Back at the hospital or the station, or an older game: nobody remembers.
    let afresh = news.setback.read().count() + news.restored.read().count() > 0;
    if cleared || afresh {
        p.stand_down();
    }
    if afresh {
        p.tactics.deal.over();
        p.talk = Default::default();
        p.cases.retain(|c| c.course.is_some());
        p.cases.iter_mut().filter_map(|c| c.course.as_mut()).for_each(|c| c.drop = true);
        p.tips.clear();
        p.closed.clear();
        cops.iter_mut().for_each(|(_, _, mut cop, ..)| cop.goal = None);
    }
}
