//! The roadblock with its spike strip, and the marks on the map.

use super::{Cop, Duty, Out, POLICE, Police, Standing, Unit, air::Pilot, boats::Launch, make_unit, vacant};
use crate::{
    ahead, flat, force,
    heli::State as Flight,
    right, roadblock, shapes,
    wanted::State,
    wants::{RedLanes, SpikeStrip, Spiked},
};
use bevy::prelude::*;
use oc_contract::{Blip, BlipIcon, Blips, Body, Clock, Dead, Keeper, Owner, Seated, Town, View};

/// Roadblocks in one hunt, and how many may stand at once: one ahead of the suspect, one on the way back.
const BLOCKS: u32 = 12;
const AT_ONCE: usize = 2;
/// Seconds between the one and the other.
const BETWEEN: f64 = 9.0;

pub fn roadblock(
    mut commands: Commands,
    clock: Res<Clock>,
    town: Res<Town>,
    view: Option<Res<View>>,
    mut police: ResMut<Police>,
    mut out: Out,
    mut red: ResMut<RedLanes>,
    mut units: Query<&mut Unit>,
) {
    let p = &mut *police;
    let now = clock.seconds;
    let Some(mark) = p.mark.clone() else { return };
    let here = flat(mark.at);
    let (eye, forward) = view.map_or((mark.at, Vec3::Z), |v| (v.eye, v.forward));
    let level = &p.level;
    let mut gone = vec![];
    for (i, block) in p.blocks.iter().enumerate() {
        for c in p.cars.iter().filter(|c| c.keeper != Keeper::Police && c.velocity.length() > 1.0 && !p.spiked.contains(&c.who)) {
            if c.plan.at.distance(block.plan.strip.at) > 12.0 {
                continue;
            }
            let (f, r) = (ahead(c.plan.yaw) * c.plan.half.y * 0.62, right(c.plan.yaw) * c.plan.half.x * 0.85);
            if [f + r, f - r, r - f, -f - r].iter().any(|w| block.plan.strip.covers(c.plan.at + *w)) {
                out.spiked.write(Spiked { car: c.who });
                out.noise("crunch", Vec3::new(c.plan.at.x, mark.at.y + 0.3, c.plan.at.y));
                p.spiked.push(c.who);
                break;
            }
        }
        let over = level.stars() < roadblock::FROM_STARS
            || now - block.since > roadblock::LIFETIME
            || level.last_known().is_some_and(|l| block.plan.past(flat(l)) > roadblock::PASSED);
        let hidden = block.plan.at.distance(here) > 80.0 && !force::in_picture(eye, forward, block.plan.at, 240.0);
        if over && hidden {
            commands.entity(block.strip).try_despawn();
            for car in &block.cars {
                if let Ok(mut unit) = units.get_mut(*car) {
                    // The next look round takes the car and the officer away.
                    unit.duty = Duty::Leave;
                    unit.out = false;
                }
            }
            gone.push(i);
        }
    }
    for i in gone.into_iter().rev() {
        p.blocks.remove(i);
        red.0.clear();
        red.0.extend(p.blocks.iter().flat_map(|b| b.plan.lanes.iter().cloned()));
        p.next_block = now + roadblock::COOLDOWN;
    }
    // Only for a driver whose way they know.
    let stars = p.level.stars();
    let chase = matches!(p.level.state(), State::Pursuit | State::Search);
    let enough = p.blocks.len() >= AT_ONCE || p.blocks_made >= BLOCKS || now < p.next_block;
    if stars < roadblock::FROM_STARS || !chase || !mark.drives() || enough || p.busted.is_some() {
        return;
    }
    let (Some(lead), Some(heading)) = (p.level.last_known(), p.level.heading()) else { return };
    p.next_block = now + 2.0;
    // The second shuts the way back.
    let heading = if p.blocks.is_empty() { heading } else { crate::wrap(heading + std::f32::consts::PI) };
    let fits = |b: &roadblock::Block| {
        b.at.distance(here) > 45.0
            && force::hold_back(&p.fronts, here, b.at).is_none()
            && p.blocks.iter().all(|o| o.plan.at.distance(b.at) > 60.0)
            && b.cars.iter().all(|c| vacant(&p.cars, &town.solids, eye, forward, c.at, c.yaw))
            && !force::in_picture(eye, forward, b.strip.at, 90.0)
    };
    let Some(plan) = roadblock::plan(&p.roads, flat(lead), heading, stars, fits) else { return };
    let mut cars = vec![];
    for c in &plan.cars {
        cars.push(make_unit(&mut commands, &mut out, p, c.at, c.yaw, Duty::Block, 1, c.heavy, Some(c.post), now));
    }
    let strip = &plan.strip;
    let at = Vec3::new(strip.at.x, 0.0, strip.at.y);
    let half = Vec3::new(strip.length / 2.0, 0.05, roadblock::SPIKE_DEPTH / 2.0);
    let body = Body { at, yaw: strip.yaw, velocity: Vec3::ZERO, half };
    let lying = commands.spawn((body, Owner(POLICE), SpikeStrip { shape: shapes::strip(strip.length) })).id();
    red.0.extend(plan.lanes.iter().cloned());
    p.blocks_made += 1;
    out.radio(if p.blocks.is_empty() {
        "Roadblock in place ahead of the suspect."
    } else {
        "The road behind the suspect is shut as well."
    });
    p.blocks.push(Standing { plan, since: now, strip: lying, cars });
    p.next_block = now + BETWEEN;
}

