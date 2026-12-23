//! From the game's world to the renderer's list of movers. The only place where a float becomes a whole number.

use crate::draw::Picture;
use bevy::prelude::*;
use oc_amiga_render::{
    city::Mover,
    front::{Eye, V3},
    models::*,
};
use oc_contract::{Act, Body, Clock, Dead, Person, Role, Seated, Vehicle};
use oc_figures::looks::{Kind, Looks};
use oc_water::water::{flat, still};
use std::f32::consts::TAU;

/// What somebody or something looks like in the renderer, chosen once.
#[derive(Component, Clone, Copy)]
pub struct Shown {
    kind: u8,
    material: u8,
    /// Where it was in the last step: x, y, z and the turn.
    last: Option<[i32; 4]>,
}

/// How far something came in one step of the rules; nothing if it was put somewhere else.
fn way(last: [i32; 4], now: [i32; 4]) -> [i32; 4] {
    const FAR: i32 = 24 << 16;
    let mut way = std::array::from_fn(|i| now[i].wrapping_sub(last[i]));
    way[3] = way[3] as i16 as i32;
    if way[..3].iter().any(|d| !(-FAR..FAR).contains(d)) { [0; 4] } else { way }
}

/// What the last step showed, to go on from for the picture between two steps.
#[derive(Default)]
pub struct Course {
    /// Of the first movers of the list, each one's way in that step.
    ways: Vec<[i32; 4]>,
    eye: Option<[i32; 4]>,
    /// The eye's own way, and its nod.
    look: ([i32; 4], i16),
    pitch: u16,
}
impl Course {
    pub fn see(&mut self, eye: &Eye) {
        let now = [eye.at.x, eye.at.y, eye.at.z, eye.yaw as i32];
        let nod = eye.pitch.wrapping_sub(self.pitch) as i16;
        self.look = self.eye.map_or(([0; 4], 0), |last| (way(last, now), nod));
        (self.eye, self.pitch) = (Some(now), eye.pitch);
    }
    /// Moves everything on by half a step, as if it kept its way.
    pub fn go_on(&self, movers: &mut [Mover], eye: &mut Eye) {
        for (m, [x, y, z, yaw]) in movers.iter_mut().zip(&self.ways) {
            (m.x, m.y, m.z, m.yaw) = (m.x + x / 2, m.y + y / 2, m.z + z / 2, m.yaw.wrapping_add((yaw / 2) as u16));
        }
        let ([x, y, z, yaw], nod) = self.look;
        eye.at = V3 { x: eye.at.x + x / 2, y: eye.at.y + y / 2, z: eye.at.z + z / 2 };
        (eye.yaw, eye.pitch) = (eye.yaw.wrapping_add((yaw / 2) as u16), eye.pitch.wrapping_add((nod / 2) as u16));
    }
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
        commands.entity(entity).insert(Shown { kind: PERSON, material: colour(Looks::new(kind, person.seed).cloth), last: None });
    }
    for (entity, car) in &cars {
        commands.entity(entity).insert(Shown { kind: model(&car.model), material: colour(car.paint), last: None });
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

type OnPerson<'a> = (Entity, &'a Body, &'a mut Shown, Option<&'a Act>, Has<Dead>);
pub type People<'w, 's> = Query<'w, 's, OnPerson<'static>, (With<Person>, Without<Vehicle>, Without<Seated>)>;
pub type Cars<'w, 's> = Query<'w, 's, (&'static Body, &'static mut Shown, &'static Vehicle), Without<Person>>;

/// Fills `movers` anew.
pub fn gather(movers: &mut Vec<Mover>, course: &mut Course, clock: &Clock, people: &mut People, cars: &mut Cars) {
    movers.clear();
    course.ways.clear();
    let mut push = |body: &Body, kind: u8, shown: &mut Shown| {
        let (mut at, mut kind) = (body.at, kind);
        // The water is drawn before whoever is in it, so that a swimmer's body has to be left out; a diver is seen through it.
        if at.y < -1.0
            && let Some(level) = still(flat(at)).filter(|level| level - at.y > 1.0)
            && matches!(kind, PERSON | STRIDE)
        {
            (at.y, kind) = if level - at.y < 1.8 { (level, SWIMMER) } else { (at.y, LYING) };
        }
        let (V3 { x, y, z }, yaw) = (place(at), turn(body.yaw));
        let now = [x, y, z, yaw as i32];
        course.ways.push(shown.last.map_or([0; 4], |last| way(last, now)));
        shown.last = Some(now);
        movers.push(Mover { x, z, y, yaw, kind, material: shown.material, size: [0; 3] });
    };
    let beat = (clock.seconds * 8.0) as u32;
    for (who, body, mut shown, act, dead) in people {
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
        push(body, kind, &mut shown);
    }
    for (body, mut shown, car) in cars {
        let ridden = shown.kind == BIKE && car.seats[0].is_some();
        push(body, if ridden { RIDDEN } else { shown.kind }, &mut shown);
    }
}
