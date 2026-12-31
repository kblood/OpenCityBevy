//! Public transport in the joined game: its ferry gets a course, its drivers see the traffic lights, and the cars of the Hangline, the
//! numbers on the buses and the lamps of the stations are drawn here. The stations themselves are built in [`super::solids`] and
//! [`super::shapes`]; the player's mark goes from the map to the phone, whose taxi drives there. Whoever drives a bus as work has a goal,
//! a mark and a row on the phone.

use super::{shapes::dress, solids};
use crate::{
    collide::{Kind, Obb},
    core::{self, Between},
    game::{Game, Ride},
    look::*,
    stage::{CarParts, Drawn, Patch, Stage},
};
use bevy::{camera::primitives::Aabb, mesh::MeshTag, prelude::*};
use oc_contract::{Blip, BlipIcon, Blips, Body, Goal, Phase, Player, Town};
use oc_hud::wants::Marker;
use oc_missions::wants::{AppOpened, MapMark, PhoneApp, PhoneApps, Ring, Rings};
use oc_sound::wants::Hum;
use oc_traffic::wants::{Lamp, Signals};
use oc_transit::{
    bus, depot, ferry, numbers,
    tram::{self, CAR, CAR_MIDDLE, Slab, TRACK},
    wants::{AskWork, Elsewhere, Hangline, Hangs, Lights, Shows, Steer, Work, WorkGoal},
};
use oc_water::wants::{Lawful, Sail};
use std::collections::HashMap;

/// So near a standing car of the Hangline is solid.
const NEAR: f32 = 150.0;

pub struct TransitJoin;
impl Plugin for TransitJoin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (courses, lamps, mark).in_set(Between::Begin))
            // The camera writes its own rows first.
            .add_systems(Update, row.after(Between::Begin).before(Phase::Think))
            .add_systems(Update, (hulls, goal, opened).in_set(Between::Answer))
            .add_systems(
                Update,
                camera.after(super::water::ride).before(core::follow_player).in_set(Between::Drive).run_if(resource_exists::<Town>),
            )
            .add_systems(
                Update,
                (glows, hang, digits).in_set(Phase::Show).run_if(resource_exists::<Stage>.and_then(resource_exists::<Town>)),
            );
    }
}

// ---- to the others ------------------------------------------------------------------------------------------------------

/// The ferry's skipper steers it as the water's own boats are steered.
fn courses(
    mut commands: Commands,
    mut boats: Query<(Entity, &Steer, Option<&mut Sail>), Changed<Steer>>,
    mut done: RemovedComponents<Steer>,
) {
    for (boat, s, sail) in &mut boats {
        let new = Sail { to: s.to, pace: s.pace, stop: s.stop };
        match sail {
            Some(mut sail) => _ = sail.set_if_neq(new),
            None => _ = commands.entity(boat).try_insert((new, Lawful)),
        }
    }
    for boat in done.read() {
        if let Ok(mut boat) = commands.get_entity(boat) {
            boat.try_remove::<(Sail, Lawful)>();
        }
    }
}

fn seen(lamp: Lamp) -> bus::Lamp {
    match lamp {
        Lamp::Red => bus::Lamp::Red,
        Lamp::Amber => bus::Lamp::Amber,
        Lamp::Green => bus::Lamp::Green,
        Lamp::Left => bus::Lamp::Left,
    }
}

/// What the bus drivers see of the traffic lights. A junction without lights is always green.
fn lamps(signals: Option<Res<Signals>>, mut lights: ResMut<Lights>, mut places: Local<Vec<Option<usize>>>) {
    let Some(signals) = signals.filter(|s| !s.junctions.is_empty()) else { return };
    if lights.junctions.is_empty() {
        return;
    }
    if places.len() != lights.junctions.len() {
        *places = lights.junctions.iter().map(|id| signals.junctions.iter().position(|j| j.id == *id)).collect();
        lights.lamps = vec![[bus::Lamp::Green; 4]; places.len()];
    }
    for (i, place) in places.iter().enumerate() {
        let Some(junction) = place.and_then(|p| signals.junctions.get(p)) else { continue };
        let now = junction.lamps.map(seen);
        if lights.lamps.get(i).is_some_and(|old| *old != now) {
            lights.lamps[i] = now;
        }
    }
}

fn mark(marker: Res<Marker>, mut mark: ResMut<MapMark>) {
    mark.set_if_neq(MapMark(marker.0));
}

