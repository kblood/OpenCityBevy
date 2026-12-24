//! Joins the aircraft to the game. In `Phase::Think` the airfield, prompts and sticks; in `Phase::Move` (the set [`Air::Moves`]) who
//! gets in and out, the flying, visitors and parachutes; in `Phase::Contact` what an aircraft runs into; in `Phase::React` noise and
//! marks on the map; in `Phase::Show` ([`Air::Drawn`]) the drawing.

use crate::{
    STEP, ahead,
    controls::{Hands, Sticks},
    damage, flat,
    flight::{Controls, Craft, Part},
    land::Land,
    places::{self, SPOTS, STAFF},
    shape::{self, Moving},
    spec::{IDS, Kind, Spec},
    wants::*,
};
use bevy::{ecs::system::SystemParam, pbr::PbrPlugin, prelude::*};
use oc_city::collide::{Kind as Solidity, Obb};
use oc_contract::*;
use std::{
    collections::{BTreeMap, HashMap},
    path::PathBuf,
    sync::Arc,
};

mod around;
mod draw;
mod jump;
#[cfg(test)]
mod tests;

pub use around::Visitor;
pub use jump::Jump;

/// Owner of all aircraft and of the people at the airfield.
pub const OWNER: &str = "air";

#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Air {
    /// In `Phase::Move`. After it stand [`CameraWish`], [`FlightNow`], [`Rider`] and everybody's `Body`.
    Moves,
    /// In `Phase::Show`.
    Drawn,
}

pub struct AirPlugin {
    /// The game's `assets` folder; the aircraft are in its `aircraft`.
    pub assets: PathBuf,
}
impl Plugin for AirPlugin {
    fn build(&self, app: &mut App) {
        let town = resource_exists::<Town>;
        app.insert_resource(Hangar::read(&self.assets.join("aircraft")))
            .init_resource::<Field>()
            .init_resource::<Sticks>()
            .init_resource::<CameraWish>()
            .init_resource::<FlightNow>()
            .add_message::<AirSolid>()
            .configure_sets(Update, (Air::Moves.in_set(Phase::Move), Air::Drawn.in_set(Phase::Show)))
            .add_systems(Update, (read_sticks, around::keep_field, around::prompts).chain().in_set(Phase::Think).run_if(town))
            .add_systems(
                Update,
                (
                    (answer_make, answer_teleport, answer_get_in, walk_aboard, answer_get_out, tidy_seats).chain(),
                    (fly, around::visit, jump::fall, seat_riders, instruments, put_solids).chain(),
                )
                    .chain()
                    .in_set(Air::Moves)
                    .run_if(town),
            )
            .add_systems(Update, hit_others.in_set(Phase::Contact).run_if(town))
            .add_systems(Update, (around::welcome, around::police_air, noise).in_set(Phase::React).run_if(town));
        if app.is_plugin_added::<PbrPlugin>() {
            app.add_plugins(draw::DrawPlugin);
        }
    }
}

pub struct Model {
    pub spec: Spec,
    pub parts: Vec<shape::Part>,
}
/// The seven aircraft, in the order of [`IDS`].
#[derive(Resource, Clone)]
pub struct Hangar(pub Arc<Vec<Model>>);
impl Hangar {
    /// Reads the folder. An aircraft whose file is missing or broken is drawn as boxes, and flies all the same.
    pub fn read(folder: &std::path::Path) -> Hangar {
        let one = |id: &str| {
            let path = folder.join(format!("{id}.json"));
            let text = oc_platform::fs::read_to_string(&path).map_err(|e| e.to_string());
            match text.and_then(|t| Ok((Spec::read(&t)?, shape::read(&t)?))) {
                Ok((spec, parts)) => Model { spec, parts },
                Err(e) => {
                    warn!("{}: {e}", path.display());
                    let spec = Spec::built_in(id);
                    Model { parts: shape::stand_in(&spec), spec }
                }
            }
        };
        Hangar(Arc::new(IDS.into_iter().map(one).collect()))
    }
    fn spec(&self, kind: usize) -> &Spec {
        &self.0[kind].spec
    }
}

/// On every aircraft that can be flown: how it moves. `Body` and `Vehicle` are for the others.
#[derive(Component, Clone, Debug)]
pub struct Aircraft {
    /// Its number in [`IDS`].
    pub kind: usize,
    pub craft: Craft,
    pub moving: Moving,
    /// Somebody has to break the lock first.
    pub locked: bool,
    hands: Hands,
    /// Its place in [`SPOTS`], until it leaves it.
    home: Option<usize>,
    /// It stands, and is a solid of the city now.
    asleep: bool,
    /// Frames until its own solids are gone.
    hold: u8,
    /// Seconds it stood still, empty.
    rest: f32,
    /// The last blow that was told, and when.
    blow: (f32, f64),
}
impl Aircraft {
    pub fn new(kind: usize, craft: Craft) -> Aircraft {
        Aircraft {
            kind,
            craft,
            moving: Moving::default(),
            locked: false,
            hands: Hands::default(),
            home: None,
            asleep: false,
            hold: 0,
            rest: 0.0,
            blow: (0.0, -1.0),
        }
    }

