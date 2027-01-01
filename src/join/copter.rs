//! The police helicopter: its model with turning rotors, its searchlight, its sound, the pad on the station's roof, and its wreck.

use super::shapes::dress;
use crate::{
    citymesh,
    collide::{Kind, Obb},
    core::CORE,
    look::*,
    stage::{Drawn, Sheer, Stage},
};
use bevy::{camera::primitives::Aabb, mesh::MeshTag, prelude::*};
use oc_air::shape::Swept;
use oc_contract::{Body, Clock, Town};
use oc_police::{
    heli::SKID,
    wants::{HELICOPTER_MODEL, Helicopter, HitCar, LAMP, PAD},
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
        let text = oc_platform::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let file: File = serde_json::from_slice(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(file.parts)
    }
    /// Its mesh about its pivot, with a skin of the texture array.
    pub fn mesh(&self, skin: usize) -> (Mesh, Aabb) {
        let mut b = Builder::default();
        let code = if self.name == "glass" { PANE } else { CAR };
        let paint = Paint { colour: [255; 3], code, layer: Layer::Cars as u8 + skin as u8, stuck: false };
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
    /// Whether one sees through it, as [`Sheer`] has it: glass and turning blades.
    pub fn is_sheer(&self) -> bool {
        ["glass", "rotor_blur"].contains(&self.name.as_str())
    }
}
#[derive(Deserialize)]
struct File {
    parts: Vec<Part>,
}

/// What is ready to be put on a helicopter.
#[derive(Resource)]
pub struct Copter {
    /// Its parts, and whether each is [`Sheer`].
    parts: Vec<(Drawn, Turning, bool)>,
    /// The lens of its searchlight, the glare round that, and the beam.
    light: [Drawn; 3],
}

/// A part of a helicopter: about what it turns, and whether it shows when the rotors stand, when they turn, or always.
#[derive(Component, Clone, Copy)]
pub struct Turning {
    pivot: Vec3,
    axis: Vec3,
    turns: Option<bool>,
}

/// A piece of the searchlight, which shows while that is lit.
#[derive(Component, Clone, Copy, PartialEq)]
pub enum Shines {
    Lens,
    Glare,
    /// From the lamp to where the light falls.
    Beam,
}

pub fn read(assets: &Path, first_skin: usize, mut add: impl FnMut((Mesh, Aabb)) -> Drawn) -> Result<Copter, String> {
    let path = assets.join(format!("aircraft/{HELICOPTER_MODEL}.json"));
    let skin = AIRCRAFT.iter().position(|a| *a == HELICOPTER_MODEL).unwrap_or(0) + first_skin;
    let parts = Part::read(&path)?.into_iter().map(|p| {
        let turns = match p.name.as_str() {
            "rotor_blur" => Some(true),
            "main_rotor" | "tail_rotor" => Some(false),
            _ => None,
        };
        (add(p.mesh(skin)), Turning { pivot: Vec3::from(p.pivot), axis: Vec3::from(p.axis), turns }, p.is_sheer())
    });
    let parts = parts.collect();
    Ok(Copter { parts, light: citymesh::searchlight().map(add) })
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
            for (drawn, turning, sheer) in &copter.parts {
                let at = Transform::from_translation(turning.pivot);
                let mut part = c.spawn((drawn.clone(), MeshTag::new(TAG_TINT | 0xff_ffff), at, Visibility::Inherited, *turning));
                if *sheer {
                    part.insert(Sheer);
                }
            }
            for (drawn, shines) in copter.light.iter().zip([Shines::Lens, Shines::Glare, Shines::Beam]) {
                let mut piece = c.spawn((drawn.clone(), MeshTag::new(0), Transform::from_translation(LAMP), Visibility::Hidden, shines));
                if shines != Shines::Lens {
                    piece.insert(Sheer);
                }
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

/// Shows the searchlight while it is lit, and points its beam to where the light falls.
pub fn shine(
    flying: Query<(&Helicopter, &Children, &Transform)>,
    mut pieces: Query<(&Shines, &mut Transform, &mut Visibility), Without<Helicopter>>,
) {
    for (h, children, at) in &flying {
        for child in children.iter() {
            let Ok((shines, mut own, mut visible)) = pieces.get_mut(child) else { continue };
            visible.set_if_neq(if h.lit { Visibility::Inherited } else { Visibility::Hidden });
            if h.lit && *shines == Shines::Beam {
                let way = at.rotation.inverse() * (h.beam - at.translation) - LAMP;
                let turn = Quat::from_rotation_arc(Vec3::Z, way.normalize_or(Vec3::Z));
                own.set_if_neq(Transform { translation: LAMP, rotation: turn, scale: Vec3::new(1.0, 1.0, way.length().max(0.1)) });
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

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;

    #[test]
    fn the_beam_goes_from_the_lamp_to_where_the_light_falls_and_is_gone_with_it() {
        let mut world = World::new();
        let turn = Quat::from_rotation_y(2.1) * Quat::from_rotation_x(0.2) * Quat::from_rotation_z(-0.1);
        let at = Transform::from_xyz(980.0, 30.0, -210.0).with_rotation(turn);
        let beam = Vec3::new(1010.0, -1.9, -160.0);
        let ship = world.spawn((Helicopter { beam, lit: true, ..default() }, at)).id();
        let pieces = [Shines::Lens, Shines::Glare, Shines::Beam]
            .map(|s| world.spawn((s, Transform::from_translation(LAMP), Visibility::Hidden, ChildOf(ship))).id());
        world.run_system_once(shine).unwrap();
        let ray = at.compute_affine() * world.get::<Transform>(pieces[2]).unwrap().compute_affine();
        assert!(ray.transform_point3(Vec3::ZERO).distance(at.transform_point(LAMP)) < 0.01);
        assert!(ray.transform_point3(Vec3::Z).distance(beam) < 0.01, "{:?}", ray.transform_point3(Vec3::Z));
        let shown = |world: &World| pieces.map(|p| *world.get::<Visibility>(p).unwrap() == Visibility::Inherited);
        assert_eq!(shown(&world), [true; 3]);
        world.get_mut::<Helicopter>(ship).unwrap().lit = false;
        world.run_system_once(shine).unwrap();
        assert_eq!(shown(&world), [false; 3]);
    }
}
