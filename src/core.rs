//! Core: joins the contract to the simulation. It orders the frame, answers the requests that make and move bodies, moves everybody
//! once a frame, and tells who hit whom. Nothing here draws.

use crate::{
    blinkers, cab,
    car::{self, Car, Model, Worn, forward, left},
    collide::{World as Solids, rects},
    doors::{self, Entering, Leaving},
    game::{Game, Head, OWN_IN_CAR, SeatEye},
    join::{tuned, water::Land},
    passenger,
    player::{HEIGHT, RADIUS, RUN, STEP_UP, WALK, Walker},
    ride,
    sim::{Auto, Foot, Knocked, Sim},
};
use bevy::prelude::*;
use oc_combat::wants::{CarAim, InCover, TurnView};
use oc_contract::Pitch;
use oc_contract::*;
use oc_figures::wants::{Afloat, Cabin, Dragged, Inside, OwnEyes, Perch, Posed, Rides, Stance};
use oc_hud::wants::LooksOut;
use oc_missions::sea;
use oc_platform::time::Instant;
use oc_traffic::wants::WaitThere;
use oc_vehicles::{bike::Bike, damage::Handling, wants::Shove};
use oc_water::wants::Footing;
use oc_workshop::{tune::Drive, wants::Tuned};
use std::{collections::HashMap, sync::Arc, time::Duration};

/// Owner of the player, of parked cars and of everything nobody wants any more. What core owns and nobody sees is removed.
pub const CORE: &str = "core";

/// Core's own steps between the contract's phases.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Between {
    /// Before `Think`: the clock, the empty prompt, a new city.
    Begin,
    /// After `Think`: requests are answered, so that they take effect in this frame.
    Answer,
    /// After `Move`: guided bodies are where their guides want them; everything else moves now.
    Drive,
}

/// Runs a macro with the list of every message of the contract.
#[macro_export]
macro_rules! contract_messages {
    ($do:ident) => {
        $do!(
            MakePerson,
            MakeCar,
            Release,
            GetIn,
            GetOut,
            Teleport,
            Pay,
            GiveWeapon,
            Attack,
            Hurt,
            Notice,
            Say,
            Utter,
            PlaySound,
            Effect,
            SaveRequest,
            GotIn,
            GotOut,
            DivedOut,
            Crash,
            Struck,
            Fired,
            Died,
            Alarm,
            Whistled,
            Crime,
            Setback,
            MissionStarted,
            MissionEnded,
            Saving,
            Restored
        )
    };
}

/// The car models, in the order of their skins.
#[derive(Resource, Clone)]
pub struct Fleet {
    pub models: Arc<Vec<Model>>,
}
impl Fleet {
    /// The model's place, or the first one for a name nobody knows.
    pub fn find(&self, id: &str) -> usize {
        self.models.iter().position(|m| m.id == id).unwrap_or_else(|| {
            warn_once!("no car model {id}; using {}", self.models[0].id);
            0
        })
    }
}

/// What core remembers of a car besides the contract's parts.
#[derive(Component, Clone, Copy, Debug)]
pub struct Built {
    pub model: usize,
    /// Rolls on without a driver.
    pub coasting: bool,
}

/// Where the player is. Bodies near it move finer than bodies far away.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct Centre(pub Vec3);

/// The simulation, and how long its frames took.
#[derive(Resource, Default)]
pub struct Moves {
    pub sim: Sim,
    pub took: Duration,
}

fn flat(v: Vec3) -> Vec2 {
    Vec2::new(v.x, v.z)
}
fn same(a: Vec3, b: Vec3) -> bool {
    a.distance_squared(b) < 1e-7
}

/// The game is loaded and not paused.
pub fn playing(town: Option<Res<Town>>, pressed: Res<Pressed>) -> bool {
    town.is_some() && pressed.focus != Focus::Paused
}

// ---- making and moving on request ---------------------------------------------------------------------------------------

/// The ground at a place, and the nearest spot there where a person is not inside a wall.
fn stand_at(land: Land, at: Vec3) -> Vec3 {
    let y = land.ground(flat(at), at.y + 0.6, 0.1);
    let (p, _) = land.slide(flat(at), RADIUS, y + STEP_UP, y + HEIGHT);
    land.stand(Vec3::new(p.x, land.ground(p, y + 0.6, 0.1), p.y))
}

fn person(role: Role, seed: u32, owner: &'static str, at: Vec3, yaw: f32) -> impl Bundle {
    let half = Vec3::new(RADIUS, HEIGHT / 2.0, RADIUS);
    (
        Person { role, seed },
        Body { at, yaw, velocity: Vec3::ZERO, half },
        Owner(owner),
        Walker::new(at, yaw),
        Knocked::default(),
        Transform::from_translation(at).with_rotation(Quat::from_rotation_y(yaw)),
        Visibility::default(),
    )
}
fn person_defaults() -> impl Bundle {
    (Motion::Free, Walk::default(), Act::Move, Health { now: 100.0, full: 100.0, armour: 0.0 })
}

/// The part that only bikes have.
pub(crate) fn as_bike(e: &mut EntityCommands, fleet: &Fleet, model: usize, at: Vec3, yaw: f32) {
    if fleet.models[model].bike.is_some() {
        e.try_insert(Bike::new(at, yaw));
    }
}

/// `at` is the middle of the car.
pub(crate) fn car_bundle(
    fleet: &Fleet,
    model: usize,
    paint: u32,
    keeper: Keeper,
    owner: &'static str,
    at: Vec3,
    yaw: f32,
    motion: Motion,
) -> impl Bundle {
    let m = &fleet.models[model];
    let mut car = Car::new(at, yaw);
    car.set_middle(m, at, yaw);
    (
        Vehicle { model: m.id.clone(), paint, keeper, shape: 1.0, ..default() },
        Body { at, yaw, velocity: Vec3::ZERO, half: Vec3::from(m.size) / 2.0 },
        Pitch::default(),
        Owner(owner),
        Pedals::default(),
        motion,
        car,
        Built { model, coasting: false },
        Transform::from_translation(at).with_rotation(Quat::from_rotation_y(yaw)),
        Visibility::default(),
    )
}

fn answer_make(
    mut commands: Commands,
    (town, footing): (Res<Town>, Option<Res<Footing>>),
    fleet: Res<Fleet>,
    mut people: MessageReader<MakePerson>,
    mut cars: MessageReader<MakeCar>,
) {
    let land = Land::new(&town.solids, footing.as_deref());
    for m in people.read() {
        if let Ok(mut e) = commands.get_entity(m.entity) {
            e.try_insert(person(m.role, m.seed, m.owner, stand_at(land, m.at), m.yaw)).try_insert_if_new(person_defaults());
        }
    }
    // Boats and aircraft are made by those who move them.
    let on_wheels = |m: &&MakeCar| !sea::is_boat(&m.model) && !sea::is_aircraft(&m.model);
    for m in cars.read().filter(on_wheels) {
        if let Ok(mut e) = commands.get_entity(m.entity) {
            let at = Vec3::new(m.at.x, town.solids.ground(flat(m.at), m.at.y + 0.6, 0.0), m.at.z);
            let model = fleet.find(&m.model);
            e.try_insert(car_bundle(&fleet, model, m.paint, m.keeper, m.owner, at, m.yaw, m.motion));
            as_bike(&mut e, &fleet, model, at, m.yaw);
        }
    }
}

fn answer_release(
    mut asked: MessageReader<Release>,
    mut owners: Query<(&mut Owner, Option<&Vehicle>)>,
    game: Res<Game>,
    lot: Option<ResMut<Lot>>,
) {
    let mut gifts = Vec::new();
    for r in asked.read() {
        if let Ok((mut owner, vehicle)) = owners.get_mut(r.entity) {
            // What another player's machine keeps changes hands only through the net, whoever here thinks it has a claim.
            if owner.0 == AFAR && r.to != AFAR {
                continue;
            }
            owner.set_if_neq(Owner(r.to));
            if r.to == CORE && vehicle.is_some_and(|v| v.keeper == Keeper::Player) && game.last_car != Some(r.entity) {
                gifts.push(r.entity);
            }
        }
    }
    if let Some(mut lot) = lot.filter(|_| !gifts.is_empty()) {
        lot.gifts.retain(|g| !gifts.contains(g));
        lot.gifts.append(&mut gifts);
        let old = lot.gifts.len().saturating_sub(GIFTS);
        lot.gifts.drain(..old);
    }
}

/// So many cars that were given to the player wait for them.
const GIFTS: usize = 3;

/// The way along the lane to where a car may be put instead when others stand at the place itself.
const ASIDE: [f32; 7] = [0.0, 7.0, -7.0, 14.0, -14.0, 21.0, -21.0];

