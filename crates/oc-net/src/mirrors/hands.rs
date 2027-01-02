//! Changing hands: the keeper's entity becomes a puppet, the other's puppet becomes kept, and the [`NetId`] stays.

use super::{Going, Known, Mirrored, NET, Thing, flat, heir, steered};
use crate::{
    protocol::{Kept, NetId, SeenBy, ThingKind, Word},
    seam::{Friends, HeardWord, Leave, SendWord, Side},
};
use bevy::{ecs::message::MessageCursor, platform::collections::HashMap, prelude::*};
use oc_contract::{
    Act, Body, Cast, Crossing, Dead, GetIn, GetOut, Health, Keeper, Motion, Owner, Pedals, Person, Player, Release, Role, Seated, Spared,
    Stalled, Strays, TakeOver, Unstarted, Vehicle, View, Walk,
};
use serde_json::{Map, Value};

/// What a mirror does not say about a thing and must go along when it changes hands. `pack` reads it off the game entity, `None` when
/// there is nothing; `unpack` puts it on the new keeper's entity, and gets `None` to take off what the puppet should not have.
#[derive(Clone, Copy)]
struct Bag {
    key: &'static str,
    pack: fn(&World, Entity) -> Option<Value>,
    unpack: fn(&mut World, Entity, Option<&Value>),
}

/// The registry of [`Word::Yours`]`::more`. Whoever knows more about a car or a person (fuel, locks, damage) adds it here, on every
/// machine alike.
#[derive(Resource)]
pub struct Baggage(Vec<Bag>);
impl Baggage {
    /// A second entry with the same key takes the first one's place.
    pub fn add(&mut self, key: &'static str, pack: fn(&World, Entity) -> Option<Value>, unpack: fn(&mut World, Entity, Option<&Value>)) {
        self.0.retain(|b| b.key != key);
        self.0.push(Bag { key, pack, unpack });
    }
    fn pack(&self, world: &World, entity: Entity) -> Option<String> {
        let all: Map<String, Value> = self.0.iter().filter_map(|b| Some((b.key.to_string(), (b.pack)(world, entity)?))).collect();
        (!all.is_empty()).then(|| Value::Object(all).to_string())
    }
    fn unpack(&self, world: &mut World, entity: Entity, more: Option<&str>) {
        let all: Map<String, Value> = more.and_then(|m| serde_json::from_str(m).ok()).unwrap_or_default();
        for bag in &self.0 {
            (bag.unpack)(world, entity, all.get(bag.key));
        }
    }
}

/// A part that is there or not.
fn there<T: Component>(world: &World, entity: Entity) -> Option<Value> {
    world.get::<T>(entity).map(|_| Value::Bool(true))
}
fn put<T: Component + Default>(world: &mut World, entity: Entity, value: Option<&Value>) {
    let mut entity = world.entity_mut(entity);
    if value.is_some() {
        entity.insert(T::default());
    } else {
        entity.remove::<T>();
    }
}

fn hurt(world: &World, entity: Entity) -> Option<Value> {
    world.get::<Health>(entity).filter(|h| h.now < h.full).map(|h| h.now.into())
}
fn heal_to(world: &mut World, entity: Entity, value: Option<&Value>) {
    if let (Some(now), Some(mut health)) = (value.and_then(Value::as_f64), world.get_mut::<Health>(entity)) {
        health.now = (now as f32).min(health.full);
    }
}

fn moving(world: &World, entity: Entity) -> Option<Value> {
    let body = world.get::<Body>(entity).filter(|_| world.get::<Vehicle>(entity).is_some())?;
    (body.velocity != Vec3::ZERO).then(|| body.velocity.to_array().to_vec().into())
}
fn move_on(world: &mut World, entity: Entity, value: Option<&Value>) {
    let speed = value.and_then(|v| serde_json::from_value::<[f32; 3]>(v.clone()).ok());
    if let (Some(speed), Some(mut body)) = (speed, world.get_mut::<Body>(entity)) {
        body.velocity = crate::puppets::motion::possible(Vec3::from_array(speed));
    }
}

