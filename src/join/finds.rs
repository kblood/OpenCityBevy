//! Reasons to explore: the ramps and Odile's cart among the city's solids, the leap off a ramp, slow motion and the camera beside it,
//! and the drawing of all of it.

use super::{scenes::Moves, shapes::dress, solids::edit};
use crate::{
    core::Between,
    game::Game,
    look::*,
    stage::{Patch, Stage},
};
use bevy::{
    camera::{primitives::Aabb, visibility::NoFrustumCulling},
    mesh::MeshTag,
    prelude::*,
};
use oc_air::wants::Look;
use oc_contract::{Body, Clock, Focus, Phase, Player, Pressed, Release, Town, Vehicle, View};
use oc_economy::plugin::{Garaged, OWNER as ECONOMY};
use oc_finds::{
    book::Missions,
    crickets::{CART_AT, CRICKETS},
    ramps::{self, Part, RAMPS},
    wants::{Beside, CRICKETS as MOST, Facts, GATES, Given, Launch, Pace, Scene},
    yard,
};
use oc_missions::plugin::Desk;
use oc_sky::wants::Beacons;
use oc_vehicles::wants::Shove;
use oc_water::wants::Swimmer;
use std::collections::HashMap;

pub struct FindsJoin;
impl Plugin for FindsJoin {
    fn build(&self, app: &mut App) {
        let drawn = resource_exists::<Stage>.and_then(resource_exists::<Town>);
        app.add_systems(Startup, lamps)
            .add_systems(
                Update,
                (
                    (swims, missions).in_set(Between::Begin),
                    (solids.after(super::air::solids), launches, given, pace).in_set(Between::Answer),
                    beside.after(super::air::camera).in_set(Phase::Move),
                ),
            )
            .add_systems(Update, (timber, crickets, gates, cones, cases).in_set(Phase::Show).run_if(drawn));
    }
}

// ---- facts --------------------------------------------------------------------------------------------------------------

fn swims(mut facts: ResMut<Facts>, me: Query<Has<Swimmer>, With<Player>>) {
    let swims = me.iter().any(|s| s);
    if facts.swims != swims {
        facts.swims = swims;
    }
}

/// Of missions that follow from a choice only one can be had, so together they count as one.
fn count<'a>(missions: impl Iterator<Item = (&'a str, &'a [String])>, done: impl Fn(&str) -> bool) -> Missions {
    let mut all: HashMap<&str, bool> = HashMap::new();
    for (id, after) in missions {
        // `mission/`, which is no mission's own name.
        let choice = after.iter().filter(|a| !a.contains('|')).find_map(|a| a.find('/').map(|i| &a[..=i]));
        *all.entry(choice.unwrap_or(id)).or_default() |= done(id);
    }
    Missions { done: all.values().filter(|d| **d).count() as u32, of: all.len() as u32 }
}

/// Only the menu shows it.
fn missions(desk: Option<Res<Desk>>, pressed: Res<Pressed>, mut facts: ResMut<Facts>) {
    if pressed.focus == Focus::Game {
        return;
    }
    let Some(desk) = desk else { return };
    let now = count(desk.missions.iter().map(|(id, m)| (id.as_str(), m.after.as_slice())), |id| desk.done.contains_key(id));
    if facts.missions != now {
        facts.missions = now;
    }
}

// ---- ramps --------------------------------------------------------------------------------------------------------------

/// They join the city once.
fn solids(town: Option<ResMut<Town>>, game: Option<ResMut<Game>>, mut built: Local<bool>) {
    let (Some(mut town), Some(mut game)) = (town, game) else { return };
    if !std::mem::replace(&mut *built, true) {
        edit(&mut town, &mut game, |world| world.add(ramps::solids().chain(yard::parts().iter().filter_map(Part::obb))));
    }
}

/// The ramps' lamps and the lantern on the cart are seen from far away.
fn lamps(mut beacons: ResMut<Beacons>) {
    beacons.0.extend(RAMPS.iter().flat_map(|r| r.lamps()).map(|at| (at, ramps::AMBER)));
    beacons.0.extend(yard::parts().iter().filter(|p| p.lamp).map(|p| (p.centre, ramps::AMBER)));
    beacons.0.extend(ramps::cart().iter().filter(|p| p.lamp).map(|p| (p.centre, ramps::AMBER)));
}

fn launches(mut asked: MessageReader<Launch>, mut shove: MessageWriter<Shove>) {
    for l in asked.read() {
        shove.write(Shove { who: l.car, change: Vec3::Y * l.up, spin: 0.0 });
    }
}

