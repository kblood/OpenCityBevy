//! Getting into cars and out of them: by the door, over a driver who is pulled out, or in a dive at speed.
//!
//! The numbers come from GameSystems (`BailOut`, `CarjackOdds`) and the Unity game's CarEntry and CarJack.

use crate::{
    car::{Car, Model, forward, left},
    core::{Built, CORE, Centre, Fleet},
    game::Game,
    join::{partner::Partner, water::Land},
    player::{HEIGHT, RADIUS, Walker},
    sim::{Knocked, gap},
};
use bevy::prelude::*;
use oc_contract::*;
use oc_theft::wants as theft;
use oc_vehicles::{damage::Damage, facts};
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
/// Farther from the door than this nobody gets in who does not stand right at the car.
const AT_HAND: f32 = REACH + ROLLING + 1.5;
/// Whoever stands this near to the metal is at the car, also at the back of a truck or a bus: they walk round it to the door.
const TOUCHES: f32 = 1.5;
const CHASE_REACH: f32 = 6.0;
const CHASE_LOST: f32 = 12.0;
const CHASE_SECONDS: f32 = 6.0;
const CHASE_RUN: f32 = 8.0;
/// The driver sees the runner at this distance from the door.
const NOTICE: f32 = 4.5;
const RESIST_SECONDS: f32 = 1.6;
const PULL_SECONDS: f32 = 0.4;
const CLIMB_SECONDS: f32 = 0.5;
/// Others take their time over it, and are seen to: the way in from the door, and the way out from the seat.
const SEEN_CLIMB: f32 = 0.8;
const OUT_SECONDS: f32 = 0.55;
const SEEN_OUT: f32 = 0.9;
/// So much of that the door takes to open before anybody moves.
const DOOR_FIRST: f32 = 0.25;
/// How high the hips are over the feet of somebody bent over in a car door, as the poses "get-in" and "get-out" have them.
const BENT: f32 = 0.64;
/// Metres a second through a bus: the player, and everybody else.
const HURRIES: f32 = 2.4;
const STROLLS: f32 = 1.4;
/// Nobody steps down from a bus that is faster than this.
const HALTED: f32 = 0.6;
/// Nobody passes between two cars, or a car and a wall, closer to the metal than this; a little less than a person's half width.
const SHY: f32 = 0.27;
/// The farthest walk round the cars to a door that is free: from the tail of a truck round its other end.
const ROUND: f32 = 16.0;
/// The other door is worth this many metres more.
const ACROSS: f32 = 0.8;
const WRECK: &str = "IT IS A WRECK";
const LIES: &str = "IT DOES NOT STAND ON ITS WHEELS";
const TOO_FAST: &str = "TOO FAST TO GET IN";
const NO_ROOM_IN: &str = "NO ROOM TO GET IN";
const TOO_FAR: &str = "TOO FAR FROM THE DOOR";
/// The key again within this time, and one climbs out over an end of the car.
const INSISTS: f32 = 4.0;

/// How long the diver lies still before getting up.
pub fn dive_lie(speed: f32) -> f32 {
    (0.6 + speed.abs() * 0.04).min(1.8)
}
/// The push out of the door, sideways. A fifth of the speed, between 1 and 2 m/s: at 5 m/s a bigger push would turn the roll more
/// than 15 degrees off the car's way.
fn dive_push(speed: f32) -> f32 {
    (speed.abs() * 0.2).clamp(1.0, 2.0)
}
/// Below this speed a dive out of a car hurts nobody (15 km/h).
const DIVE_SAFE: f32 = 15.0 / 3.6;
/// Scrapes from 40 km/h, and from 90 km/h it is serious: 8 health at 40 km/h, 45 at 90, 100 at most.
const SCRAPE: f32 = 40.0 / 3.6;
/// The health a dive out of a car takes off, by speed in m/s: nothing under 15 km/h, a scrape at 40, serious from 90.
pub(crate) fn dive_harm(speed: f32) -> f32 {
    let v = speed.abs();
    if v < DIVE_SAFE {
        0.0
    } else if v < SCRAPE {
        8.0 * (v - DIVE_SAFE) / (SCRAPE - DIVE_SAFE)
    } else {
        (8.0 + (v - SCRAPE) * 37.0 / (25.0 - SCRAPE)).min(100.0)
    }
}

