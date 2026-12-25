//! The tow truck at work: the driver hooks the car up, the winch pulls it round the truck, and off they go.

use super::{CarSeen, Duty, Hand, Out, RESCUE, Rescue, Task, Tow, Unit, Work, spot, unhook};
use crate::{
    Plan, ahead,
    calls::Need,
    flat, right, trailer,
    wants::{Bar, Fetches, RescueVehicle, StepAside, Stuff},
};
use bevy::prelude::*;
use oc_city::collide::World as Solids;
use oc_contract::{Body, Clock, Motion, Release, Town, Vehicle};

/// Nothing further away than this can be hooked up.
pub(super) const REACH: f32 = 26.0;
const PATIENCE: f64 = 22.0;
/// Seconds to hook it up.
const HOOKS: f64 = 3.0;
/// The winch waits so long for a car that stands in the way.
const HELD: f32 = 25.0;
/// And so long in all for people at the cable: a crowd never stops the job.
const CLEARS: f32 = 6.0;
/// Whoever is nearer to the cable than this is in its way, where it hangs lower than they are tall.
const BESIDE: f32 = 0.7;
const TALL: f32 = 1.9;
/// The driver only speaks to a player this near.
const HEARD: f32 = 40.0;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    Walk,
    Hook,
    Pull,
}
#[derive(Clone, Debug)]
pub struct Haul {
    car: Entity,
    step: Step,
    since: f64,
    held: f32,
    /// Seconds it has waited for people so far, and when they are asked again.
    waited: f32,
    ask_at: f64,
}
impl Haul {
    /// Somebody stands at the cable: whether the driver waits for them a little longer. They are asked to step aside.
    fn waits(&mut self, clock: &Clock, [from, to]: [Vec3; 2], out: &mut Out, heard: bool) -> bool {
        if self.waited >= CLEARS {
            return false;
        }
        if clock.seconds >= self.ask_at {
            out.aside.write(StepAside { from, to });
            if heard && self.waited == 0.0 {
                out.says("Tow driver", "Stand clear there, please!");
            }
            self.ask_at = clock.seconds + 1.0;
        }
        self.waited += clock.dt;
        true
    }
}

/// The cable: from the tip of the crane of a truck that stands on `ground` to the nearer end of the car, or to the one that hangs there.
pub(super) fn cable(ground: Vec3, truck: &Plan, car: &Plan, y: f32, hangs: Option<bool>) -> [Vec3; 2] {
    let back = ahead(truck.yaw) * -(truck.half.y - 0.25);
    let end = trailer::end(car, hangs.unwrap_or_else(|| trailer::nose_first(car, truck.at + back)));
    [ground + Vec3::new(back.x, 2.5, back.y), Vec3::new(end.x, y + 0.55, end.y)]
}

/// Whether somebody who stands at `p` is touched by a cable.
fn touches([from, to]: [Vec3; 2], p: Vec3) -> bool {
    let way = flat(to - from);
    let on = from.lerp(to, (flat(p - from).dot(way) / way.length_squared().max(1e-4)).clamp(0.0, 1.0));
    flat(on - p).length() < BESIDE && (-0.5..TALL).contains(&(on.y - p.y))
}

