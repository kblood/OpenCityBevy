//! Mirrors over the wire.
//!
//! Lightyear's replication is built around a server that owns the world. Entities that a guest keeps would have to be replicated
//! up to the host and then again to the other guest, with their identity mapped twice and authority moved whenever a car changes
//! hands. So mirrors are carried here, over the library's channels, the same way in every direction: whole and reliable when they
//! appear or change (`Show`, `Gone`), and only `Place` often and unreliably. A place is judged by its own `when`, so a late one
//! never moves anything backwards and no sequence numbers are needed. Nothing but `NetId` names a mirror.

use super::parcel::{self, Parcel};
use crate::mirrors::sudden;
use crate::protocol::{Kept, NetId, Place, SeenBy, ShownPerson, ShownThing, ShownVehicle};
use bevy::ecs::query::QueryState;
use bevy::prelude::*;
use std::collections::{HashMap, HashSet};

/// On a mirror that came over the wire: from which player.
#[derive(Component, Clone, Copy)]
struct CopyFrom(u8);

/// Places of moving things are sent this often when the one who needs them is near, and less often further off.
const NEAR: (f32, f64) = (40.0, 1.0 / 20.0);
const MIDDLE: (f32, f64) = (120.0, 1.0 / 10.0);
const FAR: f64 = 1.0 / 5.0;
/// What stands still is said again this often, in case the last word of it was lost: half as often when nobody who sees it is near.
const STILL: f64 = 0.5;
/// When very much moves, everything is sent less often, to stay near this many bytes of places a second.
const BUDGET: f64 = 40_000.0;
const BYTES_EACH: f64 = 15.0;
/// How long a place waits for its mirror.
const EARLY: f64 = 5.0;

/// What has been told about one mirror of this machine.
struct Told {
    to: u8,
    kept: Kept,
    person: Option<ShownPerson>,
    vehicle: Option<ShownVehicle>,
    thing: Option<ShownThing>,
    place: Place,
    sent: f64,
    due: f64,
}

/// A mirror of this machine's, as it is now.
type Own = (
    Entity,
    &'static NetId,
    &'static Kept,
    &'static Place,
    Option<&'static ShownPerson>,
    Option<&'static ShownVehicle>,
    Option<&'static ShownThing>,
    &'static SeenBy,
);

/// What to send, in the order to send it around the words: what is new first, what is gone last.
#[derive(Default)]
pub struct Outgoing {
    pub shows: Vec<Parcel>,
    pub places: Vec<Parcel>,
    pub gones: Vec<Parcel>,
}

pub struct Mirrors {
    told: HashMap<NetId, Told>,
    copies: HashMap<NetId, (Entity, u8)>,
    early: HashMap<(u8, NetId), (Place, f64)>,
    query: Option<QueryState<Own>>,
}

fn moved(a: &Place, b: &Place) -> bool {
    a.at != b.at || a.yaw != b.yaw || a.velocity != b.velocity
}

impl Mirrors {
    pub fn new() -> Self {
        Self { told: HashMap::new(), copies: HashMap::new(), early: HashMap::new(), query: None }
    }

    /// Where this machine's own player is, from their own mirror.
    pub fn own_player(&mut self, world: &mut World, me: u8) -> Option<(Vec3, f32)> {
        let query = self.query.get_or_insert_with(|| world.query());
        query.iter(world).find(|m| m.4.is_some_and(|p| p.player == Some(me))).map(|m| (m.3.at, m.3.yaw))
    }

    /// What the others must hear now. `present` has a bit for every other player, `at` says where each of them is.
    pub fn outgoing(&mut self, world: &mut World, me: u8, present: u8, at: &[(u8, Vec3)], now: f64) -> Outgoing {
        let mut out = Outgoing::default();
        let query = self.query.get_or_insert_with(|| world.query());
        let mut seen = HashSet::new();
        let mut taken_over = Vec::new();
        let mut waiting = Vec::new();
        for (entity, &id, &kept, &place, person, vehicle, thing, seen_by) in query.iter(world) {
            // A copy which the game now keeps itself: from here on it is an own mirror.
            if self.copies.get(&id).is_some_and(|c| c.0 == entity) {
                taken_over.push((id, entity));
            }
            let to = seen_by.0 & present & !(1 << me);
            if to == 0 {
                continue;
            }
            seen.insert(id);
            let new = Told { to: 0, kept, person: None, vehicle: None, thing: None, place, sent: now, due: now };
            let told = self.told.entry(id).or_insert(new);
            let changed =
                told.kept != kept || told.person.as_ref() != person || told.vehicle.as_ref() != vehicle || told.thing.as_ref() != thing;
            if changed {
                told.kept = kept;
                told.person = person.cloned();
                told.vehicle = vehicle.cloned();
                told.thing = thing.cloned();
            }
            let show_to = if changed { to } else { to & !told.to };
            if show_to != 0 {
                out.shows.push(Parcel::Show {
                    to: show_to,
                    from: me,
                    id,
                    kept,
                    place,
                    person: told.person.clone(),
                    vehicle: told.vehicle.clone(),
                    thing: told.thing.clone(),
                });
                // Those who are shown it now hear where it is with it.
                if show_to == to {
                    (told.place, told.sent) = (place, now);
                }
            }
            let left = told.to & !to & present;
            if left != 0 {
                out.gones.push(Parcel::Gone { to: left, from: me, id });
            }
            told.to = to;
            waiting.push((id, place, to));
        }
        self.told.retain(|&id, told| {
            let stays = seen.contains(&id);
            if !stays && told.to & present != 0 {
                out.gones.push(Parcel::Gone { to: told.to & present, from: me, id });
            }
            stays
        });
        for (id, entity) in taken_over {
            self.copies.remove(&id);
            world.entity_mut(entity).remove::<CopyFrom>();
        }

        // Places.
        let moving = waiting.iter().filter(|(id, place, _)| moved(place, &self.told[id].place)).count();
        let crowded = moving as f64 * BYTES_EACH / BUDGET;
        let mut batches: HashMap<u8, Vec<(NetId, Place)>> = HashMap::new();
        for (id, place, to) in waiting {
            let Some(told) = self.told.get_mut(&id) else {
                continue;
            };
            let nearest =
                at.iter().filter(|(n, _)| to & (1 << n) != 0).map(|(_, p)| p.xz().distance(place.at.xz())).fold(f32::INFINITY, f32::min);
            let rate = if nearest < NEAR.0 {
                NEAR.1
            } else if nearest < MIDDLE.0 {
                MIDDLE.1
            } else {
                FAR
            };
            let interval = rate.max(crowded);
            let is_moving = moved(&place, &told.place);
            // Half a frame early rather than a whole frame late.
            let early = 0.008;
            let urgent = sudden(told.place.velocity, place.velocity);
            let due = if is_moving {
                urgent || now + early >= told.due
            } else {
                now - told.sent >= if nearest < NEAR.0 { STILL } else { 2.0 * STILL }
            };
            if due {
                told.place = place;
                told.sent = now;
                told.due = if urgent { now + interval - early } else { (told.due + interval).max(now + interval - 2.0 * early) };
                batches.entry(to).or_default().push((id, place));
            }
        }
        for (to, places) in batches {
            out.places.extend(parcel::pack(&places).into_iter().map(|bytes| Parcel::Places { to, from: me, bytes }));
        }
        out
    }

