//! Joins the rules to the game through `oc-contract`.

mod drivers;
mod street;
mod wear;

use crate::{
    damage::{Damage, Handling},
    facts,
    wants::{AddBreakable, Blast, ChangeSolids, Fetched, HitCar, Hurry, Shove, TrafficMinds},
};
use bevy::{
    ecs::{message::MessageId, system::SystemParam},
    prelude::*,
};
use oc_contract::*;

/// Our name in [`Owner`] and [`Release`]: wrecks, broken-down cars and those their driver left. They go once nobody looks.
pub const VEHICLES: &str = "vehicles";
const TRAFFIC: &str = "traffic";
const PEOPLE: &str = "people";

pub struct VehiclesPlugin;

/// Core records the point on each model at impact, in Crash order. Crash.at stays in the world for sound, witnesses and replay.
#[derive(Resource, Default)]
pub struct CrashSites(pub std::collections::HashMap<MessageId<Crash>, [Vec3; 2]>);

impl Plugin for VehiclesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CrashSites>()
            .add_message::<ChangeSolids>()
            .add_message::<AddBreakable>()
            .add_message::<Shove>()
            .add_message::<HitCar>()
            .add_message::<Blast>()
            .add_message::<CarBlast>()
            .add_message::<Hurry>()
            .add_message::<Fetched>();
        app.add_systems(
            Update,
            (
                wear::fit,
                (drivers::frighten.run_if(not(resource_exists::<TrafficMinds>)), drivers::act).chain(),
                street::open.run_if(not(resource_exists::<street::Things>)),
                street::add.run_if(resource_exists::<street::Things>),
                // After everybody has decided how to drive, and before core moves the cars.
                street::smash.run_if(resource_exists::<street::Things>),
            )
                .chain()
                .in_set(Phase::Think)
                .run_if(resource_exists::<Town>),
        );
        app.add_systems(
            Update,
            (
                wear::crashes,
                wear::shots,
                wear::blasts,
                wear::falls,
                wear::burn,
                wear::tow,
                street::live.run_if(resource_exists::<street::Things>),
            )
                .chain()
                .in_set(Phase::React)
                .run_if(resource_exists::<Town>),
        );
    }
}

/// Goes with the [`Blast`] of a car that burnt out: how many others it may still set alight.
#[derive(Message, Clone, Copy)]
struct CarBlast {
    blast: MessageId<Blast>,
    sparks: u8,
}

/// What the plugin remembers about one vehicle.
#[derive(Component, Default)]
struct Track {
    /// The shape written last; a higher one was a repair.
    shape: f32,
    /// Who did the last harm, for the blast that may follow.
    by: Option<Entity>,
    /// The last time the police heard of damage to it.
    told_at: Option<f64>,
    /// Rammed this frame: how hard and by whom.
    rammed: Option<(f32, Entity)>,
    shot_at: Option<f64>,
    /// Its driver has had a fright and does not get another before this.
    calm_until: f64,
    /// Broken down or left alone for this long, and not looked at for this long.
    idle: f32,
    unseen: f32,
    left: bool,
    puff: f32,
    speed: f32,
    thrown: bool,
}

#[derive(SystemParam)]
struct Out<'w> {
    sound: MessageWriter<'w, PlaySound>,
    effect: MessageWriter<'w, Effect>,
    alarm: MessageWriter<'w, Alarm>,
    crime: MessageWriter<'w, Crime>,
    hurt: MessageWriter<'w, Hurt>,
    get_out: MessageWriter<'w, GetOut>,
    release: MessageWriter<'w, Release>,
    shove: MessageWriter<'w, Shove>,
}
impl Out<'_> {
    fn sound(&mut self, name: &str, at: Vec3, volume: f32, pitch: f32) {
        self.sound.write(PlaySound { name: name.into(), at: Some(at), volume, pitch });
    }
    fn effect(&mut self, kind: Fx, at: Vec3, way: Vec3, size: f32) {
        self.effect.write(Effect { kind, at, way, size });
    }
}

fn flat(v: Vec3) -> Vec2 {
    Vec2::new(v.x, v.z)
}
/// Between the world and a vehicle's own frame.
fn inside(body: &Body, p: Vec3) -> Vec3 {
    Quat::from_rotation_y(-body.yaw) * (p - body.at)
}
fn outside(body: &Body, p: Vec3) -> Vec3 {
    body.at + Quat::from_rotation_y(body.yaw) * p
}
/// Could the player see this place?
fn seen(view: &View, at: Vec3) -> bool {
    let way = at - view.eye;
    let far = way.length();
    far < 10.0 || far < 250.0 && way.dot(view.forward) > 0.45 * far
}

#[cfg(test)]
mod tests;
