//! The arsenal in the joined game: what is thrown is drawn and heard, its blast is the vehicles' blast, the way of a throw is shown,
//! where somebody else's will end is marked in red, and the glass, the breath, the gas, the wheel and the parts for guns go to the
//! camera, the HUD and the shops.

use super::{
    scenes::Moves,
    shapes::{dress, ring_mesh},
};
use crate::{core::Between, game::Game, look::*, stage::Stage};
use bevy::{camera::visibility::NoFrustumCulling, mesh::MeshTag, prelude::*};
use oc_combat::{
    throw::{DOTS, Thing},
    wants::{self as combat, WheelView},
    wheel::NAMES,
};
use oc_contract::{Body, Clock, Held, Phase, Player, Shines, Town, View};
use oc_economy::{goods, plugin::Yours, wants as economy};
use oc_figures::wants as figures;
use oc_hideouts::wants as hideouts;
use oc_hud::{view::WheelShown, wants as hud};
use oc_sound::wants::Hum;
use oc_vehicles::wants as vehicles;
use oc_wardrobe::wants::{AskBoot, Together};
use oc_water::wants::AskLocker;

/// The dots on the way of a throw, and the ring where it comes down.
const WAY: u32 = 0xff_f0b8;
const END: u32 = 0xff_9a3c;
/// Get away from here.
const DANGER: u32 = 0xff_3524;
/// How many of those can be shown.
const DANGERS: usize = 3;

pub struct ArmsJoin;
impl Plugin for ArmsJoin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (blasts, flying, burning, parts, own_cars, boot, locker, cabinet, sold, clothes, room, looked).in_set(Between::Begin),
        )
        .add_systems(Update, (glass, wheel, breath, gas, fade).in_set(Between::Begin))
        .add_systems(Update, lamp.in_set(Phase::Show).run_if(resource_exists::<Town>))
        .add_systems(Update, way.in_set(Phase::Show).run_if(resource_exists::<Stage>.and_then(resource_exists::<Town>)));
    }
}

/// What goes off is a blast like that of a car: it hurts, breaks, frightens and is heard the same way.
fn blasts(mut asked: MessageReader<combat::Blast>, mut out: MessageWriter<vehicles::Blast>) {
    out.write_batch(asked.read().map(|b| vehicles::Blast { at: b.at, by: b.by, size: b.size }));
}

fn flying(mut commands: Commands, thrown: Query<(Entity, &combat::Flies), Changed<combat::Flies>>) {
    for (e, thing) in &thrown {
        commands.entity(e).try_insert((figures::Loose(thing.0.shape().into()), figures::Airborne));
        if thing.0 == Thing::Flare {
            commands.entity(e).try_insert(Hum { sound: "flare", volume: 1.0, pitch: 1.0 });
        }
    }
}

fn burning(mut commands: Commands, fires: Query<Entity, Added<combat::Burns>>) {
    for e in &fires {
        commands.entity(e).try_insert(Hum { sound: "fire", volume: 0.9, pitch: 1.0 });
    }
}

/// The gun shop sells a part only for a gun that takes it, and nothing that there is no room for.
fn parts(fits: Res<combat::Fits>, mut shop: ResMut<economy::GunParts>) {
    if fits.is_changed() {
        let combat::Fits { silencer, magazine, sight, lamp, room } = *fits;
        shop.0 = goods::Fits { silencer, magazine, sight, lamp, room };
    }
}

/// In the boots of the player's own cars weapons lie beside the clothes.
fn own_cars(mut commands: Commands, bought: Query<Entity, Added<Yours>>, mut sold: RemovedComponents<Yours>) {
    for car in &bought {
        commands.entity(car).try_insert(Together);
    }
    for car in sold.read() {
        if let Ok(mut car) = commands.get_entity(car) {
            car.try_remove::<Together>();
        }
    }
}
fn boot(mut asked: MessageReader<AskBoot>, mut open: MessageWriter<combat::OpenBoot>) {
    open.write_batch(asked.read().map(|_| combat::OpenBoot::Car));
}
fn locker(mut asked: MessageReader<AskLocker>, mut open: MessageWriter<combat::OpenBoot>) {
    open.write_batch(asked.read().map(|_| combat::OpenBoot::Boat));
}
fn cabinet(mut asked: MessageReader<economy::Cabinet>, mut open: MessageWriter<combat::OpenCabinet>) {
    open.write_batch(asked.read().map(|_| combat::OpenCabinet));
}
fn clothes(mut asked: MessageReader<combat::ClothesFromBoot>, mut open: MessageWriter<oc_wardrobe::wants::Open>) {
    open.write_batch(asked.read().map(|_| oc_wardrobe::wants::Open::Home));
}
fn sold(mut sold: MessageReader<economy::Sold>, mut stow: MessageWriter<combat::Stow>, mut bought: MessageWriter<combat::Bought>) {
    for s in sold.read() {
        if s.to_car {
            stow.write(combat::Stow { what: s.what.clone(), rounds: s.rounds, loose: s.loose });
        } else if !s.loose {
            bought.write(combat::Bought(s.what.clone()));
        }
    }
}