/// The velocity one has on leaving a moving car: the car's own, and the push out of the door on its left or right. `side` is +1
/// or -1, and `left` the car's left in the ground plane.
pub(crate) fn dive_velocity(car: Vec2, left: Vec2, side: f32, speed: f32) -> Vec2 {
    car + left * side * dive_push(speed)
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

/// Whether this driver locks the door behind them: one in four, always the same ones, and in no car that has nothing to lock.
pub fn bolts(model: &str, seed: u32) -> bool {
    oc_theft::locks::grade(model) > 0 && Dice(seed as u64 ^ 0x626f_6c74).roll().is_multiple_of(4)
}
/// A door that was torn off, or whose window is gone, keeps nobody out. `side` is 1 on the left.
fn open(side: f32) -> impl Fn(&Damage) -> bool {
    move |d| d.breaks.torn & if side > 0.0 { 1 } else { 2 } != 0 || d.glass[if side > 0.0 { 2 } else { 3 }]
}

/// 1 on the driver's side (left), -1 on the other.
fn side_of(seat: u8) -> f32 {
    if seat.is_multiple_of(2) { 1.0 } else { -1.0 }
}

/// Where the hips of whoever sits there are, from the middle of the car at road height: x to the left, y up, z ahead.
pub fn seat_place(model: &Model, seat: u8) -> Vec3 {
    if let Some(b) = &model.bike {
        return Vec3::new(0.0, 0.1, b.spec.seat.z - if seat > 0 { 0.34 } else { 0.0 });
    }
    let middle = (model.z[0] + model.z[1]) / 2.0;
    if let Some([x, y, z]) = model.seats.get(seat as usize) {
        return Vec3::new(*x, *y, z - middle);
    }
    let back = if seat >= 2 { 0.85 } else { 0.0 };
    // Some cabs stand over the front axle and some behind it: the facts know.
    if let Some(facts) = facts::find(&model.id) {
        let own = facts.seats.get(seat as usize).copied();
        return own.unwrap_or(facts.seats[seat as usize % 2] - Vec3::Z * back) - Vec3::Z * middle;
    }
    Vec3::new(side_of(seat) * model.size[0] * 0.19, 0.5, abreast(model, seat))
}

/// Whether one walks to this seat inside, from the door at the front.
fn by_aisle(model: &Model, seat: u8) -> bool {
    seat > 0 && !model.aisle.is_empty()
}

/// The sides on which one gets to this seat, the better one first. A bus has its door on the right.
fn sides(model: &Model, seat: u8, like: f32) -> [f32; 2] {
    if by_aisle(model, seat) { [-1.0; 2] } else { [like, -like] }
}

/// The way from the pavement through the bus to a seat, for the feet: over the sill, along the aisle, and in between the seats.
fn aisle(car: &Car, model: &Model, seat: u8, feet: Vec3) -> Vec<Vec3> {
    let (middle, turn, half) = (car.middle(model), Quat::from_rotation_y(car.yaw), (model.z[0] + model.z[1]) / 2.0);
    let sits = seat_place(model, seat);
    let points: Vec<Vec3> = model.aisle.iter().map(|p| Vec3::from(*p) - Vec3::Z * half).collect();
    let mut way = vec![points[0]];
    for w in points.windows(2) {
        // As far as the seat, and no farther.
        let k = ((w[0].z - sits.z) / (w[0].z - w[1].z).max(1e-3)).clamp(0.0, 1.0);
        way.push(w[0].lerp(w[1], k));
        if k < 1.0 {
            break;
        }
    }
    let last = way[way.len() - 1];
    way.push(Vec3::new(sits.x, last.y, sits.z));
    // Right before the door first, and not through the side of the bus.
    let before = middle + turn * points[0].with_x(-model.size[0] / 2.0 - RADIUS - 0.1);
    [feet, before.with_y(feet.y)].into_iter().chain(way.into_iter().map(|p| middle + turn * p)).collect()
}

fn length(way: &[Vec3]) -> f32 {
    way.windows(2).map(|w| w[0].distance(w[1])).sum()
}

/// The place so many metres along a way, and which way one looks there.
fn along(way: &[Vec3], mut gone: f32) -> (Vec3, f32) {
    let mut last = (way[way.len() - 1], 0.0);
    for w in way.windows(2) {
        let (long, d) = (w[0].distance(w[1]), w[1] - w[0]);
        last.1 = d.x.atan2(d.z);
        if gone <= long && long > 1e-4 {
            return (w[0].lerp(w[1], gone / long), last.1);
        }
        gone -= long;
    }
    last
}

/// Puts somebody on their way through the bus, with their legs going.
fn tread(body: &mut Body, (at, look): (Vec3, f32), dt: f32) {
    let pace = if dt > 0.0 { (at - body.at) / dt } else { Vec3::ZERO };
    let turn = (look - body.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    body.yaw += turn * (1.0 - (-9.0 * dt).exp());
    (body.at, body.velocity) = (at, pace.with_y(0.0).clamp_length_max(2.0 * HURRIES));
}

/// How far ahead of the car's middle the door of a seat is. In a low car one gets in before the seat, not beside it.
fn abreast(model: &Model, seat: u8) -> f32 {
    if by_aisle(model, seat) {
        return model.aisle[0][2] - (model.z[0] + model.z[1]) / 2.0;
    }
    let high = model.size[1] > 2.4 && facts::find(&model.id).is_some();
    if high || model.bike.is_some() || model.seats.get(seat as usize).is_some() {
        return seat_place(model, seat).z;
    }
    model.wheels[0][2] - (model.z[0] + model.z[1]) / 2.0 - 1.05 - if seat >= 2 { 0.85 } else { 0.0 }
}

/// Where to stand at a seat's door, in the ground plane.
fn door(car: &Car, model: &Model, seat: u8, side: f32) -> Vec2 {
    let (centre, l, f, half) = car.plan(model);
    centre + l * side * (half.x + RADIUS + 0.1) + f * abreast(model, seat)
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
    /// How near a straight way passes, 0 if it goes through.
    fn near(&self, a: Vec2, b: Vec2) -> f32 {
        let (centre, side, forward, half) = self.plan;
        let [a, b] = [a, b].map(|p| Vec2::new((p - centre).dot(side), (p - centre).dot(forward)));
        let way = b - a;
        let (mut enter, mut leave) = (0.0f32, 1.0f32);
        for (from, along, half) in [(a.x, way.x, half.x), (a.y, way.y, half.y)] {
            if along.abs() > 1e-6 {
                let (s, t) = ((-half - from) / along, (half - from) / along);
                (enter, leave) = (enter.max(s.min(t)), leave.min(s.max(t)));
            } else if from.abs() > half {
                leave = -1.0;
            }
        }
        if enter <= leave {
            return 0.0;
        }
        let out = |p: Vec2| (p.abs() - half).max(Vec2::ZERO).length();
        let past = |corner: Vec2| {
            let t = ((corner - a).dot(way) / way.length_squared().max(1e-9)).clamp(0.0, 1.0);
            corner.distance(a + way * t)
        };
        let corners = [half, -half, Vec2::new(half.x, -half.y), Vec2::new(-half.x, half.y)];
        corners.into_iter().map(past).fold(out(a).min(out(b)), f32::min)
    }
    /// Where one turns when walking round it.
    fn corners(&self) -> [Vec2; 4] {
        let (centre, side, forward, half) = self.plan;
        let out = half + RADIUS + 0.08;
        [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)].map(|(x, z)| centre + side * out.x * x + forward * out.y * z)
    }
    /// At the height of somebody with their feet here.
    fn meets(&self, feet: f32) -> bool {
        (self.y - feet).abs() < 1.6
    }
}

/// Whether a person can stand here, reached from `from` without passing a wall. Returns the feet.
fn standing(land: Land, blocks: &[Block], from: Vec3, p: Vec2) -> Option<Vec3> {
    let y = land.ground(p, from.y + 0.6, 0.1);
    let feet = Vec3::new(p.x, y, p.y);
    if (y - from.y).abs() > 0.8 || land.keep(p, y) != p || land.slide(p, RADIUS, y + 0.36, y + HEIGHT).1.is_some() {
        return None;
    }
    if blocks.iter().any(|b| b.meets(y) && b.gap(p) < RADIUS) {
        return None;
    }
    // Nor through a thin wall between the seat and the spot.
    let start = Vec3::new(from.x, y + 1.0, from.z);
    let way = Vec3::new(p.x - from.x, 0.0, p.y - from.z);
    let length = way.length();
    (length < 0.1 || land.sweep(start, way / length, length, 0.1) >= length - 0.05).then_some(feet)
}

/// Where one can stand at a seat's door on this side, a step beside it if a post or a bumper is right before it: how far along the
/// car, and the feet. The same place serves for getting in and for getting out.
fn at_door(land: Land, blocks: &[Block], car: &Car, model: &Model, seat: u8, side: f32) -> Option<(f32, Vec3)> {
    let (centre, _, f, _) = car.plan(model);
    let from = centre + f * abreast(model, seat);
    let (from, place) = (Vec3::new(from.x, car.position.y, from.y), door(car, model, seat, side));
    [0.0, -0.4, 0.4].into_iter().find_map(|along| standing(land, blocks, from, place + f * along).map(|feet| (along, feet)))
}

/// Whether one walks straight from `a` to `b`, past the cars, and past the walls if there is a land.
fn walkable(land: Option<Land>, blocks: &[Block], feet: f32, a: Vec2, b: Vec2) -> bool {
    // Whoever stands closer to a car than that may leave it, but not come nearer.
    if blocks.iter().any(|c| c.meets(feet) && c.near(a, b) < SHY.min(c.gap(a) - 0.01)) {
        return false;
    }
    let Some(land) = land else { return true };
    let (way, length) = (b - a, a.distance(b));
    let start = Vec3::new(a.x, feet + 0.65, a.y);
    length < 0.05 || land.sweep(start, Vec3::new(way.x, 0.0, way.y) / length, length, 0.2) >= length - 0.05
}

/// The way on foot to a door.
#[derive(Clone, Copy, Debug)]
struct WayIn {
    side: f32,
    along: f32,
    /// The corner to turn at first; none if the way is straight.
    via: Option<Vec2>,
    length: f32,
}

/// The way to the door on the side `like`, or to the other one if that is nearer or the only one that is free; round the cars that
/// stand there, never through them. None if nobody gets in here. The player's way is clear of walls too; others slide along a post.
fn way_in(land: Land, blocks: &[Block], feet: Vec3, car: &Car, model: &Model, seat: u8, like: f32, player: bool) -> Option<WayIn> {
    let clear = way_past(land, Some(land), blocks, feet, car, model, seat, like);
    clear.or_else(|| if player { None } else { way_past(land, None, blocks, feet, car, model, seat, like) })
}

fn way_past(land: Land, walls: Option<Land>, blocks: &[Block], feet: Vec3, car: &Car, model: &Model, seat: u8, like: f32) -> Option<WayIn> {
    let (here, y) = (flat(feet), feet.y);
    // Each door's place, and what it costs more.
    let mut doors: Vec<(Vec2, WayIn, f32)> = Vec::with_capacity(2);
    for (side, more) in sides(model, seat, like).into_iter().zip([0.0, ACROSS]) {
        if let Some((along, at)) = at_door(land, blocks, car, model, seat, side) {
            let at = flat(at);
            doors.push((at, WayIn { side, along, via: None, length: at.distance(here) }, more));
        }
    }
    let straight = doors.iter().filter(|d| walkable(walls, blocks, y, here, d.0));
    if let Some(d) = straight.min_by(|a, b| (a.1.length + a.2).total_cmp(&(b.1.length + b.2))) {
        return Some(d.1);
    }
    if doors.is_empty() {
        return None;
    }

    // From corner to corner of the nearest cars, the shortest way first.
    let middle = car.plan(model).0;
    let mut around: Vec<&Block> = blocks.iter().filter(|b| b.meets(y)).collect();
    around.sort_by(|a, b| a.plan.0.distance_squared(middle).total_cmp(&b.plan.0.distance_squared(middle)));
    around.truncate(8);
    let open = |p: &Vec2| land.keep(*p, y) == *p && around.iter().all(|b| b.gap(*p) >= SHY);
    let mut points = vec![here];
    points.extend(around.iter().flat_map(|b| b.corners()).filter(open));
    let first = points.len();
    points.extend(doors.iter().map(|d| d.0));
    let mut far = vec![f32::INFINITY; points.len()];
    let mut from = vec![0; points.len()];
    let mut done = vec![false; points.len()];
    far[0] = 0.0;
    loop {
        let next = (0..points.len()).filter(|i| !done[*i] && far[*i] < ROUND).min_by(|a, b| far[*a].total_cmp(&far[*b]))?;
        if next >= first {
            let (_, way, more) = doors[next - first];
            let mut turn = next;
            while from[turn] != 0 {
                turn = from[turn];
            }
            return Some(WayIn { via: Some(points[turn]), length: far[next] - more, ..way });
        }
        done[next] = true;
        for i in 1..points.len() {
            let more = if i >= first { doors[i - first].2 } else { 0.0 };
            let there = far[next] + points[next].distance(points[i]) + more;
            if !done[i] && there < far[i].min(ROUND) && walkable(walls, blocks, y, points[next], points[i]) {
                (far[i], from[i]) = (there, next);
            }
        }
    }
}

/// Where somebody leaving a seat ends up: the own door, the other one, round the ends, then the nearest free place round the car.
/// Never on the far side of another car.
pub fn way_out<'a>(land: impl Into<Land<'a>>, blocks: &[Block], car: &Car, model: &Model, seat: u8) -> Option<Vec3> {
    let land = land.into();
    let (centre, l, f, half) = car.plan(model);
    let from = Vec3::new(centre.x, car.position.y, centre.y);
    let side = side_of(seat);
    if let Some((_, feet)) = sides(model, seat, side).into_iter().find_map(|s| at_door(land, blocks, car, model, seat, s)) {
        return Some(feet);
    }
    let through = |p: Vec2| {
        let d = p - centre;
        let hull = centre + l * d.dot(l).clamp(-half.x, half.x) + f * d.dot(f).clamp(-half.y, half.y);
        !walkable(None, blocks, car.position.y, hull, p)
    };
    let near = [centre - f * (half.y + 0.7), centre + f * (half.y + 0.7)];
    let ring = (1..=6).flat_map(|r| {
        let grow = r as f32 * 0.5;
        (0..16).map(move |i| {
            let a = Vec2::from_angle(i as f32 / 16.0 * std::f32::consts::TAU);
            centre + l * a.x * (half.x + grow + 0.4) + f * a.y * (half.y + grow + 0.4)
        })
    });
    near.into_iter().chain(ring).filter(|p| !through(*p)).find_map(|p| standing(land, blocks, from, p))
}