/// A car of the Hangline is solid while it stands at a station near the player, unless they are in it.
fn hulls(
    hang: Res<Hangline>,
    (town, game): (Option<ResMut<Town>>, Option<ResMut<Game>>),
    player: Query<(&Body, Option<&Hangs>), With<Player>>,
    mut stands: Local<[Option<usize>; 2]>,
) {
    let (Some(mut town), Some(mut game), Ok((body, rides))) = (town, game, player.single()) else { return };
    for (i, old) in stands.iter_mut().enumerate() {
        let car = tram::car(i, hang.clock);
        let station = car.at.map(|a| a.0);
        let near = hang.open && (car.x - body.at.x).abs() < NEAR && body.at.z.abs() < NEAR && rides.is_none_or(|h| h.car != i);
        let now = station.filter(|_| near);
        if *old == now {
            continue;
        }
        *old = now;
        let key = solids::key("transit/car", i);
        solids::edit(&mut town, &mut game, |world| match now {
            Some(_) => {
                let middle = Vec3::new(car.x, CAR_MIDDLE, tram::side(i) * TRACK);
                world.put(key, Obb::new(middle, CAR, 0.0, 0.0, Kind::Solid));
            }
            None => world.remove(key),
        });
    }
}

/// Along the outer side of the car, so that one sees both the car and the street.
fn camera(mut game: ResMut<Game>, hang: Res<Hangline>, player: Query<(&Body, &Hangs), With<Player>>) {
    let Ok((body, hangs)) = player.single() else { return };
    let car = tram::car(hangs.car, hang.clock);
    let out = tram::side(hangs.car) * (TRACK + CAR.z / 2.0 + 1.3);
    let at = Vec3::new(body.at.x, body.at.y, out);
    game.ride = Some(Ride { at, yaw: body.yaw, velocity: Vec3::X * car.speed, up: 1.5, back: 6.5 });
}

// ---- work in a bus ------------------------------------------------------------------------------------------------------

/// Our row among the jobs on the phone.
const APP: &str = "work/bus";
const RING: u32 = 0x2f_8f95;

fn row(work: Res<Work>, mut phone: ResMut<PhoneApps>) {
    let there = phone.0.iter().position(|a| a.id == APP);
    if there.is_some_and(|i| phone.0[i].note == work.note) {
        return;
    }
    let new = PhoneApp { id: APP.into(), name: "Bus driver".into(), right: work.right.clone(), note: work.note.clone(), why: None };
    match there {
        Some(i) => phone.0[i] = new,
        None => phone.0.push(new),
    }
}

fn opened(mut opened: MessageReader<AppOpened>, mut ask: MessageWriter<AskWork>) {
    ask.write_batch(opened.read().filter(|o| o.id == APP).map(|_| AskWork));
}

/// Missions have cleared the goal, the rings and their own marks in this frame; what they show themselves goes first. The mark has a
/// name of theirs, so that it is cleared with them and followed like them.
fn goal(work: Res<WorkGoal>, mut elsewhere: ResMut<Elsewhere>, mut goal: ResMut<Goal>, mut rings: ResMut<Rings>, mut blips: ResMut<Blips>) {
    elsewhere.set_if_neq(Elsewhere(!goal.text.is_empty()));
    let Some(aim) = work.0.as_ref().filter(|_| !elsewhere.0) else { return };
    *goal = Goal { text: aim.text.clone(), seconds_left: aim.left, count: aim.count };
    rings.0.push(Ring { at: aim.at, radius: 3.0, colour: RING });
    blips.0.insert("missions/goal/bus".into(), Blip { at: aim.at, icon: BlipIcon::Goal, far: true });
}

// ---- the picture --------------------------------------------------------------------------------------------------------

/// The lamps of the stations and the landings: they glow when the street lamps do.
fn glows(mut commands: Commands, hang: Res<Hangline>, stage: Res<Stage>, mut meshes: ResMut<Assets<Mesh>>, mut done: Local<bool>) {
    if !hang.open || std::mem::replace(&mut *done, true) {
        return;
    }
    for (_, slabs) in tram::blocks().into_iter().chain(ferry::blocks()).chain(depot::blocks()) {
        let Some((shape, centre)) = lit(&slabs) else { continue };
        let patch = Patch { centre, detail: false, gone: false };
        commands.spawn((dress(&stage, &mut meshes, shape), MeshTag::new(0), patch, Transform::IDENTITY, Visibility::Hidden));
    }
}

fn lit(slabs: &[Slab]) -> Option<((Mesh, Aabb), Vec2)> {
    let mut out = Builder::default();
    let mut centre = None;
    for s in slabs.iter().filter(|s| s.lit) {
        out.block(s.at, s.size, Paint::new(s.colour, Layer::Plain).code(LAMP));
        centre.get_or_insert(Vec2::new(s.at.x, s.at.z));
    }
    centre.map(|c| (out.finish(), c))
}

/// Which of the two cars of the Hangline.
#[derive(Component)]
struct Cabin(usize);