impl Default for Baggage {
    /// What `oc_contract` knows of a car.
    fn default() -> Baggage {
        let mut all = Baggage(Vec::new());
        all.add("stalled", there::<Stalled>, put::<Stalled>);
        all.add("unstarted", there::<Unstarted>, put::<Unstarted>);
        all.add("spared", there::<Spared>, put::<Spared>);
        // The hurt stay hurt: a puppet is made in full health.
        all.add("health", hurt, heal_to);
        // A car on the move drives on. Its puppet has stopped by the time the word is here, as nothing more is sent of it.
        all.add("speed", moving, move_on);
        all
    }
}

/// [`Word::Yours`] for a thing whose puppet is not there yet: id, what goes with it, and until when it is waited for.
#[derive(Resource, Default)]
pub(super) struct Coming(pub Vec<(NetId, Option<String>, f64)>);

/// On whoever is walking home to a car after a change of keeper. The [`Walk`] on them is the straight way; the game bends it round
/// what is in between, and `side` is its memory of which side they pass.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct Homing {
    pub car: Entity,
    pub side: f32,
}

/// Only whoever made a person or a car of the services knew what it was doing, so one that is handed over goes home in a way that
/// can be believed, and nobody is left standing: on foot to a car of their own service that came with them, and away in it; with
/// no such car, or no way to it, off down the street among the passers-by.
#[derive(Resource, Default)]
pub(super) struct Homeward {
    /// What has just become ours, looked at once its crew or its car is ours too.
    new: Vec<(Entity, f64)>,
    walkers: Vec<Walker>,
    /// Cars with somebody walking to them or just got in, to be driven off.
    cars: Vec<Entity>,
    /// Stretchers and hoses that have become ours.
    left: Vec<Left>,
}
/// A thing goes with whoever of its service was at it: into their car, or it stays until nobody looks.
struct Left {
    what: Entity,
    with: Option<Entity>,
    /// A stretcher is pushed along.
    pushed: bool,
}
/// So near its medic a stretcher is, and its firefighter a hose.
const AT_THE_BED: f32 = 3.5;
const AT_THE_HOSE: f32 = 30.0;
/// It rolls this far ahead of whoever pushes it, as in `oc_rescue::stretcher`.
const PUSHED: f32 = 1.45;
struct Walker {
    who: Entity,
    car: Entity,
    seat: u8,
    since: f64,
    /// The nearest to the car they have come, and when.
    best: (f32, f64),
    asked: f64,
}
const SETTLE: f64 = 0.5;
const LIES: f64 = 6.0;
/// So near their car they get in, and so far off they do not look for it.
const AT_DOOR: f32 = 2.2;
const LOOKS: f32 = 60.0;
/// So long without getting nearer, or altogether, before they give the car up.
const STUCK: f64 = 5.0;
const GIVE_UP: f64 = 40.0;
const PACE: f32 = 1.6;

/// Whether this car is the one a person of `role` came in.
fn theirs(vehicle: &Vehicle, role: Role) -> bool {
    match role {
        Role::Officer => vehicle.keeper == Keeper::Police,
        Role::Medic => vehicle.model == "ambulance_van",
        Role::Firefighter => vehicle.model == "fire_engine",
        _ => false,
    }
}

fn serves(world: &World, entity: Entity) -> Option<Role> {
    let role = world.get::<Person>(entity)?.role;
    matches!(role, Role::Officer | Role::Medic | Role::Firefighter).then_some(role)
}

fn dead(world: &World, entity: Entity) -> bool {
    world.get::<Dead>(entity).is_some()
}

/// Gives a person or a car to whoever of the game looks after it from here on.
fn pass(world: &mut World, entity: Entity, to: &'static str) {
    let mut given = world.entity_mut(entity);
    given.insert(Owner(to));
    if to == "people" {
        given.insert(Strays);
    }
    world.write_message(Release { entity, to });
}

/// A thing of ours from now on. The water stops, and the nozzle goes with it; the rest needs somebody to take it along.
fn leave_behind(world: &mut World, what: Entity) {
    let Some(thing) = world.get::<Thing>(what) else { return };
    let (role, reach, pushed) = match thing.kind {
        ThingKind::Nozzle { .. } | ThingKind::Bar { of: 1, .. } => {
            world.despawn(what);
            return;
        }
        ThingKind::Stretcher { .. } => (Role::Medic, AT_THE_BED, true),
        ThingKind::Bar { .. } => (Role::Firefighter, AT_THE_HOSE, false),
        // It lies where it lies; whoever has it now can walk over it.
        ThingKind::Loose(_) => return,
    };
    let at = thing.at;
    let mut people = world.query_filtered::<(Entity, &Person, &Body, Option<&Owner>), Without<Dead>>();
    let with = people
        .iter(world)
        .filter(|(_, p, b, o)| p.role == role && !o.is_some_and(|o| o.0 == NET) && flat(b.at, at) < reach)
        .min_by(|a, b| flat(a.2.at, at).total_cmp(&flat(b.2.at, at)))
        .map(|p| p.0);
    let mut home = world.resource_mut::<Homeward>();
    home.left.retain(|l| l.what != what);
    home.left.push(Left { what, with, pushed });
}