    /// Everything the entity has.
    pub fn bundle(self, hangar: &Hangar, paint: u32, keeper: Keeper) -> impl Bundle + use<> {
        let (spec, c) = (hangar.spec(self.kind), &self.craft);
        (
            Vehicle { model: spec.id.clone(), paint, keeper, shape: 1.0, ..default() },
            Body { at: c.at, yaw: c.yaw(), velocity: c.velocity, half: half(spec) },
            Owner(OWNER),
            Pedals::default(),
            OffRoad::Aircraft,
            self,
        )
    }

    /// A seated person's pose at the aircraft's displayed origin and attitude.
    pub fn rider(&self, hangar: &Hangar, seat: u8, at: Vec3, attitude: Quat) -> Rider {
        let seats = &hangar.spec(self.kind).seats;
        let place = &seats[usize::from(seat).min(seats.len() - 1)];
        let hip = at + attitude * place.at;
        let turn = attitude * Quat::from_rotation_y(place.yaw);
        let limb = |x: f32, y: f32, z: f32| [hip + turn * Vec3::new(x, y, z), hip + turn * Vec3::new(-x, y, z)];
        let s = if seat == 0 { self.craft.sticks } else { Controls::default() };
        let hands = limb(0.12, 0.22, 0.34).map(|h| h + turn * Vec3::new(s.bank * 0.05, 0.0, s.nose * 0.06));
        Rider { hip, turn, hands, feet: limb(0.12, -0.3, 0.52), lean: 0.0 }
    }

    fn wake(&mut self) {
        (self.hold, self.rest) = (if self.asleep { 3 } else { 0 }, 0.0);
        self.asleep = false;
    }
}

/// The hull without wings or rotor.
fn half(spec: &Spec) -> Vec3 {
    Vec3::new((spec.size.z * 0.1).clamp(0.65, 1.1), spec.size.y / 2.0, spec.size.z / 2.0)
}
fn place(c: &Craft, own: Vec3) -> Vec3 {
    c.at + c.turn * own
}
/// Whether somebody with their feet here, or swimming, can reach a door.
fn at_door(c: &Craft, spec: &Spec, feet: Vec3, reach: f32) -> bool {
    let near = |b: &Vec3| flat(place(c, *b)).distance(flat(feet)) < reach && (place(c, *b).y - feet.y).abs() < 2.2;
    spec.board.iter().any(near)
}

/// What the plugin remembers.
#[derive(Resource)]
struct Field {
    /// Fixed steps in this frame, and the time left over.
    steps: usize,
    owed: f32,
    /// Until the next look around, seconds.
    wait: f32,
    open: bool,
    spots: [Option<Entity>; SPOTS.len()],
    staff: [Option<Entity>; STAFF.len()],
    /// Until the next visitor.
    visitor: f32,
    dice: Dice,
    /// How long the player has worked on a lock.
    pry: f32,
    /// How long the player has been over the police's roof.
    intrudes: f32,
    /// The kinds of aircraft whose keys were shown.
    shown: [bool; 3],
}
impl Default for Field {
    fn default() -> Field {
        Field {
            steps: 0,
            owed: 0.0,
            wait: 0.0,
            open: false,
            spots: [None; SPOTS.len()],
            staff: [None; STAFF.len()],
            visitor: 40.0,
            dice: Dice(0xa1f),
            pry: 0.0,
            intrudes: 0.0,
            shown: [false; 3],
        }
    }
}

fn land_of<'a>(town: &'a Town, weather: &Weather) -> Land<'a> {
    Land { solids: &town.solids, wind: weather.wind }
}

// ---- the player's hands -------------------------------------------------------------------------------------------------

fn read_sticks(pressed: Res<Pressed>, pads: Query<&Gamepad>, mut sticks: ResMut<Sticks>) {
    let mut new = Sticks::default();
    if pressed.focus == Focus::Game {
        let both = |plus: bool, minus: bool| f32::from(plus) - f32::from(minus);
        new.main = pressed.step.clamp(Vec2::NEG_ONE, Vec2::ONE);
        new.turn = pressed.fly.x;
        // Under a parachute the player is on foot, as far as the keys know.
        let hands = both(pressed.is(Action::Jump) || pressed.is(Action::Handbrake), pressed.is(Action::Run) || pressed.is(Action::Crouch));
        new.power = if pressed.fly.y == 0.0 { hands } else { pressed.fly.y };
        // A thumb moves a stick with care; keys are all or nothing.
        let depth = |pad: &Gamepad, b| pad.get(b).unwrap_or(0.0);
        new.fine = pads.iter().any(|pad| {
            pad.left_stick().length() > 0.1
                || [GamepadButton::RightTrigger2, GamepadButton::LeftTrigger2].iter().any(|b| depth(pad, *b) > 0.05)
                || pad.any_pressed([GamepadButton::RightTrigger, GamepadButton::LeftTrigger])
        });
    }
    sticks.set_if_neq(new);
}

// ---- in and out ---------------------------------------------------------------------------------------------------------