/// Odile's car goes to the player's own: the economy keeps, marks and saves those.
fn given(
    mut told: MessageReader<Given>,
    cars: Query<(&Body, &Vehicle)>,
    mut garaged: ResMut<Garaged>,
    mut commands: Commands,
    mut release: MessageWriter<Release>,
) {
    for g in told.read() {
        if let Ok((body, vehicle)) = cars.get(g.0) {
            commands.entity(g.0).try_insert(garaged.give(vehicle, body.at, body.yaw));
            release.write(Release { entity: g.0, to: ECONOMY });
        }
    }
}

fn pace(pace: Res<Pace>, mut time: ResMut<Time<Virtual>>) {
    if time.relative_speed() != pace.0 {
        time.set_relative_speed(pace.0);
    }
}

/// The camera beside a jump, in the place where a flying player's would be. Whoever asked for a calm camera keeps their own.
fn beside(wish: Res<Beside>, cars: Query<&Body>, game: Option<ResMut<Game>>) {
    let (Some((car, yaw)), Some(mut game)) = (wish.0, game) else { return };
    if let Ok(body) = cars.get(car)
        && !game.eye.steady
    {
        let anchor = body.at + Vec3::Y * 1.2;
        game.flight = Some(Look { anchor, yaw, pitch: 0.12, back: 9.0, fov: 62.0, roll: 0.0 });
    }
}

// ---- pictures -----------------------------------------------------------------------------------------------------------

fn build(parts: &[Part]) -> (Mesh, Aabb) {
    let mut out = Builder::default();
    // The cart's solid is only something to run into.
    for p in parts.iter().filter(|p| p.colour != 0) {
        let paint = Paint::new(p.colour, Layer::Plain);
        let paint = if p.lamp { paint.code(LAMP) } else { paint };
        let axes = Mat3::from_quat(Quat::from_rotation_y(p.yaw) * Quat::from_rotation_x(p.pitch));
        out.cuboid(p.centre, p.size / 2.0, axes, 0x3f, paint, paint);
    }
    out.finish()
}

/// The ramps and the cart stand still: a mesh each, drawn as far as the houses are.
fn timber(mut commands: Commands, stage: Res<Stage>, mut meshes: ResMut<Assets<Mesh>>, mut done: Local<bool>) {
    if std::mem::replace(&mut *done, true) {
        return;
    }
    let ramps = RAMPS.iter().map(|r| (r.place(-r.length() / 2.0, 0.0), r.parts()));
    let others = [(Vec2::new(CART_AT.x, CART_AT.z), ramps::cart()), (Vec2::new(yard::AT.x, yard::AT.z), yard::parts())];
    for (centre, parts) in ramps.chain(others) {
        let patch = Patch { centre, detail: false, gone: false };
        commands.spawn((dress(&stage, &mut meshes, build(&parts)), MeshTag::new(0), Transform::IDENTITY, Visibility::Hidden, patch));
    }
}

/// Of tin, a hand and a half long, with the key in its back; its nose is at +z.
fn cricket() -> (Mesh, Aabb) {
    let mut out = Builder::default();
    let (tin, dark, brass) = (0xb9_c3c6, 0x59_6a70, 0xd9_a63a);
    let mut part = |at: [f32; 3], size: [f32; 3], colour: u32| out.block(at.into(), size.into(), Paint::new(colour, Layer::Plain));
    part([0.0, 0.12, 0.0], [0.11, 0.09, 0.26], tin);
    part([0.0, 0.135, 0.155], [0.09, 0.08, 0.06], dark);
    part([0.0, 0.17, -0.02], [0.08, 0.02, 0.2], dark);
    part([0.0, 0.2, -0.02], [0.015, 0.05, 0.015], brass);
    part([0.0, 0.245, -0.02], [0.012, 0.05, 0.09], brass);
    for x in [-1.0, 1.0] {
        part([0.03 * x, 0.165, 0.18], [0.02, 0.02, 0.02], brass);
        part([0.03 * x, 0.23, 0.2], [0.008, 0.1, 0.008], dark);
        // The hind legs' knees stand higher than its back.
        part([0.08 * x, 0.14, -0.09], [0.018, 0.15, 0.03], brass);
        part([0.09 * x, 0.04, -0.15], [0.018, 0.08, 0.1], brass);
        part([0.075 * x, 0.045, 0.07], [0.016, 0.09, 0.016], brass);
    }
    out.finish()
}

/// Four rays of light.
fn glint() -> (Mesh, Aabb) {
    let mut out = Builder::default();
    let light = Paint::new(0xffffff, Layer::Plain).code(LAMP);
    out.block(Vec3::ZERO, Vec3::new(0.02, 0.42, 0.02), light);
    out.block(Vec3::ZERO, Vec3::new(0.34, 0.02, 0.02), light);
    out.block(Vec3::ZERO, Vec3::splat(0.07), light);
    out.finish()
}