/// Nothing is left standing in the street: it goes into the car with whoever has it, or goes when nobody looks.
fn take_along(world: &mut World, home: &mut Homeward) {
    let view = world.get_resource::<View>().copied();
    let walkers = &home.walkers;
    home.left.retain_mut(|l| {
        if world.get_entity(l.what).is_err() || net(world, l.what) {
            return false;
        }
        if let Some(with) = l.with {
            if world.get_entity(with).is_err() || world.get::<Seated>(with).is_some() {
                world.despawn(l.what);
                return false;
            }
            // One who has no car to go to walks off among the passers-by without it.
            if net(world, with) || dead(world, with) || !walkers.iter().any(|w| w.who == with) {
                l.with = None;
            } else if let Some(by) = world.get::<Body>(with).copied().filter(|_| l.pushed)
                && let Some(mut body) = world.get_mut::<Body>(l.what)
            {
                body.at = by.at + Vec3::new(by.yaw.sin(), 0.0, by.yaw.cos()) * PUSHED;
                body.yaw = by.yaw;
            }
        }
        let at = world.get::<Body>(l.what).map(|b| b.at);
        if l.with.is_none() && at.is_some_and(|at| crate::puppets::unseen(at, view.as_ref())) {
            world.despawn(l.what);
            return false;
        }
        true
    });
}