/// What lies on the counter of the gun shop.
#[derive(Component)]
struct OnCounter;

/// The weapon the player looks at in the gun shop lies on its side before them, the barrel along the counter.
fn looked(mut commands: Commands, now: Res<economy::Looked>, there: Query<Entity, With<OnCounter>>) {
    if !now.is_changed() || now.is_added() {
        return;
    }
    for e in &there {
        commands.entity(e).despawn();
    }
    if let Some(on) = now.0 {
        let turn = Quat::from_rotation_y(on.yaw) * Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
        let lies = Transform::from_translation(on.at).with_rotation(turn);
        commands.spawn((OnCounter, figures::Loose(on.weapon.into()), figures::Airborne, lies));
    }
}

/// From the counter of the gun shop one carries things this far out to the car, metres.
const CARRY: f32 = 45.0;

/// The gun shop hears whether an own car stands near, and what goes into its boot.
fn room(
    has: Res<combat::BootRoom>,
    me: Query<&Body, With<Player>>,
    cars: Query<&Body, (With<Together>, Without<Player>)>,
    mut shop: ResMut<economy::Boot>,
) {
    // Bicycles and motorcycles have none.
    let near = me.iter().any(|m| cars.iter().any(|c| c.half.x > 0.6 && c.at.distance(m.at) < CARRY));
    if shop.near != near {
        shop.near = near;
    }
    if has.is_changed() {
        let combat::BootRoom { weapons, vests, rounds, thrown } = has.clone();
        shop.room = goods::Room { weapons, vests, rounds, thrown };
    }
}

/// Behind the glass the camera is at the player's eye, so their figure is not drawn.
fn glass(
    mut commands: Commands,
    scope: Res<combat::Scope>,
    mut game: ResMut<Game>,
    mut drawn: ResMut<hud::Scope>,
    me: Query<Entity, With<Player>>,
) {
    if scope.is_changed() {
        game.eye.scope = scope.0;
        drawn.set_if_neq(hud::Scope(scope.0.is_some()));
        for e in &me {
            if scope.0.is_some() {
                commands.entity(e).try_insert(figures::Unseen);
            } else {
                commands.entity(e).try_remove::<figures::Unseen>();
            }
        }
    }
}

/// The bar shows while the breath is held or has not come back yet.
fn breath(now: Res<combat::Breathing>, mut bars: ResMut<hud::Bars>) {
    if !now.is_changed() {
        return;
    }
    match now.0.filter(|b| b.held || b.left < 1.0) {
        Some(b) => _ = bars.0.insert("breath", hud::Bar { text: "BREATH".into(), fill: b.left, good: b.held }),
        None => _ = bars.0.remove("breath"),
    }
}

fn gas(now: Res<combat::Choked>, mut veil: ResMut<hud::Veil>) {
    if now.is_changed() {
        veil.set_if_neq(hud::Veil(now.0));
    }
}

/// A cut between two holes of the golf: the leisure game says how dark the picture is.
fn fade(now: Res<oc_leisure::wants::Fade>, mut shown: ResMut<hud::Fade>) {
    if now.is_changed() {
        shown.set_if_neq(hud::Fade(now.0));
    }
}

fn wheel(now: Res<combat::WheelNow>, mut shown: ResMut<hud::Wheel>) {
    if now.is_changed() {
        shown.set_if_neq(hud::Wheel(now.0.as_ref().map(label)));
    }
}