type Moved<'w, 's> = Query<
    'w,
    's,
    (&'static mut Body, &'static mut Walker, &'static mut Knocked, &'static mut Act, Option<&'static Seated>, Has<Player>, Has<Dead>),
    With<Person>,
>;

fn answer_teleport(
    mut asked: MessageReader<Teleport>,
    mut commands: Commands,
    (town, footing): (Res<Town>, Option<Res<Footing>>),
    fleet: Res<Fleet>,
    mut game: ResMut<Game>,
    mut people: Moved,
    mut cars: Query<(Entity, &mut Body, &mut Car, &mut Built, Option<&mut Bike>), Without<Person>>,
    mut told: MessageWriter<GotOut>,
) {
    let land = Land::new(&town.solids, footing.as_deref());
    for t in asked.read() {
        if let Ok((mut body, mut walker, mut knocked, mut act, seated, player, dead)) = people.get_mut(t.who) {
            if let Some(seated) = seated {
                told.write(GotOut { who: t.who, car: seated.car });
            }
            commands.entity(t.who).try_remove::<(Seated, Entering, Leaving)>();
            let at = stand_at(land, t.at);
            *walker = Walker::new(at, t.yaw);
            *knocked = Knocked::default();
            (body.at, body.yaw, body.velocity) = (at, t.yaw, Vec3::ZERO);
            if !dead {
                *act = Act::Move;
            }
            if player {
                (game.eye.yaw, game.walker) = (t.yaw, walker.clone());
            }
        } else if let Ok(built) = cars.get(t.who).map(|c| *c.3) {
            let model = &fleet.models[built.model];
            let others: Vec<_> = (cars.iter())
                .filter(|c| c.0 != t.who && c.1.at.distance_squared(t.at) < 50.0 * 50.0)
                .map(|c| (c.1.at.y - c.1.half.y, c.2.plan(&fleet.models[c.3.model])))
                .collect();
            let along = Vec3::new(t.yaw.sin(), 0.0, t.yaw.cos());
            let spot = |aside: f32| {
                let to = t.at + along * aside;
                Vec3::new(to.x, town.solids.ground(flat(to), t.at.y + 0.6, 0.0), to.z)
            };
            let free = |aside: &f32| {
                let at = spot(*aside);
                let mut car = Car::new(at, t.yaw);
                car.set_middle(model, at, t.yaw);
                let mut plan = car.plan(model);
                plan.3 += 0.2;
                let stands = |o: &(f32, _)| (o.0 - at.y).abs() < 2.0 && rects(o.1, plan).is_some();
                let wall = || town.solids.rect_contact(plan.0, plan.2, plan.3, at.y + 0.2, at.y + 2.5).is_some();
                // Whoever asked for the place itself knows its walls.
                !others.iter().any(stands) && (*aside == 0.0 || !wall())
            };
            let at = spot(ASIDE.into_iter().find(free).unwrap_or(0.0));
            let Ok((_, mut body, mut car, mut built, bike)) = cars.get_mut(t.who) else { continue };
            *car = Car::new(at, t.yaw);
            car.set_middle(&fleet.models[built.model], at, t.yaw);
            (body.at, body.yaw, body.velocity) = (at, t.yaw, Vec3::ZERO);
            built.coasting = false;
            if let Some(mut bike) = bike {
                *bike = Bike::new(at, t.yaw);
            }
            if game.at_wheel == Some(t.who) {
                game.eye.yaw = t.yaw;
            }
        }
    }
}

// ---- the start, parked cars and leftovers -------------------------------------------------------------------------------

pub const PAINTS: [u32; 10] = [0xc8402f, 0x3d6fb0, 0xe0ddd0, 0x3a3f46, 0xd9a02c, 0x4c7a58, 0x8fa3b0, 0x7a2f4a, 0x2f8f8a, 0xb8b2a4];

#[derive(Clone, Debug)]
pub struct Slot {
    pub model: usize,
    pub paint: u32,
    /// The model's origin.
    pub at: Vec3,
    pub yaw: f32,
    pub car: Option<Entity>,
}

/// The cars that always stand round the start. All other parked cars are the economy's.
#[derive(Resource, Default)]
pub struct Lot {
    pub slots: Vec<Slot>,
    wait: f32,
    /// Cars that somebody gave to the player and that they have not driven yet.
    gifts: Vec<Entity>,
}

/// One car of each of the first six models round the spawn, and between them the bikes, which are the last models.
pub fn plan_parking(parking: &[(Vec2, Vec2)], spawn: Vec2, models: &[Model], solids: &Solids, cleared: &Cleared) -> Vec<Slot> {
    let mut runs: Vec<(f32, f32, Vec2, Vec2)> = parking
        .iter()
        .map(|&(a, b)| {
            let along = (b - a).normalize();
            let s = (spawn - a).dot(along).clamp(0.0, a.distance(b));
            ((a + along * s).distance(spawn), s, a, b)
        })
        .collect();
    runs.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut slots: Vec<Slot> = Vec::new();
    let put = |slots: &mut Vec<Slot>, model: usize, a: Vec2, b: Vec2, s: f32| {
        let along = (b - a).normalize();
        let room = models[model].size[2] / 2.0 + 0.6;
        if s < room || s > a.distance(b) - room {
            return;
        }
        let (p, yaw) = (a + along * s, along.x.atan2(along.y));
        // A plot that is built has no parking on it.
        if cleared.holds(p) {
            return;
        }
        let car = Car::new(Vec3::new(p.x, 0.0, p.y), yaw);
        let (centre, side, f, half) = car.plan(&models[model]);
        let taken = |v: &Slot| {
            let plan = Car::new(v.at, v.yaw).plan(&models[v.model]);
            plan.0.distance_squared(centre) < 100.0 && rects(plan, (centre, side, f, half + 0.4)).is_some()
        };
        if solids.rect_contact(centre, f, half + 0.05, 0.2, 2.5).is_some() || slots.iter().any(taken) {
            return;
        }
        let paint = PAINTS[(slots.len() * 3 + model) % PAINTS.len()];
        slots.push(Slot { model, paint, at: Vec3::new(p.x, solids.ground(p, 0.5, 0.0), p.y), yaw, car: None });
    };
    let cars = [(0, 6.5), (0, -14.0), (0, 14.5), (1, 4.0), (0, 23.0), (1, -11.0)].into_iter().enumerate();
    let bikes = models.iter().enumerate().filter(|(_, m)| m.bike.is_some()).map(|(i, _)| i).zip([(0, -8.5), (0, 10.5)]);
    for (model, (run, ahead)) in cars.chain(bikes) {
        if let Some(&(_, s, a, b)) = runs.get(run).filter(|_| model < models.len()) {
            put(&mut slots, model, a, b, s + ahead);
        }
    }
    slots
}

/// The city has just arrived: the player steps into it.
fn open_town(
    mut commands: Commands,
    town: Res<Town>,
    cleared: Res<Cleared>,
    fleet: Res<Fleet>,
    mut game: ResMut<Game>,
    mut lot: ResMut<Lot>,
    mut centre: ResMut<Centre>,
) {
    game.solids = town.solids.clone();
    let (spawn, yaw) = (game.places.spawn, game.places.spawn_yaw + std::f32::consts::PI);
    game.place(flat(spawn), yaw);
    game.sent = None;
    let at = game.walker.position;
    centre.0 = at;
    game.me = commands.spawn((Player, person(Role::Player, 1, CORE, at, yaw), person_defaults())).id();
    lot.slots = plan_parking(&game.places.parking, flat(spawn), &fleet.models, &town.solids, &cleared);
    for slot in &mut lot.slots {
        // The smoke route counts on these being the first ones, in this order.
        let car = Car::new(slot.at, slot.yaw);
        let middle = car.middle(&fleet.models[slot.model]);
        let bundle = car_bundle(&fleet, slot.model, slot.paint, Keeper::Nobody, CORE, middle, slot.yaw, Motion::Still);
        let mut spawned = commands.spawn(bundle);
        as_bike(&mut spawned, &fleet, slot.model, middle, slot.yaw);
        let entity = spawned.id();
        slot.car = Some(entity);
        game.vehicles.push(crate::game::Vehicle { entity, car, model: slot.model, paint: slot.paint });
    }
    lot.wait = 0.0;
    game.ready = true;
    info!("{} solids, {} parked cars", town.solids.len(), lot.slots.len());
}

/// Fills empty kerbside places nobody is near, and removes core's leftovers nobody sees.
fn keep_house(
    mut commands: Commands,
    clock: Res<Clock>,
    fleet: Res<Fleet>,
    centre: Res<Centre>,
    view: Res<View>,
    game: Res<Game>,
    mut lot: ResMut<Lot>,
    cars: Query<(Entity, &Body, &Owner, &Vehicle, Has<Spared>), Without<Person>>,
    people: Query<(Entity, &Body, &Owner, Has<Seated>), (With<Person>, Without<Player>)>,
) {
    lot.wait -= clock.dt;
    if lot.wait > 0.0 {
        return;
    }
    lot.wait = 1.0;
    for slot in &mut lot.slots {
        let model = &fleet.models[slot.model];
        let car = Car::new(slot.at, slot.yaw);
        let middle = car.middle(model);
        let left = |e| cars.get(e).map_or(true, |c| c.1.at.distance_squared(middle) > 200.0 * 200.0);
        if slot.car.is_some_and(left) {
            slot.car = None;
        }
        let far = middle.distance_squared(centre.0) > 120.0 * 120.0;
        if slot.car.is_none() && far && cars.iter().all(|c| c.1.at.distance_squared(middle) > 30.0) {
            let bundle = car_bundle(&fleet, slot.model, slot.paint, Keeper::Nobody, CORE, middle, slot.yaw, Motion::Still);
            let mut spawned = commands.spawn(bundle);
            as_bike(&mut spawned, &fleet, slot.model, middle, slot.yaw);
            slot.car = Some(spawned.id());
        }
    }
    lot.gifts.retain(|g| cars.contains(*g) && game.last_car != Some(*g));
    let unseen = |at: Vec3| {
        let d = at - view.eye;
        let far = d.length();
        far > 170.0 || far > 90.0 && d.dot(view.forward) < 0.0
    };
    for (e, body, owner, vehicle, lately) in &cars {
        let kept = lately || game.last_car == Some(e) || lot.gifts.contains(&e) || lot.slots.iter().any(|s| s.car == Some(e));
        if owner.0 == CORE && !kept && vehicle.seats.iter().all(Option::is_none) && unseen(body.at) {
            commands.entity(e).try_despawn();
        }
    }
    for (e, body, owner, seated) in &people {
        if owner.0 == CORE && !seated && unseen(body.at) {
            commands.entity(e).try_despawn();
        }
    }
}

// ---- a frame ------------------------------------------------------------------------------------------------------------

fn begin(
    time: Res<Time>,
    mut running: ResMut<Time<Virtual>>,
    town: Option<Res<Town>>,
    pressed: Res<Pressed>,
    mut clock: ResMut<Clock>,
    mut prompt: ResMut<Prompt>,
    mut game: ResMut<Game>,
    mut teleport: MessageWriter<Teleport>,
) {
    prompt.begin();
    let play = town.is_some() && pressed.focus != Focus::Paused;
    // While engine time stands still Bevy keeps the messages too, so nothing said just before a pause is lost.
    if pressed.focus == Focus::Paused {
        running.pause();
    } else {
        running.unpause();
    }
    clock.dt = if play { time.delta_secs().min(0.1) } else { 0.0 };
    clock.seconds += clock.dt as f64;
    if play && let Some((at, yaw)) = game.sent.take() {
        teleport.write(Teleport { who: game.me, at, yaw });
    }
}

/// Walking against something that can be climbed.
fn climb_hint(
    (town, footing, moves): (Res<Town>, Option<Res<Footing>>, Res<Moves>),
    player: Query<&Walker, (With<Player>, Without<Seated>, Without<Entering>, Without<Dead>)>,
    mut prompt: ResMut<Prompt>,
) {
    if let Ok(walker) = player.single() {
        let land = Land::new(&town.solids, footing.as_deref()).with(&moves.sim.tops);
        if walker.hangs() {
            prompt.offer(22, "{jump}  CLIMB UP · {back}  LET GO");
        } else if walker.blocked && walker.ledge(land).is_some() {
            prompt.offer(2, "Space  CLIMB");
        } else if walker.blocked && walker.high_edge(land) {
            prompt.offer(2, "{jump}  CATCH THE EDGE");
        }
    }
}

/// On the player while their hands are on an edge, or while they roll.
#[derive(Component)]
struct Clings;

/// Hands on the edge, and the feet against the wall; or over the shoulder after a long jump.
fn cling(mut commands: Commands, mut player: Query<(Entity, &mut Walker, Option<&mut Posed>, Has<Clings>), With<Player>>) {
    let Ok((me, mut walker, posed, clings)) = player.single_mut() else { return };
    if !walker.agile {
        walker.agile = true;
    }
    let set = |new: Posed| match posed {
        Some(mut old) => _ = old.set_if_neq(new),
        None => _ = commands.entity(me).try_insert((new, Clings)),
    };
    if let Some(share) = walker.rolls() {
        let hips = Vec3::Y * (0.42 + 0.22 * (share * std::f32::consts::PI).sin());
        let turn = Quat::from_rotation_x(share * std::f32::consts::TAU);
        let own = |x: f32, y: f32, z: f32| hips + turn * Vec3::new(x, y, z);
        return set(Posed {
            perch: Perch::Sit,
            hips,
            turn,
            hands: Some([0.17, -0.17].map(|x| own(x, 0.02, 0.42))),
            feet: [0.11, -0.11].map(|x| own(x, -0.3, 0.24)),
            lean: 0.75,
        });
    }
    let Some((edge, climbs)) = walker.grip() else {
        if clings {
            commands.entity(me).try_remove::<(Posed, Clings)>();
        }
        return;
    };
    let own = Quat::from_rotation_y(-walker.yaw) * (edge - walker.position);
    // One foot after the other finds a hold.
    let step = if climbs { (walker.position.y * 9.0).sin() * 0.14 } else { 0.0 };
    set(Posed {
        perch: Perch::Stand,
        hips: Vec3::Y * 0.9,
        turn: Quat::IDENTITY,
        hands: Some([0.24, -0.24].map(|x| Vec3::new(x, own.y + 0.03, own.z + 0.05))),
        feet: [Vec3::new(0.12, 0.1 + step, own.z - 0.2), Vec3::new(-0.12, 0.1 - step, own.z - 0.2)],
        lean: 0.05,
    });
}

/// A horn is heard this far, as those of the traffic are, and taps nearer together than this are one.
const HONK_REACH: f32 = 35.0;
const BELL_REACH: f32 = 14.0;
const HONK_PAUSE: f64 = 0.3;

/// The player's keys become a wish to walk or the pedals of the car.
fn player_wishes(
    pressed: Res<Pressed>,
    held: Res<Held>,
    clock: Res<Clock>,
    mut game: ResMut<Game>,
    mut player: Query<(&mut Walk, &Act, Option<&Seated>, Has<Dead>), With<Player>>,
    mut cars: Query<(&mut Pedals, &mut Vehicle, Option<&mut Bike>, &Body, Option<&OffRoad>, Has<Unstarted>)>,
    police: Option<Res<oc_police::wants::PlayerHeld>>,
    mut kicks: MessageReader<TurnView>,
    (mut notice, mut alarm): (MessageWriter<Notice>, MessageWriter<Alarm>),
    mut honked: Local<f64>,
    play: Option<Res<oc_leisure::wants::Playing>>,
) {
    let Ok((mut walk, act, seated, dead)) = player.single_mut() else { return };
    let caught = police.is_some_and(|p| p.by.is_some());
    let free = pressed.focus == Focus::Game;
    // A game that points with the mouse keeps the camera where it is: the mouse moves the pointer instead.
    let still = play.is_some_and(|p| p.on && p.still);
    let look = if still {
        Vec2::ZERO
    } else if free || pressed.focus == Focus::Play {
        pressed.look
    } else {
        Vec2::ZERO
    };
    // The view turns first, so the walker follows it in the same frame.
    let flies = game.flight.is_some();
    game.eye.turn(look, seated.is_some(), flies, clock.dt);
    for k in kicks.read() {
        game.eye.yaw += k.yaw;
        game.eye.pitch = (game.eye.pitch - k.pitch).clamp(-game.eye.most_up(), game.eye.most_down());
    }
    let aboard = flies || game.ride.is_some();
    game.eye.behind = free && !flies && !held.aiming && pressed.is(Action::LookBehind);
    if free && (seated.is_some() || !aboard) && pressed.now(Action::Camera) {
        let bonnet = game.driving.is_some_and(|i| game.models[game.vehicles[i].model].bike.is_none());
        let mut text = game.eye.next_view(seated.is_some(), bonnet, held.aiming);
        if seated.is_some() && game.head.kept && game.eye.in_car == OWN_IN_CAR {
            // There is nothing to see from in there.
            text = game.eye.next_view(true, bonnet, false);
        }
        notice.write(Notice { text: text.into(), big: false, answer: true });
    }
    let able = free && !dead && !caught && !matches!(act, Act::Cuffed | Act::HandsUp | Act::Limp);
    let step = if able { pressed.step.clamp_length_max(1.0) } else { Vec2::ZERO };
    *walk = Walk::default();
    if let Some(seated) = seated {
        if let Ok((mut pedals, mut vehicle, bike, body, off_road, unstarted)) = cars.get_mut(seated.car)
            && seated.seat == 0
        {
            let whole = if able { pressed.step.clamp(Vec2::NEG_ONE, Vec2::ONE) } else { Vec2::ZERO };
            *pedals = Pedals { drive: whole.y, steer: -whole.x, handbrake: able && pressed.is(Action::Handbrake) };
            if unstarted {
                // Without the engine there are the brakes.
                let ahead = body.velocity.dot(Vec3::new(body.yaw.sin(), 0.0, body.yaw.cos()));
                pedals.drive = oc_fuel::tank::pedal(pedals.drive, ahead);
            }
            // On a bicycle one brakes with S, sprints with the key for running and hops with the one of the handbrake.
            if let Some(mut bike) = bike.filter(|_| vehicle.pedalled()) {
                pedals.handbrake = false;
                bike.sprint = able && pressed.is(Action::Run);
                bike.hop |= able && pressed.now(Action::Handbrake);
            }
            let horn = able && pressed.is(Action::Horn);
            if vehicle.horn != horn {
                vehicle.horn = horn;
            }
            // Everybody near is told once, however long it lasts. A horse rears instead, and one up in the air is too far away.
            let loud = horn && pressed.now(Action::Horn) && !matches!(off_road, Some(OffRoad::Horse | OffRoad::Aircraft));
            if loud && !(0.0..HONK_PAUSE).contains(&(clock.seconds - *honked)) {
                *honked = clock.seconds;
                let reach = if vehicle.pedalled() { BELL_REACH } else { HONK_REACH };
                alarm.write(Alarm { at: body.at + Vec3::Y, kind: AlarmKind::Horn, by: Some(seated.car), reach });
            }
            if able && pressed.now(Action::Headlights) {
                vehicle.lights = !vehicle.lights;
            }
        }
        return;
    }
    let yaw = game.eye.yaw;
    // From their own eyes the player looks where the picture does, and nobody runs backwards.
    let own = game.eye.own.is_some();
    let speed = if held.aiming || own && step.y < -0.1 && !pressed.is(Action::Crouch) {
        WALK
    } else if pressed.is(Action::Crouch) {
        1.2
    } else if pressed.is(Action::Run) {
        RUN
    } else {
        WALK
    };
    // On an edge it goes by the wall, wherever one looks: back is always away from it.
    let heading = game.walker.to_the_wall().unwrap_or(yaw);
    walk.way = forward(heading) * step.y - left(heading) * step.x;
    walk.speed = speed;
    walk.face = (held.aiming || own).then_some(yaw);
    walk.jump = able && pressed.now(Action::Jump);
}

type CarRow = (
    Entity,
    &'static mut Body,
    &'static mut Motion,
    &'static Pedals,
    &'static Vehicle,
    &'static mut Built,
    &'static mut Car,
    &'static Owner,
    Option<&'static Handling>,
    Option<&'static mut Bike>,
    Option<&'static Tuned>,
    Option<&'static crate::join::boost::Boost>,
);
type PersonRow = (
    Entity,
    &'static mut Body,
    &'static mut Motion,
    &'static Walk,
    &'static mut Act,
    &'static mut Walker,
    &'static mut Knocked,
    Has<Player>,
    Has<Dead>,
    Option<&'static Entering>,
    Option<&'static Leaving>,
);

/// Everybody moves. What other systems wrote into [`Body`] since the last frame counts.
pub(crate) fn move_all(
    (town, footing): (Res<Town>, Option<Res<Footing>>),
    fleet: Res<Fleet>,
    clock: Res<Clock>,
    weather: Res<Weather>,
    (centre, turf): (Res<Centre>, Option<Res<Turf>>),
    mut moves: ResMut<Moves>,
    mut cars: Query<CarRow, Without<Person>>,
    mut people: Query<PersonRow, (With<Person>, Without<Seated>)>,
    dead: Query<(), With<Dead>>,
    sitting: Query<&Act, With<Seated>>,
    mut shoves: MessageReader<Shove>,
) {
    let began = Instant::now();
    let mut shoved: HashMap<Entity, (Vec3, f32)> = HashMap::new();
    for s in shoves.read() {
        let all = shoved.entry(s.who).or_default();
        *all = (all.0 + s.change, all.1 + s.spin);
    }
    let sim = &mut moves.sim;
    sim.clear();
    sim.friends.clear();
    sim.friends.extend(turf.iter().flat_map(|t| &t.others).map(|o| flat(o.0)));
    // Snow on the road is worse than water, and what helps against the one helps against the other.
    let slippery = weather.wet.max(weather.cover).clamp(0.0, 1.0);
    let grip = (1.0 - 0.3 * weather.wet.clamp(0.0, 1.0)).min(1.0 - 0.45 * weather.cover.clamp(0.0, 1.0));
    for (entity, body, motion, pedals, vehicle, built, mut car, owner, handling, mut bike, tuned, boost) in &mut cars {
        let model = &fleet.models[built.model];
        // One that still rocks is nobody's to guide: it would stand upright at once.
        if *motion == Motion::Guided && !car.tip.on() {
            car.follow(model, body.at, body.yaw, flat(body.velocity), clock.dt);
            if let (Some(bike), Some(parts)) = (&mut bike, &model.bike) {
                ride::follow(&mut car, bike, parts.spec, clock.dt);
            }
        } else {
            if !same(car.middle(model), body.at) || car.yaw != body.yaw {
                car.set_middle(model, body.at, body.yaw);
            }
            if car.velocity != flat(body.velocity) {
                car.velocity = flat(body.velocity);
            }
        }
        let alive = vehicle.seats[0].is_some_and(|e| !dead.contains(e));
        if let Some(bike) = &mut bike
            && alive
            && bike.fall.is_some()
            && bike.still()
        {
            bike.pick_up();
        }
        // Nobody works the pedals while a stunned driver hangs in the seat; a handbrake that is on stays on.
        let limp = vehicle.seats[0].is_some_and(|e| !dead.contains(e) && sitting.get(e).is_ok_and(|a| *a == Act::Limp));
        let pedals = if limp { Pedals { handbrake: pedals.handbrake, ..default() } } else { *pedals };
        let runs = vehicle.shape > 0.0;
        let mut copy = car.clone();
        let fitted = tuned.map_or(Drive::default(), |t| t.0.drive(slippery, car.speed()));
        copy.grip = grip * handling.map_or(1.0, |h| h.grip) * fitted.grip;
        let worn = handling.map_or(Worn::default(), |h| Worn { power: h.power, top: h.top, pull: -h.pull, drag: h.drag, ..default() });
        copy.worn = Worn {
            power: worn.power * fitted.power * boost.map_or(1.0, |b| b.force),
            bite: fitted.bite,
            stiff: fitted.stiff,
            lean: fitted.lean,
            drop: tuned.map_or(0.0, |t| t.0.drop()),
            ..worn
        };
        let mut motion = if copy.tip.on() && *motion == Motion::Guided { Motion::Free } else { *motion };
        let mut ridden = bike.map(|b| b.clone());
        if let Some((change, spin)) = shoved.get(&entity) {
            copy.shove(*change, *spin);
            if let Some(bike) = &mut ridden {
                bike.lift(change.y.max(0.0));
            }
            copy.tilt(model, flat(*change));
            motion = Motion::Free;
        }
        sim.autos.push(Auto {
            entity,
            model: built.model,
            car: copy,
            bike: ridden,
            pedals: car::Pedals { drive: if runs { pedals.drive } else { 0.0 }, steer: -pedals.steer, handbrake: pedals.handbrake },
            motion,
            driven: alive || vehicle.seats[0].is_none() && owner.0 != CORE,
            coasting: built.coasting || vehicle.seats[0].is_some() && !alive,
            moved: false,
        });
    }
    for (entity, mut body, motion, walk, act, mut walker, knocked, player, dead, entering, leaving) in &mut people {
        let frozen = leaving.is_some() || entering.is_some_and(|e| !e.walks());
        let strides = leaving.is_some_and(Leaving::strides) || entering.is_some_and(Entering::strides);
        if frozen && !strides && body.velocity != Vec3::ZERO {
            body.velocity = Vec3::ZERO;
        }
        if !same(walker.position, body.at) || *motion == Motion::Guided {
            walker.position = body.at;
        }
        if walker.yaw != body.yaw {
            walker.yaw = body.yaw;
        }
        if walker.velocity != flat(body.velocity) {
            walker.velocity = flat(body.velocity);
        }
        let mut knocked = *knocked;
        let mut motion = *motion;
        if let Some((change, _)) = shoved.get(&entity) {
            let (velocity, fall) = (walker.velocity + flat(*change), walker.fall.max(0.0) + change.y);
            walker.throw(velocity, fall);
            if change.length() > 3.0 {
                (knocked.limp, knocked.down, motion) = (true, knocked.down.max(1.4), Motion::Free);
            }
        }
        // Somebody else laid this person down; the body then slides like any limp one.
        let laid = *act == Act::Limp && !knocked.shown && !dead;
        if laid {
            (knocked.limp, knocked.down) = (true, knocked.down.max(0.1));
        }
        sim.feet.push(Foot {
            entity,
            walker: walker.clone(),
            knocked,
            want: walk.way.clamp_length_max(1.0) * walk.speed.clamp(0.0, 9.0),
            face: walk.face,
            jump: walk.jump || knocked.hop,
            motion: if frozen { Motion::Guided } else { motion },
            player,
            dead,
            moved: false,
        });
    }

    sim.step(&fleet.models, Land::new(&town.solids, footing.as_deref()), flat(centre.0), clock.dt);

    for a in &sim.autos {
        let Ok((_, mut body, mut motion, _, _, mut built, mut car, _, _, bike, _, _)) = cars.get_mut(a.entity) else { continue };
        if a.moved {
            let v = a.car.velocity;
            (body.at, body.yaw) = (a.car.middle(&fleet.models[a.model]), a.car.yaw);
            body.velocity = Vec3::new(v.x, 0.0, v.y);
            *car = a.car.clone();
            if let (Some(mut bike), Some(moved)) = (bike, &a.bike) {
                bike.clone_from(moved);
            }
        }
        motion.set_if_neq(a.motion);
        if built.coasting && !a.coasting {
            built.coasting = false;
        }
    }
    for f in &sim.feet {
        let Ok((_, mut body, mut motion, _, mut act, mut walker, mut knocked, _, dead, entering, leaving)) = people.get_mut(f.entity)
        else {
            continue;
        };
        if f.moved {
            let v = f.walker.velocity;
            (body.at, body.yaw) = (f.walker.position, f.walker.yaw);
            body.velocity = Vec3::new(v.x, f.walker.fall, v.y);
            *walker = f.walker.clone();
        }
        if leaving.is_none() && entering.is_none_or(Entering::walks) {
            motion.set_if_neq(f.motion);
        }
        *knocked = f.knocked;
        if dead {
            continue;
        }
        if f.knocked.limp && (f.knocked.shown || *act != Act::Limp) {
            act.set_if_neq(Act::Limp);
            knocked.shown = true;
        } else if !f.knocked.limp && f.knocked.shown {
            knocked.shown = false;
            if *act == Act::Limp {
                *act = Act::Move;
            }
        }
        // Out of the car and on their feet: hands free again.
        if *act == Act::GetOut && !f.knocked.limp && f.knocked.down <= 0.0 {
            *act = Act::Move;
        }
    }
    moves.took = began.elapsed();
}

type Carried = (
    (Entity, &'static Seated),
    &'static mut Body,
    &'static mut Walker,
    &'static mut Act,
    Option<&'static mut Rides>,
    Option<&'static mut Cabin>,
    Has<Dead>,
);

/// People in cars go where the car goes, and on bikes hands and feet too. The room round a seat is measured once for each model.
pub(crate) fn carry_seated(
    mut commands: Commands,
    moves: Res<Moves>,
    fleet: Res<Fleet>,
    cars: Query<(&Car, &Built, &Motion, Option<&Bike>), Without<Person>>,
    mut people: Query<Carried, With<Person>>,
    off: Query<Entity, (Or<(With<Rides>, With<Cabin>)>, Without<Seated>)>,
    mut cabins: Local<HashMap<(usize, u8), Cabin>>,
) {
    for e in &off {
        commands.entity(e).try_remove::<(Rides, Cabin)>();
    }
    for ((who, seated), mut body, mut walker, mut act, rides, cabin, dead) in &mut people {
        let Ok((car, built, motion, bike)) = cars.get(seated.car) else { continue };
        let model = &fleet.models[built.model];
        if let (Some(bike), Some(parts)) = (bike, &model.bike) {
            let ahead = if *motion == Motion::Guided { 0.0 } else { moves.sim.ahead() };
            let now = ride::rides(bike, parts.spec, seated.seat, ahead);
            match rides {
                Some(mut old) => *old = now,
                None => _ = commands.entity(who).try_insert(now),
            }
        } else {
            let now = *cabins.entry((built.model, seated.seat)).or_insert_with(|| cab::cabin(model, seated.seat));
            match cabin {
                Some(mut old) => _ = old.set_if_neq(now),
                None => _ = commands.entity(who).try_insert(now),
            }
        }
        let seat = oc_bodywork::tip::inside(doors::seat_place(model, seated.seat), car.tip.lie());
        let place = car.middle(model) + Quat::from_rotation_y(car.yaw) * seat;
        if !same(body.at, place) || body.yaw != car.yaw || flat(body.velocity) != car.velocity {
            (body.at, body.yaw) = (place, car.yaw);
            body.velocity = Vec3::new(car.velocity.x, 0.0, car.velocity.y);
            (walker.position, walker.yaw, walker.velocity) = (place, car.yaw, Vec2::ZERO);
        }
        if !dead && matches!(*act, Act::Move | Act::GetIn | Act::GetOut) {
            *act = Act::Sit;
        }
    }
}

type Eyed =
    (Entity, &'static Act, Option<&'static Rides>, Option<&'static Stance>, Option<&'static Afloat>, (Has<Dead>, Has<Posed>, Has<Inside>));

/// Falling faster than this, after 2.6 m or so, the player is watched and does not look for themselves.
const WATCHED_FALL: f32 = 8.5;

/// Where the eye of somebody in a car is by now, as [`place_transforms`] and the drawing of the car have it.
fn eye_in_car(car: &Car, model: &Model, seat: u8, ahead: f32, drop: f32) -> Option<SeatEye> {
    let eye = cab::eye(model, seat)?;
    let low = tuned::settle(car.tip.offset(&model.hull), car.tip.angle, drop).1;
    let level = Quat::from_rotation_y(car.yaw + car.yaw_rate * ahead);
    let tilt = Quat::from_rotation_y(-car.yaw) * car.rotation();
    let on = car.velocity * ahead;
    let middle = (model.z[0] + model.z[1]) / 2.0;
    let at = car.middle(model) + Vec3::new(on.x, 0.0, on.y) + level * (low.extend(-middle) + tilt * eye);
    let wheel = (seat == 0).then(|| (cab::wheel_from_the_eye(model), cab::turned(car, model)));
    Some(SeatEye { at, turn: level * tilt, leans: 1.0, wheel })
}

/// The figures draw the player for the camera that this frame ended up with, which may be lent to a film or a phone. The HUD keeps
/// clear of the dials before a seat.
fn lend_eyes(game: Res<Game>, eyes: Option<ResMut<OwnEyes>>, hud: Option<ResMut<LooksOut>>) {
    if let Some(mut hud) = hud {
        hud.set_if_neq(LooksOut(game.eye.own.is_some_and(|o| o.seat.is_some())));
    }
    let now = game.own_eyes();
    if let Some(mut eyes) = eyes.filter(|e| e.now != now) {
        eyes.now = now;
    }
}

/// Copies what the screen and the tests need to know about the player and the cars into [`Game`], and places the camera.
pub(crate) fn follow_player(
    clock: Res<Clock>,
    (held, cover): (Res<Held>, Option<Res<InCover>>),
    moves: Res<Moves>,
    town: Res<Town>,
    mut game: ResMut<Game>,
    mut centre: ResMut<Centre>,
    mut view: ResMut<View>,
    player: Query<(&Body, &Walker, Option<&Seated>, Has<CarAim>, Eyed), With<Player>>,
    cars: Query<(Entity, &Car, &Built, &Vehicle), Without<Person>>,
    fresh: Query<Entity, Added<Car>>,
    (pressed, eyes, dragged): (Res<Pressed>, Option<Res<OwnEyes>>, Query<&Dragged>),
    drawn: Query<(&Motion, tuned::Shown), With<Car>>,
) {
    let game = &mut *game;
    if !Arc::ptr_eq(&game.solids, &town.solids) {
        game.solids = town.solids.clone();
    }
    game.vehicles.retain_mut(|v| match cars.get(v.entity) {
        Ok((_, car, built, vehicle)) => {
            (v.model, v.paint) = (built.model, vehicle.paint);
            v.car.clone_from(car);
            true
        }
        Err(_) => false,
    });
    for (entity, car, built, vehicle) in fresh.iter().filter_map(|e| cars.get(e).ok()) {
        if !game.vehicles.iter().any(|v| v.entity == entity) {
            game.vehicles.push(crate::game::Vehicle { entity, car: car.clone(), model: built.model, paint: vehicle.paint });
        }
    }
    let Ok((body, walker, seated, shoots, eyed)) = player.single() else { return };
    game.walker.clone_from(walker);
    let at_wheel = seated.map(|s| s.car);
    if at_wheel != game.at_wheel {
        if at_wheel.is_some() {
            game.last_car = at_wheel;
            game.eye.idle = 9.0;
        }
        game.eye.pitch = if at_wheel.is_some() { 0.2 } else { 0.17 };
        game.at_wheel = at_wheel;
    }
    game.driving = at_wheel.and_then(|e| game.vehicles.iter().position(|v| v.entity == e));
    centre.0 = body.at;
    if shoots {
        game.eye.idle = 0.0;
    }
    let (me, act, rides, stance, afloat, (dead, posed, inside)) = eyed;
    let ahead = moves.sim.ahead();
    let busy = match seated {
        Some(_) => inside || matches!(act, Act::Cuffed | Act::HandsUp | Act::Limp | Act::GetIn | Act::GetOut),
        None => {
            let free = matches!(act, Act::Move | Act::Aim(_) | Act::Fire(_) | Act::Reload | Act::Punch(_) | Act::Swing(_))
                || matches!(act, Act::Block | Act::Flinch | Act::Talk | Act::CallPhone);
            !free || posed || afloat.is_some() || walker.climbs() || walker.hangs() || dragged.iter().any(|d| d.by == me)
        }
    };
    let falls = seated.is_none() && !walker.grounded && (game.head.falls || walker.fall < -WATCHED_FALL);
    let seat = seated.and_then(|s| {
        let car = cars.get(s.car).ok().map(|c| (c.1, &game.models[c.2.model])).filter(|c| c.1.bike.is_none());
        if let Some((car, model)) = car {
            let (motion, fitted) = drawn.get(s.car).ok()?;
            let ahead = if *motion == Motion::Guided { 0.0 } else { ahead };
            return eye_in_car(car, model, s.seat, ahead, tuned::glass_and_drop(fitted).1);
        }
        let rides = rides?;
        // Until the figures have told where the eye is, about where it is.
        let up = eyes.as_ref().map(|e| e.eye).filter(|e| *e != Vec3::ZERO).unwrap_or(Vec3::new(0.0, 0.73, 0.05));
        // An aircraft has an inside, which would roll in the picture otherwise.
        let leans = if game.flight.is_some() { 1.0 } else { 0.5 };
        Some(SeatEye { at: rides.root().transform_point3(up), turn: rides.turn, leans, wheel: None })
    });
    let crouch = stance.map_or_else(|| f32::from(u8::from(pressed.is(Action::Crouch))), |s| f32::from(u8::from(s.crouch)));
    game.head = Head { kept: dead || busy || falls, falls, crouch, seat };
    game.look(clock.dt, ahead, held.aiming, cover.and_then(|c| c.0));
    *view = View { eye: game.eye.place, forward: game.forward() };
}

/// Tells about the contacts of this frame.
fn tell(
    moves: Res<Moves>,
    mut game: ResMut<Game>,
    walkers: Query<&Body>,
    mut crash: MessageWriter<Crash>,
    mut sites: Option<ResMut<oc_vehicles::plugin::CrashSites>>,
    mut struck: MessageWriter<Struck>,
    mut hurt: MessageWriter<Hurt>,
) {
    let sim = &moves.sim;
    for (who, speed) in &sim.thrown {
        // Off the roof of a car is like out of its door.
        if let (Some((amount, _)), Ok(body)) = (oc_combat::health::bail_out(*speed), walkers.get(*who)) {
            hurt.write(Hurt { who: *who, by: None, amount, how: Harm::Fall, at: body.at, push: Vec3::ZERO });
        }
    }
    let speed = |e: Entity| walkers.get(e).map_or(0.0, |b| b.velocity.length_squared());
    if let Some(sites) = &mut sites {
        sites.0.clear();
    }
    for h in &sim.hits {
        // The faster one is the one that crashed.
        let (car, other) = match h.other {
            Some(o) if speed(o) > speed(h.car) => (o, Some(h.car)),
            other => (h.car, other),
        };
        let mine = game.at_wheel.is_some_and(|m| m == car || Some(m) == other);
        if mine && h.speed > 2.0 {
            game.hits += 1;
        }
        let id = crash.write(Crash { car, other, speed: h.speed, at: h.at });
        if let Some(sites) = &mut sites {
            let [a, b] = h.local;
            sites.0.insert(id, if car == h.car { [a, b] } else { [b, a] });
        }
    }
    for s in &sim.strikes {
        struck.write(Struck { who: s.who, car: s.car, speed: s.speed, at: s.at });
    }
}

/// The drawing transforms: the bodies where they are by now, a part of a tick after the last one.
pub(crate) fn place_transforms(
    moves: Res<Moves>,
    clock: Res<Clock>,
    mut bodies: Query<(&Body, &Motion, Option<&Knocked>, Option<&Car>, Option<&Seated>, Option<&Pitch>, &mut Transform)>,
    others: Query<(), With<OffRoad>>,
) {
    if clock.dt == 0.0 {
        return;
    }
    let ahead = moves.sim.ahead();
    for (body, motion, knocked, car, seated, pitch, mut transform) in &mut bodies {
        let lead = match (seated, motion) {
            // Boats and aircraft are where they are by now already, and so are the people in them.
            (Some(s), _) if others.contains(s.car) => 0.0,
            (Some(_), _) => ahead,
            (None, Motion::Guided) => 0.0,
            _ => ahead + knocked.map_or(0.0, |k| k.owed),
        };
        let level = Vec3::new(body.velocity.x, 0.0, body.velocity.z);
        let yaw = body.yaw + car.map_or(0.0, |c| if *motion == Motion::Guided { 0.0 } else { c.yaw_rate * ahead });
        let tilt = pitch.map_or(0.0, |p| p.0);
        let to = Transform::from_translation(body.at + level * lead).with_rotation(Pitch::rotation(yaw, tilt));
        transform.set_if_neq(to);
    }
}

pub struct CorePlugin;

impl Plugin for CorePlugin {
    fn build(&self, app: &mut App) {
        macro_rules! add {
            ($($m:ident),*) => {{ $(app.add_message::<$m>();)* }};
        }
        contract_messages!(add);
        add!(Shove, TurnView, WaitThere);
        // Build keeps it up to date; the parking of the town is planned with it.
        app.init_resource::<Cleared>();
        app.init_resource::<VehiclesMade>()
            .init_resource::<Clock>()
            .init_resource::<Weather>()
            .init_resource::<Pressed>()
            .init_resource::<View>()
            .init_resource::<Wanted>()
            .init_resource::<Wallet>()
            .init_resource::<Held>()
            .init_resource::<Blips>()
            .init_resource::<Prompt>()
            .init_resource::<Goal>()
            .init_resource::<Menu>()
            .init_resource::<SaveParts>()
            .init_resource::<Centre>()
            .init_resource::<Moves>()
            .init_resource::<Lot>()
            .init_resource::<passenger::Key>()
            // The way into a car waits for whoever works at its lock.
            .add_message::<oc_theft::wants::Done>();
        app.configure_sets(
            Update,
            (
                Phase::Input,
                Between::Begin,
                Phase::Think,
                Between::Answer,
                Phase::Move,
                Between::Drive,
                Phase::Contact,
                Phase::React,
                Phase::Show,
            )
                .chain(),
        );
        app.configure_sets(
            Update,
            (Phase::Think, Between::Answer, Phase::Move, Between::Drive, Phase::Contact, Phase::React).run_if(playing),
        );
        app.add_systems(
            Update,
            (
                (open_town.run_if(resource_added::<Town>), begin, passenger::takes_the_key)
                    .chain()
                    .in_set(Between::Begin)
                    .run_if(resource_exists::<Game>),
                (player_wishes, blinkers::blinkers, climb_hint, doors::player_at_door, passenger::rides_along).chain().in_set(Phase::Think),
                (
                    answer_make,
                    answer_release,
                    answer_teleport,
                    doors::free_seats,
                    doors::answer_get_out,
                    doors::answer_get_in,
                    doors::step_entering,
                    doors::step_leaving,
                    doors::hand_over,
                    keep_house,
                )
                    .chain()
                    .in_set(Between::Answer),
                (move_all, cling, carry_seated, follow_player, place_transforms).chain().in_set(Between::Drive),
                tell.in_set(Phase::Contact),
                passenger::sees_the_hint.in_set(Phase::Show),
                lend_eyes.after(Phase::React).before(Phase::Show).run_if(resource_exists::<Game>),
            ),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        collide::{Kind, Obb},
        export::City,
        game::{BICYCLES, BIKES, CARS},
    };
    use bevy::time::TimeUpdateStrategy;
    use std::path::{Path, PathBuf};

    /// What the systems told each other, in order.
    #[derive(Resource, Default)]
    struct Heard(Vec<String>);
    fn hear<M: Message + std::fmt::Debug>(mut news: MessageReader<M>, mut heard: ResMut<Heard>) {
        heard.0.extend(news.read().map(|m| format!("{m:?}")));
    }

    /// The real systems on an empty plain with some boxes, 60 frames a second.
    fn bus() -> Model {
        Model::read(&Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/vehicles/city_bus.json")).unwrap()
    }
    fn plain(boxes: Vec<Obb>) -> App {
        let read = |id: &str| Model::read(&Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("assets/cars/{id}.json"))).unwrap();
        let bike = |id| ride::read(&Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("assets/vehicles/{id}.json"))).unwrap();
        let models = vec![read(CARS[0]), read(CARS[3]), read(CARS[5]), bike(BIKES[0]), bike(BIKES[1])];
        let models = models.into_iter().chain(BICYCLES.map(bike)).chain([bus()]).collect::<Vec<_>>();
        plain_with(boxes, Arc::new(models))
    }
    fn plain_with(boxes: Vec<Obb>, models: Arc<Vec<Model>>) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, CorePlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_nanos(16_666_667)))
            .insert_resource(Game::new(models.clone()))
            .insert_resource(Fleet { models })
            .insert_resource(Town { city: Arc::new(City::default()), solids: Arc::new(Solids::from_boxes(boxes)), folder: PathBuf::new() })
            .init_resource::<Heard>()
            .init_resource::<LooksOut>()
            .add_systems(
                Last,
                (hear::<GotIn>, hear::<GotOut>, hear::<Struck>, hear::<Hurt>, hear::<Crash>, hear::<Release>, hear::<Alarm>).chain(),
            );
        app.update();
        app
    }
    fn run(app: &mut App, seconds: f32) {
        for _ in 0..(seconds * 60.0) as usize {
            app.update();
            app.world_mut().resource_mut::<Pressed>().just.clear();
        }
    }
    fn keys(app: &mut App, down: &[Action], step: Vec2) {
        let mut p = app.world_mut().resource_mut::<Pressed>();
        p.just = down.iter().copied().filter(|a| !p.down.contains(a)).collect();
        (p.down, p.step) = (down.to_vec(), step);
    }
    fn send<M: Message>(app: &mut App, m: M) {
        app.world_mut().write_message(m);
    }
    fn get<T: Component + Clone>(app: &App, e: Entity) -> T {
        app.world().get::<T>(e).unwrap_or_else(|| panic!("{e} has no {}", std::any::type_name::<T>())).clone()
    }
    fn me(app: &App) -> Entity {
        app.world().resource::<Game>().me
    }
    fn car(app: &mut App, owner: &'static str, at: Vec3, yaw: f32, motion: Motion) -> Entity {
        let entity = app.world_mut().spawn_empty().id();
        let keeper = if owner == CORE { Keeper::Nobody } else { Keeper::Civilian };
        send(app, MakeCar { entity, owner, model: "mote_hatch".into(), paint: 0xffffff, keeper, at, yaw, motion });
        entity
    }
    fn someone(app: &mut App, at: Vec3, seed: u32) -> Entity {
        let entity = app.world_mut().spawn_empty().id();
        send(app, MakePerson { entity, owner: "people", role: Role::Civilian, seed, at, yaw: 0.0 });
        entity
    }
    fn heard(app: &App, what: &str) -> usize {
        app.world().resource::<Heard>().0.iter().filter(|h| h.starts_with(what)).count()
    }

    #[test]
    fn the_player_takes_a_parked_car_drives_and_dives_out() {
        let mut app = plain(vec![]);
        let me = me(&app);
        // On the passenger's side: +x is the driver's side of a car that looks along +z.
        let car = car(&mut app, CORE, Vec3::new(2.6, 0.0, 0.0), 0.0, Motion::Still);
        run(&mut app, 0.2);
        assert!(app.world().resource::<Prompt>().text.contains("GET IN"));
        keys(&mut app, &[Action::EnterCar], Vec2::ZERO);
        run(&mut app, 4.0);
        assert_eq!(get::<Seated>(&app, me).car, car);
        assert_eq!((heard(&app, "GotIn"), get::<Vehicle>(&app, car).seats[0]), (1, Some(me)));
        assert_eq!(get::<Act>(&app, me), Act::Sit);

        // Contract steering: 1 is left, and right is +x step.
        keys(&mut app, &[], Vec2::new(0.3, 1.0));
        run(&mut app, 3.0);
        let body: Body = get(&app, car);
        assert!(body.velocity.length() > 6.0 && body.at.z > 8.0 && body.at.x < 2.0, "{body:?}");
        assert!(get::<Body>(&app, me).at.distance(body.at) < 1.5);

        keys(&mut app, &[Action::EnterCar], Vec2::ZERO);
        run(&mut app, 0.1);
        assert!(app.world().get::<Seated>(me).is_none());
        assert_eq!((heard(&app, "GotOut"), get::<Act>(&app, me)), (1, Act::Limp));
        run(&mut app, 0.5);
        assert!(get::<Body>(&app, car).velocity.length() > 4.0, "the car rolls on");
        run(&mut app, 6.0);
        assert_eq!(get::<Act>(&app, me), Act::Move, "up again");
        assert_eq!(heard(&app, "Struck"), 0, "not run over by the car just left");
    }

    /// A limp body out of a car at 5, 12 and 25 m/s: frame by frame, no step longer than the speed allows, never under the ground,
    /// never inside the car's box after the first 0.3 s, and how far the body turns. Prints the numbers with --nocapture.
    #[test]
    fn a_limp_body_out_of_a_car_at_speed_is_checked_frame_by_frame() {
        let dt = 1.0 / 60.0;
        for v in [5.0f32, 12.0, 25.0] {
            let mut app = plain(vec![]);
            let me = me(&app);
            let car_e = car(&mut app, CORE, Vec3::new(2.6, 0.0, 0.0), 0.0, Motion::Still);
            run(&mut app, 0.2);
            keys(&mut app, &[Action::EnterCar], Vec2::ZERO);
            run(&mut app, 4.0);
            assert_eq!(get::<Seated>(&app, me).car, car_e);
            keys(&mut app, &[], Vec2::ZERO);
            // (body feet, body velocity, body yaw, car centre, car yaw, car half, car velocity) per frame
            let mut log: Vec<(Vec3, Vec3, f32, Vec3, f32, Vec3, Vec3)> = Vec::new();
            let mut dived_at = None;
            for n in 0..240 {
                if n < 30 {
                    app.world_mut().get_mut::<Body>(car_e).unwrap().velocity = Vec3::new(0.0, 0.0, v);
                }
                if n == 30 {
                    keys(&mut app, &[Action::EnterCar], Vec2::ZERO);
                    dived_at = Some(n);
                } else if n == 31 {
                    keys(&mut app, &[], Vec2::ZERO);
                }
                app.update();
                app.world_mut().resource_mut::<Pressed>().just.clear();
                let b: Body = get(&app, me);
                let c: Body = get(&app, car_e);
                log.push((b.at, b.velocity, b.yaw, c.at, c.yaw, c.half, c.velocity));
            }
            assert!(app.world().get::<Seated>(me).is_none(), "got out");
            let d0 = dived_at.unwrap();
            let (mut worst, mut under, mut inside, mut turned) = (0.0f32, 0usize, 0usize, 0.0f32);
            for n in d0 + 1..log.len() {
                let (a, b) = (log[n - 1], log[n]);
                let step = (b.0 - a.0).length();
                let allowed = 1.3 * a.1.length().max(0.1) * dt + 0.01;
                worst = worst.max(step / allowed);
                if b.0.y < -0.01 {
                    under += 1;
                }
                if n >= d0 + 18 {
                    let (cc, cy, half) = (b.3, b.4, b.5);
                    let rel = Vec2::new(b.0.x - cc.x, b.0.z - cc.z);
                    let (sy, cyw) = cy.sin_cos();
                    let local = Vec2::new(rel.x * cyw - rel.y * sy, rel.x * sy + rel.y * cyw);
                    let low = b.0.y < cc.y + half.y * 2.0;
                    if local.x.abs() < half.x + 0.3 && local.y.abs() < half.z + 0.3 && low {
                        inside += 1;
                    }
                }
                turned += (b.2 - a.2 + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
            }
            let last = log.last().unwrap();
            println!(
                "v {v:>4.1} m/s: dive at frame {d0}, worst step ratio {worst:.2} (limit 1.0), frames under ground {under}, \
                 frames with car box over body {inside}, body yaw turned {:.1} deg, end at {:?} speed {:.2}, car speed {:.2}",
                turned.to_degrees(),
                last.0,
                last.1.length(),
                last.6.length()
            );
            assert!(worst <= 1.0, "a step longer than the speed allows: {worst}");
            assert_eq!(under, 0, "under the ground");
            assert_eq!(inside, 0, "the car's box over the body");
        }
    }

    /// Every kind of vehicle there is.
    fn whole_fleet() -> Arc<Vec<Model>> {
        static FLEET: std::sync::LazyLock<Arc<Vec<Model>>> =
            std::sync::LazyLock::new(|| Arc::new(crate::game::read_fleet(&Path::new(env!("CARGO_MANIFEST_DIR")).join("assets")).unwrap()));
        FLEET.clone()
    }

    #[test]
    fn no_kind_of_vehicle_is_missing_from_the_fleet() {
        let known: Vec<String> = whole_fleet().iter().map(|m| m.id.clone()).collect();
        let mut kinds: Vec<String> = oc_vehicles::facts::MODELS.iter().map(|m| m.id.to_string()).collect();
        for folder in ["cars", "vehicles", "army"] {
            for file in std::fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("assets").join(folder)).unwrap() {
                let path = file.unwrap().path();
                if path.extension().is_some_and(|e| e == "json") {
                    let j: serde_json::Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
                    if ["opencity-bevy.car.v1", "opencity-bevy.bike.v1"].iter().any(|s| j["schema"] == *s) {
                        kinds.push(j["id"].as_str().unwrap().to_string());
                    }
                }
            }
        }
        kinds.retain(|k| !known.contains(k));
        assert!(kinds.is_empty(), "nobody can steal these, the game does not know them: {kinds:?}");
    }

    /// Whose vehicle it is, and how it stands there.
    #[derive(Clone, Copy, Debug)]
    struct Whose {
        owner: &'static str,
        keeper: Keeper,
        motion: Motion,
        driven: bool,
        /// Whether whoever is at the wheel is dead.
        dead: bool,
    }

    /// The player walks up to every kind of vehicle from all sides and takes it with F: at both doors, at the middle and the far end of
    /// both sides, before it and behind it. Returns what went wrong.
    fn steal_all(whose: Whose) -> Vec<String> {
        let models = whole_fleet();
        let mut wrong = Vec::new();
        for model in models.iter() {
            let mut app = plain_with(vec![], models.clone());
            let me = me(&app);
            let half = model.half();
            let near = RADIUS + 0.2;
            let door = doors::seat_place(model, 0).z;
            let spots = [
                ("driver's door", half.x + near, door),
                ("other door", -half.x - near, door),
                ("middle, left", half.x + near, 0.0),
                ("middle, right", -half.x - near, 0.0),
                ("far end, left", half.x + near, 0.3 - half.y),
                ("far end, right", -half.x - near, 0.3 - half.y),
                ("before it", 0.0, half.y + near),
                ("behind it", 0.0, -half.y - near),
            ];
            for (n, (spot, left, ahead)) in spots.into_iter().enumerate() {
                // Far from each other, and all on the ground, which ends some 600 m out.
                let x = 120.0 * (n as f32 - 3.5);
                keys(&mut app, &[], Vec2::ZERO);
                let entity = app.world_mut().spawn_empty().id();
                let (Whose { owner, keeper, motion, driven, dead }, at) = (whose, Vec3::new(x, 0.0, 0.0));
                send(&mut app, MakeCar { entity, owner, model: model.id.clone(), paint: 0, keeper, at, yaw: 0.0, motion });
                let driver = driven.then(|| {
                    let who = app.world_mut().spawn_empty().id();
                    // Among them some who hold on to the wheel.
                    send(&mut app, MakePerson { entity: who, owner, role: Role::Civilian, seed: n as u32, at, yaw: 0.0 });
                    who
                });
                let feet = Vec3::new(x + left, 0.0, ahead);
                send(&mut app, Teleport { who: me, at: feet, yaw: (-left).atan2(if left == 0.0 { -ahead } else { 0.0 }) });
                run(&mut app, 0.05);
                if let Some(who) = driver {
                    // At the wheel at once: whoever has to walk there may meet the player at the door.
                    app.world_mut().get_mut::<Vehicle>(entity).unwrap().seats[0] = Some(who);
                    app.world_mut().entity_mut(who).insert((Seated { car: entity, seat: 0 }, Act::Sit));
                }
                run(&mut app, 0.4);
                let mut fails = |what: String| wrong.push(format!("{} {spot}: {what}", model.id));
                if get::<Vehicle>(&app, entity).seats[0] != driver {
                    fails("its driver is not in it".into());
                    continue;
                }
                if let Some(who) = driver.filter(|_| dead) {
                    app.world_mut().entity_mut(who).insert(Dead { since: 0.0, by: None });
                    run(&mut app, 0.2);
                }
                let (prompt, line) = (app.world().resource::<Prompt>().line(), format!("F  STEAL THE {}", model.name.to_uppercase()));
                // Short when there is a line for E too, as for riding along.
                if !prompt.contains(&line) && !(prompt.contains("E  ") && prompt.contains("F  STEAL")) {
                    fails(format!("the line is {prompt:?}"));
                    continue;
                }
                keys(&mut app, &[Action::EnterCar], Vec2::ZERO);
                let mut seconds = 0.0;
                while seconds < 12.0 && app.world().get::<Seated>(me).is_none() {
                    run(&mut app, 0.1);
                    keys(&mut app, &[], Vec2::ZERO);
                    seconds += 0.1;
                }
                if app.world().get::<Seated>(me).is_none_or(|s| s.car != entity || s.seat != 0) {
                    fails(format!("not at the wheel after {seconds:.0} s"));
                    continue;
                }
                if driver.is_some_and(|d| app.world().get::<Seated>(d).is_some()) || get::<Owner>(&app, entity) != Owner(CORE) {
                    fails("it is not theirs".into());
                }
                let from = get::<Body>(&app, entity).at;
                keys(&mut app, &[], Vec2::Y);
                run(&mut app, 2.5);
                let far = get::<Body>(&app, entity).at.distance(from);
                if far < 1.0 {
                    fails(format!("it drives only {far:.1} m"));
                }
            }
        }
        wrong
    }
    fn nothing_wrong(all: Vec<String>) {
        assert!(all.is_empty(), "{} that cannot be stolen:\n{}", all.len(), all.join("\n"));
    }

    #[test]
    fn every_kind_of_vehicle_can_be_stolen_where_it_is_parked() {
        nothing_wrong(steal_all(Whose { owner: "economy", keeper: Keeper::Civilian, motion: Motion::Still, driven: false, dead: false }));
    }
    #[test]
    fn every_kind_of_vehicle_can_be_stolen_from_its_driver_in_the_traffic() {
        nothing_wrong(steal_all(Whose { owner: "traffic", keeper: Keeper::Civilian, motion: Motion::Guided, driven: true, dead: false }));
    }
    /// As an ambulance or a tow truck is left when its crew has been shot.
    #[test]
    fn every_kind_of_vehicle_can_be_stolen_with_a_dead_driver_at_the_wheel() {
        nothing_wrong(steal_all(Whose { owner: "vehicles", keeper: Keeper::Civilian, motion: Motion::Free, driven: true, dead: true }));
    }
    #[test]
    fn every_kind_of_vehicle_can_be_stolen_from_the_police() {
        nothing_wrong(steal_all(Whose { owner: "police", keeper: Keeper::Police, motion: Motion::Guided, driven: true, dead: false }));
    }
    #[test]
    fn every_kind_of_vehicle_can_be_stolen_from_a_mission() {
        nothing_wrong(steal_all(Whose { owner: "missions", keeper: Keeper::Story, motion: Motion::Free, driven: false, dead: false }));
    }

    /// The driver is not in it yet when the player opens the other door, and takes the seat back no more.
    #[test]
    fn a_car_is_stolen_from_somebody_who_is_just_climbing_in() {
        for wait in [0.0, 0.1, 0.2, 0.4, 0.6] {
            let mut app = plain_with(vec![], whole_fleet());
            let me = me(&app);
            let (at, entity) = (Vec3::new(30.0, 0.0, 0.0), app.world_mut().spawn_empty().id());
            let (keeper, motion, model) = (Keeper::Civilian, Motion::Still, "carter_van".to_string());
            send(&mut app, MakeCar { entity, owner: "traffic", model, paint: 0, keeper, at, yaw: 0.0, motion });
            let driver = someone(&mut app, at + Vec3::new(2.2, 0.0, 1.0), 1);
            send(&mut app, Teleport { who: me, at: at + Vec3::new(-1.7, 0.0, 1.0), yaw: 1.57 });
            run(&mut app, 0.2);
            send(&mut app, GetIn { who: driver, car: entity, seat: 0, force: false });
            let mut seconds = 0.0;
            while seconds < 5.0 && get::<Vehicle>(&app, entity).seats[0] != Some(driver) {
                run(&mut app, 0.02);
                seconds += 0.02;
            }
            assert!(app.world().get::<Seated>(driver).is_none(), "still climbing");
            run(&mut app, wait);
            keys(&mut app, &[Action::EnterCar], Vec2::ZERO);
            run(&mut app, 0.1);
            keys(&mut app, &[], Vec2::ZERO);
            run(&mut app, 7.0);
            assert_eq!(app.world().get::<Seated>(me).map(|s| (s.car, s.seat)), Some((entity, 0)), "after {wait} s");
            assert!(app.world().get::<Seated>(driver).is_none(), "after {wait} s");
        }
    }

    #[test]
    fn no_car_is_made_for_a_boat_or_an_aircraft() {
        let mut app = plain(vec![]);
        for (model, made) in [("harbour_rib", false), ("kestrel_heli", false), ("mote_hatch", true)] {
            let entity = app.world_mut().spawn_empty().id();
            let (keeper, at) = (Keeper::Story, Vec3::new(20.0, 0.0, 0.0));
            let make = MakeCar { entity, owner: "missions", model: model.into(), paint: 0, keeper, at, yaw: 0.0, motion: Motion::Still };
            send(&mut app, make);
            run(&mut app, 0.1);
            assert_eq!(app.world().get::<Vehicle>(entity).is_some(), made, "{model}");
        }
    }

    /// Only the gas, then short taps to the left and the right as well, then long ones.
    #[test]
    fn a_player_gets_fast_on_a_motorbike() {
        for (model, least, seconds) in [(BIKES[0], 20.0, 5.0), (BIKES[1], 18.0, 9.0)] {
            for (tap, every) in [(0.0, 1.0), (0.15, 0.6), (0.7, 0.9)] {
                let mut app = plain(vec![]);
                let me = me(&app);
                let entity = app.world_mut().spawn_empty().id();
                let (at, motion, model) = (Vec3::new(1.2, 0.0, 0.0), Motion::Still, model.to_string());
                send(&mut app, MakeCar { entity, owner: CORE, model, paint: 0xffffff, keeper: Keeper::Nobody, at, yaw: 0.0, motion });
                run(&mut app, 0.2);
                assert!(app.world().resource::<Prompt>().text.contains("GET ON"));
                keys(&mut app, &[Action::EnterCar], Vec2::ZERO);
                run(&mut app, 4.0);
                assert_eq!(get::<Seated>(&app, me).car, entity);
                let mut top = 0.0f32;
                for frame in 0..(seconds * 60.0) as usize {
                    let t = frame as f32 / 60.0;
                    let side = if ((t / every) as usize).is_multiple_of(2) { 1.0 } else { -1.0 };
                    let steer = if t % every < tap { side } else { 0.0 };
                    keys(&mut app, &[], Vec2::new(steer, 1.0));
                    run(&mut app, 1.01 / 60.0);
                    top = top.max(get::<Body>(&app, entity).velocity.length());
                }
                let least = if tap > 0.5 { 7.0 } else { least };
                assert!(
                    app.world().get::<Seated>(me).is_some() && top > least,
                    "{:?} {tap} s taps: {top:.1} m/s",
                    get::<Body>(&app, entity)
                );
            }
        }
    }

    /// A bicycle to the right of the player, who gets on.
    fn on_a_bicycle(boxes: Vec<Obb>, model: &str) -> (App, Entity, Entity) {
        let mut app = plain(boxes);
        let me = me(&app);
        let entity = app.world_mut().spawn_empty().id();
        let (at, motion, model) = (Vec3::new(1.2, 0.0, 0.0), Motion::Still, model.to_string());
        send(&mut app, MakeCar { entity, owner: CORE, model, paint: 0xffffff, keeper: Keeper::Nobody, at, yaw: 0.0, motion });
        run(&mut app, 0.2);
        assert!(app.world().resource::<Prompt>().text.contains("GET ON"));
        keys(&mut app, &[Action::EnterCar], Vec2::ZERO);
        run(&mut app, 4.0);
        assert_eq!(get::<Seated>(&app, me).car, entity);
        (app, me, entity)
    }

    #[test]
    fn a_player_pedals_sprints_hops_brakes_and_leaves_the_bicycle_standing() {
        for model in BICYCLES {
            let (mut app, me, entity) = on_a_bicycle(vec![], model);
            let speed = |app: &App| get::<Body>(app, entity).velocity.length();
            keys(&mut app, &[], Vec2::Y);
            run(&mut app, 10.0);
            let easy = speed(&app);
            assert!((4.5..11.0).contains(&easy) && get::<Bike>(&app, entity).breath > 0.99, "{model}: {easy}");
            keys(&mut app, &[Action::Run], Vec2::Y);
            run(&mut app, 6.0);
            assert!(speed(&app) > easy + 1.0 && get::<Bike>(&app, entity).breath < 0.9, "{model}: {} after {easy}", speed(&app));
            keys(&mut app, &[Action::Handbrake], Vec2::Y);
            run(&mut app, 0.2);
            let up = get::<Body>(&app, entity).at.y;
            assert!(up > 0.1, "{model}: hops {up} m");
            // The key of the handbrake is no brake here.
            assert!(speed(&app) > easy, "{model}: {}", speed(&app));
            for _ in 0..80 {
                if speed(&app) > 0.4 {
                    keys(&mut app, &[], Vec2::NEG_Y);
                    run(&mut app, 0.1);
                }
            }
            keys(&mut app, &[], Vec2::ZERO);
            run(&mut app, 1.0);
            assert!(speed(&app) < 0.2 && app.world().get::<Seated>(me).is_some(), "{model}: {}", speed(&app));
            keys(&mut app, &[Action::EnterCar], Vec2::ZERO);
            run(&mut app, 3.0);
            assert!(app.world().get::<Seated>(me).is_none(), "{model}: got off");
            assert!(get::<Bike>(&app, entity).fall.is_none() && speed(&app) < 0.05, "{model}: on its stand");
        }
    }

    #[test]
    fn a_wall_throws_a_cyclist_off_and_the_bicycle_lies_there() {
        let wall = Obb::new(Vec3::new(0.0, 2.0, 60.0), Vec3::new(40.0, 4.0, 1.0), 0.0, 0.0, Kind::Solid);
        let (mut app, me, entity) = on_a_bicycle(vec![wall], BICYCLES[0]);
        keys(&mut app, &[], Vec2::Y);
        for _ in 0..200 {
            if get::<Bike>(&app, entity).fall.is_none() {
                run(&mut app, 0.1);
            }
        }
        assert!(get::<Bike>(&app, entity).fall.is_some(), "{:?}", get::<Body>(&app, entity));
        // `oc-vehicles` says so as soon as a bike falls.
        send(&mut app, GetOut { who: me, dive: true });
        run(&mut app, 0.1);
        assert!(app.world().get::<Seated>(me).is_none());
        assert_eq!((get::<Act>(&app, me), heard(&app, "GotOut")), (Act::Limp, 1));
        keys(&mut app, &[], Vec2::ZERO);
        run(&mut app, 7.0);
        assert_eq!(get::<Act>(&app, me), Act::Move, "up again");
        assert!(get::<Bike>(&app, entity).fall.is_some(), "it stays as it fell");
    }

    #[test]
    fn a_green_bicycle_at_a_stand_is_for_everybody_and_another_is_somebodys() {
        for (keeper, says) in [(Keeper::Nobody, "GET ON"), (Keeper::Civilian, "STEAL")] {
            let mut app = plain(vec![]);
            let entity = app.world_mut().spawn_empty().id();
            let (at, model) = (Vec3::new(1.2, 0.0, 0.0), BICYCLES[0].to_string());
            send(&mut app, MakeCar { entity, owner: "cycling", model, paint: 0, keeper, at, yaw: 0.0, motion: Motion::Still });
            run(&mut app, 0.2);
            let text = &app.world().resource::<Prompt>().text;
            assert!(text.contains(says), "{keeper:?}: {text}");
        }
    }

    /// "Take my car", says somebody in the story, and the door does not call it theft. In the traffic the word counts no more.
    #[test]
    fn a_car_that_the_story_lends_is_not_stolen() {
        let missions = oc_missions::plugin::MISSIONS;
        for (owner, lent, says) in [(missions, false, "STEAL"), (missions, true, "GET IN"), ("traffic", true, "STEAL")] {
            for keeper in [Keeper::Nobody, Keeper::Story] {
                let mut app = plain(vec![]);
                let entity = app.world_mut().spawn_empty().id();
                if lent {
                    app.world_mut().entity_mut(entity).insert(oc_missions::wants::Lent);
                }
                let (at, model) = (Vec3::new(-2.6, 0.0, 0.0), "mote_hatch".to_string());
                send(&mut app, MakeCar { entity, owner, model, paint: 0, keeper, at, yaw: 0.0, motion: Motion::Free });
                run(&mut app, 0.2);
                let text = &app.world().resource::<Prompt>().text;
                assert_eq!(*text, format!("F  {says} THE MOTE HATCH"), "{owner}, lent {lent}, {keeper:?}");
            }
        }
    }

    #[test]
    fn a_car_whose_driver_is_sent_elsewhere_stops_and_is_quiet() {
        let mut app = plain(vec![]);
        let me = me(&app);
        let car = car(&mut app, CORE, Vec3::new(-2.6, 0.0, 0.0), 0.0, Motion::Free);
        run(&mut app, 0.1);
        keys(&mut app, &[Action::EnterCar], Vec2::ZERO);
        run(&mut app, 4.0);
        keys(&mut app, &[Action::Horn], Vec2::Y);
        run(&mut app, 2.0);
        assert!(get::<Vehicle>(&app, car).horn && get::<Body>(&app, car).velocity.length() > 3.0);
        assert_eq!(heard(&app, "Alarm"), 1, "held down it is one blow of the horn");
        keys(&mut app, &[], Vec2::ZERO);
        run(&mut app, 0.1);
        keys(&mut app, &[Action::Horn], Vec2::Y);
        run(&mut app, 0.1);
        assert_eq!(heard(&app, "Alarm"), 2);
        // The keys stay down.
        send(&mut app, Teleport { who: me, at: Vec3::new(60.0, 0.0, 0.0), yaw: 0.0 });
        run(&mut app, 0.1);
        assert!(!get::<Vehicle>(&app, car).horn && get::<Vehicle>(&app, car).seats[0].is_none());
        run(&mut app, 6.0);
        assert!(get::<Body>(&app, car).velocity.length() < 0.1);
    }

    #[test]
    fn a_car_is_put_beside_the_one_that_stands_there() {
        let mut app = plain(vec![]);
        let place = Vec3::new(40.0, 0.0, 0.0);
        let stands = car(&mut app, CORE, place, 0.0, Motion::Still);
        let moved = car(&mut app, CORE, Vec3::new(40.0, 0.0, 60.0), 0.0, Motion::Still);
        run(&mut app, 0.1);
        send(&mut app, Teleport { who: moved, at: place, yaw: 0.0 });
        run(&mut app, 0.1);
        let [a, b] = [stands, moved].map(|e| get::<Body>(&app, e).at);
        assert!(a.distance(place) < 0.5 && (6.0..8.0).contains(&a.distance(b)), "{a} {b}");
        // Where nobody stands it comes to the place itself, also when that is its own.
        for _ in 0..2 {
            send(&mut app, Teleport { who: moved, at: place - Vec3::Z * 20.0, yaw: 0.0 });
            run(&mut app, 0.1);
            assert!(get::<Body>(&app, moved).at.distance(place - Vec3::Z * 20.0) < 0.5);
        }
    }

    #[test]
    fn a_car_given_to_the_player_waits_for_them() {
        let mut app = plain(vec![]);
        let [given, left] = [Keeper::Player, Keeper::Nobody].map(|keeper| {
            let entity = app.world_mut().spawn_empty().id();
            let at = Vec3::new(260.0, 0.0, if keeper == Keeper::Player { 0.0 } else { 20.0 });
            send(
                &mut app,
                MakeCar { entity, owner: "hideouts", model: "mote_hatch".into(), paint: 0, keeper, at, yaw: 0.0, motion: Motion::Still },
            );
            entity
        });
        run(&mut app, 0.1);
        for entity in [given, left] {
            send(&mut app, Release { entity, to: CORE });
        }
        run(&mut app, 2.5);
        assert!(app.world().get_entity(given).is_ok() && app.world().get_entity(left).is_err());
    }

    #[test]
    fn an_arrest_ends_the_way_into_a_car() {
        let mut app = plain(vec![]);
        let me = me(&app);
        let car = car(&mut app, CORE, Vec3::new(-2.6, 0.0, 0.0), 0.0, Motion::Still);
        run(&mut app, 0.1);
        keys(&mut app, &[Action::EnterCar], Vec2::ZERO);
        run(&mut app, 0.2);
        assert!(app.world().get::<Entering>(me).is_some());
        app.insert_resource(oc_police::wants::PlayerHeld { by: Some(car), hands_up: false });
        run(&mut app, 4.0);
        assert!(app.world().get::<Entering>(me).is_none() && app.world().get::<Seated>(me).is_none());
        assert!(get::<Vehicle>(&app, car).seats[0].is_none());
    }

    #[test]
    fn whoever_two_took_aboard_sits_in_one() {
        let mut app = plain(vec![]);
        let me = me(&app);
        let [a, b] = [-20.0, -40.0].map(|x| car(&mut app, CORE, Vec3::new(x, 0.0, 0.0), 0.0, Motion::Still));
        run(&mut app, 0.1);
        for car in [a, b] {
            app.world_mut().get_mut::<Vehicle>(car).unwrap().seats[0] = Some(me);
        }
        app.world_mut().entity_mut(me).insert(Seated { car: b, seat: 0 });
        run(&mut app, 0.1);
        assert_eq!([a, b].map(|car| get::<Vehicle>(&app, car).seats[0]), [None, Some(me)]);
        assert_eq!(get::<Seated>(&app, me).car, b);
    }

    #[test]
    fn a_key_that_takes_nobody_into_a_car_says_why() {
        // As when the car has changed hands and the player has walked on meanwhile.
        let mut app = plain(vec![]);
        let me = me(&app);
        let car = car(&mut app, CORE, Vec3::new(-9.0, 0.0, 0.0), 0.0, Motion::Still);
        run(&mut app, 0.1);
        send(&mut app, GetIn { who: me, car, seat: 0, force: true });
        app.update();
        let messages = app.world().resource::<Messages<Notice>>();
        let told: Vec<String> = messages.get_cursor().read(messages).map(|n| n.text.clone()).collect();
        assert_eq!(told, ["TOO FAR FROM THE DOOR"]);
        assert!(app.world().get::<Entering>(me).is_none());
    }

    #[test]
    fn one_key_does_not_take_a_car_and_the_boat_beside_it() {
        let mut app = plain(vec![]);
        let me = me(&app);
        let car = car(&mut app, CORE, Vec3::new(-2.6, 0.0, 0.0), 0.0, Motion::Still);
        let boat = app.world_mut().spawn(OffRoad::Boat).id();
        run(&mut app, 0.1);
        for car in [car, boat] {
            send(&mut app, GetIn { who: me, car, seat: 0, force: true });
        }
        run(&mut app, 0.1);
        assert!(app.world().get::<Entering>(me).is_none());
        send(&mut app, GetIn { who: me, car, seat: 0, force: true });
        run(&mut app, 0.1);
        assert!(app.world().get::<Entering>(me).is_some());
    }

    #[test]
    fn getting_out_ends_and_leaves_the_hands_free() {
        let mut app = plain(vec![]);
        let me = me(&app);
        car(&mut app, CORE, Vec3::new(-2.6, 0.0, 0.0), 0.0, Motion::Free);
        run(&mut app, 0.1);
        keys(&mut app, &[Action::EnterCar], Vec2::ZERO);
        run(&mut app, 5.0);
        assert_eq!(get::<Act>(&app, me), Act::Sit);
        send(&mut app, GetOut { who: me, dive: false });
        run(&mut app, 0.1);
        assert_eq!(get::<Act>(&app, me), Act::GetOut);
        run(&mut app, 1.0);
        assert_eq!(get::<Act>(&app, me), Act::Move, "without a step or any key");
    }

    #[test]
    fn whoever_gets_in_or_out_is_seen_all_the_way() {
        for seat in 0..4 {
            let mut app = plain(vec![]);
            let car = car(&mut app, "police", Vec3::new(20.0, 0.0, 0.0), 0.7, Motion::Still);
            let who = someone(&mut app, Vec3::new(22.6, 0.0, 1.0), 3);
            run(&mut app, 0.1);
            let start = get::<Body>(&app, who).at;
            let follow = |app: &mut App, sits: bool| {
                let (mut last, mut most, mut frames, mut between) = (get::<Body>(app, who).at, 0.0_f32, 0, 0);
                while app.world().get::<Seated>(who).is_some() != sits || frames < 5 || app.world().get::<doors::Leaving>(who).is_some() {
                    run(app, 1.0 / 60.0);
                    let at = get::<Body>(app, who).at;
                    most = most.max(at.distance(last));
                    last = at;
                    frames += 1;
                    between += usize::from(matches!(get::<Act>(app, who), Act::GetIn | Act::GetOut));
                    assert!(frames < 600, "seat {seat}: never done");
                }
                (last, most, between)
            };
            send(&mut app, GetIn { who, car, seat, force: false });
            let (hips, most, between) = follow(&mut app, true);
            assert!(hips.distance(start) > 1.0 && between > 40, "seat {seat}: {between} frames at the door");
            // The seat counts from the hips and a standing person from the feet: that much the figure makes good.
            assert!(most < 0.75, "seat {seat}: {most} m in one frame on the way in");
            send(&mut app, GetOut { who, dive: false });
            let (feet, most, between) = follow(&mut app, false);
            assert!(feet.y.abs() < 0.05 && between > 45, "seat {seat}: {feet}, {between} frames on the way out");
            assert!(most < 0.75, "seat {seat}: {most} m in one frame on the way out");
            run(&mut app, 0.2);
            assert_eq!(get::<Act>(&app, who), Act::Move);
            assert!(get::<Body>(&app, who).at.distance(feet) < 0.1, "nor afterwards");
        }
    }

    #[test]
    fn passengers_walk_through_the_bus_to_their_seats_and_out_by_its_door() {
        for seat in 1..4 {
            let mut app = plain(vec![]);
            let bus = app.world_mut().spawn_empty().id();
            let (at, yaw) = (Vec3::new(20.0, 0.0, 0.0), 0.7);
            let (owner, model, motion) = ("transit", "city_bus".into(), Motion::Guided);
            send(&mut app, MakeCar { entity: bus, owner, model, paint: 0xffffff, keeper: Keeper::Civilian, at, yaw, motion });
            let who = someone(&mut app, at + Quat::from_rotation_y(yaw) * Vec3::new(-2.8, 0.0, 4.2), 3);
            run(&mut app, 0.1);
            // Where the feet are in the bus. Nobody goes through its side or a seat, nor jumps.
            let step = |app: &mut App, rolls: f32| {
                let ahead = Quat::from_rotation_y(yaw) * Vec3::Z * rolls;
                let mut body = app.world_mut().get_mut::<Body>(bus).unwrap();
                (body.at, body.velocity) = (body.at + ahead / 60.0, ahead);
                let before = body.at;
                run(app, 1.0 / 60.0);
                let p = Quat::from_rotation_y(-yaw) * (get::<Body>(app, who).at - before);
                let aisle = p.x.abs() < 0.3 || p.z > 4.0 && p.x < 0.3;
                let beside = (p.z - doors::seat_place(&self::bus(), seat).z).abs() < 0.2;
                assert!(p.x < -1.2 || aisle || beside, "seat {seat}: at {p} in the bus");
                p
            };
            let sits = |app: &App| app.world().get::<Seated>(who).is_some();
            let leaves = |app: &App| app.world().get::<doors::Leaving>(who).is_some();
            send(&mut app, GetIn { who, car: bus, seat, force: false });
            let (mut last, mut frames, mut walks) = (step(&mut app, 0.0), 0, 0);
            while !sits(&app) {
                let p = step(&mut app, 0.0);
                assert!(p.distance(last) < 0.6, "seat {seat}: from {last} to {p} on the way in");
                walks += usize::from(get::<Act>(&app, who) == Act::Move && get::<Body>(&app, who).velocity.length() > 1.0);
                (last, frames) = (p, frames + 1);
                assert!(frames < 900, "seat {seat}: never sits, {p}");
            }
            assert!(walks > 120, "seat {seat}: only {walks} frames on foot");
            assert_eq!(get::<Vehicle>(&app, bus).seats[seat as usize], Some(who));
            // It drives off with somebody in the aisle: they wait at the door until it stands.
            send(&mut app, GetOut { who, dive: false });
            last = step(&mut app, 0.0);
            for _ in 0..600 {
                let p = step(&mut app, 4.0);
                assert!(p.distance(last) < 0.6, "seat {seat}: from {last} to {p} on the way out");
                last = p;
            }
            assert!(leaves(&app) && last.distance(Vec3::new(-0.95, 0.42, 4.75)) < 0.1, "seat {seat}: {last} is not the door");
            for _ in 0..90 {
                let p = step(&mut app, 0.0);
                assert!(p.distance(last) < 0.6, "seat {seat}: from {last} to {p} over the sill");
                last = p;
            }
            assert!(!leaves(&app) && last.x < -1.5 && last.y.abs() < 0.05, "seat {seat}: {last} is not the pavement");
        }
    }

    #[test]
    fn a_driver_is_pulled_out_and_the_car_changes_hands() {
        let mut app = plain(vec![]);
        let me = me(&app);
        let car = car(&mut app, "traffic", Vec3::new(-2.6, 0.0, 0.0), 0.0, Motion::Guided);
        let driver = someone(&mut app, Vec3::new(-2.6, 0.0, 0.0), 5);
        send(&mut app, GetIn { who: driver, car, seat: 0, force: false });
        run(&mut app, 0.1);
        assert_eq!(get::<Seated>(&app, driver).car, car);
        keys(&mut app, &[Action::EnterCar], Vec2::ZERO);
        run(&mut app, 5.0);
        assert_eq!(get::<Vehicle>(&app, car).seats[0], Some(me));
        let pulled = format!("pulled_out: Some({driver:?})");
        assert!(app.world().resource::<Heard>().0.iter().any(|h| h.starts_with("GotIn") && h.contains(&pulled)));
        assert_eq!((get::<Owner>(&app, car).0, get::<Motion>(&app, car) == Motion::Guided), (CORE, false));
        assert!(app.world().get::<Seated>(driver).is_none());
        assert!(get::<Body>(&app, driver).at.distance(get::<Body>(&app, car).at) > 1.0);
    }

    #[test]
    fn a_driver_who_locked_the_door_keeps_the_car_until_the_window_is_gone() {
        use oc_theft::wants::{Guarded, NoGuards};
        let mut app = plain(vec![]);
        app.insert_resource(NoGuards(false));
        let me = me(&app);
        let car = car(&mut app, "traffic", Vec3::new(-2.6, 0.0, 0.0), 0.0, Motion::Guided);
        let driver = someone(&mut app, Vec3::new(-2.6, 0.0, 0.0), 5);
        send(&mut app, GetIn { who: driver, car, seat: 0, force: false });
        run(&mut app, 0.1);
        let mut v = app.world_mut().get_mut::<Vehicle>(car).unwrap();
        v.paint = (0..99).find(|p| crate::doors::bolts(&v.model, v.own ^ p)).unwrap();
        keys(&mut app, &[Action::EnterCar], Vec2::ZERO);
        run(&mut app, 3.0);
        // The player stands at the door, and nothing else has changed.
        assert_eq!(get::<Vehicle>(&app, car).seats[0], Some(driver));
        assert_eq!((get::<Owner>(&app, car).0, get::<Motion>(&app, car)), ("traffic", Motion::Guided));
        assert!(get::<crate::doors::Entering>(&app, me).at_lock().is_some() && get::<Guarded>(&app, car).0.held());
        assert!(!get::<Guarded>(&app, car).0.smash(), "with somebody in it no alarm is on");
        app.world_mut().get_mut::<Guarded>(car).unwrap().0.smash();
        run(&mut app, 5.0);
        assert_eq!((get::<Vehicle>(&app, car).seats[0], get::<Owner>(&app, car).0), (Some(me), CORE));
        assert!(app.world().get::<Seated>(driver).is_none());
    }

    #[test]
    fn the_player_indicates_and_the_lamp_goes_out_after_the_turn() {
        let mut app = plain(vec![]);
        let car = car(&mut app, CORE, Vec3::new(2.6, 0.0, 0.0), 0.0, Motion::Still);
        run(&mut app, 0.1);
        keys(&mut app, &[Action::EnterCar], Vec2::ZERO);
        run(&mut app, 4.0);
        keys(&mut app, &[Action::SignalLeft], Vec2::Y);
        run(&mut app, 2.0);
        assert_eq!(get::<Vehicle>(&app, car).blinker, -1);
        // To the left until it has turned enough, however long that takes, and then straight on.
        for _ in 0..80 {
            if get::<Body>(&app, car).yaw.abs() > 1.2 {
                break;
            }
            keys(&mut app, &[], Vec2::new(-1.0, 0.4));
            run(&mut app, 0.1);
        }
        assert_eq!(get::<Vehicle>(&app, car).blinker, -1, "still turning");
        keys(&mut app, &[], Vec2::ZERO);
        run(&mut app, 0.1);
        assert_eq!(get::<Vehicle>(&app, car).blinker, 0);
        keys(&mut app, &[Action::Hazards], Vec2::ZERO);
        run(&mut app, 3.0);
        assert_eq!(get::<Vehicle>(&app, car).blinker, 2);
    }

    #[test]
    fn a_look_behind_turns_the_picture_and_not_the_walker() {
        let mut app = plain(vec![]);
        // A new player looks along -z.
        let me = me(&app);
        run(&mut app, 0.2);
        keys(&mut app, &[Action::LookBehind], Vec2::Y);
        run(&mut app, 1.0);
        assert!(app.world().resource::<View>().forward.z > 0.8, "{:?}", app.world().resource::<View>());
        assert!(get::<Body>(&app, me).at.z < -0.8, "walks on");
        keys(&mut app, &[], Vec2::ZERO);
        run(&mut app, 0.1);
        assert!(app.world().resource::<View>().forward.z < -0.8);
    }

    #[test]
    fn the_camera_has_five_places_in_a_car_and_two_shoulders() {
        let mut app = plain(vec![]);
        let entity = car(&mut app, CORE, Vec3::new(2.6, 0.0, 0.0), 0.0, Motion::Still);
        run(&mut app, 0.1);
        keys(&mut app, &[Action::EnterCar], Vec2::ZERO);
        run(&mut app, 4.0);
        let mut off = Vec::new();
        for _ in 0..5 {
            keys(&mut app, &[], Vec2::ZERO);
            run(&mut app, 1.5);
            off.push(app.world().resource::<View>().eye.z - get::<Body>(&app, entity).at.z);
            keys(&mut app, &[Action::Camera], Vec2::ZERO);
            run(&mut app, 0.1);
        }
        let [normal, wide, bonnet, own, close] = off[..] else { panic!() };
        assert!(wide < normal - 1.0 && normal < close - 0.5 && close < 0.0 && bonnet > 0.8, "{off:?}");
        assert!(own > close + 1.0 && own < bonnet - 0.3 && own.abs() < 1.0, "on the seat: {off:?}");
        let eye = &mut app.world_mut().resource_mut::<Game>().eye;
        assert_eq!((eye.next_view(false, false, true), eye.left), ("LEFT SHOULDER", true));
        assert_eq!((eye.next_view(false, false, true), eye.left), ("RIGHT SHOULDER", false));
    }

    #[test]
    fn the_players_own_eyes_go_where_the_player_goes() {
        let mut app = plain(vec![]);
        let me = me(&app);
        app.world_mut().resource_mut::<Game>().eye.on_foot = crate::game::OWN_ON_FOOT;
        run(&mut app, 0.5);
        // Sideways: the body keeps looking where the picture does. A new player looks along -z.
        keys(&mut app, &[], Vec2::X);
        run(&mut app, 1.0);
        let (body, view) = (get::<Body>(&app, me), *app.world().resource::<View>());
        let off = view.eye - body.at;
        assert!(flat(off).length() < 0.2 && (off.y - 1.62).abs() < 0.05, "{off}");
        assert!(body.at.x.abs() > 0.7 && Vec2::from_angle(body.yaw).dot(Vec2::from_angle(std::f32::consts::PI)) > 0.95, "{body:?}");
        // In a car another view is chosen, and then the same.
        let car = car(&mut app, CORE, body.at + Vec3::X * 2.6, 0.0, Motion::Still);
        keys(&mut app, &[], Vec2::ZERO);
        run(&mut app, 0.2);
        keys(&mut app, &[Action::EnterCar], Vec2::ZERO);
        run(&mut app, 4.2);
        assert_eq!(get::<Seated>(&app, me).car, car);
        assert!(app.world().resource::<Game>().eye.own.is_none());
        assert_eq!(*app.world().resource::<LooksOut>(), LooksOut(false), "seen from behind");
        app.world_mut().resource_mut::<Game>().eye.in_car = OWN_IN_CAR;
        keys(&mut app, &[], Vec2::new(-0.6, 1.0));
        run(&mut app, 2.0);
        let game = app.world().resource::<Game>();
        let (own, at) = (game.own_eyes().expect("at the wheel"), get::<Body>(&app, car));
        assert!(own.wheel.is_some_and(|w| w.1 > 0.1), "to the left: {own:?}");
        assert_eq!(*app.world().resource::<LooksOut>(), LooksOut(true), "the HUD makes room for the dials");
        let seat = Quat::from_rotation_y(-at.yaw) * (own.eye - at.at);
        assert!(seat.x > 0.1 && seat.x < 0.8 && (0.8..1.6).contains(&seat.y) && seat.z.abs() < 1.2, "the driver sits left: {seat}");
    }

    /// Beside a car that waits, from its right; the driver answers by their seed.
    fn at_a_window(seed: u32) -> (App, Entity, Entity) {
        let mut app = plain(vec![]);
        let car = car(&mut app, "traffic", Vec3::new(1.6, 0.0, 0.0), 0.0, Motion::Guided);
        let driver = someone(&mut app, Vec3::new(1.6, 0.0, 0.0), seed);
        send(&mut app, GetIn { who: driver, car, seat: 0, force: false });
        run(&mut app, 0.1);
        assert!(app.world().resource::<Prompt>().text.contains("E  RIDE ALONG"), "{}", app.world().resource::<Prompt>().text);
        keys(&mut app, &[Action::Interact], Vec2::ZERO);
        run(&mut app, 0.1);
        keys(&mut app, &[], Vec2::ZERO);
        (app, car, driver)
    }

    #[test]
    fn a_driver_takes_the_player_along_and_the_wheel_can_be_taken_over() {
        let seed = (0..99).find(|s| passenger::agrees(*s, 0)).unwrap();
        let (mut app, car, driver) = at_a_window(seed);
        let me = me(&app);
        run(&mut app, 4.0);
        assert_eq!((get::<Seated>(&app, me).car, get::<Seated>(&app, me).seat), (car, 1));
        assert_eq!(get::<Vehicle>(&app, car).seats[0], Some(driver), "the driver stays");
        assert_eq!((get::<Owner>(&app, car).0, get::<Motion>(&app, car)), ("traffic", Motion::Guided), "and drives on");
        assert!(app.world().resource::<Prompt>().text.contains("ASK TO STOP"));

        app.world_mut().get_mut::<Vehicle>(car).unwrap().seats[0] = None;
        run(&mut app, 0.1);
        assert!(app.world().resource::<Prompt>().text.contains("TAKE THE WHEEL"));
        keys(&mut app, &[Action::Interact], Vec2::ZERO);
        run(&mut app, 0.2);
        assert_eq!((get::<Seated>(&app, me).seat, get::<Vehicle>(&app, car).seats), (0, [Some(me), None, None, None]));
        assert_eq!((get::<Owner>(&app, car).0, get::<Motion>(&app, car)), (CORE, Motion::Free));
    }

    #[test]
    fn a_passenger_takes_the_wheel_from_a_dead_driver() {
        let seed = (0..99).find(|s| passenger::agrees(*s, 0)).unwrap();
        let (mut app, car, driver) = at_a_window(seed);
        let me = me(&app);
        run(&mut app, 4.0);
        app.world_mut().entity_mut(driver).insert(Dead { since: 0.0, by: None });
        run(&mut app, 0.1);
        assert!(app.world().resource::<Prompt>().text.contains("TAKE THE WHEEL"));
        keys(&mut app, &[Action::Interact], Vec2::ZERO);
        run(&mut app, 0.2);
        assert!(app.world().get::<Seated>(driver).is_none(), "out on the street");
        assert_eq!((get::<Seated>(&app, me).seat, get::<Vehicle>(&app, car).seats), (0, [Some(me), None, None, None]));
        assert_eq!((get::<Owner>(&app, car).0, get::<Motion>(&app, car)), (CORE, Motion::Free));
    }

    #[test]
    fn a_driver_who_was_frightened_can_be_asked_to_stop_again() {
        let seed = (0..99).find(|s| passenger::agrees(*s, 0)).unwrap();
        let (mut app, car, _) = at_a_window(seed);
        let me = me(&app);
        run(&mut app, 4.0);
        // The traffic moves the car; here only its speed matters.
        let goes = |app: &mut App, speed: f32| {
            app.world_mut().get_mut::<Body>(car).unwrap().velocity = Vec3::Z * speed;
            run(app, 0.1);
            app.world().resource::<Prompt>().text.contains("ASK TO STOP")
        };
        assert!(goes(&mut app, 8.0));
        keys(&mut app, &[Action::Interact], Vec2::ZERO);
        assert!(!goes(&mut app, 8.0) && !goes(&mut app, 3.0), "about to stop");
        keys(&mut app, &[], Vec2::ZERO);
        assert!(goes(&mut app, 6.0), "a shot: off again, and the hint is back");
        keys(&mut app, &[Action::Interact], Vec2::ZERO);
        assert!(!goes(&mut app, 2.0));
        goes(&mut app, 0.0);
        run(&mut app, 1.0);
        assert!(app.world().get::<Seated>(me).is_none());
    }

    #[test]
    fn a_passenger_is_let_out_and_another_driver_says_no() {
        let seed = (0..99).find(|s| passenger::agrees(*s, 0)).unwrap();
        let (mut app, _, _) = at_a_window(seed);
        let me = me(&app);
        run(&mut app, 4.0);
        keys(&mut app, &[Action::Interact], Vec2::ZERO);
        run(&mut app, 1.0);
        assert!(app.world().get::<Seated>(me).is_none(), "asked to stop, and out");

        let seed = (0..99).find(|s| !passenger::agrees(*s, 0)).unwrap();
        let (mut app, _, _) = at_a_window(seed);
        let me = self::me(&app);
        run(&mut app, 3.0);
        assert!(app.world().get::<Seated>(me).is_none());
        assert!(!app.world().resource::<Prompt>().text.contains("RIDE ALONG"), "asked once is enough");
    }

    #[test]
    fn the_key_does_what_the_player_reads() {
        /// Another hint for the same key, as a call that can be stopped has, and how often its owner heard the key.
        #[derive(Resource)]
        struct Other(bool, usize);
        fn other(mut other: ResMut<Other>, pressed: Res<Pressed>, mut prompt: ResMut<Prompt>) {
            if other.0 {
                prompt.offer(60, "E  STOP CALL");
            }
            other.1 += pressed.now(Action::Interact) as usize;
        }
        let seed = (0..99).find(|s| passenger::agrees(*s, 0)).unwrap();
        for shown in [true, false] {
            let mut app = plain(vec![]);
            app.insert_resource(Other(shown, 0)).add_systems(Update, other.in_set(Phase::Think));
            let me = me(&app);
            let car = car(&mut app, "traffic", Vec3::new(1.6, 0.0, 0.0), 0.0, Motion::Guided);
            let driver = someone(&mut app, Vec3::new(1.6, 0.0, 0.0), seed);
            send(&mut app, GetIn { who: driver, car, seat: 0, force: false });
            run(&mut app, 0.1);
            keys(&mut app, &[Action::Interact], Vec2::ZERO);
            run(&mut app, 0.1);
            keys(&mut app, &[], Vec2::ZERO);
            run(&mut app, 4.0);
            assert_eq!(app.world().get::<Seated>(me).is_none(), shown, "the other hint was shown: {shown}");
            assert_eq!(app.world().resource::<Other>().1, shown as usize);
        }
    }

    #[test]
    fn a_car_is_not_entered_where_the_key_stood_for_something_else() {
        for (line, enters) in [
            ("F  BOARD THE OTTER ROWING BOAT", false),
            ("E  RIDE TO THE HARBOR, $2 · F  TAKE THE BUS", true),
            ("E  STOP CALL", true),
            // Nothing on F is shown here, and the door opens all the same.
            ("PRESS E FAST TO BREAK FREE  0 %", true),
        ] {
            let mut app = plain(vec![]);
            app.add_systems(Update, (move |mut p: ResMut<Prompt>| p.offer(60, line)).in_set(Phase::Think));
            let me = me(&app);
            car(&mut app, CORE, Vec3::new(2.6, 0.0, 0.0), 0.0, Motion::Still);
            run(&mut app, 0.2);
            keys(&mut app, &[Action::EnterCar], Vec2::ZERO);
            run(&mut app, 4.0);
            assert_eq!(app.world().get::<Seated>(me).is_some(), enters, "{line}");
        }
    }

    #[test]
    fn only_a_driver_of_the_traffic_is_asked_to_stop() {
        for (owner, asked) in [("missions", false), ("traffic", true)] {
            let mut app = plain(vec![]);
            let me = me(&app);
            let cab = car(&mut app, owner, Vec3::new(1.6, 0.0, 0.0), 0.0, Motion::Free);
            let driver = someone(&mut app, Vec3::new(1.6, 0.0, 0.0), 5);
            send(&mut app, GetIn { who: driver, car: cab, seat: 0, force: false });
            send(&mut app, GetIn { who: me, car: cab, seat: 1, force: false });
            run(&mut app, 4.0);
            assert_eq!(get::<Seated>(&app, me).car, cab);
            assert_eq!(app.world().resource::<Prompt>().text.contains("ASK TO STOP"), asked, "{owner}");
            keys(&mut app, &[Action::Interact], Vec2::ZERO);
            run(&mut app, 1.0);
            assert_eq!(app.world().get::<Seated>(me).is_none(), asked, "{owner}");
        }
    }

    #[test]
    fn a_stunned_driver_lets_go_of_the_pedals() {
        let mut app = plain(vec![]);
        let cab = car(&mut app, "police", Vec3::new(30.0, 0.0, 0.0), 0.0, Motion::Free);
        let driver = someone(&mut app, Vec3::new(31.6, 0.0, 0.0), 5);
        send(&mut app, GetIn { who: driver, car: cab, seat: 0, force: false });
        run(&mut app, 4.0);
        assert_eq!(get::<Seated>(&app, driver).car, cab);
        app.world_mut().get_mut::<Pedals>(cab).unwrap().drive = 1.0;
        let after = |app: &mut App, act: Act, seconds: f32| {
            *app.world_mut().get_mut::<Act>(driver).unwrap() = act;
            run(app, seconds);
            assert_eq!(get::<Act>(app, driver), act);
            get::<Body>(app, cab).velocity.length()
        };
        let drives = after(&mut app, Act::Sit, 3.0);
        let rolls = after(&mut app, Act::Limp, 2.0);
        let again = after(&mut app, Act::Sit, 2.0);
        assert!(drives > 5.0 && rolls < drives && again > rolls + 1.0, "{drives} {rolls} {again}");
    }

    #[test]
    fn a_driver_made_for_a_theft_comes_out_of_the_seat_and_not_out_of_the_air() {
        let mut app = plain(vec![]);
        let car = car(&mut app, "traffic", Vec3::new(10.0, 0.0, 10.0), 0.0, Motion::Guided);
        let thief = someone(&mut app, Vec3::new(12.2, 0.0, 10.0), 5);
        run(&mut app, 0.1);
        send(&mut app, GetIn { who: thief, car, seat: 0, force: true });
        let made = |app: &mut App| app.world_mut().query_filtered::<Entity, With<doors::Invented>>().iter(app.world()).next();
        let driver = (0..300).find_map(|_| {
            app.update();
            made(&mut app).filter(|d| app.world().get::<Body>(*d).is_some())
        });
        let driver = driver.expect("a driver");
        let (middle, mut at) = (get::<Body>(&app, car).at, get::<Body>(&app, driver).at);
        assert!(at.distance(middle) < 1.1, "in the seat first, not {} m from the car's middle", at.distance(middle));
        let mut gets_out = false;
        for _ in 0..180 {
            app.update();
            let now = get::<Body>(&app, driver).at;
            assert!(now.distance(at) < 0.4, "{} m in one frame", now.distance(at));
            at = now;
            gets_out |= get::<Act>(&app, driver) == Act::GetOut;
        }
        assert!(gets_out && at.distance(middle) > 1.2, "out: {gets_out}, {at}");
        assert_eq!(get::<Act>(&app, driver), Act::Move);
    }

    /// Every way a theft can end once the driver nobody had seen is out on the street.
    #[test]
    fn a_driver_made_for_a_theft_goes_to_the_crowd_when_it_breaks_off() {
        for end in ["moved away", "dead", "gone", "car gone", "wreck", "in"] {
            let mut app = plain(vec![]);
            let car = car(&mut app, "traffic", Vec3::new(10.0, 0.0, 10.0), 0.0, Motion::Guided);
            let thief = someone(&mut app, Vec3::new(12.2, 0.0, 10.0), 5);
            run(&mut app, 0.1);
            send(&mut app, GetIn { who: thief, car, seat: 0, force: true });
            let made = |app: &mut App| app.world_mut().query_filtered::<Entity, With<doors::Invented>>().iter(app.world()).next();
            let driver = (0..300).find_map(|_| {
                app.update();
                made(&mut app)
            });
            let driver = driver.unwrap_or_else(|| panic!("{end}: nobody came out"));
            assert_eq!(heard(&app, "Release"), 0, "{end}: too early");
            match end {
                "moved away" => send(&mut app, Teleport { who: thief, at: Vec3::new(30.0, 0.0, 0.0), yaw: 0.0 }),
                "dead" => _ = app.world_mut().entity_mut(thief).insert(Dead { since: 0.0, by: None }),
                "gone" => _ = app.world_mut().despawn(thief),
                "car gone" => _ = app.world_mut().despawn(car),
                "wreck" => app.world_mut().get_mut::<Vehicle>(car).unwrap().shape = 0.0,
                _ => {}
            }
            run(&mut app, 3.0);
            let told =
                app.world().resource::<Heard>().0.iter().filter(|h| **h == format!("{:?}", Release { entity: driver, to: "people" }));
            let (told, sits) = (told.count(), end == "in");
            assert_eq!((told, heard(&app, "Release"), heard(&app, "GotIn")), (!sits as usize, !sits as usize, sits as usize), "{end}");
            assert_eq!((made(&mut app), get::<Owner>(&app, driver).0), (None, "people"), "{end}");
        }
    }

    #[test]
    fn a_driver_who_gets_back_into_their_own_car_pulls_nobody_out() {
        let mut app = plain(vec![]);
        let car = car(&mut app, "traffic", Vec3::new(10.0, 0.0, 10.0), 0.0, Motion::Guided);
        let driver = app.world_mut().spawn_empty().id();
        let at = Vec3::new(12.2, 0.0, 10.0);
        send(&mut app, MakePerson { entity: driver, owner: "traffic", role: Role::Civilian, seed: 5, at, yaw: 0.0 });
        run(&mut app, 0.1);
        let people = |app: &mut App| app.world_mut().query::<&Walker>().iter(app.world()).count();
        let before = people(&mut app);
        send(&mut app, GetIn { who: driver, car, seat: 0, force: false });
        run(&mut app, 5.0);
        assert_eq!((get::<Vehicle>(&app, car).seats[0], people(&mut app)), (Some(driver), before));
        assert_eq!((get::<Owner>(&app, car).0, get::<Motion>(&app, car)), ("traffic", Motion::Guided));
        assert!(app.world().resource::<Heard>().0.iter().any(|h| h.starts_with("GotIn") && h.contains("pulled_out: None")));
    }

    /// After a long frame a new car of the traffic had rolled off before its driver was in it, who then stood in the street beside it.
    #[test]
    fn a_driver_who_was_made_with_a_car_on_its_way_is_in_it_and_nobody_catches_one_up() {
        for (owner, speed, sits) in [("traffic", 11.0, true), ("traffic", 0.0, false), ("people", 11.0, false)] {
            let mut app = plain(vec![]);
            let car = car(&mut app, "traffic", Vec3::new(10.0, 0.0, 10.0), 0.0, Motion::Guided);
            let driver = app.world_mut().spawn_empty().id();
            let at = Vec3::new(10.0, 0.0, 3.0);
            send(&mut app, MakePerson { entity: driver, owner, role: Role::Civilian, seed: 5, at, yaw: 0.0 });
            run(&mut app, 0.1);
            app.world_mut().get_mut::<Body>(car).unwrap().velocity = Vec3::Z * speed;
            app.update();
            send(&mut app, GetIn { who: driver, car, seat: 0, force: false });
            app.update();
            assert_eq!(get::<Vehicle>(&app, car).seats[0].is_some(), sits, "{owner} {speed}");
        }
    }

    /// The police ask with `force`, so that a dead colleague does not keep the wheel.
    #[test]
    fn an_officer_who_gets_back_in_does_not_take_the_car_from_the_police() {
        for fallen in [false, true] {
            let mut app = plain(vec![]);
            let car = car(&mut app, "police", Vec3::new(10.0, 0.0, 10.0), 0.0, Motion::Guided);
            let officer = |app: &mut App, x: f32| {
                let (entity, at) = (app.world_mut().spawn_empty().id(), Vec3::new(x, 0.0, 10.0));
                send(app, MakePerson { entity, owner: "police", role: Role::Officer, seed: 5, at, yaw: 0.0 });
                entity
            };
            let me = officer(&mut app, 12.2);
            run(&mut app, 0.1);
            if fallen {
                let mate = officer(&mut app, 10.0);
                run(&mut app, 0.1);
                send(&mut app, GetIn { who: mate, car, seat: 0, force: false });
                run(&mut app, 0.1);
                assert_eq!(get::<Vehicle>(&app, car).seats[0], Some(mate));
                app.world_mut().entity_mut(mate).insert(Dead { since: 0.0, by: None });
            }
            send(&mut app, GetIn { who: me, car, seat: 0, force: true });
            run(&mut app, 6.0);
            assert_eq!(get::<Vehicle>(&app, car).seats[0], Some(me), "fallen: {fallen}");
            assert_eq!((get::<Owner>(&app, car).0, get::<Motion>(&app, car)), ("police", Motion::Guided), "fallen: {fallen}");
        }
    }

    #[test]
    fn nobody_sits_in_a_parked_car_or_in_an_empty_police_car() {
        for (owner, keeper, motion) in [("economy", Keeper::Civilian, Motion::Still), ("police", Keeper::Police, Motion::Guided)] {
            let mut app = plain(vec![]);
            let me = me(&app);
            let entity = app.world_mut().spawn_empty().id();
            let at = Vec3::new(-2.6, 0.0, 0.0);
            send(&mut app, MakeCar { entity, owner, model: "mote_hatch".into(), paint: 0xffffff, keeper, at, yaw: 0.0, motion });
            run(&mut app, 0.1);
            let people = |app: &mut App| app.world_mut().query::<&Walker>().iter(app.world()).count();
            let before = people(&mut app);
            keys(&mut app, &[Action::EnterCar], Vec2::ZERO);
            run(&mut app, 5.0);
            assert_eq!(get::<Vehicle>(&app, entity).seats[0], Some(me), "{owner}");
            assert_eq!(people(&mut app), before, "{owner}: nobody came out");
            assert!(app.world().resource::<Heard>().0.iter().any(|h| h.starts_with("GotIn") && h.contains("pulled_out: None")));
        }
    }

    #[test]
    fn a_car_at_hand_can_be_entered_from_wherever_the_prompt_shows() {
        for model in ["tolvan_box", "mote_hatch"] {
            let (mut offered, mut far) = (0, 0);
            for n in 0..12 {
                // Along the driver's side, from the nose to the tail.
                let mut app = plain(vec![]);
                let me = me(&app);
                let entity = app.world_mut().spawn_empty().id();
                let at = Vec3::new(-2.2, 0.0, 5.0 - n as f32);
                send(
                    &mut app,
                    MakeCar {
                        entity,
                        owner: "economy",
                        model: model.into(),
                        paint: 0,
                        keeper: Keeper::Civilian,
                        at,
                        yaw: 0.0,
                        motion: Motion::Still,
                    },
                );
                run(&mut app, 0.1);
                if app.world().resource::<Game>().reach != Some(entity) {
                    far += 1;
                    continue;
                }
                offered += 1;
                keys(&mut app, &[Action::EnterCar], Vec2::ZERO);
                run(&mut app, 6.0);
                assert_eq!(get::<Vehicle>(&app, entity).seats[0], Some(me), "{model} from {at}");
            }
            assert!(offered > 2 && far > 1, "{model}: {offered} {far}");
        }
    }

    #[test]
    fn nobody_gets_out_into_a_wall_and_teleport_empties_the_seat() {
        let solid = |x: f32, z: f32, w: f32, d: f32| Obb::new(Vec3::new(x, 2.0, z), Vec3::new(w, 4.0, d), 0.0, 0.0, Kind::Solid);
        // A box just big enough for the car.
        let mut app =
            plain(vec![solid(21.3, 0.0, 0.3, 9.0), solid(18.7, 0.0, 0.3, 9.0), solid(20.0, 2.6, 9.0, 0.3), solid(20.0, -2.6, 9.0, 0.3)]);
        let car = car(&mut app, CORE, Vec3::new(20.0, 0.0, 0.0), 0.0, Motion::Still);
        let who = someone(&mut app, Vec3::new(20.0, 0.0, 0.0), 3);
        run(&mut app, 0.1);
        send(&mut app, GetIn { who, car, seat: 0, force: false });
        run(&mut app, 0.1);
        send(&mut app, GetOut { who, dive: false });
        run(&mut app, 1.0);
        assert!(app.world().get::<Seated>(who).is_some(), "there is no room");
        send(&mut app, Teleport { who, at: Vec3::new(0.0, 0.0, 9.0), yaw: 1.0 });
        run(&mut app, 0.1);
        assert!(app.world().get::<Seated>(who).is_none() && get::<Vehicle>(&app, car).seats[0].is_none());
        assert!(get::<Body>(&app, who).at.distance(Vec3::new(0.0, 0.0, 9.0)) < 0.1);
    }

    #[test]
    fn guided_bodies_stay_with_their_guide_until_a_car_strikes_them() {
        let mut app = plain(vec![]);
        let who = someone(&mut app, Vec3::new(30.0, 0.0, 8.0), 3);
        let other = someone(&mut app, Vec3::new(40.0, 0.0, 8.0), 4);
        let car = car(&mut app, "traffic", Vec3::new(30.0, 0.0, 0.0), 0.0, Motion::Free);
        run(&mut app, 0.1);
        for e in [who, other] {
            app.world_mut().entity_mut(e).insert((Motion::Guided, Walk { way: Vec2::X, speed: 2.0, ..default() }));
        }
        app.world_mut().get_mut::<Body>(car).unwrap().velocity = Vec3::Z * 12.0;
        run(&mut app, 1.0);
        assert_eq!(get::<Body>(&app, other).at.x, 40.0);
        assert_eq!(heard(&app, "Struck"), 1);
        assert!(get::<Motion>(&app, who) == Motion::Free && get::<Body>(&app, who).at.z > 9.0);
    }

    #[test]
    fn a_pause_stops_the_world_and_loses_no_message() {
        let mut app = plain(vec![]);
        let who = someone(&mut app, Vec3::new(5.0, 0.0, 0.0), 3);
        run(&mut app, 0.1);
        app.world_mut().get_mut::<Walk>(who).unwrap().way = Vec2::Y;
        app.world_mut().get_mut::<Walk>(who).unwrap().speed = 1.4;
        run(&mut app, 0.5);
        app.world_mut().resource_mut::<Pressed>().focus = Focus::Paused;
        app.update();
        let (at, seconds) = (get::<Body>(&app, who).at, app.world().resource::<Clock>().seconds);
        assert!(at.z > 0.3);
        send(&mut app, Release { entity: who, to: "police" });
        run(&mut app, 2.0);
        assert_eq!((get::<Body>(&app, who).at, app.world().resource::<Clock>().seconds), (at, seconds));
        app.world_mut().resource_mut::<Pressed>().focus = Focus::Game;
        run(&mut app, 0.2);
        assert_eq!(get::<Owner>(&app, who).0, "police");
        assert!(get::<Body>(&app, who).at.z > at.z);
    }

    #[test]
    fn what_nobody_wants_goes_when_nobody_looks() {
        let mut app = plain(vec![]);
        let near = car(&mut app, CORE, Vec3::new(0.0, 0.0, 30.0), 0.0, Motion::Still);
        let far = car(&mut app, "traffic", Vec3::new(0.0, 0.0, -250.0), 0.0, Motion::Still);
        run(&mut app, 2.5);
        assert!(app.world().get_entity(far).is_ok());
        send(&mut app, Release { entity: far, to: CORE });
        run(&mut app, 2.5);
        assert!(app.world().get_entity(far).is_err() && app.world().get_entity(near).is_ok());
    }
}

#[cfg(test)]
mod parking_tests {
    use super::*;
    use crate::game::CARS;
    use std::path::Path;

    #[test]
    fn no_car_is_parked_on_a_built_plot() {
        let read = |id: &str| Model::read(&Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("assets/cars/{id}.json"))).unwrap();
        let models = vec![read(CARS[0]), read(CARS[3]), read(CARS[5])];
        let solids = Solids::from_boxes(vec![]);
        let kerb = [(Vec2::new(0.0, 0.0), Vec2::new(60.0, 0.0))];
        let spawn = Vec2::new(30.0, 10.0);
        assert!(!plan_parking(&kerb, spawn, &models, &solids, &Cleared::default()).is_empty(), "the kerb takes cars when nothing is built");
        let built = Cleared(vec![[-5.0, -5.0, 65.0, 5.0]]);
        assert!(plan_parking(&kerb, spawn, &models, &solids, &built).is_empty(), "the kerb of a built plot takes none");
    }
}
