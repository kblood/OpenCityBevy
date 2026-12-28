//! Doors, bonnets, boots and overturned cars: core knows where people get in and how a car lies, and draws what stands open.

use super::{
    scenes::Moves,
    shapes::dress,
    solids,
    tuned::{self, Coated, Outfit},
};
use crate::{
    car::{Car, Model},
    collide::{Kind, Obb},
    core::{self, Between, Built, Fleet},
    doors::{Entering, Leaving},
    game::Game,
    look::*,
    sim::Knocked,
    stage::{self, CarParts, CutOpen, Drawn, Pieces, Stage},
};
use bevy::{camera::primitives::Aabb, mesh::MeshTag, platform::collections::HashMap, prelude::*};
use oc_bodywork::{
    BOOT, SLOTS,
    cut::{Cut, DoorAt, Lined, Panel, Plan, Shell, Stuff, Triangle, carries, cut},
    swing::Hold,
    tip::Tip,
    wants::*,
};
use oc_combat::{trace::Leaf, wants as combat};
use oc_contract::*;
use oc_economy::plugin::{Garaged, Mine, Yours};
use oc_hideouts::wants as hideouts;
use oc_people::wants::Opened;
use oc_police::wants::{self as police, Overturned};
use oc_rescue::wants::Overturned as RescueOverturned;
use oc_vehicles::{damage::Damage, facts};
use std::{borrow::Cow, sync::Arc};

mod piece;
mod scraps;
#[cfg(test)]
mod tests;
mod underside;
pub(crate) use scraps::Off;

/// Wear of a side from which this may matter to a door.
const WORN: f32 = 0.4;
/// A door stands open so long after somebody got out.
const AJAR: f32 = 0.9;
/// Open cars are drawn as such up to here.
const NEAR: f32 = 70.0;
/// Torn off parts: how many lie about, for how long, and up to where.
const LOOSE: usize = 12;
const LIES: f64 = 40.0;
const LOST: f32 = 90.0;
/// A spoiler or a plate goes with a panel that is as near to its foot as this.
const HOLDS: f32 = 0.06;
/// More dents alone cut a body anew only so many seconds after the last time, and so many whole cars are kept cut.
const RECUT: f64 = 0.25;
const KNOWN: usize = 64;

pub struct BodyworkJoin;
impl Plugin for BodyworkJoin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Laid>().insert_resource(kept_clear());
        app.configure_sets(Update, AtCar.after(Between::Begin).before(hideouts::Hands).run_if(core::playing));
        app.add_systems(Update, (shapes.run_if(resource_added::<Fleet>), mirror, boxes, leaves, wide, shields).in_set(Between::Begin));
        app.add_systems(Update, (doors, held, answer, haul, frames).in_set(Between::Answer));
        app.add_systems(Update, (lift.before(core::move_all), lay.after(core::carry_seated)).in_set(Between::Drive));
        app.add_message::<oc_vehicles::wants::ChangeSolids>().add_message::<police::HoldDoor>();
        app.add_systems(
            Update,
            (
                scraps::catch.in_set(Phase::Contact),
                (scraps::scatter, scraps::keep).chain().after(Phase::React).before(Phase::Show).run_if(core::playing),
                scraps::fly.in_set(Phase::Think),
            )
                .run_if(resource_exists::<Town>)
                .run_if(resource_exists::<Fleet>),
        );
        let draw = ((draw, swing).chain(), underside::show).after(stage::show_cars).in_set(Phase::Show);
        app.add_systems(Update, draw.run_if(resource_exists::<Stage>).run_if(resource_exists::<Town>));
    }
}

/// The dealer and the workshops know whose frame is bent, and the vehicles how that steers.
fn frames(
    mut commands: Commands,
    bent: Query<(Entity, &oc_economy::wants::Bent), Changed<oc_economy::wants::Bent>>,
    mut straight: RemovedComponents<oc_economy::wants::Bent>,
) {
    for car in straight.read() {
        commands.entity(car).try_remove::<oc_vehicles::wants::Crooked>();
    }
    for (car, b) in &bent {
        commands.entity(car).try_insert(oc_vehicles::wants::Crooked(b.0));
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
        shapes.0.insert(model.id.clone(), shape(model));
    }
}