/// Makes the two cars when the line opens, and puts them where the line's clock says.
fn hang(
    mut commands: Commands,
    hang: Res<Hangline>,
    stage: Res<Stage>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut cabins: Query<(&Cabin, &mut Transform, &mut Hum)>,
    mut made: Local<bool>,
) {
    if !hang.open {
        return;
    }
    let place = |i: usize| Transform::from_xyz(tram::car(i, hang.clock).x, CAR_MIDDLE, tram::side(i) * TRACK);
    if !std::mem::replace(&mut *made, true) {
        let drawn = dress(&stage, &mut meshes, cabin());
        for i in 0..2 {
            let hum = Hum { sound: "tram", volume: 0.0, pitch: 1.0 };
            commands.spawn((drawn.clone(), MeshTag::new(TAG_TINT | 0xff_ffff), Cabin(i), place(i), hum, Visibility::Visible));
        }
    }
    for (cabin, mut at, mut hum) in &mut cabins {
        at.set_if_neq(place(cabin.0));
        // Silent at a station, and higher the faster it goes; 14 metres a second is all it does.
        let pace = (tram::car(cabin.0, hang.clock).speed.abs() / 14.0).min(1.0);
        (hum.volume, hum.pitch) = (pace.sqrt(), 0.8 + 0.25 * pace);
    }
}

/// A car of the line about its middle: open windows all round, benches along the sides, and two hangers up to the beam.
fn cabin() -> (Mesh, Aabb) {
    let mut out = Builder::default();
    let mut put = |x: f32, y: f32, z: f32, size: [f32; 3], colour: u32, code: u8| {
        out.block(Vec3::new(x, y, z), size.into(), Paint::new(colour, Layer::Plain).code(code));
    };
    let (long, high, wide) = (CAR.x, CAR.y / 2.0, CAR.z);
    const SHELL: u32 = 0x2f_8f95;
    const CREAM: u32 = 0xf0_e6cc;
    const STEEL: u32 = 0x4a_5056;
    put(0.0, 0.08 - high, 0.0, [long, 0.16, wide], STEEL, PLAIN);
    put(0.0, high - 0.1, 0.0, [long, 0.2, wide], CREAM, PLAIN);
    put(0.0, high - 0.23, 0.0, [6.4, 0.05, 0.24], 0xff_ffff, LAMP);
    for z in [-1.0, 1.0] {
        let side = z * (wide / 2.0 - 0.04);
        put(0.0, -0.7, side, [long, 0.88, 0.08], SHELL, PLAIN);
        put(0.0, -0.2, side, [long, 0.12, 0.09], CREAM, PLAIN);
        put(0.0, -0.66, z * wide / 2.0, [1.5, 0.94, 0.05], CREAM, PLAIN);
        for x in [-4.4, -2.6, -0.78, 0.78, 2.6, 4.4] {
            put(x, 0.48, side, [0.12, 1.26, 0.08], SHELL, PLAIN);
        }
        for x in [-2.7, 2.7] {
            put(x, -0.72, z * 0.72, [3.0, 0.08, 0.5], 0xd8_8a3c, PLAIN);
            put(x, -0.94, z * 0.72, [2.8, 0.4, 0.1], STEEL, PLAIN);
        }
        // The ends: a wall to the breast, and lamps to see it come by.
        put(z * (long / 2.0 - 0.04), -0.65, 0.0, [0.08, 1.0, wide - 0.16], SHELL, PLAIN);
        for lamp in [-0.7, 0.7] {
            put(z * (long / 2.0 + 0.01), -0.7, lamp, [0.06, 0.2, 0.34], 0xff_ffff, LAMP);
        }
        // The hangers, and the bogies under the beam.
        put(z * 2.8, high + 0.25, 0.0, [0.4, 0.5, 0.3], STEEL, PLAIN);
        put(z * 2.8, high + 0.52, 0.0, [1.5, 0.14, 0.56], STEEL, PLAIN);
        // To hold on to.
        put(0.0, 0.82, z * 0.42, [long - 0.6, 0.04, 0.04], CREAM, PLAIN);
    }
    out.finish()
}

#[derive(Component)]
struct Numbered;

/// The line's number on every bus: over the windscreen, at the back, and beside the front door.
fn digits(
    mut commands: Commands,
    stage: Res<Stage>,
    mut meshes: ResMut<Assets<Mesh>>,
    new: Query<(Entity, &Shows, &CarParts), Without<Numbered>>,
    mut known: Local<HashMap<u16, Drawn>>,
) {
    for (car, shows, parts) in &new {
        let drawn = known.entry(shows.0).or_insert_with(|| dress(&stage, &mut meshes, boards(shows.0))).clone();
        commands.entity(car).try_insert(Numbered);
        commands.spawn((drawn, MeshTag::new(TAG_TINT | 0xff_ffff), Transform::IDENTITY, Visibility::Inherited, ChildOf(parts.body)));
    }
}

