//! Everybody and every car this crate has in the city: how they come, how they walk and drive, and how they go again.

use super::{
    Heard, MISSIONS, flat,
    stage::{Hero, PARKED, Stage},
};
use crate::{
    drive::{Driver, Feet, HUNT_GONE, HUNT_PACE, HUNT_REPLAN, Hunt, kerb, pull_in, sail, sail_after},
    map::{Map, forward, heading, left, turn, way_round},
    sea,
    wants::StopLine,
};
use bevy::prelude::*;
use oc_contract::*;

/// What somebody is here for. A job's people and cars leave together.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Job {
    Story,
    Work,
    Depot,
    Cab,
    Fire,
    Street,
    /// One of the player's own cars, and whoever brings it.
    Valet,
}

/// Where cars go that somebody else sits in when their job is over: core keeps what is used and removes what nobody sees.
pub const CORE: &str = "core";
/// A body that has not appeared after this long never will.
const PATIENCE: f64 = 8.0;
/// Longer than anybody needs to get in, also past a driver who fights.
const GRIP: f64 = 8.0;
const WALK: f32 = 1.35;
/// So far off a friend may still see somebody, or a car: people are shown to about 200 m and traffic to 250 m.
const FRIEND_SEES: f32 = 200.0;
const FRIEND_SEES_CAR: f32 = 250.0;
const PEOPLE: &str = "people";
const TRAFFIC: &str = "traffic";
/// So long a parked car stays that has to make room while the player looks at it. Shorter than a mission waits for its cars.
const LOOKS_AWAY: f64 = 3.0;
/// So near its place a car looks whether the kerb is free there.
const LOOKS: f32 = 35.0;

pub struct Extra {
    pub entity: Entity,
    pub job: Job,
    /// The name in the mission file.
    pub id: String,
    pub car: bool,
    /// It goes on water, straight at its aim.
    pub boat: bool,
    /// A boat or an aircraft that was here before us and stays afterwards, and whose it was.
    borrowed: Option<Keeper>,
    /// Somebody of the city who takes part, or one of the player's own cars, and who looks after them otherwise. They go back there.
    lent: Option<&'static str>,
    since: f64,
    /// It has a body.
    pub there: bool,
    leaving: Option<f64>,
    /// The player got in, so core owns it until we ask for it back.
    taken: Option<f64>,
    /// Core has had it since then, and nobody sits in it yet.
    gripped: Option<f64>,
    pub(super) asked: f64,

    weapon: Option<String>,
    /// Where they are to sit.
    pub seat: Option<(Entity, u8)>,
    pub yaw: f32,
    pub alarmed: bool,
    pub fleeing: bool,
    /// By the player or their friends, and not by a crash of their own.
    pub harmed: bool,
    /// Which place of a list they are going to.
    pub leg: usize,
    /// How long they have stood at it.
    pub pause: f32,
    /// How often a car of ours was saved from burning out.
    pub saved: u8,
    path: Vec<Vec2>,
    path_to: Vec2,
    /// When they last looked whether that is still the way.
    looked: f64,
    stood: f32,
    side: f32,

    pub driver: Driver,
    drive_to: Vec2,
    /// The place in the lane beside the kerb it stops at, and the way there, until it has seen whether the kerb is free.
    lane: Option<(Vec2, Vec2)>,
    limit: f32,
    hunt: Hunt,
    /// It drives through red: in a chase, in a race on a street that is closed, or on a call.
    pub rushes: bool,
}

#[derive(Default)]
pub struct Troupe {
    pub list: Vec<Extra>,
    /// Parked cars that go because one of ours comes in their place; our cars that wait for it, and since when; and who sits in those.
    giving_way: Vec<Parked>,
    waiting: Vec<(f64, MakeCar)>,
    with_them: Vec<MakePerson>,
    /// Cars of the story by name that went to core, mostly with the player in them. A second try looks for them.
    old: Vec<(String, Entity)>,
}
struct Parked {
    car: Entity,
    /// Whose it is until it is ours.
    from: &'static str,
    since: f64,
    /// We have asked core for it.
    asked: bool,
}

pub struct NewPerson<'a> {
    pub id: &'a str,
    pub role: Role,
    pub seed: u32,
    pub at: Vec2,
    /// How high they stand, when that is not the street.
    pub height: Option<f32>,
    pub yaw: f32,
    pub weapon: Option<&'a str>,
}
pub struct NewCar<'a> {
    pub id: &'a str,
    pub model: &'a str,
    pub paint: u32,
    pub keeper: Keeper,
    pub at: Vec2,
    pub yaw: f32,
    pub motion: Motion,
}

impl Troupe {
    pub fn person(&mut self, job: Job, new: NewPerson, st: &mut Stage) -> Entity {
        let entity = st.commands.spawn_empty().id();
        let mut at = st.ground(new.at);
        at.y = new.height.unwrap_or(at.y);
        let make = MakePerson { entity, owner: MISSIONS, role: new.role, seed: new.seed, at, yaw: new.yaw };
        // Who drives a car of ours stands in its place for a moment.
        if self.waiting.iter().any(|(_, car)| flat(car.at).distance(new.at) < 1.0) {
            self.with_them.push(make);
        } else {
            st.make_person.write(make);
        }
        let mut extra = Extra::new(entity, job, new.id, false, new.yaw, st.now());
        extra.weapon = new.weapon.map(Into::into);
        self.list.push(extra);
        entity
    }

