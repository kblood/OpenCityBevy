//! The people who shop: they go from shelf to shelf in the open shops near the player, and what they do when there is a gun in the
//! room. Most put their hands up or get down, some run for the door, and whoever is left alone reaches for a phone. With a gun one
//! can order the whole room to lie down, the guard too.
//!
//! Cost: a room is looked over once, when the player first comes near (a few hundred questions to the solids); then nothing but
//! two or three people each in the nearest [`ROOMS`] shops.

use super::{
    closed::{Goals, shops_in},
    guard,
    rob::clear,
    rooms::Rooms,
};
use bevy::{ecs::system::SystemParam, prelude::*};
use oc_city::collide::World as Solids;
use oc_contract::*;
use oc_economy::{
    backroom,
    places::{facing, flat},
    robbery, wants as economy,
};
use oc_interiors::Room;
use oc_theft::Dice;
use std::collections::{HashMap, VecDeque};

pub const OWNER: &str = "customers";
/// The nearest shops that have people in them, and how near and far they are kept.
const ROOMS: usize = 4;
const COMES: f32 = 45.0;
const LEAVES: f32 = 70.0;
/// From the street a room is drawn from here on: whoever comes to it later than that is put there behind the player's back only.
const DRAWN: f32 = 27.0;
/// The squares of the floor, and how much room somebody needs.
const STEP: f32 = 0.35;
const WIDE: f32 = 0.36;
/// This far they keep from the keeper, from the counter where one is served, and from the door.
const STAFF: f32 = 2.3;
const SERVED: f32 = 1.5;
const DOORWAY: f32 = 1.8;
/// How far a gun is seen, how well one must point it at somebody to give an order, and who hears it.
const SEES: f32 = 14.0;
const POINTS: f32 = 0.97;
const HEARS: f32 = 13.0;
/// Seconds they lie still after an order; a gun on anybody or a friend's gun on the keeper makes it longer.
const LIES: f32 = 45.0;
const LONGER: f32 = 10.0;
/// Seconds without a gun on them until they dare something, and until the police know.
const DARES: f32 = 6.0;
const CALLS: f32 = 4.0;
const RUNS: f32 = 3.9;
/// Over the keeper's order for the safe there is none; this one stands under it.
const RANK: u8 = 21;
const ORDER: &str = "E  \"DOWN ON THE FLOOR!\"";

pub struct CustomersJoin;
impl Plugin for CustomersJoin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Customers>().init_resource::<OnTheFloor>().add_systems(
            Update,
            (comes, orders, minds).chain().in_set(Phase::Think).run_if(resource_exists::<Town>.and_then(resource_exists::<Rooms>)),
        );
    }
}

/// Everybody round this place was told to lie down, and does until then. The guards read it too.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct OnTheFloor {
    at: Vec2,
    until: f64,
}
impl OnTheFloor {
    pub fn holds(&self, at: Vec3, now: f64) -> bool {
        now < self.until && self.at.distance(flat(at)) < HEARS
    }
}

