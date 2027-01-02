//! The others' people and vehicles. A mirror that arrives (kept by another player, without `SeenBy`) gets an entity in the game, made
//! with the usual `MakePerson` and `MakeCar`, `Owner("net")`, drawn a moment behind its keeper and evenly. When the mirror goes, the
//! puppet goes. What the figures, sounds and drawing do with it is what they do with everybody.
//!
//! Solid: local walkers go round a `Guided` person and are pushed out of any car, a local car stops against a guided one, and traffic
//! brakes for whatever it does not drive itself (`src/sim.rs`, `oc-traffic`). A hard hit frees a car for one frame; it slides back.

pub(crate) mod motion;
mod people;
#[cfg(test)]
mod tests;
mod things;
mod vehicles;

pub use motion::{Play, Pose, Shift, Skew, Track};

use crate::{
    mirrors::{Known, Thing, heir, steered},
    protocol::{Kept, NetId, Place, SeenBy, ShownPerson, ShownThing, ShownVehicle},
    seam::{self, Friends, Numbered, Side},
};
use bevy::{
    ecs::{entity::EntityHashMap, system::SystemParam},
    prelude::*,
};
use oc_contract::*;
use std::collections::HashMap;

pub use crate::mirrors::NET;

/// So long a puppet whose mirror is gone is kept: it may be changing hands.
const GONE: f64 = 1.0;

/// On a person or vehicle that another player keeps. When its [`Owner`] is no longer [`NET`] it has been taken over here: it is not
/// touched any more, and stays when their mirror goes.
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

/// It has been taken over here: from this moment it is no puppet. The old keeper's mirror is still here for a little while, and a
/// puppet that followed it on would be taken back from whoever looks after it now, and go with it.
pub(crate) fn let_be(entity: &mut EntityWorldMut) {
    entity.remove::<(Puppet, Follow, FriendName)>();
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
    /// Real time at which the mirror was found gone.
    gone: Option<f64>,
}

/// The clock of each keeper.
#[derive(Resource, Default)]
struct Clocks(HashMap<u8, Skew>);

type Mirror = (
    Entity,
    &'static NetId,
    &'static Kept,
    Ref<'static, Place>,
    Option<&'static ShownPerson>,
    Option<&'static ShownVehicle>,
    Has<SeenBy>,
    Option<&'static ShownThing>,
);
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
pub(crate) fn unseen(at: Vec3, view: Option<&View>) -> bool {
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
}

