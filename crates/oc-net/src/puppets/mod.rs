//! The others' people and vehicles. A mirror that arrives (kept by another player, without `SeenBy`) gets an entity in the game, made
//! with the usual `MakePerson` and `MakeCar`, `Owner("net")`, drawn a moment behind its keeper and evenly. When the mirror goes, the
//! puppet goes. What the figures, sounds and drawing do with it is what they do with everybody.
//!
//! Solid: local walkers go round a `Guided` person and are pushed out of any car, a local car stops against a guided one, and traffic
//! brakes for whatever it does not drive itself (`src/sim.rs`, `oc-traffic`). A hard hit frees a car for one frame; it slides back.

mod motion;
mod people;
#[cfg(test)]
mod tests;
mod vehicles;

pub use motion::{Play, Pose, Shift, Skew, Track};

use crate::{
    protocol::{Kept, NetId, Place, SeenBy, ShownPerson, ShownVehicle},
    seam::{self, Side},
};
use bevy::{ecs::system::SystemParam, prelude::*};
use oc_contract::*;
use std::collections::HashMap;

/// Our name in [`Owner`].
pub const NET: &str = "net";

/// Which entity of this game stands for which number, both ways. One table for the whole crate.
pub trait Names {
    fn entity(&self, id: NetId) -> Option<Entity>;
    fn bind(&mut self, id: NetId, entity: Entity);
    fn unbind(&mut self, id: NetId);
}

/// The table the puppets use. To share the one of the mirrors, implement [`Names`] for it and name it here.
pub type Book = Ledger;

#[derive(Resource, Default)]
pub struct Ledger(HashMap<NetId, Entity>);
impl Names for Ledger {
    fn entity(&self, id: NetId) -> Option<Entity> {
        self.0.get(&id).copied()
    }
    fn bind(&mut self, id: NetId, entity: Entity) {
        self.0.retain(|_, e| *e != entity);
        self.0.insert(id, entity);
    }
    fn unbind(&mut self, id: NetId) {
        self.0.remove(&id);
    }
}

/// On a person or vehicle that another player keeps. To take it over, show a mirror of your own with the same number (or set its
/// `Kept` to this machine) and take theirs away: the entity then stays.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Puppet {
    pub id: NetId,
}

/// On a friend's person, for the name over the head.
#[derive(Component, Clone, Debug, PartialEq, Eq)]
pub struct FriendName {
    pub player: u8,
    pub name: String,
}

/// How a puppet follows its keeper.
#[derive(Component)]
struct Follow {
    mirror: Entity,
    keeper: u8,
    track: Track,
    play: Play,
    shift: Shift,
    /// Where we put it last frame; none while the game moves it itself.
    drawn: Option<Vec3>,
    /// Just made: it is put on its place without a slide.
    fresh: bool,
}

/// The clock of each keeper.
#[derive(Resource, Default)]
struct Clocks(HashMap<u8, Skew>);

type Mirror =
    (Entity, &'static NetId, &'static Kept, Ref<'static, Place>, Option<&'static ShownPerson>, Option<&'static ShownVehicle>, Has<SeenBy>);
fn me(side: Side) -> Option<u8> {
    match side {
        Side::Alone => None,
        Side::Host => Some(0),
        Side::Guest(n) => Some(n),
    }
}

/// A mirror somebody else keeps, as it arrived here.
fn theirs(kept: Kept, ours: bool, side: Side) -> bool {
    !ours && me(side).is_some_and(|n| n != kept.0)
}

/// Out of the picture and a little beside it, or so far that nobody can tell.
fn unseen(at: Vec3, view: Option<&View>) -> bool {
    view.is_some_and(|view| {
        let to = at + Vec3::Y - view.eye;
        let away = to.length();
        away > 200.0 || to.dot(view.forward) < 0.35 * away - 2.0
    })
}

#[derive(SystemParam)]
struct Makes<'w> {
    person: MessageWriter<'w, MakePerson>,
    car: MessageWriter<'w, MakeCar>,
    release: MessageWriter<'w, Release>,
}

