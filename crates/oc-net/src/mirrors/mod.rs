//! A mirror for everything this machine keeps and some other player is near enough to need, and the change of hands. See
//! `docs/COOP.md`. With `Side::Alone` nothing runs.
//!
//! A mirror made here has [`SeenBy`]; the copies the wire brings have none. Everybody who reads mirrors goes by that.

mod hands;
#[cfg(test)]
mod tests;
mod things;

pub use hands::{Baggage, Homing};
pub use things::{Thing, Tie};

use crate::{
    protocol::{Kept, Marks, NetId, Place, SeenBy, ShownPerson, ShownThing, ShownVehicle},
    seam::{self, Friends, Numbered, Side},
};
use bevy::{ecs::entity::EntityHashMap, platform::collections::HashMap, prelude::*};
use oc_contract::{
    Act, Body, Cast, Dead, Fixture, Held, Keeper, Motion, OffRoad, OnLead, Owner, Pastime, Person, Phase, Player, Release, Role, Seated,
    Spared, Vehicle,
};
use oc_figures::{looks::Diver, wants::Wears};

/// The [`Owner`] of a puppet.
pub const NET: &str = "net";

/// Metres from a player within which a person or a vehicle gets a mirror, and how much farther it stays, so that nothing flickers.
const PEOPLE: f32 = 230.0;
const VEHICLES: f32 = 350.0;
const PEOPLE_STAY: f32 = 250.0;
const VEHICLES_STAY: f32 = 375.0;
/// An empty car goes to another player when its keeper is farther than this from it, and that player nearer than [`TAKES`]. Both are
/// under the distance at which the game clears away what nobody sees.
const LEFT: f32 = 150.0;
const TAKES: f32 = 130.0;

/// Who of the game looks after a person or a car that has just become this machine's: the crowd takes the passers-by on foot,
/// traffic a car of the city's and whoever is at its wheel, and core the rest. `seat` is the one a person sits in, and `driven`
/// the keeper of the car with somebody at the wheel: this one, or the one they sit in. The driver has to be traffic's too: it
/// lets go of a car whose driver is given to somebody else, with the throttle still down.
pub(crate) fn heir(person: Option<Role>, seat: Option<u8>, driven: Option<Keeper>) -> &'static str {
    let citys = matches!(driven, Some(Keeper::Nobody | Keeper::Civilian));
    match (person, seat) {
        (Some(Role::Civilian | Role::Criminal), None) => "people",
        (Some(Role::Civilian | Role::Criminal), Some(0)) if citys => "traffic",
        (None, _) if citys => "traffic",
        _ => "core",
    }
}

/// Whether a car taken over keeps the speed it had: only when somebody steers it from then on, which is the traffic or the
/// player of this machine at its wheel. A car that rolls with nobody steering is worse than one that stands still. Every way of
/// taking a car over asks here.
pub(crate) fn steered(heir: &str, own_at_wheel: bool) -> bool {
    own_at_wheel || heir == "traffic"
}

/// Which game entity stands for which [`NetId`] on this machine, for what it keeps and for puppets alike.
#[derive(Resource, Default)]
pub struct Known {
    entities: HashMap<NetId, Entity>,
    ids: EntityHashMap<NetId>,
}
impl Known {
    /// The puppets part enters each puppet it makes. An older pair with either of the two is forgotten.
    pub fn enter(&mut self, id: NetId, entity: Entity) {
        if let Some(old) = self.entities.insert(id, entity) {
            self.ids.remove(&old);
        }
        if let Some(old) = self.ids.insert(entity, id)
            && old != id
        {
            self.entities.remove(&old);
        }
    }
    pub fn forget(&mut self, entity: Entity) {
        if let Some(id) = self.ids.remove(&entity) {
            self.entities.remove(&id);
        }
    }
    pub fn entity(&self, id: NetId) -> Option<Entity> {
        self.entities.get(&id).copied()
    }
    pub fn id(&self, entity: Entity) -> Option<NetId> {
        self.ids.get(&entity).copied()
    }
    pub fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }
    fn clear(&mut self) {
        self.entities.clear();
        self.ids.clear();
    }
}

/// The weapon id in a person's hand, for [`ShownPerson::holds`]. Written on the game's people by who knows the weapons (this crate
/// does not); without it the own player's is read from [`Held`] and everybody else has bare hands.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Holds(pub &'static str);

