//! The trapper on the village's deck, and her airboat.

use super::{Gators, US};
use crate::places::{BERTH, MAUD, MAUD_YAW};
use bevy::prelude::*;
use oc_beasts::luck::{flat, lift, yaw_of};
use oc_city::outland::SEA;
use oc_contract::*;

/// She comes when the player is this near, and is gone from there on; the boat is seen from farther.
const COMES: (f32, f32) = (70.0, 100.0);
const BOAT_COMES: (f32, f32) = (170.0, 210.0);
/// Nothing else may lie so near where her boat is to come.
const ROOM: f32 = 5.0;
const MODEL: &str = "reed_airboat";
const PAINT: u32 = 0x8a5a34;
const SEED: u32 = 0x6A70_0001;
/// Shots so near make her duck, for so many seconds.
const NEAR_SHOTS: f32 = 25.0;
const AFRAID: f32 = 8.0;

#[derive(Clone, Copy, Debug, Default)]
pub struct Post {
    pub entity: Option<Entity>,
    /// Is there, on her feet, and has time.
    pub stands: bool,
    scared: f32,
}
#[derive(Clone, Copy, Debug)]
pub struct Boat {
    pub entity: Entity,
}

type Folk<'w, 's> =
    Query<'w, 's, (&'static Body, &'static Owner, &'static mut Walk, &'static mut Act, Has<Dead>), (With<Person>, Without<Player>)>;

pub fn keep(
    (clock, view): (Res<Clock>, Res<View>),
    mut gators: ResMut<Gators>,
    mut folk: Folk,
    me: Query<(Entity, &Body), With<Player>>,
    boats: Query<(&Body, &Vehicle, &Owner), Without<Person>>,
    mut alarms: MessageReader<Alarm>,
    mut commands: Commands,
    (mut person, mut car, mut release): (MessageWriter<MakePerson>, MessageWriter<MakeCar>, MessageWriter<Release>),
) {
    let gators = &mut *gators;
    let eye = view.eye;
    let shot =
        alarms.read().filter(|a| matches!(a.kind, AlarmKind::Gunshot | AlarmKind::Blast) && a.at.distance(MAUD) < NEAR_SHOTS).count() > 0;

    let far = eye.distance(MAUD);
    let post = &mut gators.maud;
    post.stands = false;
    match post.entity {
        None if far < COMES.0 => {
            let entity = commands.spawn_empty().id();
            person.write(MakePerson { entity, owner: US, role: Role::Shopkeeper, seed: SEED, at: MAUD, yaw: MAUD_YAW });
            *post = Post { entity: Some(entity), ..default() };
        }
        None => {}
        Some(entity) if far > COMES.1 => {
            if folk.get(entity).is_ok_and(|p| p.1.0 == US) {
                commands.entity(entity).try_despawn();
            }
            post.entity = None;
        }
        Some(entity) => {
            if let Ok((body, owner, mut walk, mut act, dead)) = folk.get_mut(entity) {
                post.scared = if shot { AFRAID } else { post.scared - clock.dt };
                if owner.0 == US && !dead {
                    let afraid = post.scared > 0.0;
                    let free = matches!(*act, Act::Move | Act::Cower);
                    if free {
                        act.set_if_neq(if afraid { Act::Cower } else { Act::Move });
                    }
                    let to = flat(MAUD - body.at);
                    let guest = me.single().ok().map(|p| flat(p.1.at - body.at)).filter(|d| d.length() < 5.0);
                    *walk = if afraid || !free {
                        Walk::default()
                    } else if to.length() > 0.5 {
                        Walk { way: to.normalize_or_zero(), speed: 1.4, face: None, jump: false }
                    } else {
                        Walk { face: Some(guest.map_or(MAUD_YAW, yaw_of)), ..default() }
                    };
                    post.stands = free && !afraid;
                }
            }
        }
    }

    let far = flat(eye).distance(BERTH);
    let Some(boat) = gators.boat else {
        // Not on top of the one that somebody has left there.
        let free = || boats.iter().all(|b| flat(b.0.at).distance(BERTH) > ROOM);
        if far < BOAT_COMES.0 && free() {
            let entity = commands.spawn_empty().id();
            car.write(MakeCar {
                entity,
                owner: US,
                model: MODEL.into(),
                paint: PAINT,
                // She says so herself: take it, and bring back the seat.
                keeper: Keeper::Nobody,
                at: lift(BERTH, SEA),
                yaw: std::f32::consts::PI,
                motion: Motion::Still,
            });
            gators.boat = Some(Boat { entity });
        }
        return;
    };
    let mine = me.single().ok().map(|p| p.0);
    match boats.get(boat.entity) {
        // The player's for now. Another one lies there when they come back.
        Ok((body, vehicle, owner)) => {
            let sits = mine.is_some() && vehicle.seats.contains(&mine);
            if sits || owner.0 != US {
                if owner.0 == US {
                    release.write(Release { entity: boat.entity, to: "core" });
                }
                if owner.0 != US && eye.distance(body.at) > BOAT_COMES.1 || flat(body.at).distance(BERTH) > BOAT_COMES.0 {
                    gators.boat = None;
                }
            } else if far > BOAT_COMES.1 {
                commands.entity(boat.entity).try_despawn();
                gators.boat = None;
            }
        }
        Err(_) if far > BOAT_COMES.1 => gators.boat = None,
        Err(_) => {}
    }
}
