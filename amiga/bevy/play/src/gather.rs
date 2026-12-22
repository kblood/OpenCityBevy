//! From the game's world to the renderer's list of movers. The only place where a float becomes a whole number.

use crate::draw::Picture;
use bevy::prelude::*;
use oc_amiga_render::{city::Mover, front::V3, models::*};
use oc_contract::{Act, Body, Clock, Dead, Person, Role, Seated, Vehicle};
use oc_figures::looks::{Kind, Looks};
use std::f32::consts::TAU;

/// What somebody or something looks like in the renderer, chosen once.
#[derive(Component, Clone, Copy)]
pub struct Shown {
    kind: u8,
    material: u8,
}

/// Looks for the model and the colour of everybody and everything new.
pub fn dress(
    mut commands: Commands,
    picture: Res<Picture>,
    people: Query<(Entity, &Person), Without<Shown>>,
    cars: Query<(Entity, &Vehicle), Without<Shown>>,
) {
    let colour = |c: u32| picture.city.nearest([(c >> 16) as u8, (c >> 8) as u8, c as u8]);
    for (entity, person) in &people {
        let kind = match person.role {
            Role::Player => Kind::Player,
            Role::Civilian | Role::Story => Kind::Civilian,
            Role::Officer => Kind::Officer,
            Role::Criminal => Kind::Criminal,
            Role::Medic => Kind::Medic,
            Role::Firefighter => Kind::Firefighter,
            Role::Shopkeeper => Kind::Shopkeeper,
        };
        commands.entity(entity).insert(Shown { kind: PERSON, material: colour(Looks::new(kind, person.seed).cloth) });
    }
    for (entity, car) in &cars {
        commands.entity(entity).insert(Shown { kind: model(&car.model), material: colour(car.paint) });
    }
}

fn model(id: &str) -> u8 {
    match id {
        "basalt_roadster" | "pip_commuter" => BIKE,
        "ambulance_van" | "halden_suv" | "army_scout" => VAN,
        "tolvan_box" | "dray_box" | "fire_engine" | "army_truck" | "army_tracked" => TRUCK,
        "cormorant_trawler" | "gannet_jetski" | "harbour_patrol" | "harbour_rib" | "heron_cruiser" | "otter_rowboat" | "reed_airboat"
        | "skerry_speedboat" | "tern_sloop" => BOAT,
        _ if id.contains("heli") => HELICOPTER,
        "courier_twin" | "drift_ultralight" | "pelican_seaplane" | "plover_plane" | "swift_stunt" => PLANE,
        _ => CAR,
    }
}

pub fn fixed(v: f32) -> i32 {
    (v * 65536.0) as i32
}
pub fn place(at: Vec3) -> V3 {
    V3 { x: fixed(at.x), y: fixed(at.y), z: fixed(at.z) }
}
pub fn turn(radians: f32) -> u16 {
    (radians * (65536.0 / TAU)) as i32 as u16
}

type OnPerson<'a> = (Entity, &'a Body, &'a Shown, Option<&'a Act>, Has<Dead>);
pub type People<'w, 's> = Query<'w, 's, OnPerson<'static>, (With<Person>, Without<Vehicle>, Without<Seated>)>;
pub type Cars<'w, 's> = Query<'w, 's, (&'static Body, &'static Shown, &'static Vehicle)>;

/// Fills `movers` anew.
pub fn gather(movers: &mut Vec<Mover>, clock: &Clock, people: &People, cars: &Cars) {
    movers.clear();
    let mut push = |body: &Body, kind: u8, material: u8| {
        let V3 { x, y, z } = place(body.at);
        movers.push(Mover { x, z, y, yaw: turn(body.yaw), kind, material, size: [0; 3] });
    };
    let beat = (clock.seconds * 8.0) as u32;
    for (who, body, shown, act, dead) in people {
        let v = body.velocity;
        let kind = if dead || act == Some(&Act::Limp) {
            LYING
        } else if v.x * v.x + v.z * v.z > 0.16 {
            // Half of them step while the others stand: nobody marches in time.
            let step = beat / if v.x * v.x + v.z * v.z > 6.0 { 1 } else { 3 } + who.index_u32();
            if step.is_multiple_of(2) { STRIDE } else { PERSON }
        } else {
            shown.kind
        };
        push(body, kind, shown.material);
    }
    for (body, shown, car) in cars {
        let ridden = shown.kind == BIKE && car.seats[0].is_some();
        push(body, if ridden { RIDDEN } else { shown.kind }, shown.material);
    }
}
