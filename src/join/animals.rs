//! Joins the animals: the pavements for people with dogs, the moving water, who swims, their solid backs, and the city's material.
//! For the player's own dog: where the player lives, a free seat in the car, and the lamp of the shelter.

use super::solids::key;
use crate::{
    core::{Between, Built, Fleet},
    doors::seat_place,
    look::Retro,
    stage::Stage,
};
use bevy::prelude::*;
use oc_animals::{
    own::Door,
    wants::{AnimalMesh, Bulk, HomeDoors, InWater, Lanes, Lantern, Leg, Seat, Swell},
};
use oc_city::collide::Obb;
use oc_contract::{Body, OffRoad, Phase, Player, Seated, Town, Vehicle};
use oc_economy::{estate::HOMES, plugin::Holdings, wants::StoryEnd};
use oc_hideouts::wants::{Lamp, Lamps};
use oc_people::{plugin::Pavement, streets::Streets};
use oc_vehicles::wants::ChangeSolids;
use oc_water::{swim::Swimmer, water::Sea};
use std::sync::Arc;

pub struct AnimalsJoin;
impl Plugin for AnimalsJoin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (lanes.run_if(resource_exists_and_changed::<Pavement>), water, backs).in_set(Between::Begin))
            .add_systems(Update, (homes, seat).in_set(Between::Begin))
            .add_systems(Update, lantern.in_set(Phase::Show))
            .add_systems(Update, clothe.in_set(Phase::Show).run_if(resource_exists::<Stage>));
    }
}

/// The pavements without the crossings: a dog on a lead goes round the block. The way back has the number beside it.
pub fn legs(streets: &Streets) -> Vec<Leg> {
    let walks = |id: u32| streets.links[id as usize].crossing.is_none();
    let all = streets.links.iter().enumerate().map(|(i, l)| {
        let next = streets.out[l.to as usize].iter().copied().filter(|n| *n != i as u32 ^ 1 && walks(*n));
        // A crossing keeps its number, but it is too short to be chosen, and nothing leads to it.
        if l.crossing.is_some() { Leg { a: l.a, b: l.a, next: Vec::new() } } else { Leg { a: l.a, b: l.b, next: next.collect() } }
    });
    all.collect()
}

fn lanes(pavement: Res<Pavement>, mut lanes: ResMut<Lanes>) {
    lanes.0 = legs(&pavement.0);
}

fn water(sea: Option<Res<Sea>>, mut swell: ResMut<Swell>, mut wet: ResMut<InWater>, me: Query<(&Body, Has<Swimmer>), With<Player>>) {
    if let Some(sea) = sea {
        let sea = *sea;
        swell.0 = Some(Arc::new(move |p| sea.surface(p).map_or(-100.0, |s| s.height)));
    }
    // The big shark leaves the reef to the reef's own.
    let prey = me.single().is_ok_and(|(b, swims)| swims && !oc_sealife::places::on_reef(Vec2::new(b.at.x, b.at.z)));
    wet.set_if_neq(InWater(prey));
}

/// What of them is solid, among the city's solids.
fn backs(town: Option<Res<Town>>, bulk: Res<Bulk>, mut there: Local<Vec<(u32, Obb)>>, mut change: MessageWriter<ChangeSolids>) {
    let new = town.is_some_and(|t| t.is_changed());
    if new {
        there.clear();
    } else if !bulk.is_changed() {
        return;
    }
    let same = |a: &(u32, Obb), b: &(u32, Obb)| a.0 == b.0 && a.1.centre == b.1.centre && a.1.axes == b.1.axes;
    for (i, _) in there.iter().filter(|a| !bulk.0.iter().any(|b| a.0 == b.0)) {
        change.write(ChangeSolids::Remove { key: key("animals", *i as usize) });
    }
    for b in bulk.0.iter().filter(|b| !there.iter().any(|a| same(a, b))) {
        change.write(ChangeSolids::Put { key: key("animals", b.0 as usize), solid: b.1 });
    }
    there.clone_from(&bulk.0);
}

/// Where the player's dog may wait.
fn homes(holdings: Res<Holdings>, end: Res<StoryEnd>, mut doors: ResMut<HomeDoors>) {
    if holdings.is_changed() || end.is_changed() {
        let his = HOMES.iter().filter(|h| holdings.0.has(h, end.0));
        doors.set_if_neq(HomeDoors(his.map(|h| Door { name: h.name.into(), at: h.door }).collect()));
    }
}

/// A dog stands on the cushion, which is so far from the place of a person's hips.
const UP: f32 = -0.05;

/// A free seat in the car of the player; there is none on a bike, a boat or in the air.
fn seat(fleet: Res<Fleet>, me: Query<&Seated, With<Player>>, cars: Query<(&Built, &Vehicle), Without<OffRoad>>, mut seat: ResMut<Seat>) {
    let free = || {
        let car = me.single().ok()?.car;
        let (built, vehicle) = cars.get(car).ok()?;
        let model = fleet.models.get(built.model).filter(|m| m.bike.is_none())?;
        let seats = if model.seats.is_empty() { 2 } else { model.seats.len().min(4) };
        let i = (1..seats).find(|i| vehicle.seats[*i].is_none())?;
        Some((car, seat_place(model, i as u8) + Vec3::Y * UP))
    };
    seat.set_if_neq(Seat(free()));
}

/// Its colour tells it from the lamps of the others.
const WARM: u32 = 0xffdfae;

/// The lamp over the shelter's door shines on the ground.
fn lantern(lantern: Res<Lantern>, mut lamps: ResMut<Lamps>) {
    let there = lamps.0.iter().any(|l| l.colour == WARM);
    match lantern.0 {
        Some(at) if !there => lamps.0.push(Lamp { at, reach: 7.0, colour: WARM }),
        None if there => lamps.0.retain(|l| l.colour != WARM),
        _ => {}
    }
}

fn clothe(mut commands: Commands, stage: Res<Stage>, naked: Query<Entity, (With<AnimalMesh>, Without<MeshMaterial3d<Retro>>)>) {
    for e in &naked {
        commands.entity(e).try_insert(MeshMaterial3d(stage.retro.clone()));
    }
}
