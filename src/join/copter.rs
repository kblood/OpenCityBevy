//! The police helicopter: its model with turning rotors, its sound, the pad on the station's roof, and its wreck.

use super::shapes::dress;
use crate::{
    collide::{Kind, Obb},
    core::CORE,
    look::*,
    stage::{Drawn, Stage},
};
use bevy::{camera::primitives::Aabb, mesh::MeshTag, prelude::*};
use oc_air::shape::Swept;
use oc_contract::{Body, Clock, Town};
use oc_police::{
    heli::SKID,
    wants::{HELICOPTER_MODEL, Helicopter, HitCar, PAD},
};
use oc_sound::wants::{Hum, Wields};
use oc_vehicles::wants::{self as vehicles, ChangeSolids};
use serde::Deserialize;
use std::path::Path;

/// The aircraft, in the order of their skins in the texture array, behind the cars and the bikes.
pub const AIRCRAFT: [&str; 7] =
    ["kestrel_heli", "osprey_heli", "plover_plane", "swift_stunt", "pelican_seaplane", "courier_twin", "drift_ultralight"];
/// Its hull as boxes in the model's own frame: middle and half size.
const HULL: [([f32; 3], [f32; 3]); 4] = [
    ([0.0, 1.42, 0.35], [0.9, 0.84, 1.65]),
    ([0.0, 1.7, -2.1], [0.6, 0.6, 0.85]),
    ([0.0, 1.87, -4.7], [0.24, 0.28, 1.8]),
    ([0.0, 2.35, -7.15], [0.14, 1.12, 0.8]),
];