type Pooled = (&'static mut Transform, &'static mut MeshTag, &'static mut Visibility);

/// Things of one shape that come and go, hidden while nobody needs them.
fn pool(commands: &mut Commands, shape: impl Bundle + Clone, n: usize) -> Vec<Entity> {
    let one = |_| commands.spawn((shape.clone(), NoFrustumCulling, MeshTag::new(0), Transform::IDENTITY, Visibility::Hidden, Moves)).id();
    (0..n).map(one).collect()
}
fn put(drawn: &mut Query<Pooled>, e: Entity, new: Option<(Transform, u32)>) {
    let Ok((mut at, mut tag, mut visible)) = drawn.get_mut(e) else { return };
    let Some((place, tint)) = new else {
        visible.set_if_neq(Visibility::Hidden);
        return;
    };
    at.set_if_neq(place);
    tag.set_if_neq(MeshTag::new(tint));
    visible.set_if_neq(Visibility::Visible);
}

/// How bright a cricket's glint is now, 0 to 1: a flash of a quarter of a second, about every two seconds.
fn flash(seconds: f64, k: usize) -> f32 {
    let t = (seconds * 0.55 + k as f64 * 0.37).fract() as f32;
    (1.0 - (t - 0.07).abs() / 0.07).max(0.0)
}

fn crickets(
    mut commands: Commands,
    (stage, scene, clock, view): (Res<Stage>, Res<Scene>, Res<Clock>, Res<View>),
    mut meshes: ResMut<Assets<Mesh>>,
    mut made: Local<Option<[Vec<Entity>; 2]>>,
    mut drawn: Query<Pooled>,
) {
    let Some([bodies, glints]) = &*made else {
        if !scene.crickets.is_empty() {
            let body = dress(&stage, &mut meshes, cricket());
            let light = dress(&stage, &mut meshes, glint());
            *made = Some([pool(&mut commands, body, MOST), pool(&mut commands, light, MOST)]);
        }
        return;
    };
    for i in 0..MOST {
        let one = scene.crickets.get(i).map(|k| (*k, CRICKETS[*k].at));
        let body = one.map(|(k, at)| {
            // It turns its nose a little each time its spring gives.
            let yaw = k as f32 * 1.7 + ((clock.seconds * 0.4 + k as f64).floor() * 0.35).sin() as f32 * 0.4;
            (Transform::from_translation(at).with_rotation(Quat::from_rotation_y(yaw)), TAG_TINT | 0xff_ffff)
        });
        put(&mut drawn, bodies[i], body);
        let light = one.and_then(|(k, at)| {
            let (at, bright) = (at + Vec3::Y * 0.34, flash(clock.seconds, k));
            let far = at.distance(view.eye);
            // Far away it would be less than a pixel.
            let size = bright * (far / 14.0).clamp(1.0, 5.0);
            let turn = Quat::from_rotation_y((view.eye.x - at.x).atan2(view.eye.z - at.z));
            (bright > 0.05).then(|| (Transform::from_translation(at).with_rotation(turn).with_scale(Vec3::splat(size)), 0))
        });
        put(&mut drawn, glints[i], light);
    }
}

/// A ring of radius 1 about the y axis, seen from all sides, with twelve lamps on it.
fn gate() -> (Mesh, Aabb) {
    const SIDES: usize = 24;
    const HIGH: f32 = 0.4;
    let mut out = Builder::default();
    let white = Paint::new(0xffffff, Layer::Plain);
    let at = |i: usize, r: f32, y: f32| {
        let (sin, cos) = (i as f32 / SIDES as f32 * std::f32::consts::TAU).sin_cos();
        Vec3::new(sin * r, y, cos * r)
    };
    let uv = [Vec2::ZERO; 4];
    for i in 0..SIDES {
        let j = i + 1;
        let band = [at(i, 1.0, 0.0), at(j, 1.0, 0.0), at(j, 1.0, HIGH), at(i, 1.0, HIGH)];
        let edge = [at(i, 1.0, HIGH), at(j, 1.0, HIGH), at(j, 0.95, HIGH), at(i, 0.95, HIGH)];
        let foot = edge.map(|p| p.with_y(0.03));
        for [a, b, c, d] in [band, edge, foot] {
            out.quad([a, b, c, d], uv, white);
            out.quad([b, a, d, c], uv, white);
        }
        if i % 2 == 0 {
            out.block(at(i, 0.985, HIGH), Vec3::new(0.035, 0.16, 0.035), white.code(LAMP));
        }
    }
    out.finish()
}

fn gates(
    mut commands: Commands,
    (stage, scene): (Res<Stage>, Res<Scene>),
    mut meshes: ResMut<Assets<Mesh>>,
    mut made: Local<Vec<Entity>>,
    mut drawn: Query<Pooled>,
) {
    if made.is_empty() {
        if !scene.gates.is_empty() {
            *made = pool(&mut commands, dress(&stage, &mut meshes, gate()), GATES);
        }
        return;
    }
    for (i, e) in made.iter().enumerate() {
        let new = scene.gates.get(i).map(|g| {
            let lies =
                if g.hoop { Quat::from_rotation_y(g.yaw) * Quat::from_rotation_x(std::f32::consts::FRAC_PI_2) } else { Quat::IDENTITY };
            let place =
                Transform::from_translation(g.at).with_rotation(lies).with_scale(Vec3::new(g.radius, (g.radius * 0.25).min(2.4), g.radius));
            (place, TAG_TINT | g.colour & 0xff_ffff)
        });
        put(&mut drawn, *e, new);
    }
}

/// A cone 0.7 m high round its foot, orange with two white bands.
fn cone() -> (Mesh, Aabb) {
    let mut out = Builder::default();
    let [orange, white, dark] = [0xe0_5a22, 0xf0_ece0, 0x2c_2a28].map(|hex| Paint::new(hex, Layer::Plain));
    out.block(Vec3::Y * 0.02, Vec3::new(0.38, 0.04, 0.38), dark);
    for (i, paint) in [orange, white, orange, white, orange].into_iter().enumerate() {
        let wide = 0.27 - 0.045 * i as f32;
        for turn in [0.0, std::f32::consts::FRAC_PI_4] {
            let half = Vec3::new(wide, 0.132, wide) / 2.0;
            out.cuboid(Vec3::Y * (0.105 + 0.13 * i as f32), half, Mat3::from_rotation_y(turn), 0x3f, paint, paint);
        }
    }
    out.finish()
}

/// A small red case with brass corners and a lamp, that somebody lost on the pontoon.
fn case() -> (Mesh, Aabb) {
    let mut out = Builder::default();
    let [red, brass] = [0xc8_3a2a, 0xd9_a63a].map(|hex| Paint::new(hex, Layer::Plain));
    out.block(Vec3::Y * 0.17, Vec3::new(0.56, 0.32, 0.34), red);
    out.block(Vec3::Y * 0.21, Vec3::new(0.58, 0.03, 0.36), brass);
    for x in [-0.27, 0.27] {
        for z in [-0.16, 0.16] {
            out.block(Vec3::new(x, 0.17, z), Vec3::new(0.05, 0.34, 0.05), brass);
        }
    }
    out.block(Vec3::Y * 0.38, Vec3::new(0.09, 0.09, 0.09), Paint::new(0xff_e09a, Layer::Plain).code(LAMP));
    out.finish()
}

fn cases(
    mut commands: Commands,
    (stage, scene): (Res<Stage>, Res<Scene>),
    mut meshes: ResMut<Assets<Mesh>>,
    mut made: Local<Vec<Entity>>,
    mut drawn: Query<Pooled>,
) {
    if made.is_empty() {
        if !scene.cases.is_empty() {
            *made = pool(&mut commands, dress(&stage, &mut meshes, case()), scene.cases.len());
        }
        return;
    }
    for (i, e) in made.iter().enumerate() {
        let place = |at: &Vec3| Transform::from_translation(*at).with_rotation(Quat::from_rotation_y(at.x * 1.3));
        put(&mut drawn, *e, scene.cases.get(i).map(|at| (place(at), TAG_TINT | 0xff_ffff)));
    }
}

/// They fall and roll rather than lie there at once.
fn cones(
    mut commands: Commands,
    (stage, scene, clock): (Res<Stage>, Res<Scene>, Res<Clock>),
    mut meshes: ResMut<Assets<Mesh>>,
    mut made: Local<Vec<Entity>>,
    mut drawn: Query<Pooled>,
) {
    if made.is_empty() {
        if !scene.cones.is_empty() {
            *made = pool(&mut commands, dress(&stage, &mut meshes, cone()), scene.cones.len());
        }
        return;
    }
    let part = 1.0 - (-9.0 * clock.dt).exp();
    for (i, e) in made.iter().enumerate() {
        let to = scene.cones.get(i).map(|(at, fell)| match fell {
            None => Transform::from_translation(*at),
            Some(way) => Transform::from_translation(*at + Vec3::Y * 0.15)
                .with_rotation(Quat::from_rotation_y(*way) * Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)),
        });
        let was = drawn.get(*e).ok().filter(|d| *d.2 == Visibility::Visible).map(|d| *d.0);
        let new = to.map(|to| match was {
            Some(was) if was.translation.distance_squared(to.translation) > 1e-5 => {
                Transform { translation: was.translation.lerp(to.translation, part), rotation: was.rotation.slerp(to.rotation, part), ..to }
            }
            _ => to,
        });
        put(&mut drawn, *e, new.map(|at| (at, TAG_TINT | 0xff_ffff)));
    }
}

#[cfg(test)]
mod tests;
