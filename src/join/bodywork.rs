//! Doors, bonnets, boots and overturned cars: core knows where people get in and how a car lies, and draws what stands open.

use super::{shapes::dress, solids};
use crate::{
    car::Car,
    collide::{Kind, Obb},
    core::{self, Between, Built, Fleet},
    doors::Entering,
    game::Game,
    look::*,
    sim::Knocked,
    stage::{self, CarParts, CutOpen, Drawn, Pieces, Stage},
};
use bevy::{camera::primitives::Aabb, mesh::MeshTag, platform::collections::HashMap, prelude::*};
use oc_bodywork::{
    BOOT, SLOTS,
    cut::{DoorAt, Panel, Part, Plan, Shell, Triangle, cut},
    swing::Hold,
    tip::Tip,
    wants::*,
};
use oc_contract::*;
use oc_economy::plugin::{Garaged, Mine};
use oc_hideouts::wants as hideouts;
use oc_police::wants::Overturned;
use oc_vehicles::{damage::Damage, dent::dent, facts};
use std::sync::Arc;

/// Wear of a side from which this may matter to a door.
const WORN: f32 = 0.4;
/// A door stands open so long after somebody got out.
const AJAR: f32 = 0.7;
/// Open cars are drawn as such up to here.
const NEAR: f32 = 70.0;
/// Torn off parts: how many lie about, for how long, and up to where.
const LOOSE: usize = 12;
const LIES: f64 = 40.0;
const LOST: f32 = 90.0;
/// More dents alone cut a body anew only so many seconds after the last time, and so many whole cars are kept cut.
const RECUT: f64 = 0.25;
const KNOWN: usize = 64;

pub struct BodyworkJoin;
impl Plugin for BodyworkJoin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Laid>().insert_resource(kept_clear());
        app.configure_sets(Update, AtCar.after(Between::Begin).before(hideouts::Hands).run_if(core::playing));
        app.add_systems(Update, (shapes.run_if(resource_added::<Fleet>), mirror, boxes).in_set(Between::Begin));
        app.add_systems(Update, (doors, answer, haul).in_set(Between::Answer));
        app.add_systems(Update, (lift.before(core::move_all), lay.after(core::carry_seated)).in_set(Between::Drive));
        let draw = (draw, swing, fly).chain().after(stage::show_cars).in_set(Phase::Show);
        app.add_systems(Update, draw.run_if(resource_exists::<Stage>).run_if(resource_exists::<Town>));
    }
}

/// At shop counters, front doors and the buyers of goods E is not for a boot that happens to be there.
fn kept_clear() -> KeptClear {
    let shops = oc_economy::shops::SHOPS.iter().map(|s| (s.counter, oc_economy::shops::REACH));
    let homes = oc_economy::estate::HOMES.iter().map(|h| (h.door, oc_economy::shops::REACH));
    let buyers = oc_hideouts::stash::BUYERS.iter().map(|b| (Vec2::new(b.1.x, b.1.z), 3.5));
    KeptClear(shops.chain(homes).chain(buyers).collect())
}

/// Where the bodies of all models open.
fn shapes(fleet: Res<Fleet>, mut shapes: ResMut<Shapes>) {
    for model in fleet.models.iter().filter(|m| m.bike.is_none()) {
        let mut shape = Shape { plan: Arc::default(), middle: (model.z[0] + model.z[1]) / 2.0, kilograms: model.tuning.mass };
        if let Some(f) = facts::find(&model.id).filter(|f| f.used_for != facts::Use::Army) {
            let doors: Vec<DoorAt> = f.doors.iter().map(|d| DoorAt { seat: d.seat, hinge: d.hinge, handle: d.handle }).collect();
            let shell =
                Shell { vertices: &model.vertices, size: model.size.into(), z: model.z, belly: f.belly, belt: f.belt, doors: &doors };
            shape.plan = Arc::new(Plan::of(&shell));
        }
        shapes.0.insert(model.id.clone(), shape);
    }
}

