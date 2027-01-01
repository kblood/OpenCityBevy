//! Firefighters at work: one with the hose and one who watches, until nothing burns any more.

use super::{Duty, Hand, Job, Out, Rescue, Task, Unit, Work, line, upon};
use crate::{
    Plan, ahead,
    calls::Need,
    flat, nav, right, wants,
    wants::{Bar, Nozzle, Stuff},
    water::{self, PIECES},
    yaw_of,
};
use bevy::prelude::*;
use oc_contract::{Body, Clock, Fx, Town, View};

/// They look for more fires this near while they are there.
const ROUND: f32 = 40.0;
const PATIENCE: f64 = 16.0;
/// A burning car gets water for so long before its fire counts as wet.
const SOAKS: f32 = 2.0;
/// The jet pushes this hard, and the same one not again for a moment.
const PUSH: f32 = 4.4;
const AGAIN: f64 = 1.5;
const SEEN_FROM: f32 = 110.0;
/// How near the player must be for the firefighters' shouted lines to reach them; further off the caption would be heard across town.
const HEARD_FROM: f32 = 60.0;
/// The nozzle is held this high.
const HIP: f32 = 1.08;
const LAID: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    Walk,
    Spray,
    /// The hose is rolled up.
    Roll,
}

#[derive(Clone, Debug)]
pub struct Hose {
    car: Entity,
    at: Vec3,
    spot: Vec2,
    step: Step,
    since: f64,
    wet: f32,
    splash_at: f64,
}

/// The nozzle, the hose on the ground and the jet.
#[derive(Clone, Debug)]
pub struct Kit {
    nozzle: Entity,
    laid: [Entity; LAID],
    jet: [Entity; PIECES],
}
impl Kit {
    fn new(commands: &mut Commands, at: Vec3) -> Kit {
        let bar = |of, thick| Bar { from: at, to: at, thick, of };
        let half = Vec3::splat(0.1);
        Kit {
            nozzle: commands.spawn((Body { at, yaw: 0.0, velocity: Vec3::ZERO, half }, Nozzle::default())).id(),
            laid: std::array::from_fn(|_| commands.spawn(bar(Stuff::Hose, 0.09)).id()),
            jet: std::array::from_fn(|i| commands.spawn(bar(Stuff::Water, 0.09 + 0.035 * i as f32)).id()),
        }
    }
    pub fn away(self, commands: &mut Commands) {
        for thing in self.laid.into_iter().chain(self.jet).chain([self.nozzle]) {
            commands.entity(thing).try_despawn();
        }
    }
}

/// Where the hose is joined to the engine: at the side, in the middle.
fn port(engine: &Plan, to: Vec2) -> Vec2 {
    let side = if engine.local(to).x < 0.0 { -1.0 } else { 1.0 };
    engine.at + right(engine.yaw) * side * (engine.half.x + 0.05) - ahead(engine.yaw) * 0.6
}

/// The next fire: the one they came for, or another one near.
fn begin(r: &mut Rescue, unit: &mut Unit, town: &Town, engine: &Plan, now: f64) -> Option<Hose> {
    let reach = Vec3::new(engine.at.x, 0.0, engine.at.y);
    let job = unit.job.map(|j| j.who).filter(|c| r.burns(*c));
    let next = job.or_else(|| {
        let room = unit.watch.worked < 95.0;
        r.calls.beside(Need::Fire, reach, ROUND).filter(|_| room).and_then(|i| Entity::try_from_bits(i.what))
    })?;
    r.calls.take(next.to_bits(), Need::Fire);
    let car = *r.car(next)?;
    let at = Vec3::new(car.plan.at.x, car.y, car.plan.at.y);
    unit.job = Some(Job { who: next, at });
    // Where one stands on firm ground and sees the fire, rather on the side of the engine.
    let base = yaw_of((engine.at - car.plan.at).normalize_or(Vec2::Y));
    let cars: Vec<Plan> = r.cars.iter().filter(|c| c.plan.at.distance(car.plan.at) < 20.0).map(|c| c.plan).collect();
    let stand = [0.35, -0.35, 0.8, -0.8, 1.3, -1.3, 1.9, -1.9, 2.6, -2.6, 0.0].into_iter().find_map(|turn| {
        let p = car.plan.at + ahead(base + turn) * water::REACH;
        let feet = upon(&town.solids, p, car.y);
        let free = nav::stands(&town.solids, feet.y, p, &cars) && !engine.holds(p, 0.6) && (feet.y - car.y).abs() < 0.8;
        (free && line(&town.solids, feet + Vec3::Y * HIP, at + Vec3::Y * 1.2)).then_some(p)
    });
    let spot = stand.unwrap_or(car.plan.at + ahead(base) * water::REACH * 0.8);
    Some(Hose { car: next, at, spot, step: Step::Walk, since: now, wet: 0.0, splash_at: 0.0 })
}

