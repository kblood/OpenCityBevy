//! The courier's bag on the ground. It falls where the courier is knocked down or killed (laundry_runs makes it with [`drop_here`]).
//! The player takes it with E. A stranger may take it after a while, but only out of the player's sight and far from the player:
//! the stranger walks up to it, bends down for it (the figure's crouch), takes it up and walks away with it at hip height. The player can catch the
//! stranger and take it back with E. Nothing is made or removed in sight; a stranger who walks off is removed only out of sight.
//! The rules hear of each step through [`BagAction`].

use crate::join::laundry_road::{WALK, flat, heading, unseen, walk_to};
use crate::join::laundry_runs::OWNER;
use bevy::prelude::*;
use oc_contract::{
    Action, BagAction, BagWhat, Body, Clock, Focus, MakePerson, Person, Phase, Player, Pressed, Prompt, Role, Town, View, Walk,
};
use oc_figures::wants::{Loose, Stance};

/// A bag lies this long on the ground before a stranger may come for it.
const WAIT: f64 = 25.0;
/// The player must be farther than this from a bag for a stranger to come for it.
const CLOSE: f32 = 40.0;
/// Within this of a bag or a stranger, E is offered.
const REACH: f32 = 2.2;
/// A stranger stops this long at the bag before taking it up.
const BEND: f64 = 1.5;
/// A stranger who has not got to the bag by now gives up and walks off.
const COMING_GIVE_UP: f64 = 60.0;
/// A stranger who walks off with a bag is removed this long after, once nobody sees them.
const AWAY_FOR: f64 = 40.0;
/// Where a stranger is made, this far from the bag, and the bag's height in hand.
const SPAWN_AWAY: f32 = 14.0;
const HIP: f32 = 0.8;
/// Strangers are made as civilians of the laundry, as the couriers are.
const ROLE: Role = Role::Civilian;

/// A bag on the ground, or with a stranger. Its state is what the rules have been told.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub enum Where {
    Ground,
    /// A stranger walks to it.
    Coming(Entity),
    /// A stranger has it.
    Carried(Entity),
}

/// The laundry's bag `bag` as it is in the world.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct LaundryBag {
    pub bag: u32,
    pub state: Where,
    pub since: f64,
}

/// On a stranger who comes for a bag, or who walks off with one (or without one, once the player has caught them).
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct Snatcher {
    pub bag: Option<Entity>,
    pub since: f64,
    pub arrived: Option<f64>,
    pub away: Vec2,
}

/// Makes the bag on the ground where the courier fell. Only laundry_runs calls it.
pub fn drop_here(commands: &mut Commands, bag: u32, at: Vec3, now: f64) -> Entity {
    commands
        .spawn((
            Transform::from_translation(at),
            Loose("bag".into()),
            oc_figures::wants::Airborne,
            LaundryBag { bag, state: Where::Ground, since: now },
        ))
        .id()
}

pub struct LaundryBagPlugin;
impl Plugin for LaundryBagPlugin {
    fn build(&self, app: &mut App) {
        let ready = resource_exists::<Town>.and_then(resource_exists::<Prompt>);
        app.add_systems(Update, (snatch, pickup).chain().in_set(Phase::Think).run_if(ready));
    }
}

/// The way a stranger walks: from the player past them, or any way when the player is not there.
fn away(me: Option<Vec2>, at: Vec2) -> Vec2 {
    let d = me.map(|m| at - m).unwrap_or(Vec2::X);
    if d.length_squared() < 1e-6 { Vec2::X } else { d.normalize() }
}