type CarNews = (Entity, &'static Car, &'static Built, Option<&'static Lying>);

/// What the crate knows of the cars. Only what changed is looked at.
fn mirror(
    mut commands: Commands,
    fleet: Option<Res<Fleet>>,
    garaged: Option<Res<Garaged>>,
    mut ids: ResMut<oc_bodywork::wants::Fleet>,
    mine: Query<(Entity, &Mine), Changed<Mine>>,
    mut sold: RemovedComponents<Mine>,
    damaged: Query<(Entity, &Damage, Option<&Bruises>), Changed<Damage>>,
    cars: Query<CarNews, Changed<Car>>,
) {
    for car in sold.read() {
        if let Ok(mut car) = commands.get_entity(car) {
            car.try_remove::<Owned>();
        }
    }
    for (car, id) in &mine {
        commands.entity(car).try_insert(Owned(id.0));
    }
    if let Some(garaged) = garaged.filter(|g| g.is_changed())
        && !ids.0.iter().eq(garaged.fleet.cars.iter().map(|c| &c.id))
    {
        ids.0 = garaged.fleet.cars.iter().map(|c| c.id).collect();
    }
    for (car, damage, known) in &damaged {
        let hard = damage.sides.iter().any(|s| *s >= WORN);
        if hard && known.is_none_or(|k| k.0 != damage.sides) {
            commands.entity(car).try_insert(Bruises(damage.sides));
        } else if !hard && known.is_some() {
            commands.entity(car).try_remove::<Bruises>();
        }
    }
    let Some(fleet) = fleet else { return };
    for (entity, car, built, known) in &cars {
        if !car.tip.over() {
            if known.is_some() {
                commands.entity(entity).try_remove::<(Lying, Overturned)>();
            }
            continue;
        }
        let model = &fleet.models[built.model];
        let lying = Lying {
            lie: car.tip.lie(),
            still: !car.tip.moves() || car.tip.heave.1 > 0.0,
            // Fallen over its right side, the roof points to the right.
            side: -car.tip.angle.signum(),
            half: car.plan(model).3,
        };
        if lying.still && known.is_none_or(|k| !k.still) {
            commands.entity(entity).try_insert(Overturned);
        }
        if known != Some(&lying) {
            commands.entity(entity).try_insert(lying);
        }
    }
}

fn boxes(theirs: Res<hideouts::Boxes>, mut ours: ResMut<Boxes>) {
    if theirs.is_changed() {
        *ours = Boxes { carried: theirs.carried.clone(), stowed: theirs.stowed.clone() };
    }
}
fn haul(mut asked: MessageReader<Haul>, mut to: MessageWriter<hideouts::Haul>) {
    to.write_batch(asked.read().map(|m| match m.clone() {
        Haul::Into(car) => hideouts::Haul::Into(car),
        Haul::OutOf(car) => hideouts::Haul::OutOf(car),
        Haul::New { car, name, worth } => hideouts::Haul::New { car, name, worth },
    }));
}

/// People open the doors they use.
fn doors(
    shapes: Res<Shapes>,
    entering: Query<&Entering>,
    mut out: MessageReader<GotOut>,
    bodies: Query<&Body>,
    vehicles: Query<&Vehicle>,
    mut open: MessageWriter<OpenPanel>,
) {
    let plan = |car: Entity| vehicles.get(car).ok().and_then(|v| shapes.0.get(&v.model));
    for e in &entering {
        if let Some((seat, side)) = e.door()
            && let Some(slot) = plan(e.car).and_then(|s| s.plan.door_for(seat, side))
        {
            open.write(OpenPanel { car: e.car, slot, seconds: 0.3 });
        }
    }
    for g in out.read() {
        let (Ok(who), Ok(car), Some(shape)) = (bodies.get(g.who), bodies.get(g.car), plan(g.car)) else { continue };
        let at = Quat::from_rotation_y(-car.yaw) * (who.at - car.at) + Vec3::Z * shape.middle;
        let near = |(slot, p): (usize, &Option<Panel>)| {
            let far = (p.as_ref()?.middle.z - at.z).abs();
            (slot < 4 && (slot % 2 == 0) == (at.x > 0.0) && far < 1.5).then_some((far, slot))
        };
        if let Some((_, slot)) = shape.plan.panels.iter().enumerate().filter_map(near).min_by(|a, b| a.0.total_cmp(&b.0)) {
            open.write(OpenPanel { car: g.car, slot, seconds: AJAR });
        }
    }
}

/// Cars that are pushed upright, set upright, or burn.
fn answer(
    (mut heave, mut upright, mut burn): (MessageReader<Heave>, MessageReader<Upright>, MessageReader<Catch>),
    mut cars: Query<(&mut Car, &mut Motion)>,
    mut damage: Query<&mut Damage>,
) {
    for h in heave.read() {
        if let Ok((mut car, mut motion)) = cars.get_mut(h.car) {
            // A little longer than a slow frame.
            car.tip.heave = (h.rate, 0.12);
            motion.set_if_neq(Motion::Free);
        }
    }
    for u in upright.read() {
        if let Ok((mut car, mut motion)) = cars.get_mut(u.0) {
            car.tip = Tip::default();
            motion.set_if_neq(Motion::Free);
        }
    }
    for c in burn.read() {
        if let Ok(mut d) = damage.get_mut(c.0) {
            d.ignite_for(9.0);
        }
    }
}

/// The floor of [`lay`] is there.
#[derive(Resource, Default)]
struct Laid(bool);

/// The top of a car under the player as a floor among the solids, only while figures are drawn: their feet look for it there.
fn lay(
    town: Option<ResMut<Town>>,
    game: Option<ResMut<Game>>,
    mut laid: ResMut<Laid>,
    player: Query<(&Body, &Knocked), (With<Player>, Without<Seated>)>,
) {
    if let (Some(mut town), Some(mut game), Ok((body, knocked))) = (town, game, player.single())
        && knocked.on_car
    {
        let floor = Obb::new(body.at - Vec3::Y * 0.05, Vec3::new(1.0, 0.1, 1.0), body.yaw, 0.0, Kind::Floor);
        solids::edit(&mut town, &mut game, |world| world.put(solids::key("car", 0), floor));
        laid.0 = true;
    }
}
/// Away with it before anybody moves, also when the player was thrown off, got in, or was taken elsewhere since.
fn lift(town: Option<ResMut<Town>>, game: Option<ResMut<Game>>, mut laid: ResMut<Laid>) {
    if let (Some(mut town), Some(mut game)) = (town, game)
        && std::mem::take(&mut laid.0)
    {
        solids::edit(&mut town, &mut game, |world| world.remove(solids::key("car", 0)));
    }
}

// ---- the picture --------------------------------------------------------------------------------------------------------

/// How a car with [`Panels`] is drawn now.
#[derive(Component, Default)]
struct Shown {
    open: [bool; SLOTS],
    torn: [bool; SLOTS],
    /// The version of the damage it was cut from.
    worn: u32,
    cut_at: f64,
    boxes: usize,
    /// Panels that hang on the car, and the boxes.
    flaps: Vec<Entity>,
}
/// A panel on its hinge.
#[derive(Component)]
struct Flap {
    slot: usize,
    pivot: Vec3,
}
/// A panel on its way to the ground, or there.
#[derive(Component)]
struct Off {
    middle: Vec3,
    inward: Vec3,
    velocity: Vec3,
    spin: Vec3,
    since: f64,
    lies: bool,
}

/// A body with its openings, and its panels.
type Sliced = (Drawn, [Option<Drawn>; SLOTS]);

fn sheet(outside: &[Triangle], inside: &[[Vec3; 3]], skin: usize) -> (Mesh, Aabb) {
    let mut b = Builder::default();
    let paint = Paint { colour: [255; 3], code: CAR, layer: Layer::Cars as u8 + skin as u8 };
    let dark = Paint::new(0x232428, Layer::Plain);
    for t in outside {
        b.triangle(t.map(|v| Vec3::new(v[0], v[1], v[2])), t.map(|v| Vec2::new(v[6], v[7])), paint);
    }
    for t in inside {
        b.triangle(*t, [Vec2::ZERO; 3], dark);
    }
    b.finish()
}

type OpenCar = (
    Entity,
    &'static Body,
    &'static Built,
    &'static Vehicle,
    Option<&'static Panels>,
    Option<&'static Damage>,
    &'static mut CarParts,
    Option<&'static mut Shown>,
);

/// Cuts the bodies of cars where something opens or tears off, at most one a frame, and makes them whole again.
fn draw(
    mut commands: Commands,
    (view, clock, fleet, stage): (Res<View>, Res<Clock>, Res<Fleet>, Res<Stage>),
    (pieces, shapes, boxes): (Res<Pieces>, Res<Shapes>, Res<Boxes>),
    mut meshes: ResMut<Assets<Mesh>>,
    mut known: Local<HashMap<(usize, [bool; SLOTS]), Sliced>>,
    mut carton: Local<Option<Drawn>>,
    mut cars: Query<OpenCar, Or<(With<Panels>, With<Shown>)>>,
    loose: Query<(Entity, &Off)>,
    bodies: Query<(&Transform, &MeshTag)>,
) {
    let mut lying = loose.iter().count();
    let mut cuts = 1;
    for (car, body, built, vehicle, panels, damage, mut parts, shown) in &mut cars {
        let Some(mut shown) = shown else {
            commands.entity(car).try_insert(Shown::default());
            continue;
        };
        let near = body.at.distance_squared(view.eye) < NEAR * NEAR;
        let open = panels.filter(|_| near).map_or([false; SLOTS], Panels::shows);
        let torn = panels.map_or([false; SLOTS], |p| p.all.map(|s| s.hold == Hold::Torn));
        let worn = damage.map_or(0, |d| d.version);
        let load = if open[BOOT] { boxes.stowed.iter().filter(|b| b.0 == car).count().min(2) } else { 0 };
        if open == [false; SLOTS] {
            shown.torn = torn;
            if shown.open != open {
                shown.flaps.drain(..).for_each(|f| commands.entity(f).try_despawn());
                (shown.open, shown.boxes) = (open, 0);
                // Whole again; its dents come back within a few frames.
                commands.entity(parts.body).try_insert(pieces.bodies[built.model].clone());
                commands.entity(car).try_remove::<CutOpen>();
                parts.worn = if damage.is_none_or(|d| d.dents.is_empty()) { worn } else { u32::MAX };
            }
            if panels.is_none() {
                commands.entity(car).try_remove::<Shown>();
            }
            continue;
        }
        let same = shown.open == open && shown.torn == torn && shown.boxes == load;
        if cuts == 0 || same && (shown.worn == worn || clock.seconds < shown.cut_at + RECUT) {
            continue;
        }
        let Some(shape) = shapes.0.get(&vehicle.model) else { continue };
        let model = &fleet.models[built.model];
        cuts -= 1;
        let mut slice = |vertices: &[[f32; 8]]| -> Sliced {
            let c = cut(vertices, &shape.plan, open);
            let flap = |p: &Option<Part>| p.as_ref().map(|p| sheet(&p.outside, &p.inside, built.model));
            let flaps = c.panels.each_ref().map(flap);
            (dress(&stage, &mut meshes, sheet(&c.body, &c.lining, built.model)), flaps.map(|f| f.map(|f| dress(&stage, &mut meshes, f))))
        };
        if known.len() >= KNOWN {
            known.clear();
        }
        let (whole, flaps) = match damage.filter(|d| !d.dents.is_empty()) {
            Some(d) => slice(&dent(&model.vertices, &d.dents, model.size.into())),
            None => known.entry((built.model, open)).or_insert_with(|| slice(&model.vertices)).clone(),
        };
        shown.flaps.drain(..).for_each(|f| commands.entity(f).try_despawn());
        commands.entity(parts.body).try_insert(whole);
        commands.entity(car).try_insert(CutOpen);
        parts.worn = worn;
        let Ok((at, tag)) = bodies.get(parts.body) else { continue };
        for (slot, (panel, drawn)) in shape.plan.panels.iter().zip(flaps).enumerate() {
            let (Some(panel), Some(drawn)) = (panel, drawn) else { continue };
            if !torn[slot] {
                let flap = Flap { slot, pivot: panel.pivot };
                shown.flaps.push(commands.spawn((drawn, tag.clone(), *at, Visibility::Inherited, flap, ChildOf(car))).id());
            } else if !shown.torn[slot] && lying < LOOSE {
                lying += 1;
                let turn = Quat::from_rotation_y(body.yaw);
                let place = Transform::from_translation(body.at).with_rotation(turn) * *at;
                let middle = place.transform_point(panel.middle);
                let away = place.rotation * -panel.inward;
                let off = Off {
                    middle: panel.middle,
                    inward: panel.inward,
                    velocity: body.velocity * 0.6 + away * 2.5 + Vec3::Y * 2.5,
                    spin: Vec3::new(2.0, 5.0 - slot as f32, 3.0),
                    since: clock.seconds,
                    lies: false,
                };
                let at = Transform::from_translation(middle - place.rotation * panel.middle).with_rotation(place.rotation);
                commands.spawn((drawn, tag.clone(), at, Visibility::Visible, off));
            }
        }
        if load > 0
            && let Some(lid) = &shape.plan.panels[BOOT]
        {
            let carton = carton.get_or_insert_with(|| {
                let mut b = Builder::default();
                b.block(Vec3::ZERO, Vec3::new(0.42, 0.3, 0.36), Paint::new(0xb58a4f, Layer::Plain));
                b.block(Vec3::Y * 0.151, Vec3::new(0.42, 0.004, 0.06), Paint::new(0xd8c8a0, Layer::Plain));
                dress(&stage, &mut meshes, b.finish())
            });
            let floor = facts::find(&model.id).map_or(0.4, |f| f.belly) + 0.42;
            for i in 0..load {
                let place = Vec3::new(0.24 - 0.48 * i as f32, floor.min(lid.middle.y), lid.middle.z + 0.42);
                let flap = Flap { slot: SLOTS, pivot: place };
                let tag = MeshTag::new(TAG_TINT | 0xff_ffff);
                shown.flaps.push(commands.spawn((carton.clone(), tag, *at, Visibility::Inherited, flap, ChildOf(car))).id());
            }
        }
        (shown.open, shown.torn, shown.worn, shown.boxes, shown.cut_at) = (open, torn, worn, load, clock.seconds);
    }
}

/// The panels on their hinges go with the body, and have its paint.
fn swing(
    shapes: Res<Shapes>,
    cars: Query<(&Panels, &Vehicle, &CarParts, &Shown)>,
    bodies: Query<(&Transform, &MeshTag), Without<Flap>>,
    mut flaps: Query<(&Flap, &mut Transform, &mut MeshTag)>,
) {
    for (panels, vehicle, parts, shown) in cars.iter().filter(|c| !c.3.flaps.is_empty()) {
        let (Ok((body, paint)), Some(shape)) = (bodies.get(parts.body), shapes.0.get(&vehicle.model)) else { continue };
        for flap in &shown.flaps {
            let Ok((flap, mut at, mut tag)) = flaps.get_mut(*flap) else { continue };
            let hinge = Transform::from_translation(flap.pivot);
            let Some(Some(panel)) = shape.plan.panels.get(flap.slot) else {
                *at = *body * hinge;
                continue;
            };
            let turned = hinge.with_rotation(panel.turn(panels.all[flap.slot].angle));
            *at = *body * turned * Transform::from_translation(-flap.pivot);
            tag.set_if_neq(paint.clone());
        }
    }
}

/// Torn off panels fall, lie, and go when nobody is near.
fn fly(
    mut commands: Commands,
    (clock, view, town): (Res<Clock>, Res<View>, Res<Town>),
    mut loose: Query<(Entity, &mut Off, &mut Transform)>,
) {
    for (e, mut off, mut at) in &mut loose {
        let middle = at.transform_point(off.middle);
        if clock.seconds > off.since + LIES || middle.distance_squared(view.eye) > LOST * LOST {
            commands.entity(e).try_despawn();
            continue;
        }
        if off.lies || clock.dt <= 0.0 {
            continue;
        }
        off.velocity.y -= 9.81 * clock.dt;
        let mut to = middle + off.velocity * clock.dt;
        let ground = town.solids.ground(Vec2::new(to.x, to.z), middle.y + 0.3, 0.0) + 0.05;
        let mut turn = Quat::from_scaled_axis(off.spin * clock.dt) * at.rotation;
        if to.y < ground {
            to.y = ground;
            if off.velocity.y < -2.5 {
                // It bounces once or twice, and slides.
                off.velocity = Vec3::new(off.velocity.x * 0.5, -off.velocity.y * 0.3, off.velocity.z * 0.5);
                off.spin *= 0.5;
            } else {
                // The outside is up.
                turn = Quat::from_rotation_arc((turn * off.inward).normalize(), Vec3::NEG_Y) * turn;
                off.lies = true;
            }
        }
        *at = Transform::from_translation(to - turn * off.middle).with_rotation(turn);
    }
}
