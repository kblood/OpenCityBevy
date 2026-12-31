//! Joins the rules to the game through `oc-contract`.

// A system's queries are its types.
#![allow(clippy::type_complexity, clippy::too_many_arguments)]

mod buses;
mod ferries;
mod riders;
mod shifts;
#[cfg(test)]
mod tests;
mod trams;

use crate::{
    ahead,
    bus::{HALF, MODEL, Other, Rig, Run},
    chance, depot, ferry, flat,
    lines::{self, LINES, Place},
    right,
    roads::{Roads, Route, Rule},
    tram,
    wants::{AskWork, Block, Blocks, Departures, Elsewhere, Hangline, Lights, Work, WorkGoal},
};
use bevy::{ecs::system::SystemParam, prelude::*};
use oc_city::collide::Obb;
use oc_contract::{
    Act, Alarm, Blip, BlipIcon, Blips, Body, Clock, Crime, Dead, Focus, GetIn, GetOut, GotIn, GotOut, MakeCar, MakePerson, Notice, Pay,
    Person, Phase, PlaySound, Player, Pressed, Prompt, Release, Say, Seated, Spoken, Teleport, Town, Turf, Vehicle, View,
};
use std::ops::Range;

/// The name in `Owner`.
pub const TRANSIT: &str = "transit";
/// Buses with a body at one time. The others only count their way.
const BODIES: usize = 4;
/// A bus gets its body in this range from the player, and loses it beyond the second.
const COMES: Range<f32> = 30.0..190.0;
const GOES: f32 = 235.0;

/// Add it once core has registered the contract's messages. Its order among the other systems' plugins does not matter.
pub struct TransitPlugin;

impl Plugin for TransitPlugin {
    fn build(&self, app: &mut App) {
        let think = (
            observe,
            shifts::stands,
            shifts::begin,
            shifts::work,
            buses::dispatch,
            riders::queue,
            riders::aboard,
            buses::tickets,
            trams::tickets,
            ferries::sail,
            ferries::tickets,
            leave,
        );
        app.init_resource::<Elsewhere>().init_resource::<Work>().init_resource::<WorkGoal>().add_message::<AskWork>();
        app.init_resource::<Departures>();
        app.init_resource::<Office>().init_resource::<Lights>().init_resource::<Hangline>().add_message::<Blocks>().add_systems(
            Update,
            (
                think.chain().in_set(Phase::Think),
                (buses::drive, trams::carry).in_set(Phase::Move),
                (riders::hear, shifts::hear, ferries::hear).chain().in_set(Phase::React),
                (blips, shifts::mark, timetable).chain().in_set(Phase::Show),
            )
                .run_if(resource_exists::<Town>),
        );
    }
}

fn timetable(office: Res<Office>, mut board: ResMut<Departures>) {
    if !office.routes.is_empty() {
        *board = Departures { leaves: [0, 1, 2].map(|i| office.ferries[0].trip.leaves(i)), round: office.ferries[0].trip.round() };
    }
}

/// The player this frame.
#[derive(Clone, Copy, Debug)]
struct Me {
    who: Entity,
    at: Vec3,
    seat: Option<(Entity, u8)>,
    /// They can answer a prompt.
    free: bool,
}
impl Me {
    fn walks(&self) -> bool {
        self.free && self.seat.is_none()
    }
}

/// Somebody who rides in a bus and is not the player.
#[derive(Clone, Copy, Debug)]
struct Rider {
    who: Entity,
    seat: u8,
    /// The stop where they get off.
    to: usize,
    /// When they were let in. It takes them a while to come to the seat.
    since: f64,
}
/// Whoever has not sat down after so many seconds went their own way.
const SITS: f64 = 9.0;
/// One after the other through the door, so many seconds apart.
const APART: f64 = 1.3;
impl Rider {
    /// They sit there, or are on their way to the seat.
    fn there(&self, seats: &[Option<Entity>; 4], now: f64) -> bool {
        let taken = seats[self.seat as usize];
        taken == Some(self.who) || taken.is_none() && now - self.since < SITS
    }
}

/// A bus with a body.
#[derive(Debug)]
struct Real {
    car: Entity,
    driver: Entity,
    rig: Rig,
    y: f32,
    since: f64,
    riders: Vec<Rider>,
    /// How long nothing has moved that should have.
    stuck: f32,
    /// How long it has lain still after a knock.
    calm: f32,
    /// How long it has waited at this stop for people on their way to its door.
    held: f32,
    hold: bool,
    /// The next one may go through the door then.
    door: f64,
    /// The player has been let in and pays at the seat, if they sit there by then.
    pays: Option<f64>,
    /// The driver's hands are up until then.
    robbed: f64,
}