type Crafts<'w, 's> = Query<'w, 's, (&'static mut Aircraft, &'static mut Vehicle), Without<Person>>;
type Folk<'w, 's> = Query<
    'w,
    's,
    (&'static mut Body, &'static mut Act, &'static mut Motion, Option<&'static Seated>, Has<Player>, Has<Dead>),
    With<Person>,
>;

/// Where somebody comes out.
enum Exit {
    Ground(Vec3),
    Water(Vec3),
    Air,
}

fn way_out(c: &Craft, spec: &Spec, seat: Vec3, land: &Land) -> Exit {
    if !c.touching && c.soaked == 0.0 && c.height(land) > 2.5 {
        return Exit::Air;
    }
    let mut doors: Vec<Vec3> = spec.board.clone();
    doors.sort_by(|a, b| a.distance_squared(seat).total_cmp(&b.distance_squared(seat)));
    // If both sides are blocked, over the tail or the nose.
    doors.extend([Vec3::Z * -(spec.size.z / 2.0 + 0.8), Vec3::Z * (spec.size.z / 2.0 + 0.8)]);
    let first = place(c, doors[0]);
    for door in doors {
        let p = flat(place(c, door));
        let floor = land.floor(p, c.at.y + 1.3);
        let free = land.solids.slide(p, 0.35, floor.height + 0.3, floor.height + 1.7).1.is_none();
        if !floor.water && (floor.height - c.at.y).abs() < 1.6 && free {
            return Exit::Ground(Vec3::new(p.x, floor.height, p.y));
        }
    }
    if let Some(deck) = places::ashore(flat(c.at)) {
        return Exit::Ground(deck);
    }
    match land.floor(flat(first), c.at.y + 2.0) {
        floor if floor.water => Exit::Water(Vec3::new(first.x, floor.height - 1.0, first.z)),
        floor => Exit::Ground(Vec3::new(first.x, floor.height, first.z)),
    }
}

/// Takes somebody out: to the ground, into the water or into the air.
fn put_out(
    who: Entity,
    seat: usize,
    a: &Aircraft,
    vehicle: &mut Vehicle,
    (spec, land): (&Spec, &Land),
    people: &mut Folk,
    commands: &mut Commands,
) {
    if vehicle.seats[seat] == Some(who) {
        vehicle.seats[seat] = None;
    }
    commands.entity(who).try_remove::<(Seated, Rider)>();
    let Ok((mut body, mut act, mut motion, _, _, dead)) = people.get_mut(who) else { return };
    let (c, own) = (&a.craft, spec.seats[seat.min(spec.seats.len() - 1)].at);
    *act = if dead { Act::Limp } else { Act::Move };
    body.yaw = c.yaw();
    motion.set_if_neq(Motion::Free);
    match way_out(c, spec, own, land) {
        Exit::Ground(at) => (body.at, body.velocity) = (at, flat3(c.velocity) * 0.6),
        Exit::Water(at) => (body.at, body.velocity) = (at, flat3(c.velocity) * 0.5),
        Exit::Air => {
            let side = if own.x < 0.0 { -1.0 } else { 1.0 };
            body.at = place(c, own + Vec3::new(side * 1.3, -0.9, -0.3));
            let velocity = c.velocity + c.left() * side * 2.5;
            if spec.has_parachute() && !dead {
                // From here its fall belongs to `jump`.
                body.velocity = flat3(velocity);
                motion.set_if_neq(Motion::Guided);
                commands.entity(who).try_insert(Jump::new(velocity));
            } else {
                body.velocity = velocity;
            }
        }
    }
}
fn flat3(v: Vec3) -> Vec3 {
    Vec3::new(v.x, 0.0, v.z)
}

/// At rest on whatever is under a place: the ground, a roof no higher than asked for, or the water.
fn put_down(at: Vec3, yaw: f32, land: &Land) -> Craft {
    Craft::new(at.with_y(land.floor(flat(at), at.y + 0.6).height), yaw)
}

/// Whether the airfield may take it away. Core gets what a mission has given back, and does not know what to do with it.
fn ours(owner: &Owner) -> bool {
    matches!(owner.0, OWNER | "core")
}

/// Aircraft for others, such as the missions. Cars are core's and boats the water's.
fn answer_make(
    mut asked: MessageReader<MakeCar>,
    (hangar, town, weather): (Res<Hangar>, Res<Town>, Res<Weather>),
    crafts: Query<(Entity, &Aircraft, &Vehicle, &Owner)>,
    mut commands: Commands,
) {
    for m in asked.read() {
        let Some(kind) = IDS.iter().position(|id| *id == m.model) else { continue };
        let craft = put_down(m.at, m.yaw, &land_of(&town, &weather));
        // A wreck there makes room.
        let wreck = |v: &Vehicle| v.shape <= 0.5 && v.seats.iter().all(Option::is_none);
        let near = |a: &Aircraft| a.craft.at.distance(craft.at) < hangar.spec(kind).reach() + hangar.spec(a.kind).reach();
        for (old, ..) in crafts.iter().filter(|(_, a, v, o)| ours(o) && wreck(v) && near(a)) {
            commands.entity(old).try_despawn();
        }
        if let Ok(mut e) = commands.get_entity(m.entity) {
            e.try_insert(Aircraft::new(kind, craft).bundle(&hangar, m.paint, m.keeper)).try_insert(Owner(m.owner));
        }
    }
}