/// The wheel in words.
fn label(w: &WheelView) -> WheelShown {
    let mut fields = [("", false); NAMES.len()];
    for (i, f) in fields.iter_mut().enumerate() {
        // Bare hands are always there.
        *f = (w.fields[i].map_or(NAMES[i], |v| v.name), i == 0 || w.fields[i].is_some());
    }
    let Some(at) = w.fields.get(w.at).copied().flatten() else {
        let name = NAMES.get(w.at).copied().unwrap_or_default();
        let count = if w.at == 0 { "Nothing in hand" } else { "None" };
        return WheelShown { at: w.at, fields, name: name.into(), count: count.into(), ..WheelShown::default() };
    };
    let mut count = match at {
        v if v.thrown => format!("x{}", v.loaded),
        // A club has no rounds.
        v if v.loaded + v.spare == 0 && w.at == 1 => String::new(),
        v => format!("{} / {}", v.loaded, v.spare),
    };
    if at.silenced {
        count += ", silenced";
    }
    let hint = if at.of > 1 { format!("{{last-weapon}}: another, {} here", at.of) } else { String::new() };
    WheelShown { at: w.at, fields, name: at.name.into(), count, hint, ..WheelShown::default() }
}

/// The colour of the lamp on the player's gun, which also tells it from all others in the list.
const BEAM: u32 = 0xfdf4e2;
/// How far it throws its light, how much of the ground that lights, and how far before a wall it stops.
const THROWS: f32 = 9.0;
const REACH: f32 = 5.5;
const BEFORE: f32 = 0.8;

/// Where the light of a lamp that shines from `chest` along `way` lies: near what it falls on, or in the air some steps ahead.
fn falls(chest: Vec3, way: Vec3, free: f32, feet: f32) -> Vec3 {
    let at = chest + way * (free - BEFORE).clamp(0.4, 6.0);
    // A light on the ground itself would light nothing.
    at.with_y(at.y.max(feet + 1.0))
}

/// The lamp on the player's gun lights what is ahead. It stands at the front of the list, the end belongs to the city's lamps.
fn lamp(
    town: Res<Town>,
    view: Res<View>,
    held: Res<Held>,
    me: Query<&Body, (With<Player>, With<Shines>)>,
    mut lamps: ResMut<hideouts::Lamps>,
) {
    let now = me.iter().next().map(|body| {
        let chest = body.at + Vec3::Y * 1.3;
        let way = if held.aiming { view.forward } else { Vec3::new(body.yaw.sin(), -0.1, body.yaw.cos()) }.normalize_or(Vec3::Z);
        falls(chest, way, town.solids.sweep(chest, way, THROWS, 0.0), body.at.y)
    });
    let there = lamps.0.iter().position(|l| l.colour == BEAM);
    match (now, there) {
        (Some(at), Some(i)) if lamps.0[i].at.distance(at) > 0.02 => lamps.0[i].at = at,
        (Some(at), None) => lamps.0.insert(0, hideouts::Lamp { at, reach: REACH, colour: BEAM }),
        (None, Some(i)) => _ = lamps.0.remove(i),
        _ => {}
    }
}