/// New places go to their puppets, and whoever has no puppet yet gets one: vehicles first, so that people have somewhere to sit.
fn arrive(
    mut commands: Commands,
    side: Res<Side>,
    time: Res<Time<Real>>,
    mut clocks: ResMut<Clocks>,
    mut known: ResMut<Known>,
    mirrors: Query<Mirror>,
    mut puppets: Query<(Option<&mut Follow>, Option<&Owner>)>,
    friends: Res<Friends>,
    bodies: Query<&Body, With<Vehicle>>,
    mut makes: Makes,
) {
    let now = time.elapsed_secs_f64();
    // Somebody who joins later under the same number has a clock of their own.
    if !friends.0.is_empty() {
        clocks.0.retain(|k, _| friends.0.iter().any(|f| f.number == *k));
    }
    // Who has been taken onto a thing is part of it now: they are no longer drawn as a person, even if their mirror is still here.
    let taken = things::taken(mirrors.iter().filter(|m| theirs(*m.2, m.6, *side)).filter_map(|m| m.7));
    for &id in &taken {
        if let Some(who) = known.entity(id).filter(|&e| puppets.get(e).is_ok_and(|p| p.0.is_some() && p.1.is_none_or(|o| o.0 == NET))) {
            commands.entity(who).try_despawn();
            known.forget(who);
        }
    }
    let mut new = Vec::new();
    for (mirror, &id, &kept, place, person, vehicle, ours, thing) in &mirrors {
        if !theirs(kept, ours, *side) || person.is_none() && vehicle.is_none() && thing.is_none() || taken.contains(&id) {
            continue;
        }
        if place.is_changed() {
            clocks.0.entry(kept.0).or_default().arrived(now, place.when);
        }
        match known.entity(id).map(|e| (e, puppets.get_mut(e))) {
            Some((_, Ok((Some(mut follow), _)))) => {
                let f = &mut *follow;
                // While it changes hands the old keeper's mirror and the new one's may both be here: the newer one counts.
                let other = f.mirror != mirror;
                if other && !place.is_added() && mirrors.get(f.mirror).is_ok_and(|m| *m.1 == id && theirs(*m.2, m.6, *side)) {
                    continue;
                }
                f.mirror = mirror;
                if f.keeper != kept.0 {
                    // Another clock: the old places say nothing about it.
                    (f.keeper, f.track, f.play, f.drawn) = (kept.0, Track::default(), Play::default(), None);
                    f.track.push(*place);
                } else if place.is_changed() {
                    let before = f.play.0.and_then(|t| f.track.at(t));
                    f.track.push(*place);
                    let after = f.play.0.and_then(|t| f.track.at(t));
                    if let (Some(a), Some(b)) = (before, after) {
                        f.shift.add(a.at - b.at, motion::wrap(a.yaw - b.yaw));
                    }
                }
            }
            // Ours until it was given away. One that is not `net` is still ours, and is left alone.
            Some((entity, Ok((None, owner)))) => {
                if owner.is_some_and(|o| o.0 == NET) {
                    commands.entity(entity).try_insert((Puppet { id }, Numbered(id), follow(mirror, kept.0, *place)));
                    if thing.is_some() {
                        commands.entity(entity).try_insert_if_new(things::body(place.at, place.yaw));
                    }
                }
            }
            gone => {
                // Somebody despawned it. Make it again.
                if let Some((entity, _)) = gone {
                    known.forget(entity);
                }
                let rank = u8::from(vehicle.is_none()) + u8::from(thing.is_some());
                new.push((rank, id, mirror, kept, *place, person, vehicle, thing));
            }
        }
    }
    new.sort_by_key(|n| (n.0, n.1));
    for (_, id, mirror, kept, place, person, vehicle, thing) in new {
        if known.entity(id).is_some() {
            continue;
        }
        let mut at = place.at;
        if let Some((car, _)) = person.and_then(|p| p.seat) {
            // Whoever sits in a car that is not here yet waits, unseen.
            let Some(body) = known.entity(car).and_then(|e| bodies.get(e).ok()) else { continue };
            at = body.at;
        }
        let entity = commands.spawn((Puppet { id }, Numbered(id), follow(mirror, kept.0, place))).id();
        known.enter(id, entity);
        if let Some(v) = vehicle {
            let (model, paint, keeper) = (v.model.clone(), v.paint, v.keeper);
            makes.car.write(MakeCar { entity, owner: NET, model, paint, keeper, at, yaw: place.yaw, motion: Motion::Guided });
        } else if let Some(p) = person {
            makes.person.write(MakePerson { entity, owner: NET, role: p.role, seed: p.seed, at, yaw: place.yaw });
        } else if thing.is_some() {
            // No `Motion`: the game would draw it at its body, unscaled, over what draws a thing.
            commands.entity(entity).try_insert((things::body(at, place.yaw), Owner(NET)));
        }
    }
}

fn follow(mirror: Entity, keeper: u8, place: Place) -> Follow {
    let mut track = Track::default();
    track.push(place);
    Follow { mirror, keeper, track, play: Play::default(), shift: Shift::default(), drawn: None, fresh: true, gone: None }
}

/// A car that was taken over and is steered on keeps the speed its keeper last told of; the puppet has stood still since.
fn drive_on(commands: &mut Commands, car: Entity, velocity: Vec3) {
    commands.entity(car).entry::<Body>().and_modify(move |mut body| body.velocity = velocity);
}