/// New places go to their puppets, and whoever has no puppet yet gets one: vehicles first, so that people have somewhere to sit.
fn arrive(
    mut commands: Commands,
    side: Res<Side>,
    time: Res<Time<Real>>,
    mut clocks: ResMut<Clocks>,
    mut book: ResMut<Book>,
    mirrors: Query<Mirror>,
    mut puppets: Query<Option<(&Puppet, &mut Follow)>>,
    bodies: Query<&Body, With<Vehicle>>,
    mut makes: Makes,
) {
    let now = time.elapsed_secs_f64();
    let mut new = Vec::new();
    for (mirror, &id, &kept, place, person, vehicle, ours) in &mirrors {
        if !theirs(kept, ours, *side) || person.is_none() && vehicle.is_none() {
            continue;
        }
        if place.is_changed() {
            clocks.0.entry(kept.0).or_default().arrived(now, place.when);
        }
        match book.entity(id).map(|e| (e, puppets.get_mut(e))) {
            Some((_, Ok(Some((_, mut follow))))) => {
                (follow.mirror, follow.keeper) = (mirror, kept.0);
                if place.is_changed() {
                    let f = &mut *follow;
                    let before = f.play.0.and_then(|t| f.track.at(t));
                    f.track.push(*place);
                    let after = f.play.0.and_then(|t| f.track.at(t));
                    if let (Some(a), Some(b)) = (before, after) {
                        f.shift.add(a.at - b.at, motion::wrap(a.yaw - b.yaw));
                    }
                }
            }
            // It was ours until now: whoever had it lets go, and it is a puppet from here.
            Some((entity, Ok(None))) => {
                commands.entity(entity).try_insert((Puppet { id }, follow(mirror, kept.0, *place)));
                makes.release.write(Release { entity, to: NET });
            }
            known => {
                // Gone: somebody despawned it. Make it again.
                if known.is_some() {
                    book.unbind(id);
                }
                new.push((vehicle.is_none(), id, mirror, kept, *place, person, vehicle));
            }
        }
    }
    new.sort_by_key(|n| (n.0, n.1));
    for (_, id, mirror, kept, place, person, vehicle) in new {
        let mut at = place.at;
        if let Some((car, _)) = person.and_then(|p| p.seat) {
            // Whoever sits in a car that is not here yet waits, unseen.
            let Some(body) = book.entity(car).and_then(|e| bodies.get(e).ok()) else { continue };
            at = body.at;
        }
        let entity = commands.spawn((Puppet { id }, follow(mirror, kept.0, place))).id();
        book.bind(id, entity);
        if let Some(v) = vehicle {
            let (model, paint, keeper) = (v.model.clone(), v.paint, v.keeper);
            makes.car.write(MakeCar { entity, owner: NET, model, paint, keeper, at, yaw: place.yaw, motion: Motion::Guided });
        } else if let Some(p) = person {
            makes.person.write(MakePerson { entity, owner: NET, role: p.role, seed: p.seed, at, yaw: place.yaw });
        }
    }
}

fn follow(mirror: Entity, keeper: u8, place: Place) -> Follow {
    let mut track = Track::default();
    track.push(place);
    Follow { mirror, keeper, track, play: Play::default(), shift: Shift::default(), drawn: None, fresh: true }
}

/// The puppets whose mirrors are gone go too. What this machine has taken over stays, and so does a car with the own player in it.
fn retire(
    mut commands: Commands,
    side: Res<Side>,
    mut book: ResMut<Book>,
    mirrors: Query<Mirror>,
    puppets: Query<(Entity, &Puppet, &Follow, Option<&Vehicle>, Option<&Person>)>,
    players: Query<(), With<Player>>,
    mut release: MessageWriter<Release>,
) {
    for (entity, puppet, follow, vehicle, person) in &puppets {
        let still = mirrors.get(follow.mirror).is_ok_and(|m| *m.1 == puppet.id && theirs(*m.2, m.6, *side));
        if still {
            continue;
        }
        let taken = *side != Side::Alone && mirrors.iter().any(|m| *m.1 == puppet.id && !theirs(*m.2, m.6, *side));
        let ridden = vehicle.is_some_and(|v| v.seats.iter().flatten().any(|&who| players.contains(who)));
        if taken || ridden {
            let street = person.is_some_and(|p| matches!(p.role, Role::Civilian | Role::Criminal));
            commands.entity(entity).try_remove::<(Puppet, Follow, FriendName)>().try_insert(Motion::Free);
            release.write(Release { entity, to: if street { "people" } else { "core" } });
            if !taken {
                book.unbind(puppet.id);
            }
        } else {
            commands.entity(entity).try_despawn();
            book.unbind(puppet.id);
        }
    }
}