/// The way of a throw while the arm is back: a fixed row of dots and a ring, and the red rings where somebody else's will end. Made
/// with the first of either and hidden in between.
fn way(
    mut commands: Commands,
    stage: Res<Stage>,
    (aimed, incoming): (Res<combat::Aimed>, Res<combat::Incoming>),
    clock: Res<Clock>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut pool: Local<Vec<Entity>>,
    mut drawn: Query<(&mut Transform, &mut Visibility)>,
) {
    if pool.is_empty() {
        if aimed.0.is_none() && incoming.0[0].is_none() {
            return;
        }
        let mut out = Builder::default();
        out.block(Vec3::ZERO, Vec3::splat(0.07), Paint::new(0xffffff, Layer::Plain));
        let dot = dress(&stage, &mut meshes, out.finish());
        let ring = dress(&stage, &mut meshes, ring_mesh());
        for i in 0..=DOTS + DANGERS {
            let (part, colour) = match i {
                ..DOTS => (dot.clone(), WAY),
                DOTS => (ring.clone(), END),
                _ => (ring.clone(), DANGER),
            };
            let parts = (part, NoFrustumCulling, MeshTag::new(TAG_TINT | colour), Transform::IDENTITY, Visibility::Hidden, Moves);
            pool.push(commands.spawn(parts).id());
        }
        return;
    }
    // Not `is_changed`: the pool came a frame after the first way.
    for (i, e) in pool.iter().enumerate() {
        let Ok((mut at, mut visible)) = drawn.get_mut(*e) else { continue };
        let place = match i {
            ..DOTS => aimed.0.as_ref().and_then(|a| a.dots.get(i).copied().filter(|_| i < a.count)),
            DOTS => aimed.0.as_ref().and_then(|a| a.end),
            _ => incoming.0[i - DOTS - 1],
        };
        let Some(place) = place else {
            visible.set_if_neq(Visibility::Hidden);
            continue;
        };
        let size = match i {
            ..DOTS => Vec3::ONE,
            DOTS => Vec3::new(0.4, 0.25, 0.4),
            // It beats, so that it is seen from the corner of the eye.
            _ => Vec3::new(1.0, 0.4, 1.0) * (0.75 + 0.2 * (clock.seconds * 9.0).sin() as f32),
        };
        at.set_if_neq(Transform::from_translation(place).with_scale(size));
        visible.set_if_neq(Visibility::Visible);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oc_city::collide::{Kind, Obb, World as Solids};
    use oc_combat::wants::FieldView;
    use std::sync::Arc;

    #[test]
    fn the_lamp_on_a_gun_lights_what_is_ahead_and_stops_at_a_wall() {
        let mut app = App::new();
        app.init_resource::<View>().init_resource::<Held>().init_resource::<hideouts::Lamps>().add_systems(Update, lamp);
        let city = oc_city::export::City { tiles: vec![], parking: vec![], spawn: [0.0; 3], spawn_yaw: 0.0 };
        let wall = Obb::new(Vec3::new(4.0, 2.0, 0.0), Vec3::new(0.4, 4.0, 6.0), 0.0, 0.0, Kind::Solid);
        app.insert_resource(Town { city: Arc::new(city), solids: Arc::new(Solids::from_boxes(vec![wall])), folder: "none".into() });
        let bulb = hideouts::Lamp { at: Vec3::ZERO, reach: 6.0, colour: 0xffe2a8 };
        app.world_mut().resource_mut::<hideouts::Lamps>().0 = vec![bulb];
        let me = app.world_mut().spawn((Player, Body::default())).id();
        let seen = |app: &mut App| {
            app.update();
            app.world().resource::<hideouts::Lamps>().0.clone()
        };
        assert_eq!(seen(&mut app), [bulb], "it does not burn");
        app.world_mut().entity_mut(me).insert(Shines);
        let all = seen(&mut app);
        assert!(all.len() == 2 && all[1] == bulb && all[0].at.z > 4.0 && all[0].at.y >= 1.0, "{all:?}");
        // Turned to the wall, whose near side is at 3.8.
        app.world_mut().get_mut::<Body>(me).unwrap().yaw = std::f32::consts::FRAC_PI_2;
        let all = seen(&mut app);
        assert!(all.len() == 2 && (2.0..3.8).contains(&all[0].at.x), "{all:?}");
        // Aiming it goes where the view goes.
        app.world_mut().resource_mut::<Held>().aiming = true;
        app.world_mut().resource_mut::<View>().forward = Vec3::NEG_Z;
        assert!(seen(&mut app)[0].at.z < -4.0);
        app.world_mut().entity_mut(me).remove::<Shines>();
        assert_eq!(seen(&mut app), [bulb]);
    }

    #[test]
    fn the_wheel_says_what_is_in_it() {
        let gun = FieldView { id: "smg", name: "Wasp", loaded: 30, spare: 90, thrown: false, silenced: true, of: 2 };
        let mut fields = [None; NAMES.len()];
        fields[3] = Some(gun);
        fields[7] = Some(FieldView { id: "grenade", name: "Pip", loaded: 4, spare: 0, thrown: true, silenced: false, of: 1 });
        let say = |at: usize| label(&WheelView { at, fields });
        assert_eq!((say(3).name.as_str(), say(3).count.as_str()), ("Wasp", "30 / 90, silenced"));
        assert!(say(3).hint.contains("{last-weapon}") && say(7).hint.is_empty());
        assert_eq!((say(7).count.as_str(), say(0).fields[0].1, say(4).fields[4].1), ("x4", true, false));
    }
}
