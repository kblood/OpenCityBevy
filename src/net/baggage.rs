//! What the mirrors do not know of a car, so that it goes along when it changes hands: the tank, the lock and the damage. And the
//! weapon in the player's hand.

use bevy::prelude::*;
use oc_contract::{Held, Player, Vehicle};
use oc_fuel::plugin::Tank;
use oc_net::mirrors::{Baggage, Holds};
use oc_theft::wants::Guarded;
use oc_vehicles::damage::Damage;
use serde_json::Value;

pub(super) struct BaggagePlugin;

impl Plugin for BaggagePlugin {
    /// After [`MirrorsPlugin`](oc_net::mirrors::MirrorsPlugin), which makes the registry.
    fn build(&self, app: &mut App) {
        let mut bags = app.world_mut().resource_mut::<Baggage>();
        bags.add("tank", pack_tank, unpack_tank);
        bags.add("lock", pack_lock, unpack_lock);
        bags.add("damage", pack_damage, unpack_damage);
    }
}

fn pack_tank(world: &World, car: Entity) -> Option<Value> {
    world.get::<Tank>(car).map(|t| Value::from(t.litres))
}

fn unpack_tank(world: &mut World, car: Entity, value: Option<&Value>) {
    let tank = value.and_then(Value::as_f64).zip(world.get::<Vehicle>(car)).map(|(l, v)| Tank::new(&v.model, Some(l as f32)));
    put(world, car, tank);
}

fn pack_lock(world: &World, car: Entity) -> Option<Value> {
    world.get::<Guarded>(car).and_then(|g| serde_json::to_value(g.0).ok())
}

fn unpack_lock(world: &mut World, car: Entity, value: Option<&Value>) {
    let guard = value.and_then(|v| serde_json::from_value(v.clone()).ok()).map(Guarded);
    put(world, car, guard);
}

fn pack_damage(world: &World, car: Entity) -> Option<Value> {
    world.get::<Damage>(car).and_then(|d| serde_json::to_value(d).ok())
}

/// Only over damage that is there: the vehicles' own crate fits every car with it and with what it needs beside it, and puts a new
/// one right from its `shape`.
fn unpack_damage(world: &mut World, car: Entity, value: Option<&Value>) {
    let damage = value.and_then(|v| serde_json::from_value::<Damage>(v.clone()).ok());
    if let (Some(mut new), Some(mut old)) = (damage, world.get_mut::<Damage>(car)) {
        // So that the body and the paint are made again.
        new.version = old.version + 1;
        *old = new;
    }
}

fn put<T: Component>(world: &mut World, car: Entity, part: Option<T>) {
    let mut car = world.entity_mut(car);
    match part {
        Some(part) => {
            car.insert(part);
        }
        None => {
            car.remove::<T>();
        }
    }
}

/// Writes down the weapon in hand, for the others to see.
pub(super) fn holds(mut commands: Commands, held: Option<Res<Held>>, me: Query<(Entity, Option<&Holds>), With<Player>>) {
    let (Some(held), Ok((player, holds))) = (held, me.single()) else { return };
    let weapon = Holds(oc_combat::weapons::find(&held.weapon).map_or("", |w| w.id));
    if holds != Some(&weapon) {
        commands.entity(player).try_insert(weapon);
    }
}