/// Where one can walk in a shop, and where there is something to look at.
#[derive(Debug, Default)]
struct Floor {
    wide: usize,
    free: Vec<bool>,
    places: Vec<Vec2>,
    /// Squares with something ahead, and the way one looks at it.
    spots: Vec<(usize, f32)>,
    /// The square inside the door, and the place outside it.
    door: usize,
    out: Vec2,
}
impl Floor {
    fn of(room: &Room, solids: &Solids) -> Floor {
        let wide = ((room.half() * 2.0 - 0.6) / STEP) as usize + 1;
        let deep = ((room.depth() - 0.6) / STEP) as usize + 1;
        let left = (wide - 1) as f32 * STEP / -2.0;
        let places: Vec<Vec2> =
            (0..wide * deep).map(|i| room.at(left + (i % wide) as f32 * STEP, 0.4 + (i / wide) as f32 * STEP)).collect();
        let shops: Vec<_> = shops_in(room).collect();
        let staff = |p: Vec2| {
            shops.iter().any(|s| {
                let over = (p - s.counter).dot((s.keeper - s.counter).normalize_or_zero());
                s.keeper.distance(p) < STAFF && over > -0.2
                    || backroom::of(s.id).is_some_and(|b| b.holds(p) || b.door_at().distance(p) < 0.9)
            })
        };
        let mut free: Vec<bool> =
            places.iter().map(|p| solids.has_room(*p, WIDE, room.floor + 0.15, room.floor + 1.7) && !staff(*p)).collect();
        let gate = room.doors.first().map_or(0.0, |d| (d[0] + d[1]) / 2.0);
        let inside = room.at(gate, 0.6);
        let near = |i: &usize| places[*i].distance_squared(inside);
        let door = (0..places.len()).filter(|i| free[*i]).min_by(|a, b| near(a).total_cmp(&near(b))).unwrap_or(0);
        let mut floor = Floor { wide, free: free.clone(), places, spots: Vec::new(), door, out: room.at(gate, -1.6) };
        // What cannot be reached from the door is nobody's.
        let reached = floor.steps(door);
        free.iter_mut().zip(&reached).for_each(|(f, r)| *f &= *r != u16::MAX);
        floor.free = free;
        for i in 0..floor.places.len() {
            let p = floor.places[i];
            if !floor.free[i]
                || p.distance(floor.places[door]) < DOORWAY
                || shops.iter().any(|s| s.counter.distance(p) < SERVED || s.keeper.distance(p) < STAFF + 0.6)
            {
                continue;
            }
            let goods = [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y].into_iter().find(|way| {
                let there = p + *way * 0.75;
                room.holds(there + *way * 0.15) && !solids.has_room(there, 0.1, room.floor + 0.5, room.floor + 1.2)
            });
            if let Some(way) = goods {
                floor.spots.push((i, way.x.atan2(way.y)));
            }
        }
        floor
    }
    /// The squares beside one, over the corner only where both sides are free.
    fn beside(&self, i: usize) -> impl Iterator<Item = usize> + '_ {
        let (x, y) = ((i % self.wide) as i32, (i / self.wide) as i32);
        let at = move |dx: i32, dy: i32| {
            let (x, y) = (x + dx, y + dy);
            let n = y * self.wide as i32 + x;
            (x >= 0 && x < self.wide as i32 && y >= 0 && (n as usize) < self.free.len() && self.free[n as usize]).then_some(n as usize)
        };
        let ways = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)];
        ways.into_iter().filter_map(move |(dx, dy)| {
            let open = dx == 0 || dy == 0 || at(dx, 0).is_some() && at(0, dy).is_some();
            at(dx, dy).filter(|_| open)
        })
    }
    /// How many squares it is from everywhere to one.
    fn steps(&self, to: usize) -> Vec<u16> {
        let mut far = vec![u16::MAX; self.places.len()];
        let mut next = VecDeque::from([to]);
        if let Some(f) = far.get_mut(to) {
            *f = 0;
        }
        while let Some(i) = next.pop_front() {
            for n in self.beside(i) {
                if far[n] == u16::MAX {
                    far[n] = far[i] + 1;
                    next.push_back(n);
                }
            }
        }
        far
    }
    fn nearest(&self, at: Vec2) -> usize {
        let near = |i: &usize| self.places[*i].distance_squared(at);
        (0..self.places.len()).filter(|i| self.free[*i]).min_by(|a, b| near(a).total_cmp(&near(b))).unwrap_or(self.door)
    }
    /// The corners of the way from here to a square, the last one first.
    fn way(&self, from: Vec2, to: usize) -> Vec<Vec2> {
        let far = self.steps(to);
        let mut i = self.nearest(from);
        let mut all = vec![i];
        while far[i] > 0 && far[i] != u16::MAX {
            i = self.beside(i).min_by_key(|n| far[*n]).expect("it came from somewhere");
            all.push(i);
        }
        // Straight on as far as one can.
        let (mut out, mut k) = (Vec::new(), 0);
        while k + 1 < all.len() {
            let on = (k + 1..all.len()).rev().find(|n| *n == k + 1 || self.straight(all[k], all[*n])).unwrap_or(k + 1);
            out.push(self.places[all[on]]);
            k = on;
        }
        out.reverse();
        out
    }
    fn straight(&self, a: usize, b: usize) -> bool {
        let cell = |i: usize| Vec2::new((i % self.wide) as f32, (i / self.wide) as f32);
        let (a, b) = (cell(a), cell(b));
        let n = (a.distance(b) * 3.0).ceil().max(1.0) as usize;
        (0..=n).all(|k| {
            let p = a.lerp(b, k as f32 / n as f32).round();
            self.free[p.y as usize * self.wide + p.x as usize]
        })
    }
    /// How many people a shop of this size has at once.
    fn people(&self) -> usize {
        let room = self.free.iter().filter(|f| **f).count() as f32 * STEP * STEP;
        (((room / 14.0) as usize).clamp(1, 3)).min(self.spots.len() / 4)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Mood {
    #[default]
    Browses,
    HandsUp,
    Cowers,
    /// Lies down after so many seconds: nobody is as quick as the next.
    Lies(f32),
    /// Out of the door and along the street.
    Runs,
    Phones,
}
#[derive(Debug)]
struct Guest {
    who: Entity,
    mood: Mood,
    dice: Dice,
    way: Vec<Vec2>,
    face: Option<f32>,
    rest: f32,
    /// Seconds without a gun on them.
    since: f32,
    stuck: f32,
    /// Has something in the hand already.
    took: bool,
}
#[derive(Debug, Default)]
struct Party {
    room: usize,
    guests: Vec<Guest>,
    /// Somebody of them has rung the police.
    called: bool,
}
#[derive(Resource, Debug, Default)]
pub struct Customers {
    floors: HashMap<usize, Floor>,
    parties: Vec<Party>,
    count: u32,
    looked: f64,
}

fn unseen(view: &View, at: Vec2) -> bool {
    let to = at - flat(view.eye);
    to.length() > 4.0 && to.normalize().dot(flat(view.forward).normalize_or_zero()) < 0.4
}

/// Fills the open shops near the player, and empties those they have left.
fn comes(
    mut commands: Commands,
    (mut s, town, clock, rooms, view, goals): (ResMut<Customers>, Res<Town>, Res<Clock>, Res<Rooms>, Res<View>, Goals),
    (player, turf): (Query<&Body, With<Player>>, Option<Res<Turf>>),
    people: Query<(&Owner, &Body)>,
    mut make: MessageWriter<MakePerson>,
    mut restored: MessageReader<Restored>,
    mut before: Local<Vec2>,
) {
    let Ok(me) = player.single() else { return };
    let here = flat(me.at);
    let mut send = |guests: &mut Vec<Guest>, all: bool| {
        guests.retain(|g| {
            let Ok((owner, body)) = people.get(g.who) else { return commands.get_entity(g.who).is_ok() };
            let ran = g.mood == Mood::Runs && body.at.distance(me.at) > 35.0 && unseen(&view, flat(body.at));
            if (all || ran) && owner.0 == OWNER {
                commands.entity(g.who).despawn();
            }
            !(all || ran)
        });
    };
    if restored.read().count() > 0 {
        s.parties.iter_mut().for_each(|p| send(&mut p.guests, true));
        s.parties.clear();
    }
    // A cab or a loaded game: for a moment people may simply be there.
    let sudden = before.distance(here) > 20.0;
    *before = here;
    if clock.seconds < s.looked && !sudden {
        return;
    }
    s.looked = clock.seconds + 0.5;
    let s = &mut *s;
    s.parties.retain_mut(|p| {
        // A friend who is still there sees them too.
        let room = &rooms.0[p.room];
        let gone = room.distance(here) > LEAVES && !Turf::friend_within(turf.as_deref(), room.at(0.0, room.depth() / 2.0), LEAVES);
        send(&mut p.guests, gone);
        !gone
    });
    let marks = goals.all();
    let mut near: Vec<(f32, usize)> = (rooms.0.iter().enumerate())
        .map(|(i, r)| (r.distance(here), i))
        .filter(|(d, i)| {
            *d < COMES && shops_in(&rooms.0[*i]).any(|shop| shop.open(clock.hour)) && (me.at.y - rooms.0[*i].floor).abs() < 6.0
        })
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (d, i) in near.into_iter().take(ROOMS) {
        let room = &rooms.0[i];
        let hidden = sudden || d > DRAWN || d > 2.0 && unseen(&view, room.at(0.0, 0.0)) && unseen(&view, room.at(0.0, room.depth() / 2.0));
        // Where the story leads it has its own people.
        if !hidden
            || !Turf::fills_flat(turf.as_deref(), room.at(0.0, 0.0))
            || s.parties.iter().any(|p| p.room == i)
            || marks.iter().any(|m| room.holds(*m))
        {
            continue;
        }
        let floor = s.floors.entry(i).or_insert_with(|| Floor::of(room, &town.solids));
        let mut party = Party { room: i, ..default() };
        let mut taken: Vec<Vec2> = Vec::new();
        for _ in 0..floor.people() {
            s.count += 1;
            let mut dice = Dice(s.count.wrapping_mul(0x9e37_79b9) ^ i as u32);
            let (spot, yaw) = floor.spots[dice.roll() as usize % floor.spots.len()];
            let p = floor.places[spot];
            if taken.iter().any(|t| t.distance(p) < 1.4) || p.distance(here) < 2.0 {
                continue;
            }
            taken.push(p);
            let entity = commands.spawn_empty().id();
            let at = Vec3::new(p.x, room.floor, p.y);
            make.write(MakePerson { entity, owner: OWNER, role: Role::Civilian, seed: 40_009 + s.count * 13, at, yaw });
            let rest = dice.between(1.0, 9.0);
            party.guests.push(Guest {
                who: entity,
                mood: Mood::Browses,
                dice,
                way: Vec::new(),
                face: Some(yaw),
                rest,
                since: 0.0,
                stuck: 0.0,
                took: false,
            });
        }
        s.parties.push(party);
    }
}

type Hero = (Entity, &'static Body, Has<Seated>, Has<Dead>);

/// Whether the player points a gun, and at whom.
#[derive(SystemParam)]
struct Gun<'w> {
    held: Res<'w, Held>,
    view: Res<'w, View>,
}
impl Gun<'_> {
    fn on(&self, town: &Town, at: Vec3) -> bool {
        let chest = at + Vec3::Y * 1.2;
        let along = |t: Vec3| self.view.forward.dot((t - self.view.eye).normalize_or_zero()) > POINTS;
        self.held.threatens() && self.view.eye.distance(chest) < SEES && (along(chest) || along(at)) && clear(town, self.view.eye, chest)
    }
}