/// A puppet somebody else has removed its mark from is nobody's puppet any more.
fn disown(mut commands: Commands, orphans: Query<Entity, (With<Follow>, Without<Puppet>)>) {
    for e in &orphans {
        commands.entity(e).try_remove::<(Follow, FriendName)>();
    }
}

type Guided = (
    &'static mut Follow,
    &'static mut Body,
    &'static mut Motion,
    Option<&'static Seated>,
    Option<&'static Owner>,
    Option<&'static people::Ways>,
    Has<Vehicle>,
);

/// Where every puppet is drawn this frame.
fn guide(time: Res<Time<Real>>, view: Option<Res<View>>, mut clocks: ResMut<Clocks>, mut puppets: Query<Guided, With<Puppet>>) {
    let (now, dt) = (time.elapsed_secs_f64(), time.delta_secs_f64());
    clocks.0.values_mut().for_each(|c| c.settle(now));
    for (mut follow, mut body, mut motion, seated, owner, ways, vehicle) in &mut puppets {
        let f = &mut *follow;
        let Some(skew) = clocks.0.get(&f.keeper) else { continue };
        let target = now - skew.offset - skew.behind(f.track.interval());
        let when = f.play.step(target, dt);
        // In a seat, on the way in or out, knocked down here, or taken by somebody here: the game moves it.
        let ours = seated.is_none() && ways.is_none_or(|w| w.led()) && !(vehicle && owner.is_some_and(|o| o.0 != NET));
        let Some(pose) = f.track.at(when).filter(|_| ours) else {
            (f.drawn, f.fresh, f.shift) = (None, false, Shift::default());
            continue;
        };
        if !std::mem::take(&mut f.fresh) {
            match f.drawn {
                // Somebody here pushed it.
                Some(was) if was.distance_squared(body.at) > 1e-4 => f.shift.add(body.at - was, 0.0),
                Some(_) => {}
                // It comes back to us from the game.
                None => f.shift.add(body.at - pose.at, motion::wrap(body.yaw - pose.yaw)),
            }
        }
        f.shift.step(dt as f32);
        if f.shift.at.length() > motion::JUMP || unseen(body.at, view.as_deref()) && unseen(pose.at, view.as_deref()) {
            f.shift = Shift::default();
        }
        let at = pose.at + f.shift.at;
        (body.at, body.yaw, body.velocity) = (at, motion::wrap(pose.yaw + f.shift.yaw), pose.velocity);
        f.drawn = Some(at);
        motion.set_if_neq(Motion::Guided);
    }
}

pub struct PuppetsPlugin;

impl Plugin for PuppetsPlugin {
    fn build(&self, app: &mut App) {
        seam::add(app);
        app.init_resource::<Book>().init_resource::<Clocks>().init_resource::<Clock>().init_resource::<people::Weapons>();
        app.add_message::<MakePerson>().add_message::<MakeCar>().add_message::<Release>();
        app.add_message::<GetIn>().add_message::<GetOut>().add_message::<Teleport>();
        // With `Side::Alone` and no puppet left, nothing of this runs.
        let playing = |side: Res<Side>, puppets: Query<(), With<Follow>>| *side != Side::Alone || !puppets.is_empty();
        app.add_systems(Update, ((disown, arrive, retire).chain().after(Phase::Input).before(Phase::Think),).run_if(playing));
        app.add_systems(Update, (vehicles::dress, people::dress, people::act).chain().in_set(Phase::Think).run_if(playing));
        app.add_systems(Update, guide.in_set(Phase::Move).run_if(playing));
    }
}