/// The puppets whose mirrors stay gone go too. What this machine has taken over stays, and so does a car with the own player in it.
fn retire(
    mut commands: Commands,
    side: Res<Side>,
    time: Res<Time<Real>>,
    mut known: ResMut<Known>,
    mirrors: Query<Mirror>,
    mut puppets: Query<(Entity, &Puppet, &mut Follow, Option<&Owner>, Option<&Vehicle>, Option<&Person>, Has<Thing>)>,
    players: Query<(), With<Player>>,
    (friends, view, bodies): (Res<Friends>, Option<Res<View>>, Query<&Body>),
    (mine, seats, cars, who): (Query<&Body, With<Player>>, Query<&Seated>, Query<&Vehicle>, Query<&Person>),
    standing: Query<(Entity, &Body, &Vehicle)>,
    mut release: MessageWriter<Release>,
) {
    let now = time.elapsed_secs_f64();
    for (entity, puppet, mut follow, owner, vehicle, person, thing) in &mut puppets {
        if mirrors.get(follow.mirror).is_ok_and(|m| *m.1 == puppet.id && theirs(*m.2, m.6, *side)) {
            follow.gone = None;
            continue;
        }
        let playing = *side != Side::Alone;
        let net = owner.is_none_or(|o| o.0 == NET);
        let taken = playing && (!net || mirrors.iter().any(|m| *m.1 == puppet.id && !theirs(*m.2, m.6, *side)));
        let ridden = vehicle.is_some_and(|v| v.seats.iter().flatten().any(|&who| players.contains(who)));
        if taken || ridden {
            commands.entity(entity).try_remove::<(Puppet, Follow, FriendName)>();
            if net {
                let street = person.is_some_and(|p| matches!(p.role, Role::Civilian | Role::Criminal));
                if !thing {
                    commands.entity(entity).try_insert(Motion::Free);
                }
                let to = if street { "people" } else { "core" };
                if vehicle.is_some_and(|v| steered(to, v.seats[0].is_some_and(|d| players.contains(d)))) {
                    drive_on(&mut commands, entity, follow.track.last_velocity());
                }
                release.write(Release { entity, to });
            }
            if !taken {
                commands.entity(entity).try_remove::<Numbered>();
                known.forget(entity);
            }
        } else if !playing || now - *follow.gone.get_or_insert(now) >= GONE {
            // What a friend who has gone kept, or all of the host's when the game with friends is over: this machine takes over
            // what is near it, as far as it would have been told of it, if nobody else who stays is nearer. The friend goes.
            let left = playing && !friends.0.iter().any(|f| f.number == follow.keeper);
            let friend = person.is_some_and(|p| p.role == Role::Player);
            let reach = if vehicle.is_some() { 350.0 } else { 230.0 };
            let here = mine.single().ok().zip(bodies.get(entity).ok()).map(|(me, b)| (me.at.distance(b.at), b.at));
            let nearest = |(d, at): (f32, Vec3)| {
                let others = friends.0.iter().filter(|f| Some(f.number) != self::me(*side));
                !playing || others.into_iter().all(|f| f.at.distance(at) >= d)
            };
            // A thing is nobody's to go on with: it stays as long as somebody looks, as below.
            if (left || !playing) && !friend && !thing && here.is_some_and(|h| h.0 < reach && nearest(h)) {
                let seated = seats.get(entity).ok().filter(|_| person.is_some());
                let car = seated.map_or(vehicle, |s| cars.get(s.car).ok());
                // A friend at the wheel is no driver of the city's: with them gone the car has nobody.
                let driven =
                    car.filter(|v| v.seats[0].is_some_and(|d| !who.get(d).is_ok_and(|p| p.role == Role::Player))).map(|v| v.keeper);
                commands.entity(entity).try_remove::<(Puppet, Follow, FriendName)>();
                commands.entity(entity).try_insert(Owner("core"));
                if seated.is_none() {
                    commands.entity(entity).try_insert(Motion::Free);
                }
                let to = heir(person.map(|p| p.role), seated.map(|s| s.seat), driven);
                if person.is_none() && steered(to, false) {
                    drive_on(&mut commands, entity, follow.track.last_velocity());
                }
                release.write(Release { entity, to });
                if !playing {
                    commands.entity(entity).try_remove::<Numbered>();
                    known.forget(entity);
                }
                continue;
            }
            if left && !friend && view.is_some() && bodies.get(entity).is_ok_and(|b| !unseen(b.at, view.as_deref())) {
                commands.entity(entity).try_remove::<FriendName>();
                continue;
            }
            if !thing
                && let Some(body) = bodies.get(entity).ok()
                && let Some(view) = view.as_deref()
                && !unseen(body.at, Some(view))
                && body.at.distance(view.eye) < 100.0
            {
                let why = if playing { "its keeper no longer sends it" } else { "no longer together" };
                // One of two copies of a parked car going leaves the other in its place: nothing is seen to go.
                let twin = vehicle.is_some_and(|v| {
                    standing.iter().any(|o| o.0 != entity && o.2.model == v.model && o.2.paint == v.paint && o.1.at.distance(body.at) < 0.5)
                });
                let why = if twin { "one of two in the same spot, the other stays" } else { why };
                let what = person.map(|p| format!("{:?}", p.role)).or_else(|| vehicle.map(|v| v.model.clone()));
                let (what, keeper, far) = (what.unwrap_or_default(), follow.keeper, body.at.distance(view.eye));
                info!("coop: {what} of player {keeper} taken away in sight, {far:.0} m off, at {:.0}: {why}", body.at);
            }
            commands.entity(entity).try_despawn();
            known.forget(entity);
        }
    }
}