/// What can be seen of a car's damage and doors, for [`ShownVehicle::marks`]. Written on the game's own cars by who knows them
/// (this crate does not), and on a puppet as its keeper says.
#[derive(Component, Clone, Debug, Default, PartialEq)]
pub struct Marked(pub Marks);

/// The mirror of one game entity.
struct Mine {
    mirror: Entity,
    seen: u8,
    /// Real time at which a new [`Place`] may be written.
    due: f64,
    /// The last frame in which it was needed.
    frame: u32,
}

#[derive(Resource, Default)]
struct Mirrored {
    all: EntityHashMap<Mine>,
    /// The last [`NetId::count`] given out.
    count: u32,
    frame: u32,
}

/// Empty cars to be given away, with the player who gets each.
#[derive(Resource, Default)]
struct Going(Vec<(Entity, u8)>);

/// Everything of this part, after the game has had its frame and before the wire sends.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct MirrorsSystems;

pub struct MirrorsPlugin;
impl Plugin for MirrorsPlugin {
    fn build(&self, app: &mut App) {
        seam::add(app);
        app.init_resource::<Known>()
            .init_resource::<Baggage>()
            .init_resource::<Mirrored>()
            .init_resource::<Going>()
            .init_resource::<hands::Coming>()
            .init_resource::<hands::Homeward>()
            .add_message::<oc_contract::TakeOver>()
            .add_message::<oc_contract::GetIn>()
            .add_message::<oc_contract::GetOut>()
            .add_message::<Release>()
            .configure_sets(Update, MirrorsSystems.after(Phase::Show))
            .add_systems(Update, (hands::change, mirror).chain().run_if(not(seam::alone)).in_set(MirrorsSystems))
            .add_systems(Update, sweep.run_if(left_over).in_set(MirrorsSystems));
    }
}

fn left_over(side: Option<Res<Side>>, known: Res<Known>, mirrored: Res<Mirrored>) -> bool {
    seam::alone(side) && !(known.is_empty() && mirrored.all.is_empty())
}

/// The game with friends is over: no mirror stays.
fn sweep(
    mut commands: Commands,
    mut known: ResMut<Known>,
    mut mirrored: ResMut<Mirrored>,
    mut going: ResMut<Going>,
    mut coming: ResMut<hands::Coming>,
    numbered: Query<Entity, With<Numbered>>,
) {
    for entity in &numbered {
        commands.entity(entity).try_remove::<Numbered>();
    }
    for (_, mine) in mirrored.all.drain() {
        commands.entity(mine.mirror).try_despawn();
    }
    known.clear();
    going.0.clear();
    coming.0.clear();
}

fn flat(a: Vec3, b: Vec3) -> f32 {
    Vec2::new(a.x - b.x, a.z - b.z).length()
}

/// The other players, by number, with where they are.
type Others = [(u8, Vec3)];

/// Who needs a thing at `at`, one bit each, given who had it before.
fn reach(others: &Others, at: Vec3, had: u8, radius: f32, stay: f32) -> u8 {
    others.iter().fold(0, |bits, &(n, p)| {
        let near = flat(p, at) <= if had & (1 << n) != 0 { stay } else { radius };
        bits | (u8::from(near) << n)
    })
}

/// Seconds between two places, by the distance of the nearest who sees it. `player` is a player's own figure or the car they
/// are in, which the others watch closely. None may be as long as 0.4 s: a puppet takes such a gap for standing still.
fn interval(others: &Others, at: Vec3, seen: u8, player: bool) -> f64 {
    let near = others.iter().filter(|o| seen & (1 << o.0) != 0).map(|o| flat(o.1, at)).fold(f32::MAX, f32::min);
    match near {
        d if d <= 30.0 || player && d <= 60.0 => 0.05,
        d if d <= 60.0 || player && d <= 150.0 => 0.1,
        d if d <= 100.0 => 0.15,
        d if d <= 150.0 => 0.2,
        _ => 0.3,
    }
}

