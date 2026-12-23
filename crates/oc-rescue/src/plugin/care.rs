//! Medics at work: to the patient, on their knees, and then either the patient gets up or the stretcher comes.

use super::{Duty, Hand, Job, LENT, Out, PEOPLE, Rescue, Task, Unit, Work, spot, upon};
use crate::{Plan, ahead, calls::Need, care, flat, right, wants::Stretcher, yaw_of};
use bevy::prelude::*;
use oc_contract::{Body, Clock, Dead, GetOut, Health, Release, Role, Town};

/// How many they take along.
const BEDS: u8 = 2;
/// They look for more patients this near while they are there.
const ROUND: f32 = 40.0;
/// Nobody is pushed further than this on the stretcher: they are helped where they lie.
const PUSHES: f32 = 60.0;
/// Seconds on their knees, to lift somebody over, and to push the stretcher in.
const HELPS: f64 = 6.0;
const LIFTS: f64 = 2.4;
const STOWS: f64 = 1.4;
/// After so many seconds they take a step as done if they are near, and give up if not.
const PATIENCE: f64 = 18.0;
/// The stretcher rolls this far ahead of whoever pushes it.
const PUSHED: f32 = 1.45;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    /// To the patient.
    Walk,
    Help,
    /// One gets the stretcher.
    Fetch,
    Bring,
    Lift,
    Carry,
    Stow,
    /// The patient is on their feet.
    Up,
}

#[derive(Clone, Debug)]
pub struct Care {
    patient: Entity,
    at: Vec2,
    /// Whose they were.
    owner: &'static str,
    ours: bool,
    /// In a car, out of which they have to be lifted first; and when to ask for that again.
    sits: bool,
    ask_at: f64,
    step: Step,
    since: f64,
    up: bool,
    stretcher: Option<Entity>,
    /// Where the stretcher is.
    bed: (Vec2, f32),
}
impl Care {
    /// Somebody lies on the stretcher.
    pub fn holds(&self) -> bool {
        matches!(self.step, Step::Lift | Step::Carry | Step::Stow)
    }
    #[cfg(test)]
    pub fn gets_up(&mut self) {
        self.up = true;
    }
    fn next(&mut self, step: Step, now: f64) {
        (self.step, self.since) = (step, now);
    }
    /// They have to leave it as it is.
    pub fn stop(self, out: &mut Out, r: &mut Rescue) {
        r.litter.extend(self.stretcher);
        if self.ours && !matches!(self.step, Step::Carry | Step::Stow) {
            out.release.write(Release { entity: self.patient, to: self.owner });
        }
    }
}

/// The rear doors of the ambulance, `out` metres behind it.
fn doors(van: &Plan, out: f32) -> Vec2 {
    van.at - ahead(van.yaw) * (van.half.y + out)
}

/// Beside a car, on the side of the ambulance.
fn beside(car: &Plan, van: &Plan) -> Vec2 {
    let out = right(car.yaw);
    car.at + out * (van.at - car.at).dot(out).signum() * (car.half.x + 0.9)
}

/// The next patient: the one they came for, or another one near.
fn begin(r: &mut Rescue, unit: &mut Unit, van: &Plan, hands: &Query<&mut Hand>, now: f64) -> Option<Care> {
    let reach = Vec3::new(van.at.x, 0.0, van.at.y);
    let room = unit.carried < BEDS && unit.watch.worked < 85.0;
    let next = unit.job.map(|j| j.who).or_else(|| {
        let i = r.calls.beside(Need::Medic, reach, ROUND).filter(|_| room)?;
        Entity::try_from_bits(i.what)
    })?;
    r.calls.take(next.to_bits(), Need::Medic);
    let lies = r.person(next).filter(|f| f.dead && f.in_reach(&r.cars)).copied();
    let Some(lies) = lies else {
        unit.job = None;
        return None;
    };
    unit.job = Some(Job { who: next, at: lies.at });
    let fallen = r.fallen.get(&next).copied();
    let (cause, long) = fallen.map_or((care::Cause::Shot, 60.0), |f| (f.cause, (now - f.since) as f32));
    let far = van.at.distance(flat(lies.at)) > PUSHES;
    let up = (care::gets_up(cause, long, r.dice.unit()) || far) && lies.role != Role::Criminal;
    // One of our own goes back to work: the crowd would only pull them the other way.
    let own = lies.role == Role::Medic || hands.contains(next);
    // Whoever drove or stood about for others walks on as one of the crowd.
    let owner = if (lies.owner == super::RESCUE || LENT.contains(&lies.owner)) && !own { PEOPLE } else { lies.owner };
    let bed = (doors(van, 1.4), van.yaw);
    let (at, sits) = (flat(lies.at), lies.car.is_some());
    Some(Care { patient: next, at, owner, ours: false, sits, ask_at: now, step: Step::Walk, since: now, up, stretcher: None, bed })
}