fn shape(model: &Model) -> Shape {
    let mut shape = Shape { plan: Arc::default(), middle: (model.z[0] + model.z[1]) / 2.0, kilograms: model.tuning.mass };
    if let Some(f) = facts::find(&model.id).filter(|f| f.used_for != facts::Use::Army) {
        let doors: Vec<DoorAt> = f.doors.iter().map(|d| DoorAt { seat: d.seat, hinge: d.hinge, handle: d.handle }).collect();
        let shell = Shell { vertices: &model.vertices, size: model.size.into(), z: model.z, belly: f.belly, belt: f.belt, doors: &doors };
        shape.plan = Arc::new(Plan::of(&shell));
    }
    shape
}

type CarNews = (Entity, &'static Car, &'static Built, Option<&'static Lying>);

/// What the crate knows of the cars. Only what changed is looked at.
fn mirror(
    mut commands: Commands,
    fleet: Option<Res<Fleet>>,
    garaged: Option<Res<Garaged>>,
    mut ids: ResMut<oc_bodywork::wants::Fleet>,
    mine: Query<(Entity, &Mine, Has<Yours>, Option<&Owned>)>,
    mut sold: RemovedComponents<Mine>,
    damaged: Query<(Entity, &Damage, Option<&Bruises>, Option<&Hinges>), Changed<Damage>>,
    cars: Query<CarNews, Changed<Car>>,
) {
    for car in sold.read() {
        if let Ok(mut car) = commands.get_entity(car) {
            car.try_remove::<Owned>();
        }
    }
    for (car, id, yours, had) in &mine {
        let id = if yours { SHARED } else { id.0 };
        if had.is_none_or(|o| o.0 != id) {
            commands.entity(car).try_insert(Owned(id));
        }
    }
    if let Some(garaged) = garaged.filter(|g| g.is_changed()) {
        let own = || garaged.fleet.cars.iter().filter(|c| !c.yours()).map(|c| c.id);
        if !ids.0.iter().copied().eq(own()) {
            ids.0 = own().collect();
        }
    }
    for (car, damage, known, locks) in &damaged {
        let b = damage.breaks;
        let hinges = Hinges { loose: b.loose, torn: b.torn };
        let hard = b != Default::default() || damage.sides.iter().any(|s| *s >= WORN);
        if hard && (known.is_none_or(|k| k.0 != damage.sides) || locks != Some(&hinges)) {
            commands.entity(car).try_insert((Bruises(damage.sides), hinges));
        } else if !hard && known.is_some() {
            commands.entity(car).try_remove::<(Bruises, Hinges)>();
        }
    }
    let Some(fleet) = fleet else { return };
    for (entity, car, built, known) in &cars {
        if !car.tip.over() {
            if known.is_some() {
                commands.entity(entity).try_remove::<(Lying, Overturned, RescueOverturned)>();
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
            commands.entity(entity).try_insert((Overturned, RescueOverturned));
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
        Haul::Over { from, to } => hideouts::Haul::Over { from, to },
    }));
}

/// People open the doors they use.
fn doors(
    shapes: Res<Shapes>,
    entering: Query<&Entering>,
    mut out: MessageReader<GotOut>,
    bodies: Query<(&Body, Option<&Leaving>)>,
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
        let (Ok((who, leaving)), Ok((car, _)), Some(shape)) = (bodies.get(g.who), bodies.get(g.car), plan(g.car)) else { continue };
        let at = Quat::from_rotation_y(-car.yaw) * (leaving.map_or(who.at, Leaving::feet) - car.at) + Vec3::Z * shape.middle;
        let near = |(slot, p): (usize, &Option<Panel>)| {
            let far = (p.as_ref()?.middle.z - at.z).abs();
            (slot < 4 && (slot % 2 == 0) == (at.x > 0.0) && far < 1.5).then_some((far, slot))
        };
        if let Some((_, slot)) = shape.plan.panels.iter().enumerate().filter_map(near).min_by(|a, b| a.0.total_cmp(&b.0)) {
            open.write(OpenPanel { car: g.car, slot, seconds: AJAR });
        }
    }
}

/// Metres that people leave free behind a car whose boot stands open.
const LID: f32 = 0.7;

/// A hinged side door seen from above at `share` of wide open, in the car's own frame: x to its left, y ahead.
fn leaf(shape: &Shape, slot: usize, share: f32) -> Option<[Vec2; 2]> {
    let panel = shape.plan.panels[slot].as_ref()?;
    let hinge = panel.pivot - Vec3::Z * shape.middle;
    let edge = hinge + panel.turn(share) * Vec3::Z * (2.0 * (panel.middle.z - panel.pivot.z));
    Some([hinge, edge].map(|p| Vec2::new(p.x, p.z)))
}