/// Has it moved enough since `was` to be worth sending?
fn moved(was: &Place, body: &Body) -> bool {
    let turn = (body.yaw - was.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    was.at.distance_squared(body.at) > 0.01 * 0.01
        || turn.abs() > 0.5_f32.to_radians()
        || was.velocity.distance_squared(body.velocity) > 0.02 * 0.02
        || (body.velocity == Vec3::ZERO && was.velocity != Vec3::ZERO)
}

fn acts_differ(a: Act, b: Act) -> bool {
    match (a, b) {
        (Act::Aim(x), Act::Aim(y)) | (Act::Fire(x), Act::Fire(y)) => (x - y).abs() > 0.03,
        _ => a != b,
    }
}

fn place(body: &Body, when: f64) -> Place {
    Place { at: body.at, yaw: body.yaw, velocity: body.velocity, when }
}

/// A change of speed or heading too great to wait for the next turn: braking hard, a sharp corner, a hit.
const SUDDEN: f32 = 1.5;

pub(crate) fn sudden(told: Vec3, now: Vec3) -> bool {
    told.distance_squared(now) > SUDDEN * SUDDEN
}

/// A new place, when one is due and the thing has moved. Something else about it changing (`urgent`), or a sudden change of
/// speed, does not wait for its turn.
fn write_place(mine: &mut Mine, was: &mut Mut<Place>, body: &Body, now: f64, every: f64, urgent: bool) {
    // Never oftener than the nearest are told.
    let urgent = (urgent || sudden(was.velocity, body.velocity)) && now + 0.001 >= was.when + 0.05;
    if !urgent && now + 0.001 < mine.due || !moved(was, body) {
        return;
    }
    // Keeps the beat when the frames do not divide it, and does not make up for a long rest.
    mine.due = if !urgent && now - mine.due < every { mine.due + every } else { now + every };
    **was = place(body, now);
}

type Cars<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static Vehicle,
        &'static Body,
        Option<&'static Owner>,
        Option<&'static OffRoad>,
        Option<&'static Motion>,
        Has<Spared>,
        Option<&'static Marked>,
    ),
    Without<Cast>,
>;
type People<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static Person,
        &'static Body,
        Option<&'static Owner>,
        Option<&'static Act>,
        Option<&'static Pastime>,
        Option<&'static Seated>,
        Option<&'static Holds>,
        Has<Dead>,
        Has<Player>,
        Option<&'static Wears>,
        Option<&'static Diver>,
        Option<&'static OnLead>,
    ),
    (Without<Cast>, Without<Vehicle>, Without<Fixture>),
>;
type Mirrors<'w, 's> = Query<
    'w,
    's,
    (
        &'static mut Place,
        Option<&'static mut ShownPerson>,
        Option<&'static mut ShownVehicle>,
        Option<&'static mut ShownThing>,
        &'static mut SeenBy,
    ),
>;
type Things<'w, 's> = Query<'w, 's, (Entity, &'static Thing, Option<&'static Owner>)>;

fn net(owner: Option<&Owner>) -> bool {
    owner.is_some_and(|o| o.0 == NET)
}