// ---- in the game --------------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    /// On the way to the door.
    Walk,
    /// At a door that is locked, with the hands on it. The theft system opens it.
    Lock,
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
    /// Whoever drives it has locked themselves in: it stays theirs until the window is gone.
    bolted: bool,
    /// Somebody drives this car, but its owner never made a body for them; one is made when they are pulled out.
    unseen: bool,
    pulled: Option<Entity>,
    /// How long the player has been steering away from the door.
    away: f32,
    /// Where to stand at the door, metres along the car.
    along: f32,
    /// The corner to walk to first.
    via: Option<Vec2>,
    /// The shortest that was left of the way, seconds until the next look at it, and how often there was none.
    left: f32,
    look: f32,
    lost: u8,
    /// Where they stood when they began to climb in.
    from: Option<Vec3>,
    /// They walk through a bus to the seat.
    aisle: bool,
}
impl Entering {
    fn take(&mut self, way: WayIn) {
        (self.side, self.along, self.via, self.look, self.lost) = (way.side, way.along, way.via, 0.3, 0);
        // The time to give up counts from the last piece of way done.
        if way.length < self.left - 0.5 {
            (self.left, self.t) = (way.length, 0.0);
        }
    }
    /// Still on foot outside.
    pub fn walks(&self) -> bool {
        matches!(self.stage, Stage::Walk | Stage::Lock)
    }
    /// The side (1 is left) of the locked door they stand at.
    pub fn at_lock(&self) -> Option<f32> {
        (self.stage == Stage::Lock).then_some(self.side)
    }
    /// On foot inside.
    pub fn strides(&self) -> bool {
        self.aisle && self.stage == Stage::Climb
    }
    /// The seat, and the side (1 is left) whose door is held open by now.
    pub fn door(&self) -> Option<(u8, f32)> {
        (!self.walks()).then_some((if self.aisle { 1 } else { self.seat }, self.side))
    }
}

/// Somebody on the way out of a car: no longer in the seat, and not yet on their feet beside it.
#[derive(Component, Clone, Copy, Debug)]
pub struct Leaving {
    car: Entity,
    from: Vec3,
    to: Vec3,
    /// Which way they look in the seat and when they are out.
    turn: (f32, f32),
    t: f32,
    seconds: f32,
    /// The seat from which they walk through a bus, how fast, and how many metres they have done.
    aisle: Option<(u8, f32, f32)>,
}
impl Leaving {
    /// On foot inside.
    pub fn strides(&self) -> bool {
        self.aisle.is_some()
    }
    /// Where their feet will be.
    pub fn feet(&self) -> Vec3 {
        self.to
    }
}

/// Where the feet of the figure are whose hips are in this seat, never under the ground at `feet`.
fn in_seat(car: &Car, model: &Model, seat: u8, feet: Vec3) -> Vec3 {
    let at = car.middle(model) + Quat::from_rotation_y(car.yaw) * seat_place(model, seat);
    at.with_y((at.y - BENT).max(feet.y))
}