fn go_home(world: &mut World, now: f64) {
    let mut home = std::mem::take(&mut *world.resource_mut::<Homeward>());
    let (due, later): (Vec<_>, Vec<_>) = std::mem::take(&mut home.new).into_iter().partition(|o| now >= o.1);
    home.new = later;
    // The people first: what is left behind goes with one of them.
    let mut things = Vec::new();
    for &(entity, _) in &due {
        if world.get::<Thing>(entity).is_some() {
            things.push(entity);
            continue;
        }
        if world.get_entity(entity).is_err() || net(world, entity) || dead(world, entity) {
            continue;
        }
        if world.get::<Vehicle>(entity).is_some() {
            home.cars.push(entity);
            continue;
        }
        // One who was lying gets up: what would have picked them up stayed with the one who left.
        if world.get::<Act>(entity) == Some(&Act::Limp)
            && let Some(mut act) = world.get_mut::<Act>(entity)
        {
            *act = Act::Move;
        }
        let Some(role) = serves(world, entity) else { continue };
        if let Some(seated) = world.get::<Seated>(entity) {
            home.cars.push(seated.car);
            continue;
        }
        let at = world.get::<Body>(entity).map_or(Vec3::ZERO, |b| b.at);
        let taken: Vec<(Entity, u8)> = home.walkers.iter().map(|w| (w.car, w.seat)).collect();
        let mut cars = world.query::<(Entity, &Vehicle, &Body, Option<&Owner>)>();
        let found = cars
            .iter(world)
            .filter(|(_, v, b, o)| {
                theirs(v, role) && v.shape > 0.05 && !v.on_fire && !o.is_some_and(|o| o.0 == NET) && flat(b.at, at) < LOOKS
            })
            .filter_map(|(car, v, b, _)| {
                let seat = (0..v.seats.len() as u8).find(|&s| v.seats[s as usize].is_none() && !taken.contains(&(car, s)))?;
                Some((car, seat, flat(b.at, at)))
            })
            .min_by(|a, b| a.2.total_cmp(&b.2));
        match found {
            Some((car, seat, far)) => {
                home.walkers.push(Walker { who: entity, car, seat, since: now, best: (far, now), asked: 0.0 });
                home.cars.push(car);
            }
            None => pass(world, entity, "people"),
        }
    }

    home.walkers.retain_mut(|w| {
        if world.get_entity(w.who).is_err() || net(world, w.who) || dead(world, w.who) || world.get::<Seated>(w.who).is_some() {
            if let Ok(mut who) = world.get_entity_mut(w.who) {
                who.remove::<Homing>();
            }
            return false;
        }
        let (Some(at), car) = (world.get::<Body>(w.who).map(|b| b.at), world.get::<Body>(w.car).map(|b| b.at)) else { return false };
        let way = car.filter(|_| !net(world, w.car)).map(|c| (c - at).xz());
        let far = way.map_or(f32::INFINITY, Vec2::length);
        if far < w.best.0 - 0.5 {
            w.best = (far, now);
        }
        let near = far < AT_DOOR;
        if way.is_none() || now - w.since > GIVE_UP || !near && now - w.best.1 > STUCK {
            world.entity_mut(w.who).insert(Walk::default()).remove::<Homing>();
            pass(world, w.who, "people");
            return false;
        }
        let way = way.unwrap_or_default().normalize_or_zero();
        let mut who = world.entity_mut(w.who);
        who.insert(Walk { way: if near { Vec2::ZERO } else { way }, speed: PACE, ..Walk::default() });
        who.insert_if_new(Homing { car: w.car, side: 0.0 });
        if near && now - w.asked > 1.0 {
            w.asked = now;
            world.write_message(GetIn { who: w.who, car: w.car, seat: w.seat, force: false });
        }
        true
    });

    if !things.is_empty() {
        *world.resource_mut::<Homeward>() = std::mem::take(&mut home);
        for what in things {
            leave_behind(world, what);
        }
        home = std::mem::take(&mut *world.resource_mut::<Homeward>());
    }
    take_along(world, &mut home);

    let mut cars = std::mem::take(&mut home.cars);
    cars.sort();
    cars.dedup();
    for car in cars {
        if home.walkers.iter().any(|w| w.car == car) {
            home.cars.push(car);
            continue;
        }
        if world.get_entity(car).is_err() || net(world, car) {
            continue;
        }
        let Some(vehicle) = world.get::<Vehicle>(car) else { continue };
        let police = vehicle.keeper == Keeper::Police;
        let seats: Vec<Option<Entity>> = vehicle.seats.to_vec();
        let crew: Vec<Entity> = seats.iter().flatten().copied().filter(|&w| !net(world, w) && serves(world, w).is_some()).collect();
        if crew.is_empty() {
            continue;
        }
        if police {
            world.write_message(TakeOver { car, crew });
        } else if seats[0].is_some_and(|d| crew.contains(&d) && !dead(world, d)) {
            pass(world, car, "traffic");
            for who in crew {
                pass(world, who, "traffic");
            }
        } else {
            for who in crew {
                world.write_message(GetOut { who, dive: false });
                pass(world, who, "people");
            }
        }
    }
    *world.resource_mut::<Homeward>() = home;
}

/// The seconds a puppet may take to appear.
const WAIT: f64 = 5.0;

fn net(world: &World, entity: Entity) -> bool {
    world.get::<Owner>(entity).is_some_and(|o| o.0 == NET)
}

/// Why `from` may not have the car, if so.
fn refusal(world: &mut World, car: Option<Entity>, from: u8) -> Option<&'static str> {
    let Some(car) = car.filter(|&c| !net(world, c)) else { return Some("It is not here to be had.") };
    // What lies about is whoever's comes first, unless it belongs to an errand.
    if world.get::<Thing>(car).is_some_and(|t| matches!(t.kind, ThingKind::Loose(_))) && world.get::<Cast>(car).is_none() {
        return None;
    }
    let Some(vehicle) = world.get::<Vehicle>(car) else { return Some("That cannot change hands.") };
    if world.get::<Cast>(car).is_some() {
        return Some("That cannot change hands.");
    }
    // Nobody alive there: it may be had.
    let driver = vehicle.seats[0].filter(|&d| world.get::<Dead>(d).is_none())?;
    // Only the asker's own people may be at the wheel; whom they pull out has left it by then.
    let id = world.resource::<Known>().id(driver);
    let theirs = net(world, driver)
        && id.is_some_and(|id| {
            let mut copies = world.query_filtered::<(&NetId, &Kept), Without<SeenBy>>();
            copies.iter(world).find(|c| *c.0 == id).map_or(id.maker, |c| c.1.0) == from
        });
    (!theirs).then_some("Somebody else is at the wheel.")
}