/// On people who were asked aboard from some steps away: they walk to the door, and after a while they are in, whatever was in the way.
#[derive(Component, Clone, Copy, Debug)]
struct Boards {
    car: Entity,
    seat: u8,
    until: f64,
}
/// From how far off people of others come aboard, and how long they walk at most.
const COMES: f32 = 9.0;
const WALKS: f64 = 4.0;

fn walk_aboard(
    clock: Res<Clock>,
    hangar: Res<Hangar>,
    crafts: Query<&Aircraft>,
    mut people: Query<(Entity, &Body, &Boards, &mut Walk, Has<Seated>, Has<Dead>)>,
    mut get_in: MessageWriter<GetIn>,
    mut commands: Commands,
) {
    for (who, body, b, mut walk, seated, dead) in &mut people {
        let craft = crafts.get(b.car).ok().filter(|a| a.craft.speed() < 4.0 && !seated && !dead && clock.seconds < b.until + 1.0);
        let Some(a) = craft else {
            commands.entity(who).try_remove::<Boards>();
            continue;
        };
        let ways = hangar.spec(a.kind).board.iter().map(|door| flat(place(&a.craft, *door)) - flat(body.at));
        let way = ways.min_by(|a, b| a.length().total_cmp(&b.length())).unwrap_or_default();
        *walk = Walk { way: way.normalize_or_zero(), speed: 1.8, ..default() };
        if way.length() < AT_DOOR || clock.seconds > b.until {
            get_in.write(GetIn { who, car: b.car, seat: b.seat, force: false });
        }
    }
}
const AT_DOOR: f32 = 1.0;

fn answer_get_in(
    mut asked: MessageReader<GetIn>,
    (hangar, town, weather, clock): (Res<Hangar>, Res<Town>, Res<Weather>, Res<Clock>),
    mut crafts: Crafts,
    mut people: Folk,
    boards: Query<&Boards>,
    mut commands: Commands,
    mut got_in: MessageWriter<GotIn>,
    mut got_out: MessageWriter<GotOut>,
) {
    for g in asked.read() {
        let Ok((mut a, mut vehicle)) = crafts.get_mut(g.car) else { continue };
        let Ok((body, _, _, seated, player, false)) = people.get(g.who) else { continue };
        let (spec, seat) = (hangar.spec(a.kind), g.seat as usize);
        let inside = seated.filter(|s| s.car == g.car).map(|s| s.seat as usize & 3);
        let there = vehicle.seats.get(seat).copied().flatten();
        let story = vehicle.keeper == Keeper::Story;
        // What a mission needs is not refused for a step or two.
        let reach = if player && !story { 3.0 } else { COMES };
        let open = !(player && a.locked && !story) && a.craft.speed() < 4.0 && at_door(&a.craft, spec, body.at, reach);
        // Out of another vehicle they get by themselves first.
        let stuck = seated.is_some() && inside.is_none();
        if seat >= spec.seats.len().min(4) || stuck || !(open || inside.is_some()) || there == Some(g.who) || there.is_some() && !g.force {
            continue;
        }
        let floor = land_of(&town, &weather).floor(flat(body.at), body.at.y + 2.0);
        let swims = floor.water && body.at.y < floor.height;
        if !player && inside.is_none() && !swims && !at_door(&a.craft, spec, body.at, AT_DOOR + 0.3) {
            let walks = boards.get(g.who).ok().filter(|b| b.car == g.car);
            if walks.is_none() {
                commands.entity(g.who).try_insert(Boards { car: g.car, seat: g.seat, until: clock.seconds + WALKS });
            }
            if walks.is_none_or(|b| clock.seconds < b.until) {
                continue;
            }
        }
        if let Some(old) = there {
            put_out(old, seat, &a, &mut vehicle, (spec, &land_of(&town, &weather)), &mut people, &mut commands);
            got_out.write(GotOut { who: old, car: g.car });
        }
        if let Some(from) = inside {
            vehicle.seats[from] = None;
        }
        vehicle.seats[seat] = Some(g.who);
        a.wake();
        commands.entity(g.who).try_insert(Seated { car: g.car, seat: g.seat }).try_remove::<Jump>();
        if let Ok((_, mut act, mut motion, ..)) = people.get_mut(g.who) {
            *act = Act::Sit;
            motion.set_if_neq(Motion::Free);
        }
        got_in.write(GotIn { who: g.who, car: g.car, seat: g.seat, pulled_out: there });
    }
}

