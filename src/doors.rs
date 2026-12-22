//! Getting into cars and out of them: by the door, over a driver who is pulled out, or in a dive at speed.
//!
//! The numbers come from GameSystems (`BailOut`, `CarjackOdds`) and the Unity game's CarEntry and CarJack.

use crate::{
    car::{Car, Model, forward, left},
    core::{Built, CORE, Centre, Fleet},
    game::Game,
    join::water::Land,
    player::{HEIGHT, RADIUS, Walker},
    sim::{Knocked, gap},
};
use bevy::prelude::*;
use oc_contract::*;
use oc_water::wants::Footing;

// ---- rules --------------------------------------------------------------------------------------------------------------

/// Above this speed (15 km/h) the exit key dives out instead of waiting for the car to stop.
pub const DIVE: f32 = 15.0 / 3.6;
/// A tap takes a car up to this speed; with the key held one runs after it up to `HOLD`.
pub const TAP: f32 = 5.0;
pub const HOLD: f32 = 25.0 / 3.6;
/// How near the driver's door must be, and how much further when the car may still roll.
const REACH: f32 = 2.45;
const ROLLING: f32 = 1.0;
/// Farther from the door than this nobody gets in, also when they touch the car, such as at the back of a truck.
const AT_HAND: f32 = REACH + ROLLING + 1.5;
const CHASE_REACH: f32 = 6.0;
const CHASE_LOST: f32 = 12.0;
const CHASE_SECONDS: f32 = 6.0;
const CHASE_RUN: f32 = 8.0;
/// The driver sees the runner at this distance from the door.
const NOTICE: f32 = 4.5;
const RESIST_SECONDS: f32 = 1.6;
const PULL_SECONDS: f32 = 0.4;
const CLIMB_SECONDS: f32 = 0.5;

/// How long the diver lies still before getting up.
pub fn dive_lie(speed: f32) -> f32 {
    (0.6 + speed.abs() * 0.04).min(1.8)
}
/// The push out of the door.
fn dive_push(speed: f32) -> f32 {
    (2.2 + speed.abs() * 0.03).min(3.0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Temper {
    Comply,
    /// Holds on to the wheel and shoves the thief first.
    Resist,
    /// Chased on the move, floors it.
    Flee,
}
/// The same driver always answers the same way: 15 of 100 flee a runner, 20 resist.
pub fn temper(seed: u32, speed: f32, chased: bool) -> Temper {
    match Dice(seed as u64 ^ 0x6a61_636b).roll() % 100 {
        0..15 if chased && speed >= 1.0 => Temper::Flee,
        15..35 => Temper::Resist,
        _ => Temper::Comply,
    }
}

/// 1 on the driver's side (left), -1 on the other.
fn side_of(seat: u8) -> f32 {
    if seat.is_multiple_of(2) { 1.0 } else { -1.0 }
}

/// Where a seat's floor is, from the middle of the car at road height: x to the left, y up, z ahead.
pub fn seat_place(model: &Model, seat: u8) -> Vec3 {
    if let Some(b) = &model.bike {
        return Vec3::new(0.0, 0.1, b.spec.seat.z - if seat > 0 { 0.34 } else { 0.0 });
    }
    let middle = (model.z[0] + model.z[1]) / 2.0;
    if let Some([x, y, z]) = model.seats.get(seat as usize) {
        return Vec3::new(*x, *y, z - middle);
    }
    let tall = model.size[1] > 2.4;
    let front = model.wheels[0][2] - middle + if tall { 0.35 } else { -1.05 };
    let back = if seat >= 2 { 0.85 } else { 0.0 };
    Vec3::new(side_of(seat) * model.size[0] * 0.19, if tall { 0.85 } else { 0.24 }, front - back)
}

/// Where to stand at a seat's door, in the ground plane.
fn door(car: &Car, model: &Model, seat: u8, side: f32) -> Vec2 {
    let (centre, l, f, half) = car.plan(model);
    centre + l * side * (half.x + RADIUS + 0.1) + f * seat_place(model, seat).z
}

/// A car as something in the way.
#[derive(Clone, Copy)]
pub struct Block {
    pub entity: Entity,
    pub y: f32,
    pub plan: crate::collide::Plan,
}
impl Block {
    fn gap(&self, p: Vec2) -> f32 {
        let (centre, side, forward, half) = self.plan;
        let d = p - centre;
        (Vec2::new(d.dot(side), d.dot(forward)).abs() - half).max(Vec2::ZERO).length()
    }
}

/// Whether a person can stand here, reached from `from` without passing a wall. Returns the feet.
fn standing(land: Land, blocks: &[Block], from: Vec3, p: Vec2) -> Option<Vec3> {
    let y = land.ground(p, from.y + 0.6, 0.1);
    let feet = Vec3::new(p.x, y, p.y);
    if (y - from.y).abs() > 0.8 || land.keep(p, y) != p || land.slide(p, RADIUS, y + 0.36, y + HEIGHT).1.is_some() {
        return None;
    }
    if blocks.iter().any(|b| (b.y - y).abs() < 1.6 && b.gap(p) < RADIUS) {
        return None;
    }
    // Nor through a thin wall between the seat and the spot.
    let start = Vec3::new(from.x, y + 1.0, from.z);
    let way = Vec3::new(p.x - from.x, 0.0, p.y - from.z);
    let length = way.length();
    (length < 0.1 || land.sweep(start, way / length, length, 0.1) >= length - 0.05).then_some(feet)
}

/// Where somebody leaving a seat ends up: the own door, the other one, round the ends, then the nearest free place round the car.
pub fn way_out<'a>(land: impl Into<Land<'a>>, blocks: &[Block], car: &Car, model: &Model, seat: u8) -> Option<Vec3> {
    let land = land.into();
    let (centre, l, f, half) = car.plan(model);
    let from = Vec3::new(centre.x, car.position.y, centre.y);
    let side = side_of(seat);
    let near = [door(car, model, seat, side), door(car, model, seat, -side), centre - f * (half.y + 0.7), centre + f * (half.y + 0.7)];
    let ring = (1..=6).flat_map(|r| {
        let grow = r as f32 * 0.5;
        (0..16).map(move |i| {
            let a = Vec2::from_angle(i as f32 / 16.0 * std::f32::consts::TAU);
            centre + l * a.x * (half.x + grow + 0.4) + f * a.y * (half.y + grow + 0.4)
        })
    });
    near.into_iter().chain(ring).find_map(|p| standing(land, blocks, from, p))
}

// ---- in the game --------------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    /// On the way to the door.
    Walk,
    /// Pulling somebody out.
    Pull,
    Climb,
}