fn mirror(
    mut commands: Commands,
    (side, friends, time, held): (Res<Side>, Res<Friends>, Res<Time<Real>>, Option<Res<Held>>),
    (mut known, mut mirrored, mut going): (ResMut<Known>, ResMut<Mirrored>, ResMut<Going>),
    cars: Cars,
    people: People,
    mut mirrors: Mirrors,
    mut gone: RemovedComponents<Body>,
    (things, mut unmade): (Things, RemovedComponents<Thing>),
) {
    let me = match *side {
        Side::Alone => return,
        Side::Host => 0,
        Side::Guest(n) => n,
    };
    for entity in gone.read() {
        if cars.get(entity).is_err() && people.get(entity).is_err() && things.get(entity).is_err() {
            known.forget(entity);
        }
    }
    for entity in unmade.read() {
        if cars.get(entity).is_err() && people.get(entity).is_err() && things.get(entity).is_err() {
            known.forget(entity);
        }
    }
    let now = time.elapsed_secs_f64();
    let mut others = [(0, Vec3::ZERO); 8];
    let mut count = 0;
    for f in friends.0.iter().filter(|f| f.number != me && f.number < 8).take(8) {
        others[count] = (f.number, f.at);
        count += 1;
    }
    let others = &others[..count];
    let mirrored = &mut *mirrored;
    mirrored.frame = mirrored.frame.wrapping_add(1);
    let frame = mirrored.frame;
    let own_at = people.iter().find(|p| p.9 && !net(p.3)).map(|p| p.2.at);
    going.0.clear();

    // Vehicles first: the people in them go by what is decided here.
    for (entity, v, body, owner, off_road, motion, spared, marked) in &cars {
        if net(owner) {
            continue;
        }
        let had = mirrored.all.get(&entity).map_or(0, |m| m.seen);
        let seen = reach(others, body.at, had, VEHICLES, VEHICLES_STAY);
        if seen == 0 {
            continue;
        }
        // Parked, or left standing: nobody moves it, and this machine would clear it away while another looks at it.
        if !spared
            && !matches!(v.keeper, Keeper::Story | Keeper::Player)
            && motion != Some(&Motion::Guided)
            && v.seats.iter().all(Option::is_none)
            && body.velocity.length_squared() < 0.25
            && own_at.is_some_and(|me| flat(me, body.at) > LEFT)
            && let Some(&(to, _)) =
                others.iter().filter(|o| flat(o.1, body.at) < TAKES).min_by(|a, b| flat(a.1, body.at).total_cmp(&flat(b.1, body.at)))
        {
            going.0.push((entity, to));
        }
        let shown = || ShownVehicle {
            model: v.model.clone(),
            paint: v.paint,
            keeper: v.keeper,
            shape: v.shape,
            on_fire: v.on_fire,
            lights: v.lights,
            siren: v.siren,
            horn: v.horn,
            blinker: v.blinker,
            off_road: off_road.copied(),
            marks: marked.map(|m| Box::new(m.0.clone())),
        };
        let ridden = v.seats.iter().flatten().any(|&s| people.get(s).is_ok_and(|p| p.9));
        let every = interval(others, body.at, seen, ridden);
        if let Some(mine) = mirrored.all.get_mut(&entity)
            && let Ok((mut at, _, Some(mut was), _, mut by)) = mirrors.get_mut(mine.mirror)
        {
            (mine.frame, mine.seen) = (frame, seen);
            by.set_if_neq(SeenBy(seen));
            let changed = was.model != v.model
                || was.paint != v.paint
                || was.keeper != v.keeper
                || (was.shape - v.shape).abs() > 0.01
                || (was.shape <= 0.0) != (v.shape <= 0.0)
                || was.on_fire != v.on_fire
                || was.lights != v.lights
                || was.siren != v.siren
                || was.horn != v.horn
                || was.blinker != v.blinker
                || was.off_road != off_road.copied()
                || was.marks.as_deref() != marked.map(|m| &m.0);
            write_place(mine, &mut at, body, now, every, changed);
            if changed {
                *was = shown();
            }
        } else {
            let id = id_of(&mut known, &mut mirrored.count, me, entity);
            commands.entity(entity).try_insert(Numbered(id));
            let mirror = commands.spawn((id, Kept(me), place(body, now), shown(), SeenBy(seen))).id();
            mirrored.all.insert(entity, Mine { mirror, seen, due: now + every, frame });
        }
    }

    for (entity, p, body, owner, act, pastime, seated, holds, dead, player, wears, diver, lead) in &people {
        if net(owner) {
            continue;
        }
        // Whoever sits in a car goes with it: its place, its reach, and for one of ours the very same players.
        let car = seated.and_then(|s| cars.get(s.car).ok().map(|c| (s, c)));
        let (at, seen) = match car {
            Some((s, c)) if !net(c.3) => (c.2.at, mirrored.all.get(&s.car).filter(|m| m.frame == frame).map_or(0, |m| m.seen)),
            _ => {
                let had = mirrored.all.get(&entity).map_or(0, |m| m.seen);
                let (at, radius, stay) = match car {
                    Some((_, c)) => (c.2.at, VEHICLES, VEHICLES_STAY),
                    None => (body.at, PEOPLE, PEOPLE_STAY),
                };
                (at, reach(others, at, had, radius, stay))
            }
        };
        if seen == 0 && !player {
            continue;
        }
        let seat = seated.and_then(|s| known.id(s.car).map(|id| (id, s.seat)));
        let act = act.copied().unwrap_or_default();
        let holds = match holds {
            Some(h) => h.0,
            None => held.as_deref().filter(|_| player).map_or("", |h| h.weapon.as_str()),
        };
        let number = player.then_some(me);
        // Only the players have a wardrobe; whoever else is dressed by the game is dressed there too.
        let wears = wears.filter(|_| player).map(|w| w.0);
        let diver = diver.filter(|_| player).copied();
        let shown = || ShownPerson {
            role: p.role,
            seed: p.seed,
            act,
            pastime: pastime.copied(),
            seat,
            holds: holds.to_string(),
            dead,
            player: number,
            wears: wears.map(Box::new),
            diver,
            lead: lead.copied(),
        };
        let every = interval(others, at, seen, player);
        if let Some(mine) = mirrored.all.get_mut(&entity)
            && let Ok((mut at, Some(mut was), _, _, mut by)) = mirrors.get_mut(mine.mirror)
        {
            (mine.frame, mine.seen) = (frame, seen);
            by.set_if_neq(SeenBy(seen));
            let changed = was.role != p.role
                || was.seed != p.seed
                || acts_differ(was.act, act)
                || was.pastime != pastime.copied()
                || was.seat != seat
                || was.holds != holds
                || was.dead != dead
                || was.player != number
                || was.wears.as_deref() != wears.as_ref()
                || was.diver != diver
                || was.lead != lead.copied();
            write_place(mine, &mut at, body, now, every, changed);
            if changed {
                *was = shown();
            }
        } else {
            let id = id_of(&mut known, &mut mirrored.count, me, entity);
            commands.entity(entity).try_insert(Numbered(id));
            let mirror = commands.spawn((id, Kept(me), place(body, now), shown(), SeenBy(seen))).id();
            mirrored.all.insert(entity, Mine { mirror, seen, due: now + every, frame });
        }
    }

    // Things last: the people tied to them have their numbers by now.
    for (entity, thing, owner) in &things {
        if net(owner) {
            continue;
        }
        let had = mirrored.all.get(&entity).map_or(0, |m| m.seen);
        let seen = reach(others, thing.at, had, PEOPLE, PEOPLE_STAY);
        if seen == 0 {
            continue;
        }
        let every = things::every(&thing.kind);
        if let Some(mine) = mirrored.all.get_mut(&entity)
            && let Ok((mut at, _, _, Some(mut was), mut by)) = mirrors.get_mut(mine.mirror)
        {
            (mine.frame, mine.seen) = (frame, seen);
            by.set_if_neq(SeenBy(seen));
            let new = things::shown(thing, |e| known.id(e), Some(&was));
            if now + 0.001 < mine.due && !things::urgent(&was, &new) {
                continue;
            }
            let moved = at.at.distance_squared(thing.at) > 1e-4 || (at.yaw - thing.yaw).abs() > 0.01;
            if moved || at.velocity != Vec3::ZERO {
                // It has no speed of its own to tell: the one it had since the last word of it.
                let since = (now - at.when) as f32;
                let velocity = if moved && since < 0.5 { (thing.at - at.at) / since.max(0.05) } else { Vec3::ZERO };
                *at = Place { at: thing.at, yaw: thing.yaw, velocity, when: now };
            }
            if *was != new {
                *was = new;
            }
            mine.due = now + every;
        } else {
            let id = id_of(&mut known, &mut mirrored.count, me, entity);
            commands.entity(entity).try_insert(Numbered(id));
            let new = things::shown(thing, |e| known.id(e), None);
            let place = Place { at: thing.at, yaw: thing.yaw, velocity: Vec3::ZERO, when: now };
            let mirror = commands.spawn((id, Kept(me), place, new, SeenBy(seen))).id();
            mirrored.all.insert(entity, Mine { mirror, seen, due: now + every, frame });
        }
    }

    mirrored.all.retain(|_, mine| {
        let needed = mine.frame == frame;
        if !needed {
            commands.entity(mine.mirror).try_despawn();
        }
        needed
    });
}

/// The number it has had before, here or where it came from, or a new one of ours.
fn id_of(known: &mut Known, count: &mut u32, me: u8, entity: Entity) -> NetId {
    known.id(entity).unwrap_or_else(|| {
        *count += 1;
        let id = NetId { maker: me, count: *count };
        known.enter(id, entity);
        id
    })
}