fn boards(number: u16) -> (Mesh, Aabb) {
    let mut out = Builder::default();
    let amber = Paint::new(0xff_b038, Layer::Plain).code(LAMP);
    // Middle of each board, the side of a square, and what is to the reader's right.
    let front = (Vec3::new(0.0, 2.62, 6.01), 0.07, Vec3::X);
    let back = (Vec3::new(0.0, 2.63, -6.01), 0.06, Vec3::NEG_X);
    let door = (Vec3::new(-1.285, 2.66, 3.4), 0.07, Vec3::Z);
    for (middle, size, right) in [front, back, door] {
        for [x, y, wide] in numbers::strokes(number, size) {
            let thin = Vec3::ONE - right.abs() - Vec3::Y;
            out.block(middle + right * x + Vec3::Y * y, right.abs() * wide + Vec3::Y * size * 0.9 + thin * 0.03, amber);
        }
    }
    out.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_drawn_is_as_large_as_the_rules_say() {
        let (_, bounds) = cabin();
        let (low, high) = (bounds.center - bounds.half_extents, bounds.center + bounds.half_extents);
        assert!((high.x - low.x - CAR.x).abs() < 0.15 && (high.z - low.z - CAR.z).abs() < 0.15, "{low} {high}");
        // The floor is the lowest part, and the bogies reach the beam.
        let beam = tram::blocks()
            .iter()
            .filter(|b| b.0.contains("/beam/"))
            .flat_map(|b| &b.1)
            .map(|s| s.at.y - s.size.y / 2.0)
            .filter(|y| *y > 7.0)
            .fold(f32::INFINITY, f32::min);
        assert!((low.y + CAR.y / 2.0).abs() < 0.01 && (CAR_MIDDLE + high.y - beam).abs() < 0.03, "{low} {high} {beam}");
        // A bus's numbers stick to its skin.
        let model = oc_vehicles::facts::of(bus::MODEL);
        let (_, bounds) = boards(10);
        assert_eq!(model.id, bus::MODEL);
        assert!(bounds.half_extents.z < model.size.z / 2.0 + 0.05 && bounds.center.y + bounds.half_extents.y < model.size.y);
        assert!(tram::blocks().iter().filter(|b| lit(&b.1).is_some()).count() == 6 && ferry::blocks().iter().all(|b| lit(&b.1).is_some()));
    }

    /// The ferry across the bay with its real hull and the water's pilot: there and back twice, past the piers without a scratch, and as
    /// fast as the board says.
    #[test]
    fn the_ferry_across_the_bay_keeps_its_time() {
        use oc_water::boat::{self, Boat, Model, News};
        let file = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/boats/heron_cruiser.json");
        let m = Model::read(&std::fs::read_to_string(file).unwrap()).unwrap();
        let sea = oc_water::water::Sea::new(40.0, Vec2::new(2.0, 1.0), 0.0, 1.0);
        let pace = ferry::FERRIES[1].pace;
        let (from, to) = (&ferry::LANDINGS[3], &ferry::LANDINGS[4]);
        let mut b = Boat::new(from.berth, std::f32::consts::FRAC_PI_2, &sea);
        let (mut trip, mut news) = (ferry::Trip::new(1), Vec::new());
        for goal in [to, from, to, from] {
            let (said, mut seconds, mut near) = (trip.eta(trip.to()), 0.0, f32::MAX);
            loop {
                let at = Vec2::new(b.at.x, b.at.z);
                near = near.min(at.distance(goal.berth));
                if at.distance(goal.berth) < 4.5 && b.speed().abs() < 1.0 {
                    break;
                }
                assert!(seconds < 300.0, "to {}: at {at} after {seconds} s, was {near} m near", goal.name);
                let helm = oc_water::pilot::pilot(&Sail { to: trip.course(at), pace, stop: 2.0 }, &b, &m, &[]);
                for _ in 0..(0.1 / boat::STEP).round() as u32 {
                    b.step(&m, &helm, [true, true, false, false], &sea, &mut news);
                }
                seconds += 0.1;
            }
            assert!((seconds - said).abs() < 25.0, "to {}: {seconds} s, the board said {said}", goal.name);
            trip.arrive();
            // It lies there while people board, and is held at its place.
            for _ in 0..220 {
                let helm = oc_water::pilot::pilot(&Sail { to: goal.berth, pace, stop: 2.0 }, &b, &m, &[]);
                for _ in 0..(0.1 / boat::STEP).round() as u32 {
                    b.step(&m, &helm, [true, true, false, false], &sea, &mut news);
                }
            }
            trip.stands = 0.0;
            // Whoever stands on the stage can step aboard, and off again.
            let across = (Vec2::new(b.at.x, b.at.z) - goal.stage).dot(goal.out());
            assert!((3.0..5.2).contains(&across), "it lies {across} m off {}", goal.name);
        }
        assert!(news.iter().all(|n| !matches!(n, News::Hit { .. })), "{news:?}");
    }
}