/// Turns our entity into a puppet and drops its mirror.
fn let_go(world: &mut World, entity: Entity) {
    if let Some(mine) = world.resource_mut::<Mirrored>().all.remove(&entity) {
        world.despawn(mine.mirror);
    }
    let thing = world.get::<Thing>(entity).is_some();
    let mut e = world.entity_mut(entity);
    e.insert(Owner(NET));
    // A thing has none: see `puppets`.
    if !thing {
        e.insert(Motion::Guided);
    }
    if let Some(mut pedals) = e.get_mut::<Pedals>() {
        *pedals = Pedals::default();
    }
    // Who made it forgets it.
    world.write_message(Release { entity, to: NET });
}

/// So long somebody who asks for a car that has just been given to them is not told that it is not to be had.
const ON_ITS_WAY: f64 = 3.0;

/// What was given away lately: the thing, to whom, and until when that is remembered.
pub(super) type Given = Vec<(NetId, u8, f64)>;

/// Gives a vehicle of ours to `to`, and with it the city's people who sit in it.
fn give(world: &mut World, car: Entity, to: u8) {
    let riders: Vec<Entity> = world.get::<Vehicle>(car).map_or_else(Vec::new, |v| v.seats.iter().flatten().copied().collect());
    let riders = riders
        .into_iter()
        .filter(|&r| !net(world, r) && world.get::<Player>(r).is_none() && world.resource::<Mirrored>().all.contains_key(&r));
    let all: Vec<Entity> = std::iter::once(car).chain(riders).collect();
    for entity in all {
        let Some(what) = world.resource::<Known>().id(entity) else { continue };
        let more = world.resource::<Baggage>().pack(world, entity);
        let_go(world, entity);
        world.write_message(SendWord { to: Some(to), what: Word::Yours { what, more } });
    }
}

/// So far in one frame nobody drives or runs: the player has been moved, as to a hospital or by a taxi.
const JUMPED: f32 = 80.0;

/// Our puppet becomes ours to move. `false` when it is not there yet.
fn take(world: &mut World, what: NetId, more: Option<&str>) -> bool {
    let Some(entity) = world.resource::<Known>().entity(what).filter(|&e| world.get::<Body>(e).is_some()) else {
        return false;
    };
    if net(world, entity) && world.get::<Thing>(entity).is_some() {
        // Nobody walks or drives it: no one is to be told.
        let mut taken = world.entity_mut(entity);
        taken.insert(Owner("core"));
        crate::puppets::let_be(&mut taken);
        world.resource_scope(|world, baggage: Mut<Baggage>| baggage.unpack(world, entity, more));
        let due = world.resource::<Time<Real>>().elapsed_secs_f64() + SETTLE;
        world.resource_mut::<Homeward>().new.push((entity, due));
    } else if net(world, entity) {
        let to = heir_of(world, entity);
        let mut taken = world.entity_mut(entity);
        taken.insert((Owner("core"), Motion::Free));
        crate::puppets::let_be(&mut taken);
        let was = world.get::<Body>(entity).map(|b| b.velocity);
        world.resource_scope(|world, baggage: Mut<Baggage>| baggage.unpack(world, entity, more));
        let at_wheel = world.get::<Vehicle>(entity).map(|v| v.seats[0].is_some_and(|d| world.get::<Player>(d).is_some()));
        if let (Some(at_wheel), Some(was)) = (at_wheel, was)
            && !steered(to, at_wheel)
            && let Some(mut body) = world.get_mut::<Body>(entity)
        {
            body.velocity = was;
        }
        // One knocked down lies a while longer.
        let wait = if world.get::<Act>(entity) == Some(&Act::Limp) { LIES } else { SETTLE };
        let due = world.resource::<Time<Real>>().elapsed_secs_f64() + wait;
        world.resource_mut::<Homeward>().new.push((entity, due));
        // Who is to look after it hears of it, and drives it or walks it on.
        world.write_message(Release { entity, to });
    }
    true
}

fn heir_of(world: &World, entity: Entity) -> &'static str {
    let seated = world.get::<Seated>(entity);
    let car = world.get::<Vehicle>(seated.map_or(entity, |s| s.car));
    let driven = car.and_then(|v| v.seats[0].filter(|&d| world.get::<Player>(d).is_none()).map(|_| v.keeper));
    heir(world.get::<Person>(entity).map(|p| p.role), seated.map(|s| s.seat), driven)
}