/// A driver made here because `by` pulls them out of a car nobody was seen in. The crowd hears of them when `by` sits; until then
/// nobody looks after them.
#[derive(Component, Clone, Copy, Debug)]
pub struct Invented {
    by: Entity,
}

/// A person on the way into a car.
#[derive(Component, Clone, Copy, Debug)]
pub struct Entering {
    pub car: Entity,
    seat: u8,
    stage: Stage,
    t: f32,
    side: f32,
    /// The driver fights first.
    resist: bool,
    /// Somebody drives this car, but its owner never made a body for them; one is made when they are pulled out.
    unseen: bool,
    pulled: Option<Entity>,
    /// How long the player has been steering away from the door.
    away: f32,
}
impl Entering {
    pub fn walks(&self) -> bool {
        self.stage == Stage::Walk
    }
    /// The seat, and the side (1 is left) whose door is held open by now.
    pub fn door(&self) -> Option<(u8, f32)> {
        (!self.walks()).then_some((self.seat, self.side))
    }
}

type Doorway = (&'static mut Body, &'static mut Walk, &'static mut Act, &'static mut Walker, &'static mut Knocked, &'static Person);
pub type Cars<'w, 's> = Query<
    'w,
    's,
    (Entity, &'static Car, &'static mut Built, &'static mut Vehicle, &'static mut Pedals, &'static mut Motion, &'static mut Owner),
    Without<Person>,
>;

fn flat(v: Vec3) -> Vec2 {
    Vec2::new(v.x, v.z)
}

fn blocks_near(cars: &Cars, fleet: &Fleet, at: Vec3) -> Vec<Block> {
    cars.iter()
        .filter(|c| c.1.position.distance_squared(at) < 300.0)
        .map(|c| Block { entity: c.0, y: c.1.position.y, plan: c.1.plan(&fleet.models[c.2.model]) })
        .collect()
}

