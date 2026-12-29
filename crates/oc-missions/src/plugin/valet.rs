//! Somebody brings one of the player's own cars: they drive it up from out of sight and leave it at the kerb. Where no road goes it
//! is set down where the player does not look.

use super::{
    Desk, MISSIONS,
    cast::{CORE, Job, NewPerson},
    stage::{Hero, Stage},
};
use crate::{
    drive::kerb,
    map::{Map, Spot, fits, heading},
    phone::{Ride, VALET, VALET_FEE},
    sea,
    wants::{FetchCar, Stands},
};
use bevy::prelude::*;
use oc_city::outland;
use oc_contract::*;

/// A road that is not farther off than this is one to meet at.
const ROAD_NEAR: f32 = 90.0;
/// So far one walks to a car.
const WALKS: f32 = 40.0;
/// How long the car may take to be there and ours.
const ANSWERS: f64 = 3.0;
/// Then the driver has had enough of the traffic.
const COMES: f64 = 150.0;
/// When the player has gone this far from the meeting place, it moves after them. Looked at so often.
const MOVED_ON: f32 = 70.0;
const LOOKS: f64 = 2.0;
/// Places along the kerb, from the one that is nearest to the player.
const ALONG: [f32; 9] = [0.0, 7.0, -7.0, 14.0, -14.0, 21.0, -21.0, 28.0, -28.0];

const CAR: &str = "car";
const DRIVER: &str = "driver";

pub struct Valet {
    car: u32,
    name: String,
    /// On the lane beside the kerb where it is to stand; none when it is only set down.
    goal: Option<Vec2>,
    step: Step,
    since: f64,
    looked: f64,
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    /// The economy sets the car down, and then it has to be ours.
    Asked(Option<Entity>),
    Driving,
    /// It stands, and the driver gets out. Paid when it stands where it should.
    Parking {
        paid: bool,
    },
}

/// The player's own cars as the phone shows them.
pub fn rides(desk: &Desk, st: &Stage, hero: &Hero) -> Vec<Ride> {
    let mut rides: Vec<Ride> = Vec::new();
    for car in &st.own_cars.0 {
        let (right, why) = match car.stands {
            Stands::Towed => ("Tow lot", "It is in the tow lot. They want their money first."),
            Stands::Wrecked => ("Wrecked", "It is a wreck. There is nothing left to bring."),
            Stands::At(p) => {
                let off = hero.off(p);
                let why = match () {
                    () if hero.car.is_some() && off < 1.0 => "You are sitting in it.",
                    () if off < WALKS => "It is just round the corner.",
                    () if off < 3.0 * WALKS && st.sees(p) => "You can see it from here.",
                    () => "",
                };
                (desk.map.district(p), why)
            }
        };
        let ride = Ride { id: car.id, name: car.name.clone(), right: right.into(), why: (!why.is_empty()).then(|| why.into()) };
        // Two wrecks of one kind are one line.
        if !rides.contains(&ride) {
            rides.push(ride);
        }
    }
    rides
}

/// Why nobody can bring any car now. The phone itself knows of the police and of the money.
pub fn refusal(desk: &Desk, st: &Stage, hero: &Hero) -> Option<String> {
    let playing = desk.story.as_ref().filter(|s| s.playing()).map(|s| &s.run.mission);
    if let Some(m) = playing.filter(|m| m.no_cars) {
        return Some(format!("Not during {}.", m.name));
    }
    if let Some(work) = &desk.work {
        return Some(format!("Finish {} first.", work.name()));
    }
    let at = hero.at();
    let floats = sea::still(at).is_some_and(|water| st.ground(at).y <= water + 0.05);
    let flies = || {
        let craft = hero.car.filter(|c| st.vehicles.get(*c).is_ok_and(|v| sea::is_aircraft(&v.model)));
        craft.is_some_and(|c| st.height(c) > st.ground(at).y + 3.0)
    };
    let why = match () {
        () if desk.replay.is_some() && playing.is_none() => Some("Not now."),
        () if desk.valet.is_some() => Some("One of them is on its way already."),
        () if floats || outland::COAST.inland(at) > 0.0 || outland::ISLES.iter().any(|isle| isle.ring(at) < 1.0) => {
            Some("No road goes there.")
        }
        () if flies() => Some("Land first."),
        () => None,
    };
    why.map(Into::into)
}