/// "Down on the floor!", with a gun on one of those who gave up.
fn orders(
    (s, mut lie, town, clock, gun): (Res<Customers>, ResMut<OnTheFloor>, Res<Town>, Res<Clock>, Gun),
    (mut pressed, mut prompt, covered): (ResMut<Pressed>, ResMut<Prompt>, Res<economy::Covered>),
    player: Query<Hero, With<Player>>,
    folk: Query<(&Body, &Act, &Owner), (Without<Player>, Without<Dead>)>,
    staff: Query<(&Body, &Person), (Without<Player>, Without<Dead>)>,
    mut say: MessageWriter<Say>,
) {
    let Ok((_, my, seated, down)) = player.single() else { return };
    if seated || down || pressed.focus != Focus::Game || !gun.held.threatens() {
        return;
    }
    let given_up = |o: &Owner, a: &Act| matches!(o.0, OWNER | guard::OWNER) && matches!(a, Act::HandsUp | Act::Cower);
    // A gun in the room keeps whoever lies there where they are.
    if lie.holds(my.at, clock.seconds) {
        let kept = covered.0.is_some() || folk.iter().any(|(b, a, _)| *a == Act::Lie && gun.on(&town, b.at));
        if kept && lie.until - clock.seconds < f64::from(LONGER) {
            lie.until = clock.seconds + f64::from(LONGER);
        }
    }
    let anybody = s.parties.iter().any(|p| !p.guests.is_empty()) || folk.iter().any(|(_, _, o)| o.0 == guard::OWNER);
    let pointed = anybody && folk.iter().any(|(b, a, o)| given_up(o, a) && gun.on(&town, b.at));
    // What is said to the keeper goes before it, such as to open the safe.
    let keeper = |b: &Body| {
        let to = b.at + Vec3::Y * 1.35 - gun.view.eye;
        to.length() < robbery::GUN_REACH + 4.0 && gun.view.forward.dot(to.normalize_or_zero()) > robbery::AIM
    };
    if !pointed || staff.iter().any(|(b, p)| p.role == Role::Shopkeeper && keeper(b)) {
        return;
    }
    prompt.offer(RANK, ORDER);
    if pressed.takes(Action::Interact, &prompt, ORDER) {
        *lie = OnTheFloor { at: flat(my.at), until: clock.seconds + f64::from(LIES) };
        say.write(Say { who: "You".into(), text: "Down on the floor! All of you!".into(), seconds: 2.0, kind: Spoken::Street });
    }
}