fn answer_get_out(
    mut asked: MessageReader<GetOut>,
    (hangar, town, weather): (Res<Hangar>, Res<Town>, Res<Weather>),
    mut crafts: Crafts,
    mut people: Folk,
    mut commands: Commands,
    mut told: MessageWriter<GotOut>,
) {
    for g in asked.read() {
        let Ok((.., Some(&sits), _, _)) = people.get(g.who) else { continue };
        let Ok((mut a, mut vehicle)) = crafts.get_mut(sits.car) else { continue };
        let seat = sits.seat as usize & 3;
        // A second request in the same frame.
        if vehicle.seats[seat] != Some(g.who) {
            continue;
        }
        a.wake();
        put_out(g.who, seat, &a, &mut vehicle, (hangar.spec(a.kind), &land_of(&town, &weather)), &mut people, &mut commands);
        told.write(GotOut { who: g.who, car: sits.car });
    }
}

/// Core puts people elsewhere; aircraft are put here, and a parachute is taken off.
fn answer_teleport(
    mut asked: MessageReader<Teleport>,
    (town, weather): (Res<Town>, Res<Weather>),
    mut crafts: Query<&mut Aircraft>,
    mut people: Query<&mut Motion, With<Jump>>,
    mut commands: Commands,
) {
    for t in asked.read() {
        if let Ok(mut a) = crafts.get_mut(t.who) {
            a.wake();
            a.craft = Craft { power: a.craft.power, ..put_down(t.at, t.yaw, &land_of(&town, &weather)) };
        } else if let Ok(mut motion) = people.get_mut(t.who) {
            motion.set_if_neq(Motion::Free);
            commands.entity(t.who).try_remove::<Jump>();
        }
    }
}

/// Seats of people who were taken away by others: moved, or gone.
fn tidy_seats(mut crafts: Query<(Entity, &mut Vehicle), With<Aircraft>>, people: Query<&Seated>) {
    for (car, mut vehicle) in &mut crafts {
        for seat in 0..4 {
            let sits = |who: Entity| people.get(who).is_ok_and(|s| s.car == car && s.seat == seat as u8);
            if vehicle.seats[seat].is_some_and(|who| !sits(who)) {
                vehicle.seats[seat] = None;
            }
        }
    }
}

// ---- flying -------------------------------------------------------------------------------------------------------------

#[derive(SystemParam)]
struct News<'w> {
    crash: MessageWriter<'w, Crash>,
    effect: MessageWriter<'w, Effect>,
    sound: MessageWriter<'w, PlaySound>,
    notice: MessageWriter<'w, Notice>,
    get_out: MessageWriter<'w, GetOut>,
}

/// Seconds in the water until it throws people out.
const FLOODED: f32 = 7.0;

fn fly(
    (clock, weather, town, hangar, sticks): (Res<Clock>, Res<Weather>, Res<Town>, Res<Hangar>, Res<Sticks>),
    mut field: ResMut<Field>,
    mut crafts: Query<(Entity, &mut Aircraft, &mut Vehicle, &mut Body), (Without<Person>, Without<Cast>)>,
    people: Query<(Has<Player>, Has<Dead>), With<Person>>,
    mut news: News,
) {
    let owed = field.owed + clock.dt;
    field.steps = (owed / STEP) as usize;
    field.owed = owed - field.steps as f32 * STEP;
    let land = land_of(&town, &weather);
    for (entity, mut a, mut vehicle, mut body) in &mut crafts {
        let a = &mut *a;
        let spec = hangar.spec(a.kind);
        let pilot = vehicle.seats[0].and_then(|who| people.get(who).ok()).filter(|p| !p.1);
        let mine = pilot.is_some_and(|p| p.0);
        let empty = vehicle.seats.iter().all(Option::is_none);
        if a.asleep && empty {
            // The blades run out while it stands.
            a.craft.rotor = (a.craft.rotor - clock.dt / 6.0).max(0.0);
            a.moving.follow(&a.craft, clock.dt);
            continue;
        }
        if a.asleep {
            a.wake();
        }
        if a.hold > 0 {
            a.hold -= 1;
            continue;
        }
        a.craft.engine = pilot.is_some() && vehicle.shape > 0.0;
        a.craft.power = damage::power(vehicle.shape, vehicle.on_fire, clock.seconds);
        let (blades, soaked) = (a.craft.blades, a.craft.soaked);
        let mut worst: Option<(f32, Vec3, Part)> = None;
        for _ in 0..field.steps {
            let controls = if mine {
                a.hands.steer(*sticks, &a.craft, spec, STEP)
            } else if pilot.is_none() && !a.craft.touching {
                // Nobody at the sticks: it leans over and goes down.
                Controls { lift: -1.0, nose: 0.4, bank: 0.5, ..default() }
            } else {
                Controls::default()
            };
            for hit in a.craft.step(spec, controls, &land, STEP) {
                let speed = damage::crash(&hit);
                if worst.is_none_or(|w| speed > w.0) {
                    worst = Some((speed, hit.at, hit.part));
                }
            }
        }
        let since = clock.seconds - a.blow.1;
        if let Some((speed, at, part)) = worst.filter(|w| w.0 > 2.0 && (since > 0.25 || w.0 > a.blow.0 * 1.5)) {
            a.blow = (speed, clock.seconds);
            news.crash.write(Crash { car: entity, other: None, speed, at });
            let kind = if part == Part::Gear { Fx::Dust } else { Fx::Spark };
            news.effect.write(Effect { kind, at, way: Vec3::Y * 2.0, size: (speed / 10.0).clamp(0.4, 1.5) });
        }
        if mine && blades > 0.0 && a.craft.blades <= 0.0 {
            news.notice.write(Notice { text: "THE ROTOR IS GONE".into(), big: false, answer: false });
        }
        if a.craft.soaked > 0.0 {
            if soaked == 0.0 {
                let at = a.craft.at;
                news.effect.write(Effect { kind: Fx::Splash, at, way: Vec3::Y * 4.0, size: 2.0 });
                news.sound.write(PlaySound { name: "splash".into(), at: Some(at), volume: 1.0, pitch: 0.7 });
                if mine {
                    news.notice.write(Notice { text: "IT IS SINKING · {enter}  GET OUT".into(), big: false, answer: false });
                }
            }
            if a.craft.soaked > FLOODED {
                for &who in vehicle.seats.iter().flatten() {
                    news.get_out.write(GetOut { who, dive: false });
                }
            }
        }
        if vehicle.lights != a.craft.engine {
            vehicle.lights = a.craft.engine;
        }

        let c = &a.craft;
        (body.at, body.yaw, body.velocity) = (c.at + c.velocity * field.owed, c.yaw(), c.velocity);
        a.moving.follow(c, clock.dt);
        let lies = (c.touching || c.toppled()) && c.soaked == 0.0 && c.speed() < 0.2;
        a.rest = if empty && lies { a.rest + clock.dt } else { 0.0 };
        if a.rest > 1.0 {
            a.asleep = true;
            (a.craft.velocity, a.craft.spin, body.velocity) = (Vec3::ZERO, Vec3::ZERO, Vec3::ZERO);
        }
    }
}