/// Takes the wheel away from whoever guided this car: it brakes, and it is core's from now on.
pub(crate) fn seize(car: &mut (Mut<Built>, Mut<Vehicle>, Mut<Pedals>, Mut<Motion>, Mut<Owner>)) {
    let (built, _, pedals, motion, owner) = car;
    **pedals = Pedals { handbrake: true, ..default() };
    motion.set_if_neq(Motion::Free);
    owner.set_if_neq(Owner(CORE));
    built.coasting = false;
}

/// Answers [`GetIn`].
pub(crate) fn answer_get_in(
    mut asked: MessageReader<GetIn>,
    crafts: Query<(), With<OffRoad>>,
    mut commands: Commands,
    fleet: Res<Fleet>,
    centre: Res<Centre>,
    people: Query<(&Body, &Knocked, &Owner, Has<Player>), (With<Person>, Without<Dead>, Without<Seated>, Without<Entering>)>,
    dead: Query<(), With<Dead>>,
    seeds: Query<&Person>,
    mut cars: Cars,
    mut told: MessageWriter<GotIn>,
) {
    let mut busy: Vec<Entity> = Vec::new();
    let asked: Vec<GetIn> = asked.read().copied().collect();
    for g in &asked {
        // One key for the car and for the boat or the aircraft beside it: those take people aboard at once, and are the ones offered.
        if asked.iter().any(|o| o.who == g.who && crafts.contains(o.car)) {
            continue;
        }
        let Ok((body, knocked, whose, player)) = people.get(g.who) else { continue };
        let Ok((_, car, built, mut vehicle, pedals, motion, owner)) = cars.get_mut(g.car) else { continue };
        if g.seat >= 4
            || vehicle.shape <= 0.0
            || car.tip.on()
            || knocked.limp
            || busy.contains(&g.who)
            || vehicle.seats.contains(&Some(g.who))
        {
            continue;
        }
        let inside = vehicle.seats[g.seat as usize];
        if inside.is_some_and(|e| !g.force && !dead.contains(e)) {
            continue;
        }
        let model = &fleet.models[built.model];
        let p = flat(body.at);
        let speed = car.velocity.length();
        if !player && inside.is_none() && (gap(car, model, p) < 0.05 || body.at.distance(centre.0) > 70.0) {
            // Out of sight, or put into the car by whoever made them: no need to act it out.
            vehicle.seats[g.seat as usize] = Some(g.who);
            busy.push(g.who);
            commands.entity(g.who).try_insert((Seated { car: g.car, seat: g.seat }, Act::Sit));
            told.write(GotIn { who: g.who, car: g.car, seat: g.seat, pulled_out: None });
            continue;
        }
        let own = side_of(g.seat);
        let far = |side: f32| p.distance(door(car, model, g.seat, side));
        // The driver's seat can be reached from the pavement side too, over the other seat.
        let side = if far(-own) + 0.8 < far(own) { -own } else { own };
        let reach = if player { AT_HAND } else { 9.0 };
        if speed > TAP || far(side) > reach || (body.at.y - car.position.y).abs() > 1.6 {
            continue;
        }
        // Only a car that its owner moves can have a driver without a body. A parked one is empty, and so is a police car whose
        // crew got out, and so is one whose own driver comes back to it.
        let guided = *motion == Motion::Guided && vehicle.keeper == Keeper::Civilian;
        let unseen = g.seat == 0 && inside.is_none() && guided && *whose != *owner;
        let seed = inside.and_then(|e| seeds.get(e).ok()).map_or(g.car.index_u32() ^ vehicle.paint, |p| p.seed);
        let driver = unseen || inside.is_some_and(|e| !dead.contains(e));
        // Beside the driver one only rides along. And nobody takes a car away from themselves: an officer who gets back in
        // drives on for the police.
        if player && g.seat == 0 || g.force && *whose != *owner {
            seize(&mut (built, vehicle, pedals, motion, owner));
        }
        busy.push(g.who);
        commands.entity(g.who).try_insert(Entering {
            car: g.car,
            seat: g.seat,
            stage: Stage::Walk,
            t: 0.0,
            side,
            resist: driver && side == own && temper(seed, speed, false) == Temper::Resist,
            unseen,
            pulled: None,
            away: 0.0,
        });
    }
}