pub fn work(
    mut commands: Commands,
    clock: Res<Clock>,
    town: Res<Town>,
    view: Option<Res<View>>,
    mut rescue: ResMut<Rescue>,
    mut out: Out,
    mut units: Query<(&Body, &mut Unit), Without<Nozzle>>,
    mut hands: Query<&mut Hand>,
    mut nozzles: Query<(&mut Body, &mut Nozzle)>,
    mut bars: Query<&mut Bar>,
) {
    let r = &mut *rescue;
    let (now, dt) = (clock.seconds, clock.dt);
    for (body, mut unit) in &mut units {
        let unit = &mut *unit;
        if unit.duty != Duty::Work || unit.kind.need != Need::Fire {
            continue;
        }
        let engine = Plan { at: flat(body.at), yaw: body.yaw, half: unit.kind.half };
        let Some([lead, other]) = unit.hands(r) else { continue };
        let mut h = match std::mem::take(&mut unit.work) {
            Work::Hose(h) => h,
            _ => match begin(r, unit, &town, &engine, now) {
                Some(h) => h,
                None if unit.kit.is_some() => {
                    let car = unit.job.map_or(lead, |j| j.who);
                    Hose { car, at: body.at, spot: engine.at, step: Step::Roll, since: now, wet: 0.0, splash_at: 0.0 }
                }
                None => {
                    unit.job = None;
                    unit.set(Duty::Pack, now);
                    continue;
                }
            },
        };
        let mut order = |who: Entity, task: Task| {
            if let Ok(mut hand) = hands.get_mut(who)
                && hand.task != task
            {
                hand.task = task;
            }
        };
        let Some(me) = r.person(lead).map(|f| f.at) else { continue };
        let here = flat(me);
        let from = port(&engine, here);
        let waited = now - h.since;
        let target = flat(h.at);
        let watch = from + ahead(engine.yaw) * 1.4 + (from - engine.at).normalize_or(Vec2::X) * 1.0;
        let mut sprays = false;
        let mut next = None;
        match h.step {
            Step::Walk => {
                order(lead, Task::Go { to: h.spot, run: true });
                if other != lead {
                    order(other, Task::Handle { to: watch, facing: target });
                }
                if unit.kit.is_none() && here.distance(from) < 6.0 {
                    unit.kit = Some(Kit::new(&mut commands, me + Vec3::Y));
                    if heard(view.as_ref().map(|v| v.eye), me) {
                        out.says("Firefighter", "Water on! Keep clear of the hose!");
                    }
                    out.noise("clang", body.at);
                }
                if !r.burns(h.car) {
                    next = Some(None);
                } else if here.distance(h.spot) < 0.8 || waited > PATIENCE && here.distance(target) < 14.0 {
                    next = Some(Some(Step::Spray));
                } else if waited > PATIENCE * 2.0 {
                    r.calls.give_up(h.car.to_bits(), Need::Fire);
                    next = Some(None);
                }
            }
            Step::Spray => {
                order(lead, Task::Handle { to: here, facing: target });
                sprays = r.person(lead).is_some_and(|f| !f.limp);
                if let Some(car) = r.car(h.car) {
                    h.at = Vec3::new(car.plan.at.x, car.y, car.plan.at.y);
                }
                if !r.burns(h.car) && h.wet > SOAKS {
                    if heard(view.as_ref().map(|v| v.eye), h.at) {
                        out.says("Firefighter", "It is out. Well done!");
                    }
                    next = Some(None);
                } else if r.car(h.car).is_none() || here.distance(target) > 18.0 {
                    next = Some(None);
                }
            }
            Step::Roll => {
                order(lead, Task::Go { to: from, run: false });
                if here.distance(from) < 1.6 || waited > PATIENCE {
                    if let Some(kit) = unit.kit.take() {
                        kit.away(&mut commands);
                    }
                    unit.job = None;
                    unit.set(Duty::Pack, now);
                    continue;
                }
            }
        }

        // The hose lies from the engine to whoever holds it, and the water flies from there.
        if let Some(kit) = &unit.kit {
            let face = if sprays { yaw_of(target - here) } else { yaw_of((here - from).normalize_or(ahead(engine.yaw))) };
            let hold = here + ahead(face) * 0.42 + right(face) * 0.16;
            let hand = Vec3::new(hold.x, me.y + if sprays { HIP } else { 0.8 }, hold.y);
            let low = |t: f32| upon(&town.solids, from.lerp(here, t), me.y) + Vec3::Y * 0.06;
            let start = Vec3::new(from.x, body.at.y + 0.95, from.y);
            let laid = [start, low(0.12), low(0.86), hand];
            let mut set = |bar: Entity, a: Vec3, b: Vec3| {
                if let Ok(mut bar) = bars.get_mut(bar)
                    && (bar.from, bar.to) != (a, b)
                {
                    (bar.from, bar.to) = (a, b);
                }
            };
            for (i, bar) in kit.laid.iter().enumerate() {
                set(*bar, laid[i], laid[i + 1]);
            }
            let aim = h.at + Vec3::Y * 0.9;
            // It sweeps a little over the fire.
            let sweep = right(face) * ((now * 1.7).sin() as f32 * 0.7);
            let aim = aim + Vec3::new(sweep.x, 0.0, sweep.y);
            let tip = hand + Vec3::new(ahead(face).x, 0.1, ahead(face).y) * 0.4;
            let jet = water::jet(tip, aim);
            for (i, bar) in kit.jet.iter().enumerate() {
                if sprays { set(*bar, jet[i], jet[i + 1]) } else { set(*bar, tip, tip) }
            }
            if let Ok((mut place, mut nozzle)) = nozzles.get_mut(kit.nozzle) {
                (place.at, place.yaw) = (hand, face);
                nozzle.set_if_neq(Nozzle { open: sprays, up: if sprays { 0.2 } else { -0.5 } });
            }
            if sprays {
                h.wet += dt;
                if let Some(blaze) = r.blazes.get_mut(&h.car) {
                    blaze.wet += dt;
                    blaze.step(now, true);
                }
                if h.wet > SOAKS && r.car(h.car).is_some_and(|c| c.on_fire) {
                    out.water.write(wants::Water { car: h.car, seconds: dt });
                }
                push(r, &mut out, &jet, face, lead, now);
                if now >= h.splash_at && view.as_ref().is_none_or(|v| v.eye.distance(h.at) < SEEN_FROM) {
                    h.splash_at = now + 0.14;
                    let back = ahead(face) * -0.8;
                    out.fx(Fx::Splash, aim, Vec3::new(back.x, 1.6, back.y), 0.7);
                    if r.blazes.get(&h.car).is_some_and(|b| b.wet > 2.0) {
                        out.fx(Fx::Smoke, aim + Vec3::Y * 0.3, Vec3::Y * 2.0, 0.7);
                    }
                }
            }
        }
        match next {
            None => unit.work = Work::Hose(h),
            Some(Some(step)) => {
                (h.step, h.since) = (step, now);
                unit.work = Work::Hose(h);
            }
            // The next fire is looked for in the next frame.
            Some(None) => unit.job = None,
        }
    }
}

