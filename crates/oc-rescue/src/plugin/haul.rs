//! The tow truck at work: the driver hooks the car up, the winch pulls it round the truck, and off they go.

use super::{CarSeen, Duty, Hand, Out, RESCUE, Rescue, Task, Tow, Unit, Work, spot, unhook};
use crate::{
    Plan, ahead,
    calls::Need,
    flat, right, trailer,
    wants::{Bar, RescueVehicle, Stuff},
};
use bevy::prelude::*;
use oc_city::collide::World as Solids;
use oc_contract::{Body, Clock, Motion, Release, Town, Vehicle};

/// Nothing further away than this can be hooked up.
pub(super) const REACH: f32 = 26.0;
const PATIENCE: f64 = 22.0;
/// Seconds to hook it up.
const HOOKS: f64 = 3.0;
/// The winch waits so long for whatever stands in the way.
const HELD: f32 = 25.0;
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
                        not_today(r, unit, now, "it is out of reach");
                    } else {
                        // Somebody sits in it again, or it is gone.
                        if let Some(job) = unit.job.take() {
                            r.calls.give_up(job.who.to_bits(), Need::Tow);
                        }
                        unit.set(Duty::Pack, now);
                    }
                    continue;
                };
                Haul { car: job.who, step: Step::Walk, since: now, held: 0.0 }
            }
        };
        let Some(car) = r.car(h.car).copied().filter(|c| c.empty) else {
            if unit.tow.is_some() {
                unhook(&mut commands, &mut out, r, unit);
            }
            unit.job = None;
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
        match h.step {
            Step::Walk => {
                order(Task::Go { to: stand, run: false });
                if far < 0.9 || waited > PATIENCE && far < 3.0 {
                    (h.step, h.since) = (Step::Hook, now);
                    out.noise("metal_light", Vec3::new(end.x, car.y, end.y));
                } else if waited > PATIENCE {
                    not_today(r, unit, now, "the driver does not get to it");
                    continue;
                }
            }
            Step::Hook => {
                order(Task::Kneel { to: stand, facing: car.plan.at });
                if waited > HOOKS {
                    let Some(winch) = winch(r, &town.solids, &truck, &car, unit_car(r, &truck), 0.0) else {
                        out.says("Tow driver", "No room to pull it round. Not today.");
                        not_today(r, unit, now, "there is no room to pull it round");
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
                let ahead_of = tow.end;
                let people = r.folk.iter().any(|f| f.car.is_none() && !f.limp && flat(f.at).distance(ahead_of) < 1.2 && f.who != driver);
                let cars = r.cars.iter().any(|c| c.who != h.car && c.plan.at != truck.at && c.plan.holds(ahead_of, 0.9));
                tow.held = (people || cars) && h.held < HELD && !tow.winch.way.is_empty();
                h.held += if tow.held { clock.dt } else { 0.0 };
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

/// This one stays where it is until nobody looks: no truck comes for it again.
fn not_today(r: &mut Rescue, unit: &mut Unit, now: f64, why: &str) {
    if let Some(job) = unit.job.take() {
        info!("{now:.1} the tow truck gives up on the car at {:.0}: {why}", flat(job.at));
        r.calls.give_up_for_good(job.who.to_bits(), Need::Tow);
    }
    unit.set(Duty::Pack, now);
}

/// Our own entity among the cars.
fn unit_car(r: &Rescue, truck: &Plan) -> Option<Entity> {
    r.cars.iter().find(|c| c.plan.at.distance(truck.at) < 0.1).map(|c| c.who)
}
