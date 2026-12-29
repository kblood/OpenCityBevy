//! The cab the player rings for, and the fire truck that comes to burning cars by itself.

use super::{
    Desk,
    cast::{Job, NewCar, NewPerson},
    colour,
    stage::{Hero, Stage},
    work::hose,
};
use crate::{
    emergency::{Service, beside},
    fire::{self, ENTER, Event, PACE},
    map::{heading, length},
    taxi::cab_price,
};
use bevy::prelude::*;
use oc_contract::*;

pub struct Cab {
    to: Vec2,
    name: String,
    price: i64,
    /// Where it comes to.
    meet: Vec2,
    stage: Stand,
}
enum Stand {
    Coming {
        since: f64,
        /// Seconds it has not got on.
        stood: f32,
        /// When the log last had where it is.
        told: f64,
    },
    Waiting {
        since: f64,
    },
    Riding {
        from: f64,
    },
    /// There; the player is let out.
    There {
        since: f64,
        asked: bool,
    },
}

/// The first place a cab goes to, when the player has marked one on the map.
pub const MARK: &str = "Your map mark";
const COMES: f64 = 120.0;
const WAITS: f64 = 75.0;
/// So long after it came, at most, it waits for whoever goes with the player.
const HOLDS: f64 = 90.0;
/// Every so many seconds the log has where the cab is.
const TELLS: f64 = 10.0;
/// So near the meeting place, standing for so many seconds, it does not try to get any nearer.
const NEARLY: (f32, f32) = (35.0, 12.0);
/// So near the cab's side one can get in.
const REACH: f32 = 4.5;

/// Where a cab takes people, and the price from here.
pub fn stops(desk: &Desk, hero: &Hero) -> Vec<(String, i64)> {
    let here = desk.map.nearest_lane(hero.at(), None);
    let price = |to: Vec2| {
        let to = desk.map.nearest_lane(to, None)?;
        Some(cab_price(desk.map.road(here?, to).map(|l| length(&l))?))
    };
    // The player's own mark comes first.
    let mark = desk.mark.and_then(|at| Some((MARK.to_string(), price(at)?)));
    // No road leads over the bay: on either side only the places of that side are left.
    let known = |(name, at): (&str, Vec2)| Some((name.to_string(), price(at)?));
    mark.into_iter().chain(desk.jobs.cab.places(&desk.map).filter_map(known)).collect()
}

pub fn call(desk: &mut Desk, st: &mut Stage, hero: &Hero, n: usize) {
    let Some((name, price)) = desk.stops.get(n).cloned() else { return };
    let known = || desk.jobs.cab.places(&desk.map).find(|(s, _)| *s == name).map(|(_, at)| at);
    let Some(to) = (if name == MARK { desk.mark } else { known() }) else { return };
    let to = desk.map.nearest_lane(to, None).map(|s| beside(&s));
    let meet = desk.map.nearest_lane(hero.at(), None).map(|s| s.at);
    let from = desk.map.comes_from(hero.at(), 70.0, 220.0, 130.0, |p| st.sees(p) || st.car_near(p, 7.0));
    let (Some(to), Some(meet), Some(from)) = (to, meet, from) else {
        st.answer("No cab is free.", false);
        return;
    };
    desk.troupe.dismiss(Job::Cab, st.now());
    let firm = &desk.jobs.cab;
    let (at, yaw) = (from.at, heading(from.way));
    let new = NewCar { id: "cab", model: &firm.model, paint: colour(&firm.paint), keeper: Keeper::Civilian, at, yaw, motion: Motion::Free };
    let cab = desk.troupe.car(Job::Cab, new, st);
    let seed = 6000 + (st.now() as u32) % 97;
    desk.troupe.person(Job::Cab, NewPerson { id: "cabbie", role: Role::Story, seed, at, height: None, yaw, weapon: None }, st);
    desk.troupe.list.last_mut().expect("just made").seat = Some((cab, 0));
    st.answer(format!("{}: a cab is on its way", firm.name), false);
    if let Some(goal) = desk.map.nearest_lane(hero.at(), None) {
        let metres = desk.map.by_road(&desk.map.rest(goal), from, goal);
        info!("{:.1} a cab comes from {at:.0} to {meet:.0}, {metres:.0} m by road", st.now());
    }
    desk.cab = Some(Cab { to, name, price, meet, stage: Stand::Coming { since: st.now(), stood: 0.0, told: st.now() } });
}

pub fn send_away(desk: &mut Desk, st: &mut Stage) {
    if let Some(cab) = desk.cab.take() {
        if matches!(cab.stage, Stand::Riding { .. }) {
            // The same as getting out on the way.
            st.give(-(cab.price / 2), "Cab fare");
        }
        desk.troupe.dismiss(Job::Cab, st.now());
    }
}

fn off(desk: &mut Desk, st: &mut Stage, why: &str) {
    if !why.is_empty() {
        st.tell(why, false);
    }
    desk.troupe.dismiss(Job::Cab, st.now());
}