/// So long a thing that was given away is kept without its new keeper's mirror.
const UNHEARD: f64 = 3.0;

type Given<'w, 's> = Query<'w, 's, (Entity, &'static Owner), (With<Numbered>, Without<Puppet>)>;

/// What was given away, and whose new keeper says nothing of it to this machine, is too far off for this player to be told of:
/// it goes. Left alone it would stand frozen in the street for ever.
fn forsaken(mut commands: Commands, time: Res<Time<Real>>, mut known: ResMut<Known>, given: Given, mut since: Local<EntityHashMap<f64>>) {
    let now = time.elapsed_secs_f64();
    since.retain(|e, _| given.get(*e).is_ok_and(|g| g.1.0 == NET));
    for (entity, owner) in &given {
        if owner.0 == NET && now - *since.entry(entity).or_insert(now) >= UNHEARD {
            commands.entity(entity).try_despawn();
            known.forget(entity);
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
    Option<&'static mut Motion>,
    Option<&'static Seated>,
    Option<&'static Owner>,
    Option<&'static people::Ways>,
);

/// Where every puppet is drawn this frame.
fn guide(time: Res<Time<Real>>, view: Option<Res<View>>, mut clocks: ResMut<Clocks>, mut puppets: Query<Guided, With<Puppet>>) {
    let (now, dt) = (time.elapsed_secs_f64(), time.delta_secs_f64());
    clocks.0.values_mut().for_each(|c| c.settle(now));
    for (mut follow, mut body, motion, seated, owner, ways) in &mut puppets {
        let f = &mut *follow;
        let Some(skew) = clocks.0.get(&f.keeper) else { continue };
        let target = now - skew.offset - skew.behind(f.track.interval());
        let when = f.play.step(target, dt);
        // In a seat, on the way in or out, knocked down here, or taken by somebody here: the game moves it.
        let ours = seated.is_none() && ways.is_none_or(|w| w.led()) && owner.is_none_or(|o| o.0 == NET);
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
        if let Some(mut motion) = motion {
            motion.set_if_neq(Motion::Guided);
        }
    }
}

pub struct PuppetsPlugin;

impl Plugin for PuppetsPlugin {
    fn build(&self, app: &mut App) {
        seam::add(app);
        app.init_resource::<Known>().init_resource::<Clocks>().init_resource::<Clock>().init_resource::<people::Weapons>();
        app.add_message::<MakePerson>().add_message::<MakeCar>().add_message::<Release>();
        app.add_message::<GetIn>().add_message::<GetOut>().add_message::<Teleport>();
        // With `Side::Alone` and no puppet left, nothing of this runs.
        let playing = |side: Res<Side>, puppets: Query<(), With<Follow>>| *side != Side::Alone || !puppets.is_empty();
        app.add_systems(
            Update,
            ((disown, arrive, retire, forsaken, things::dress).chain().after(Phase::Input).before(Phase::Think),).run_if(playing),
        );
        app.add_systems(Update, (vehicles::dress, people::dress, people::act).chain().in_set(Phase::Think).run_if(playing));
        app.add_systems(Update, (people::overhear, guide).chain().in_set(Phase::Move).run_if(playing));
    }
}