/// The nearest free place at a kerb. `but` is the car that is to stand there.
fn meeting(map: &Map, st: &Stage, hero: &Hero, but: Option<Entity>) -> Option<Spot> {
    let near = map.nearest_lane(hero.at(), None).filter(|s| s.off < ROAD_NEAR)?;
    let lane = &map.lanes[near.lane];
    let free = |along: f32| {
        let (at, way) = lane.point(along);
        let place = kerb(at, way);
        let taken = st.vehicles_at().any(|(e, p)| Some(e) != but && p.distance(place) < 5.0);
        let stands = !taken && fits(&st.town.solids, place, heading(way)).is_ok();
        stands.then_some(Spot { along, at, way, off: hero.off(at), ..near })
    };
    ALONG.iter().map(|d| near.along + d).filter(|along| (4.0..lane.length - 4.0).contains(along)).find_map(free)
}

/// Somewhere near by where a car can stand and the player does not see it come: at a kerb, on the road through the wetland, or on
/// level ground that the player can walk to.
fn hidden(map: &Map, st: &Stage, hero: &Hero) -> Option<(Vec2, f32)> {
    let taken = |p: Vec2| st.sees(p) || st.car_near(p, 5.0);
    let stands = |p: Vec2, yaw: f32| !taken(p) && fits(&st.town.solids, p, yaw).is_ok();
    let spot = map.out_of_sight(hero.at(), 25.0, 130.0, 35.0, taken).map(|s| (kerb(s.at, s.way), heading(s.way)));
    if let Some((at, yaw)) = spot.filter(|(at, yaw)| stands(*at, *yaw)) {
        return Some((at, yaw));
    }
    let level = |p: Vec2| {
        let y = st.ground(p).y;
        let corners = [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y].map(|d| st.ground(p + d * 2.4).y);
        y > -0.6 && sea::still(p).is_none_or(|water| y > water + 0.2) && corners.iter().all(|c| (c - y).abs() < 0.4)
    };
    let road = outland::ROAD.windows(2).flat_map(|w| {
        let way = (w[1] - w[0]).normalize_or(Vec2::Y);
        (0..(w[0].distance(w[1]) / 10.0) as usize).map(move |n| (kerb(w[0] + way * (n as f32 * 10.0), way * 0.9), heading(way)))
    });
    let road = road.filter(|(p, _)| (20.0..200.0).contains(&hero.off(*p)));
    let round = [30.0, 45.0, 60.0].into_iter().flat_map(|off| {
        (0..12).map(move |n| {
            let way = Vec2::from_angle(n as f32 * std::f32::consts::TAU / 12.0);
            (hero.at() + way * off, heading(way))
        })
    });
    let round = round.filter(|(p, _)| st.leads(hero.at(), *p));
    let free = |list: Vec<(Vec2, f32)>| {
        let good = list.into_iter().filter(|(p, yaw)| level(*p) && stands(*p, *yaw));
        good.min_by(|a, b| hero.off(a.0).total_cmp(&hero.off(b.0)))
    };
    free(road.collect()).or_else(|| free(round.collect()))
}

/// Chosen on the phone.
pub fn call(desk: &mut Desk, st: &mut Stage, hero: &Hero, car: u32) {
    let own = st.own_cars.0.iter().find(|c| c.id == car && matches!(c.stands, Stands::At(_)));
    let Some(name) = own.map(|c| c.name.clone()).filter(|_| desk.valet.is_none()) else { return };
    let driven = meeting(&desk.map, st, hero, None).and_then(|goal| {
        let from = desk.map.comes_from(hero.at(), 70.0, 220.0, 130.0, |p| st.sees(p) || st.car_near(p, 7.0))?;
        desk.map.road(from, goal)?;
        Some((from.at, heading(from.way), Some(goal.at)))
    });
    let Some((at, yaw, goal)) = driven.or_else(|| hidden(&desk.map, st, hero).map(|(at, yaw)| (at, yaw, None))) else {
        st.answer(format!("{VALET}: no car gets to where you are."), false);
        return;
    };
    let at = st.ground(at);
    st.fetch.write(FetchCar { car, at, yaw, driven: goal.is_some() });
    if goal.is_some() {
        st.answer(format!("{VALET} is on the way with your {name}"), false);
    }
    desk.valet = Some(Valet { car, name, goal, step: Step::Asked(None), since: st.now(), looked: st.now() });
}

/// Once a frame.
pub fn think(desk: &mut Desk, st: &mut Stage, hero: &Hero) {
    let Some(mut valet) = desk.valet.take() else { return };
    let goes_on = if let Step::Asked(body) = valet.step { made(&mut valet, desk, st, body) } else { comes(&mut valet, desk, st, hero) };
    if goes_on {
        desk.valet = Some(valet);
    }
}

fn pay(st: &mut Stage) {
    st.give(-VALET_FEE, VALET);
}