/// What a bullet meets of the doors that stand open.
fn leaves(
    mut commands: Commands,
    shapes: Res<Shapes>,
    cars: Query<(Entity, &Vehicle, &Panels, Option<&combat::OpenDoors>)>,
    mut shut: RemovedComponents<Panels>,
) {
    for car in shut.read() {
        if let Ok(mut car) = commands.get_entity(car) {
            car.try_remove::<combat::OpenDoors>();
        }
    }
    for (car, vehicle, panels, had) in &cars {
        let open = |slot: usize| {
            let swing = &panels.all[slot];
            if swing.hold == Hold::Torn || swing.angle < 0.3 {
                return None;
            }
            let [hinge, edge] = leaf(shapes.0.get(&vehicle.model)?, slot, swing.angle)?;
            let f = facts::find(&vehicle.model)?;
            Some(Leaf { hinge, edge, low: f.belly, high: f.belt })
        };
        let now = [0, 1, 2, 3].map(open);
        if now.iter().all(Option::is_none) {
            if had.is_some() {
                commands.entity(car).try_remove::<combat::OpenDoors>();
            }
        } else if had.is_none_or(|h| h.0 != now) {
            commands.entity(car).try_insert(combat::OpenDoors(now));
        }
    }
}

/// Open doors reach out over the pavement, and a boot's lid over whoever walks behind the car: people go round them.
fn wide(
    mut commands: Commands,
    shapes: Res<Shapes>,
    cars: Query<(Entity, &Body, &Vehicle, Option<&Panels>, Option<&Opened>), Or<(With<Panels>, With<Opened>)>>,
) {
    for (car, body, vehicle, panels, had) in &cars {
        let mut now = Opened::default();
        if let Some(panels) = panels {
            for slot in 0..4 {
                let swing = &panels.all[slot];
                let open = swing.hold != Hold::Torn && swing.angle > 0.3;
                let Some([_, edge]) = shapes.0.get(&vehicle.model).filter(|_| open).and_then(|s| leaf(s, slot, swing.angle)) else {
                    continue;
                };
                // x is to its left.
                let side = if edge.x > 0.0 { &mut now.left } else { &mut now.right };
                *side = side.max(edge.x.abs() - body.half.x);
            }
            let lid = &panels.all[BOOT];
            if lid.hold != Hold::Torn && lid.angle > 0.3 {
                now.behind = LID;
            }
        }
        match had {
            _ if now == Opened::default() => {
                if had.is_some() {
                    commands.entity(car).try_remove::<Opened>();
                }
            }
            Some(had) if *had == now => {}
            _ => _ = commands.entity(car).try_insert(now),
        }
    }
}