/// Plays the way into the car: to the door, the driver out, the thief in.
pub(crate) fn step_entering(
    mut commands: Commands,
    (town, footing): (Res<Town>, Option<Res<Footing>>),
    fleet: Res<Fleet>,
    clock: Res<Clock>,
    (pressed, police): (Res<Pressed>, Option<Res<oc_police::wants::PlayerHeld>>),
    mut entering: Query<(Entity, &mut Entering, Has<Player>, Has<Dead>)>,
    mut people: Query<Doorway>,
    dead: Query<(), With<Dead>>,
    mut cars: Cars,
    mut got_in: MessageWriter<GotIn>,
    mut got_out: MessageWriter<GotOut>,
    mut make: MessageWriter<MakePerson>,
    mut hurt: MessageWriter<Hurt>,
) {
    let land = Land::new(&town.solids, footing.as_deref());
    for (who, mut e, player, is_dead) in &mut entering {
        let stop = |commands: &mut Commands, people: &mut Query<Doorway>| {
            commands.entity(who).try_remove::<Entering>();
            if let Ok((_, mut walk, mut act, ..)) = people.get_mut(who) {
                *walk = Walk::default();
                if *act == Act::GetIn {
                    *act = Act::Move;
                }
            }
        };
        let blocks = match cars.get(e.car) {
            Ok(c) => blocks_near(&cars, &fleet, c.1.position),
            Err(_) => {
                stop(&mut commands, &mut people);
                continue;
            }
        };
        let Ok((_, car, mut built, mut vehicle, mut pedals, mut motion, mut owner)) = cars.get_mut(e.car) else { continue };
        let model = &fleet.models[built.model];
        let Ok((mut body, mut walk, mut act, _, mut knocked, _)) = people.get_mut(who) else { continue };
        e.t += clock.dt;
        let seat = e.seat as usize;
        let caught = player && police.as_ref().is_some_and(|p| p.by.is_some() || p.hands_up);
        if is_dead || caught || knocked.limp || vehicle.shape <= 0.0 || car.tip.on() || car.velocity.length() > HOLD + 1.0 || e.t > 5.0 {
            stop(&mut commands, &mut people);
            continue;
        }
        let place = door(car, model, e.seat, e.side);
        let to = place - flat(body.at);
        let (_, _, _, half) = car.plan(model);
        let inwards = -left(car.yaw) * e.side;
        *walk = Walk { way: Vec2::ZERO, speed: 0.0, face: Some(inwards.x.atan2(inwards.y)), jump: false };
        if e.stage != Stage::Walk {
            // The car may still roll its last metre; whoever holds the door goes with it.
            body.at += Vec3::new(car.velocity.x, 0.0, car.velocity.y) * clock.dt;
        }
        match e.stage {
            Stage::Walk => {
                let d = to.length();
                if player {
                    e.away = if pressed.focus == Focus::Game && pressed.step.length() > 0.5 { e.away + clock.dt } else { 0.0 };
                }
                if e.away > 0.7 {
                    stop(&mut commands, &mut people);
                } else if d < 0.3 || e.t > 1.3 && d < half.x + 0.6 {
                    let full = e.unseen || vehicle.seats[seat].is_some_and(|x| x != who);
                    (e.stage, e.t) = (if full { Stage::Pull } else { Stage::Climb }, 0.0);
                } else {
                    let speed = (if d > 1.6 { 4.2 } else { 2.4_f32 }).min(d * 6.0).max(0.8) + car.velocity.length();
                    *walk = Walk { way: to / d, speed, face: None, jump: false };
                }
            }
            Stage::Pull => {
                *act = Act::GetIn;
                knocked.leaving = Some(e.car);
                if e.resist {
                    if e.t >= RESIST_SECONDS / 2.0 && e.t - clock.dt < RESIST_SECONDS / 2.0 {
                        let by = vehicle.seats[seat];
                        hurt.write(Hurt { who, by, amount: 4.0, how: Harm::Fist, at: body.at + Vec3::Y * 1.3, push: Vec3::ZERO });
                    }
                    if e.t < RESIST_SECONDS {
                        continue;
                    }
                    (e.resist, e.t) = (false, 0.0);
                }
                if e.t < PULL_SECONDS {
                    continue;
                }
                // Out on the driver's own side, a step behind the door, where the thief is not standing.
                let own = side_of(e.seat);
                let from = Vec3::new(car.position.x, car.position.y, car.position.z);
                let beside = door(car, model, e.seat, own) - forward(car.yaw) * 0.95 + left(car.yaw) * own * 0.35;
                let feet = standing(land, &blocks, from, beside).or_else(|| way_out(land, &blocks, car, model, e.seat)).unwrap_or(body.at);
                let yaw = car.yaw + own * std::f32::consts::FRAC_PI_2;
                if let Some(out) = vehicle.seats[seat].take() {
                    let limp = dead.contains(out);
                    commands.entity(out).try_remove::<Seated>();
                    if let Ok((mut body, mut walk, mut act, mut walker, mut knocked, _)) = people.get_mut(out) {
                        *walker = Walker::new(feet, yaw);
                        walker.velocity = left(car.yaw) * own * 1.8;
                        (body.at, body.yaw, body.velocity) = (feet, yaw, Vec3::new(walker.velocity.x, 0.0, walker.velocity.y));
                        *walk = Walk::default();
                        *act = if limp { Act::Limp } else { Act::GetOut };
                        *knocked = Knocked { down: 0.7, limp, leaving: Some(e.car), safe: 1.0, ..default() };
                    }
                    got_out.write(GotOut { who: out, car: e.car });
                    e.pulled = Some(out);
                } else if e.unseen {
                    let out = commands.spawn(Invented { by: who }).id();
                    let seed = e.car.index_u32() ^ vehicle.paint;
                    make.write(MakePerson { entity: out, owner: "people", role: Role::Civilian, seed, at: feet, yaw });
                    e.pulled = Some(out);
                }
                e.unseen = false;
                (e.stage, e.t) = (Stage::Climb, 0.0);
            }
            Stage::Climb => {
                *act = Act::GetIn;
                knocked.leaving = Some(e.car);
                if vehicle.seats[seat].is_some_and(|x| x != who) {
                    stop(&mut commands, &mut people);
                    continue;
                }
                vehicle.seats[seat] = Some(who);
                // Across the other seat it takes a little longer.
                if e.t < CLIMB_SECONDS * if e.side == side_of(e.seat) { 1.0 } else { 1.7 } {
                    continue;
                }
                *act = Act::Sit;
                *walk = Walk::default();
                *knocked = Knocked::default();
                if player && seat == 0 {
                    motion.set_if_neq(Motion::Free);
                    owner.set_if_neq(Owner(CORE));
                    vehicle.siren = false;
                    vehicle.lights = false;
                }
                if seat == 0 {
                    *pedals = Pedals::default();
                    built.coasting = false;
                    vehicle.horn = false;
                }
                commands.entity(who).try_insert(Seated { car: e.car, seat: e.seat }).try_remove::<Entering>();
                got_in.write(GotIn { who, car: e.car, seat: e.seat, pulled_out: e.pulled });
                if let Some(out) = e.pulled {
                    commands.entity(out).try_remove::<Invented>();
                }
            }
        }
    }
}