pub fn cab(desk: &mut Desk, st: &mut Stage, hero: &Hero) {
    let Some(mut cab) = desk.cab.take() else { return };
    let now = st.now();
    let Some((car, there)) = desk.troupe.get(Job::Cab, "cab").map(|e| (e.entity, e.there)) else {
        return off(desk, st, "The cab does not come.");
    };
    let driver = desk.troupe.get(Job::Cab, "cabbie").map(|e| e.entity);
    if !there || driver.is_none_or(|d| st.at(d).is_none()) {
        desk.cab = Some(cab);
        return;
    }
    let at = st.at(car).unwrap_or(cab.meet);
    let sits = hero.car == Some(car);
    // Stolen, wrecked, or the driver has seen enough.
    if hero.wheel() == Some(car) || st.shape(car) <= 0.0 || driver.is_some_and(|d| st.is_dead(d)) {
        return off(desk, st, "");
    }
    if st.wanted.stars > 0 && !sits {
        return off(desk, st, "The cab turned round when it saw the police.");
    }
    if hero.dead {
        return off(desk, st, "");
    }
    let Desk { map, troupe, .. } = desk;
    let Some(e) = troupe.get_mut(Job::Cab, "cab") else { return };
    let seated = driver.is_some_and(|d| e.has_driver(st, d));

    match cab.stage {
        Stand::Coming { since, ref mut stood, ref mut told } => {
            // The player walks on: so does the meeting place.
            if hero.off(cab.meet) > 45.0
                && let Some(spot) = map.nearest_lane(hero.at(), None)
            {
                cab.meet = spot.at;
            }
            // In a queue round the corner the player walks the rest. One before a red light moves on.
            let stands =
                seated && !e.driver.at_red() && at.distance(cab.meet) < NEARLY.0 && st.pose(car).is_some_and(|p| p.speed.abs() < 0.5);
            *stood = if stands { *stood + st.dt() } else { 0.0 };
            let nearly = *stood > NEARLY.1;
            let arrived = seated && e.drive(st, map, cab.meet, 1.0, true) || nearly;
            st.blip("cab", at, BlipIcon::Car, true);
            let late = now - since > COMES;
            if (arrived || late || now - *told > TELLS)
                && let Some(pose) = st.pose(car)
            {
                *told = now;
                let what = if arrived { "is there" } else { "is on its way" };
                let ((gap, block), left) = (st.gap(car, pose, &e.driver), e.driver.left(at));
                let before =
                    block.map_or("nothing".into(), |b| format!("a car{} at {:.0}", if b.manned { " with a driver" } else { "" }, b.at));
                info!(
                    "{now:.1} the cab {what} after {:.0} s: at {at:.0}, {:.1} m/s, {left:.0} m to go, {gap:.0} m free, before it {before}{}",
                    now - since,
                    pose.speed,
                    if e.driver.at_red() { ", the light is red" } else { "" }
                );
            }
            if arrived {
                cab.stage = Stand::Waiting { since: now };
                st.play_at("horn", at);
                st.tell("Your cab is here", false);
            } else if late {
                return off(desk, st, "The cab got stuck in traffic.");
            }
        }
        Stand::Waiting { since } => {
            e.brake(st);
            e.lights(st, false, 1);
            st.blip("cab", at, BlipIcon::Car, true);
            // Whoever comes along gets in too; after a while it goes without them.
            let mate = st.along.0.filter(|m| {
                let near = st.at(*m).is_some_and(|p| p.distance(at) < 25.0);
                sits && near && now - since < HOLDS && st.seat(*m).map(|s| s.car) != Some(car)
            });
            if sits && mate.is_none() {
                cab.stage = Stand::Riding { from: now };
                e.lights(st, false, 0);
                let line = format!("{}, right away.", cab.name);
                st.speak("Driver", &line);
            } else if hero.car.is_none() && hero.off(at) < REACH {
                // Above core's "get in", which would steal it.
                if st.offer(24, &format!("Ride to {} - ${}", cab.name, cab.price)) {
                    if st.wallet.funds() < cab.price {
                        st.answer("You cannot pay for that.", false);
                        return off(desk, st, "");
                    }
                    st.get_in.write(GetIn { who: hero.id, car, seat: 2, force: false });
                }
            } else if now - since > WAITS {
                return off(desk, st, "The cab did not wait any longer.");
            }
        }
        Stand::Riding { from } => {
            if !sits {
                // Out on the way: half the ride was driven, and all of it is not worth an argument.
                st.give(-(cab.price / 2), "Cab fare");
                return off(desk, st, "");
            }
            let mut arrived = seated && e.drive(st, map, cab.to, 1.1, true);
            st.mark(cab.to, 4.0);
            // With the police after them it would be a way to vanish.
            if !arrived && now - from > 2.0 && st.wanted.stars == 0 && st.offer(24, "Skip the ride") {
                let yaw = map.nearest_lane(cab.to, None).map_or(0.0, |s| heading(s.way));
                let place = st.ground(cab.to);
                st.teleport.write(Teleport { who: car, at: place, yaw });
                arrived = true;
            }
            if arrived {
                e.brake(st);
                st.give(-cab.price, "Cab fare");
                st.tell(format!("{} - ${}", cab.name, cab.price), false);
                cab.stage = Stand::There { since: now, asked: false };
            }
        }
        Stand::There { since, asked } => {
            e.brake(st);
            if !sits || now - since > 5.0 {
                return off(desk, st, "");
            }
            if !asked && now - since > 0.3 {
                st.get_out.write(GetOut { who: hero.id, dive: false });
                cab.stage = Stand::There { since, asked: true };
            }
        }
    }
    desk.cab = Some(cab);
}