struct Coach {
    run: Run,
    seed: u32,
    real: Option<Real>,
    /// Nothing runs in its place until then: it was stolen or wrecked.
    away: f64,
    /// Its fare box is empty.
    empty: bool,
    /// When the fare box is refilled, even if the bus is out of sight.
    refill_at: f64,
    /// Somebody waits for it: it may appear in view.
    called: bool,
    /// The player drives in its place. It gets no body, and loses the one it has as soon as nobody looks.
    off: bool,
}

/// Somebody at a stop.
struct Waiter {
    who: Entity,
    /// The bus they go to, and their seat.
    boards: Option<(usize, u8)>,
    since: f64,
}
#[derive(Default)]
struct Queue {
    place: Option<Place>,
    folk: Vec<Waiter>,
    next: f64,
}

/// One of the ferries, near or far.
#[derive(Default)]
struct Ferry {
    trip: ferry::Trip,
    boat: Option<Boat>,
    away: f64,
    called: bool,
    /// The player has paid for this ride.
    paid: bool,
}
#[derive(Clone, Copy)]
struct Boat {
    car: Entity,
    skipper: Entity,
    since: f64,
    crewed: bool,
}

#[derive(Resource, Default)]
struct Office {
    loaded: bool,
    routes: Vec<Route>,
    fleet: Vec<Coach>,
    others: Vec<(Entity, Other)>,
    /// Barriers that others have put up, and when to look again.
    barriers: Vec<Other>,
    look_at: f64,
    me: Option<Me>,
    /// Buses in which somebody is on their feet.
    aisles: Vec<Entity>,
    queue: Queue,
    /// The player's car of the Hangline.
    hangs: Option<usize>,
    /// On their way over its sill.
    sill: Option<trams::Sill>,
    /// Where the car took them last. If they are elsewhere, somebody else has moved them.
    held: Vec3,
    ferries: [Ferry; 2],
    /// Who has to get out of something that is not ours any more, from when on we ask, and until when.
    leaving: Vec<(Entity, f64, f64)>,
    count: u32,
    /// The player has been told about the first stop.
    told: bool,
    duty: shifts::Duty,
}
impl Office {
    fn seed(&mut self) -> u32 {
        self.count += 1;
        (chance(0xb05, self.count) * 1e9) as u32
    }
    /// Takes the lines into service.
    fn open(&mut self, mut routes: Vec<Route>, lights: &mut Lights) {
        for g in routes.iter_mut().flat_map(|r| &mut r.gates).filter(|g| g.rule == Rule::Signal) {
            g.lights = lights.junctions.iter().position(|j| *j == g.junction).unwrap_or_else(|| {
                lights.junctions.push(g.junction.clone());
                lights.junctions.len() - 1
            });
        }
        self.fleet.clear();
        for (line, (l, route)) in LINES.iter().zip(&routes).enumerate() {
            for n in 0..l.buses {
                let seed = self.seed();
                self.fleet.push(Coach {
                    run: Run::new(line, n, l.buses, route),
                    seed,
                    real: None,
                    away: 0.0,
                    empty: false,
                    refill_at: 0.0,
                    called: false,
                    off: false,
                });
            }
        }
        self.routes = routes;
    }
}

#[derive(SystemParam)]
struct Out<'w> {
    make_person: MessageWriter<'w, MakePerson>,
    make_car: MessageWriter<'w, MakeCar>,
    release: MessageWriter<'w, Release>,
    get_in: MessageWriter<'w, GetIn>,
    get_out: MessageWriter<'w, GetOut>,
    teleport: MessageWriter<'w, Teleport>,
    pay: MessageWriter<'w, Pay>,
    say: MessageWriter<'w, Say>,
    sound: MessageWriter<'w, PlaySound>,
    notice: MessageWriter<'w, Notice>,
    crime: MessageWriter<'w, Crime>,
    alarm: MessageWriter<'w, Alarm>,
}
impl Out<'_> {
    fn say(&mut self, who: &str, text: impl Into<String>) {
        self.say.write(Say { who: who.into(), text: text.into(), seconds: 3.0, kind: Spoken::Street });
    }
    fn notice(&mut self, text: impl Into<String>) {
        self.notice.write(Notice { text: text.into(), big: false, answer: false });
    }
    /// The same for what follows from the player's own press: it does not wait for its turn.
    fn answer(&mut self, text: impl Into<String>) {
        self.notice.write(Notice { text: text.into(), big: false, answer: true });
    }
    fn sound(&mut self, name: &str, at: Option<Vec3>, volume: f32, pitch: f32) {
        self.sound.write(PlaySound { name: name.into(), at, volume, pitch });
    }
    fn fare(&mut self, amount: i64, why: &str) {
        self.pay.write(Pay { amount: -amount, why: why.into() });
        self.sound("cash", None, 0.5, 1.2);
    }
}