/// A passer-by or a car in the traffic farther than this from its keeper, and [`NEARER`] to a player who sees it, becomes that
/// player's: the crowd and the traffic take away what is far from their own player, and must not do it in front of another. Both
/// are inside the distances at which they do (215 m and 280 m).
const WALKER_DRIFTS: f32 = 180.0;
const CAR_DRIFTS: f32 = 250.0;
const NEARER: f32 = 30.0;

/// So many a frame a follower gives to its master, so that a whole street does not change hands at once.
const AT_ONCE: usize = 2;

/// Hands on what is drifting out of its keeper's care towards somebody else, as when players walk or drive apart. And players who are
/// together have one master: a follower gives it the traffic and passers-by that it still has, however near they are.
fn drift(world: &mut World, me: Vec3) {
    let number = match *world.resource::<Side>() {
        Side::Guest(n) => n,
        _ => 0,
    };
    let friends = &world.resource::<Friends>().0;
    let mine_group = friends.iter().find(|f| f.number == number).map_or(number, |f| f.group);
    let master = (mine_group != number).then_some(mine_group);
    // Whoever is in one group with us is not drifted to: the master's street would go to a follower and come straight back.
    let others: Vec<(u8, Vec3)> =
        friends.iter().filter(|f| f.number != number && f.group != mine_group).map(|f| (f.number, f.at)).collect();
    let mine: Vec<(Entity, u8)> = world.resource::<Mirrored>().all.iter().map(|(&e, m)| (e, m.seen)).collect();
    let mut gifts = Vec::new();
    let mut follows = Vec::new();
    for (entity, seen) in mine {
        let Some(owner) = world.get::<Owner>(entity).map(|o| o.0) else { continue };
        let limit = if let Some(vehicle) = world.get::<Vehicle>(entity) {
            let driven = vehicle.seats[0].is_some();
            let ours = vehicle.seats.iter().flatten().any(|&s| world.get::<Player>(s).is_some());
            // One in a junction is handed on when it is through: another street could not know its way.
            if owner != "traffic" || !driven || ours || vehicle.keeper != Keeper::Civilian || world.get::<Crossing>(entity).is_some() {
                continue;
            }
            CAR_DRIFTS
        } else {
            let walker = world.get::<Person>(entity).is_some_and(|p| p.role == Role::Civilian);
            if owner != "people" || !walker || world.get::<Seated>(entity).is_some() {
                continue;
            }
            WALKER_DRIFTS
        };
        if world.get::<Cast>(entity).is_some() {
            continue;
        }
        let Some(at) = world.get::<Body>(entity).map(|b| b.at) else { continue };
        if let Some(master) = master {
            if seen & (1 << master) != 0 {
                follows.push((entity, master));
            }
            continue;
        }
        let far = flat(me, at);
        let sees = others.iter().filter(|o| seen & (1 << o.0) != 0);
        if let Some(&(to, _)) =
            sees.min_by(|a, b| flat(a.1, at).total_cmp(&flat(b.1, at))).filter(|o| far > limit && flat(o.1, at) + NEARER < far)
        {
            gifts.push((entity, to));
        }
    }
    follows.sort();
    gifts.extend(follows.into_iter().take(AT_ONCE));
    gifts.sort();
    for (entity, to) in gifts {
        give(world, entity, to);
    }
}

