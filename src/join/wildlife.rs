//! Joins the wild animals: the moving water, who swims, their solid backs, drivers who stop for them, the ranger's clothes and the
//! city's material.

use super::solids::key;
use crate::{core::Between, look::Retro, stage::Stage};
use bevy::prelude::*;
use oc_city::collide::Obb;
use oc_contract::{Phase, Player, Town};
use oc_figures::wants::Colours;
use oc_sky::wants::Beacons;
use oc_traffic::wants::WaitThere;
use oc_vehicles::wants::{ChangeSolids, Shove};
use oc_water::{swim::Swimmer, water::Sea};
use oc_wildlife::{
    station,
    wants::{BACKS, Backs, Brake, Bulk, Bump, InWater, Ranger, Swell, WildlifeMesh},
};
use std::sync::Arc;

/// The keys of what is solid of them.
const OURS: &str = "wildlife";

pub struct WildlifeJoin;
impl Plugin for WildlifeJoin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, once)
            .add_systems(Update, (water, backs, dress).in_set(Between::Begin))
            .add_systems(Update, drivers.in_set(Between::Answer))
            .add_systems(Update, clothe.in_set(Phase::Show).run_if(resource_exists::<Stage>));
    }
}

/// The keys of the animals' backs, and the lamp over the ranger's counter.
fn once(mut backs: ResMut<Backs>, mut beacons: ResMut<Beacons>) {
    backs.0 = (0..BACKS).map(|i| key(OURS, i)).collect();
    beacons.0.push((station::LAMP, 0xffd890));
}

fn water(sea: Option<Res<Sea>>, mut swell: ResMut<Swell>, mut wet: ResMut<InWater>, me: Query<Has<Swimmer>, With<Player>>) {
    if let Some(sea) = sea {
        let sea = *sea;
        swell.0 = Some(Arc::new(move |p| sea.surface(p).map_or(-100.0, |s| s.height)));
    }
    wet.set_if_neq(InWater(me.single().unwrap_or(false)));
}

/// What of them is solid, among the city's solids.
fn backs(town: Option<Res<Town>>, bulk: Res<Bulk>, mut there: Local<Vec<(u32, Obb)>>, mut change: MessageWriter<ChangeSolids>) {
    if town.is_some_and(|t| t.is_changed()) {
        there.clear();
    } else if !bulk.is_changed() {
        return;
    }
    let same = |a: &(u32, Obb), b: &(u32, Obb)| a.0 == b.0 && a.1.centre == b.1.centre && a.1.axes == b.1.axes;
    for (i, _) in there.iter().filter(|a| !bulk.0.iter().any(|b| a.0 == b.0)) {
        change.write(ChangeSolids::Remove { key: key(OURS, *i as usize) });
    }
    for b in bulk.0.iter().filter(|b| !there.iter().any(|a| same(a, b))) {
        change.write(ChangeSolids::Put { key: key(OURS, b.0 as usize), solid: b.1 });
    }
    there.clone_from(&bulk.0);
}

/// Drivers wait for an animal on the road, and a car that has run into one is slower.
fn drivers(
    (mut brakes, mut bumps): (MessageReader<Brake>, MessageReader<Bump>),
    (mut wait, mut shove): (MessageWriter<WaitThere>, MessageWriter<Shove>),
) {
    wait.write_batch(brakes.read().map(|b| WaitThere { car: b.car, seconds: b.seconds }));
    shove.write_batch(bumps.read().map(|b| Shove { who: b.car, change: b.change, spin: 0.0 }));
}

/// The ranger wears brown and green, and a hat.
fn dress(mut commands: Commands, new: Query<Entity, Added<Ranger>>) {
    for e in &new {
        commands.entity(e).try_insert(Colours { top: 0x7a6a42, legs: 0x3f4a34, hat: Some(0x5a4a30) });
    }
}

fn clothe(mut commands: Commands, stage: Res<Stage>, naked: Query<Entity, (With<WildlifeMesh>, Without<MeshMaterial3d<Retro>>)>) {
    for e in &naked {
        commands.entity(e).try_insert(MeshMaterial3d(stage.retro.clone()));
    }
}

#[cfg(test)]
mod tests {
    use bevy::prelude::*;
    use oc_city::{collide::World, export::City, graph};
    use oc_wildlife::{creature::Luck, jobs::route, places::Places, station};
    use std::path::Path;

    #[test]
    fn the_real_city_has_room_for_the_hut_and_both_errands() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/imported/city-export");
        if !folder.join("layout.json").exists() {
            println!("skipped: the city is not there");
            return;
        }
        let city = City::read(&folder).unwrap();
        let mut world = World::from_city(&city);
        world.add(oc_interiors::solids(&oc_interiors::rooms()));
        world.add(oc_wilds::places::solids());
        world.shore = Some(oc_water::wants::SHORE);
        let places = Places::find(&city, &world, &graph::read_anchors(&folder).unwrap());
        assert!(station::stands(&world), "somebody has built where the hut stands");
        assert!(places.marsh, "the wetland is not there");

        println!("{} shops for the snake", places.shops.len());
        assert!(places.shops.len() >= 8, "only {} shops for the snake", places.shops.len());
        for shop in &places.shops {
            assert!(!places.on_road(shop.stand.xz()), "somebody waits in the street before the shop at {}", shop.door);
        }
        let mut luck = Luck(5);
        let bins: Vec<Vec3> = places.bins.around(Vec2::ZERO, 1000.0).map(|b| b.1).collect();
        let ways = bins.iter().filter(|b| route(&world, &places, **b, &mut luck).is_some()).count();
        println!("the raccoon has a way from {ways} of {} bins", bins.len());
        assert!(bins.len() > 50 && ways * 2 > bins.len(), "{ways} ways from {} bins", bins.len());
    }
}
