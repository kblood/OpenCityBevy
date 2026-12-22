//! The biologist on the south pontoon, the skipper on the middle one, and the skipper's boat.

use super::{Sealife, US};
use crate::{
    geo::{flat, lift, wrap, yaw_of},
    places::{BERTH, BERTH_YAW, FALK, FALK_YAW, HALM, SEA},
    tasks::{Aboard, Leg},
    wants::Heading,
};
use bevy::prelude::*;
use oc_contract::*;

/// They come when the player is this near, and are gone from there on; the boat is seen from farther.
const COMES: (f32, f32) = (65.0, 95.0);
const BOAT_COMES: (f32, f32) = (170.0, 210.0);
const MODEL: &str = "heron_cruiser";
const PAINT: u32 = 0x2f6f6a;
/// Shots so near make them duck, for so many seconds.
const NEAR_SHOTS: f32 = 30.0;
const AFRAID: f32 = 9.0;

/// Somebody who stands somewhere for a reason.
#[derive(Clone, Copy, Debug)]
pub struct Post {
    pub entity: Option<Entity>,
    at: Vec3,
    yaw: f32,
    seed: u32,
    scared: f32,
    /// At sea.
    pub away: bool,
    /// Not ours any more. Nobody stands there again before the player has been elsewhere, or there would be two of them.
    gone: bool,
}
impl Post {
    pub fn falk() -> Post {
        Post { entity: None, at: FALK, yaw: FALK_YAW, seed: 0x0FA1_4001, scared: 0.0, away: false, gone: false }
    }
    pub fn halm() -> Post {
        Post { entity: None, at: HALM, yaw: 0.0, seed: 0x0FA1_4002, scared: 0.0, away: false, gone: false }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Boat {
    pub entity: Entity,
    /// Until the skipper tries again to get aboard or ashore.
    again: f32,
}

type Folk<'w, 's> = Query<
    'w,
    's,
    (&'static Body, &'static Owner, &'static mut Walk, &'static mut Act, Has<Dead>, Option<&'static Seated>),
    (With<Person>, Without<Player>),
>;

/// Makes them, lets them stand and look, and takes them away when nobody is near.
pub fn keep(
    (clock, view): (Res<Clock>, Res<View>),
    mut sea: ResMut<Sealife>,
    mut folk: Folk,
    me: Query<(Entity, &Body, Option<&Seated>), With<Player>>,
    boats: Query<(&Body, &Vehicle, &Owner), Without<Person>>,
    mut alarms: MessageReader<Alarm>,
    mut commands: Commands,
    (mut person, mut car): (MessageWriter<MakePerson>, MessageWriter<MakeCar>),
    (mut get_in, mut get_out, mut release, mut teleport): (
        MessageWriter<GetIn>,
        MessageWriter<GetOut>,
        MessageWriter<Release>,
        MessageWriter<Teleport>,
    ),
) {
    let sea = &mut *sea;
    let dt = clock.dt;
    let player = me.single().ok();
    let eye = view.eye;
    let shots: Vec<Vec3> = alarms.read().filter(|a| matches!(a.kind, AlarmKind::Gunshot | AlarmKind::Blast)).map(|a| a.at).collect();
    let at_sea = sea.tasks.trip.leg != Leg::Ashore;

    for (post, stays) in [(&mut sea.falk, false), (&mut sea.halm, at_sea)] {
        let far = eye.distance(post.at);
        let Some(entity) = post.entity else {
            post.gone &= far <= COMES.1;
            if far < COMES.0 && !post.gone {
                let entity = commands.spawn_empty().id();
                person.write(MakePerson { entity, owner: US, role: Role::Shopkeeper, seed: post.seed, at: post.at, yaw: post.yaw });
                (post.entity, post.scared, post.away) = (Some(entity), 0.0, false);
            }
            continue;
        };
        let Ok((body, owner, mut walk, mut act, dead, seated)) = folk.get_mut(entity) else {
            // Just asked for, or gone for a reason of somebody else's.
            if far > COMES.1 {
                commands.entity(entity).try_despawn();
                post.entity = None;
            }
            continue;
        };
        post.away = seated.is_some();
        if owner.0 != US {
            (post.entity, post.gone) = (None, true);
            continue;
        }
        // Nor do they vanish from the water beside the player.
        if far.min(eye.distance(body.at)) > COMES.1 && !stays && !post.away {
            commands.entity(entity).try_despawn();
            post.entity = None;
            continue;
        }
        if dead || post.away {
            continue;
        }
        post.scared -= dt;
        if shots.iter().any(|s| s.distance(body.at) < NEAR_SHOTS) {
            post.scared = AFRAID;
        }
        let afraid = post.scared > 0.0;
        let free = matches!(*act, Act::Move | Act::Cower);
        if free {
            act.set_if_neq(if afraid { Act::Cower } else { Act::Move });
        }
        let to = flat(post.at - body.at);
        let guest = player.map(|p| flat(p.1.at - body.at)).filter(|d| d.length() < 5.0);
        *walk = if afraid || !free {
            Walk::default()
        } else if to.length() > 0.5 {
            Walk { way: to.normalize_or_zero(), speed: 1.4, face: None, jump: false }
        } else {
            Walk { face: Some(guest.map_or(post.yaw, yaw_of)), ..default() }
        };
    }

    // The boat, and the trip with it.
    let far = flat(eye).distance(BERTH);
    sea.tasks.ready = false;
    let Some(boat) = &mut sea.boat else {
        sea.tasks.trip.leg = Leg::Ashore;
        sea.boat_gone &= far <= BOAT_COMES.1;
        // The stolen one may have been brought back.
        if far < BOAT_COMES.0 && !sea.boat_gone && boats.iter().all(|b| flat(b.0.at).distance(BERTH) > 8.0) {
            let entity = commands.spawn_empty().id();
            let (model, at) = (MODEL.to_string(), lift(BERTH, SEA));
            car.write(MakeCar {
                entity,
                owner: US,
                model,
                paint: PAINT,
                keeper: Keeper::Civilian,
                at,
                yaw: BERTH_YAW,
                motion: Motion::Still,
            });
            sea.boat = Some(Boat { entity, again: 0.0 });
        }
        return;
    };
    let Ok((body, vehicle, owner)) = boats.get(boat.entity) else {
        if far > BOAT_COMES.1 {
            commands.entity(boat.entity).try_despawn();
            sea.boat = None;
        }
        return;
    };
    let sits = |who: Option<Entity>| who.is_some() && vehicle.seats.contains(&who);
    let me = player.map(|p| p.0);
    let robbed = me.is_some() && vehicle.seats[0] == me || owner.0 != US;
    // The dead stay in their seat, but they steer nothing.
    let fit = sea.halm.entity.is_some_and(|h| folk.get(h).is_ok_and(|f| !f.4));
    let helm = sea.halm.entity.filter(|h| vehicle.seats[0] == Some(*h));
    let skipper = helm.filter(|_| fit);
    let speed = flat(body.velocity).length();
    let now = Aboard { boat: flat(body.at), speed, skipper: skipper.is_some(), player: sits(me), robbed, fit };
    let steer = sea.tasks.sail(&now, &sea.life, dt, &mut sea.told);
    match steer {
        Some(steer) => _ = commands.entity(boat.entity).try_insert(Heading(steer)),
        None => _ = commands.entity(boat.entity).try_remove::<Heading>(),
    }
    if robbed {
        // Theirs now; and whoever lost it stays in the water without us.
        if owner.0 == US {
            release.write(Release { entity: boat.entity, to: "core" });
        }
        if let Some(h) = sea.halm.entity.filter(|_| sea.halm.away || at_sea) {
            release.write(Release { entity: h, to: "core" });
            (sea.halm.entity, sea.halm.gone) = (None, true);
        }
        (sea.boat, sea.boat_gone) = (None, true);
        return;
    }
    let near_home = flat(body.at).distance(BERTH) < 9.0;
    let afloat = vehicle.shape > 0.0 && body.at.y > SEA - 1.5;
    let lies = flat(body.at).distance(BERTH) < 1.5 && wrap(body.yaw - BERTH_YAW).abs() < 0.5;
    if sea.tasks.trip.leg == Leg::Ashore && afloat && near_home && vehicle.seats == [None; 4] {
        let to = BERTH - flat(eye);
        if lies {
            sea.tasks.ready = true;
        } else if to.length() > 100.0 || to.normalize_or_zero().dot(flat(view.forward)) < 0.2 {
            // It came in bow first. She turns it round while nobody looks.
            teleport.write(Teleport { who: boat.entity, at: lift(BERTH, SEA), yaw: BERTH_YAW });
        }
    }
    boat.again -= dt;
    if boat.again < 0.0
        && let Some(halm) = sea.halm.entity
    {
        boat.again = 1.0;
        if matches!(sea.tasks.trip.leg, Leg::Boarding(_)) && skipper.is_none() {
            get_in.write(GetIn { who: halm, car: boat.entity, seat: 0, force: false });
        } else if sea.tasks.trip.leg == Leg::Ashore && skipper.is_some() && near_home {
            get_out.write(GetOut { who: halm, dive: false });
        }
    }
    // Out there for good, or not at its place: with nobody aboard and nobody near, the next one is a new one.
    if sea.tasks.trip.leg == Leg::Ashore && !sits(me) && eye.distance(body.at) > BOAT_COMES.1 {
        if helm.is_some()
            && let Some(halm) = sea.halm.entity.take()
        {
            commands.entity(halm).try_despawn();
            sea.halm.away = false;
        }
        commands.entity(boat.entity).try_despawn();
        sea.boat = None;
    }
}