    /// Makes room for a new car at the kerb, and says where it is. What is in the way there goes in [`Troupe::make_way`].
    pub fn make_room(&mut self, map: &Map, p: Vec2, yaw: f32, st: &mut Stage) -> Vec2 {
        let (place, gone) = st.room(map, p, yaw);
        self.giving_way.extend(gone.into_iter().map(|car| Parked { car, from: PARKED, since: st.now(), asked: false }));
        place
    }

    /// The same for a car that comes later: only parked cars the player does not see go, and all of that is done long before.
    pub fn prepare(&mut self, map: &Map, p: Vec2, yaw: f32, st: &mut Stage) {
        let (place, gone) = st.room(map, p, yaw);
        if place == p && !gone.iter().any(|car| st.sees_car(*car)) {
            for car in gone {
                st.release.write(Release { entity: car, to: MISSIONS });
                self.giving_way.push(Parked { car, from: PARKED, since: st.now(), asked: true });
            }
        }
    }

    /// Parked cars go when the player does not look, or after a moment all the same. They have to be ours before we may take them
    /// away. Then our cars come that have waited for it, and whoever is with them.
    fn make_way(&mut self, st: &mut Stage) {
        let now = st.now();
        self.giving_way.retain_mut(|p| {
            let Some(owner) = st.bodies.get(p.car).ok().and_then(|b| b.5).map(|o| o.0) else { return false };
            if p.asked && owner == MISSIONS {
                st.commands.entity(p.car).try_despawn();
                return false;
            }
            // Somebody has got into it.
            if owner != p.from || st.somebody_in(p.car) {
                return false;
            }
            if !p.asked && (now - p.since > LOOKS_AWAY || !st.sees_car(p.car)) {
                p.asked = true;
                st.release.write(Release { entity: p.car, to: MISSIONS });
            }
            true
        });
        // Ours come all the same when nobody hands a parked one over.
        let late = self.waiting.iter().any(|(since, _)| now - since > LOOKS_AWAY + 1.0);
        if self.waiting.is_empty() || !self.giving_way.is_empty() && !late {
            return;
        }
        let coming = |entity: Entity| self.list.iter().any(|e| e.entity == entity && e.leaving.is_none());
        self.waiting.retain(|(since, m)| {
            if !coming(m.entity) {
                return false;
            }
            // Not into somebody who has just stopped there.
            let wait = now - since < LOOKS_AWAY + 1.0 && st.car_near(flat(m.at), 2.5);
            if !wait {
                st.make_car.write(m.clone());
            }
            wait
        });
        if self.waiting.is_empty() {
            st.make_person.write_batch(self.with_them.drain(..).filter(|m| coming(m.entity)));
        }
    }

    /// The mission begins from the start: whatever core has of an earlier one is no longer ours to look for.
    pub fn forget_old(&mut self) {
        self.old.clear();
    }
    /// Before a second try takes the rest away: a car of the story stays that the player has put something into.
    pub fn spare_laden(&mut self, st: &mut Stage) {
        self.list.retain(|e| {
            let laden = e.job == Job::Story && e.car && e.borrowed.is_none() && e.lent.is_none() && st.laden.0.contains(&e.entity);
            if laden {
                st.release.write(Release { entity: e.entity, to: CORE });
                self.old.push((e.id.clone(), e.entity));
            }
            !laden
        });
    }
    /// A second try needs this car again. The old one is used once more, as good as new, when the player `sat` in it or has put
    /// something into it. Otherwise it makes room for the new one, unless it is the player's own by now or somebody sits in it.
    pub fn old_car(&mut self, new: &NewCar, sat: Option<Entity>, st: &mut Stage) -> Option<Entity> {
        let (mut same, others): (Vec<_>, Vec<_>) = std::mem::take(&mut self.old).into_iter().partition(|o| o.0 == new.id);
        self.old = others;
        same.retain(|&(_, car)| {
            let owner = st.bodies.get(car).ok().and_then(|b| b.5).map(|o| o.0);
            matches!(owner, Some(CORE | MISSIONS)) && st.vehicles.get(car).is_ok_and(|v| v.keeper != Keeper::Player)
        });
        let craft = sea::is_boat(new.model) || sea::is_aircraft(new.model);
        let laden = |car: Entity| st.laden.0.contains(&car);
        let drives = |car: Entity| st.shape(car) > 0.0;
        let used = same.iter().map(|o| o.1).filter(|car| drives(*car) && (sat == Some(*car) || laden(*car)));
        let used = used.max_by_key(|car| sat == Some(*car));
        for (id, car) in same.into_iter().filter(|o| Some(o.1) != used) {
            // An empty boat of nobody's is found again by itself, see [`Stage::free_craft`].
            let found = craft && st.vehicles.get(car).is_ok_and(|v| v.keeper != Keeper::Story);
            if found || st.laden.0.contains(&car) || st.somebody_in(car) {
                self.old.push((id, car));
            } else {
                st.release.write(Release { entity: car, to: MISSIONS });
                self.giving_way.push(Parked { car, from: CORE, since: st.now(), asked: true });
            }
        }
        let car = used?;
        st.release.write(Release { entity: car, to: MISSIONS });
        let at = st.ground(new.at);
        st.teleport.write(Teleport { who: car, at, yaw: new.yaw });
        if let Ok(mut v) = st.vehicles.get_mut(car) {
            (v.shape, v.keeper) = (1.0, new.keeper);
        }
        let mut extra = Extra::new(car, Job::Story, new.id, true, new.yaw, st.now());
        (extra.there, extra.boat) = (true, sea::is_boat(new.model));
        self.list.push(extra);
        Some(car)
    }