/// The ground bags and the strangers who come for them, one step each frame.
fn snatch(
    mut commands: Commands,
    clock: Res<Clock>,
    view: Option<Res<View>>,
    town: Res<Town>,
    me: Query<&Body, With<Player>>,
    mut bags: Query<(Entity, &mut Transform, &mut LaundryBag)>,
    mut strangers: Query<(Entity, &Body, &mut Walk, &mut Snatcher), With<Person>>,
    mut people: MessageWriter<MakePerson>,
    mut out: MessageWriter<BagAction>,
    mut made: Local<u32>,
) {
    let now = clock.seconds;
    let eye = view.map(|v| (v.eye, v.forward));
    let me = me.single().ok().map(|b| flat(b.at));
    let ground = |p: Vec2| town.solids.ground(p, 1.0, 0.0);
    let mut gone_bags = vec![];
    let mut gone_people = vec![];

    for (e, mut tf, mut bag) in &mut bags {
        let here = flat(tf.translation);
        match bag.state {
            Where::Ground => {
                let far = me.is_none_or(|m| m.distance(here) > CLOSE);
                if !far || now - bag.since < WAIT {
                    continue;
                }
                // A place out of sight, a few steps round the bag.
                let spot =
                    (0..8).map(|k| here + Vec2::from_angle(k as f32 * std::f32::consts::FRAC_PI_4) * SPAWN_AWAY).find(|p| unseen(eye, *p));
                let Some(spot) = spot else { continue };
                *made = made.wrapping_add(1);
                let person = commands.spawn_empty().id();
                people.write(MakePerson {
                    entity: person,
                    owner: OWNER,
                    role: ROLE,
                    seed: made.wrapping_mul(7919),
                    at: Vec3::new(spot.x, ground(spot), spot.y),
                    yaw: heading(here - spot),
                });
                commands.entity(person).insert(Snatcher { bag: Some(e), since: now, arrived: None, away: Vec2::ZERO });
                bag.state = Where::Coming(person);
                bag.since = now;
                info!("bag {}: a stranger {person:?} comes for it from {spot:?}", bag.bag);
            }
            Where::Coming(s) => {
                let Ok((_, body, mut walk, mut sn)) = strangers.get_mut(s) else {
                    // Not made yet, or gone: after a while the bag is back on the ground.
                    if now - bag.since > 5.0 {
                        bag.state = Where::Ground;
                        bag.since = now;
                    }
                    continue;
                };
                let dist = walk_to(flat(body.at), here, &mut walk);
                if dist < 1.2 {
                    *walk = Walk::default();
                    let t = *sn.arrived.get_or_insert(now);
                    if now - t < BEND {
                        // Down to the bag: the figure's own crouch, as a stance is for anybody who kneels.
                        commands.entity(s).try_insert(Stance { crouch: true, lean: 0.0 });
                    } else {
                        commands.entity(s).try_remove::<Stance>();
                        bag.state = Where::Carried(s);
                        sn.since = now;
                        sn.away = away(me, flat(body.at));
                        info!("bag {}: the stranger {s:?} has it at {:?}", bag.bag, body.at);
                    }
                } else if now - sn.since > COMING_GIVE_UP {
                    // Changed their mind: the bag stays, and they walk off with nothing.
                    sn.bag = None;
                    sn.since = now;
                    sn.away = away(me, flat(body.at));
                    info!("bag {}: the stranger {s:?} gave up and the bag stays on the ground", bag.bag);
                    bag.state = Where::Ground;
                    bag.since = now;
                }
            }
            Where::Carried(s) => {
                let Ok((_, body, mut walk, mut sn)) = strangers.get_mut(s) else {
                    bag.state = Where::Ground;
                    bag.since = now;
                    continue;
                };
                let fwd = Vec2::new(body.yaw.sin(), body.yaw.cos());
                tf.translation = Vec3::new(body.at.x, body.at.y + HIP, body.at.z) + Vec3::new(fwd.x, 0.0, fwd.y) * 0.25;
                walk.way = sn.away;
                walk.speed = WALK;
                let seen = eye.is_some_and(|_| !unseen(eye, flat(body.at)));
                if now - sn.since > AWAY_FOR && !seen && me.is_none_or(|m| m.distance(flat(body.at)) > 30.0) {
                    info!("bag {}: the stranger {s:?} walked off with it, out of sight; the bag is gone", bag.bag);
                    gone_bags.push(e);
                    gone_people.push(s);
                    out.write(BagAction { bag: bag.bag, what: BagWhat::Lost });
                    sn.bag = None;
                }
            }
        }
    }

    // Strangers with nothing in hand walk off, and are removed only out of sight.
    for (e, body, mut walk, mut sn) in &mut strangers {
        if sn.bag.is_some() || gone_people.contains(&e) {
            continue;
        }
        if sn.away == Vec2::ZERO {
            sn.away = away(me, flat(body.at));
            sn.since = now;
        }
        walk.way = sn.away;
        walk.speed = WALK;
        if now - sn.since > AWAY_FOR && unseen(eye, flat(body.at)) {
            gone_people.push(e);
        }
    }
    for e in gone_bags {
        commands.entity(e).try_despawn();
    }
    for e in gone_people {
        commands.entity(e).try_despawn();
    }
}

/// E takes a bag off the ground, or takes it back from the stranger who has it.
fn pickup(
    mut commands: Commands,
    clock: Res<Clock>,
    me: Query<&Body, With<Player>>,
    mut bags: Query<(Entity, &mut Transform, &mut LaundryBag)>,
    mut strangers: Query<(&Body, &mut Snatcher), With<Person>>,
    mut prompt: ResMut<Prompt>,
    mut pressed: ResMut<Pressed>,
    mut out: MessageWriter<BagAction>,
) {
    let Some(me) = me.single().ok().map(|b| flat(b.at)) else { return };
    for (e, mut tf, mut bag) in &mut bags {
        let here = flat(tf.translation);
        if me.distance(here) > REACH {
            continue;
        }
        match bag.state {
            Where::Ground => {
                let line = "E  PICK UP THE BAG";
                // Offered only while the game has the keys: with the phone or a shop open, E goes there and cannot take the bag.
                if pressed.focus == Focus::Game {
                    prompt.offer(Prompt::URGENT, line);
                }
                if pressed.takes(Action::Interact, &prompt, line) {
                    out.write(BagAction { bag: bag.bag, what: BagWhat::PickedUp });
                    commands.entity(e).try_despawn();
                }
            }
            Where::Carried(s) => {
                let line = "E  TAKE THE BAG BACK";
                if pressed.focus == Focus::Game {
                    prompt.offer(Prompt::URGENT, line);
                }
                if pressed.takes(Action::Interact, &prompt, line) {
                    let Ok((body, mut sn)) = strangers.get_mut(s) else { continue };
                    sn.bag = None;
                    sn.since = clock.seconds;
                    sn.away = away(Some(me), flat(body.at));
                    tf.translation = Vec3::new(body.at.x, body.at.y, body.at.z);
                    bag.state = Where::Ground;
                    bag.since = clock.seconds;
                }
            }
            Where::Coming(_) => {}
        }
    }
}