pub fn work(
    mut commands: Commands,
    clock: Res<Clock>,
    town: Res<Town>,
    mut rescue: ResMut<Rescue>,
    mut out: Out,
    mut units: Query<(&Body, &mut Unit)>,
    mut hands: Query<&mut Hand>,
    mut cars: Query<&mut Vehicle, Without<Unit>>,
) {
    let r = &mut *rescue;
    let now = clock.seconds;
    for (body, mut unit) in &mut units {
        let unit = &mut *unit;
        // It hangs there, but somebody has got into it or taken it off.
        if let Some(t) = &unit.tow
            && r.car(t.car).is_none_or(|c| !c.empty || c.owner != RESCUE && now - unit.since > 1.0 && unit.duty != Duty::Work)
        {
            unhook(&mut commands, &mut out, r, unit);
        }
        if unit.duty != Duty::Work || unit.kind.need != Need::Tow {
            continue;
        }
        let truck = Plan { at: flat(body.at), yaw: body.yaw, half: unit.kind.half };
        let Some([driver, _]) = unit.hands(r) else { continue };
        let mut h = match std::mem::take(&mut unit.work) {
            Work::Haul(h) => h,
            _ => {
                let job = unit.job.filter(|j| {
                    let there = r.car(j.who).is_some_and(|c| c.empty && c.plan.at.distance(truck.at) < REACH);
                    there && unit.tow.is_none()
                });
                let Some(job) = job else {
                    if unit.job.and_then(|j| r.car(j.who)).is_some_and(|c| c.empty) {
                        not_from_here(r, unit, now, "it is out of reach");
                    } else {
                        // Somebody sits in it again, or it is gone.
                        if let Some(job) = unit.job.take() {
                            r.calls.give_up(job.who.to_bits(), Need::Tow);
                        }
                        unit.set(Duty::Pack, now);
                    }
                    continue;
                };
                Haul { car: job.who, step: Step::Walk, since: now, held: 0.0, waited: 0.0, ask_at: 0.0 }
            }
        };
        let Some(car) = r.car(h.car).copied().filter(|c| c.empty) else {
            if unit.tow.is_some() {
                unhook(&mut commands, &mut out, r, unit);
            }
            // An occupied or missing car no longer blocks the road as an abandoned car.
            if let Some(job) = unit.job.take() {
                r.calls.forget(job.who.to_bits(), Need::Tow);
            }
            unit.set(Duty::Pack, now);
            continue;
        };
        let mut order = |task: Task| {
            if let Ok(mut hand) = hands.get_mut(driver)
                && hand.task != task
            {
                hand.task = task;
            }
        };
        let waited = now - h.since;
        let heard = r.player().is_some_and(|p| p.at.distance(body.at) < HEARD);
        let nose = trailer::nose_first(&car.plan, truck.at);
        let end = trailer::end(&car.plan, nose);
        let stand = end + (end - car.plan.at).normalize_or(Vec2::Y) * 0.65;
        let far = spot(r, driver).map_or(f32::INFINITY, |p| p.distance(stand));
        let line = cable(body.at, &truck, &car.plan, car.y, None);
        // Anybody on foot at the cable, or at the end that is `pulled`; the player as well.
        let people = |r: &Rescue, pulled: Option<Vec2>| {
            let at = |p: Vec3| touches(line, p) || pulled.is_some_and(|e| flat(p).distance(e) < 1.2);
            r.folk.iter().any(|f| f.car.is_none() && !f.limp && !f.dead && f.who != driver && at(f.at))
        };
        match h.step {
            Step::Walk => {
                order(Task::Go { to: stand, run: false });
                if far < 0.9 || waited > PATIENCE && far < 3.0 {
                    (h.step, h.since) = (Step::Hook, now);
                    out.noise("metal_light", Vec3::new(end.x, car.y, end.y));
                } else if waited > PATIENCE {
                    not_from_here(r, unit, now, "the driver does not get to it");
                    continue;
                }
            }
            Step::Hook => {
                order(Task::Kneel { to: stand, facing: car.plan.at });
                if waited > HOOKS && !(people(r, None) && h.waits(&clock, line, &mut out, heard)) {
                    let Some(winch) = winch(r, &town.solids, &truck, &car, unit_car(r, &truck), 0.0) else {
                        let on = if unit.beyond { "Not today." } else { "I'll try the other side." };
                        out.says("Tow driver", &format!("No room to pull it round. {on}"));
                        not_from_here(r, unit, now, "there is no room to pull it round");
                        continue;
                    };
                    out.release.write(Release { entity: h.car, to: RESCUE });
                    // One of our own that was left behind is a car like any other now.
                    commands.entity(h.car).remove::<(Unit, RescueVehicle)>().try_insert(Motion::Guided);
                    if let Ok(mut vehicle) = cars.get_mut(h.car) {
                        (vehicle.siren, vehicle.horn, vehicle.lights, vehicle.blinker) = (false, false, false, 0);
                    }
                    let from = body.at + Vec3::Y * 2.0;
                    let cable = commands.spawn(Bar { from, to: from, thick: 0.05, of: Stuff::Cable }).id();
                    let pulled = trailer::end(&car.plan, winch.nose);
                    unit.tow = Some(Tow { car: h.car, cable, winch, end: pulled, settled: false, held: false });
                    out.noise("winch", body.at);
                    if heard {
                        out.says("Tow driver", "Mind the cable, please!");
                    }
                    (h.step, h.since) = (Step::Pull, now);
                }
            }
            Step::Pull => {
                let Some(tow) = &mut unit.tow else {
                    unit.set(Duty::Pack, now);
                    continue;
                };
                // The driver works the winch from the side the car does not come by.
                let side = if tow.winch.way.first().map_or(truck.local(car.plan.at).x, |p| truck.local(*p).x) > 0.0 { -1.0 } else { 1.0 };
                let to = truck.at + right(truck.yaw) * side * (truck.half.x + 0.7) - ahead(truck.yaw) * 1.6;
                order(Task::Handle { to, facing: truck.at - ahead(truck.yaw) * 2.0 });
                // Nobody is pulled over, and no car is pushed: it waits a while for both.
                let pulled = (!tow.winch.way.is_empty()).then_some(tow.end);
                let car_there = |p: Vec2| r.cars.iter().any(|c| c.who != h.car && c.plan.at != truck.at && c.plan.holds(p, 0.9));
                let cars = h.held < HELD && pulled.is_some_and(car_there);
                h.held += if cars { clock.dt } else { 0.0 };
                let people = !tow.settled && people(r, pulled) && h.waits(&clock, line, &mut out, heard);
                tow.held = people || cars;
                if tow.settled {
                    unit.job = None;
                    info!(
                        "{now:.1} the car hangs on the tow truck at {:.0}, {:.1} m behind its middle",
                        truck.at,
                        car.plan.at.distance(truck.at)
                    );
                    out.noise("metal_medium", body.at);
                    if heard {
                        out.says("Tow driver", "It hangs. Off we go.");
                    }
                    unit.set(Duty::Pack, now);
                    continue;
                }
            }
        }
        unit.work = Work::Haul(h);
    }
}