/// Whoever was to take the car gave up, died or is gone: the driver made for it joins the crowd, or they would stand there for ever.
pub(crate) fn hand_over(
    mut commands: Commands,
    invented: Query<(Entity, &Invented)>,
    entering: Query<&Entering>,
    mut release: MessageWriter<Release>,
) {
    for (out, i) in &invented {
        if !entering.get(i.by).is_ok_and(|e| e.pulled == Some(out)) {
            commands.entity(out).try_remove::<Invented>();
            release.write(Release { entity: out, to: "people" });
        }
    }
}

/// Somebody who gave up on the way in must not keep the seat.
pub(crate) fn free_seats(
    mut cars: Query<(Entity, &mut Vehicle, Option<&mut Pedals>)>,
    known: Query<(Option<&Seated>, Has<Entering>), With<Person>>,
    seated: Query<(Entity, &Seated)>,
    mut commands: Commands,
) {
    for (car, mut vehicle, mut pedals) in &mut cars {
        for seat in 0..4 {
            // Two of them may have taken somebody aboard at the same moment; they sit in one.
            let here = |who| known.get(who).is_ok_and(|(sits, enters)| enters || sits.is_some_and(|s| s.car == car));
            if vehicle.seats[seat].is_some_and(|who| !here(who)) {
                vehicle.seats[seat] = None;
                if seat == 0 {
                    // Sent elsewhere or gone, with a foot on the gas perhaps: the car does not drive on without them.
                    vehicle.horn = false;
                    if let Some(pedals) = &mut pedals {
                        **pedals = Pedals { handbrake: true, ..default() };
                    }
                }
            }
        }
    }
    for (who, sits) in &seated {
        if !cars.get(sits.car).is_ok_and(|v| v.1.seats[sits.seat as usize & 3] == Some(who)) {
            commands.entity(who).try_remove::<Seated>().try_insert(Act::Move);
        }
    }
}