    pub fn car(&mut self, job: Job, new: NewCar, st: &mut Stage) -> Entity {
        let craft = sea::is_boat(new.model) || sea::is_aircraft(new.model);
        if let Some(entity) = craft.then(|| st.free_craft(new.model, new.at)).flatten() {
            // One that lies or stands there already. If it is somewhere else it is brought.
            let whose = st.vehicles.get_mut(entity).map(|mut v| std::mem::replace(&mut v.keeper, Keeper::Story)).ok();
            if st.at(entity).is_none_or(|p| p.distance(new.at) > 6.0) {
                let at = st.ground(new.at);
                st.teleport.write(Teleport { who: entity, at, yaw: new.yaw });
            }
            let mut extra = Extra::new(entity, job, new.id, true, new.yaw, st.now());
            (extra.borrowed, extra.boat) = (whose, sea::is_boat(new.model));
            self.list.push(extra);
            return entity;
        }
        let entity = st.commands.spawn_empty().id();
        let at = st.ground(new.at);
        let make = MakeCar {
            entity,
            owner: MISSIONS,
            model: new.model.into(),
            paint: new.paint,
            keeper: new.keeper,
            at,
            yaw: new.yaw,
            motion: new.motion,
        };
        if self.giving_way.is_empty() {
            st.make_car.write(make);
        } else {
            self.waiting.push((st.now(), make));
        }
        let mut extra = Extra::new(entity, job, new.id, true, new.yaw, st.now());
        extra.boat = sea::is_boat(new.model);
        self.list.push(extra);
        entity
    }