const FRIGHT: [&str; 5] =
    ["Oh no. Oh no, no, no.", "Please! I only came for milk!", "I didn't see anything!", "Don't shoot! Please!", "Take my bag! Take it!"];
const RUNNING: [&str; 3] = ["Out! Get out!", "Help! They have a gun!", "Run!"];

fn minds(
    (mut s, lie, town, clock, rooms, gun): (ResMut<Customers>, Res<OnTheFloor>, Res<Town>, Res<Clock>, Res<Rooms>, Gun),
    player: Query<Hero, With<Player>>,
    mut folk: Query<(&Body, &mut Act, &mut Walk, Has<Dead>, Has<Pastime>), Without<Player>>,
    (mut crimes, mut alarms): (MessageReader<Crime>, MessageReader<Alarm>),
    (mut say, mut call): (MessageWriter<Say>, MessageWriter<economy::Witnessed>),
    mut commands: Commands,
) {
    let crimes: Vec<Crime> = crimes.read().copied().collect();
    let alarms: Vec<Alarm> = alarms.read().copied().collect();
    let Ok((me, my, seated, _)) = player.single() else { return };
    let s = &mut *s;
    for party in &mut s.parties {
        let room = &rooms.0[party.room];
        let Some(floor) = s.floors.get(&party.room) else { continue };
        let here = |at: Vec3| room.distance(flat(at)) < 1.0 && (at.y - room.floor).abs() < 3.0;
        let loud = alarms.iter().any(|a| matches!(a.kind, AlarmKind::Gunshot | AlarmKind::Blast) && here(a.at));
        let robs = crimes.iter().any(|c| here(c.at) && matches!(c.kind, CrimeKind::Robbery | CrimeKind::Assault | CrimeKind::Murder));
        let open = shops_in(room).any(|shop| shop.open(clock.hour));
        let inside = here(my.at) && !seated;
        let mut spoke = false;
        for g in &mut party.guests {
            let Ok((body, mut act, mut walk, dead, busy)) = folk.get_mut(g.who) else { continue };
            if dead {
                continue;
            }
            let at = flat(body.at);
            let far = body.at.distance(my.at);
            let sees = far < SEES && clear(&town, body.at + Vec3::Y * 1.5, my.at + Vec3::Y * 1.3);
            let armed = !seated && sees && gun.held.threatens();
            let aimed = armed && gun.on(&town, body.at);
            let gave = matches!(g.mood, Mood::HandsUp | Mood::Cowers | Mood::Phones);
            if lie.holds(body.at, clock.seconds) && gave && room.distance(flat(my.at)) < 4.0 {
                (g.mood, g.since) = (Mood::Lies(g.dice.between(0.1, 0.9)), 0.0);
                g.way.clear();
            }
            if g.mood == Mood::Browses && (loud || robs || aimed || armed && inside && far < 6.0) {
                let nerve = g.dice.share();
                // Nobody runs past the gun.
                let door = floor.places[floor.door];
                let free = !aimed && door.distance(at) < door.distance(flat(my.at)) + 1.0;
                g.mood = match nerve {
                    n if n < 0.3 && free || !inside && !sees => Mood::Runs,
                    n if n < 0.6 => Mood::Cowers,
                    _ => Mood::HandsUp,
                };
                (g.since, g.took) = (0.0, false);
                g.way.clear();
                if !std::mem::replace(&mut spoke, true) {
                    let lines: &[&str] = if g.mood == Mood::Runs { &RUNNING } else { &FRIGHT };
                    let text = lines[g.dice.roll() as usize % lines.len()];
                    say.write(Say { who: "Customer".into(), text: text.into(), seconds: 2.2, kind: Spoken::Street });
                }
            }
            g.since = if aimed { 0.0 } else { g.since + clock.dt };
            let to_player = facing(at, flat(my.at));
            let (mut pose, mut speed, mut face) = (Act::Move, 0.0, None);
            let mut takes = false;
            match &mut g.mood {
                Mood::Browses => {
                    speed = 1.05;
                    if g.way.is_empty() {
                        face = g.face;
                        g.rest -= clock.dt;
                        takes = (0.5..1.4).contains(&g.rest) && g.took;
                        if g.rest <= 0.0 && open {
                            let (to, yaw) = floor.spots[g.dice.roll() as usize % floor.spots.len()];
                            g.way = floor.way(at, to);
                            (g.face, g.rest, g.took) = (Some(yaw), g.dice.between(4.0, 13.0), g.dice.share() < 0.5);
                        } else if !open {
                            // Closing time.
                            g.mood = Mood::Runs;
                        }
                    }
                }
                Mood::HandsUp | Mood::Cowers => {
                    pose = if g.mood == Mood::HandsUp { Act::HandsUp } else { Act::Cower };
                    face = Some(to_player);
                    if g.since > DARES {
                        g.mood = if !party.called && g.dice.share() < 0.5 { Mood::Phones } else { Mood::Runs };
                        g.since = 0.0;
                    }
                }
                Mood::Lies(wait) => {
                    *wait -= clock.dt;
                    // Down where they stand, whichever way they look.
                    pose = if *wait > 0.0 { *act } else { Act::Lie };
                    face = Some(body.yaw);
                    if clock.seconds > lie.until || room.distance(flat(my.at)) > 6.0 && g.since > 4.0 {
                        g.mood = if party.called { Mood::Runs } else { Mood::Phones };
                        g.since = 0.0;
                    }
                }
                Mood::Phones => {
                    pose = Act::CallPhone;
                    face = Some(to_player);
                    if aimed {
                        g.mood = Mood::HandsUp;
                    } else if g.since > CALLS {
                        if !std::mem::replace(&mut party.called, true) {
                            let crime = Crime { kind: CrimeKind::Robbery, by: me, victim: None, at: my.at };
                            call.write(economy::Witnessed { who: g.who, crime, calls_in_seconds: 0.0 });
                        }
                        (g.mood, g.since) = (Mood::Runs, 0.0);
                    }
                }
                Mood::Runs => {
                    speed = if open { RUNS } else { 1.4 };
                    if room.holds(at) {
                        if g.way.is_empty() {
                            g.way = floor.way(at, floor.door);
                            g.way.insert(0, floor.out);
                        }
                    } else if g.way.is_empty() {
                        // Along the front, away from the player.
                        let side = if (at - flat(my.at)).x >= 0.0 { 1.0 } else { -1.0 };
                        g.way.push(at + Vec2::new(side * 12.0, 0.0));
                    }
                    if open && inside && aimed && room.holds(at) {
                        (g.mood, g.since) = (Mood::HandsUp, 0.0);
                    }
                }
            }
            // On to the next corner.
            let mut way = Vec2::ZERO;
            if pose == Act::Move && speed > 0.0 {
                if g.way.last().is_some_and(|p| p.distance(at) < 0.3) {
                    g.way.pop();
                }
                if let Some(to) = g.way.last() {
                    way = (*to - at).normalize_or_zero();
                    face = Some(way.x.atan2(way.y));
                    g.stuck = if flat(body.velocity).length() > 0.2 { 0.0 } else { g.stuck + clock.dt };
                    if g.stuck > 2.0 {
                        // Somebody stands there: another way, later.
                        g.way.clear();
                        (g.stuck, g.rest) = (0.0, 1.5);
                    }
                }
            }
            if takes != busy {
                let mut e = commands.entity(g.who);
                if takes {
                    e.try_insert(Pastime::Take);
                } else {
                    e.try_remove::<Pastime>();
                }
            }
            if *act != pose && !matches!(*act, Act::Flinch | Act::Limp) {
                *act = pose;
            }
            *walk = Walk { way, speed: if way == Vec2::ZERO { 0.0 } else { speed }, face, jump: false };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    /// Every shop has things to look at, and from each of them a way to the door that leads through nothing.
    #[test]
    fn every_shop_can_be_walked_through() {
        let rooms = Rooms::default().0;
        let solids = Solids::from_boxes(oc_interiors::solids(&rooms));
        let mut shops = 0;
        for room in rooms.iter().filter(|r| shops_in(r).next().is_some()) {
            let floor = Floor::of(room, &solids);
            let _ = writeln!(std::io::stderr(), "{}: {} spots, {} people", room.name, floor.spots.len(), floor.people());
            assert!(room.holds(floor.places[floor.door]) && !room.holds(floor.out), "{}", room.name);
            assert!(floor.people() >= 1, "{}: {} spots", room.name, floor.spots.len());
            for (spot, _) in floor.spots.iter().step_by(5) {
                let mut at = floor.places[*spot];
                let mut way = floor.way(at, floor.door);
                while let Some(to) = way.pop() {
                    let far = at.distance(to);
                    for k in 0..=(far * 5.0) as usize {
                        let p = at.lerp(to, k as f32 * 0.2 / far.max(0.2));
                        assert!(solids.has_room(p, 0.2, room.floor + 0.15, room.floor + 1.7), "{}: {p}", room.name);
                    }
                    at = to;
                }
                assert!(at.distance(floor.places[floor.door]) < 0.01, "{}", room.name);
            }
            shops += 1;
        }
        assert!(shops > 25, "{shops}");
    }
}