/// A part of an aircraft, or of anything else that has turning parts.
#[derive(Deserialize)]
pub(super) struct Part {
    pub name: String,
    pub pivot: [f32; 3],
    pub axis: [f32; 3],
    vertices: Vec<[f32; 8]>,
}
impl Part {
    /// All parts in a file.
    pub fn read(path: &Path) -> Result<Vec<Part>, String> {
        let text = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let file: File = serde_json::from_slice(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(file.parts)
    }
    /// Its mesh about its pivot, with a skin of the texture array.
    pub fn mesh(&self, skin: usize) -> (Mesh, Aabb) {
        let mut b = Builder::default();
        let code = if self.name == "glass" { PANE } else { CAR };
        let paint = Paint { colour: [255; 3], code, layer: Layer::Cars as u8 + skin as u8 };
        let pivot = Vec3::from(self.pivot);
        let swept = (self.name == "rotor_blur").then(|| Swept::of(&self.vertices, pivot, Vec3::from(self.axis)));
        if let Some(s) = &swept {
            let paint = Paint { colour: s.colour, code: DISC, ..paint };
            let (mut corners, mut uvs) = (s.corners, s.uvs);
            b.quad(corners, uvs, paint);
            corners.reverse();
            uvs.reverse();
            b.quad(corners, uvs, paint);
        }
        for t in swept.as_ref().map_or(&self.vertices, |s| &s.solid).chunks_exact(3) {
            let at = [0, 1, 2].map(|i| Vec3::new(t[i][0], t[i][1], t[i][2]) - pivot);
            b.triangle(at, [0, 1, 2].map(|i| Vec2::new(t[i][6], t[i][7])), paint);
        }
        b.finish()
    }
    /// The same, ready to be put on something: glass and turning blades wear what the card blends.
    pub fn drawn(&self, skin: usize, sheer: &Handle<Retro>, add: &mut impl FnMut((Mesh, Aabb)) -> Drawn) -> Drawn {
        let mut drawn = add(self.mesh(skin));
        if ["glass", "rotor_blur"].contains(&self.name.as_str()) {
            drawn.1 = MeshMaterial3d(sheer.clone());
        }
        drawn
    }
}
#[derive(Deserialize)]
struct File {
    parts: Vec<Part>,
}

/// The parts of the helicopter, ready to be put on one.
#[derive(Resource)]
pub struct Copter(Vec<(Drawn, Turning)>);

/// A part of a helicopter: about what it turns, and whether it shows when the rotors stand, when they turn, or always.
#[derive(Component, Clone, Copy)]
pub struct Turning {
    pivot: Vec3,
    axis: Vec3,
    turns: Option<bool>,
}

pub fn read(assets: &Path, first_skin: usize, sheer: &Handle<Retro>, mut add: impl FnMut((Mesh, Aabb)) -> Drawn) -> Result<Copter, String> {
    let path = assets.join(format!("aircraft/{HELICOPTER_MODEL}.json"));
    let skin = AIRCRAFT.iter().position(|a| *a == HELICOPTER_MODEL).unwrap_or(0) + first_skin;
    let parts = Part::read(&path)?.into_iter().map(|p| {
        let turns = match p.name.as_str() {
            "rotor_blur" => Some(true),
            "main_rotor" | "tail_rotor" => Some(false),
            _ => None,
        };
        (p.drawn(skin, sheer, &mut add), Turning { pivot: Vec3::from(p.pivot), axis: Vec3::from(p.axis), turns })
    });
    Ok(Copter(parts.collect()))
}

/// Dresses a new helicopter, moves it and turns its rotors.
pub fn draw(
    mut commands: Commands,
    clock: Res<Clock>,
    copter: Res<Copter>,
    new: Query<Entity, Added<Helicopter>>,
    mut flying: Query<(&Body, &Helicopter, &Children, &mut Transform)>,
    mut parts: Query<(&Turning, &mut Transform, &mut Visibility, &mut MeshTag), Without<Helicopter>>,
) {
    for e in &new {
        commands.entity(e).try_insert((Transform::IDENTITY, Visibility::Visible)).with_children(|c| {
            for (drawn, turning) in &copter.0 {
                let at = Transform::from_translation(turning.pivot);
                c.spawn((drawn.clone(), MeshTag::new(TAG_TINT | 0xff_ffff), at, Visibility::Inherited, *turning));
            }
        });
    }
    let angle = Helicopter::rotor(clock.seconds);
    for (body, h, children, mut at) in &mut flying {
        // It leans about the middle of the cabin, which is above the model's own origin.
        let turn = Quat::from_rotation_y(body.yaw) * Quat::from_rotation_x(h.pitch) * Quat::from_rotation_z(h.roll);
        at.set_if_neq(Transform::from_translation(body.at - turn * Vec3::Y * SKID).with_rotation(turn));
        for child in children.iter() {
            let Ok((part, mut own, mut visible, mut tag)) = parts.get_mut(child) else { continue };
            tag.set_if_neq(MeshTag::new(TAG_TINT | 0xff_ffff | if h.lit { TAG_LAMPS } else { 0 }));
            let Some(blur) = part.turns else { continue };
            visible.set_if_neq(if blur == h.turns { Visibility::Inherited } else { Visibility::Hidden });
            if h.turns {
                own.set_if_neq(Transform::from_translation(part.pivot).with_rotation(Quat::from_axis_angle(part.axis, angle)));
            }
        }
    }
}

/// It hums while its rotors turn, its gunner has a machine pistol, and its wreck is in the way.
pub fn news(
    mut commands: Commands,
    changed: Query<(Entity, &Helicopter, &Body, Has<Hum>), Changed<Helicopter>>,
    mut gone: RemovedComponents<Helicopter>,
    mut wrecks: Local<Vec<Entity>>,
    mut solids: MessageWriter<ChangeSolids>,
) {
    let key = |e: Entity, i: usize| super::solids::key(&format!("{CORE} wreck {e}"), i);
    for (e, h, body, hums) in &changed {
        if h.turns && !hums {
            commands.entity(e).try_insert((Hum { sound: "rotor", volume: 1.0, pitch: 1.0 }, Wields("smg")));
        } else if !h.turns && hums {
            commands.entity(e).try_remove::<Hum>();
        }
        if h.wreck && !wrecks.contains(&e) {
            wrecks.push(e);
            let turn = Quat::from_rotation_y(body.yaw);
            for (i, (at, half)) in HULL.into_iter().enumerate() {
                let centre = body.at + turn * (Vec3::from(at) - Vec3::Y * SKID);
                let solid = Obb::new(centre, Vec3::from(half) * 2.0, body.yaw, 0.0, Kind::Solid);
                solids.write(ChangeSolids::Put { key: key(e, i), solid });
            }
        }
    }
    for e in gone.read() {
        if let Some(n) = wrecks.iter().position(|w| *w == e) {
            wrecks.swap_remove(n);
            solids.write_batch((0..HULL.len()).map(|i| ChangeSolids::Remove { key: key(e, i) }));
        }
    }
}

/// What its gunner does to cars.
pub fn hits(mut shot: MessageReader<HitCar>, mut hit: MessageWriter<vehicles::HitCar>) {
    for s in shot.read() {
        hit.write(vehicles::HitCar { car: s.car, by: Some(s.by), amount: s.amount, at: s.at, way: s.way });
    }
}

/// The pad on the roof of the station: a dark slab with a yellow edge and a white H.
pub fn pad(mut commands: Commands, town: Res<Town>, stage: Res<Stage>, mut meshes: ResMut<Assets<Mesh>>, mut done: Local<bool>) {
    if std::mem::replace(&mut *done, true) {
        return;
    }
    let mut out = Builder::default();
    let mut flat = |x: f32, z: f32, wide: f32, long: f32, top: f32, colour: u32| {
        out.block(Vec3::new(x, top / 2.0, z), Vec3::new(wide, top, long), Paint::new(colour, Layer::Concrete));
    };
    flat(0.0, 0.0, 11.0, 11.0, 0.06, 0xd8b43a);
    flat(0.0, 0.0, 10.4, 10.4, 0.09, 0x4a4d52);
    for x in [-1.3, 1.3] {
        flat(x, 0.0, 0.6, 4.4, 0.12, 0xe8e8e4);
    }
    flat(0.0, 0.0, 2.0, 0.6, 0.12, 0xe8e8e4);
    let at = Vec3::new(PAD.0.x, town.solids.ground(PAD.0, 400.0, 0.0), PAD.0.y);
    let place = Transform::from_translation(at).with_rotation(Quat::from_rotation_y(PAD.1));
    commands.spawn((dress(&stage, &mut meshes, out.finish()), MeshTag::new(0), place, Visibility::Visible));
}