/// Answers [`Word::Want`] and [`Word::Yours`], gives away what was left behind, and on [`Leave`] all that others still see.
pub(super) fn change(
    world: &mut World,
    mut heard: Local<MessageCursor<HeardWord>>,
    mut leaving: Local<MessageCursor<Leave>>,
    mut given: Local<Given>,
    mut stood: Local<Option<Vec3>>,
) {
    let now = world.resource::<Time<Real>>().elapsed_secs_f64();
    let words: Vec<(u8, Word)> = heard
        .read(world.resource::<Messages<HeardWord>>())
        .filter(|h| matches!(h.what, Word::Want { .. } | Word::Yours { .. }))
        .map(|h| (h.from, h.what.clone()))
        .collect();
    // What has been handed to us comes first: somebody may ask for it back in the same frame.
    for (_, word) in &words {
        if let Word::Yours { what, more } = word {
            given.retain(|g| g.0 != *what);
            world.resource_mut::<Coming>().0.push((*what, more.clone(), now + WAIT));
        }
    }
    let coming = std::mem::take(&mut world.resource_mut::<Coming>().0);
    let still: Vec<_> = coming.into_iter().filter(|(what, more, until)| !take(world, *what, more.as_deref()) && now < *until).collect();
    world.resource_mut::<Coming>().0 = still;
    go_home(world, now);

    given.retain(|g| now < g.2);
    for (from, word) in words {
        match word {
            // The answer is under way: a no on top of it would be wrong. Only while the car is really gone from here.
            Word::Want { what }
                if given.iter().any(|g| g.0 == what && g.1 == from)
                    && world.resource::<Known>().entity(what).is_some_and(|e| net(world, e)) => {}
            Word::Want { what } => {
                let car = world.resource::<Known>().entity(what);
                match (refusal(world, car, from), car) {
                    (None, Some(car)) => {
                        give(world, car, from);
                        given.push((what, from, now + ON_ITS_WAY));
                    }
                    (why, _) => {
                        let why = why.unwrap_or_default().to_string();
                        world.write_message(SendWord { to: Some(from), what: Word::Refused { what, why } });
                    }
                }
            }
            _ => {}
        }
    }

    for (car, to) in std::mem::take(&mut world.resource_mut::<Going>().0) {
        // Somebody may have got in since last frame.
        if world.get::<Vehicle>(car).is_some_and(|v| v.seats.iter().all(Option::is_none)) && !net(world, car) {
            let what = world.resource::<Known>().id(car);
            give(world, car, to);
            given.extend(what.map(|what| (what, to, now + ON_ITS_WAY)));
        }
    }
    // A player who has been moved far at once leaves a street behind that this machine can no longer look after; a player who
    // leaves, too. Whoever still sees it takes it over, before the game here clears it away.
    let at = {
        let mut own = world.query_filtered::<(&Body, Option<&Owner>), With<Player>>();
        own.iter(world).find(|p| p.1.is_none_or(|o| o.0 != NET)).map(|p| p.0.at)
    };
    let jumped = stood.zip(at).is_some_and(|(was, is)| flat(was, is) > JUMPED);
    *stood = at;
    let left = leaving.read(world.resource::<Messages<Leave>>()).count() > 0;
    if jumped || left {
        hand_over(world);
    } else if let Some(at) = at
        && *world.resource::<Side>() != Side::Alone
    {
        drift(world, at);
    }
}

/// Everything that another player sees goes to the nearest of those: the people on foot, and the cars with whoever sits in them.
/// A player's own figure, the cast of a mission and a car the own player sits in stay.
fn hand_over(world: &mut World) {
    if *world.resource::<Side>() == Side::Alone {
        return;
    }
    let others: HashMap<u8, Vec3> = world.resource::<Friends>().0.iter().map(|f| (f.number, f.at)).collect();
    let mine: Vec<(Entity, u8)> = world.resource::<Mirrored>().all.iter().map(|(&e, m)| (e, m.seen)).collect();
    let mut gifts = Vec::new();
    for (entity, seen) in mine {
        let vehicle = world.get::<Vehicle>(entity);
        let kept = match (vehicle, world.get::<Person>(entity)) {
            (None, None) => world.get::<Thing>(entity).is_none(),
            (Some(v), _) => {
                v.keeper == Keeper::Story || v.seats.iter().flatten().any(|&s| !net(world, s) && world.get::<Player>(s).is_some())
            }
            // Who sits in a car goes with it.
            (None, Some(p)) => matches!(p.role, Role::Player | Role::Story) || world.get::<Seated>(entity).is_some(),
        };
        if kept || world.get::<Cast>(entity).is_some() || world.get::<Player>(entity).is_some() {
            continue;
        }
        let Some(at) = world.get::<Thing>(entity).map(|t| t.at).or_else(|| world.get::<Body>(entity).map(|b| b.at)) else { continue };
        let nearest = (others.iter()).filter(|(n, _)| seen & (1 << **n) != 0).min_by(|a, b| flat(*a.1, at).total_cmp(&flat(*b.1, at)));
        if let Some((&to, _)) = nearest {
            gifts.push((entity, to));
        }
    }
    gifts.sort();
    for (entity, to) in gifts {
        give(world, entity, to);
    }
}