// ---- the fire service ---------------------------------------------------------------------------------------------------

/// Fires farther from the player than this burn alone.
const SEEN: f32 = 160.0;

pub fn fire(desk: &mut Desk, st: &mut Stage, hero: &Hero) {
    // The player's own fire run needs no other truck.
    let ours: Vec<Entity> =
        desk.troupe.list.iter().filter(|e| e.car && (e.id == "burning" || e.job == Job::Fire)).map(|e| e.entity).collect();
    let alight = |e: Entity| st.vehicles.get(e).is_ok_and(|v| v.on_fire) && !ours.contains(&e);
    let goal = desk.fire.at;
    let busy = desk.fire.stage != fire::Stage::Idle;
    // Hardly ever does anything burn: only then is it worth to look at everybody.
    let any = st.vehicles.iter().any(|v| v.on_fire);
    let burning = any
        .then(|| st.vehicles_at())
        .into_iter()
        .flatten()
        .filter(|(e, at)| alight(*e) && hero.off(*at) < SEEN)
        // One that is being dealt with stays the one.
        .min_by(|a, b| if busy { a.1.distance(goal).total_cmp(&b.1.distance(goal)) } else { hero.off(a.1).total_cmp(&hero.off(b.1)) });

    let truck = desk.troupe.get(Job::Fire, "truck").map(|e| (e.entity, e.there));
    let pose = truck.filter(|(e, _)| st.shape(*e) > 0.0 && hero.wheel() != Some(*e)).and_then(|(e, _)| st.pose(e));
    let sight = fire::Sight {
        dt: st.dt(),
        burning: burning.map(|b| b.1),
        truck: pose.map(|p| (p.at, p.speed)),
        unseen: pose.is_none_or(|p| hero.off(p.at) > 60.0 && !st.sees(p.at)),
    };
    match desk.fire.step(sight) {
        Some(Event::Send(to)) => {
            let from = desk.map.comes_from(to, ENTER.0, ENTER.1, ENTER.2, |p| st.sees(p) || st.car_near(p, 9.0));
            let look = desk.jobs.depots.iter().find(|d| d.service == Service::Fire).map(|d| (d.model.clone(), colour(&d.paint)));
            let (Some(from), Some((model, paint))) = (from, look) else { return };
            let (at, yaw) = (from.at, heading(from.way));
            let new = NewCar { id: "truck", model: &model, paint, keeper: Keeper::Civilian, at, yaw, motion: Motion::Free };
            let truck = desk.troupe.car(Job::Fire, new, st);
            for (n, id) in ["driver", "mate"].into_iter().enumerate() {
                let new = NewPerson { id, role: Role::Firefighter, seed: 7000 + n as u32, at, height: None, yaw, weapon: None };
                desk.troupe.person(Job::Fire, new, st);
                desk.troupe.list.last_mut().expect("just made").seat = Some((truck, n as u8));
            }
        }
        Some(Event::Water(_)) => {
            if let (Some((truck, _)), Some((wreck, _))) = (truck, burning) {
                // A puff at a time.
                let puff = |t: f64| (t / 0.12).floor();
                if puff(st.now()) != puff(st.now() - f64::from(st.dt())) {
                    hose(st, truck, wreck, 0.12);
                }
            }
        }
        Some(Event::Leave) => {
            if let Some(e) = desk.troupe.get_mut(Job::Fire, "truck") {
                e.forget_way();
                e.lights(st, false, 0);
            }
        }
        Some(Event::Gone) => desk.troupe.dismiss(Job::Fire, st.now()),
        None => {}
    }

    let (stage, place) = (desk.fire.stage, desk.fire.at);
    let driver = desk.troupe.get(Job::Fire, "driver").map(|e| e.entity);
    let Desk { map, troupe, .. } = desk;
    let Some(e) = troupe.get_mut(Job::Fire, "truck").filter(|e| e.there) else { return };
    if !driver.is_some_and(|d| e.has_driver(st, d)) {
        return;
    }
    e.rushes = stage == fire::Stage::Responding;
    match stage {
        fire::Stage::Responding => {
            e.lights(st, true, 0);
            // It stops short of the fire, not in it.
            let near = st.at(e.entity).is_some_and(|p| p.distance(place) < 13.0);
            if near {
                e.brake(st);
            } else {
                e.drive(st, map, place, PACE, true);
            }
        }
        fire::Stage::OnScene => {
            e.brake(st);
            e.lights(st, false, 2);
        }
        fire::Stage::Leaving => {
            // Anywhere far off will do; it is gone before it gets there.
            if let Some(home) = map.anchors.get("bus-stop-2").map(|a| a.at()) {
                e.drive(st, map, home, 1.0, false);
            }
        }
        _ => {}
    }
}