/// The jet pushes over whoever stands in it.
fn push(r: &mut Rescue, out: &mut Out, jet: &[Vec3], face: f32, me: Entity, now: f64) {
    r.hosed.retain(|(_, at)| now - at < AGAIN);
    let start = flat(jet[0]);
    for f in r.folk.iter().filter(|f| f.who != me && f.car.is_none() && !f.dead && flat(f.at).distance(start) < 12.0) {
        if water::hits(jet, f.at, 1.75) && !r.hosed.iter().any(|h| h.0 == f.who) {
            let way = ahead(face) * PUSH;
            r.hosed.push((f.who, now));
            out.shove.write(wants::Shove { who: f.who, change: Vec3::new(way.x, 0.6, way.y) });
            out.fx(Fx::Splash, f.at + Vec3::Y * 1.1, Vec3::new(-way.x, 2.0, -way.y) * 0.3, 0.9);
            out.noise("splash", f.at);
            if f.player {
                out.says("Firefighter", "Get out of the water!");
            }
        }
    }
}

/// Whether a line said at `at` reaches the player's ears: with no view to measure from, it does, as it always did.
fn heard(eye: Option<Vec3>, at: Vec3) -> bool {
    eye.is_none_or(|e| e.distance(at) < HEARD_FROM)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fire_across_town_is_not_heard() {
        let eye = Vec3::new(0.0, 1.7, 0.0);
        assert!(heard(Some(eye), Vec3::new(20.0, 0.0, 0.0)));
        assert!(!heard(Some(eye), Vec3::new(400.0, 0.0, 0.0)));
        assert!(heard(None, Vec3::new(400.0, 0.0, 0.0)));
    }
}