type Patrol = (Entity, &'static Vehicle, Option<&'static Panels>, Option<&'static police::Shields>);
/// The doors that the police may go down behind: the front ones they still have.
fn shields(mut commands: Commands, shapes: Res<Shapes>, cars: Query<Patrol, Or<(Changed<Panels>, Without<police::Shields>)>>) {
    for (car, vehicle, panels, had) in cars.iter().filter(|c| c.1.keeper == Keeper::Police) {
        let Some(shape) = shapes.0.get(&vehicle.model) else { continue };
        let now = police::Shields([0, 1].map(|slot| {
            let there = panels.is_none_or(|p| p.all[slot].hold != Hold::Torn);
            // They count to the right.
            let [hinge, edge] = leaf(shape, slot, 1.0).filter(|_| there)?.map(|p| Vec2::new(-p.x, p.y));
            Some(police::Shield { hinge, edge })
        }));
        if had != Some(&now) {
            commands.entity(car).try_insert(now);
        }
    }
}

/// An officer keeps a hand on the door.
fn held(mut asked: MessageReader<police::HoldDoor>, mut open: MessageWriter<OpenPanel>) {
    open.write_batch(asked.read().map(|m| OpenPanel { car: m.car, slot: m.side, seconds: 0.5 }));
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
    trim: u8,
    panes: u8,
    /// The looks it was cut in.
    outfit: Outfit,
    /// How sooty its linings are, in quarters.
    soot: u8,
    cut_at: f64,
    boxes: usize,
    /// Panels that hang on the car with what is bolted to them, what stays on its body, and the boxes.
    flaps: Vec<Entity>,
}
/// A panel on its hinge.
#[derive(Component)]
struct Flap {
    slot: usize,
    pivot: Vec3,
    /// It has its own colours and not the car's.
    own: bool,
}

/// A body with its openings, and its panels.
type Sliced = (Drawn, [Option<Drawn>; SLOTS]);

/// The colour of an inner side. A door's card is the lightest, so that it stands out before the seats.
fn tone(stuff: Stuff) -> u32 {
    match stuff {
        Stuff::Bare => 0x232428,
        Stuff::Card => 0x66625d,
        Stuff::Seats => 0x403e42,
        Stuff::Dim => 0x2c333c,
    }
}

/// `skinned` is what wears the skin of the car: the outside, and the windows of open doors from inside.
fn sheet(outfit: &Outfit, soot: u8, skinned: [&[Triangle]; 2], lined: &[Lined], model: &Model, skin: usize) -> (Mesh, Aabb) {
    let mut b = Builder::default();
    for part in skinned {
        outfit.lay(&mut b, part.as_flattened(), model, skin);
    }
    for (t, stuff) in lined {
        let colour = stage::sooty(tone(*stuff), soot as f32 / 4.0);
        b.triangle(*t, [Vec2::ZERO; 3], Paint::new(colour, Layer::Plain).code(LINING));
    }
    b.finish()
}

/// The open panel that a thing with its foot there is bolted to, or [`SLOTS`] for the body.
fn carrier(c: &Cut, foot: Vec3) -> usize {
    c.panels.iter().position(|p| p.as_ref().is_some_and(|p| carries(&p.outside, foot, HOLDS))).unwrap_or(SLOTS)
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
    (tuned::Shown, Option<&'static Coated>),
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
    loose: Query<(Entity, &Off), Without<Mesh3d>>,
    bodies: Query<(&Transform, &MeshTag)>,
) {
    let mut cuts = 1;
    for (car, body, built, vehicle, panels, damage, mut parts, shown, (seen, coated)) in &mut cars {
        let Some(mut shown) = shown else {
            commands.entity(car).try_insert(Shown::default());
            continue;
        };
        let near = body.at.distance_squared(view.eye) < NEAR * NEAR;
        let open = panels.filter(|_| near).map_or([false; SLOTS], Panels::shows);
        let (trim, panes) = damage.filter(|_| near && panels.is_some()).map_or((0, 0), |d| (d.breaks.trim, d.breaks.panes));
        let torn = panels.map_or([false; SLOTS], |p| p.all.map(|s| s.hold == Hold::Torn));
        let worn = damage.map_or(0, |d| d.version);
        let load = if open[BOOT] { boxes.stowed.iter().filter(|b| b.0 == car).count().min(2) } else { 0 };
        if open == [false; SLOTS] && trim == 0 && panes == 0 {
            shown.torn = torn;
            if shown.open != open || shown.trim != 0 || shown.panes != 0 {
                shown.flaps.drain(..).for_each(|f| commands.entity(f).try_despawn());
                (shown.open, shown.boxes) = (open, 0);
                (shown.trim, shown.panes) = (0, 0);
                // Whole again: a tuned one as it was, the dents of any other come back within a few frames.
                let whole = coated.and_then(|c| c.shut(&mut commands));
                commands.entity(parts.body).try_insert(whole.unwrap_or_else(|| pieces.bodies[built.model].clone()));
                commands.entity(car).try_remove::<CutOpen>();
                parts.worn = if damage.is_none_or(|d| d.dents.is_empty()) { worn } else { u32::MAX };
            }
            if panels.is_none() {
                commands.entity(car).try_remove::<Shown>();
            }
            continue;
        }
        let outfit = Outfit::of(vehicle, damage, seen);
        let soot = damage.map_or(0.0, |d| (d.soot() * 4.0).round()) as u8;
        let same = shown.open == open && shown.torn == torn && shown.boxes == load && shown.trim == trim && shown.panes == panes;
        if cuts == 0 || same && ((&shown.outfit, shown.soot) == (&outfit, soot) || clock.seconds < shown.cut_at + RECUT) {
            continue;
        }
        let Some(shape) = shapes.0.get(&vehicle.model) else { continue };
        let model = &fleet.models[built.model];
        cuts -= 1;
        // Peel off the trim in its original planes, before the blow pushes it inside the body.
        let peeled = (trim != 0).then(|| oc_bodywork::cut::trim(&model.vertices, &shape.plan, trim));
        let skin = match (&peeled, damage) {
            (Some(c), Some(d)) => Cow::Owned(oc_vehicles::dent::dent(c.body.as_flattened(), &d.dents, model.size.into())),
            _ => tuned::dented(model, damage),
        };
        let mut sliced = |c: &Cut| -> Sliced {
            let mut sheet = |skinned: [&[Triangle]; 2], lined: &[Lined]| {
                dress(&stage, &mut meshes, sheet(&outfit, soot, skinned, lined, model, built.model))
            };
            let whole = sheet([&c.body, &[]], &c.lining);
            (
                whole,
                c.panels
                    .each_ref()
                    .map(|p| p.as_ref().filter(|p| !p.outside.is_empty()).map(|p| sheet([&p.outside, &p.window], &p.inside))),
            )
        };
        if known.len() >= KNOWN {
            known.clear();
        }
        // What is bolted on, and the panel that carries it.
        let mut fitted: Vec<(usize, Drawn)> = Vec::new();
        let (whole, flaps) = if panes == 0 && soot == 0 && outfit.plain() && matches!(skin, Cow::Borrowed(_)) {
            known.entry((built.model, open)).or_insert_with(|| sliced(&cut(&skin, &shape.plan, open))).clone()
        } else {
            let mut c = cut(&skin, &shape.plan, open);
            if let Some(t) = &peeled {
                c.lining.extend_from_slice(&t.lining);
            }
            oc_bodywork::cut::mark_panes(&mut c, &shape.plan, panes);
            let done = sliced(&c);
            for f in outfit.fittings(if peeled.is_some() { &model.vertices } else { &skin }, model) {
                let on_trim = peeled.as_ref().map(|t| carrier(t, f.foot)).filter(|&i| i < SLOTS);
                let slot = on_trim.map_or_else(|| carrier(&c, f.foot), |i| SLOTS + 1 + i);
                fitted.push((slot, dress(&stage, &mut meshes, outfit.sheet(&f.faces))));
            }
            done
        };
        if let Some(coated) = coated {
            coated.opened(&mut commands);
        }
        shown.flaps.drain(..).for_each(|f| commands.entity(f).try_despawn());
        commands.entity(parts.body).try_insert(whole);
        commands.entity(car).try_insert(CutOpen);
        parts.worn = worn;
        let Ok((at, tag)) = bodies.get(parts.body) else { continue };
        let plain = MeshTag::new(TAG_TINT | 0xff_ffff);
        for (slot, drawn) in &fitted {
            if *slot <= SLOTS && !torn.get(*slot).is_some_and(|t| *t) {
                let pivot = shape.plan.panels.get(*slot).and_then(|p| p.as_ref()).map_or(Vec3::ZERO, |p| p.pivot);
                let flap = Flap { slot: *slot, pivot, own: true };
                shown.flaps.push(commands.spawn((drawn.clone(), plain.clone(), *at, Visibility::Inherited, flap, ChildOf(car))).id());
            }
        }
        let attach = |commands: &mut Commands, slot: usize, fitting: usize, drawn: Drawn| {
            if let Some((e, _)) = loose.iter().find(|(_, off)| off.car == car && off.slot == slot) {
                commands.entity(e).try_insert((drawn, tag.clone()));
                for (_, extra) in fitted.iter().filter(|f| f.0 == fitting) {
                    commands.spawn((extra.clone(), plain.clone(), Transform::IDENTITY, Visibility::Inherited, ChildOf(e)));
                }
            }
        };
        for (slot, (panel, drawn)) in shape.plan.panels.iter().zip(flaps).enumerate() {
            let (Some(panel), Some(drawn)) = (panel, drawn) else { continue };
            if !torn[slot] {
                let flap = Flap { slot, pivot: panel.pivot, own: false };
                shown.flaps.push(commands.spawn((drawn, tag.clone(), *at, Visibility::Inherited, flap, ChildOf(car))).id());
            } else {
                attach(&mut commands, slot, slot, drawn);
            }
        }
        if let Some(trim) = peeled {
            for (i, part) in trim.panels.iter().enumerate() {
                if let Some(p) = part.as_ref().filter(|p| !p.outside.is_empty())
                    && loose.iter().any(|(_, off)| off.car == car && off.slot == SLOTS + i)
                {
                    let mesh = sheet(&outfit, soot, [&p.outside, &p.window], &p.inside, model, built.model);
                    attach(&mut commands, SLOTS + i, SLOTS + 1 + i, dress(&stage, &mut meshes, mesh));
                }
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
                let flap = Flap { slot: SLOTS, pivot: place, own: true };
                shown.flaps.push(commands.spawn((carton.clone(), plain.clone(), *at, Visibility::Inherited, flap, ChildOf(car))).id());
            }
        }
        (shown.open, shown.torn, shown.outfit, shown.boxes, shown.cut_at) = (open, torn, outfit, load, clock.seconds);
        shown.soot = soot;
        (shown.trim, shown.panes) = (trim, panes);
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
            if !flap.own {
                tag.set_if_neq(paint.clone());
            }
        }
    }
}