pub fn work(
    mut commands: Commands,
    clock: Res<Clock>,
    town: Res<Town>,
    mut rescue: ResMut<Rescue>,
    mut out: Out,
    mut units: Query<(&Body, &mut Unit), Without<Stretcher>>,
    mut hands: Query<&mut Hand>,
    mut patients: Query<&mut Health>,
    mut beds: Query<(&mut Body, &mut Stretcher)>,
) {
    let r = &mut *rescue;
    let now = clock.seconds;
    for (body, mut unit) in &mut units {
        let unit = &mut *unit;
        if unit.duty != Duty::Work || unit.kind.need != Need::Medic {
            continue;
        }
        let van = Plan { at: flat(body.at), yaw: body.yaw, half: unit.kind.half };
        let Some([lead, other]) = unit.hands(r) else { continue };
        let mut c = match std::mem::take(&mut unit.work) {
            Work::Care(c) => c,
            _ => match begin(r, unit, &van, &hands, now) {
                Some(c) => c,
                None => {
                    unit.set(Duty::Pack, now);
                    continue;
                }
            },
        };
        let lies = r.person(c.patient).copied();
        let waiting = !matches!(c.step, Step::Carry | Step::Stow | Step::Up);
        if waiting && lies.is_none_or(|f| !f.dead) {
            // Taken away or up again without us.
            unit.job = None;
            c.stop(&mut out, r);
            continue;
        }
        if let Some(f) = lies.filter(|_| c.step == Step::Walk) {
            let car = f.car.and_then(|car| r.cars.iter().find(|s| s.who == car));
            if c.sits && car.is_none() {
                // Out of the car, perhaps on its other side.
                c.since = now;
            }
            (c.sits, c.at) = (car.is_some(), car.map_or(flat(f.at), |s| beside(&s.plan, &van)));
        }
        let mut order = |who: Entity, task: Task| {
            if let Ok(mut hand) = hands.get_mut(who)
                && hand.task != task
            {
                hand.task = task;
            }
        };
        // Each way takes longer when no street leads there.
        let patience = PATIENCE + town.solids.car_stop(c.at).map_or(0.0, |s| s.distance(c.at) as f64);
        let far = |who: Entity, to: Vec2| spot(r, who).map_or(f32::INFINITY, |p| p.distance(to));
        let waited = now - c.since;
        // One on each side of the patient.
        let across = right(yaw_of((c.at - van.at).normalize_or(Vec2::Y)));
        let sides = [c.at + across * 0.85, c.at - across * 0.85];
        let kneel = |i: usize| Task::Kneel { to: sides[i], facing: c.at };
        let ground = body.at.y;
        let mut done = false;
        match c.step {
            Step::Walk => {
                order(lead, Task::Go { to: sides[0], run: true });
                if other != lead {
                    order(other, Task::Go { to: sides[1], run: true });
                }
                let near = far(lead, c.at) < 1.5 || other != lead && far(other, c.at) < 1.5;
                if near && !c.sits {
                    c.ours = true;
                    out.release.write(Release { entity: c.patient, to: super::RESCUE });
                    out.says("Medic", if c.up { "Can you hear me? Stay with us." } else { "This one comes with us. Get the stretcher!" });
                    c.next(Step::Help, now);
                } else if waited > patience + van.at.distance(c.at) as f64 * 0.6 {
                    // Twice as long as they run, from where they got out: what is still to go shrinks faster than time passes.
                    // No way to them.
                    r.calls.give_up(c.patient.to_bits(), Need::Medic);
                    done = true;
                } else if near && now >= c.ask_at {
                    c.ask_at = now + 1.0;
                    out.get_out.write(GetOut { who: c.patient, dive: false });
                }
            }
            Step::Help => {
                order(lead, kneel(0));
                if other != lead {
                    order(other, kneel(1));
                }
                if c.up && waited > HELPS {
                    if let Ok(mut health) = patients.get_mut(c.patient) {
                        health.now = care::HEALTH.min(health.full);
                    }
                    commands.entity(c.patient).try_remove::<Dead>();
                    out.says("Medic", "There you are. Slowly now.");
                    c.next(Step::Up, now);
                } else if !c.up && waited > HELPS * 0.4 {
                    c.next(Step::Fetch, now);
                }
            }
            Step::Up => {
                order(lead, Task::Stand);
                order(other, Task::Stand);
                if waited > 1.2 {
                    out.release.write(Release { entity: c.patient, to: c.owner });
                    c.ours = false;
                    done = true;
                }
            }
            Step::Fetch => {
                let to = doors(&van, 0.9);
                order(lead, kneel(0));
                order(other, Task::Go { to, run: true });
                if far(other, to) < 1.3 || waited > patience {
                    c.bed = (doors(&van, 1.6), yaw_of(c.at - van.at));
                    let at = upon(&town.solids, c.bed.0, ground);
                    let half = Vec3::new(0.31, 0.45, 1.0);
                    let bed = (Body { at, yaw: c.bed.1, velocity: Vec3::ZERO, half }, Stretcher::default());
                    c.stretcher = Some(commands.spawn(bed).id());
                    out.noise("door", at);
                    c.next(Step::Bring, now);
                }
            }
            Step::Bring => {
                // To the other side of the patient, with the stretcher in between.
                order(lead, kneel(0));
                let to = sides[1] - across * 1.3;
                order(other, Task::Go { to, run: false });
                let bed_there = c.bed.0.distance(c.at) < 1.9;
                if far(other, to) < 0.7 || bed_there && far(other, c.at) < 2.4 || waited > patience + 10.0 {
                    c.bed = (c.at - across * 1.0, yaw_of(across) + std::f32::consts::FRAC_PI_2);
                    c.next(Step::Lift, now);
                }
            }
            Step::Lift => {
                order(lead, kneel(0));
                if other != lead {
                    order(other, Task::Kneel { to: sides[1] - across * 0.9, facing: c.at });
                }
                if waited > LIFTS {
                    if let Some(bed) = c.stretcher
                        && let Ok((_, mut stretcher)) = beds.get_mut(bed)
                    {
                        stretcher.loaded = true;
                    }
                    // From here on the patient is what lies on the stretcher.
                    commands.entity(c.patient).try_despawn();
                    unit.job = None;
                    c.next(Step::Carry, now);
                }
            }
            Step::Carry => {
                let to = doors(&van, 2.6);
                order(other, Task::Go { to, run: false });
                if other != lead {
                    order(lead, Task::Go { to: to + right(van.yaw) * 1.1, run: false });
                }
                if far(other, to) < 0.8 || waited > patience + 14.0 {
                    c.bed = (doors(&van, 1.05), van.yaw);
                    c.next(Step::Stow, now);
                }
            }
            Step::Stow => {
                order(other, Task::Handle { to: doors(&van, 2.4), facing: van.at });
                if waited > STOWS {
                    if let Some(bed) = c.stretcher.take() {
                        commands.entity(bed).try_despawn();
                    }
                    out.noise("door", body.at);
                    unit.carried += 1;
                    done = true;
                }
            }
        }
        // Whoever pushes has the stretcher before them.
        if matches!(c.step, Step::Bring | Step::Carry)
            && let Some(p) = spot(r, other)
        {
            let to = match c.step {
                Step::Bring => c.at,
                _ => van.at,
            };
            let way = (to - p).normalize_or(ahead(c.bed.1));
            let place = p + way * PUSHED;
            let k = (6.0 * clock.dt).min(1.0);
            let turn = crate::wrap(yaw_of(way) - c.bed.1);
            // It leaves the van behind it, not through it.
            if !van.holds(place, 0.4) {
                c.bed.0 = c.bed.0.lerp(place, k);
            }
            c.bed.1 += turn * k;
        }
        if let Some(bed) = c.stretcher
            && let Ok((mut place, _)) = beds.get_mut(bed)
        {
            let at = upon(&town.solids, c.bed.0, ground);
            if place.at != at || place.yaw != c.bed.1 {
                (place.at, place.yaw) = (at, c.bed.1);
            }
        }
        if done {
            unit.job = None;
            // If they had to turn back, the patient is somebody else's again.
            c.stop(&mut out, r);
            for who in [lead, other] {
                if let Ok(mut hand) = hands.get_mut(who) {
                    hand.task = Task::Stand;
                }
            }
        } else {
            unit.work = Work::Care(c);
        }
    }
}