/// How much of the way between seat and door is done: first the door, then the person.
fn passage(t: f32, seconds: f32) -> f32 {
    let k = ((t / seconds - DOOR_FIRST) / (1.0 - DOOR_FIRST)).clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

/// Out of the car and onto their feet, step by step.
pub(crate) fn step_leaving(
    mut commands: Commands,
    clock: Res<Clock>,
    mut leaving: Query<(Entity, &mut Leaving, Has<Dead>)>,
    mut people: Query<Doorway>,
    (town, footing, fleet): (Res<Town>, Option<Res<Footing>>, Res<Fleet>),
    cars: Cars,
) {
    let land = Land::new(&town.solids, footing.as_deref());
    for (who, mut l, dead) in &mut leaving {
        let Ok((mut body, _, mut act, mut walker, mut knocked, _)) = people.get_mut(who) else { continue };
        if dead || knocked.limp || *act == Act::Limp {
            commands.entity(who).try_remove::<Leaving>();
            continue;
        }
        if let Some((seat, speed, gone)) = l.aisle {
            let Ok(c) = cars.get(l.car) else {
                commands.entity(who).try_remove::<Leaving>();
                continue;
            };
            let model = &fleet.models[c.2.model];
            let mut way = aisle(c.1, model, seat, l.to);
            way.reverse();
            let (long, sill) = (length(&way), length(&way[..way.len() - 2]));
            let mut now = (gone + speed * clock.dt).min(long);
            if now > sill && gone <= sill + 0.01 {
                // At the door they wait until the bus stands, and look where they step.
                let feet = (c.1.velocity.length() < HALTED).then(|| at_door(land, &[], c.1, model, seat, -1.0)).flatten();
                match feet {
                    Some((_, feet)) => l.to = feet,
                    None => now = sill,
                }
            }
            l.aisle = Some((seat, speed, now));
            act.set_if_neq(Act::Move);
            tread(&mut body, along(&way, now), clock.dt);
            (walker.position, walker.yaw, walker.velocity) = (body.at, body.yaw, flat(body.velocity));
            (knocked.down, knocked.leaving) = (0.0, Some(l.car));
            if now >= long {
                knocked.safe = 1.0;
                commands.entity(who).try_remove::<Leaving>();
            }
            continue;
        }
        if *act == Act::Move {
            // Made just now, for this.
            *act = Act::GetOut;
        }
        l.t += clock.dt;
        if let Ok(c) = cars.get(l.car) {
            // It may still roll its last metre.
            l.from += Vec3::new(c.1.velocity.x, 0.0, c.1.velocity.y) * clock.dt;
        }
        let k = passage(l.t, l.seconds);
        let turn = (l.turn.1 - l.turn.0 + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        body.at = l.from.lerp(l.to, k);
        body.yaw = l.turn.0 + turn * k;
        body.velocity = Vec3::ZERO;
        (walker.position, walker.yaw, walker.velocity) = (body.at, body.yaw, Vec2::ZERO);
        // Neither the car they leave nor their own legs move them meanwhile.
        (knocked.down, knocked.leaving) = ((l.seconds - l.t).max(0.05), Some(l.car));
        if l.t >= l.seconds {
            commands.entity(who).try_remove::<Leaving>();
        }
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
    (town, footing): (Res<Town>, Option<Res<Footing>>),
    fleet: Res<Fleet>,
    centre: Res<Centre>,
    people: Query<
        (&Body, &Knocked, &Owner, Has<Player>),
        (With<Person>, Without<Dead>, Without<Seated>, Without<Entering>, Without<Leaving>),
    >,
    dead: Query<(), With<Dead>>,
    seeds: Query<&Person>,
    (broken, no_guards): (Query<&Damage>, Option<Res<theft::NoGuards>>),
    mut cars: Cars,
    mut told: MessageWriter<GotIn>,
    mut notice: MessageWriter<Notice>,
) {
    let land = Land::new(&town.solids, footing.as_deref());
    let mut busy: Vec<Entity> = Vec::new();
    let asked: Vec<GetIn> = asked.read().copied().collect();
    for g in &asked {
        // One key for the car and for the boat or the aircraft beside it: those take people aboard at once, and are the ones offered.
        if asked.iter().any(|o| o.who == g.who && crafts.contains(o.car)) {
            continue;
        }
        let Ok((body, knocked, whose, player)) = people.get(g.who) else { continue };
        let unseen = !player && body.at.distance(centre.0) > 70.0;
        let blocks = if unseen { Vec::new() } else { blocks_near(&cars, &fleet, body.at) };
        let Ok((_, car, built, mut vehicle, pedals, motion, owner)) = cars.get_mut(g.car) else { continue };
        if g.seat >= if vehicle.pedalled() { 1 } else { 4 }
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
        // Another player's car changes hands before anybody of ours sits down at its wheel; the net asks for it and then asks here
        // again. Its keeper's own people sit where the keeper has them.
        if g.seat == 0 && owner.0 == AFAR && whose.0 != AFAR {
            continue;
        }
        let model = &fleet.models[built.model];
        let p = flat(body.at);
        let speed = car.velocity.length();
        // A car that is made in the middle of its way rolls on, and after a long frame its driver, who was made along with it, is
        // behind it. Whoever comes back to a car finds it standing.
        let rolls = speed > TAP && g.seat == 0 && *motion == Motion::Guided && *whose == *owner && p.distance(flat(car.position)) < 15.0;
        if !player && inside.is_none() && (gap(car, model, p) < 0.05 || unseen || rolls) {
            // Out of sight, or put into the car by whoever made them: no need to act it out.
            vehicle.seats[g.seat as usize] = Some(g.who);
            busy.push(g.who);
            commands.entity(g.who).try_insert((Seated { car: g.car, seat: g.seat }, Act::Sit));
            told.write(GotIn { who: g.who, car: g.car, seat: g.seat, pulled_out: None });
            continue;
        }
        let own = side_of(g.seat);
        let far = |side: f32| p.distance(door(car, model, g.seat, side));
        // On a bus one is let in by the driver, from anywhere at its stop.
        let reach = if by_aisle(model, g.seat) {
            ROUND
        } else if player {
            AT_HAND
        } else {
            9.0
        };
        let beside =
            sides(model, g.seat, own).map(far).into_iter().fold(f32::MAX, f32::min) <= reach || player && gap(car, model, p) < TOUCHES;
        if speed > TAP || !beside || (body.at.y - car.position.y).abs() > 1.6 {
            // The key is offered within reach only, so this is one who has moved on while another machine handed the car over.
            if player {
                let why = if speed > TAP { TOO_FAST } else { TOO_FAR };
                notice.write(Notice { text: why.into(), big: false, answer: true });
            }
            continue;
        }
        // The driver's seat can be reached from the pavement side too, over the other seat.
        let Some(way) = way_in(land, &blocks, body.at, car, model, g.seat, own, player) else {
            if player {
                notice.write(Notice { text: NO_ROOM_IN.into(), big: false, answer: true });
            }
            continue;
        };
        let side = way.side;
        // Only a car that its owner moves can have a driver without a body. A parked one is empty, and so is a police car whose
        // crew got out, and so is one whose own driver comes back to it.
        let guided = *motion == Motion::Guided && vehicle.keeper == Keeper::Civilian;
        let hidden = g.seat == 0 && inside.is_none() && guided && *whose != *owner;
        let seed = inside.and_then(|e| seeds.get(e).ok()).map_or(vehicle.seed(), |p| p.seed);
        let driver = hidden || inside.is_some_and(|e| !dead.contains(e));
        let bolted = player
            && driver
            && g.seat == 0
            && guided
            && *whose != *owner
            && !by_aisle(model, 0)
            && !broken.get(g.car).is_ok_and(open(side))
            && no_guards.as_ref().is_some_and(|n| !n.0)
            && bolts(&vehicle.model, vehicle.seed());
        // Beside the driver one only rides along. And nobody takes a car away from themselves: an officer who gets back in
        // drives on for the police.
        if bolted {
            commands.entity(g.car).try_insert(theft::Guarded(oc_theft::locks::Guard::bolted(&vehicle.model)));
        } else if player && g.seat == 0 || g.force && *whose != *owner {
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
            bolted,
            unseen: hidden,
            pulled: None,
            away: 0.0,
            along: way.along,
            via: way.via,
            left: way.length,
            look: 0.3,
            lost: 0,
            from: None,
            aisle: by_aisle(model, g.seat),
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
    (mut guarded, mut tried): (Query<(&mut theft::Guarded, Option<&Damage>)>, MessageReader<theft::Done>),
    mut cars: Cars,
    mut got_in: MessageWriter<GotIn>,
    mut got_out: MessageWriter<GotOut>,
    mut make: MessageWriter<MakePerson>,
    mut hurt: MessageWriter<Hurt>,
    mut notice: MessageWriter<Notice>,
) {
    let land = Land::new(&town.solids, footing.as_deref());
    let left_it: Vec<Entity> = tried.read().filter(|d| d.what == theft::What::LeftIt).map(|d| d.car).collect();
    // Pulled out while they were still climbing in themselves: they do not take the seat back.
    let mut thrown: Vec<Entity> = Vec::new();
    for (who, mut e, player, is_dead) in &mut entering {
        if thrown.contains(&who) {
            continue;
        }
        let stood = e.from;
        let stop = |commands: &mut Commands, people: &mut Query<Doorway>| {
            commands.entity(who).try_remove::<Entering>();
            if let Ok((mut body, mut walk, mut act, ..)) = people.get_mut(who) {
                // Not left standing in the seat.
                body.at = stood.unwrap_or(body.at);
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
        if e.lost > 2 || e.stage == Stage::Walk && e.t > 5.0 {
            // Somebody parked there meanwhile, or stands in the way for good.
            if player {
                notice.write(Notice { text: NO_ROOM_IN.into(), big: false, answer: true });
            }
            stop(&mut commands, &mut people);
            continue;
        }
        let seat = e.seat as usize;
        let caught = player && police.as_ref().is_some_and(|p| p.by.is_some() || p.hands_up);
        if is_dead
            || caught
            || knocked.limp
            || vehicle.shape <= 0.0
            || car.tip.on()
            || car.velocity.length() > HOLD + 1.0 && !e.strides()
            || e.t > 5.0 && !e.strides() && e.stage != Stage::Lock
            || left_it.contains(&e.car) && player && e.stage == Stage::Lock
        {
            stop(&mut commands, &mut people);
            continue;
        }
        let (_, _, _, half) = car.plan(model);
        let inwards = -left(car.yaw) * e.side;
        *walk = Walk { way: Vec2::ZERO, speed: 0.0, face: Some(inwards.x.atan2(inwards.y)), jump: false };
        if e.stage != Stage::Walk {
            // The car may still roll its last metre; whoever holds the door goes with it.
            let rolls = Vec3::new(car.velocity.x, 0.0, car.velocity.y) * clock.dt;
            body.at += rolls;
            if let Some(from) = &mut e.from {
                *from += rolls;
            }
        }
        match e.stage {
            Stage::Walk => {
                let here = flat(body.at);
                e.look -= clock.dt;
                if e.look <= 0.0 || e.lost == 0 && e.via.is_some_and(|v| v.distance(here) < 0.2) {
                    match way_in(land, &blocks, body.at, car, model, e.seat, e.side, player) {
                        Some(way) => e.take(way),
                        None => (e.lost, e.look) = (e.lost + 1, 0.3),
                    }
                    e.resist &= e.side == side_of(e.seat);
                }
                let to = e.via.unwrap_or(door(car, model, e.seat, e.side) + forward(car.yaw) * e.along) - here;
                let d = to.length();
                if player {
                    e.away = if pressed.focus == Focus::Game && pressed.step.length() > 0.5 { e.away + clock.dt } else { 0.0 };
                }
                if e.away > 0.7 {
                    stop(&mut commands, &mut people);
                } else if e.via.is_none() && e.lost == 0 && (d < 0.3 || e.t > 1.3 && d < half.x + 0.6) {
                    let full = e.unseen || vehicle.seats[seat].is_some_and(|x| x != who);
                    let guard = guarded.get_mut(e.car).ok().filter(|_| player);
                    let shut = guard.is_some_and(|(mut g, d)| {
                        let shut = g.0.locked && !d.is_some_and(open(e.side));
                        if !shut && !full && !std::mem::replace(&mut g.0.tried, true) {
                            let text = if g.0.key { "NOT LOCKED · THE KEY IS IN IT" } else { "NOT LOCKED" };
                            notice.write(Notice { text: text.into(), big: false, answer: true });
                        }
                        shut
                    });
                    let next = match (full, shut) {
                        (_, true) => Stage::Lock,
                        (true, _) => Stage::Pull,
                        _ => Stage::Climb,
                    };
                    if e.bolted && !shut {
                        e.bolted = false;
                        seize(&mut (built.reborrow(), vehicle.reborrow(), pedals.reborrow(), motion.reborrow(), owner.reborrow()));
                    }
                    (e.stage, e.t) = (next, 0.0);
                } else {
                    let speed = if e.via.is_some() { 3.8 } else { (if d > 1.6 { 4.2 } else { 2.4_f32 }).min(d * 6.0).max(0.8) };
                    *walk = Walk { way: to.normalize_or_zero(), speed: speed + car.velocity.length(), face: None, jump: false };
                }
            }
            Stage::Lock => {
                // Somebody drives it off, or got in on the other side.
                if car.velocity.length() > 0.6 || !e.bolted && vehicle.seats[seat].is_some() {
                    stop(&mut commands, &mut people);
                } else if !guarded.get(e.car).is_ok_and(|g| g.0.0.locked) {
                    (e.stage, e.t) = (if e.bolted { Stage::Pull } else { Stage::Climb }, 0.0);
                    if std::mem::take(&mut e.bolted) {
                        seize(&mut (built.reborrow(), vehicle.reborrow(), pedals.reborrow(), motion.reborrow(), owner.reborrow()));
                    }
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
                // Out on the driver's own side if there is room, a step behind the door, where the thief is not standing.
                let own = side_of(e.seat);
                let from = Vec3::new(car.position.x, car.position.y, car.position.z);
                let beside = [own, -own].into_iter().find_map(|s| {
                    let p = door(car, model, e.seat, s) - forward(car.yaw) * 0.95 + left(car.yaw) * s * 0.35;
                    standing(land, &blocks, from, p).map(|feet| (feet, s))
                });
                let (feet, own) =
                    beside.or_else(|| way_out(land, &blocks, car, model, e.seat).map(|feet| (feet, own))).unwrap_or((body.at, own));
                let yaw = car.yaw + own * std::f32::consts::FRAC_PI_2;
                if let Some(out) = vehicle.seats[seat].take() {
                    let limp = dead.contains(out);
                    commands.entity(out).try_remove::<(Seated, Entering)>();
                    thrown.push(out);
                    if let Ok((mut body, mut walk, mut act, mut walker, mut knocked, _)) = people.get_mut(out) {
                        *walker = Walker::new(feet, yaw);
                        walker.velocity = left(car.yaw) * own * 1.8;
                        (body.at, body.yaw, body.velocity) = (feet, yaw, Vec3::new(walker.velocity.x, 0.0, walker.velocity.y));
                        *walk = Walk::default();
                        *act = if limp { Act::Limp } else { Act::GetOut };
                        *knocked = Knocked { down: 0.7, limp, leaving: Some(e.car), safe: 1.0, ..default() };
                        if !limp {
                            let from = in_seat(car, model, e.seat, feet);
                            (body.at, walker.position) = (from, from);
                            // Torn out: the door is open already.
                            let (turn, seconds) = ((car.yaw, yaw), OUT_SECONDS);
                            commands.entity(out).try_insert(Leaving {
                                car: e.car,
                                from,
                                to: feet,
                                turn,
                                t: DOOR_FIRST * seconds,
                                seconds,
                                aisle: None,
                            });
                        }
                    }
                    got_out.write(GotOut { who: out, car: e.car });
                    e.pulled = Some(out);
                } else if e.unseen {
                    // Made in the seat, and out through the door like anybody else.
                    let from = in_seat(car, model, e.seat, feet);
                    let (turn, seconds) = ((car.yaw, yaw), OUT_SECONDS);
                    let leaves = Leaving { car: e.car, from, to: feet, turn, t: DOOR_FIRST * seconds, seconds, aisle: None };
                    let out = commands.spawn((Invented { by: who }, leaves)).id();
                    let seed = vehicle.seed();
                    make.write(MakePerson { entity: out, owner: "people", role: Role::Civilian, seed, at: from, yaw: car.yaw });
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
                let from = *e.from.get_or_insert(body.at);
                // Across the other seat it takes a little longer.
                let seconds = if player { CLIMB_SECONDS } else { SEEN_CLIMB } * if e.side == side_of(e.seat) { 1.0 } else { 1.7 };
                if e.aisle {
                    let way = aisle(car, model, e.seat, from);
                    let gone = e.t * if player { HURRIES } else { STROLLS };
                    act.set_if_neq(Act::Move);
                    tread(&mut body, along(&way, gone), clock.dt);
                    walk.face = Some(body.yaw);
                    if gone < length(&way) {
                        continue;
                    }
                } else {
                    body.at = from.lerp(in_seat(car, model, e.seat, from), passage(e.t, seconds));
                    if e.t < seconds {
                        continue;
                    }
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
    (fleet, centre): (Res<Fleet>, Res<Centre>),
    clock: Res<Clock>,
    seated: Query<(&Seated, Has<Player>, Has<Dead>)>,
    mut people: Query<Doorway>,
    mut cars: Cars,
    mut told: MessageWriter<GotOut>,
    mut dived: MessageWriter<DivedOut>,
    mut notice: MessageWriter<Notice>,
    mut healths: Query<&mut Health>,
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
                notice.write(Notice { text: "NO ROOM TO GET OUT".into(), big: false, answer: true });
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
        let from = in_seat(car, model, sits.seat, feet);
        let seen = player || feet.distance(centre.0) < 70.0;
        let Ok((mut body, mut walk, mut act, mut walker, mut knocked, _)) = people.get_mut(g.who) else { return false };
        *walk = Walk::default();
        *walker = Walker::new(feet, car.yaw);
        *knocked = Knocked { down: 0.3, leaving: Some(sits.car), safe: 0.6, ..default() };
        *act = if dead { Act::Limp } else { Act::GetOut };
        if dive {
            let velocity = dive_velocity(car.velocity, left(car.yaw), side, speed);
            // Out on the ground, and rolling: no lift, unless a rider is thrown off a falling bike.
            let up = if thrown { 1.1 } else { 0.0 };
            if thrown {
                walker.position.y += 0.35;
            }
            walker.throw(velocity, up);
            *knocked = Knocked { down: dive_lie(speed), limp: true, shown: true, leaving: Some(sits.car), safe: 1.5, ..default() };
            *act = Act::Limp;
            if let Ok(mut health) = healths.get_mut(g.who) {
                health.now = (health.now - dive_harm(speed)).max(0.0);
            }
            dived.write(DivedOut { who: g.who, speed, bike: model.bike.is_some() });
        } else if !dead && seen {
            let seconds = if player { OUT_SECONDS } else { SEEN_OUT };
            let mut leaves = Leaving { car: sits.car, from, to: feet, turn: (car.yaw, car.yaw), t: 0.0, seconds, aisle: None };
            (walker.position, knocked.down) = (from, seconds);
            if by_aisle(model, sits.seat) {
                walker.position = aisle(car, model, sits.seat, feet).pop().unwrap_or(from);
                (leaves.aisle, *act) = (Some((sits.seat, if player { HURRIES } else { STROLLS }, 0.0)), Act::Move);
            }
            commands.entity(g.who).try_insert(leaves);
        }
        (body.at, body.yaw) = (walker.position, walker.yaw);
        body.velocity = Vec3::new(walker.velocity.x, if dive && thrown { 1.1 } else { 0.0 }, walker.velocity.y);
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
    /// The nearest car, the one the prompt names, whether one gets in, and the seconds until the next look.
    choice: Option<(Entity, Entity, bool)>,
    look: f32,
    /// Seconds in which the key means: out, though no door opens.
    insists: f32,
    /// What the last line of a car at hand said F does.
    said: String,
}

/// The player's own hand on the door: the prompt, the key, and the run after a rolling car.
pub(crate) fn player_at_door(
    mut pressed: ResMut<Pressed>,
    clock: Res<Clock>,
    (town, footing): (Res<Town>, Option<Res<Footing>>),
    fleet: Res<Fleet>,
    mut game: ResMut<Game>,
    mut prompt: ResMut<Prompt>,
    mut chase: Local<Chase>,
    police: Option<Res<oc_police::wants::PlayerHeld>>,
    mut player: Query<(Entity, &Body, &Walker, &Knocked, &mut Walk, Option<&Seated>, Option<&Entering>, Has<Dead>), With<Player>>,
    mut cars: Cars,
    (lent, leaving, friend): (Query<(), With<oc_missions::wants::Lent>>, Query<(), With<Leaving>>, Option<Res<Partner>>),
    seeds: Query<(Entity, &Person, Has<oc_contract::PaidOff>, &Body)>,
    mut get_in: MessageWriter<GetIn>,
    mut get_out: MessageWriter<GetOut>,
    mut alarm: MessageWriter<Alarm>,
    mut notice: MessageWriter<Notice>,
) {
    let land = Land::new(&town.solids, footing.as_deref());
    game.reach = None;
    game.sitting += clock.dt;
    chase.rest = (chase.rest - clock.dt).max(0.0);
    (chase.look, chase.insists) = (chase.look - clock.dt, (chase.insists - clock.dt).max(0.0));
    let Ok((me, body, walker, knocked, mut walk, seated, entering, dead)) = player.single_mut() else { return };
    let caught = police.is_some_and(|p| p.by.is_some());
    let tap = pressed.now(Action::EnterCar) && pressed.focus == Focus::Game && !caught;
    if let Some(seated) = seated {
        chase.car = None;
        if tap && !dead && game.sitting > 0.4 {
            let speed = cars.get(seated.car).map_or(0.0, |c| c.1.velocity.length());
            // By a door, as one gets in. Over an end only if they insist: they may not get in again. A burning car has no rules.
            let shut = cars.get(seated.car).is_ok_and(|(_, car, built, vehicle, ..)| {
                let model = &fleet.models[built.model];
                if speed > DIVE || model.bike.is_some() || vehicle.shape <= 0.0 || vehicle.on_fire {
                    return false;
                }
                let blocks = blocks_near(&cars, &fleet, car.position);
                let no_door = [1.0, -1.0].iter().all(|s| at_door(land, &blocks, car, model, seated.seat, *s).is_none());
                no_door && way_out(land, &blocks, car, model, seated.seat).is_some()
            });
            if shut && chase.insists == 0.0 {
                chase.insists = INSISTS;
                notice.write(Notice { text: "NO ROOM AT THE DOORS · F AGAIN: CLIMB OUT".into(), big: false, answer: true });
                return;
            }
            chase.insists = 0.0;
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
    if dead || caught || knocked.limp || pressed.focus != Focus::Game || leaving.contains(me) {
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
        chase.said = format!("JACK THE {}", model.name.to_uppercase());
        if !chase.noticed && d < NOTICE {
            chase.noticed = true;
            let seed = vehicle.seats[0].and_then(|e| seeds.get(e).ok()).map_or(vehicle.seed(), |p| p.1.seed);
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

    // Where F stood for a boat, an aircraft or a horse, the car beside it does not hear the key. A bus line says it for its bus.
    let ours = prompt.read_f().is_none_or(|f| f == "STEAL" || f == "TAKE THE BUS" || f == chase.said);
    let tap = tap && ours;

    // The cars at hand by their nearer door, one in front before one behind.
    let start = body.at + Vec3::Y * 1.0;
    let sees = |to: Vec2| {
        let d = to.length();
        d < 0.1 || town.solids.sweep(start, Vec3::new(to.x, 0.0, to.y) / d, d, 0.1) > d - 0.1
    };
    let mut at_hand: Vec<(f32, Entity, f32)> = Vec::new();
    // Why the car they stand at is none to get into. Told only to those who try.
    let mut not = None;
    for (entity, car, built, vehicle, ..) in &cars {
        let speed = car.velocity.length();
        let up = (car.position.y - body.at.y).abs();
        // With a friend at the wheel one rides along: they offer that themselves.
        if vehicle.seats[0].is_some() && friend.as_ref().is_some_and(|f| f.drives(entity)) {
            continue;
        }
        if up > 1.2 || car.position.distance_squared(body.at) > 144.0 {
            continue;
        }
        let model = &fleet.models[built.model];
        if vehicle.shape <= 0.0 || car.tip.on() || speed > HOLD {
            if tap && gap(car, model, feet) < TOUCHES {
                not = Some(if vehicle.shape <= 0.0 {
                    WRECK
                } else if car.tip.on() {
                    LIES
                } else {
                    TOO_FAST
                });
            }
            continue;
        }
        let reach = if speed > TAP {
            CHASE_REACH
        } else if speed > 0.3 {
            REACH + ROLLING
        } else {
            REACH
        };
        let touching = gap(car, model, feet) < TOUCHES && speed <= TAP;
        let (centre, l, f, half) = car.plan(model);
        let d = feet - centre;
        let metal = centre + l * d.dot(l).clamp(-half.x, half.x) + f * d.dot(f).clamp(-half.y, half.y);
        // At the back of a long one the door may be far away, but it is the one they stand at and look at.
        let to = metal - feet;
        let at_it = touching && (sees(to) || to.length() < 0.1);
        let mut best = if at_it { REACH + to.length() + 0.35 * (1.0 - to.normalize_or_zero().dot(ahead)) } else { f32::INFINITY };
        for side in [1.0, -1.0] {
            let to = door(car, model, 0, side) - feet;
            let d = to.length();
            let score = d + 0.35 * (1.0 - to.normalize_or_zero().dot(ahead));
            // No wall before the door, or the car itself is on this side of it.
            if d <= if touching { AT_HAND } else { reach } && score < best && (sees(to) || speed <= TAP && sees(metal - feet)) {
                best = score;
            }
        }
        if best.is_finite() {
            at_hand.push((best, entity, speed));
        }
    }
    at_hand.sort_by(|a, b| a.0.total_cmp(&b.0));
    let Some(&(_, first, _)) = at_hand.first() else {
        if let Some(why) = not {
            notice.write(Notice { text: why.into(), big: false, answer: true });
        }
        return;
    };
    // The nearest one that can be entered; a look now and then is enough, but the key gets a fresh one.
    let known = chase.choice.filter(|c| !tap && chase.look > 0.0 && c.0 == first && at_hand.iter().any(|h| h.1 == c.1));
    let (_, target, room) = known.unwrap_or_else(|| {
        let blocks = blocks_near(&cars, &fleet, body.at);
        let opens = |e: Entity| {
            let way = |c: &Car, m: &Model| way_in(land, &blocks, body.at, c, m, 0, side_of(0), true);
            cars.get(e).is_ok_and(|c| way(c.1, &fleet.models[c.2.model]).is_some())
        };
        let found = at_hand.iter().take(3).find(|h| h.2 > TAP || opens(h.1)).map(|h| h.1);
        (first, found.unwrap_or(first), found.is_some())
    });
    if known.is_none() {
        (chase.choice, chase.look) = (Some((first, target, room)), 0.25);
    }
    let Ok((_, car, built, vehicle, _, motion, owner)) = cars.get(target) else { return };
    let speed = car.velocity.length();
    let model = &fleet.models[built.model];
    let name = model.name.to_uppercase();
    if !room {
        prompt.offer(0, format!("NO ROOM TO GET {} THE {name}", if model.bike.is_some() { "ON" } else { "INTO" }));
        if tap {
            notice.write(Notice { text: NO_ROOM_IN.into(), big: false, answer: true });
        }
        return;
    }
    game.reach = Some(target);
    if speed > TAP {
        prompt.offer(20, format!("HOLD F  JACK THE {name}"));
        chase.said = format!("JACK THE {name}");
        if pressed.is(Action::EnterCar) && ours && chase.rest == 0.0 {
            *chase = Chase { car: Some(target), ..default() };
        }
        return;
    }
    // The green bicycles at the stands are for everybody. A bus on a stand of the bus lines waits for whoever wants to drive it as work.
    let anybodys = vehicle.pedalled() && vehicle.keeper == Keeper::Nobody || owner.0 == oc_transit::plugin::TRANSIT;
    // Somebody in the story said: take my car.
    let lent = owner.0 == oc_missions::plugin::MISSIONS && lent.contains(target);
    let ours = owner.0 == CORE || vehicle.keeper == Keeper::Player || anybodys || lent;
    let taken = vehicle.seats[0].is_some() || *motion == Motion::Guided || !ours;
    // A paid officer of this car, in it or within talking distance, is not robbed in front of them: the F prompt waits until they are out of the way.
    if taken {
        let paid: Vec<(Entity, Vec3)> = seeds.iter().filter(|s| s.2).map(|s| (s.0, s.3.at)).collect();
        if guarded_by_paid(&vehicle.seats, &paid, body.at) {
            return;
        }
    }
    let what = match (taken, model.bike.is_some()) {
        (true, _) => "STEAL",
        (_, true) => "GET ON",
        _ => "GET IN",
    };
    prompt.offer(20, format!("F  {what} THE {name}"));
    chase.said = format!("{what} THE {name}");
    if tap {
        pressed.just.retain(|a| *a != Action::EnterCar);
        get_in.write(GetIn { who: me, car: target, seat: 0, force: true });
    }
}

/// Whether a paid officer stands within talking distance, or is in the car: the F prompt to steal it waits for them.
fn guarded_by_paid(seats: &[Option<Entity>], paid: &[(Entity, Vec3)], at: Vec3) -> bool {
    paid.iter().any(|(e, p)| p.distance(at) < 3.0 || seats.contains(&Some(*e)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::collide::{Kind, Obb, World};
    use std::path::Path;

    /// Leaving a moving car: the velocity is the car's within 10 %, the roll is within 15 degrees of its way, and a rider is not
    /// lifted off the ground unless the bike fell.
    #[test]
    fn a_dive_out_of_a_car_hurts_by_speed() {
        let kmh = |k: f32| dive_harm(k / 3.6);
        assert_eq!(kmh(14.0), 0.0, "nothing under 15 km/h");
        assert!(kmh(15.5) > 0.0 && kmh(15.5) < 1.0, "{}", kmh(15.5));
        assert!((kmh(40.0) - 8.0).abs() < 0.01, "a scrape at 40: {}", kmh(40.0));
        assert!((kmh(90.0) - 45.0).abs() < 0.5, "serious at 90: {}", kmh(90.0));
        assert_eq!(kmh(400.0), 100.0);
        assert!(kmh(20.0) < kmh(30.0) && kmh(30.0) < kmh(60.0));
    }

    #[test]
    fn leaving_a_car_at_speed_keeps_its_velocity_and_rolls_its_way() {
        for kmh in [18.0f32, 43.2, 90.0] {
            let speed = kmh / 3.6;
            let car = Vec2::new(0.0, speed); // driving along +y
            let left = Vec2::new(-1.0, 0.0);
            for side in [1.0f32, -1.0] {
                let v = dive_velocity(car, left, side, speed);
                assert!((v.length() - speed).abs() <= 0.1 * speed, "{speed} m/s: the body leaves at {} m/s", v.length());
                // The angle from the car's way, which is +y here.
                let turn = v.x.atan2(v.y).abs().to_degrees();
                assert!(turn <= 15.0, "{speed} m/s: the roll turns {turn:.1} degrees from the car's way");
            }
        }
    }

    #[test]
    fn a_paid_officer_within_talking_distance_or_in_the_car_holds_the_steal_prompt() {
        let near = Entity::from_raw_u32(9).unwrap();
        let far = Entity::from_raw_u32(11).unwrap();
        let nobody = [None, None, None, None];
        // Within 3 m of the player: the prompt waits.
        assert!(guarded_by_paid(&nobody, &[(near, Vec3::new(1.0, 0.0, 1.0))], Vec3::ZERO));
        // Far off and not in the car: the prompt is shown, so stealing stays possible.
        assert!(!guarded_by_paid(&nobody, &[(far, Vec3::new(40.0, 0.0, 0.0))], Vec3::ZERO));
        // In the car, far from the player: the prompt waits for them to be out of it.
        assert!(guarded_by_paid(&[Some(far), None, None, None], &[(far, Vec3::new(40.0, 0.0, 0.0))], Vec3::ZERO));
        // Nobody paid at all.
        assert!(!guarded_by_paid(&nobody, &[], Vec3::ZERO));
    }

    fn model() -> Model {
        Model::read(&Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/cars/mote_hatch.json")).unwrap()
    }
    fn wall(x: f32) -> Obb {
        Obb::new(Vec3::new(x, 2.0, 0.0), Vec3::new(0.3, 4.0, 30.0), 0.0, 0.0, Kind::Solid)
    }

    /// With the numbers cars have now, as with those of their entities before.
    #[test]
    fn fifteen_of_a_hundred_flee_and_twenty_resist() {
        for paint in [0, 0xff_ffff, 0x1c_2f4a, 0xb0_3020] {
            let of = |what, chased| (1..=20_000).filter(|own| temper(own ^ paint, 5.0, chased) == what).count() as f32 / 20_000.0;
            let all = [of(Temper::Flee, true), of(Temper::Resist, true), of(Temper::Resist, false)];
            assert!(all.iter().zip([0.15, 0.2, 0.2]).all(|(is, should)| (is - should).abs() < 0.01), "{paint:x}: {all:?}");
            assert_eq!(of(Temper::Flee, false), 0.0);
        }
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

    /// Cars beside a truck that looks along +z in the middle: how far from it, on which side.
    fn beside_a_truck(slots: &[(f32, f32)]) -> (Car, Model, Vec<Block>) {
        let read = |id: &str| Model::read(&Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("assets/cars/{id}.json"))).unwrap();
        let (truck, small) = (read("tolvan_box"), read("mote_hatch"));
        let put = |x: f32, z: f32, m: &Model| {
            let mut car = Car::new(Vec3::ZERO, 0.0);
            car.set_middle(m, Vec3::new(x, 0.0, z), 0.0);
            let block = Block { entity: Entity::PLACEHOLDER, y: 0.0, plan: car.plan(m) };
            (car, block)
        };
        let (car, own) = put(0.0, 0.0, &truck);
        let parked = |&(slot, side): &(f32, f32)| put(side * (truck.half().x + slot + small.half().x), seat_place(&truck, 0).z, &small).1;
        let blocks = std::iter::once(own).chain(slots.iter().map(parked)).collect();
        (car, truck, blocks)
    }

    #[test]
    fn a_way_passes_a_car_beside_it_and_not_through_it() {
        let b = Block { entity: Entity::PLACEHOLDER, y: 0.0, plan: (Vec2::new(5.0, 0.0), Vec2::X, Vec2::Y, Vec2::new(1.0, 2.0)) };
        let near = |a: [f32; 2], c: [f32; 2]| b.near(a.into(), c.into());
        assert_eq!((near([0.0, 0.0], [9.0, 0.0]), near([5.0, 0.0], [5.0, 9.0])), (0.0, 0.0));
        assert!((near([3.5, -9.0], [3.5, 9.0]) - 0.5).abs() < 1e-4);
        assert!((near([0.0, 0.0], [3.0, 0.0]) - 1.0).abs() < 1e-4, "it ends before the car");
        // Slantwise past the corner at (4, 2).
        assert!((near([3.0, 2.0], [4.0, 3.0]) - 0.5f32.sqrt()).abs() < 1e-4);
    }

    #[test]
    fn a_blocked_door_sends_one_round_to_the_other() {
        let (world, feet) = (World::default(), Vec3::new(1.137 + 0.5, 0.0, 0.2));
        let way = |slots: &[(f32, f32)]| {
            let (car, m, blocks) = beside_a_truck(slots);
            way_in((&world).into(), &blocks, feet, &car, &m, 0, 1.0, true)
        };
        let free = way(&[]).unwrap();
        assert!(free.side == 1.0 && free.via.is_none(), "{free:?}");
        let wide = way(&[(1.0, 1.0)]).unwrap();
        assert!(wide.side == 1.0 && wide.via.is_none(), "room enough between them: {wide:?}");
        assert!(way(&[(0.25, 1.0), (0.25, -1.0)]).is_none(), "both doors are blocked");
        let round = way(&[(0.25, 1.0)]).unwrap();
        assert!(round.side == -1.0 && round.via.is_some() && (8.0..ROUND).contains(&round.length), "{round:?}");

        // All the way there, and never through the metal.
        let (car, m, blocks) = beside_a_truck(&[(0.25, 1.0)]);
        let (mut p, mut walked) = (feet, 0.0);
        while walked < 20.0 {
            let way = way_in((&world).into(), &blocks, p, &car, &m, 0, -1.0, true).expect("the way goes on");
            let to = way.via.unwrap_or(door(&car, &m, 0, way.side) + Vec2::Y * way.along) - flat(p);
            if way.via.is_none() && to.length() < 0.1 {
                break;
            }
            let step = to.clamp_length_max(0.1);
            (p, walked) = (p + Vec3::new(step.x, 0.0, step.y), walked + 0.1);
            assert!(blocks.iter().all(|b| b.gap(flat(p)) > SHY - 0.02), "through a car at {p}");
        }
        assert!(p.x < -1.137 && walked < ROUND, "{p} after {walked} m");
    }

    #[test]
    fn a_wall_at_the_one_side_and_a_car_at_the_other_leave_no_door() {
        // The truck's own half width, and then a wall.
        let world = World::from_boxes(vec![wall(-1.6)]);
        let (car, m, blocks) = beside_a_truck(&[(0.25, 1.0)]);
        assert!(way_in((&world).into(), &blocks, Vec3::new(0.0, 0.0, -5.0), &car, &m, 0, 1.0, true).is_none());
        assert!([1.0, -1.0].iter().all(|s| at_door((&world).into(), &blocks, &car, &m, 0, *s).is_none()), "nor does one get out there");
        let end = way_out(&world, &blocks, &car, &m, 0).unwrap();
        assert!(end.z.abs() > 4.0, "over an end, if need be: {end}");
    }

    #[test]
    fn nobody_gets_out_through_the_car_beside() {
        let (m, car) = (model(), Car::new(Vec3::ZERO, 0.0));
        let block = |x: f32| {
            let beside = Car::new(Vec3::new(x, 0.0, 0.0), 0.0);
            Block { entity: Entity::PLACEHOLDER, y: 0.0, plan: beside.plan(&m) }
        };
        let off = m.half().x * 2.0 + 0.3;
        // Walls before and behind, so near that nobody squeezes past.
        let world = World::from_boxes(vec![turned(2.6), turned(-2.6)]);
        assert!(way_out(&world, &[block(0.0), block(off), block(-off)], &car, &m, 0).is_none());
        assert!(way_out(&world, &[block(0.0), block(off)], &car, &m, 0).unwrap().x < -1.0);
    }

    #[test]
    fn some_drivers_fight_some_flee_most_give_in() {
        let count = |t: Temper, speed, chased| (0..2000).filter(|s| temper(*s, speed, chased) == t).count();
        assert!((220..380).contains(&count(Temper::Flee, 6.0, true)));
        assert!((320..480).contains(&count(Temper::Resist, 6.0, true)));
        assert_eq!(count(Temper::Flee, 0.0, false), 0);
    }
}
