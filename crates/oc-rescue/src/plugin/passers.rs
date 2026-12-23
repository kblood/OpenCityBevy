//! Writes into the log who gets past a vehicle of ours that stands, and who does not.

use super::{Duty, Rescue, Unit};
use crate::{
    Plan, flat,
    passing::{Car, News, Stood},
};
use bevy::prelude::*;
use oc_contract::{Body, Clock};

/// Seconds between two looks: a car moves less than its own way past us in that time.
const LOOK: f64 = 0.5;

/// It drives on, or is gone.
pub fn sum_up(unit: &mut Unit, now: f64) {
    let Some(s) = unit.others.take() else { return };
    info!(
        "{now:.1} {} stood {:.0} s at {:.0}, with cars near it for {:.0} s: {} drove past, {} waited 15 s or more behind it, {:.0} s at \
         most, and {} went elsewhere",
        unit.kind.model,
        now - s.since,
        s.van.at,
        s.about,
        s.past,
        s.waited,
        s.longest,
        s.elsewhere
    );
}

pub fn watch(clock: Res<Clock>, rescue: Res<Rescue>, mut next: Local<f64>, mut units: Query<(Entity, &Body, &mut Unit)>) {
    let (r, now) = (&*rescue, clock.seconds);
    // After the loading of another game the clock may be behind.
    if r.out == 0 || now < *next && *next - now < 2.0 * LOOK {
        return;
    }
    *next = now + LOOK;
    for (me, body, mut unit) in &mut units {
        let out_there = matches!(unit.duty, Duty::Work | Duty::Pack) || unit.duty == Duty::Go && unit.waits && unit.parked();
        let model = unit.kind.model;
        if !out_there || flat(body.velocity).length() > 0.3 {
            sum_up(&mut unit, now);
            continue;
        }
        let van = Plan { at: flat(body.at), yaw: body.yaw, half: unit.kind.half };
        let stood = unit.others.get_or_insert_with(|| Stood::new(van, now));
        let driven = r.cars.iter().filter(|c| c.who != me && !c.empty && !c.wreck && !c.off_road);
        let news = stood.step(now, driven.map(|c| Car { who: c.who.to_bits(), plan: c.plan, speed: c.velocity.length() }));
        for n in news {
            let who = |who: u64| r.cars.iter().find(|c| c.who.to_bits() == who).map_or("nobody", |c| c.owner);
            match n {
                News::Past { who: car, left, shut, waited } => {
                    let way = if shut { "in its way" } else { "beside its lane" };
                    let of = who(car);
                    info!(
                        "{now:.1} a car of {of} drives past {model} at {:.0}, {left:.1} m to the left, {way}, after {waited:.0} s",
                        van.at
                    );
                }
                News::Waits { who: car, gap, place, free } => {
                    let of = who(car);
                    info!(
                        "{now:.1} a car of {of} has waited 15 s behind {model} at {:.0}, {gap:.0} m from it, number {place} there; nobody \
                         was on the other side for {free:.0} s of that",
                        van.at
                    );
                }
            }
        }
    }
}