/// Answers [`GetOut`]. Whoever asks in a car that is too fast waits up to six seconds for it to slow down.
pub(crate) fn answer_get_out(
    mut asked: MessageReader<GetOut>,
    mut waiting: Local<Vec<(GetOut, f32)>>,
    mut commands: Commands,
    (town, footing): (Res<Town>, Option<Res<Footing>>),
    fleet: Res<Fleet>,
    clock: Res<Clock>,
    seated: Query<(&Seated, Has<Player>, Has<Dead>)>,
    mut people: Query<Doorway>,
    mut cars: Cars,
    mut told: MessageWriter<GotOut>,
    mut notice: MessageWriter<Notice>,
) {
    let land = Land::new(&town.solids, footing.as_deref());
    for g in asked.read() {
        if !waiting.iter().any(|(w, _)| w.who == g.who) {
            waiting.push((*g, 0.0));
        }
    }
    waiting.retain_mut(|(g, waited)| {
        *waited += clock.dt;
        let Ok((sits, player, dead)) = seated.get(g.who) else { return false };
        let Ok(c) = cars.get(sits.car) else { return false };
        let blocks = blocks_near(&cars, &fleet, c.1.position);
        let Ok((_, car, mut built, mut vehicle, mut pedals, mut motion, _)) = cars.get_mut(sits.car) else { return false };
        let model = &fleet.models[built.model];
        let speed = car.velocity.length();
        // A bike that falls throws its rider at any speed.
        let thrown = g.dive && model.bike.is_some();
        let dive = g.dive && (speed > DIVE || thrown) && !dead;
        if speed > DIVE && !dive {
            return *waited < 6.0 && !player;
        }
        let side = side_of(sits.seat);
        let spot = if dive {
            let from = Vec3::new(car.position.x, car.position.y, car.position.z);
            let beside = [side, -side].into_iter().find_map(|s| {
                let p = door(car, model, sits.seat, s) + left(car.yaw) * s * 0.15;
                standing(land, &blocks, from, p).map(|feet| (feet, s))
            });
            beside.or_else(|| way_out(land, &blocks, car, model, sits.seat).filter(|_| thrown).map(|feet| (feet, side)))
        } else {
            way_out(land, &blocks, car, model, sits.seat).map(|feet| (feet, side))
        };
        let Some((feet, side)) = spot else {
            if player {
                notice.write(Notice { text: "NO ROOM TO GET OUT".into(), big: false, answer: false });
            }
            return *waited < 6.0 && !player;
        };
        vehicle.seats[sits.seat as usize & 3] = None;
        if sits.seat == 0 {
            *pedals = Pedals::default();
            vehicle.horn = false;
            built.coasting = dive;
            motion.set_if_neq(Motion::Free);
        }
        commands.entity(g.who).try_remove::<Seated>();
        told.write(GotOut { who: g.who, car: sits.car });
        let Ok((mut body, mut walk, mut act, mut walker, mut knocked, _)) = people.get_mut(g.who) else { return false };
        *walk = Walk::default();
        *walker = Walker::new(feet, car.yaw);
        *knocked = Knocked { down: 0.3, leaving: Some(sits.car), safe: 0.6, ..default() };
        *act = if dead { Act::Limp } else { Act::GetOut };
        if dive {
            let velocity = car.velocity * 0.85 + left(car.yaw) * side * dive_push(speed);
            walker.position.y += 0.35;
            walker.throw(velocity, 1.1);
            *knocked = Knocked { down: dive_lie(speed), limp: true, shown: true, leaving: Some(sits.car), safe: 1.5, ..default() };
            *act = Act::Limp;
        }
        (body.at, body.yaw) = (walker.position, walker.yaw);
        body.velocity = Vec3::new(walker.velocity.x, if dive { 1.1 } else { 0.0 }, walker.velocity.y);
        false
    });
}

/// The run after a rolling car with the key held.
#[derive(Default)]
pub(crate) struct Chase {
    car: Option<Entity>,
    t: f32,
    unheld: f32,
    noticed: bool,
    /// Seconds before the next one may start.
    rest: f32,
}

