//! What comes with many stars: the roadblock with its spike strip, and the helicopter. And the marks on the map.

use super::{Duty, Out, POLICE, Police, Standing, Unit, make_unit, vacant};
use crate::{
    ahead, flat, force,
    heli::{self, Heli},
    right, roadblock, shapes,
    wanted::State,
    wants::{Helicopter, RedLanes, SpikeStrip, Spiked},
};
use bevy::prelude::*;
use oc_contract::{Blip, BlipIcon, Blips, Body, Clock, Keeper, Owner, Town, View};

/// Roadblocks in one hunt.
const BLOCKS: u32 = 4;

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
    if let Some(block) = &p.block {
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
        let over = p.level.stars() < roadblock::FROM_STARS
            || now - block.since > roadblock::LIFETIME
            || p.level.last_known().is_some_and(|l| block.plan.past(flat(l)) > roadblock::PASSED);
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
            red.0.clear();
            (p.block, p.next_block) = (None, now + roadblock::COOLDOWN);
        }
        return;
    }
    // Only for a driver whose way they know.
    let stars = p.level.stars();
    let chase = matches!(p.level.state(), State::Pursuit | State::Search);
    if stars < roadblock::FROM_STARS || !chase || mark.car.is_none() || p.blocks_made >= BLOCKS || now < p.next_block || p.busted.is_some()
    {
        return;
    }
    let (Some(lead), Some(heading)) = (p.level.last_known(), p.level.heading()) else { return };
    p.next_block = now + 2.0;
    let fits = |b: &roadblock::Block| {
        b.at.distance(here) > 45.0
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
    out.radio("Roadblock in place ahead of the suspect.");
    p.block = Some(Standing { plan, since: now, strip: lying, cars });
}

/// The helicopter's own state.
#[derive(Component)]
pub struct Pilot(pub Heli);

pub fn helicopter(
    mut commands: Commands,
    clock: Res<Clock>,
    mut police: ResMut<Police>,
    mut out: Out,
    mut helis: Query<(Entity, &mut Body, &mut Pilot, &mut Helicopter)>,
) {
    let p = &mut *police;
    let Some(mark) = p.mark.as_ref() else { return };
    let stars = if p.busted.is_some() { 0 } else { p.level.stars() };
    let goal = p.level.last_known().map(flat);
    let seen = p.level.identified().then(|| flat(mark.at));
    let mut flying = false;
    for (it, mut body, mut pilot, mut shown) in &mut helis {
        flying = true;
        if pilot.0.step(clock.dt, stars, goal, seen) {
            commands.entity(it).try_despawn();
            continue;
        }
        let h = pilot.0;
        *body = Body { at: h.at, yaw: h.yaw, velocity: Vec3::new(h.velocity.x, 0.0, h.velocity.y), half: body.half };
        *shown = Helicopter { beam: Vec3::new(h.beam.x, 0.0, h.beam.y), lit: h.lit };
    }
    // One helicopter in a hunt.
    if let Some(goal) = goal
        && stars >= heli::FROM_STARS
        && !flying
        && !p.heli_sent
    {
        p.heli_sent = true;
        let h = Heli::new(goal, p.dice.between(-3.1, 3.1));
        let body = Body { at: h.at, yaw: h.yaw, velocity: Vec3::ZERO, half: Vec3::new(0.9, 1.4, 4.0) };
        commands.spawn((body, Owner(POLICE), Pilot(h), Helicopter { beam: h.at, lit: false }));
        out.radio("Air unit is on its way.");
    }
}

/// Police cars, the helicopter and callers on the map while the player is wanted or somebody phones.
pub fn blips(
    clock: Res<Clock>,
    police: Res<Police>,
    blips: Option<ResMut<Blips>>,
    units: Query<(Entity, &Body, &Unit)>,
    helis: Query<&Body, With<Pilot>>,
) {
    let Some(mut blips) = blips else { return };
    blips.0.retain(|key, _| !key.starts_with("police:"));
    let Some(mark) = &police.mark else { return };
    let mut put = |key: String, at: Vec3, icon: BlipIcon, far: bool| blips.0.insert(format!("police:{key}"), Blip { at, icon, far });
    if police.level.stars() > 0 {
        for (car, body, unit) in &units {
            let manned = unit.crew.iter().any(|c| police.alive(*c));
            if manned && matches!(unit.duty, Duty::Respond | Duty::Block) && body.at.distance(mark.at) < 220.0 {
                put(format!("car:{}", car.to_bits()), body.at, BlipIcon::Police, false);
            }
        }
        if let Some(body) = helis.iter().next() {
            put("air".into(), body.at.with_y(0.0), BlipIcon::Police, false);
        }
    }
    // A caller blinks: there is still time to stop them.
    if (clock.seconds * 3.0) as i64 % 2 == 0 {
        for call in police.level.calls().iter().filter(|c| !c.official) {
            if let Some(f) = police.folk.iter().find(|f| f.who.to_bits() == call.who && !f.dead) {
                put(format!("call:{}", call.who), f.at, BlipIcon::Enemy, false);
            }
        }
    }
}