/// The car is there and gets its driver. False when it is over.
fn made(valet: &mut Valet, desk: &mut Desk, st: &mut Stage, mut body: Option<Entity>) -> bool {
    let now = st.now();
    let answer = desk.heard.fetched.iter().find(|f| f.car == valet.car).map(|f| f.body);
    if let Some(car) = answer {
        if car.is_some() && valet.goal.is_none() {
            pay(st);
            st.tell(format!("{VALET} has left your {} near you. It is on your map.", valet.name), false);
            return false;
        }
        body = car;
        valet.step = Step::Asked(body);
    }
    if answer == Some(None) || now - valet.since > ANSWERS {
        st.tell(format!("{VALET} cannot get at your {} just now.", valet.name), false);
        st.release.write_batch(body.map(|entity| Release { entity, to: CORE }));
        return false;
    }
    let ours = |e: &Entity| st.bodies.get(*e).is_ok_and(|b| b.5.is_some_and(|o| o.0 == MISSIONS)) && st.shape(*e) > 0.0;
    let Some((car, pose)) = body.filter(ours).and_then(|car| Some((car, st.pose(car)?))) else { return true };
    desk.troupe.dismiss(Job::Valet, now);
    desk.troupe.adopt_car(Job::Valet, CAR, (car, CORE), pose.yaw, now);
    let seed = 6300 + valet.car % 7;
    let new = NewPerson { id: DRIVER, role: Role::Story, seed, at: pose.at, height: None, yaw: pose.yaw, weapon: None };
    desk.troupe.person(Job::Valet, new, st);
    desk.troupe.list.last_mut().expect("just made").seat = Some((car, 0));
    (valet.step, valet.since) = (Step::Driving, now);
    true
}

/// On the road and at the kerb. False when it is over.
fn comes(valet: &mut Valet, desk: &mut Desk, st: &mut Stage, hero: &Hero) -> bool {
    let now = st.now();
    let car = desk.troupe.get(Job::Valet, CAR).map(|e| e.entity);
    let driver = desk.troupe.get(Job::Valet, DRIVER).map(|e| e.entity);
    // Somebody else has it by now, or it was wrecked: the economy tells of that.
    let Some((car, at)) = car.and_then(|car| Some((car, st.at(car)?))).filter(|(car, _)| st.shape(*car) > 0.0) else {
        return over(desk, st);
    };
    if hero.car == Some(car) {
        // They met on the way.
        pay(st);
        return over(desk, st);
    }
    let Some(driver) = driver.filter(|d| !st.is_dead(*d)) else { return over(desk, st) };
    let Desk { map, troupe, .. } = &mut *desk;
    let (Some(e), Some(goal)) = (troupe.get_mut(Job::Valet, CAR), valet.goal) else { return over(desk, st) };
    st.blip("valet", at, BlipIcon::Car, true);

    match valet.step {
        Step::Parking { paid } => {
            e.brake(st);
            let sits = st.seat(driver).is_some();
            if sits && now - valet.since < 6.0 {
                if let Some(d) = troupe.get_mut(Job::Valet, DRIVER) {
                    d.seat = None;
                    d.climb_out(st);
                }
                return true;
            }
            let name = &valet.name;
            if paid {
                pay(st);
                st.tell(format!("{VALET} has parked your {name}, {:.0} m from you", hero.off(at)), false);
            } else {
                st.tell(format!("{VALET} has left your {name} in {}. It is on your map.", map.district(at)), false);
            }
            over(desk, st)
        }
        // Nobody drives up to somebody the police are after, or who lies in the street.
        _ if st.wanted.stars > 0 || hero.dead => {
            (valet.step, valet.since) = (Step::Parking { paid: false }, now);
            true
        }
        _ => {
            if hero.off(goal) > MOVED_ON && now - valet.looked > LOOKS {
                valet.looked = now;
                valet.goal = meeting(map, st, hero, Some(car)).map(|s| s.at).or(valet.goal);
            }
            let arrived = e.has_driver(st, driver) && e.drive(st, map, goal, 1.0, true);
            if arrived {
                st.play_at("horn", at);
                (valet.step, valet.since) = (Step::Parking { paid: true }, now);
            } else if now - valet.since > COMES {
                // The rest of the way nobody sees, or it stays where it is.
                let spot = map.nearest_lane(goal, None).map(|s| (kerb(s.at, s.way), heading(s.way)));
                let spot = spot.filter(|(p, _)| !st.sees(at) && !st.sees(*p) && !st.car_near(*p, 5.0));
                if let Some((p, yaw)) = spot {
                    let place = st.ground(p);
                    st.teleport.write(Teleport { who: car, at: place, yaw });
                }
                (valet.step, valet.since) = (Step::Parking { paid: spot.is_some() }, now);
            }
            true
        }
    }
}

/// The car is the player's again, and whoever drove it walks off.
fn over(desk: &mut Desk, st: &mut Stage) -> bool {
    desk.troupe.let_go(Job::Valet, CAR, st);
    desk.troupe.dismiss(Job::Valet, st.now());
    false
}