/// Which cars the trucks come for. A truck that turns away or is lost has no job any more, and none keeps one for longer than its
/// [`crate::service::Watch`] allows.
pub fn fetches(units: Query<&Unit>, mut out: MessageWriter<Fetches>) {
    let jobs = units.iter().filter(|u| u.kind.need == Need::Tow).filter_map(|u| u.job);
    out.write_batch(jobs.map(|j| Fetches { car: j.who }));
}

/// How a truck that stands at `truck` pulls the car round itself, with so much to `spare` on all sides.
pub(super) fn winch(r: &Rescue, solids: &Solids, truck: &Plan, car: &CarSeen, me: Option<Entity>, spare: f32) -> Option<trailer::Winch> {
    // Whoever stands in the traffic drives on.
    let others = r.cars.iter().filter(|c| c.empty && c.owner != "traffic" && c.who != car.who && Some(c.who) != me);
    let others: Vec<Vec2> = others.map(|c| c.plan.at).filter(|p| p.distance(truck.at) < REACH + 14.0).collect();
    trailer::Winch::plan(truck, &car.plan, |p| {
        others.iter().all(|q| q.distance(p.at) > 2.3 + spare)
            && solids.rect_contact(p.at, ahead(p.yaw), p.half * 0.92 + spare, car.y + 0.4, car.y + 1.3).is_none()
    })
}

/// Whether a truck that stands there could pull the car in question to its hook. What is no longer there is not its concern.
pub(super) fn pulls(r: &Rescue, solids: &Solids, me: Entity, truck: &Plan, car: Entity) -> bool {
    r.car(car).is_none_or(|c| winch(r, solids, truck, c, Some(me), 0.0).is_some())
}

/// It drives on to the other side of the car, and gives up when it stands there. Then another truck may try.
fn not_from_here(r: &mut Rescue, unit: &mut Unit, now: f64, why: &str) {
    if let Some(job) = unit.job {
        let on = if unit.beyond { "gives up on" } else { "tries the other side of" };
        info!("{now:.1} the tow truck {on} the car at {:.0}: {why}", flat(job.at));
        if unit.beyond {
            unit.job = None;
            r.calls.give_up(job.who.to_bits(), Need::Tow);
        } else {
            unit.goes_beyond();
        }
    }
    unit.set(Duty::Pack, now);
}

/// Our own entity among the cars.
fn unit_car(r: &Rescue, truck: &Plan) -> Option<Entity> {
    r.cars.iter().find(|c| c.plan.at.distance(truck.at) < 0.1).map(|c| c.who)
}