fn piece(s: &tram::Slab) -> Block {
    Block { centre: s.at, size: s.size, yaw: 0.0, colour: s.colour, solid: s.solid }
}

/// Reads the graph once, and takes a picture of everybody for this frame's systems.
fn observe(
    town: Res<Town>,
    mut office: ResMut<Office>,
    (mut lights, mut hang, pressed): (ResMut<Lights>, ResMut<Hangline>, Res<Pressed>),
    mut blocks: MessageWriter<Blocks>,
    people: Query<(Entity, &Body, Has<Dead>, Option<&Act>, Has<Player>, Option<&Seated>), With<Person>>,
    cars: Query<(Entity, &Body, &Vehicle)>,
    clock: Res<Clock>,
) {
    let p = &mut *office;
    if !p.loaded {
        p.loaded = true;
        let text = oc_platform::fs::read_to_string(town.folder.join("graph.json")).map_err(|e| e.to_string());
        match text.and_then(|t| lines::routes(&Roads::parse(&t)?)) {
            Ok(routes) => {
                p.open(routes, &mut lights);
                p.ferries = [0, 1].map(|i| Ferry { trip: ferry::Trip::new(i), ..Ferry::default() });
                hang.open = true;
                for (key, list) in tram::blocks().into_iter().chain(ferry::blocks()).chain(depot::blocks()) {
                    // The lamps are drawn apart, so that they glow.
                    blocks.write(Blocks { key, blocks: list.iter().filter(|s| !s.lit).map(piece).collect() });
                }
            }
            Err(e) => warn!("no public transport here: {e}"),
        }
    }
    p.me = None;
    p.others.clear();
    p.aisles.clear();
    let buses: Vec<(Entity, &Body)> = cars.iter().filter(|c| c.2.model == MODEL).map(|c| (c.0, c.1)).collect();
    let mut nearby = |who: Entity, body: &Body, person: bool, siren: bool, me: Vec3| {
        // Only what is near some bus counts, and a bus with a body is near the player. What is overhead is in nobody's way.
        if body.at.distance_squared(me) < 300.0 * 300.0 && body.at.y < 2.6 {
            p.others.push((
                who,
                Other {
                    at: flat(body.at),
                    yaw: body.yaw,
                    half: Vec2::new(body.half.x, body.half.z),
                    velocity: flat(body.velocity),
                    person,
                    siren,
                },
            ));
        }
    };
    let Some((who, body, dead, act, _, seated)) = people.iter().find(|q| q.4) else { return };
    let held = act.is_some_and(|a| matches!(a, Act::HandsUp | Act::Cuffed | Act::Limp));
    let me = Me { who, at: body.at, seat: seated.map(|s| (s.car, s.seat)), free: !dead && !held && pressed.focus == Focus::Game };
    let mut aisles = Vec::new();
    for (who, body, ..) in people.iter().filter(|q| q.5.is_none()) {
        // Whoever walks about in a bus is in no other's way, and not in its own.
        if let Some((bus, _)) = buses.iter().find(|b| within(b.1, body.at)) {
            aisles.push(*bus);
            continue;
        }
        nearby(who, body, true, false, me.at);
    }
    for (who, body, vehicle) in &cars {
        nearby(who, body, false, vehicle.siren, me.at);
    }
    if clock.seconds >= p.look_at {
        p.look_at = clock.seconds + 0.5;
        p.barriers.clear();
        p.barriers.extend(
            town.solids.extras().iter().filter(|(_, b)| b.centre.distance_squared(me.at) < 300.0 * 300.0).filter_map(|(_, b)| barrier(b)),
        );
    }
    p.aisles = aisles;
    p.me = Some(me);
}