/// The player's own hand on the door: the prompt, the key, and the run after a rolling car.
pub(crate) fn player_at_door(
    pressed: Res<Pressed>,
    clock: Res<Clock>,
    town: Res<Town>,
    fleet: Res<Fleet>,
    mut game: ResMut<Game>,
    mut prompt: ResMut<Prompt>,
    mut chase: Local<Chase>,
    police: Option<Res<oc_police::wants::PlayerHeld>>,
    mut player: Query<(Entity, &Body, &Walker, &Knocked, &mut Walk, Option<&Seated>, Option<&Entering>, Has<Dead>), With<Player>>,
    mut cars: Cars,
    seeds: Query<&Person>,
    mut get_in: MessageWriter<GetIn>,
    mut get_out: MessageWriter<GetOut>,
    mut alarm: MessageWriter<Alarm>,
) {
    game.reach = None;
    game.sitting += clock.dt;
    chase.rest = (chase.rest - clock.dt).max(0.0);
    let Ok((me, body, walker, knocked, mut walk, seated, entering, dead)) = player.single_mut() else { return };
    let caught = police.is_some_and(|p| p.by.is_some());
    let tap = pressed.now(Action::EnterCar) && pressed.focus == Focus::Game && !caught;
    if let Some(seated) = seated {
        chase.car = None;
        if tap && !dead && game.sitting > 0.4 {
            let speed = cars.get(seated.car).map_or(0.0, |c| c.1.velocity.length());
            get_out.write(GetOut { who: me, dive: speed > DIVE });
        }
        return;
    }
    game.sitting = 0.0;
    if let Some(entering) = entering {
        // Still the car at hand, for whoever watches.
        (game.reach, chase.car) = (Some(entering.car), None);
        return;
    }
    if dead || caught || knocked.limp || pressed.focus != Focus::Game {
        chase.car = None;
        return;
    }
    let (feet, ahead) = (flat(body.at), forward(walker.yaw));

    if let Some(target) = chase.car {
        let held = pressed.is(Action::EnterCar);
        chase.t += clock.dt;
        chase.unheld = if held { 0.0 } else { chase.unheld + clock.dt };
        let Ok((_, car, built, vehicle, pedals, motion, owner)) = cars.get_mut(target) else {
            chase.car = None;
            return;
        };
        let model = &fleet.models[built.model];
        let [a, b] = [1.0, -1.0].map(|s| door(car, model, 0, s));
        let place = if feet.distance(a) <= feet.distance(b) { a } else { b };
        let to = place - feet;
        let (d, speed) = (to.length(), car.velocity.length());
        if chase.unheld > 0.25 || chase.t > CHASE_SECONDS || d > CHASE_LOST {
            (chase.car, chase.rest) = (None, 0.6);
            return;
        }
        game.reach = Some(target);
        prompt.offer(20, format!("HOLD F  JACK THE {}", model.name.to_uppercase()));
        if !chase.noticed && d < NOTICE {
            chase.noticed = true;
            let seed = vehicle.seats[0].and_then(|e| seeds.get(e).ok()).map_or(target.index_u32() ^ vehicle.paint, |p| p.seed);
            if temper(seed, speed, true) == Temper::Flee {
                // The drivers' own lane decides how one floors it; here the run is over.
                alarm.write(Alarm { at: car.position, kind: AlarmKind::Fight, by: Some(me), reach: 12.0 });
                (chase.car, chase.rest) = (None, 2.5);
                return;
            }
            seize(&mut (built, vehicle, pedals, motion, owner));
        }
        if d < REACH + ROLLING && speed < TAP {
            get_in.write(GetIn { who: me, car: target, seat: 0, force: true });
            (chase.car, chase.rest) = (None, 0.6);
            return;
        }
        let lead = forward(car.yaw) * speed * (d / 8.0).clamp(0.05, 0.4);
        let way = (to + lead).normalize_or_zero();
        *walk = Walk { way, speed: (speed + 1.2 + 0.8 * d).clamp(2.95, CHASE_RUN), face: None, jump: false };
        return;
    }

    // The nearest door, one in front before one behind.
    let mut best: Option<(f32, Entity, f32)> = None;
    for (entity, car, built, vehicle, ..) in &cars {
        let speed = car.velocity.length();
        let up = (car.position.y - body.at.y).abs();
        if vehicle.shape <= 0.0 || car.tip.on() || speed > HOLD || up > 1.2 || car.position.distance_squared(body.at) > 144.0 {
            continue;
        }
        let model = &fleet.models[built.model];
        let reach = if speed > TAP {
            CHASE_REACH
        } else if speed > 0.3 {
            REACH + ROLLING
        } else {
            REACH
        };
        for side in [1.0, -1.0] {
            let to = door(car, model, 0, side) - feet;
            let d = to.length();
            let touching = gap(car, model, feet) < 1.5 && speed <= TAP;
            let score = d + 0.35 * (1.0 - to.normalize_or_zero().dot(ahead));
            if d > if touching { AT_HAND } else { reach } || best.is_some_and(|b| b.0 <= score) {
                continue;
            }
            let start = body.at + Vec3::Y * 1.0;
            let way = Vec3::new(to.x, 0.0, to.y);
            if d < 0.1 || town.solids.sweep(start, way / d, d, 0.1) > d - 0.1 {
                best = Some((score, entity, speed));
            }
        }
    }
    let Some((_, target, speed)) = best else { return };
    let Ok((_, _, built, vehicle, _, motion, owner)) = cars.get(target) else { return };
    let model = &fleet.models[built.model];
    let name = model.name.to_uppercase();
    game.reach = Some(target);
    if speed > TAP {
        prompt.offer(20, format!("HOLD F  JACK THE {name}"));
        if pressed.is(Action::EnterCar) && chase.rest == 0.0 {
            *chase = Chase { car: Some(target), ..default() };
        }
        return;
    }
    let taken = vehicle.seats[0].is_some() || *motion == Motion::Guided || owner.0 != CORE && vehicle.keeper != Keeper::Player;
    let what = match (taken, model.bike.is_some()) {
        (true, _) => "STEAL",
        (_, true) => "GET ON",
        _ => "GET IN",
    };
    prompt.offer(20, format!("F  {what} THE {name}"));
    if tap {
        get_in.write(GetIn { who: me, car: target, seat: 0, force: true });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::collide::{Kind, Obb, World};
    use std::path::Path;

    fn model() -> Model {
        Model::read(&Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/cars/mote_hatch.json")).unwrap()
    }
    fn wall(x: f32) -> Obb {
        Obb::new(Vec3::new(x, 2.0, 0.0), Vec3::new(0.3, 4.0, 30.0), 0.0, 0.0, Kind::Solid)
    }

    #[test]
    fn the_way_out_is_the_free_door_and_never_inside_or_behind_a_wall() {
        let (m, car) = (model(), Car::new(Vec3::ZERO, 0.0));
        let open = way_out(&World::default(), &[], &car, &m, 0).unwrap();
        assert!(open.x > 1.0, "the driver's door is on the left (+x when facing +z): {open}");
        let solids = World::from_boxes(vec![wall(1.3)]);
        let other = way_out(&solids, &[], &car, &m, 0).unwrap();
        assert!(other.x < -1.0, "{other}");
        let solids = World::from_boxes(vec![wall(1.3), wall(-1.3)]);
        let end = way_out(&solids, &[], &car, &m, 0).unwrap();
        assert!(end.x.abs() < 0.9 && end.z < -2.0, "{end}");
        let shut = [wall(1.3), wall(-1.3), turned(2.6), turned(-2.6)];
        assert!(way_out(&World::from_boxes(shut.to_vec()), &[], &car, &m, 0).is_none());
        // Another car at the door blocks it too.
        let beside = Car::new(Vec3::new(2.4, 0.0, 0.0), 0.0);
        let block = Block { entity: Entity::PLACEHOLDER, y: 0.0, plan: beside.plan(&m) };
        assert!(way_out(&World::default(), &[block], &car, &m, 0).unwrap().x < -1.0);
    }
    fn turned(z: f32) -> Obb {
        Obb::new(Vec3::new(0.0, 2.0, z), Vec3::new(30.0, 4.0, 0.3), 0.0, 0.0, Kind::Solid)
    }

    #[test]
    fn some_drivers_fight_some_flee_most_give_in() {
        let count = |t: Temper, speed, chased| (0..2000).filter(|s| temper(*s, speed, chased) == t).count();
        assert!((220..380).contains(&count(Temper::Flee, 6.0, true)));
        assert!((320..480).contains(&count(Temper::Resist, 6.0, true)));
        assert_eq!(count(Temper::Flee, 0.0, false), 0);
    }
}