    /// Somebody who stands there already takes part under this name. They are ours by now.
    pub fn adopt(&mut self, job: Job, id: &str, (entity, owner): (Entity, &'static str), yaw: f32, now: f64) {
        let mut extra = Extra::new(entity, job, id, false, yaw, now);
        (extra.lent, extra.there) = (Some(owner), true);
        self.list.push(extra);
    }

    /// A car that is not ours to keep, and that is ours by now.
    pub fn adopt_car(&mut self, job: Job, id: &str, (entity, owner): (Entity, &'static str), yaw: f32, now: f64) {
        let mut extra = Extra::new(entity, job, id, true, yaw, now);
        (extra.lent, extra.there) = (Some(owner), true);
        self.list.push(extra);
    }
    /// It goes back to whoever it is lent by, unless somebody else has it already.
    pub fn let_go(&mut self, job: Job, id: &str, st: &mut Stage) {
        self.list.retain(|e| {
            let it = e.job == job && e.id == id && e.lent.is_some();
            if it {
                e.go_back(st);
            }
            !it
        });
    }

    pub fn get(&self, job: Job, id: &str) -> Option<&Extra> {
        self.list.iter().find(|e| e.job == job && e.id == id && e.leaving.is_none())
    }
    pub fn get_mut(&mut self, job: Job, id: &str) -> Option<&mut Extra> {
        self.list.iter_mut().find(|e| e.job == job && e.id == id && e.leaving.is_none())
    }
    pub fn of(&self, job: Job) -> impl Iterator<Item = &Extra> {
        self.list.iter().filter(move |e| e.job == job && e.leaving.is_none())
    }

    /// The job is over: they go on their own, and are taken away once nobody sees them.
    pub fn dismiss(&mut self, job: Job, now: f64) {
        self.dismiss_if(now, |e| e.job == job);
    }
    pub fn dismiss_one(&mut self, job: Job, id: &str, now: f64) {
        self.dismiss_if(now, |e| e.job == job && e.id == id);
    }
    fn dismiss_if(&mut self, now: f64, which: impl Fn(&Extra) -> bool) {
        for e in self.list.iter_mut().filter(|e| e.leaving.is_none() && which(e)) {
            (e.leaving, e.seat, e.asked) = (Some(now), None, 0.0);
        }
    }

    /// Takes them away this instant, all of them or one job. A car the player still sits in becomes core's, and one of their own stays.
    /// What a friend may be looking at goes on as part of the city: their screen is not black.
    pub fn clear(&mut self, job: Option<Job>, st: &mut Stage) {
        let me = st.player.single().ok();
        let ours: Vec<Entity> = self.list.iter().map(|e| e.entity).collect();
        self.list.retain(|e| {
            if job.is_some_and(|j| j != e.job) {
                return true;
            }
            if let Some(whose) = e.borrowed {
                give_back(e.entity, whose, st);
            } else if e.car && e.lent.is_some() {
                e.go_back(st);
            } else if e.car && me.is_some() && st.vehicles.get(e.entity).is_ok_and(|v| v.seats.contains(&me)) {
                st.release.write(Release { entity: e.entity, to: CORE });
                if e.job == Job::Story {
                    self.old.push((e.id.clone(), e.entity));
                }
            } else if let Some(seated) = e.friend_near(st) {
                if e.car && st.vehicles.get(e.entity).is_ok_and(|v| v.seats.iter().flatten().any(|p| !ours.contains(p))) {
                    st.release.write(Release { entity: e.entity, to: CORE });
                } else if e.car {
                    e.stay_behind(st);
                } else if seated.is_none_or(|s| !ours.contains(&s.car)) {
                    if seated.is_some() {
                        st.get_out.write(GetOut { who: e.entity, dive: false });
                    }
                    st.commands.entity(e.entity).try_insert(Strays);
                    st.release.write(Release { entity: e.entity, to: PEOPLE });
                }
            } else {
                st.commands.entity(e.entity).try_despawn();
            }
            false
        });
    }

    /// Once a frame, after everybody got their orders.
    pub(super) fn tidy(&mut self, st: &mut Stage, map: &Map, hero: &Hero, heard: &Heard) {
        let now = st.now();
        for &(who, car, _) in &heard.entered {
            if who == hero.id
                && let Some(e) = self.list.iter_mut().find(|e| e.entity == car)
            {
                (e.taken, e.gripped) = (Some(now), None);
            }
        }
        self.make_way(st);
        let ours: Vec<Entity> = self.list.iter().map(|e| e.entity).collect();
        self.list.retain_mut(|e| {
            let Ok((_, body, _, seated, dead, owner, _)) = st.bodies.get(e.entity) else {
                // Not made yet, or removed by somebody else.
                let lost = e.there || now - e.since > PATIENCE;
                if lost {
                    st.commands.entity(e.entity).try_despawn();
                }
                return !lost;
            };
            let (at, seated, owner) = (flat(body.at), seated.copied(), owner.map_or("", |o| o.0));
            if let Some(to) = e.lent.filter(|_| e.leaving.is_some()) {
                st.release.write(Release { entity: e.entity, to });
                return false;
            }
            if !e.there {
                (e.there, e.since) = (true, now);
            }
            if let Some(whose) = e.borrowed {
                if e.leaving.is_some() {
                    give_back(e.entity, whose, st);
                }
                return e.leaving.is_none();
            }
            if owner != MISSIONS && !owner.is_empty() {
                match e.taken {
                    // The player's own hands: it is still the mission's car.
                    Some(since) if now - since < 1.5 && e.leaving.is_none() => {
                        st.release.write(Release { entity: e.entity, to: MISSIONS });
                    }
                    // The player is at the door: core has the car from the first grip and tells of it only when they sit.
                    None if owner == CORE && e.car && e.leaving.is_none() => {
                        let since = *e.gripped.get_or_insert(now);
                        if now - since > GRIP {
                            // They let go of it again.
                            e.gripped = None;
                            st.release.write(Release { entity: e.entity, to: MISSIONS });
                        }
                    }
                    // A garage, a tow truck or anybody else has it now.
                    _ => {
                        if owner == CORE && e.car && e.job == Job::Story {
                            self.old.push((e.id.clone(), e.entity));
                        }
                        return false;
                    }
                }
            } else {
                // Ours again. The next time the player comes to its door counts anew.
                e.gripped = None;
                e.taken = e.taken.filter(|since| now - since < 1.5);
            }
            if e.leaving.is_none() {
                if now - e.since > 0.3
                    && let Some(weapon) = e.weapon.take()
                {
                    st.arm.write(GiveWeapon { who: e.entity, weapon, rounds: 60 });
                }
                if let Some((car, seat)) = e.seat
                    && !dead
                    && seated.is_none_or(|s| s.car != car)
                    && now - e.asked > 0.6
                    && st.vehicles.contains(car)
                {
                    e.asked = now;
                    st.get_in.write(GetIn { who: e.entity, car, seat, force: false });
                }
                return true;
            }

            // On the way out.
            let since = now - e.leaving.unwrap_or(now);
            if e.car {
                let guest = st.vehicles.get(e.entity).is_ok_and(|v| v.seats.iter().flatten().any(|p| !ours.contains(p)));
                if guest {
                    st.release.write(Release { entity: e.entity, to: CORE });
                    if e.job == Job::Story {
                        self.old.push((e.id.clone(), e.entity));
                    }
                    return false;
                }
            }
            let off = hero.off(at);
            let unseen = off > 14.0 && !st.sees(at);
            if unseen || off > 130.0 || (since > 45.0 && off > 25.0) {
                if e.friend_near(st).is_none() {
                    st.commands.entity(e.entity).try_despawn();
                    return false;
                }
                // A friend may be looking: nothing vanishes, it goes on as part of the city.
                match seated {
                    _ if e.car => {
                        e.stay_behind(st);
                        return false;
                    }
                    None => {
                        st.commands.entity(e.entity).try_insert(Strays);
                        st.release.write(Release { entity: e.entity, to: PEOPLE });
                        return false;
                    }
                    // Goes with the car.
                    Some(seat) if ours.contains(&seat.car) => return true,
                    // Gets out of a stranger's car first.
                    Some(_) => {}
                }
            }
            if e.car {
                e.drive_away(st, map);
            } else if let Some(seat) = seated {
                // Passengers of the player get out; a driver of ours leaves with the car.
                if (!ours.contains(&seat.car) || seat.seat != 0) && now - e.asked > 1.0 {
                    e.asked = now;
                    st.get_out.write(GetOut { who: e.entity, dive: false });
                }
            } else if !dead && let Ok((mut walk, mut act)) = st.limbs.get_mut(e.entity) {
                let way = (at - hero.at()).normalize_or(forward(e.yaw));
                // Round a wall in the way rather than against it.
                let free = |way: Vec2| {
                    let from = Vec3::new(at.x, 1.1, at.y);
                    st.town.solids.sweep(from, Vec3::new(way.x, 0.0, way.y), 3.0, 0.3) > 2.8
                };
                let round = [way, left(way), -left(way)].into_iter().find(|w| free(*w)).unwrap_or(-way);
                *walk = Walk { way: round, speed: WALK, ..default() };
                calm(&mut act, Act::Move);
            }
            true
        });
    }
}

/// A borrowed boat or aircraft belongs to whoever had it before.
fn give_back(craft: Entity, whose: Keeper, st: &mut Stage) {
    if let Ok(mut v) = st.vehicles.get_mut(craft)
        && v.keeper == Keeper::Story
    {
        v.keeper = whose;
    }
}

/// Sets an act without undoing a fall, a fight or a car door.
fn calm(act: &mut Act, to: Act) {
    if matches!(*act, Act::Move | Act::Talk | Act::CallPhone | Act::Cower | Act::HandsUp) && *act != to {
        *act = to;
    }
}

/// Seconds of threats before the first blow at a friend of the player, and from each blow to the next.
const WORDS: f64 = 5.0;

/// Whether one of those who stand before a friend strikes now. When nobody stood there for a while it begins with words again.
pub fn takes_turn(blow_at: &mut f64, now: f64) -> bool {
    let over = now - *blow_at;
    if over >= 0.0 {
        *blow_at = now + WORDS;
    }
    (0.0..WORDS).contains(&over)
}

/// How well somebody shoots at a friend who stands still. With one shot every [`WORDS`] a pistol across the street would need four
/// minutes otherwise, and a player who does nothing would hardly ever lose the friend. Whoever comes nearer hits as it is.
pub fn aimed(reach: f32, skill: f32) -> f32 {
    if reach > 12.0 { 1.0 } else { skill }
}

/// How often somebody looks whether they can go straight there by now.
const LOOK_SECONDS: f64 = 1.5;
/// On an airfield or a big yard the nearest pavement is farther off than this, and nobody goes there first.
const OPEN: f32 = 12.0;

/// How far the nearest pavement is.
fn astray(map: &Map, p: Vec2) -> f32 {
    map.pavement(p).map_or(f32::INFINITY, |n| n.0.distance(p))
}
/// Near by or in the open, with nothing in between.
fn free_line(st: &Stage, map: &Map, from: Vec2, to: Vec2) -> bool {
    (from.distance(to) < 16.0 || astray(map, from).min(astray(map, to)) > OPEN) && st.leads(from, to)
}

impl Extra {
    fn new(entity: Entity, job: Job, id: &str, car: bool, yaw: f32, now: f64) -> Extra {
        Extra {
            entity,
            job,
            id: id.into(),
            car,
            boat: false,
            borrowed: None,
            lent: None,
            since: now,
            there: false,
            leaving: None,
            taken: None,
            gripped: None,
            asked: -10.0,
            weapon: None,
            seat: None,
            yaw,
            alarmed: false,
            fleeing: false,
            harmed: false,
            leg: 0,
            pause: 0.0,
            saved: 0,
            path: Vec::new(),
            path_to: Vec2::INFINITY,
            looked: now,
            stood: 0.0,
            side: 1.0,
            driver: Driver::default(),
            drive_to: Vec2::INFINITY,
            lane: None,
            limit: 11.2,
            hunt: Hunt::default(),
            rushes: false,
        }
    }

    fn go_back(&self, st: &mut Stage) {
        if let Some(to) = self.lent
            && st.bodies.get(self.entity).is_ok_and(|b| b.5.is_some_and(|o| o.0 == MISSIONS))
        {
            st.release.write(Release { entity: self.entity, to });
        }
    }

    /// Is another player so near that they may be looking? Then where it sits, if it does.
    fn friend_near(&self, st: &Stage) -> Option<Option<Seated>> {
        let (_, body, _, seated, ..) = st.bodies.get(self.entity).ok()?;
        let reach = if self.car { FRIEND_SEES_CAR } else { FRIEND_SEES };
        Turf::friend_within(st.turf.as_deref(), flat(body.at), reach).then(|| seated.copied())
    }

    /// A car of ours that stays in the city: with a driver it joins the traffic with all who sit in it, without one it is left parked.
    fn stay_behind(&self, st: &mut Stage) {
        let Ok(mut vehicle) = st.vehicles.get_mut(self.entity) else { return };
        let driven = vehicle.seats.first().is_some_and(|s| s.is_some());
        vehicle.keeper = if driven { Keeper::Civilian } else { Keeper::Nobody };
        let to = if driven { TRAFFIC } else { CORE };
        for entity in vehicle.seats.iter().flatten().copied().chain([self.entity]) {
            st.release.write(Release { entity, to });
        }
    }

    /// Out of whatever they sit in, after a moment.
    pub fn climb_out(&mut self, st: &mut Stage) {
        self.pause += st.dt();
        if self.pause > 0.6 {
            self.pause = 0.0;
            st.get_out.write(GetOut { who: self.entity, dive: false });
        }
    }

    // ---- on foot ----

    pub fn stand(&mut self, st: &mut Stage, face: f32, act: Act) {
        if let Ok((mut walk, mut now)) = st.limbs.get_mut(self.entity) {
            *walk = Walk { face: Some(face), ..default() };
            calm(&mut now, act);
        }
    }

    /// Walks or runs there over pavements and crossings. True on arrival.
    pub fn go(&mut self, st: &mut Stage, map: &Map, to: Vec2, speed: f32) -> bool {
        let Some(pose) = st.pose(self.entity) else { return false };
        let dt = st.dt();
        if pose.at.distance(to) < 0.8 {
            self.stand(st, self.yaw, Act::Move);
            return true;
        }
        // What stood in the way when it was thought out may be gone: a plane that has moved, a gate that has opened.
        let look = self.path.len() > 1 && st.now() - self.looked > LOOK_SECONDS;
        if look {
            self.looked = st.now();
        }
        if self.path.is_empty() || self.path_to.distance(to) > 2.5 || look && free_line(st, map, pose.at, to) && st.no_step(pose.at, to) {
            self.path = self.way(st, map, pose.at, to);
            (self.path_to, self.looked) = (to, st.now());
        }
        // Whoever they go to has gone on round a doorpost.
        if self.path.len() == 1
            && self.path_to.distance(to) > 0.5
            && pose.at.distance(to) < 4.0
            && st.now() - self.looked > 0.5
            && !(st.leads(pose.at, to) && st.no_step(pose.at, to))
        {
            self.path = self.way(st, map, pose.at, to);
            (self.path_to, self.looked) = (to, st.now());
        }
        if self.path.len() == 1 {
            self.path[0] = to;
        }
        while self.path.len() > 1 && self.path[0].distance(pose.at) < 0.9 {
            self.path.remove(0);
        }
        let mut way = (self.path[0] - pose.at).normalize_or(forward(pose.yaw));
        let speed_now = st.bodies.get(self.entity).map_or(0.0, |b| flat(b.1.velocity).length());
        self.stood = if speed_now < speed * 0.25 { self.stood + dt } else { (self.stood - dt).max(0.0) };
        if self.stood > 0.8 {
            // Something stands in the way: round it, by the other side the next time.
            way = (way * 0.3 + left(way) * self.side).normalize();
            if self.stood > 2.2 {
                (self.stood, self.side) = (0.0, -self.side);
                self.path.clear();
            }
        }
        if let Ok((mut walk, mut act)) = st.limbs.get_mut(self.entity) {
            *walk = Walk { way, speed, ..default() };
            calm(&mut act, Act::Move);
        }
        self.yaw = heading(way);
        false
    }

    /// Straight there when it is near and free, else over the pavements; through the doors at both ends. A body needs more room than
    /// a look: past a doorpost that only the eye gets by one goes round.
    pub(super) fn way(&self, st: &Stage, map: &Map, from: Vec2, to: Vec2) -> Vec<Vec2> {
        // Twice round a shop and its neighbour's.
        const DOORS: f32 = 45.0;
        let floor = st.bodies.get(self.entity).map_or(0.0, |b| b.1.at.y);
        let round = |a: Vec2, b: Vec2, floor: f32| way_round(&st.town.solids, a, floor, b, (a.distance(b) * 3.0 + 12.0).min(DOORS));
        let off = from.distance(to);
        let free = free_line(st, map, from, to);
        if free && st.no_step(from, to) {
            return vec![to];
        }
        let (a, b) = (astray(map, from), astray(map, to));
        let direct = off < 16.0 || a.min(b) > OPEN;
        if direct
            && off < DOORS
            && let Some(way) = round(from, to, floor)
        {
            return way;
        }
        if free {
            return vec![to];
        }
        // A plane the player sat down in a moment ago still stands there as a wall of the city.
        if direct && off < a + b {
            return vec![to];
        }
        let (Some(mut way), Some(here), Some(there)) = (map.walk(from, to), map.pavement(from), map.pavement(to)) else {
            return vec![to];
        };
        let fits = |a: Vec2, b: Vec2| st.leads(a, b) && st.no_step(a, b);
        if !fits(from, way[0]) {
            if way.len() == 1 {
                way.insert(0, there.0);
            }
            way.splice(..0, round(from, here.0, floor).unwrap_or_default());
        }
        if let [.., last, end] = way[..]
            && !fits(last, end)
            && let Some(inside) = round(last, end, st.ground(last).y)
        {
            way.pop();
            way.extend(inside);
        }
        way
    }

    /// Runs from somebody, along the way with the most free space.
    pub fn flee(&mut self, st: &mut Stage, from: Vec2, speed: f32) {
        let Some(pose) = st.pose(self.entity) else { return };
        self.fleeing = true;
        let away = (pose.at - from).normalize_or(forward(pose.yaw));
        let eye = st.ground(pose.at) + Vec3::Y * 1.1;
        let score = |turned: f32| {
            let way = forward(heading(away) + turned);
            let free = st.town.solids.sweep(eye, Vec3::new(way.x, 0.0, way.y), 14.0, 0.35);
            // Rather go on than turn about.
            free / 14.0 + 0.6 * turned.cos() + 0.35 * way.dot(forward(pose.yaw))
        };
        let best = (0..12).map(|n| n as f32 * std::f32::consts::TAU / 12.0).max_by(|a, b| score(*a).total_cmp(&score(*b)));
        let way = forward(heading(away) + best.unwrap_or(0.0));
        if let Ok((mut walk, mut act)) = st.limbs.get_mut(self.entity) {
            *walk = Walk { way, speed, ..default() };
            calm(&mut act, Act::Move);
        }
    }

    /// Goes for somebody whom the player keeps from harm. Friends fall as easily as anybody, so all who come for them share one blow
    /// at a time, and the player has the time to step in between.
    pub fn threaten(&mut self, st: &mut Stage, map: &Map, friend: Entity, reach: f32, skill: f32, blow_at: &mut f64) {
        let (Some(me), Some(at)) = (st.at(self.entity), st.at(friend)) else { return };
        if me.distance(at) >= reach || (reach >= 3.0 && !st.clear(me, at)) || takes_turn(blow_at, st.now()) {
            self.fight(st, map, friend, reach, aimed(reach, skill));
        } else {
            self.stand(st, heading(at - me), Act::Move);
        }
    }

    /// Goes for somebody: near enough for the weapon, then at them.
    pub fn fight(&mut self, st: &mut Stage, map: &Map, target: Entity, reach: f32, skill: f32) {
        let (Some(me), Some(at)) = (st.at(self.entity), st.at(target)) else { return };
        let off = me.distance(at);
        let near = off < reach && (reach < 3.0 || st.clear(me, at));
        if near {
            self.stand(st, heading(at - me), Act::Move);
            if st.now() - self.asked > 0.25 {
                self.asked = st.now();
                let chest = st.bodies.get(target).map_or(st.ground(at), |b| b.1.at) + Vec3::Y * 1.2;
                st.attack.write(Attack { who: self.entity, target: chest, skill });
            }
        } else {
            self.go(st, map, at, if off > reach + 2.0 { 4.2 } else { 2.4 });
        }
    }

    // ---- driving ----

    fn feet(&self, st: &mut Stage, feet: Feet) {
        if let Ok(mut pedals) = st.pedals.get_mut(self.entity) {
            *pedals = Pedals { drive: feet.drive, steer: feet.steer, handbrake: feet.handbrake };
        }
    }
    pub fn brake(&self, st: &mut Stage) {
        let speed = st.pose(self.entity).map_or(0.0, |p| p.speed);
        self.feet(st, Feet { drive: if speed > 0.5 { -1.0 } else { 0.0 }, steer: 0.0, handbrake: true });
    }

    /// Whether one of ours sits at the wheel.
    pub fn has_driver(&self, st: &Stage, who: Entity) -> bool {
        st.vehicles.get(self.entity).is_ok_and(|v| v.seats[0] == Some(who)) && !st.is_dead(who)
    }

    /// Follows a line that is already set. True when it stands at the end.
    pub fn follow(&mut self, st: &mut Stage, pace: f32, stop: bool) -> bool {
        let Some(pose) = st.pose(self.entity) else { return false };
        let (mut gap, block) = st.gap(self.entity, pose, &self.driver);
        let (half, long) = st.bodies.get(self.entity).map_or((0.9, 2.2), |b| (b.1.half.x, b.1.half.z));
        let lines: &[StopLine] = if self.rushes { &[] } else { &st.lines.0 };
        if let Some(free) = self.driver.lights(pose, long, lines) {
            gap = gap.min(free);
        }
        let round = self.driver.round(pose, half, gap, block, st.dt());
        let feet = round.unwrap_or_else(|| self.driver.step(pose, pace, gap, stop, st.dt()));
        self.feet(st, feet);
        stop && self.driver.arrived(pose)
    }

    /// Drives there over the streets, `pace` times the limit, and stops at the kerb when `stop`. True on arrival.
    pub fn drive(&mut self, st: &mut Stage, map: &Map, to: Vec2, pace: f32, stop: bool) -> bool {
        let Some(pose) = st.pose(self.entity) else { return false };
        if self.boat {
            return self.sail(st, to, (pace * 0.7).min(1.0), stop);
        }
        if self.drive_to.distance(to) > 1.0 || self.driver.is_stuck() {
            self.drive_to = to;
            let (Some(a), Some(b)) = (map.nearest_lane(pose.at, Some(pose.yaw)), map.nearest_lane(to, None)) else { return false };
            let mut line = map.road(a, b).unwrap_or_else(|| vec![pose.at, to]);
            self.lane = stop.then_some((b.at, b.way));
            if stop {
                pull_in(&mut line, kerb(b.at, b.way));
            }
            if line.len() < 2 {
                line.insert(0, pose.at);
            }
            self.limit = map.lanes[a.lane].limit;
            self.driver = Driver::new(line);
        }
        if let Some((at, way)) = self.lane
            && self.driver.left(pose.at) < LOOKS
        {
            self.lane = None;
            if st.row_taken(self.entity, kerb(at, way), way) {
                // No place at the kerb: it stops in the lane.
                self.driver.end_at(at);
            }
        }
        self.follow(st, self.limit * pace, stop)
    }

    /// Steers a boat straight there; the mission's places leave the way free. True on arrival.
    pub fn sail(&mut self, st: &mut Stage, to: Vec2, pace: f32, stop: bool) -> bool {
        let Some(pose) = st.pose(self.entity) else { return false };
        let turning = turn(self.yaw, pose.yaw) / st.dt().max(1e-3);
        self.yaw = pose.yaw;
        let there = pose.at.distance(to) < 9.0;
        if there && stop {
            self.brake(st);
        } else {
            self.feet(st, sail(pose, turning, to, pace));
        }
        there
    }

    /// A rival's car or boat after the player: by road from afar, straight at them close by. While the player is
    /// [`super::Caught`] it stops as soon as it is close, and it goes on when they are not any more.
    pub fn hunt(&mut self, st: &mut Stage, map: &Map, hero: &Hero) {
        let Some(pose) = st.pose(self.entity) else { return };
        let dt = st.dt();
        self.rushes = true;
        if hero.caught && self.hunt.is_close(hero.off(pose.at)) {
            // Nobody drives on purpose into a scene with officers.
            self.yaw = pose.yaw;
            self.brake(st);
            return;
        }
        if self.boat {
            let turning = turn(self.yaw, pose.yaw) / dt.max(1e-3);
            self.yaw = pose.yaw;
            self.feet(st, sail_after(pose, turning, hero.pose, 0.8));
            return;
        }
        if self.hunt.is_close(hero.off(pose.at)) {
            let (aim, pace) = Hunt::aim(pose, hero.pose);
            let feet = self.driver.at(pose, aim, pace, dt);
            self.feet(st, feet);
            return;
        }
        self.hunt.think -= dt;
        if self.hunt.think <= 0.0 {
            self.hunt.think = HUNT_REPLAN;
            // Only when the player has moved on; a new line forgets where on it the car is.
            if self.drive_to.distance(hero.at()) > 12.0 || self.driver.is_stuck() {
                self.drive_to = Vec2::INFINITY;
            }
        }
        let to = if self.drive_to == Vec2::INFINITY { hero.at() } else { self.drive_to };
        self.drive(st, map, to, HUNT_PACE, false);
    }
    /// The hunt has come to nothing: far off, or stuck out of sight.
    pub fn hunt_failed(&self, st: &Stage, hero: &Hero) -> bool {
        st.pose(self.entity).is_some_and(|p| {
            let off = hero.off(p.at);
            (!self.boat && off > HUNT_GONE) || (self.driver.is_stuck() && off > 45.0)
        })
    }

    /// Rolls on along the line it has, at an ordinary pace, or stands. Where the line ends it goes on along the street: nobody stops
    /// for good in the lane, with the player behind them.
    fn drive_away(&mut self, st: &mut Stage, map: &Map) {
        const SOON: f32 = 40.0;
        const FAR: f32 = 400.0;
        let driven = st.vehicles.get(self.entity).is_ok_and(|v| v.seats[0].is_some_and(|d| !st.is_dead(d)));
        self.rushes = false;
        if driven
            && !self.boat
            && self.driver.line.len() > 1
            && let Some(pose) = st.pose(self.entity)
            && self.driver.left(pose.at) < SOON
            && !map.in_junction(pose.at)
            && let Some(lane) = map.nearest_lane(pose.at, Some(pose.yaw)).filter(|l| l.off < 6.0)
        {
            self.driver = Driver::new(map.onward(lane, FAR));
        }
        if driven && self.driver.line.len() > 1 {
            self.follow(st, 9.0, true);
        } else if driven {
            self.brake(st);
        }
    }

    /// Lets a new order find a new way.
    pub fn forget_way(&mut self) {
        self.drive_to = Vec2::INFINITY;
        self.path.clear();
    }

    pub fn lights(&self, st: &mut Stage, siren: bool, blinker: i8) {
        if let Ok(mut v) = st.vehicles.get_mut(self.entity)
            && (v.siren, v.blinker) != (siren, blinker)
        {
            (v.siren, v.blinker, v.lights) = (siren, blinker, true);
        }
    }
}