/// An officer this far from their car has a mark of their own.
const ON_FOOT: f32 = 14.0;

/// Police cars, officers on foot and the helicopter on the map while the player is wanted.
pub fn blips(
    police: Res<Police>,
    blips: Option<ResMut<Blips>>,
    units: Query<(Entity, &Body, &Unit)>,
    helis: Query<(&Body, &Pilot)>,
    boats: Query<(Entity, &Body, &Launch)>,
    cops: Query<(Entity, &Body, &Cop), (Without<Dead>, Without<Seated>)>,
) {
    let Some(mut blips) = blips else { return };
    blips.0.retain(|key, _| !key.starts_with("police:"));
    let Some(mark) = &police.mark else { return };
    let mut put = |key: String, at: Vec3, icon: BlipIcon, far: bool| blips.0.insert(format!("police:{key}"), Blip { at, icon, far });
    if police.level.stars() > 0 {
        for (car, body, unit) in &units {
            let manned = unit.crew.iter().any(|c| police.alive(*c));
            if manned
                && !police.tactics.crews.quiet(car)
                && matches!(unit.duty, Duty::Respond | Duty::Block)
                && body.at.distance(mark.at) < 220.0
            {
                put(format!("car:{}", car.to_bits()), body.at, BlipIcon::Police, false);
            }
        }
        for (who, body, cop) in &cops {
            // One mark for a crew that walks together.
            let first = |u: &Unit| u.crew.iter().find(|c| cops.get(**c).is_ok()) == Some(&who);
            let walks =
                units.get(cop.unit).is_ok_and(|(_, car, u)| u.duty == Duty::Respond && first(u) && car.at.distance(body.at) > ON_FOOT);
            if walks && body.at.distance(mark.at) < 220.0 {
                put(format!("foot:{}", who.to_bits()), body.at, BlipIcon::Police, false);
            }
        }
        for (boat, body, _) in boats.iter().filter(|b| b.2.hunts() && b.2.manned(&police, b.0) && b.1.at.distance(mark.at) < 320.0) {
            put(format!("boat:{}", boat.to_bits()), body.at, BlipIcon::Police, false);
        }
        if let Some((body, _)) = helis.iter().find(|h| h.1.heli.state == Flight::Flying) {
            put("air".into(), body.at.with_y(0.0), BlipIcon::Police, false);
        }
    }
}