/// People aboard sit where the aircraft is.
fn seat_riders(
    (hangar, field): (Res<Hangar>, Res<Field>),
    crafts: Query<(&Aircraft, &Body), (Without<Person>, Without<Cast>)>,
    mut people: Query<(Entity, &Seated, &mut Body, &mut Act, Option<&mut Rider>, Has<Dead>), With<Person>>,
    left: Query<Entity, (With<Rider>, Without<Seated>)>,
    mut commands: Commands,
) {
    for (who, seated, mut body, mut act, rider, dead) in &mut people {
        let Ok((a, now)) = crafts.get(seated.car) else { continue };
        // Turned as it is drawn between two steps, or the cabin would tremble round somebody who looks out of it.
        let stands = a.craft.turn * Quat::from_scaled_axis(a.craft.spin * field.owed);
        let new = a.rider(&hangar, seated.seat, now.at, stands);
        let seats = &hangar.spec(a.kind).seats;
        let yaw = seats[usize::from(seated.seat).min(seats.len() - 1)].yaw;
        // The feet are what `Body` means.
        (body.at, body.yaw, body.velocity) = (new.hip - a.craft.up() * 0.45, now.yaw + yaw, now.velocity);
        if !dead && *act == Act::Move {
            *act = Act::Sit;
        }
        match rider {
            Some(mut r) => *r = new,
            None => drop(commands.entity(who).try_insert(new)),
        }
    }
    for who in &left {
        commands.entity(who).try_remove::<Rider>();
    }
}