    #[allow(clippy::too_many_arguments)]
    pub fn show(
        &mut self,
        world: &mut World,
        from: u8,
        id: NetId,
        kept: Kept,
        mut place: Place,
        person: Option<ShownPerson>,
        vehicle: Option<ShownVehicle>,
        thing: Option<ShownThing>,
    ) {
        if let Some((early, _)) = self.early.remove(&(from, id))
            && early.when > place.when
        {
            place = early;
        }
        let known = self.copies.get(&id).copied().filter(|&(e, _)| is_copy(world, e));
        let entity = match known {
            Some((entity, _)) => entity,
            None => world.spawn((id, CopyFrom(from), kept, place)).id(),
        };
        self.copies.insert(id, (entity, from));
        let mut copy = world.entity_mut(entity);
        // Another player keeps it now: another clock, so the old place does not count.
        let same_keeper = copy.get::<CopyFrom>().is_some_and(|c| c.0 == from);
        if !same_keeper || copy.get::<Place>().is_none_or(|old| place.when >= old.when) {
            copy.insert(place);
        }
        if !same_keeper {
            copy.insert(CopyFrom(from));
        }
        if copy.get::<Kept>() != Some(&kept) {
            copy.insert(kept);
        }
        match person {
            Some(p) if copy.get::<ShownPerson>() != Some(&p) => {
                copy.insert(p);
            }
            Some(_) => {}
            None => {
                copy.remove::<ShownPerson>();
            }
        }
        match vehicle {
            Some(v) if copy.get::<ShownVehicle>() != Some(&v) => {
                copy.insert(v);
            }
            Some(_) => {}
            None => {
                copy.remove::<ShownVehicle>();
            }
        }
        match thing {
            Some(t) if copy.get::<ShownThing>() != Some(&t) => {
                copy.insert(t);
            }
            Some(_) => {}
            None => {
                copy.remove::<ShownThing>();
            }
        }
    }

    /// Only the one it came from can take a copy away.
    pub fn gone(&mut self, world: &mut World, from: u8, id: NetId) {
        self.early.remove(&(from, id));
        if self.copies.get(&id).is_some_and(|c| c.1 == from)
            && let Some((entity, _)) = self.copies.remove(&id)
        {
            despawn_copy(world, entity);
        }
    }

    pub fn places(&mut self, world: &mut World, from: u8, bytes: &[u8], now: f64) {
        for (id, place) in parcel::unpack(bytes) {
            match self.copies.get(&id) {
                Some(&(entity, keeper)) if keeper == from && is_copy(world, entity) => {
                    if let Some(mut old) = world.get_mut::<Place>(entity)
                        && place.when > old.when
                    {
                        *old = place;
                    }
                }
                _ => {
                    let slot = self.early.entry((from, id)).or_insert((place, now));
                    if place.when >= slot.0.when {
                        *slot = (place, now);
                    }
                }
            }
        }
        self.early.retain(|_, (_, came)| now - *came < EARLY);
    }

    /// The player has left: what they kept goes, and the next with their number hears everything anew.
    pub fn drop_player(&mut self, world: &mut World, number: u8) {
        self.copies.retain(|_, &mut (entity, from)| {
            if from == number {
                despawn_copy(world, entity);
            }
            from != number
        });
        self.early.retain(|&(from, _), _| from != number);
        for told in self.told.values_mut() {
            told.to &= !(1 << number);
        }
    }

    /// The game is over: every copy goes.
    pub fn clear(&mut self, world: &mut World) {
        for (_, (entity, _)) in self.copies.drain() {
            despawn_copy(world, entity);
        }
        self.early.clear();
        self.told.clear();
    }
}

/// Still there, and the game has not made it its own.
fn is_copy(world: &World, entity: Entity) -> bool {
    world.get_entity(entity).is_ok_and(|e| e.contains::<CopyFrom>() && !e.contains::<SeenBy>())
}

fn despawn_copy(world: &mut World, entity: Entity) {
    if is_copy(world, entity) {
        world.despawn(entity);
    }
}