/// Whether somebody is in a bus, or in its door.
fn within(bus: &Body, at: Vec3) -> bool {
    let off = flat(at - bus.at);
    let out = (at.y - bus.at.y).abs() > 1.6;
    !out && off.dot(ahead(bus.yaw)).abs() < HALF.z && off.dot(right(bus.yaw)).abs() < HALF.x + 0.05
}

/// A box that stands in a bus's way, if it does. Posts are too thin to stand in a lane, and what hangs over it is no matter.
fn barrier(b: &Obb) -> Option<Other> {
    let (low, high) = (b.centre.y - b.half.y, b.centre.y + b.half.y);
    let upright = b.axes.y_axis.y > 0.9 && low < 1.2 && high > 0.5;
    (upright && b.half.x.max(b.half.z) > 0.6).then(|| Other {
        at: flat(b.centre),
        yaw: crate::yaw_of(flat(b.axes.z_axis)),
        half: Vec2::new(b.half.x, b.half.z),
        velocity: Vec2::ZERO,
        person: false,
        siren: false,
    })
}

/// Offers something under the use key. The key is ours only if this is what the player has read.
fn press(prompt: &mut Prompt, rank: u8, text: impl Into<String>, tap: bool) -> bool {
    let text = text.into();
    prompt.offer(rank, text.as_str());
    tap && prompt.read(&text)
}

/// People in a bus that is not ours any more ask to get out until they are, and then go their way.
fn leave(
    clock: Res<Clock>,
    mut office: ResMut<Office>,
    mut commands: Commands,
    folk: Query<(&Body, Has<Seated>, Has<Dead>), With<Person>>,
    buses: Query<(&Body, &Vehicle), Without<Person>>,
    mut out: Out,
) {
    if office.leaving.is_empty() {
        return;
    }
    let every = (clock.seconds / 1.5) as i64 != ((clock.seconds - f64::from(clock.dt)) / 1.5) as i64;
    let me = office.me.map_or(Vec3::ZERO, |m| m.at);
    office.leaving.retain(|(who, from, until)| {
        let Ok((body, sits, dead)) = folk.get(*who) else { return false };
        if sits && dead {
            if every {
                out.release.write(Release { entity: *who, to: "core" });
            }
            // Whoever died at the wheel stays there while the player is about. With the seat free core clears the bus away.
            if body.at.distance(me) > GOES + 130.0 {
                commands.entity(*who).try_despawn();
            }
            return true;
        }
        if sits && clock.seconds < *until {
            if every && clock.seconds >= *from {
                out.get_out.write(GetOut { who: *who, dive: false });
            }
            return true;
        }
        // On their way to the door: nobody else tells them where to go yet.
        if !dead && buses.iter().any(|b| b.1.model == MODEL && within(b.0, body.at)) {
            return true;
        }
        out.release.write(Release { entity: *who, to: if sits || dead { "core" } else { "people" } });
        false
    });
}

/// The nearest stop, station or landing is on the small map, and one can walk by it.
fn blips(office: Res<Office>, hang: Res<Hangline>, mut blips: ResMut<Blips>) {
    let near = office.me.filter(|m| hang.open && m.seat.is_none() && office.hangs.is_none()).and_then(|m| {
        let p = flat(m.at);
        let (stop, a) = Place::nearest(p);
        let ((station, b), (landing, c)) = (tram::Station::near(p), ferry::Landing::near(p));
        let best = a.min(b).min(c);
        let at = if best == a {
            stop.stop().shelter
        } else if best == b {
            Vec2::new(tram::STATIONS[station].foot, 0.0)
        } else {
            ferry::LANDINGS[landing].stage
        };
        (best < 220.0).then_some(Vec3::new(at.x, 0.0, at.y))
    });
    match near {
        Some(at) if blips.0.get("transit").is_none_or(|b| b.at != at) => {
            blips.0.insert("transit".into(), Blip { at, icon: BlipIcon::Bus, far: false });
        }
        None if blips.0.contains_key("transit") => _ = blips.0.remove("transit"),
        _ => {}
    }
}

/// Nothing else is within a bus's length.
fn vacant(others: &[(Entity, Other)], at: Vec2) -> bool {
    others.iter().all(|(_, o)| o.at.distance(at) > if o.person { 4.0 } else { HALF.z + 4.5 })
}

/// The camera's place and way, for what may only appear unseen.
type Eye<'a> = Res<'a, View>;
type Offers<'a> = ResMut<'a, Prompt>;