type Me<'w, 's> = Query<'w, 's, (Entity, &'static Body, Option<&'static Seated>, Option<&'static Jump>), (With<Player>, Without<Dead>)>;

/// The camera's wish and the pilot's instruments.
fn instruments(
    (town, weather, hangar): (Res<Town>, Res<Weather>, Res<Hangar>),
    me: Me,
    crafts: Query<(&Aircraft, &Vehicle, &Body)>,
    (mut wish, mut now): (ResMut<CameraWish>, ResMut<FlightNow>),
) {
    let land = land_of(&town, &weather);
    let (mut look, mut gauge) = (None, None);
    let compass = |yaw: f32| (180.0 - yaw.to_degrees()).rem_euclid(360.0);
    match me.single() {
        Ok((_, body, None, Some(jump))) => {
            let yaw = jump.chute.map_or(body.yaw, |c| c.yaw);
            look = Some(Look { anchor: body.at + Vec3::Y * 1.8, yaw, pitch: 0.3, back: 8.0, fov: 65.0, roll: 0.0 });
            gauge = Some(Gauge {
                name: "PARACHUTE".into(),
                kind: None,
                speed: flat(jump.velocity).length(),
                height: body.at.y - land.floor(flat(body.at), body.at.y + 1.0).height,
                altitude: body.at.y,
                climb: jump.velocity.y,
                lever: jump.chute.map_or(0.0, |c| c.open),
                turns: 0.0,
                stall: false,
                flaps: 0.0,
                engine: Engine::Off,
                heading: compass(yaw),
                dip: 0.0,
                roll: 0.0,
                fire: false,
                parachute: true,
            });
        }
        Ok((_, _, Some(seated), _)) => {
            if let Ok((a, vehicle, body)) = crafts.get(seated.car) {
                let (c, spec) = (&a.craft, hangar.spec(a.kind));
                let (dip, roll) = c.attitude();
                let fast = (c.speed() / spec.top_speed).min(1.0);
                look = Some(Look {
                    anchor: body.at + Vec3::Y * spec.size.y * 0.75,
                    yaw: body.yaw,
                    pitch: 0.17 + dip * 0.35,
                    back: spec.size.z * 0.8 + 5.0 + fast * 4.0,
                    fov: 62.0 + fast * 12.0,
                    roll: roll.clamp(-0.7, 0.7) * 0.2,
                });
                gauge = (seated.seat == 0).then(|| Gauge {
                    name: spec.name.clone(),
                    kind: Some(spec.kind),
                    speed: flat(c.velocity).length(),
                    height: c.height(&land).max(0.0),
                    altitude: c.at.y,
                    climb: c.velocity.y,
                    lever: if spec.is_heli() { (c.lever / 1.55).clamp(0.0, 1.0) } else { c.lever },
                    turns: c.rotor,
                    stall: c.stall_warning(spec),
                    flaps: c.flaps,
                    engine: match () {
                        _ if vehicle.shape <= 0.0 || c.soaked > 0.5 || c.blades <= 0.0 => Engine::Dead,
                        _ if !c.engine => Engine::Off,
                        _ if c.power < 0.7 => Engine::Rough,
                        _ if c.rotor < 0.85 => Engine::Starting,
                        _ => Engine::Runs,
                    },
                    heading: compass(body.yaw),
                    dip,
                    roll,
                    fire: vehicle.on_fire,
                    parachute: spec.has_parachute(),
                });
            }
        }
        _ => {}
    }
    wish.set_if_neq(CameraWish(look));
    now.set_if_neq(FlightNow(gauge));
}

/// Standing aircraft are solids of the city.
fn put_solids(
    hangar: Res<Hangar>,
    crafts: Query<(Entity, &Aircraft)>,
    mut standing: Local<BTreeMap<Entity, (u64, u64)>>,
    mut serial: Local<u64>,
    mut out: MessageWriter<AirSolid>,
) {
    standing.retain(|entity, (first, count)| {
        let stands = crafts.get(*entity).is_ok_and(|a| a.1.asleep);
        if !stands {
            out.write_batch((0..*count).map(|i| AirSolid { key: *first + i, solid: None }));
        }
        stands
    });
    for (entity, a) in &crafts {
        if !a.asleep || standing.contains_key(&entity) {
            continue;
        }
        let blocks = &hangar.spec(a.kind).solids;
        // Other systems count from small numbers.
        let first = 0xa1 << 56 | *serial << 6;
        *serial += 1;
        standing.insert(entity, (first, blocks.len() as u64));
        out.write_batch(blocks.iter().zip(first..).map(|(b, key)| {
            let solid = Obb::new(place(&a.craft, b.at), b.half * 2.0, a.craft.yaw(), 0.0, Solidity::Solid);
            AirSolid { key, solid: Some(solid) }
        }));
    }
}

// ---- contacts and noise -------------------------------------------------------------------------------------------------

/// The way out of the hull for a ball, in the world, and how deep it is in.
fn touch(c: &Craft, spec: &Spec, ball: Vec3, radius: f32) -> Option<(Vec3, f32)> {
    let own = c.turn.inverse() * (ball - c.at);
    let deepest =
        spec.solids.iter().map(|b| own - b.at - (own - b.at).clamp(-b.half, b.half)).min_by(|a, b| a.length().total_cmp(&b.length()))?;
    let far = deepest.length();
    // In the middle of the hull: away from its centre.
    let way = if far > 0.01 { deepest } else { Vec3::new(own.x, 0.0, own.z) };
    (far < radius).then(|| ((c.turn * way).normalize_or(Vec3::Y), radius - far))
}

type Others<'w, 's> =
    Query<'w, 's, (Entity, &'static Body, Has<Person>), (Or<(With<Person>, With<Vehicle>)>, Without<Seated>, Without<Dead>, Without<Jump>)>;

/// Cars, people and visitors in the way of an aircraft.
fn hit_others(
    (clock, hangar): (Res<Clock>, Res<Hangar>),
    mut crafts: Query<(Entity, &mut Aircraft), Without<Cast>>,
    others: Others,
    visitors: Query<(Entity, &Visitor)>,
    mut lately: Local<HashMap<(Entity, Entity), f64>>,
    (mut crash, mut struck): (MessageWriter<Crash>, MessageWriter<Struck>),
    mut commands: Commands,
) {
    lately.retain(|_, t| clock.seconds - *t < 0.8);
    for (entity, mut a) in crafts.iter_mut().filter(|a| !a.1.asleep) {
        let spec = hangar.spec(a.kind);
        for (other, body, person) in &others {
            if other == entity || body.at.distance(a.craft.at) > spec.reach() + body.half.z + 2.0 || lately.contains_key(&(entity, other)) {
                continue;
            }
            let radius = body.half.x.max(0.35);
            let long = Vec3::new(body.yaw.sin(), 0.0, body.yaw.cos()) * (body.half.z - radius).max(0.0);
            let middle = body.at + Vec3::Y * body.half.y;
            let Some((way, deep)) = [-1.0, 0.0, 1.0].iter().find_map(|k| touch(&a.craft, spec, middle + long * *k, radius)) else {
                continue;
            };
            let apart = a.craft.velocity - body.velocity;
            let into = apart.dot(way);
            let at = middle - way * radius;
            if person && apart.length() > 2.5 {
                struck.write(Struck { who: other, car: entity, speed: apart.length(), at });
            } else if !person && into > 1.5 {
                crash.write_batch([(entity, other), (other, entity)].map(|(car, o)| Crash { car, other: Some(o), speed: into, at }));
                let share = 1400.0 / (1400.0 + spec.mass);
                a.craft.velocity -= way * into * 1.2 * share;
                a.craft.at -= way * deep * 0.5;
            } else {
                continue;
            }
            lately.insert((entity, other), clock.seconds);
        }
        for (other, v) in &visitors {
            let reach = (spec.reach() + hangar.spec(v.kind).reach()) * 0.5;
            let apart = v.flight.at.distance(a.craft.at);
            let speed = (v.flight.velocity() - a.craft.velocity).length();
            if apart < reach && speed > 2.5 {
                // It is a real aircraft from now on, and nobody flies it any more.
                commands.entity(other).try_remove::<Visitor>().try_insert(v.aircraft().bundle(&hangar, v.paint, Keeper::Civilian));
                let at = (v.flight.at + a.craft.at) / 2.0 + Vec3::Y;
                crash.write_batch([(entity, other), (other, entity)].map(|(car, o)| Crash { car, other: Some(o), speed: speed * 1.2, at }));
                let away = (a.craft.at - v.flight.at).normalize_or(Vec3::Y);
                a.craft.velocity = a.craft.velocity * 0.5 + away * 4.0;
            }
        }
    }
}

/// Engines, the stall horn, and the dust under a rotor.
fn noise(
    (clock, town, weather, hangar): (Res<Clock>, Res<Town>, Res<Weather>, Res<Hangar>),
    crafts: Query<(Entity, Option<&Aircraft>, Option<&Visitor>, Option<&Drone>), (Or<(With<Aircraft>, With<Visitor>)>, Without<Cast>)>,
    // The dead hear it too: an engine that stops after a crash falls silent.
    me: Query<(&Body, Option<&Seated>), With<Player>>,
    mut field: ResMut<Field>,
    mut commands: Commands,
    mut effect: MessageWriter<Effect>,
    mut sound: MessageWriter<PlaySound>,
) {
    let Ok((me, seated)) = me.single() else { return };
    let beat = |every: f64| (clock.seconds / every).floor() != ((clock.seconds - clock.dt as f64) / every).floor();
    for (entity, aircraft, visitor, drone) in &crafts {
        let (kind, craft) = match (aircraft, visitor) {
            (Some(a), _) => (a.kind, a.craft),
            (_, Some(v)) => (v.kind, v.flight.craft()),
            _ => continue,
        };
        let spec = hangar.spec(kind);
        let heli = spec.is_heli();
        // A tenth is finer than anybody hears.
        let tenth = |v: f32| (v * 20.0).round() / 20.0;
        let pull = craft.lever.min(1.4);
        let new = (craft.rotor > 0.08).then(|| Drone {
            sound: if heli { "rotor" } else { "propeller" },
            volume: tenth(craft.rotor * if heli { 0.6 + 0.3 * pull } else { 0.35 + 0.6 * pull }),
            pitch: tenth(if heli { 0.45 + 0.5 * craft.rotor + 0.08 * pull } else { 0.55 + 0.6 * pull * craft.power }).max(0.3),
        });
        match new {
            Some(d) if drone != Some(&d) => drop(commands.entity(entity).try_insert(d)),
            None if drone.is_some() => drop(commands.entity(entity).try_remove::<Drone>()),
            _ => {}
        }
        if craft.at.distance(me.at) > 140.0 {
            continue;
        }
        if heli && craft.rotor > 0.6 && beat(0.12) {
            let land = land_of(&town, &weather);
            let floor = land.floor(flat(craft.at), craft.at.y + 1.0);
            let near = 1.0 - (craft.at.y - floor.height) / 8.0;
            if near > 0.0 {
                let round = ahead(field.dice.between(0.0, std::f32::consts::TAU));
                let at = Vec3::new(craft.at.x, floor.height + 0.1, craft.at.z) + Vec3::new(round.x, 0.0, round.y) * spec.reach() * 0.7;
                let kind = if floor.water { Fx::Splash } else { Fx::Dust };
                effect.write(Effect { kind, at, way: Vec3::new(round.x, 0.2, round.y) * 5.0, size: 0.4 + near * 0.6 });
            }
        }
        if seated.is_some_and(|s| s.car == entity) && craft.stall_warning(spec) && beat(0.45) {
            sound.write(PlaySound { name: "stall".into(), at: None, volume: 0.6, pitch: 1.0 });
        }
    }
}
