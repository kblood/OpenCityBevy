//! Joins the rules to the game through `oc-contract`.
//!
//! Every traffic car is an [`Auto`]. In its lane it is `Guided`: [`Street`] drives it and we write its `Body`. A hard hit
//! makes it `Free`; then its driver decides what to do, and drives it back with `Pedals`, or leaves it. A driver who gets out to
//! have a look at what blocks the street does the same.

use crate::{
    dice::Dice,
    fleet::{self, MODELS, PAINTS},
    getaway::{Getaway, Sight, Way, thanks},
    graph::{Graph, right_of},
    law::Judge,
    lot::{self, Parks, Place, Step, Trip, Turning},
    pilot::{Pilot, Pose},
    signals::Pole,
    street::{AFAR_SHARE, Event, FAR, Kind, NEARBY, Street, Thing},
    temper::{AfterCrash, Fright, Honked, Rest, Wear, after_crash, at_gun, honked_at},
    trouble::{BLAST, BLOCK, IMPACT, SHOT, SOLDIERS, Size},
    wants::{BrokeRule, CallWalk, ClosedStreet, PEOPLE, SignalHold, Signals, TRAFFIC, WaitThere},
};
use bevy::{ecs::system::SystemParam, prelude::*};
use glam::Vec2;
use oc_city::collide::Obb;
use oc_contract::Pitch;
use oc_contract::*;
use oc_platform::time::Instant;
use std::{collections::BTreeMap, time::Duration};

/// Traffic cars round the player, for the low, the middle and the high quality.
const CARS: [usize; 3] = [16, 26, 34];
/// So many of them are people on bicycles.
const CYCLISTS: [usize; 3] = [2, 4, 5];
const ACTIVE: usize = 3;
/// Shots this near to a car are meant for its driver.
const CLOSE: f32 = 14.0;
const ANGRY_SECONDS: f64 = 4.5;
/// How long a car in a lane waits for a driver who does not get in.
const ALONE: f32 = 8.0;
/// How long a car stands off its lane after a hit with its driver at the wheel. Then they leave it.
const STANDS_FOR: f32 = 60.0;
const MAX_LEFT: usize = 6;
/// An empty car stands in a lane when it is this near to the middle of one.
const IN_LANE: f32 = 1.6;
/// An empty car goes beyond this whether anybody looks or not, and one the player stole beyond [`TOWED`].
const LEFT_GOES: f32 = 230.0;
const TOWED: f32 = 260.0;
/// Drivers know what is on the street this near to the player, or to a friend.
const SEEN: f32 = 220.0;
/// Seconds until an empty car goes when nobody looks: one in a lane, and any other.
const GOES: (f64, f64) = (6.0, 15.0);
/// A driver who ran comes back once it has been quiet for so long, and never after so long.
const QUIET: f64 = 8.0;
const STAYS_AWAY: f64 = 45.0;
/// Nobody comes back to a car with the player on foot this near to it.
const DARES: f32 = 12.0;
/// How often a driver comes back to a car, and how often one looks for the way back to a lane.
const RETURNS: u8 = 2;
const TRIES: u8 = 2;
/// So many lines about standing cars are kept.
const TELLS: usize = 60;
/// Hands stay up this long at most, however near the player stays.
const HANDS_UP: f64 = 25.0;
/// Core takes the wheel away for a thief. If the driver still sits there after so long, nothing came of it.
const ROBBED: f32 = 7.0;
/// So many drivers stand beside their cars at a time, and only this near to the player.
const OUT: usize = 2;
const LOOKS_WITHIN: f32 = 55.0;
/// Shots this near make a driver run who is out of the car, or whose car cannot get away.
const RUNS: f32 = 45.0;
/// What a driver calls back to somebody who blows the horn behind them.
const BACK: [&str; 5] = [
    "And where would you like me to go?",
    "Fly over, then!",
    "Yes, it works. Well done!",
    "I heard you the first time!",
    "Keep your hat on!",
];
/// From so many stars on, police and army close streets.
const HUNTED: u8 = 3;
/// What the army owns, and how loud its soldiers send people away.
const ARMY: &str = "army";
const SHOUTED: f32 = 40.0;
/// Somebody with a weapon this near means the thief in the car.
const HELD_UP: f32 = 25.0;
/// The owner of a stolen car thanks the player only this near to it.
const THANKS: f32 = 60.0;
/// Our mark on the map for a thief on the run.
const THIEF: &str = "traffic thief";
/// What a driver has under the wheels on a pavement: higher than the road, and no higher than a kerb.
const KERB: (f32, f32) = (0.1, 0.3);
/// Vehicles this high are in the air.
const OVERHEAD: f32 = 3.0;
/// Less than this many cubic metres is pushed away by a car: bins, signs, lamps, but no barriers and no hulls.
const LIGHT: f32 = 0.6;

/// So many of the cars may stand on car parks at a time, for so long at least, and one drives in or out at a time.
const STAND: usize = 2;
const STANDS: f64 = 40.0;
/// The share of those who come past a car park with a free bay that turn in.
const TURN_IN: f32 = 0.4;
/// Seconds from one car that comes out of a car park to the next.
const COMES_OUT: (f32, f32) = (18.0, 40.0);
/// They come from bays so far from the player, and are taken away from so far on.
const LOTS: (f32, f32) = (45.0, 280.0);
/// A car that stands on its way for so long gets a line in the log.
const STOOD: f32 = 30.0;
/// What is counted at the car parks, beside the reasons for not turning in.
const CAME_PAST: &str = "came past";
const WANTED: &str = "wanted to turn in";
const TURNED: &str = "turned in";
/// Metres from a hold's place within which the crossing is held.
const HOLD_REACH: f32 = 30.0;

pub struct TrafficPlugin;
impl Plugin for TrafficPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Signals>()
            .init_resource::<ClosedStreet>()
            .add_message::<CallWalk>()
            .add_message::<WaitThere>()
            .add_message::<SignalHold>()
            .add_message::<BrokeRule>()
            .add_systems(Update, open.in_set(Phase::Think).run_if(resource_exists::<Town>).before(see))
            // Waits come first in Think, so a stop asked for last frame is in force before think judges a freed car.
            .add_systems(Update, (waits, holds, see, think, fill).chain().in_set(Phase::Think).run_if(resource_exists::<Traffic>))
            .add_systems(Update, place.in_set(Phase::Move).run_if(resource_exists::<Traffic>))
            // Only a game with friends has a turf; alone nothing is marked.
            .add_systems(Update, crossing.in_set(Phase::React).run_if(resource_exists::<Traffic>.and_then(resource_exists::<Turf>)))
            .add_systems(Update, (hear, crash).chain().in_set(Phase::React).run_if(resource_exists::<Traffic>))
            .add_systems(Update, judge.in_set(Phase::React).run_if(resource_exists::<Traffic>.and_then(resource_exists::<Town>)));
    }
}

/// What an auto is doing.
#[derive(Clone, Copy, Debug)]
enum State {
    /// In its lane, as this car of the [`Street`].
    Lane(u32),
    /// Hit, and still rolling.
    Loose(Rest),
    /// The driver stands beside it and shakes a fist, until then.
    Angry { until: f64 },
    /// The driver stands beside it and looks at what blocks the street there, until then.
    Looks { until: f64, at: Vec2 },
    /// The driver gets back in.
    GetsIn { since: f64 },
    /// Drives back to its lane.
    Back(Pilot),
    /// The driver has run from it, round its nose (1) or its tail (-1), and comes back when nothing has frightened them since `calm`.
    Fled { since: f64, calm: f64, end: f32 },
    /// Nobody will drive it again.
    Left { since: f64 },
    /// Between a lane and a bay, on its [`Trip`].
    Lot,
    /// Parked in a bay. Its driver has walked away.
    Stands { since: f64 },
}

#[derive(Clone, Debug)]
struct Auto {
    car: Entity,
    driver: Option<Entity>,
    model: usize,
    state: State,
    fright: Option<(Fright, f64)>,
    wear: Wear,
    /// The last hit: how hard, and was it the player.
    hit: (f32, bool),
    /// Core has made the car.
    made: bool,
    asked: f64,
    /// How long it has been in a lane without its driver in it.
    alone: f32,
    /// How long somebody else has had the car with the driver still in it.
    robbed: f32,
    /// How long it has stood off its lane with the driver at the wheel.
    stands: f32,
    /// When the driver may get out for a look again.
    look_at: f64,
    /// Something frightened the driver beside the car, or while the car was stuck.
    runs: bool,
    /// How often its driver has run from it, and how often it has found no way back to a lane.
    fled: u8,
    lost: u8,
    horn_until: f64,
    y: f32,
    /// Whoever drives it has stolen it.
    thief: Option<Getaway>,
    /// It came with the traffic, and has no errand of its own.
    idles: bool,
    /// The car park it has come past last, and made up its mind about.
    passed: Option<usize>,
    /// It is about to turn into a car park.
    parks: Option<Parks>,
    /// The car park it drives into or out of, how far it is, and until when it waits there.
    lot: usize,
    trip: Option<Trip>,
    pause: f64,
    /// Until when the car shows its hazard lights, for a wait that asked for them: at most until the ceiling, and only until the
    /// driver is back at the wheel after they have been out of it.
    hazards_until: f64,
    /// Whether the driver has been out of the car during that wait.
    hazards_out: bool,
}

#[derive(Resource)]
pub struct Traffic {
    pub street: Street,
    autos: Vec<Auto>,
    dice: Dice,
    lots: Vec<Place>,
    /// For the car parks alone, so that everything else is as it would be without them.
    lot_dice: Dice,
    park_at: f64,
    out_at: f64,
    /// How often somebody came past a car park, wanted to turn in, did so, or did not, and why.
    turns: BTreeMap<&'static str, u32>,
    fill_at: f64,
    /// Until then nobody answers a horn: one answer at a time is enough.
    deaf_until: f64,
    /// Both ends of the crossings with lights: the junction's place in [`Signals`], and the axis.
    kerbs: Vec<(Vec2, usize, usize)>,
    // What `see` found for this frame.
    things: Vec<Thing>,
    /// The solid boxes that lie in the lanes now, and when to look again.
    junk: Vec<Thing>,
    boxes: Vec<(u64, Vec3)>,
    junk_at: f64,
    troops_at: f64,
    walkers: Vec<(usize, usize)>,
    player: Option<Vec3>,
    on_foot: bool,
    /// Cars the player has got back from a thief this frame: where, and how whole.
    saved: Vec<(Vec3, f32)>,
    /// What the log has said about cars that stood for long without a reason that one can see: the first of them, and how many.
    pub jams: (Vec<String>, usize),
    /// How long the last frame of traffic took, and this one until now.
    pub took: Duration,
    taking: Duration,
}
impl Traffic {
    /// The traffic of a city: its graph, and its corner poles for the lamps.
    pub fn new(graph: Graph, poles: &[Pole], seed: u64) -> Traffic {
        let street = Street::new(graph, poles, seed);
        let kerbs = street
            .graph
            .crossings
            .iter()
            .filter_map(|c| {
                let id = &street.graph.junctions[c.junction?].id;
                let j = street.lights.shown.junctions.iter().position(|j| j.id == *id)?;
                Some([(c.a, j, c.along as usize), (c.b, j, c.along as usize)])
            })
            .flatten()
            .collect();
        Traffic {
            street,
            autos: vec![],
            dice: Dice(seed ^ 0x51),
            lots: vec![],
            lot_dice: Dice(seed ^ 0xB4),
            park_at: 0.0,
            out_at: 0.0,
            turns: BTreeMap::new(),
            fill_at: 0.0,
            deaf_until: 0.0,
            kerbs,
            things: vec![],
            junk: vec![],
            boxes: vec![],
            junk_at: 0.0,
            troops_at: 0.0,
            walkers: vec![],
            player: None,
            on_foot: true,
            saved: vec![],
            jams: (vec![], 0),
            took: Duration::ZERO,
            taking: Duration::ZERO,
        }
    }
    /// Somebody at the wheel of the car `by`, which is none of ours, blows its horn: the driver ahead may answer, and says this.
    fn honked(&mut self, vehicles: &Query<(&Vehicle, &Body)>, by: Entity, now: f64) -> Option<&'static str> {
        let (vehicle, body) = vehicles.get(by).ok()?;
        let ours = || self.autos.iter().any(|a| a.car == by && a.driver.is_some());
        if now < self.deaf_until || vehicle.seats[0].is_none() || ours() {
            return None;
        }
        // The horn is heard on the road that the car is on, which is not always the one it is over.
        let at = flat(body.at);
        let road = self.street.graph.road_height(at, body.at.y, 9.0);
        let id = self.street.before(at, Vec2::new(body.yaw.sin(), body.yaw.cos()), road)?;
        let calm = |a: &Auto| matches!(a.state, State::Lane(l) if l == id) && a.fright.is_none() && a.driver.is_some();
        let i = self.autos.iter().position(calm)?;
        let at_light = self.street.car(id).is_some_and(|c| c.speed.abs() < 0.3 && c.held_up <= 0.0);
        self.deaf_until = now + 1.0;
        match honked_at(self.dice.unit(), at_light) {
            Honked::MovesOn => self.street.go_on(id),
            Honked::Shouts => {
                self.deaf_until = now + 3.5;
                return Some(BACK[self.dice.below(BACK.len())]);
            }
            // Only for the ears: a horn that answers a horn is no news to anybody.
            Honked::HonksBack => self.autos[i].horn_until = now + 0.5,
            Honked::Shrugs => {}
        }
        None
    }
    /// How many cars drive in the lanes now.
    pub fn driving(&self) -> usize {
        self.street.cars.len()
    }
    /// The cars that a thief drives, and whether that one is still on the run.
    pub fn stolen(&self) -> impl Iterator<Item = (Entity, bool)> {
        self.autos.iter().filter_map(|a| Some((a.car, !a.thief.as_ref()?.away())))
    }
    /// What one of these cars does now and what it waits for, in words: for the log.
    pub fn does(&self, car: Entity) -> String {
        let Some(a) = self.autos.iter().find(|a| a.car == car) else { return "is not in the traffic".into() };
        match &a.state {
            State::Lane(id) => self.street.car(*id).map_or("has lost its lane".into(), |c| {
                let e = &self.street.graph.edges[c.edge];
                let (left, held, flees) = (e.length() - c.s, c.held_up, self.street.flees(*id));
                format!("drives in {} at {:.1} m/s, {left:.0} m to its end, held up for {held:.0} s, flees {flees}", e.id, c.speed)
            }),
            State::Back(pilot) => format!("is on its way to a lane: {pilot}"),
            State::Loose(_) => "was hit or stopped".into(),
            State::Left { .. } => "was left by its driver".into(),
            State::Lot => format!("is on a car park, has stood for {:.0} s", a.trip.as_ref().map_or(0.0, |t| t.stood)),
            State::Stands { .. } => "is parked in a bay".into(),
            _ => "has its driver beside it".into(),
        }
    }
}

/// Says in the log that a car is left empty in a lane, by whom and why.
fn tell_empty(street: &Street, now: f64, model: &str, at: Vec2, who: &str, why: &str) {
    if let Some((lane, ..)) = street.graph.nearest(at, None, IN_LANE) {
        info!("{now:.1} a {model} is left empty at {at:.0} in {}: {who} {why}", street.graph.edges[lane].id);
    }
}
/// Where to walk from `at` to get to `to` on the right of a car without going through it: round its nose (`end` 1) or its tail (-1).
fn round_it(car: &Body, at: Vec2, to: Vec2, end: f32) -> Vec2 {
    let (middle, forward) = (flat(car.at), ahead(car.yaw));
    let side = right_of(forward);
    let (x, z) = ((at - middle).dot(side), (at - middle).dot(forward) * end);
    let (wide, long) = (car.half.x + 0.5, car.half.z + 0.5);
    let corner = |x: f32| middle + side * x + forward * end * (long + 0.3);
    let next = if x > wide - 0.1 {
        to
    } else if z < long {
        corner(x.min(-wide))
    } else {
        corner(wide + 0.3)
    };
    (next - at).normalize_or_zero()
}

fn flat(v: Vec3) -> Vec2 {
    Vec2::new(v.x, v.z)
}
fn ahead(yaw: f32) -> Vec2 {
    Vec2::new(yaw.sin(), yaw.cos())
}

/// Reads the lanes once the city is there.
fn open(mut commands: Commands, town: Res<Town>, old: Option<Res<Traffic>>, mut signals: ResMut<Signals>) {
    if old.is_some() {
        return;
    }
    let file = town.folder.join("graph.json");
    let graph = oc_platform::fs::read_to_string(&file).map_err(|e| e.to_string()).and_then(|t| Graph::read(&t));
    let graph = graph.unwrap_or_else(|e| {
        warn!("no traffic: {e}");
        Graph::default()
    });
    let poles: Vec<Pole> = town
        .city
        .tiles
        .iter()
        .flat_map(|t| &t.signal_poles)
        .map(|p| Pole { junction: p.intersection.clone(), foot: Vec2::new(p.x, p.z), arm: Vec2::new(p.dx, p.dz) })
        .collect();
    let mut traffic = Traffic::new(graph, &poles, 7);
    traffic.lots = lot::places(&traffic.street.graph);
    *signals = traffic.street.lights.shown.clone();
    commands.insert_resource(traffic);
}

type OnStreet = Or<(With<Vehicle>, With<Person>)>;
type Seen<'a> = (
    Entity,
    &'a Body,
    Option<(&'a Vehicle, Option<&'a Motion>)>,
    Option<&'a Person>,
    Has<Player>,
    Option<&'a Seated>,
    Has<Dead>,
    Option<&'a Owner>,
);

/// A box as the drivers see it, if it lies in or beside a lane and is neither flat enough to drive over nor up in the air.
fn junk(key: u64, solid: &Obb, street: &Street, town: &Town) -> Option<Thing> {
    let at = flat(solid.centre);
    let axes = [solid.axes.x_axis, solid.axes.y_axis, solid.axes.z_axis].map(flat);
    // Its longest side on the ground is its length.
    let long = (0..3).max_by(|&a, &b| {
        let size = |i: usize| axes[i].length() * solid.half[i];
        size(a).total_cmp(&size(b))
    })?;
    let forward = axes[long].normalize_or(Vec2::Y);
    let reach = |way: Vec2| (0..3).map(|i| axes[i].dot(way).abs() * solid.half[i]).sum::<f32>();
    let half = Vec2::new(reach(Vec2::new(-forward.y, forward.x)), reach(forward));
    let wide = half.y + 3.0;
    if !street.graph.edges.iter().any(|e| !e.path.beyond(at, wide) && e.path.project(at).1.abs() < wide) {
        return None;
    }
    let beside = [1.0, -1.0].map(|s| town.solids.ground(at + forward * s * (half.y + 0.4), solid.bottom() + 0.4, 0.0));
    // On a bridge or a slope the road is the floor, and not the ground below it.
    let ground = road_floor(street.graph.road_height(at, solid.bottom(), wide), beside[0].min(beside[1]));
    let in_way = solid.top() > ground + 0.3 && solid.bottom() < ground + 1.3;
    in_way.then_some(Thing {
        id: key | 1 << 63,
        kind: Kind::Junk,
        at,
        forward,
        half,
        velocity: Vec2::ZERO,
        siren: false,
        on_road: true,
        light: solid.half.element_product() * 8.0 < LIGHT,
        empty: false,
        y: solid.bottom(),
    })
}

/// Everything on the street that is not driven by us in its lane.
fn see(
    mut traffic: ResMut<Traffic>,
    bodies: Query<Seen, OnStreet>,
    view: Option<Res<View>>,
    mut calls: MessageReader<CallWalk>,
    shut: Res<ClosedStreet>,
    (clock, town, wanted, turf): (Res<Clock>, Res<Town>, Option<Res<Wanted>>, Option<Res<Turf>>),
) {
    let began = Instant::now();
    let t = &mut *traffic;
    t.took = std::mem::take(&mut t.taking);
    t.street.shut = shut.0;
    t.things.clear();
    t.walkers.clear();
    let player = bodies.iter().find(|b| b.4);
    t.on_foot = player.is_none_or(|p| p.5.is_none());
    t.player = player.map(|p| p.1.at).or(view.map(|v| v.eye));
    let ride = player.and_then(|p| p.5).map(|s| s.car);
    let centre = t.player.map(flat).unwrap_or_default();
    // Soldiers and roadblocks are looked for now and then, and only where they are not known yet.
    let looks = clock.seconds >= t.troops_at && wanted.is_some_and(|w| w.stars >= HUNTED);
    if looks {
        t.troops_at = clock.seconds + 2.0;
    }
    for (entity, body, car, person, is_player, seated, dead, owner) in &bodies {
        let vehicle = car.map(|c| c.0);
        let at = flat(body.at);
        // A car that stays for a friend far from the player would else drive through whatever stands there.
        let known = |at: Vec2| at.distance_squared(centre) <= SEEN * SEEN || Turf::friend_within(turf.as_deref(), at, SEEN);
        if !known(at) || (person.is_some() && seated.is_some()) {
            continue;
        }
        // A helicopter over a street is in nobody's way: a car more than this above the road it is on is not on the road.
        if vehicle.is_some() && body.at.y - t.street.graph.road_height(at, body.at.y, 9.0) > OVERHEAD {
            continue;
        }
        if t.autos.iter().any(|a| a.car == entity && matches!(a.state, State::Lane(_))) {
            continue;
        }
        let kind = match vehicle {
            Some(v) if v.keeper == Keeper::Player || ride == Some(entity) => Kind::PlayerCar,
            Some(_) => Kind::Car,
            None if dead => Kind::Junk,
            None if is_player => Kind::Player,
            None => Kind::Walker,
        };
        let person = vehicle.is_none();
        let army = kind != Kind::PlayerCar && owner.is_some_and(|o| o.0 == ARMY);
        if looks && !dead && !t.street.knows(at) && (army || vehicle.is_some_and(|v| v.keeper == Keeper::Police)) {
            if army {
                if t.street.graph.nearest(at, None, 4.0).is_some() {
                    t.street.danger(at, SOLDIERS);
                }
            } else if body.velocity.length_squared() < 0.25
                && let Some((lane, s, _)) = t.street.graph.nearest(at, None, 3.0)
                && t.street.graph.edges[lane].path.sample(s).1.dot(ahead(body.yaw)).abs() < 0.8
            {
                t.street.danger(at, BLOCK);
            }
        }
        if dead && person && body.at.y > 0.1 {
            continue;
        }
        t.things.push(Thing {
            id: entity.to_bits(),
            kind,
            at,
            forward: ahead(body.yaw),
            half: if person {
                if dead { Vec2::splat(0.75) } else { Vec2::splat(0.3) }
            } else {
                Vec2::new(body.half.x, body.half.z).max(Vec2::splat(0.3))
            },
            velocity: flat(body.velocity),
            siren: vehicle.is_some_and(|v| v.siren),
            on_road: !person || body.at.y < 0.1,
            light: false,
            // A guided one is driven even when no driver is to be seen. Only a police car stays guided while its crew is out.
            empty: car.is_some_and(|(v, motion)| {
                (motion != Some(&Motion::Guided) || v.keeper == Keeper::Police)
                    && v.seats[0].is_none_or(|who| bodies.get(who).is_ok_and(|b| b.6))
            }),
            y: body.at.y,
        });
        if person && !dead && body.velocity.length_squared() < 0.25 && body.at.y > 0.1 {
            let near = t.kerbs.iter().filter(|k| k.0.distance_squared(at) < 2.2 * 2.2);
            t.walkers.extend(near.map(|k| (k.1, k.2)));
        }
    }
    for call in calls.read() {
        let j = t.street.lights.shown.junctions.iter().position(|j| j.id == call.junction);
        t.walkers.extend(j.map(|j| (j, call.along as usize)));
    }
    if clock.seconds >= t.junk_at {
        t.junk_at = clock.seconds + 0.5;
        // They seldom change: only then is it worth to look where they lie.
        let known = |at: Vec2| at.distance_squared(centre) <= SEEN * SEEN || Turf::friend_within(turf.as_deref(), at, SEEN);
        let near = town.solids.extras().iter().filter(|(_, b)| known(flat(b.centre)));
        let boxes: Vec<(u64, Vec3)> = near.clone().map(|(key, b)| (*key, b.centre)).collect();
        if boxes != t.boxes {
            t.junk = near.filter_map(|(key, b)| junk(*key, b, &t.street, &town)).collect();
            t.boxes = boxes;
        }
    }
    t.things.extend_from_slice(&t.junk);
    t.taking += began.elapsed();
}

#[derive(SystemParam)]
struct Out<'w> {
    get_in: MessageWriter<'w, GetIn>,
    get_out: MessageWriter<'w, GetOut>,
    release: MessageWriter<'w, Release>,
    alarm: MessageWriter<'w, Alarm>,
    say: MessageWriter<'w, Say>,
    pay: MessageWriter<'w, Pay>,
    blips: Option<ResMut<'w, Blips>>,
}

type CarParts<'a> = (&'a Body, &'a mut Vehicle, &'a mut Motion, Option<&'a mut Pedals>, Option<&'a Owner>);
type PersonParts<'a> = (&'a Body, Option<&'a mut Act>, Option<&'a mut Walk>, Has<Seated>, Has<Dead>);

/// Steps the traffic and the minds of its drivers.
fn think(
    mut traffic: ResMut<Traffic>,
    mut signals: ResMut<Signals>,
    (clock, weather, town): (Res<Clock>, Option<Res<Weather>>, Res<Town>),
    mut cars: Query<CarParts, With<Vehicle>>,
    mut people: Query<PersonParts, (With<Person>, Without<Vehicle>)>,
    names: Query<(&Person, Option<&Owner>)>,
    mut out: Out,
) {
    let (now, dt) = (clock.seconds, clock.dt);
    if dt <= 0.0 {
        return;
    }
    let began = Instant::now();
    let t = &mut *traffic;
    // Cars that core has let go, or that are gone, leave the lanes before anybody plans round them.
    let mut gone = vec![];
    for a in &mut t.autos {
        match cars.get(a.car) {
            Ok((body, _, motion, ..)) => {
                a.made = true;
                // While a car waits for its driver with its hazards on, the driver's leaving has set its motion free: that is no crash.
                if let State::Lane(id) = a.state
                    && *motion != Motion::Guided
                    && now >= a.hazards_until
                {
                    t.street.take(id);
                    a.state = State::Loose(Rest::default());
                    a.y = body.at.y;
                }
                if matches!(a.state, State::Lot) && *motion != Motion::Guided {
                    (a.state, a.trip) = (State::Loose(Rest::default()), None);
                    a.y = body.at.y;
                }
            }
            Err(_) if a.made => gone.push(a.car),
            Err(_) => {}
        }
        if a.driver.is_some_and(|d| people.get(d).is_ok_and(|p| p.4)) {
            // Dead at the wheel: the car rolls to a stop and stays there.
            (a.driver, a.fright, a.runs, a.thief) = (None, None, true, None);
        }
    }
    for car in gone {
        // Its driver would stand where it was for ever.
        if let Some(d) = forget(t, car).and_then(|a| a.driver) {
            out.release.write(Release { entity: d, to: PEOPLE });
        }
    }
    t.street.step(dt, &t.things, &t.walkers);
    for line in t.street.before_sirens(dt) {
        info!("{now:.1} {line}");
    }
    for (mut line, thing) in std::mem::take(&mut t.street.jams) {
        let thing = thing.and_then(Entity::try_from_bits);
        if let Some((_, v, motion, _, owner)) = thing.and_then(|e| cars.get(e).ok()) {
            line += &format!("; that is a {} of {}, {:?}, {motion:?}", v.model, owner.map_or("nobody", |o| o.0), v.keeper);
            if owner.is_some_and(|o| o.0 == TRAFFIC) {
                line += &format!(", and it {}", thing.map_or_else(String::new, |e| t.does(e)));
            }
        } else if let Some((who, owner)) = thing.and_then(|e| names.get(e).ok()) {
            line += &format!("; that is a {:?} of {}", who.role, owner.map_or("nobody", |o| o.0));
        }
        info!("{now:.1} {line}");
        t.jams.1 += 1;
        if t.jams.0.len() < TELLS {
            t.jams.0.push(format!("{now:.0} s: {line}"));
        }
    }
    for (shown, new) in signals.bypass_change_detection().junctions.iter_mut().zip(&t.street.lights.shown.junctions) {
        (shown.lamps, shown.walk) = (new.lamps, new.walk);
    }
    for event in t.street.events.clone() {
        let (Event::Honk(id) | Event::Stuck(id)) = event else { continue };
        if let Some(a) = t.autos.iter_mut().find(|a| matches!(a.state, State::Lane(l) if l == id)) {
            if matches!(event, Event::Stuck(_)) {
                // Across the road and no way on: with the pedals there is one.
                t.street.take(id);
                a.state = State::Back(Pilot::default());
                if let Ok((_, _, mut motion, ..)) = cars.get_mut(a.car) {
                    *motion = Motion::Free;
                }
                continue;
            }
            // A tap, or a long one.
            a.horn_until = now + if t.dice.unit() < 0.6 { 0.35 } else { 0.9 };
            let at = t.street.car(id).map_or(Vec2::ZERO, |c| c.at);
            // A bell is not heard as far as a horn.
            let reach = if fleet::cycle(a.model) { 12.0 } else { 35.0 };
            out.alarm.write(Alarm { at: Vec3::new(at.x, a.y + 1.0, at.y), kind: AlarmKind::Horn, by: Some(a.car), reach });
        }
    }

    let dark = clock.hour < 6.5 || clock.hour > 19.0 || weather.is_some_and(|w| w.rain > 0.3 || w.snow > 0.2 || w.fog > 0.4);
    let player = t.player;
    let mut out_now =
        t.autos.iter().filter(|a| matches!(a.state, State::Angry { .. } | State::Looks { .. } | State::GetsIn { .. })).count();
    let mut frights = t.autos.iter().filter(|a| a.fright.is_some()).count();
    turn_in(t, now, &cars, &town);
    let mut told = vec![];
    let Traffic { street, autos, dice, things, on_foot, saved, lots, turns, .. } = t;
    let mut runs_at = None;
    for a in autos.iter_mut() {
        if !matches!(a.state, State::Lane(_)) && a.parks.take().is_some() {
            *turns.entry("left its lane").or_default() += 1;
        }
        let Ok((body, mut vehicle, mut motion, mut pedals, owner)) = cars.get_mut(a.car) else { continue };
        let to_player = player.map_or(f32::MAX, |p| p.distance(body.at));
        let speed = flat(body.velocity).dot(ahead(body.yaw));
        let seated = a.driver.is_some_and(|d| people.get(d).is_ok_and(|p| p.3));
        // Stunned at the wheel: neither drives nor gets out until that is over.
        let limp = seated && a.driver.is_some_and(|d| people.get(d).is_ok_and(|p| p.1.is_some_and(|act| *act == Act::Limp)));
        // A thief looks round for the police, and leaves a car for good.
        let (mut flees, mut gives_up, mut robbed_of) = (None, false, false);
        if let Some(g) = &mut a.thief {
            if vehicle.keeper == Keeper::Civilian {
                // Whoever stops or takes it now does its owner no wrong.
                vehicle.keeper = Keeper::Nobody;
            }
            if !seated {
                robbed_of = true;
            } else if !limp {
                let sirens = things.iter().filter(|o| o.siren && o.id != a.car.to_bits());
                let siren = sirens.map(|o| (o.at, o.at.distance(flat(body.at)))).min_by(|a, b| a.1.total_cmp(&b.1));
                match g.step(dt, Sight { siren, speed: speed.abs() }) {
                    Way::On => {}
                    Way::From(danger) => flees = Some(danger),
                    Way::GivesUp => gives_up = true,
                }
            }
            if !g.away() {
                runs_at = Some(body.at);
            }
        }
        // Whatever the reason: nobody shuts a street for ever.
        let stuck = seated && a.robbed <= 0.0 && speed.abs() < 0.3 && matches!(a.state, State::Loose(_) | State::Back(_));
        a.stands = if stuck { a.stands + dt } else { 0.0 };
        let long = a.stands > STANDS_FOR;
        if long {
            let act = a.driver.and_then(|d| people.get(d).ok()).and_then(|p| p.1.copied());
            let (was, model, tries) = (a.state, &vehicle.model, a.lost);
            info!("{now:.1} a {model} has stood off its lane at {:.0} for too long: {was:?}, {act:?}, tried {tries} times", flat(body.at));
            a.stands = 0.0;
        }
        let mut blinker = 0;
        let mut controls = crate::pilot::Controls { handbrake: true, ..Default::default() };
        // A car that waits for its driver with its hazards on does not take the driver back in meanwhile, and the wait is over as
        // soon as the driver, who has been out of the car, is at the wheel again.
        let stopped = if now < a.hazards_until {
            if !seated {
                a.hazards_out = true;
            } else if a.hazards_out {
                a.hazards_until = now;
                if let State::Lane(id) = a.state {
                    street.halt(id, 0.0);
                }
            }
            now < a.hazards_until
        } else {
            // The wait ran out with the driver still away: they are not coming back, so the car is an ordinary abandoned car.
            if a.hazards_out && !seated {
                (a.driver, a.hazards_out) = (None, false);
            }
            false
        };

        // The driver takes the seat as soon as both are there.
        if let Some(d) = a.driver
            && !seated
            && !stopped
            && a.thief.is_none()
            && matches!(a.state, State::Lane(_) | State::GetsIn { .. } | State::Lot)
            && vehicle.seats[0].is_none()
            && now >= a.asked
            && people.contains(d)
        {
            a.asked = now + 1.0;
            out.get_in.write(GetIn { who: d, car: a.car, seat: 0, force: false });
        }

        // Why the driver leaves the car, and whether only for as long as they are afraid.
        let (mut leave, mut afraid) = (None, false);
        if robbed_of {
            leave = Some("is not at the wheel any more");
        } else if gives_up && speed.abs() < 0.5 {
            leave = Some("gives up");
        } else if long {
            leave = Some("stood there for too long");
        }
        let waits = matches!(a.state, State::Lane(_) | State::Lot) && a.driver.is_some() && !seated && a.thief.is_none() && !stopped;
        a.alone = if waits { a.alone + dt } else { 0.0 };
        match &mut a.state {
            State::Lane(id) => {
                let id = *id;
                if a.alone > 0.0 {
                    // It waits for its driver, but not for ever: one who cannot get in walks away.
                    street.halt(id, 2.0 * dt);
                    if a.alone > ALONE && vehicle.seats[0].is_none() {
                        leave = Some("could not get in");
                    }
                }
                if a.driver.is_none() && vehicle.seats[0].is_none() {
                    // Whoever took the driver along has left the car to nobody.
                    leave = Some("was taken away");
                }
                blinker = street.car(id).map_or(0, |c| c.blinker);
                // Once the stop is over and the driver is back at the wheel, the car is driven again.
                if seated && !stopped && *motion != Motion::Guided {
                    *motion = Motion::Guided;
                }
                if limp {
                    street.halt(id, 0.5);
                } else if gives_up {
                    street.halt(id, 3.0);
                } else if let Some((fright, since)) = a.fright {
                    match fright {
                        Fright::HandsUp => {
                            let long = if to_player > 9.0 { 10.0 } else { HANDS_UP };
                            street.halt(id, 3.0);
                            act(&mut people, a.driver, Act::HandsUp);
                            if *on_foot && to_player < 2.4 && speed.abs() < 0.5 {
                                a.fright = Some((Fright::BailOut, now));
                            } else if now - since > long {
                                act(&mut people, a.driver, Act::Sit);
                                a.fright = None;
                                street.flee(id, player.map_or(Vec2::ZERO, flat), 12.0, 6.0);
                            }
                        }
                        Fright::BailOut => {
                            street.halt(id, 3.0);
                            if speed.abs() < 0.5 && now - since > 0.25 {
                                (leave, afraid) = (Some("is afraid"), true);
                            }
                        }
                        Fright::FloorIt => a.fright = None,
                    }
                } else if a.runs && street.flees(id) && a.driver.is_some() {
                    // It wants to get away and cannot: some leave the car.
                    if street.car(id).is_some_and(|c| c.held_up > 2.0) {
                        a.runs = false;
                        if frights < ACTIVE && dice.unit() < 0.5 {
                            frights += 1;
                            a.fright = Some((Fright::BailOut, now));
                        }
                    }
                } else if a.runs {
                    a.runs = false;
                    if a.driver.is_none() {
                        leave = Some("is dead");
                    }
                } else if let Some(danger) = flees {
                    street.flee(id, danger, 5.0, 5.0);
                } else if a.thief.is_none()
                    && let Some((at, waited)) = street.puzzled(id)
                    && waited > 6.0
                    && now >= a.look_at
                    && seated
                    && speed.abs() < 0.1
                {
                    a.look_at = now + 20.0;
                    if out_now < OUT && to_player < LOOKS_WITHIN && dice.unit() < 0.4 {
                        out_now += 1;
                        street.take(id);
                        *motion = Motion::Free;
                        a.look_at = now + 90.0;
                        a.state = State::Looks { until: now + 5.0 + 4.0 * f64::from(dice.unit()), at };
                        if let Some(d) = a.driver {
                            out.get_out.write(GetOut { who: d, dive: false });
                        }
                    }
                }
                if leave.is_none()
                    && matches!(a.state, State::Lane(_))
                    && let Some(parks) = &mut a.parks
                    && let Some(place) = lots.get(parks.place)
                {
                    let turning = parks.step(street, id, place, things, a.car.to_bits(), dt);
                    match turning {
                        Turning::Waits => {}
                        Turning::Not(why) => {
                            info!("{now:.1} a car does not turn in at {:.0}: {why}", place.mouth());
                            *turns.entry(why).or_default() += 1;
                            a.parks = None;
                        }
                        Turning::Goes(trip) => {
                            *turns.entry(TURNED).or_default() += 1;
                            street.take(id);
                            a.lot = parks.place;
                            (a.state, a.trip, a.parks) = (State::Lot, Some(trip), None);
                        }
                    }
                }
                if vehicle.on_fire {
                    leave = Some("flees the fire");
                }
                if leave.is_some() && street.take(id).is_some() {
                    *motion = Motion::Free;
                }
            }
            // Somebody is at the door: the driver does not drive off with them.
            State::Loose(rest) if seated && a.robbed < ROBBED && owner.is_some_and(|o| o.0 != TRAFFIC) => {
                blinker = 2;
                a.robbed += dt;
                *rest = Rest::default();
            }
            State::Loose(rest) => {
                blinker = 2;
                if a.robbed >= ROBBED && seated {
                    out.release.write(Release { entity: a.car, to: TRAFFIC });
                }
                a.robbed = 0.0;
                if !limp && rest.step(dt, body.velocity.length()) {
                    let after = after_crash(dice.unit(), a.hit.0, a.hit.1);
                    a.hit = (0.0, false);
                    if a.driver.is_none() {
                        leave = Some("is dead or gone");
                    } else if a.wear.wreck() || vehicle.shape < 0.25 || vehicle.on_fire {
                        leave = Some("has a wreck after a crash");
                    } else if !seated {
                        leave = Some("fell out in a crash");
                    } else if after == AfterCrash::RunAway {
                        (leave, afraid) = (Some("runs after a crash"), true);
                    } else if after == AfterCrash::Angry && out_now < OUT && to_player < 30.0 && a.thief.is_none() {
                        // Whether the player is on foot or at the wheel.
                        out_now += 1;
                        if let Some(d) = a.driver {
                            out.get_out.write(GetOut { who: d, dive: false });
                        }
                        a.horn_until = now + 0.8;
                        a.state = State::Angry { until: now + 1.5 + ANGRY_SECONDS };
                    } else {
                        if a.thief.is_none() {
                            a.horn_until = now + 0.6;
                        }
                        a.state = State::Back(if a.thief.is_some() { Pilot::hasty() } else { Pilot::default() });
                    }
                }
            }
            State::Angry { .. } | State::Looks { .. } => {
                let (until, at_what) = match a.state {
                    State::Looks { until, at } => (until, Some(at)),
                    State::Angry { until } => (until, player.map(flat)),
                    _ => (now, None),
                };
                let looks = matches!(a.state, State::Looks { .. });
                let far = if looks { 80.0 } else { 40.0 };
                blinker = 2;
                if let Some(d) = a.driver
                    && !seated
                    && let (Some(p), Ok((at, act, walk, ..))) = (at_what, people.get_mut(d))
                {
                    if let Some(mut walk) = walk {
                        *walk = Walk { face: Some((p.x - at.at.x).atan2(p.y - at.at.z)), ..Walk::default() };
                    }
                    if let Some(mut act) = act
                        && *act != Act::Talk
                    {
                        *act = Act::Talk;
                        let lines = if looks {
                            ["What is this now?", "Who leaves that in the road?", "I am late already!", "Somebody clear the street!"]
                        } else if fleet::cycle(a.model) {
                            ["Are you blind?", "Look at my wheel!", "I have a bell, you know!", "You pay for that!"]
                        } else {
                            ["Are you blind?", "Look at my car!", "Who taught you to drive?", "You pay for that!"]
                        };
                        if !looks || to_player < 25.0 {
                            let text = lines[dice.below(lines.len())].into();
                            out.say.write(Say { who: "Driver".into(), text, seconds: 2.5, kind: Spoken::Street });
                        }
                    }
                }
                if a.runs {
                    (leave, afraid) = (Some("stood beside it and got frightened"), true);
                } else if now >= until || to_player > far {
                    act(&mut people, a.driver, Act::Move);
                    a.state = State::GetsIn { since: now };
                }
            }
            State::GetsIn { since } => {
                blinker = 2;
                if seated {
                    // It was nobody's as long as the driver was away.
                    vehicle.keeper = Keeper::Civilian;
                    a.state = State::Back(Pilot::default());
                } else if a.runs {
                    (leave, afraid) = (Some("stood beside it and got frightened"), true);
                } else if now - *since > 12.0 {
                    leave = Some("could not get back in");
                }
            }
            State::Back(pilot) => {
                let (at, forward) = (flat(body.at), ahead(body.yaw));
                let (me, half) = (a.car.to_bits(), Vec2::new(body.half.x, body.half.z));
                let plan = |at: Vec2, forward: Vec2, half: Vec2| (at, right_of(forward), forward, half);
                let near = |p: Vec2| p.distance_squared(at) < 225.0;
                let mut others: Vec<oc_city::collide::Plan> = vec![];
                others.extend(things.iter().filter(|o| o.id != me && near(o.at)).map(|o| plan(o.at, o.forward, o.half)));
                others.extend(street.cars.iter().filter(|o| near(o.at)).map(|o| plan(o.at, o.forward, o.half)));
                let free = |p: Vec2, forward: Vec2, clear: f32| {
                    let mine = plan(p, forward, half + clear);
                    !others.iter().any(|o| oc_city::collide::rects(mine, *o).is_some())
                        && town.solids.rect_contact(p, forward, mine.3, body.at.y + 0.35, body.at.y + 1.4).is_none()
                };
                let m = &MODELS[a.model];
                let pose = Pose { at, forward, speed, half_length: m.half.1, wheelbase: m.wheelbase };
                if !limp && !gives_up {
                    controls = pilot.step(&street.graph, pose, dt, &free);
                }
                // In its lane with something right before it, it waits and passes like everybody else there. With the pedals alone
                // it would never roll, and its driver would leave a sound car in the lane.
                let waits = !limp && a.thief.is_none() && speed.abs() < 0.3 && pilot.waits();
                let late = pilot.time > 30.0;
                if late {
                    a.lost += 1;
                }
                if !seated {
                    leave = Some("is not at the wheel any more");
                } else if vehicle.on_fire {
                    leave = Some("flees the fire");
                } else if late && (a.thief.is_some() || a.lost > TRIES) {
                    leave = Some("found no way back to a lane");
                } else if (speed > 0.5 || waits || late)
                    && let Some(id) = street.put(a.model, at, forward, speed.max(0.0))
                {
                    *motion = Motion::Guided;
                    controls = Default::default();
                    if let Some(g) = &mut a.thief {
                        g.look_again();
                    }
                    a.state = State::Lane(id);
                } else {
                    if late {
                        *pilot = Pilot::hasty();
                    }
                    if *motion == Motion::Still {
                        *motion = Motion::Free;
                    }
                }
            }
            State::Stands { .. } => {}
            State::Lot => {
                let me = a.car.to_bits();
                let (Some(trip), Some(place)) = (&mut a.trip, lots.get(a.lot)) else {
                    a.state = State::Loose(Rest::default());
                    continue;
                };
                if vehicle.on_fire {
                    leave = Some("flees the fire");
                } else if a.alone > ALONE && vehicle.seats[0].is_none() {
                    leave = Some("could not get in");
                }
                let (at, _) = trip.pose();
                let near = |p: Vec2| p.distance_squared(at) < 196.0;
                let plan = |at: Vec2, forward: Vec2, half: Vec2| (at, right_of(forward), forward, half);
                let mut others: Vec<oc_city::collide::Plan> = vec![];
                let about = things.iter().filter(|o| o.id != me && !o.light && near(o.at));
                others.extend(about.map(|o| {
                    let more = if matches!(o.kind, Kind::Walker | Kind::Player) { 0.2 } else { 0.0 };
                    plan(o.at, o.forward, o.half + more)
                }));
                others.extend(street.cars.iter().filter(|o| near(o.at)).map(|o| plan(o.at, o.forward, o.half)));
                let step = trip.step(dt, !seated || limp || now < a.pause, &others, |trip| trip.gap(place, street, things, me));
                blinker = trip.blinker();
                if trip.stood >= STOOD && trip.stood - dt < STOOD {
                    told.push(format!("a car stands for {STOOD:.0} s on its way at the car park at {:.0}: {trip}", place.mouth()));
                }
                let ((at, forward), on_road, speed) = (trip.pose(), trip.on_road(), trip.speed);
                let scared = std::mem::take(&mut a.runs);
                if leave.is_some() {
                    *motion = Motion::Free;
                } else if scared || step == Step::Stuck {
                    *motion = Motion::Free;
                    // In the street it does not stay; on the car park its driver gets out and walks.
                    if on_road {
                        a.state = State::Back(if scared { Pilot::hasty() } else { Pilot::default() });
                    } else {
                        leave = Some("walks from the car park");
                    }
                } else if step == Step::Parked {
                    info!("{now:.1} a car has parked at {at:.0}");
                    (a.state, *motion) = (State::Stands { since: now }, Motion::Still);
                    if let Some(d) = a.driver.take() {
                        act(&mut people, Some(d), Act::Move);
                        out.get_out.write(GetOut { who: d, dive: false });
                        out.release.write(Release { entity: d, to: PEOPLE });
                    }
                } else if step == Step::Joins {
                    info!("{now:.1} a car has come out of the car park at {:.0}", place.mouth());
                    a.state = match street.put(a.model, at, forward, speed) {
                        Some(id) => State::Lane(id),
                        None => {
                            *motion = Motion::Free;
                            State::Back(Pilot::default())
                        }
                    };
                }
                if leave.is_some() || !matches!(a.state, State::Lot) {
                    a.trip = None;
                }
            }
            State::Fled { since, calm, end } => {
                blinker = 2;
                if std::mem::take(&mut a.runs) || *on_foot && to_player < DARES {
                    *calm = now;
                }
                let walks = a.driver.and_then(|d| people.get_mut(d).ok()).and_then(|p| Some((flat(p.0.at), p.0.at.y, p.2?)));
                if a.driver.is_none() {
                    leave = Some("is dead or gone");
                } else if now - *since > STAYS_AWAY {
                    leave = Some("does not dare to come back");
                } else if vehicle.on_fire {
                    leave = Some("flees the fire");
                } else if seated {
                    // Did not get out after all.
                    if now - *calm > QUIET {
                        a.state = State::GetsIn { since: now };
                    }
                } else if let Some((at, y, mut walk)) = walks {
                    let side = right_of(ahead(body.yaw));
                    let off = (at - flat(body.at)).dot(side) - body.half.x;
                    let (to, speed) = if now - *calm > QUIET {
                        // Either door will do.
                        (flat(body.at) + side * (body.half.x + 0.7), 2.2)
                    } else if off > 8.0 || off > 1.0 && y > 0.1 {
                        // Far enough, or on the pavement.
                        (at, 0.0)
                    } else {
                        (flat(body.at) + side * 12.0 + ahead(body.yaw) * *end * 4.0, 3.6)
                    };
                    let there = speed > 0.0 && at.distance(to) < 0.8;
                    let way = if speed > 0.0 && !there { round_it(body, at, to, *end) } else { Vec2::ZERO };
                    *walk = Walk { way, speed: if there { 0.0 } else { speed }, ..Walk::default() };
                    if there {
                        a.state = State::GetsIn { since: now };
                    }
                }
            }
            State::Left { since } => {
                blinker = if a.wear.wreck() { 2 } else { 0 };
                if vehicle.seats[0].is_some_and(|d| people.get(d).is_ok_and(|p| !p.4)) {
                    // Somebody drives it now; the pedals are theirs.
                    *since = now;
                    continue;
                }
                if vehicle.keeper == Keeper::Civilian {
                    // Whoever took it is gone again, and its own driver does not come back.
                    vehicle.keeper = Keeper::Nobody;
                    tell_empty(street, now, &vehicle.model, flat(body.at), "whoever took it from its driver", "is gone again");
                }
                if vehicle.keeper == Keeper::Player {
                    // The player's own by now: after a jump out it rolls on, and core stops it.
                    pedals = None;
                }
            }
        }
        if let Some(why) = leave {
            let who = if a.thief.is_some() { "a thief" } else { "its driver" };
            tell_empty(street, now, &vehicle.model, flat(body.at), who, why);
            let sound = !a.wear.wreck() && vehicle.shape >= 0.25 && !vehicle.on_fire;
            if afraid && sound && a.thief.is_none() && a.driver.is_some() && a.fled < RETURNS {
                // It is anybody's until they are back at the wheel.
                act(&mut people, a.driver, Act::Move);
                if let Some(who) = a.driver.filter(|_| seated) {
                    out.get_out.write(GetOut { who, dive: false });
                }
                let behind = player.is_none_or(|p| (flat(p) - flat(body.at)).dot(ahead(body.yaw)) < 0.0);
                (a.fright, a.runs, a.fled) = (None, false, a.fled + 1);
                a.state = State::Fled { since: now, calm: now, end: if behind { 1.0 } else { -1.0 } };
                vehicle.keeper = Keeper::Nobody;
                continue;
            }
            if a.thief.take().is_some_and(|g| g.stopped_by_player()) {
                saved.push((body.at, vehicle.shape));
            }
            if let Some(d) = a.driver.take() {
                act(&mut people, Some(d), Act::Move);
                out.get_out.write(GetOut { who: d, dive: false });
                out.release.write(Release { entity: d, to: PEOPLE });
            }
            (a.fright, a.runs) = (None, false);
            a.state = State::Left { since: now };
            vehicle.keeper = Keeper::Nobody;
        }
        if !matches!(a.state, State::Lane(_) | State::Lot)
            && let Some(pedals) = &mut pedals
        {
            **pedals = Pedals { drive: controls.drive, steer: controls.steer, handbrake: controls.handbrake };
        }
        if a.thief.as_ref().is_some_and(Getaway::fresh) {
            // The alarm of the car has its lamps and horn for the first moments.
            continue;
        }
        if stopped {
            blinker = HAZARDS;
        }
        let horn = now < a.horn_until;
        let lights = dark && !matches!(a.state, State::Left { .. } | State::Stands { .. });
        if vehicle.blinker != blinker || vehicle.horn != horn || vehicle.lights != lights {
            (vehicle.blinker, vehicle.horn, vehicle.lights) = (blinker, horn, lights);
        }
    }
    for line in told {
        info!("{now:.1} {line}");
        t.jams.1 += 1;
        if t.jams.0.len() < TELLS {
            t.jams.0.push(format!("{now:.0} s: {line}"));
        }
    }
    for (_, shape) in t.saved.drain(..).filter(|s| player.is_some_and(|p| p.distance(s.0) < THANKS)) {
        let (text, amount) = thanks(shape);
        out.say.write(Say { who: "Car owner".into(), text: text.into(), seconds: 4.0, kind: Spoken::Street });
        if amount > 0 {
            out.pay.write(Pay { amount, why: "Reward".into() });
        }
    }
    if let Some(blips) = &mut out.blips
        && (runs_at.is_some() || blips.0.contains_key(THIEF))
    {
        match runs_at {
            Some(at) => _ = blips.0.insert(THIEF.into(), Blip { at, icon: BlipIcon::Enemy, far: false }),
            None => _ = blips.0.remove(THIEF),
        }
    }
    t.taking += began.elapsed();
}

/// Now and then somebody who comes past a car park means to turn into it.
fn turn_in(t: &mut Traffic, now: f64, cars: &Query<CarParts, With<Vehicle>>, town: &Town) {
    if t.lots.is_empty() || now < t.park_at {
        return;
    }
    t.park_at = now + 0.5;
    let stand = t.autos.iter().filter(|a| matches!(a.state, State::Stands { .. })).count();
    let Traffic { street, autos, lots, lot_dice, things, turns, .. } = t;
    if stand >= STAND || autos.iter().any(|a| a.parks.is_some() || matches!(a.state, State::Lot)) {
        return;
    }
    for a in autos.iter_mut() {
        let calm = a.idles && a.fright.is_none() && a.thief.is_none() && a.driver.is_some();
        let (State::Lane(id), Some(size), true) = (a.state, lot::fits(a.model), calm) else { continue };
        let Some(c) = street.car(id) else { continue };
        let Some(n) = lots.iter().position(|p| p.comes(c.edge, c.s)) else {
            a.passed = None;
            continue;
        };
        if a.passed.replace(n) == Some(n) {
            continue;
        }
        *turns.entry(CAME_PAST).or_default() += 1;
        if lot_dice.unit() > TURN_IN {
            continue;
        }
        let alone = |v: &Vehicle| v.keeper == Keeper::Civilian && v.seats[0] == a.driver && v.seats[1..].iter().all(Option::is_none);
        if !cars.get(a.car).is_ok_and(|c| alone(c.1)) {
            *turns.entry("was not alone in the car").or_default() += 1;
            continue;
        }
        *turns.entry(WANTED).or_default() += 1;
        let (place, standing) = (&lots[n], standing(things, lots[n].mouth()));
        let bay = place.choose(size, false, lot_dice.roll(), &town.solids, &standing).ok_or("no free bay");
        match bay.and_then(|bay| Parks::new(street, id, n, place, bay, size)) {
            Ok(parks) => a.parks = Some(parks),
            Err(why) => *turns.entry(why).or_default() += 1,
        }
        // One look at a car park at a time is enough.
        return;
    }
}
/// What stands about there and is no person.
fn standing(things: &[Thing], at: Vec2) -> Vec<oc_city::collide::Plan> {
    let stands = |t: &&Thing| !matches!(t.kind, Kind::Walker | Kind::Player) && !t.light && t.at.distance_squared(at) < 60.0 * 60.0;
    things.iter().filter(stands).map(|t| (t.at, right_of(t.forward), t.forward, t.half)).collect()
}
/// Somebody drives out of a bay that nobody sees: the car park, the model and the way.
fn come_out(t: &mut Traffic, near: Vec2, hidden: &dyn Fn(Vec2) -> bool, town: &Town) -> Option<(usize, usize, Trip)> {
    let Traffic { street, lots, lot_dice, things, .. } = t;
    let quiet = |p: &Place| {
        let queue = street.cars.iter().any(|c| c.edge == p.lane && c.speed < 1.0);
        (LOTS.0..LOTS.1 - 20.0).contains(&p.mouth().distance(near)) && !queue && !street.knows(p.mouth())
    };
    let open: Vec<usize> = (0..lots.len()).filter(|&n| quiet(&lots[n])).collect();
    let n = *open.get(lot_dice.below(open.len()))?;
    let district = &street.graph.edges[lots[n].lane].district;
    let (model, size) = (0..4).find_map(|_| {
        let model = fleet::pick(district, false, lot_dice.unit());
        Some((model, lot::fits(model)?))
    })?;
    let bay = lots[n].choose(size, true, lot_dice.roll(), &town.solids, &standing(things, lots[n].mouth()))?;
    let at = lots[n].bay(bay);
    let unseen = at.distance(near) > LOTS.0 && hidden(at);
    unseen.then(|| lots[n].leave(bay, size)).flatten().map(|trip| (n, model, trip))
}

fn act(people: &mut Query<PersonParts, (With<Person>, Without<Vehicle>)>, who: Option<Entity>, want: Act) {
    if let Some(who) = who
        && let Ok((_, Some(mut act), ..)) = people.get_mut(who)
        && *act != want
    {
        *act = want;
    }
}

/// We no longer know this car. Returns its driver.
fn forget(t: &mut Traffic, car: Entity) -> Option<Auto> {
    let i = t.autos.iter().position(|a| a.car == car)?;
    let auto = t.autos.swap_remove(i);
    if let State::Lane(id) = auto.state {
        t.street.take(id);
    }
    Some(auto)
}
fn remove(t: &mut Traffic, commands: &mut Commands, car: Entity) {
    if let Some(auto) = forget(t, car) {
        for e in [Some(auto.car), auto.driver].into_iter().flatten() {
            commands.entity(e).try_despawn();
        }
    }
}

/// How far round a player the traffic is counted as theirs, for the share of a group.
const SURROUNDINGS: f32 = 130.0;

/// Brings cars into the streets round the player where nobody looks, and takes the far ones away.
fn fill(
    mut commands: Commands,
    mut traffic: ResMut<Traffic>,
    clock: Res<Clock>,
    town: Res<Town>,
    (view, plenty, turf, together): (Option<Res<View>>, Option<Res<Plenty>>, Option<Res<Turf>>, Option<Res<PlayGroup>>),
    bodies: Query<(&Body, &Vehicle)>,
    owners: Query<&Owner>,
    all: Query<(Entity, &Body, &Vehicle)>,
    mut make_car: MessageWriter<MakeCar>,
    mut make_person: MessageWriter<MakePerson>,
) {
    let t = &mut *traffic;
    let Some(player) = t.player else { return };
    if clock.dt <= 0.0 || clock.seconds < t.fill_at {
        return;
    }
    t.fill_at = clock.seconds + 0.75;
    let began = Instant::now();
    let near = flat(player);
    let group = PlayGroup::grouped(together.as_deref());
    let mates: &[Vec3] = group.map_or(&[], |g| &g.mates);
    let follows = group.is_some_and(|g| g.follows);
    // What might be in a mate's picture with nothing solid between.
    let mate_sees = |p: Vec2| {
        PlayGroup::watchers(group, p).any(|eye| {
            let ray = Vec3::new(p.x, 1.2, p.y) - eye;
            town.solids.sweep(eye, ray.normalize_or_zero(), ray.length(), 0.1) >= ray.length() - 4.0
        })
    };
    // From the nearest of the group.
    let away = |p: Vec2| PlayGroup::away(group, near, p);
    let hidden = |p: Vec2| {
        if mate_sees(p) {
            return false;
        }
        let far = p.distance(near);
        let Some(view) = &view else { return far > 28.0 };
        let eye = flat(view.eye);
        let to = p - eye;
        let look = flat(view.forward).normalize_or_zero();
        // Behind the camera, too far to tell, or behind a house.
        if far > 240.0 || (far > 28.0 && to.normalize_or_zero().dot(look) < 0.55) {
            return true;
        }
        let ray = Vec3::new(p.x, 1.2, p.y) - view.eye;
        far > 28.0 && town.solids.sweep(view.eye, ray.normalize_or_zero(), ray.length(), 0.1) < ray.length() - 4.0
    };
    // What a friend is near they see, whatever this camera does: it goes only when it is far from them too.
    let friend = |p: Vec2, reach: f32| Turf::friend_within(turf.as_deref(), p, reach);
    for id in t.street.surplus(near, &hidden) {
        if t.street.car(id).is_some_and(|c| friend(c.at, FAR)) {
            continue;
        }
        if let Some(car) = t.autos.iter().find(|a| matches!(a.state, State::Lane(l) if l == id)).map(|a| a.car) {
            remove(t, &mut commands, car);
        } else {
            t.street.take(id);
        }
    }
    // Cars nobody will drive again go when nobody looks: after a while, and sooner when there are many.
    let left = |a: &&Auto| matches!(a.state, State::Left { .. });
    let mut spare = t.autos.iter().filter(left).count().saturating_sub(MAX_LEFT);
    let mut towed = vec![];
    // Where the cap needs one gone, one that no friend is near goes first.
    let mut order: Vec<&Auto> = t.autos.iter().collect();
    order.sort_by_cached_key(|a| bodies.get(a.car).is_ok_and(|(b, _)| friend(flat(b.at), LEFT_GOES)));
    for a in order {
        let Ok((body, vehicle)) = bodies.get(a.car) else { continue };
        let since = match a.state {
            State::Left { since } => since,
            // Its driver has looked for a way back to a lane for long.
            State::Back(_) if a.lost > 0 && a.thief.is_none() && vehicle.seats[1..].iter().all(Option::is_none) => f64::NEG_INFINITY,
            _ => continue,
        };
        let (stood, at) = (clock.seconds - since, flat(body.at));
        let far = away(at);
        if vehicle.keeper == Keeper::Player {
            // The player stole it and may come back for it. Those in a garage are no longer ours.
            if stood > 120.0 && far > TOWED && !friend(at, TOWED) {
                towed.push((a.car, vehicle.seats[0]));
            }
            continue;
        }
        // One in a lane is in the way of others.
        let in_lane = vehicle.seats[0].is_none() && t.street.graph.nearest(at, None, IN_LANE).is_some();
        let long = if in_lane { GOES.0 } else { GOES.1 };
        let old = stood > long && (far > LEFT_GOES || (far > 30.0 && hidden(at))) && !friend(at, LEFT_GOES);
        if old || (spare > 0 && stood > 1.0 && far > 60.0 && hidden(at)) {
            spare = spare.saturating_sub(1);
            towed.push((a.car, vehicle.seats[0]));
        }
    }
    for (car, dead) in towed {
        if let Some(dead) = dead {
            commands.entity(dead).try_despawn();
        }
        remove(t, &mut commands, car);
    }
    // So do those on the car parks.
    let mut gone = vec![];
    for a in &t.autos {
        let (Ok((body, _)), State::Stands { .. } | State::Lot) = (bodies.get(a.car), a.state) else { continue };
        let stood = matches!(a.state, State::Stands { since } if clock.seconds - since > STANDS);
        let (at, far) = (flat(body.at), away(flat(body.at)));
        if (far > LOTS.1 || stood && far > LOTS.0 && hidden(at)) && !friend(at, LOTS.1) {
            gone.push(a.car);
        }
    }
    for car in gone {
        remove(t, &mut commands, car);
    }
    let plenty = plenty.as_deref().copied().unwrap_or_default();
    // Over a group the usual number is counted over all that it sees.
    let limit = (plenty.of(CARS) as f32 * spread(near, mates, SURROUNDINGS)).round() as usize;
    t.street.cycles = plenty.of(CYCLISTS);
    let mut away_from_lanes = t.autos.iter().filter(|a| !matches!(a.state, State::Lane(_) | State::Left { .. })).count();
    // The quality was lowered: a few at a time go, and never one that the player sees, sits in or has had.
    // Only the master says that there are too many. Near and far are counted each for themselves.
    let (by, beyond) = t.street.cars.iter().fold((0, 0), |(by, beyond), c| match away(c.at) <= NEARBY {
        true => (by + 1, beyond),
        false => (by, beyond + 1),
    });
    let over = |have: usize, limit: usize| if follows { 0 } else { have.saturating_sub(limit).min(2) };
    let spare = over(by + away_from_lanes, limit);
    let far_limit = (limit as f32 * AFAR_SHARE).round() as usize;
    let may_go = |c: &crate::street::Car| {
        let auto = t.autos.iter().find(|a| a.thief.is_none() && matches!(a.state, State::Lane(l) if l == c.id));
        let car = auto.and_then(|a| bodies.get(a.car).ok());
        car.is_some_and(|(_, v)| v.keeper != Keeper::Player && v.seats.iter().skip(1).all(Option::is_none))
            && !friend(c.at, FAR)
            && view.as_deref().is_none_or(|v| unseen(v, &town.solids, c.at))
    };
    let mut thinned = t.street.thin(near, (0.0, NEARBY), spare, &may_go);
    thinned.extend(t.street.thin(near, (NEARBY, f32::MAX), over(beyond, far_limit), &may_go));
    for id in thinned {
        if let Some(car) = t.autos.iter().find(|a| matches!(a.state, State::Lane(l) if l == id)).map(|a| a.car) {
            remove(t, &mut commands, car);
        }
    }
    // A friend who stands nearer fills that part of the street, or the master of the group fills all of it.
    if follows {
        t.taking += began.elapsed();
        return;
    }
    let unfilled = |p: Vec2| hidden(p) && PlayGroup::fills_flat(together.as_deref(), turf.as_deref(), p);
    // The traffic of mates, seen here as puppets.
    let theirs: Vec<Vec2> = (all.iter())
        .filter(|(e, _, v)| {
            !mates.is_empty() && v.keeper == Keeper::Civilian && v.seats[0].is_some() && owners.get(*e).is_ok_and(|o| o.0 == "net")
        })
        .map(|(_, b, _)| flat(b.at))
        .filter(|&p| away(p) <= FAR)
        .collect();
    let (theirs, theirs_afar): (Vec<Vec2>, Vec<Vec2>) = theirs.into_iter().partition(|&p| away(p) <= NEARBY);
    // One of those that are missing may come out of a car park.
    let busy = t.autos.iter().any(|a| a.parks.is_some() || matches!(a.state, State::Lot));
    if !t.lots.is_empty() && !busy && clock.seconds >= t.out_at && by + away_from_lanes < limit {
        t.out_at = clock.seconds + 3.0;
        if let Some((lot, model, trip)) = come_out(t, near, &unfilled, &town) {
            t.out_at = clock.seconds + f64::from(t.lot_dice.between(COMES_OUT.0, COMES_OUT.1));
            let paint = fleet::paint(model, t.lot_dice.below(PAINTS.len()));
            let new = make(&mut commands, &town, (&mut make_car, &mut make_person), model, paint, t.lot_dice.roll(), trip.pose(), 0.0);
            t.autos.push(Auto { y: new.2, idles: true, lot, trip: Some(trip), ..auto(new.0, Some(new.1), model, State::Lot) });
            away_from_lanes += 1;
        }
    }
    // At once after the start or a jump across the city, then a few at a time.
    let most = if t.street.cars.len() < 4 { limit } else { 3 };
    let centres: Vec<Vec2> = std::iter::once(near).chain(mates.iter().map(|&m| flat(m))).collect();
    let want = limit.saturating_sub(away_from_lanes + theirs.len());
    let mut new = t.street.populate_round(&centres, &theirs, want, most, &unfilled);
    new.extend(t.street.populate_afar(&centres, far_limit.saturating_sub(theirs_afar.len()), most, &unfilled));
    for id in new {
        let Some(c) = t.street.car(id) else { continue };
        let (model, pose) = (c.model, (c.at, c.forward));
        let paint = fleet::paint(model, t.dice.below(PAINTS.len()));
        let (car, driver, y) = make(&mut commands, &town, (&mut make_car, &mut make_person), model, paint, t.dice.roll(), pose, c.y);
        t.autos.push(Auto { y, idles: true, ..auto(car, Some(driver), model, State::Lane(id)) });
    }
    t.taking += began.elapsed();
}

/// A new car there with its driver, who still has to take the seat, and how high it stands.
fn make(
    commands: &mut Commands,
    town: &Town,
    (make_car, make_person): (&mut MessageWriter<MakeCar>, &mut MessageWriter<MakePerson>),
    model: usize,
    paint: u32,
    seed: u32,
    (at, forward): (Vec2, Vec2),
    road: f32,
) -> (Entity, Entity, f32) {
    let (car, driver) = (commands.spawn_empty().id(), commands.spawn_empty().id());
    let y = road_floor(road, town.solids.ground(at, 1.0, 0.2));
    let (at, yaw) = (Vec3::new(at.x, y, at.y), forward.x.atan2(forward.y));
    make_car.write(MakeCar {
        entity: car,
        owner: TRAFFIC,
        model: MODELS[model].id.into(),
        paint,
        keeper: Keeper::Civilian,
        at,
        yaw,
        motion: Motion::Guided,
    });
    make_person.write(MakePerson { entity: driver, owner: TRAFFIC, role: Role::Civilian, seed, at, yaw });
    (car, driver, y)
}

/// Nothing of a car there is in the picture: it is well outside of it, or all behind something solid.
fn unseen(view: &View, solids: &oc_city::collide::World, at: Vec2) -> bool {
    let to = Vec3::new(at.x, 1.5, at.y) - view.eye;
    if to.normalize_or_zero().dot(view.forward) < 0.35 {
        return true;
    }
    let aside = Vec3::new(-to.z, 0.0, to.x).normalize_or_zero() * 2.5;
    [Vec3::ZERO, aside, -aside].into_iter().all(|p| {
        let ray = to + p;
        solids.sweep(view.eye, ray.normalize_or_zero(), ray.length(), 0.0) < ray.length() - 4.0
    })
}

fn auto(car: Entity, driver: Option<Entity>, model: usize, state: State) -> Auto {
    Auto {
        car,
        driver,
        model,
        state,
        fright: None,
        wear: Wear::default(),
        hit: (0.0, false),
        made: false,
        asked: 0.0,
        alone: 0.0,
        robbed: 0.0,
        look_at: 0.0,
        runs: false,
        fled: 0,
        lost: 0,
        stands: 0.0,
        horn_until: 0.0,
        y: 0.0,
        thief: None,
        idles: false,
        passed: None,
        parks: None,
        lot: 0,
        trip: None,
        pause: 0.0,
        hazards_until: f64::NEG_INFINITY,
        hazards_out: false,
    }
}

/// Writes where the guided cars are.
fn place(
    mut traffic: ResMut<Traffic>,
    clock: Res<Clock>,
    town: Res<Town>,
    mut cars: Query<(&mut Body, &Motion, Option<&mut Pitch>), With<Vehicle>>,
) {
    if clock.dt <= 0.0 {
        return;
    }
    let began = Instant::now();
    let Traffic { street, autos, taking, .. } = &mut *traffic;
    for a in autos {
        if let State::Stands { since } = a.state {
            // It has just come to a stop.
            if since == clock.seconds
                && let Ok((mut body, _, _)) = cars.get_mut(a.car)
            {
                body.velocity = Vec3::ZERO;
            }
            continue;
        }
        if let (State::Lot, Some(trip)) = (a.state, &a.trip) {
            let ((at, forward), velocity) = (trip.pose(), trip.velocity());
            if let Ok((mut body, Motion::Guided, _)) = cars.get_mut(a.car) {
                // It climbs the kerb with one axle after the other.
                let axle = |by: f32| town.solids.ground(at + forward * by, a.y + 0.6, 0.2);
                let up = (axle(1.3) + axle(-1.3)) / 2.0 - a.y;
                a.y += up.clamp(-0.4 * clock.dt, 0.4 * clock.dt);
                body.at = Vec3::new(at.x, a.y, at.y);
                body.yaw = forward.x.atan2(forward.y);
                body.velocity = Vec3::new(velocity.x, 0.0, velocity.y);
            }
            continue;
        }
        let State::Lane(id) = a.state else { continue };
        if let (Some(c), Ok((mut body, Motion::Guided, pitch))) = (street.car(id), cars.get_mut(a.car)) {
            if let Some(mut pitch) = pitch {
                pitch.0 = c.pitch;
            }
            a.y = road_floor(c.y, town.solids.ground(c.at, a.y + 0.6, 0.2));
            body.at = Vec3::new(c.at.x, a.y, c.at.y);
            body.yaw = c.forward.x.atan2(c.forward.y);
            let (sin, cos) = c.pitch.sin_cos();
            body.velocity = Vec3::new(c.forward.x * cos, sin, c.forward.y * cos) * c.speed;
        }
    }
    *taking += began.elapsed();
}

/// Marks the cars that are in no state to change hands.
fn crossing(traffic: Res<Traffic>, marked: Query<(), With<Crossing>>, mut commands: Commands) {
    for a in &traffic.autos {
        let want = matches!(a.state, State::Lane(id) if !traffic.street.settled(id));
        if want != marked.contains(a.car) {
            match (want, commands.get_entity(a.car)) {
                (true, Ok(mut car)) => {
                    car.insert(Crossing);
                }
                (false, Ok(mut car)) => {
                    car.remove::<Crossing>();
                }
                _ => {}
            }
        }
    }
}

/// The height a car stands at: on a road at ground level, the ground as it always was; on a raised road (a slope or a
/// bridge) the road's own height, or the top of what lies under the car when that is higher.
fn road_floor(road: f32, ground: f32) -> f32 {
    if road == 0.0 { ground } else { road.max(ground) }
}

/// Shots, horns, thefts and cars that change hands.
fn hear(
    mut traffic: ResMut<Traffic>,
    clock: Res<Clock>,
    vehicles: Query<(&Vehicle, &Body)>,
    seated: Query<&Seated>,
    (folk, players): (Query<&Person>, Query<(), With<Player>>),
    (mut alarms, mut fired, mut say): (MessageReader<Alarm>, MessageReader<Fired>, MessageWriter<Say>),
    mut got_in: MessageReader<GotIn>,
    mut asked: MessageReader<WaitThere>,
    mut releases: ParamSet<(MessageReader<Release>, MessageWriter<Release>)>,
) {
    let began = Instant::now();
    let t = &mut *traffic;
    let now = clock.seconds;
    // A car asked to wait with its hazards on is still its driver's when the driver gets out: the stop is in force before the
    // leaving is heard, whichever of the two was sent first in this frame.
    for w in asked.read().filter(|w| w.hazards) {
        if let Some(a) = t.autos.iter_mut().find(|a| a.car == w.car && a.fright.is_none()) {
            a.hazards_until = now + f64::from(w.seconds);
            a.hazards_out = false;
        }
    }
    let heard: Vec<Release> = releases.p0().read().copied().collect();
    let mut release = releases.p1();
    for r in heard {
        if r.to == TRAFFIC {
            // A car handed to us: its driver takes it to a lane.
            let Ok((v, body)) = vehicles.get(r.entity) else { continue };
            let Some(driver) = v.seats[0] else { continue };
            let thief = folk.get(driver).is_ok_and(|p| p.role == Role::Criminal).then(|| Getaway::new(flat(body.at)));
            let pilot = if thief.is_some() { Pilot::hasty() } else { Pilot::default() };
            let new = Auto { thief, y: body.at.y, ..auto(r.entity, Some(driver), fleet::find(&v.model), State::Back(pilot)) };
            match t.autos.iter().position(|a| a.car == r.entity) {
                None => t.autos.push(new),
                // One of ours, with a thief in it now.
                Some(i) if thief.is_some() && t.autos[i].driver != Some(driver) => {
                    let old = std::mem::replace(&mut t.autos[i], new);
                    t.autos[i].wear = old.wear;
                    if let State::Lane(id) = old.state {
                        t.street.take(id);
                    }
                    if let Some(driver) = old.driver {
                        release.write(Release { entity: driver, to: PEOPLE });
                    }
                }
                Some(_) => {}
            }
            continue;
        }
        // A driver who gets out of a car that waits for them on the road (with its hazards on) is still its driver.
        if let Some(a) = t.autos.iter_mut().find(|a| a.driver == Some(r.entity) && now >= a.hazards_until) {
            a.driver = None;
        }
        if let Some(a) = forget(t, r.entity)
            && let Some(driver) = a.driver
        {
            // One who still sits in it goes with the car; one who was pulled out runs.
            let to = if seated.get(driver).is_ok_and(|s| s.car == a.car) { r.to } else { PEOPLE };
            release.write(Release { entity: driver, to });
        }
    }
    for g in got_in.read().filter(|g| g.seat == 0) {
        let Some(i) = t.autos.iter().position(|a| a.car == g.car && a.driver != Some(g.who)) else { continue };
        if let State::Lane(id) = t.autos[i].state {
            t.street.take(id);
        }
        let a = &mut t.autos[i];
        (a.state, a.fright, a.trip) = (State::Left { since: now }, None, None);
        if a.thief.take().is_some()
            && players.contains(g.who)
            && let Ok((v, body)) = vehicles.get(g.car)
        {
            t.saved.push((body.at, v.shape));
        }
        if let Some(driver) = a.driver.take() {
            release.write(Release { entity: driver, to: PEOPLE });
        }
    }
    let centre = t.player.map(flat).unwrap_or_default();
    let mut danger = |at: Vec3, size: Size| {
        if flat(at).distance_squared(centre) < 300.0 * 300.0 {
            t.street.danger(flat(at), size);
        }
    };
    for shot in fired.read() {
        // Where it lands is no better, unless it goes into the sky.
        if shot.to.y < 6.0 && flat(shot.to).distance_squared(flat(shot.from)) > 20.0 * 20.0 {
            danger(shot.to, IMPACT);
        }
    }
    let heard: Vec<Alarm> = alarms.read().copied().collect();
    for alarm in &heard {
        match alarm.kind {
            // One in the air shoots somewhere else.
            AlarmKind::Gunshot if alarm.at.y < 30.0 => danger(alarm.at, (SHOT.0.min(alarm.reach), SHOT.1, SHOT.2)),
            AlarmKind::Blast => danger(alarm.at, BLAST),
            AlarmKind::WeaponDrawn if alarm.reach >= SHOUTED => danger(alarm.at, SOLDIERS),
            _ => {}
        }
    }
    for alarm in heard {
        // The player holds a gun on a thief.
        if matches!(alarm.kind, AlarmKind::Gunshot | AlarmKind::WeaponDrawn) && alarm.by.is_some_and(|by| players.contains(by)) {
            for a in t.autos.iter_mut() {
                if let Some(g) = &mut a.thief
                    && vehicles.get(a.car).is_ok_and(|v| v.1.at.distance(alarm.at) < HELD_UP)
                {
                    g.hinder();
                }
            }
        }
        let near = match alarm.kind {
            AlarmKind::Gunshot | AlarmKind::Blast => CLOSE,
            AlarmKind::WeaponDrawn => 7.0,
            AlarmKind::Horn => {
                if let Some(text) = alarm.by.and_then(|by| t.honked(&vehicles, by, now)) {
                    say.write(Say { who: "Driver".into(), text: text.into(), seconds: 2.5, kind: Spoken::Street });
                }
                continue;
            }
            _ => continue,
        };
        let from = flat(alarm.at);
        // Somebody on foot can walk up to a driver; shots from a car only scare.
        let on_foot = alarm.by.is_none_or(|by| seated.get(by).is_err()) && alarm.kind != AlarmKind::Blast;
        for i in 0..t.autos.len() {
            let State::Lane(id) = t.autos[i].state else {
                // A driver beside the car does not wait for the next shot, and one who ran stays away.
                let out = matches!(
                    t.autos[i].state,
                    State::Angry { .. } | State::Looks { .. } | State::GetsIn { .. } | State::Fled { .. } | State::Lot
                );
                if out && alarm.kind != AlarmKind::WeaponDrawn {
                    let at = vehicles.get(t.autos[i].car).map(|v| flat(v.1.at));
                    t.autos[i].runs |= at.is_ok_and(|at| at.distance(from) < RUNS);
                }
                continue;
            };
            let Some(at) = t.street.car(id).map(|c| c.at) else { continue };
            let far = at.distance(from);
            if t.autos[i].fright.is_some() || alarm.by == Some(t.autos[i].car) || t.autos[i].driver.is_none() {
                continue;
            }
            let active = t.autos.iter().filter(|a| a.fright.is_some()).count();
            if far < near && on_foot && active < ACTIVE {
                match at_gun(t.dice.unit()) {
                    Fright::FloorIt => t.street.flee(id, from, 12.0, 6.0),
                    fright => t.autos[i].fright = Some((fright, now)),
                }
            } else if alarm.kind != AlarmKind::WeaponDrawn && far < alarm.reach.min(60.0) {
                if !t.street.flees(id) {
                    t.autos[i].runs = far < RUNS;
                }
                t.street.flee(id, from, 12.0, 6.0);
            }
        }
    }
    t.taking += began.elapsed();
}

/// A crossing held by somebody (see [`SignalHold`]): the lights of its cluster keep to it, and nothing else in the traffic changes.
fn holds(mut traffic: ResMut<Traffic>, mut asked: MessageReader<SignalHold>) {
    let t = &mut *traffic;
    for h in asked.read() {
        t.street.lights.hold_near(h.at, HOLD_REACH, h.hold, h.seconds);
    }
}

/// The hazard lights of a car that waits with them on, as `Vehicle::blinker` counts them (both indicators).
const HAZARDS: i8 = 2;

/// A driver who was asked to wait does so.
fn waits(mut traffic: ResMut<Traffic>, clock: Res<Clock>, mut asked: MessageReader<WaitThere>) {
    let t = &mut *traffic;
    for w in asked.read() {
        let Some(a) = t.autos.iter_mut().find(|a| a.car == w.car && a.fright.is_none()) else { continue };
        if w.hazards {
            a.hazards_until = clock.seconds + f64::from(w.seconds);
            a.hazards_out = false;
        }
        match a.state {
            State::Lane(id) => t.street.halt(id, w.seconds),
            State::Lot => a.pause = clock.seconds + f64::from(w.seconds),
            _ => {}
        }
    }
}

/// Hits: how much they wear a car, and a light touch that only stops it for a moment.
fn crash(mut traffic: ResMut<Traffic>, clock: Res<Clock>, cars: Query<(&Motion, &Vehicle)>, mut crashes: MessageReader<Crash>) {
    let t = &mut *traffic;
    for c in crashes.read() {
        for (mine, other) in [(Some(c.car), c.other), (c.other, Some(c.car))] {
            let Some(a) = t.autos.iter_mut().find(|a| Some(a.car) == mine) else { continue };
            let by_player = other.is_some_and(|o| cars.get(o).is_ok_and(|v| v.1.keeper == Keeper::Player));
            // Two cars share a blow; a wall gives all of it back.
            a.wear.hit(if other.is_some() { c.speed * 0.6 } else { c.speed });
            if c.speed > a.hit.0 || by_player {
                a.hit = (c.speed.max(a.hit.0), by_player || a.hit.1);
            }
            if by_player && let Some(g) = &mut a.thief {
                g.hinder();
            }
            let guided = cars.get(a.car).is_ok_and(|m| *m.0 == Motion::Guided);
            if let State::Lane(id) = a.state
                && guided
                && c.speed > 1.0
            {
                t.street.halt(id, 1.5);
                a.horn_until = clock.seconds + 0.6;
            }
            if matches!(a.state, State::Lot) && guided && c.speed > 1.0 {
                (a.pause, a.horn_until) = (clock.seconds + 1.5, clock.seconds + 0.6);
            }
        }
    }
}

/// Whether the player at the wheel keeps to the rules of the road.
fn judge(
    (traffic, clock, town): (Res<Traffic>, Res<Clock>, Res<Town>),
    me: Query<&Seated, With<Player>>,
    cars: Query<(&Body, &Vehicle), OnRoad>,
    mut judge: Local<Judge>,
    mut told: MessageWriter<BrokeRule>,
) {
    if clock.dt <= 0.0 {
        return;
    }
    let car = me.single().ok().filter(|s| s.seat == 0).map(|s| s.car);
    // Nobody minds how a bicycle goes.
    let ridden = car.and_then(|c| Some((c, cars.get(c).ok().filter(|v| !v.1.pedalled())?.0)));
    let Some((car, body)) = ridden else {
        *judge = Judge::default();
        return;
    };
    let at = Vec2::new(body.at.x, body.at.z);
    let ground = town.solids.ground(at, body.at.y + 0.5, 0.0);
    if body.at.y - ground > 1.0 {
        // Over a ramp there are no lanes.
        *judge = Judge::default();
        return;
    }
    let velocity = Vec2::new(body.velocity.x, body.velocity.z);
    let raised = ground > KERB.0 && ground < KERB.1;
    let street = &traffic.street;
    if let Some(fault) = judge.step(&street.graph, &street.lights.shown, at, velocity, raised, clock.dt) {
        told.write(BrokeRule { car, fault });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_town;
    use std::{io::Write as _, sync::Arc};

    /// Nobody gets into a car.
    #[derive(Resource)]
    struct Locked;

    /// The parts of core this needs: makes what is asked for, and seats who asks.
    fn core(
        mut commands: Commands,
        mut cars: MessageReader<MakeCar>,
        mut people: MessageReader<MakePerson>,
        mut get_in: MessageReader<GetIn>,
        mut released: MessageReader<Release>,
        mut vehicles: Query<&mut Vehicle>,
        locked: Option<Res<Locked>>,
    ) {
        for m in cars.read() {
            let half = MODELS[fleet::find(&m.model)].half;
            let body = Body { at: m.at, yaw: m.yaw, half: Vec3::new(half.0, 0.7, half.1), ..Body::default() };
            let vehicle = Vehicle { model: m.model.clone(), keeper: m.keeper, shape: 1.0, ..Vehicle::default() };
            commands.entity(m.entity).insert((body, vehicle, m.motion, Pedals::default(), Owner(m.owner)));
        }
        for m in people.read() {
            let body = Body { at: m.at, yaw: m.yaw, half: Vec3::new(0.3, 0.9, 0.3), ..Body::default() };
            let person = Person { role: m.role, seed: m.seed };
            commands.entity(m.entity).insert((body, person, Act::Move, Walk::default(), Owner(m.owner)));
        }
        for r in released.read() {
            commands.entity(r.entity).try_insert(Owner(r.to));
        }
        for g in get_in.read().filter(|_| locked.is_none()) {
            if let Ok(mut v) = vehicles.get_mut(g.car) {
                v.seats[0] = Some(g.who);
                commands.entity(g.who).insert(Seated { car: g.car, seat: 0 });
            }
        }
    }

    /// Lets people get out, for those tests that need it.
    fn gets_out(mut commands: Commands, mut asked: MessageReader<GetOut>, mut vehicles: Query<&mut Vehicle>, seated: Query<&Seated>) {
        for g in asked.read() {
            let Ok(place) = seated.get(g.who) else { continue };
            if let Ok(mut v) = vehicles.get_mut(place.car) {
                v.seats[place.seat as usize] = None;
            }
            commands.entity(g.who).remove::<Seated>();
        }
    }

    fn game() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.configure_sets(Update, (Phase::Input, Phase::Think, Phase::Move, Phase::Contact, Phase::React, Phase::Show).chain());
        app.add_message::<MakeCar>().add_message::<MakePerson>().add_message::<GetIn>().add_message::<GetOut>();
        app.add_message::<Release>().add_message::<Alarm>().add_message::<Say>().add_message::<GotIn>();
        app.add_message::<Crash>().add_message::<Fired>().add_message::<Pay>();
        let city = oc_city::export::City { tiles: vec![], parking: vec![], spawn: [0.0; 3], spawn_yaw: 0.0 };
        app.insert_resource(Town {
            city: Arc::new(city),
            solids: Arc::new(oc_city::collide::World::from_boxes(vec![])),
            folder: "none".into(),
        });
        app.insert_resource(Traffic::new(test_town::grid(), &[], 3));
        app.insert_resource(Clock { dt: 0.05, hour: 22.0, ..Clock::default() });
        app.world_mut().spawn((
            Player,
            Person { role: Role::Player, seed: 0 },
            Body { at: Vec3::new(30.0, 0.16, 30.0), half: Vec3::new(0.3, 0.9, 0.3), ..Body::default() },
        ));
        app.add_plugins(TrafficPlugin).add_systems(Update, core.in_set(Phase::Contact));
        app
    }
    fn run(app: &mut App, seconds: f32) {
        for _ in 0..(seconds / 0.05) as usize {
            app.world_mut().resource_mut::<Clock>().seconds += 0.05;
            app.update();
        }
    }
    fn ours(app: &mut App) -> Vec<(Entity, Body, Motion, Vehicle)> {
        let mut q = app.world_mut().query::<(Entity, &Body, &Motion, &Vehicle, &Owner)>();
        let all = q.iter(app.world()).filter(|c| c.4.0 == TRAFFIC);
        all.map(|c| (c.0, *c.1, *c.2, c.3.clone())).collect()
    }

    /// A car asked to wait with its hazards on shows them for the whole wait, and puts them out when it is over.
    #[test]
    fn a_car_that_waits_with_hazards_shows_them_until_the_wait_is_over() {
        let mut app = game();
        run(&mut app, 8.0);
        let fast = |c: &(Entity, Body, Motion, Vehicle)| c.1.velocity.length() > 5.0;
        let far = |c: &(Entity, Body, Motion, Vehicle)| flat(c.1.at).distance(Vec2::splat(30.0));
        let near = ours(&mut app).into_iter().filter(fast).min_by(|a, b| far(a).total_cmp(&far(b)));
        let car = near.expect("one that drives").0;
        app.world_mut().write_message(WaitThere { car, seconds: 8.0, hazards: true });
        let blinker = |app: &App| app.world().get::<Vehicle>(car).unwrap().blinker;
        for _ in 0..12 {
            run(&mut app, 0.5);
            assert_eq!(blinker(&app), 2, "the hazards are on while the car waits");
        }
        run(&mut app, 4.0);
        assert_ne!(blinker(&app), 2, "the hazards go out once the wait is over");
    }

    /// A car in its lane with its driver at the wheel: the car, and the driver.
    fn lane_car_with_driver(app: &mut App) -> (Entity, Entity) {
        let t = app.world().resource::<Traffic>();
        let a = t.autos.iter().find(|a| matches!(a.state, State::Lane(_)) && a.driver.is_some()).expect("a car in a lane with its driver");
        (a.car, a.driver.unwrap())
    }

    /// What doors do when the driver gets out: the seat is empty and the car's motion is free.
    fn driver_gets_out(app: &mut App, car: Entity, driver: Entity) {
        app.world_mut().entity_mut(driver).remove::<Seated>();
        app.world_mut().get_mut::<Vehicle>(car).unwrap().seats[0] = None;
        *app.world_mut().get_mut::<Motion>(car).unwrap() = Motion::Free;
    }

    /// A driver who walks back for 40 s: the car waits for them with its hazards on the whole time, is never taken for a crash,
    /// and drives on with its hazards out once the driver is back at the wheel.
    #[test]
    fn a_driver_who_walks_back_after_forty_seconds_finds_the_car_waiting_with_hazards() {
        let mut app = game();
        run(&mut app, 8.0);
        let (car, driver) = lane_car_with_driver(&mut app);
        driver_gets_out(&mut app, car, driver);
        app.world_mut().write_message(WaitThere { car, seconds: 90.0, hazards: true });
        let blinker = |app: &App| app.world().get::<Vehicle>(car).unwrap().blinker;
        let state = |app: &App| app.world().resource::<Traffic>().autos.iter().find(|a| a.car == car).map(|a| a.state);
        for _ in 0..80 {
            run(&mut app, 0.5);
            assert_eq!(blinker(&app), 2, "the hazards are on while the driver is out");
            assert!(matches!(state(&app), Some(State::Lane(_))), "{:?}", state(&app));
        }
        app.world_mut().entity_mut(driver).insert(Seated { car, seat: 0 });
        app.world_mut().get_mut::<Vehicle>(car).unwrap().seats[0] = Some(driver);
        run(&mut app, 0.5);
        assert_ne!(blinker(&app), 2, "the hazards go out once the driver is back");
        assert!(matches!(state(&app), Some(State::Lane(_))), "the car is still in its lane: {:?}", state(&app));
        assert_eq!(*app.world().get::<Motion>(car).unwrap(), Motion::Guided, "and it is driven again");
        run(&mut app, 4.0);
        assert!(matches!(state(&app), Some(State::Lane(_))), "{:?}", state(&app));
    }

    /// A driver who never comes back: the wait ends at its ceiling, and the car is then an ordinary empty car, never a crash.
    /// Hacking asks for the wait and releases the driver in the same frame. Over 20 timings of that frame the car keeps its driver
    /// and stays in its lane: the leaving is never heard before the stop is.
    #[test]
    fn a_driver_released_in_the_frame_the_stop_is_asked_for_is_still_the_cars_driver() {
        for step in 0..20 {
            let mut app = game();
            run(&mut app, 8.0 + step as f32 * 0.05);
            let (car, driver) = lane_car_with_driver(&mut app);
            driver_gets_out(&mut app, car, driver);
            app.world_mut().write_message(WaitThere { car, seconds: 90.0, hazards: true });
            app.world_mut().write_message(Release { entity: driver, to: "walker" });
            run(&mut app, 0.5);
            let a = app.world().resource::<Traffic>().autos.iter().find(|a| a.car == car).expect("the car is still traffic's");
            assert_eq!(a.driver, Some(driver), "timing {step}: the driver is still the car's");
            assert!(matches!(a.state, State::Lane(_)), "timing {step}: {:?}", a.state);
        }
    }

    /// A driver who never comes back: the wait ends at its ceiling, and the car is then an ordinary empty car, never a crash.
    /// While the player can see it, it stays where it is.
    #[test]
    fn a_driver_who_never_comes_back_leaves_an_ordinary_empty_car_that_stays_while_seen() {
        let mut app = game();
        run(&mut app, 8.0);
        let (car, driver) = lane_car_with_driver(&mut app);
        driver_gets_out(&mut app, car, driver);
        let at = app.world().get::<Body>(car).unwrap().at;
        // The player looks straight at the car with nothing solid between: it is in sight at any distance.
        let eye = Vec3::new(30.0, 2.0, 30.0);
        app.insert_resource(View { eye, forward: Vec3::new(at.x - eye.x, 0.0, at.z - eye.z).normalize_or_zero() });
        app.world_mut().write_message(WaitThere { car, seconds: 90.0, hazards: true });
        let state = |app: &App| app.world().resource::<Traffic>().autos.iter().find(|a| a.car == car).map(|a| a.state);
        // The wait starts at about 8 s and its ceiling is 90 s: 170 steps of 0.5 s stay inside it.
        for step in 0..260 {
            run(&mut app, 0.5);
            if step < 170 {
                assert!(!matches!(state(&app), Some(State::Loose(_))), "never a crash while waiting: {:?}", state(&app));
            }
        }
        let driver_left = app.world().resource::<Traffic>().autos.iter().find(|a| a.car == car).map(|a| a.driver);
        assert_eq!(driver_left, Some(None), "the driver who never came back is let go, so the car is an ordinary empty car");
        assert!(!matches!(state(&app), Some(State::Lane(_))), "the car has left its lane: {:?}", state(&app));
        let now = app.world().get::<Body>(car).unwrap().at;
        assert!(now.distance(at) < 1.0, "a car the player can see stays where it is: {at:?} to {now:?}");
    }

    /// The same driver, out of the player's sight and more than 30 m away: the empty car in the lane is cleared.
    #[test]
    fn a_driver_who_never_comes_back_is_cleared_with_the_car_once_out_of_sight() {
        let mut app = game();
        run(&mut app, 8.0);
        let (car, driver) = lane_car_with_driver(&mut app);
        driver_gets_out(&mut app, car, driver);
        let at = app.world().get::<Body>(car).unwrap().at;
        assert!(flat(at).distance(Vec2::new(30.0, 30.0)) > 30.0, "the car is far from the player: {at:?}");
        app.world_mut().write_message(WaitThere { car, seconds: 90.0, hazards: true });
        let present = |app: &App| app.world().resource::<Traffic>().autos.iter().any(|a| a.car == car);
        for _ in 0..260 {
            run(&mut app, 0.5);
            if !present(&app) {
                break;
            }
        }
        assert!(!present(&app), "an empty car out of sight and far away is cleared");
    }

    #[test]
    fn a_driver_waits_when_asked_and_then_drives_on() {
        let mut app = game();
        run(&mut app, 8.0);
        let fast = |c: &(Entity, Body, Motion, Vehicle)| c.1.velocity.length() > 5.0;
        let far = |c: &(Entity, Body, Motion, Vehicle)| flat(c.1.at).distance(Vec2::splat(30.0));
        let near = ours(&mut app).into_iter().filter(fast).min_by(|a, b| far(a).total_cmp(&far(b)));
        let car = near.expect("one that drives").0;
        app.world_mut().write_message(WaitThere { car, seconds: 8.0, hazards: false });
        run(&mut app, 6.0);
        let speed = |app: &App| app.world().get::<Body>(car).unwrap().velocity.length();
        assert!(speed(&app) < 0.3, "{}", speed(&app));
        let mut top = 0.0f32;
        for _ in 0..40 {
            run(&mut app, 0.5);
            top = top.max(speed(&app));
        }
        assert!(top > 2.0, "{top}");
    }

    /// After a crash two of them stood side by side on the main road for twenty minutes.
    #[test]
    fn nobody_stands_off_the_lane_for_ever() {
        let mut app = game();
        run(&mut app, 8.0);
        let (car, _, _, vehicle) = ours(&mut app).remove(0);
        let driver = vehicle.seats[0].expect("somebody at the wheel");
        *app.world_mut().get_mut::<Act>(driver).unwrap() = Act::Limp;
        let mut t = app.world_mut().resource_mut::<Traffic>();
        let a = t.autos.iter_mut().find(|a| a.car == car).unwrap();
        let State::Lane(id) = std::mem::replace(&mut a.state, State::Loose(Rest::default())) else { panic!("not in a lane") };
        t.street.take(id);
        *app.world_mut().get_mut::<Motion>(car).unwrap() = Motion::Free;
        app.world_mut().get_mut::<Body>(car).unwrap().velocity = Vec3::ZERO;
        run(&mut app, STANDS_FOR - 10.0);
        let has = |app: &App| app.world().resource::<Traffic>().autos.iter().find(|a| a.car == car).map(|a| a.driver);
        assert_eq!(has(&app), Some(Some(driver)), "stunned, and not for long yet");
        run(&mut app, 20.0);
        let a = app.world().resource::<Traffic>().autos.iter().find(|a| a.car == car).map(|a| (a.state, a.stands, a.robbed));
        assert!(has(&app).flatten().is_none(), "still at the wheel: {a:?}");
    }

    #[test]
    fn a_stunned_driver_stops_and_drives_on_when_it_wears_off() {
        for shot in [false, true] {
            let mut app = game();
            run(&mut app, 8.0);
            let fast = |c: &(Entity, Body, Motion, Vehicle)| c.1.velocity.length() > 5.0;
            let far = |c: &(Entity, Body, Motion, Vehicle)| flat(c.1.at).distance(Vec2::splat(30.0));
            let near = ours(&mut app).into_iter().filter(fast).min_by(|a, b| far(a).total_cmp(&far(b))).expect("one that drives");
            let (car, driver) = (near.0, near.3.seats[0].expect("somebody at the wheel"));
            *app.world_mut().get_mut::<Act>(driver).unwrap() = Act::Limp;
            if shot {
                // Heard at the window: others would raise their hands, flee or leave the car.
                app.world_mut().write_message(Alarm { at: near.1.at, kind: AlarmKind::Gunshot, by: None, reach: 9.0 });
            }
            run(&mut app, 6.0);
            let speed = |app: &App| app.world().get::<Body>(car).unwrap().velocity.length();
            assert!(speed(&app) < 0.3, "{shot}: {}", speed(&app));
            let auto = app
                .world()
                .resource::<Traffic>()
                .autos
                .iter()
                .find(|a| a.car == car)
                .map(|a| (a.driver, matches!(a.state, State::Lane(_))));
            assert_eq!(auto, Some((Some(driver), true)), "{shot}: stays in the seat and the lane");
            assert_eq!(app.world().get::<Act>(driver), Some(&Act::Limp));
            if shot {
                continue;
            }
            *app.world_mut().get_mut::<Act>(driver).unwrap() = Act::Sit;
            let mut top = 0.0f32;
            for _ in 0..40 {
                run(&mut app, 0.5);
                top = top.max(speed(&app));
            }
            assert!(top > 2.0, "{top}");
        }
    }

    #[test]
    fn drivers_answer_the_horn_of_a_stranger_behind_them_but_not_each_other() {
        let mut app = game();
        run(&mut app, 8.0);
        let mut one = app.world_mut().query_filtered::<Entity, With<Player>>();
        let me = one.single(app.world()).unwrap();
        let vehicle = Vehicle { seats: [Some(me), None, None, None], shape: 1.0, ..Vehicle::default() };
        // High enough up not to be in anybody's way.
        let mine = app.world_mut().spawn((vehicle, Body { half: Vec3::new(1.0, 0.7, 2.0), ..Body::default() })).id();
        let mut answers = [0, 0];
        for round in 0..45 {
            let stranger = round >= 5;
            if answers[1] > 0 {
                break;
            }
            let far = |c: &(Entity, Body, Motion, Vehicle)| flat(c.1.at).distance(Vec2::splat(30.0));
            let cars = ours(&mut app);
            let near = cars.iter().min_by(|a, b| far(a).total_cmp(&far(b))).expect("a car");
            let way = Vec3::new(near.1.yaw.sin(), 0.0, near.1.yaw.cos());
            let at = near.1.at - way * 8.0;
            let mut body = app.world_mut().get_mut::<Body>(mine).unwrap();
            (body.at, body.yaw) = (at + Vec3::Y * 6.0, near.1.yaw);
            let by = if stranger { mine } else { cars[0].0 };
            app.world_mut().write_message(Alarm { at, kind: AlarmKind::Horn, by: Some(by), reach: 35.0 });
            for _ in 0..24 {
                run(&mut app, 0.051);
                let mut said = app.world_mut().resource_mut::<Messages<Say>>();
                answers[usize::from(stranger)] += said.drain().filter(|s| BACK.contains(&s.text.as_str())).count();
            }
        }
        assert!(answers[0] == 0 && answers[1] >= 1, "{answers:?}");
    }

    #[test]
    fn cars_come_with_drivers_and_drive_with_lights_at_night() {
        let mut app = game();
        run(&mut app, 8.0);
        let before = ours(&mut app);
        assert!(before.len() > 8, "{} cars", before.len());
        assert!(before.iter().all(|c| c.3.seats[0].is_some() && c.3.lights && c.2 == Motion::Guided));
        run(&mut app, 8.0);
        let after = ours(&mut app);
        let moved = before.iter().filter(|b| after.iter().any(|a| a.0 == b.0 && a.1.at.distance(b.1.at) > 5.0)).count();
        assert!(moved * 2 > before.len(), "{moved} of {} moved", before.len());
    }

    /// Near and far together, round one player.
    const ALL: usize = (CARS[1] as f32 * (1.0 + AFAR_SHARE)) as usize + 1;

    #[test]
    fn some_turn_into_a_car_park_and_others_come_out_within_the_same_number() {
        let mut app = game();
        let lot = oc_city::fill::Lot {
            kind: oc_city::fill::Kind::Cars,
            x: -60.0,
            z: 2.05 + 8.8 + 9.0,
            wide: 50.0,
            deep: 18.0,
            turn: 0,
            drive: 0.8,
        };
        let mut traffic = app.world_mut().resource_mut::<Traffic>();
        let place = Place::new(&lot, &traffic.street.graph).expect("a lane leads past it");
        traffic.lots = vec![place];
        // First only in, so that nothing but the dice decides how long it takes.
        traffic.out_at = f64::MAX;
        // From here the whole lane before the car park is within the reach of the traffic: a car needs its first 40 m to make up its
        // mind and slow down. And the mouth is far enough for others to come out.
        let mut me = app.world_mut().query_filtered::<&mut Body, With<Player>>();
        me.single_mut(app.world_mut()).unwrap().at = Vec3::new(-14.0, 0.16, 30.0);
        let within = |t: &Traffic| {
            assert!(t.autos.iter().filter(|a| !matches!(a.state, State::Left { .. })).count() <= ALL);
            assert!(t.autos.iter().filter(|a| matches!(a.state, State::Lot)).count() <= 1);
            let stands = || t.autos.iter().filter(|a| matches!(a.state, State::Stands { .. }));
            assert!(stands().count() <= STAND && stands().all(|a| a.driver.is_none()));
        };
        let (mut parked, mut seconds) = (vec![], 0.0);
        while parked.len() < 2 && seconds < 1000.0 {
            run(&mut app, 0.25);
            seconds += 0.25;
            let t = app.world().resource::<Traffic>();
            within(t);
            for a in t.autos.iter().filter(|a| matches!(a.state, State::Stands { .. })) {
                if !parked.contains(&a.car) {
                    parked.push(a.car);
                }
            }
        }
        // Told in any case, so that bad luck can be told from a fault.
        let turns = app.world().resource::<Traffic>().turns.clone();
        let told = format!("in {seconds} s {} parked; {turns:?}", parked.len());
        let _ = writeln!(std::io::stderr(), "traffic: at the car park: {told}");
        assert!(turns.contains_key(WANTED), "nobody ever wanted to turn in: {told}");
        assert!(turns.contains_key(TURNED), "whoever wanted to turn in gave up: {told}");
        assert!(parked.len() > 1, "{told}");
        // The player takes the one that has just parked: it is theirs from then on.
        let car = *parked.last().unwrap();
        let mut one = app.world_mut().query_filtered::<Entity, With<Player>>();
        let who = one.single(app.world()).unwrap();
        app.world_mut().write_message(GotIn { who, car, seat: 0, pulled_out: None });
        run(&mut app, 0.1);
        let mut traffic = app.world_mut().resource_mut::<Traffic>();
        assert!(traffic.autos.iter().any(|a| a.car == car && matches!(a.state, State::Left { .. })));
        // Then only out.
        (traffic.park_at, traffic.out_at) = (f64::MAX, 0.0);
        let (mut came, mut out) = (false, None);
        for _ in 0..1000 {
            run(&mut app, 0.25);
            let t = app.world().resource::<Traffic>();
            within(t);
            let lane = |car: Entity| t.autos.iter().any(|a| a.car == car && matches!(a.state, State::Lane(_)));
            if out.take_if(|car| lane(*car)).is_some() {
                came = true;
                break;
            }
            let leaves = t.autos.iter().find(|a| a.trip.as_ref().is_some_and(|t| t.blinker() == 1 && t.on_road() && t.at_gate()));
            out = leaves.map(|a| a.car).or(out);
        }
        assert!(came, "nobody came out");
        let told = &app.world().resource::<Traffic>().jams.0;
        assert!(told.iter().all(|l| !l.contains("car park")), "{told:?}");
    }

    #[test]
    fn some_of_them_are_people_on_bicycles_within_the_same_number() {
        let mut app = game();
        run(&mut app, 8.0);
        let all = ours(&mut app);
        let cycles = all.iter().filter(|c| c.3.pedalled()).count();
        assert!((1..=CYCLISTS[1]).contains(&cycles) && all.len() <= ALL, "{cycles} of {}", all.len());
        assert!(all.iter().filter(|c| c.3.pedalled()).all(|c| c.3.seats[0].is_some() && c.1.velocity.length() < 8.0));
    }

    #[test]
    fn a_low_quality_takes_cars_away_that_nobody_sees() {
        let mut app = game();
        let view = View { eye: Vec3::new(30.0, 2.0, 30.0), forward: Vec3::X };
        app.insert_resource(view);
        run(&mut app, 12.0);
        // Those in the near street, round the player at the middle of the town.
        let mut me = app.world_mut().query_filtered::<&Body, With<Player>>();
        let stands = me.single(app.world()).unwrap().at;
        let near = |cars: &[(Entity, Body, Motion, Vehicle)]| {
            cars.iter().filter(|c: &&(Entity, Body, Motion, Vehicle)| c.1.at.distance(stands) <= NEARBY).count()
        };
        let many = near(&ours(&mut app));
        assert!((CARS[0] + 1..=CARS[1]).contains(&many), "{many} cars");
        app.insert_resource(Plenty(0));
        let mut there = ours(&mut app);
        for _ in 0..600 {
            run(&mut app, 0.05);
            let now = ours(&mut app);
            for (car, body, ..) in there.iter().filter(|b| now.iter().all(|a| a.0 != b.0)) {
                let to = body.at - view.eye;
                assert!(to.length() > 38.0 && to.normalize().x < 0.4 || to.length() > 240.0, "{car} goes in sight, at {}", body.at);
            }
            there = now;
            if near(&there) <= CARS[0] {
                break;
            }
        }
        assert!(near(&there) <= CARS[0], "still {} cars", near(&there));
        // Nobody comes back, and those who are left drive on.
        run(&mut app, 3.0);
        assert!((4..=CARS[0]).contains(&near(&ours(&mut app))));
    }

    #[test]
    fn a_car_that_a_friend_is_near_stays_when_the_player_has_gone() {
        let mut app = game();
        run(&mut app, 30.0);
        let there = Vec3::new(30.0, 0.16, 30.0);
        app.insert_resource(Turf { me: there + Vec3::X * 400.0, others: vec![(there, 0.0)] });
        let mut me = app.world_mut().query_filtered::<&mut Body, With<Player>>();
        me.single_mut(app.world_mut()).unwrap().at = there + Vec3::X * 400.0;
        let near: Vec<Entity> = ours(&mut app).iter().filter(|c| c.1.at.distance(there) < 90.0).map(|c| c.0).collect();
        assert!(near.len() > 3, "{}", near.len());
        run(&mut app, 3.0);
        assert!(near.iter().all(|&c| app.world().get::<Body>(c).is_some()), "cars went from beside the friend");
        // The friend goes too, and the street is cleared.
        app.insert_resource(Turf { me: there + Vec3::X * 400.0, others: vec![(there - Vec3::X * 2000.0, 0.0)] });
        run(&mut app, 3.0);
        assert!(near.iter().all(|&c| app.world().get::<Body>(c).is_none()), "cars stayed with nobody near");
    }

    #[test]
    fn the_master_of_a_group_brings_cars_to_a_mate_and_a_follower_brings_none() {
        // Two corners of the town, the mate looking out of it.
        let there = Vec3::new(-150.0, 0.16, -150.0);
        let here = Vec3::new(30.0, 0.16, 30.0);
        for follows in [false, true] {
            let mut app = game();
            let mut me = app.world_mut().query_filtered::<&mut Body, With<Player>>();
            me.single_mut(app.world_mut()).unwrap().at = here;
            run(&mut app, 20.0);
            let by = |app: &mut App, p: Vec3| ours(app).iter().filter(|c| c.1.at.distance(p) < 130.0).count();
            let before: Vec<Entity> = ours(&mut app).iter().map(|c| c.0).collect();
            app.insert_resource(Turf { me: here, others: vec![(there, 0.0)] });
            app.insert_resource(PlayGroup { mates: vec![there], looks: vec![-2.4], follows });
            run(&mut app, 60.0);
            let (all, theirs, mine) = (ours(&mut app), by(&mut app, there), by(&mut app, here));
            println!("follows {follows}: {} before, {} after, {mine} by this player, {theirs} by the mate", before.len(), all.len());
            if follows {
                assert!(all.iter().all(|c| before.contains(&c.0)), "a follower made a car");
            } else {
                assert!(all.len() > before.len() && theirs >= 3, "{} after {}, {theirs} by the mate", all.len(), before.len());
                assert!(all.len() <= ALL * 2, "{}", all.len());
            }
        }
    }

    /// Beyond the near street there are fewer cars, and none beyond where they are taken away.
    #[test]
    fn cars_are_thinly_about_far_off() {
        let mut app = game();
        let corner = Vec3::new(-150.0, 0.16, -150.0);
        let mut me = app.world_mut().query_filtered::<&mut Body, With<Player>>();
        me.single_mut(app.world_mut()).unwrap().at = corner;
        run(&mut app, 40.0);
        let all = ours(&mut app);
        let count = |from: f32, to: f32| all.iter().filter(|c| (from..to).contains(&c.1.at.distance(corner))).count();
        let (near, far, beyond) = (count(0.0, NEARBY), count(NEARBY, FAR), count(FAR, f32::MAX));
        println!("{near} near, {far} far");
        assert!(
            far >= 2 && near <= CARS[1] + 4 && far as f32 <= CARS[1] as f32 * AFAR_SHARE + 2.0 && beyond == 0,
            "{near}, {far}, {beyond}"
        );
    }

    #[test]
    fn two_players_far_apart_do_not_make_the_cars_grow_without_end() {
        let mut app = game();
        // Two corners of the town, 424 m apart. Both have stood in the first.
        let there = Vec3::new(-150.0, 0.16, -150.0);
        let here = Vec3::new(150.0, 0.16, 150.0);
        let mut me = app.world_mut().query_filtered::<&mut Body, With<Player>>();
        me.single_mut(app.world_mut()).unwrap().at = there;
        run(&mut app, 30.0);
        app.insert_resource(Turf { me: here, others: vec![(there, 0.0)] });
        me.single_mut(app.world_mut()).unwrap().at = here;
        let mut most = 0;
        for minute in 0..5 {
            for _ in 0..12 {
                run(&mut app, 5.0);
                most = most.max(ours(&mut app).len());
            }
            let all = ours(&mut app);
            let by = |p: Vec3| all.iter().filter(|c| c.1.at.distance(p) < 160.0).count();
            println!("minute {}: {} cars, {} by the friend, {} by the player, most {most}", minute + 1, all.len(), by(there), by(here));
        }
        // The friend's street is kept beside this player's own, but it does not grow without end.
        assert!(most <= ALL + CARS[1] * 2, "{most} cars for a cap of {ALL}");
        // And those by the friend do not stand in the way of this player's own.
        let by_me = ours(&mut app).iter().filter(|c| c.1.at.distance(here) < 160.0).count();
        assert!(by_me > CARS[1] / 2, "only {by_me} cars by this player");
    }

    #[test]
    fn drivers_see_what_stands_beside_a_friend_far_from_the_player() {
        let mut app = game();
        let there = Vec3::new(30.0, 0.16, 30.0);
        let body = Body { at: there, half: Vec3::new(1.0, 0.7, 2.3), ..Body::default() };
        let car = app.world_mut().spawn((body, Vehicle::default(), Motion::Still)).id();
        app.insert_resource(Turf { me: there + Vec3::X * 400.0, others: vec![(there, 0.0)] });
        let mut me = app.world_mut().query_filtered::<&mut Body, With<Player>>();
        me.single_mut(app.world_mut()).unwrap().at = there + Vec3::X * 400.0;
        run(&mut app, 1.0);
        let seen = |app: &App| app.world().resource::<Traffic>().things.iter().any(|t| t.id == car.to_bits());
        assert!(seen(&app), "the drivers beside the friend do not see it");
        app.insert_resource(Turf { me: there + Vec3::X * 400.0, others: vec![] });
        run(&mut app, 1.0);
        assert!(!seen(&app), "with nobody near it is nothing to them");
    }

    #[test]
    fn a_car_that_somebody_rides_in_stays() {
        let mut app = game();
        run(&mut app, 8.0);
        let guest = app.world_mut().spawn_empty().id();
        // None of these can get out of the ring in three seconds.
        let near = |b: &Body| b.at.distance(Vec3::new(30.0, 0.16, 30.0)) < 90.0;
        let cars: Vec<Entity> = ours(&mut app).iter().filter(|c| near(&c.1)).map(|c| c.0).collect();
        for car in &cars {
            app.world_mut().get_mut::<Vehicle>(*car).unwrap().seats[1] = Some(guest);
        }
        app.insert_resource(Plenty(0));
        run(&mut app, 3.0);
        assert!(cars.len() > 2 && cars.iter().all(|c| app.world().get_entity(*c).is_ok()));
    }

    #[test]
    fn a_car_waits_for_its_driver_and_one_who_cannot_get_in_walks_away() {
        let mut app = game();
        app.insert_resource(Locked);
        run(&mut app, 7.5);
        let t = app.world().resource::<Traffic>();
        let wait: Vec<(Entity, Entity)> = t.autos.iter().filter(|a| a.alone > 6.5).map(|a| (a.car, a.driver.unwrap())).collect();
        assert!(wait.len() > 8, "{} cars", wait.len());
        for (car, _) in &wait {
            assert!(app.world().get::<Body>(*car).unwrap().velocity.length() < 0.1);
        }
        run(&mut app, 2.0);
        let t = app.world().resource::<Traffic>();
        assert!(t.autos.iter().all(|a| wait.iter().all(|w| a.driver != Some(w.1))));
    }

    #[test]
    fn a_hit_car_is_let_go_and_a_released_one_is_forgotten() {
        let mut app = game();
        run(&mut app, 4.0);
        let cars = ours(&mut app);
        let (hit, stolen) = (cars[0].0, cars[1].0);
        *app.world_mut().get_mut::<Motion>(hit).unwrap() = Motion::Free;
        app.world_mut().get_mut::<Body>(hit).unwrap().velocity = Vec3::ZERO;
        app.world_mut().write_message(Crash { car: hit, other: None, speed: 25.0, at: cars[0].1.at });
        app.world_mut().write_message(Release { entity: stolen, to: "somebody" });
        run(&mut app, 0.1);
        let t = app.world().resource::<Traffic>();
        assert!(t.autos.iter().any(|a| a.car == hit && matches!(a.state, State::Loose(_))));
        assert!(!t.autos.iter().any(|a| a.car == stolen));
        run(&mut app, 1.0);
        // A wreck: the driver has left it to stand there.
        let t = app.world().resource::<Traffic>();
        let wreck = t.autos.iter().find(|a| a.car == hit).unwrap();
        assert!(matches!(wreck.state, State::Left { .. }) && wreck.driver.is_none());
        assert!(!t.autos.iter().any(|a| a.car == stolen));
        assert!(app.world().get::<Pedals>(hit).unwrap().handbrake);
        assert_eq!(app.world().get::<Vehicle>(hit).unwrap().blinker, 2);
    }

    #[test]
    fn after_a_small_bump_a_driver_shouts_gets_in_again_and_drives_on() {
        let mut app = game();
        app.add_systems(Update, gets_out.in_set(Phase::Contact));
        run(&mut app, 8.0);
        let mut one = app.world_mut().query_filtered::<Entity, With<Player>>();
        let me = one.single(app.world()).unwrap();
        let vehicle = Vehicle { seats: [Some(me), None, None, None], keeper: Keeper::Player, shape: 1.0, ..Vehicle::default() };
        let size = Vec3::new(1.0, 0.7, 2.0);
        let mine = app.world_mut().spawn((vehicle, Body { half: size, ..Body::default() }, Motion::Free)).id();
        app.world_mut().entity_mut(me).insert(Seated { car: mine, seat: 0 });
        let t = app.world().resource::<Traffic>();
        // Well away from both ends of a street.
        let goes = |a: &&Auto| {
            let State::Lane(id) = a.state else { return false };
            !fleet::cycle(a.model) && t.street.car(id).is_some_and(|c| (20.0..80.0).contains(&c.s) && t.street.graph.edges[c.edge].lane)
        };
        let car = t.autos.iter().find(goes).expect("a car in a lane").car;
        let state = |app: &App| app.world().resource::<Traffic>().autos.iter().find(|a| a.car == car).unwrap().state;
        let mut shouted = false;
        for _ in 0..20 {
            // The bumpers touch: the car cannot roll on, and nobody but the player is to blame.
            let body = *app.world().get::<Body>(car).unwrap();
            let way = ahead(body.yaw) * (body.half.z + size.z + 0.05);
            let at = body.at + Vec3::new(way.x, 0.0, way.y);
            *app.world_mut().get_mut::<Body>(mine).unwrap() = Body { at, yaw: body.yaw, half: size, ..Body::default() };
            app.world_mut().get_mut::<Body>(me).unwrap().at = at;
            app.world_mut().get_mut::<Body>(car).unwrap().velocity = Vec3::ZERO;
            *app.world_mut().get_mut::<Motion>(car).unwrap() = Motion::Free;
            app.world_mut().write_message(Crash { car: mine, other: Some(car), speed: 3.0, at });
            let back = (0..60).any(|_| {
                run(&mut app, 0.25);
                shouted |= matches!(state(&app), State::Angry { .. });
                matches!(state(&app), State::Lane(_))
            });
            assert!(back, "after 15 s: {:?}", state(&app));
            let vehicle = app.world().get::<Vehicle>(car).unwrap();
            assert!(vehicle.keeper == Keeper::Civilian && vehicle.seats[0].is_some());
            assert_eq!(app.world().get::<Motion>(car), Some(&Motion::Guided));
            if shouted {
                break;
            }
        }
        assert!(shouted, "nobody ever got out");
        // Away with the player's car, into the air.
        app.world_mut().get_mut::<Body>(mine).unwrap().at.y = 30.0;
        let on = (0..80).any(|_| {
            run(&mut app, 0.5);
            app.world().get::<Body>(car).unwrap().velocity.length() > 2.0
        });
        assert!(on, "{:?}", state(&app));
    }

    #[test]
    fn a_car_whose_driver_fled_for_good_is_an_empty_one_that_others_pass() {
        let mut app = game();
        app.add_systems(Update, gets_out.in_set(Phase::Contact));
        run(&mut app, 4.0);
        let hit = ours(&mut app)[0].clone();
        *app.world_mut().get_mut::<Motion>(hit.0).unwrap() = Motion::Free;
        app.world_mut().get_mut::<Body>(hit.0).unwrap().velocity = Vec3::ZERO;
        app.world_mut().write_message(Crash { car: hit.0, other: None, speed: 25.0, at: hit.1.at });
        run(&mut app, 2.0);
        // `Nobody` is what the tow truck goes by, `empty` what those behind it go by.
        let vehicle = app.world().get::<Vehicle>(hit.0).unwrap();
        assert!(vehicle.keeper == Keeper::Nobody && vehicle.seats[0].is_none());
        let t = app.world().resource::<Traffic>();
        assert!(t.things.iter().any(|o| o.id == hit.0.to_bits() && o.empty && o.kind == Kind::Car));
    }

    #[test]
    fn a_robbed_driver_waits_and_drives_on_when_the_thief_gives_up() {
        let mut app = game();
        run(&mut app, 4.0);
        let cars = ours(&mut app);
        let (car, driver) = (cars[0].0, cars[0].3.seats[0].unwrap());
        // Core stops the car for the thief, who never gets in.
        app.world_mut().entity_mut(car).insert((Motion::Free, Owner("core")));
        app.world_mut().get_mut::<Body>(car).unwrap().velocity = Vec3::ZERO;
        run(&mut app, 6.0);
        let state = |app: &App| app.world().resource::<Traffic>().autos.iter().find(|a| a.car == car).unwrap().state;
        assert!(matches!(state(&app), State::Loose(_)), "{:?}", state(&app));
        assert!(app.world().get::<Pedals>(car).unwrap().handbrake && app.world().get::<Seated>(driver).is_some());
        run(&mut app, 2.0);
        assert!(!matches!(state(&app), State::Loose(_)));
        assert_eq!(app.world().get::<Owner>(car).unwrap().0, TRAFFIC);
    }

    #[test]
    fn hands_come_down_again_and_a_driver_without_a_car_joins_the_crowd() {
        let mut app = game();
        run(&mut app, 4.0);
        let cars = ours(&mut app);
        let (held, lost) = (&cars[0], &cars[1]);
        app.world_mut().despawn(lost.0);
        let now = app.world().resource::<Clock>().seconds;
        let find = |app: &App| app.world().resource::<Traffic>().autos.iter().find(|a| a.car == held.0).unwrap().fright;
        let mut t = app.world_mut().resource_mut::<Traffic>();
        t.autos.iter_mut().find(|a| a.car == held.0).unwrap().fright = Some((Fright::HandsUp, now));
        run(&mut app, 0.2);
        assert_eq!(app.world().get::<Owner>(lost.3.seats[0].unwrap()).unwrap().0, PEOPLE);
        // The car rolls on for a while: the player comes near when it stands.
        run(&mut app, 5.0);
        let car = *app.world().get::<Body>(held.0).unwrap();
        assert!(car.velocity.length() < 0.1, "{}", car.velocity);
        let mut player = app.world_mut().query_filtered::<&mut Body, With<Player>>();
        player.single_mut(app.world_mut()).unwrap().at = car.at + Vec3::new(4.0, 0.16, 4.0);
        run(&mut app, 15.0);
        assert!(find(&app).is_some());
        run(&mut app, 7.0);
        assert!(find(&app).is_none());
    }

    #[test]
    fn a_dead_driver_drives_no_further_and_one_who_got_out_runs_from_shots() {
        let mut app = game();
        run(&mut app, 4.0);
        let cars = ours(&mut app);
        let (dead, looks) = (cars[0].0, cars[1].0);
        app.world_mut().entity_mut(cars[0].3.seats[0].unwrap()).insert(Dead { since: 0.0, by: None });
        let now = app.world().resource::<Clock>().seconds;
        let mut t = app.world_mut().resource_mut::<Traffic>();
        let a = t.autos.iter_mut().find(|a| a.car == looks).unwrap();
        let State::Lane(id) = std::mem::replace(&mut a.state, State::Looks { until: now + 9.0, at: Vec2::ZERO }) else { panic!() };
        t.street.take(id);
        app.world_mut().get_mut::<Vehicle>(looks).unwrap().seats[0] = None;
        app.world_mut().entity_mut(cars[1].3.seats[0].unwrap()).remove::<Seated>();
        app.world_mut().write_message(Alarm { at: cars[1].1.at + Vec3::X * 30.0, kind: AlarmKind::Gunshot, by: None, reach: 80.0 });
        run(&mut app, 0.2);
        let [dead, looks] = [dead, looks].map(|car| find(&app, car));
        assert!(matches!(dead.state, State::Left { .. }) && dead.driver.is_none(), "{:?}", dead.state);
        assert!(matches!(looks.state, State::Fled { .. }) && looks.driver.is_some(), "{:?}", looks.state);
    }

    /// People go where they want to.
    fn walks(clock: Res<Clock>, mut people: Query<(&Walk, &mut Body), Without<Seated>>) {
        for (walk, mut body) in &mut people {
            body.at += Vec3::new(walk.way.x, 0.0, walk.way.y) * walk.speed * clock.dt;
        }
    }

    #[test]
    fn a_driver_who_ran_comes_back_when_it_is_quiet_but_not_to_somebody_who_waits_there() {
        for waits in [false, true] {
            let mut app = game();
            app.add_systems(Update, gets_out.in_set(Phase::Contact)).add_systems(Update, walks.in_set(Phase::Move));
            run(&mut app, 6.0);
            let me = app.world_mut().query_filtered::<Entity, With<Player>>().single(app.world()).unwrap();
            let mut t = app.world_mut().resource_mut::<Traffic>();
            let t = &mut *t;
            // Well away from both ends of a street.
            let goes = |a: &&mut Auto| {
                let State::Lane(id) = a.state else { return false };
                let near = |at: Vec2| at.distance(Vec2::splat(30.0)) < 110.0;
                let fits = |c: &crate::street::Car| (20.0..70.0).contains(&c.s) && near(c.at) && t.street.graph.edges[c.edge].lane;
                !fleet::cycle(a.model) && t.street.car(id).is_some_and(fits)
            };
            let a = t.autos.iter_mut().find(goes).expect("a car in a lane");
            a.fright = Some((Fright::BailOut, 0.0));
            let (car, driver) = (a.car, a.driver.unwrap());
            let fled = (0..40).any(|_| {
                run(&mut app, 0.25);
                matches!(find(&app, car).state, State::Fled { .. })
            });
            assert!(fled, "{:?}", find(&app, car));
            run(&mut app, 0.1);
            // Core puts them beside their door.
            let body = *app.world().get::<Body>(car).unwrap();
            let side = right_of(ahead(body.yaw));
            let door = flat(body.at) - side * (body.half.x + 0.6);
            app.world_mut().get_mut::<Body>(driver).unwrap().at = Vec3::new(door.x, 0.0, door.y);
            if waits {
                app.world_mut().get_mut::<Body>(me).unwrap().at = body.at + Vec3::new(3.0, 0.16, 3.0);
            }
            let (mut far, mut back) = (0.0f32, false);
            for _ in 0..(38 * 4) {
                run(&mut app, 0.25);
                back |= app.world().get::<Seated>(driver).is_some();
                if back {
                    break;
                }
                let off = flat(app.world().get::<Body>(driver).unwrap().at) - flat(body.at);
                let (x, z) = (off.dot(side), off.dot(ahead(body.yaw)));
                assert!(x.abs() > body.half.x || z.abs() > body.half.z, "through the car: {x}, {z}");
                far = far.max(x);
            }
            assert!(back != waits && far > 6.0, "{waits}: {far} m, {:?}", find(&app, car));
            if waits {
                run(&mut app, 10.0);
            } else {
                // The pedals move nothing here: a car that stands in its lane is in the traffic again after a while all the same.
                let on = (0..140).any(|_| {
                    run(&mut app, 0.25);
                    matches!(find(&app, car).state, State::Lane(_))
                });
                assert!(on, "{:?}", find(&app, car));
            }
            let a = find(&app, car);
            let keeper = app.world().get::<Vehicle>(car).unwrap().keeper;
            if waits {
                assert!(matches!(a.state, State::Left { .. }) && keeper == Keeper::Nobody, "{a:?}");
                assert_eq!(app.world().get::<Owner>(driver).unwrap().0, PEOPLE);
            } else {
                assert!(keeper == Keeper::Civilian && a.driver == Some(driver), "{a:?}");
            }
        }
    }

    #[test]
    fn a_stolen_car_waits_round_the_corner_for_its_thief() {
        let mut app = game();
        run(&mut app, 4.0);
        let cars = ours(&mut app);
        let far = |c: &(Entity, Body, Motion, Vehicle)| c.1.at.distance(Vec3::new(30.0, 0.0, 30.0));
        let mut away = cars.iter().filter(|c| (40.0..140.0).contains(&far(c)));
        let (stolen, plain) = (away.next().unwrap().0, away.next().unwrap().0);
        for car in [stolen, plain] {
            let mut vehicle = app.world_mut().get_mut::<Vehicle>(car).unwrap();
            vehicle.seats[0] = None;
            vehicle.keeper = if car == stolen { Keeper::Player } else { Keeper::Nobody };
            *app.world_mut().get_mut::<Motion>(car).unwrap() = Motion::Still;
            let mut t = app.world_mut().resource_mut::<Traffic>();
            let a = t.autos.iter_mut().find(|a| a.car == car).unwrap();
            let State::Lane(id) = std::mem::replace(&mut a.state, State::Left { since: 0.0 }) else { panic!() };
            a.driver = None;
            t.street.take(id);
            app.world_mut().get_mut::<Pedals>(car).unwrap().handbrake = false;
        }
        run(&mut app, 0.1);
        // Whoever jumps out of a car they took lets it roll; one that was only left is held.
        assert_eq!([stolen, plain].map(|car| app.world().get::<Pedals>(car).unwrap().handbrake), [false, true]);
        run(&mut app, 30.0);
        assert!(app.world().get_entity(stolen).is_ok() && app.world().get_entity(plain).is_err());
    }

    #[test]
    fn drivers_see_the_boxes_that_lie_in_the_lanes() {
        let mut app = game();
        let box_at = |x: f32, y: f32, size: Vec3| Obb::new(Vec3::new(x, y, 75.0), size, 0.0, 0.0, oc_city::collide::Kind::Solid);
        let mut town = app.world_mut().resource_mut::<Town>();
        let solids = Arc::get_mut(&mut town.solids).unwrap();
        solids.put(1, box_at(4.0, 0.47, Vec3::new(2.2, 0.95, 0.6)));
        solids.put(2, box_at(4.0, 5.0, Vec3::ONE));
        solids.put(3, box_at(40.0, 0.5, Vec3::ONE));
        solids.put(4, box_at(-4.0, 0.2, Vec3::new(0.4, 0.4, 0.4)));
        let flies = Body { at: Vec3::new(4.0, 20.0, 70.0), ..Body::default() };
        let flies = app.world_mut().spawn((flies, Vehicle::default(), Motion::Guided)).id();
        run(&mut app, 1.0);
        assert!(app.world().resource::<Traffic>().things.iter().all(|t| t.id != flies.to_bits()));
        let junk = &app.world().resource::<Traffic>().junk;
        assert_eq!(junk.len(), 2, "{junk:?}");
        assert!(!junk[0].light && junk[1].light);
        assert!((junk[0].half - Vec2::new(0.3, 1.1)).length() < 1e-3 && junk[0].forward.x.abs() > 0.99, "{:?}", junk[0]);
    }

    #[test]
    fn shots_soldiers_and_roadblocks_close_a_street_for_a_while() {
        let mut app = game();
        app.insert_resource(Wanted { stars: 4, ..Wanted::default() });
        let police = |x: f32, yaw: f32| {
            let body = Body { at: Vec3::new(x, 0.0, 75.0), yaw, half: Vec3::new(1.0, 0.7, 2.3), ..Body::default() };
            (body, Vehicle { keeper: Keeper::Police, ..Vehicle::default() }, Motion::Still)
        };
        let across = app.world_mut().spawn(police(4.0, 1.4)).id();
        app.world_mut().spawn(police(-148.0, 0.0));
        let by = app.world_mut().spawn_empty().id();
        app.world_mut().write_message(Alarm { at: Vec3::new(75.0, 1.0, 150.0), kind: AlarmKind::Gunshot, by: None, reach: 80.0 });
        app.world_mut().write_message(Fired { by, from: Vec3::new(75.0, 1.0, 150.0), to: Vec3::new(75.0, 1.0, -150.0), hit: None });
        run(&mut app, 0.5);
        let known = |app: &App, x: f32, z: f32| app.world().resource::<Traffic>().street.trouble().around(Vec2::new(x, z), -15.0).is_some();
        let all = |app: &App| [(4.0, 75.0), (75.0, 150.0), (75.0, -150.0), (-148.0, 75.0)].map(|p| known(app, p.0, p.1));
        assert_eq!(all(&app), [true, true, true, false]);
        app.world_mut().entity_mut(across).despawn();
        run(&mut app, 22.0);
        assert_eq!(all(&app), [true, true, true, false]);
        run(&mut app, 8.0);
        assert_eq!(all(&app), [false; 4]);
    }

    #[test]
    fn a_shot_close_by_frightens_drivers() {
        let mut app = game();
        run(&mut app, 4.0);
        let car = ours(&mut app)[0].clone();
        app.world_mut().write_message(Alarm { at: car.1.at, kind: AlarmKind::Gunshot, by: None, reach: 80.0 });
        app.update();
        let now = app.world().resource::<Clock>().seconds;
        let t = app.world().resource::<Traffic>();
        let a = t.autos.iter().find(|a| a.car == car.0).unwrap();
        let State::Lane(id) = a.state else { panic!("it left its lane") };
        assert!(a.fright.is_some_and(|f| f.1 == now) || t.street.flees(id));
    }

    #[test]
    fn a_car_handed_over_on_an_open_road_keeps_its_speed() {
        let mut app = game();
        run(&mut app, 0.1);
        let graph = &app.world().resource::<Traffic>().street.graph;
        let (at, way) = graph.edges.iter().find(|e| e.id == "lane:1,1>1,2:0").unwrap().path.sample(10.0);
        let half = MODELS[0].half;
        let (car, driver) = (app.world_mut().spawn_empty().id(), app.world_mut().spawn_empty().id());
        let velocity = Vec3::new(way.x, 0.0, way.y) * 9.0;
        let body = Body { at: Vec3::new(at.x, 0.0, at.y), yaw: way.x.atan2(way.y), velocity, half: Vec3::new(half.0, 0.7, half.1) };
        let seats = [Some(driver), None, None, None];
        let vehicle = Vehicle { model: MODELS[0].id.into(), keeper: Keeper::Civilian, shape: 1.0, seats, ..Vehicle::default() };
        app.world_mut().entity_mut(car).insert((body, vehicle, Motion::Free, Pedals::default(), Owner("core")));
        let person = (Person { role: Role::Civilian, seed: 1 }, Act::Sit, Walk::default(), Owner(TRAFFIC), Seated { car, seat: 0 });
        app.world_mut().entity_mut(driver).insert((Body { half: Vec3::new(0.3, 0.9, 0.3), ..body }, person));
        app.world_mut().write_message(Release { entity: car, to: TRAFFIC });
        for step in 0..20 {
            run(&mut app, 0.05);
            let speed = app.world().get::<Body>(car).unwrap().velocity.length();
            assert!((speed - 9.0).abs() <= 0.9, "{speed:.2} m/s after {} frames", step + 1);
        }
    }

    /// Somebody has just got into a parked car in the street, and rolls.
    fn steal(app: &mut App) -> (Entity, Entity) {
        let graph = &app.world().resource::<Traffic>().street.graph;
        let (at, way) = graph.edges.iter().find(|e| e.id == "lane:1,1>1,2:0").unwrap().path.sample(30.0);
        let half = MODELS[0].half;
        let (car, thief) = (app.world_mut().spawn_empty().id(), app.world_mut().spawn_empty().id());
        let body = Body {
            at: Vec3::new(at.x, 0.0, at.y),
            yaw: way.x.atan2(way.y),
            velocity: Vec3::new(way.x, 0.0, way.y) * 3.0,
            half: Vec3::new(half.0, 0.7, half.1),
        };
        let seats = [Some(thief), None, None, None];
        let vehicle = Vehicle { model: MODELS[0].id.into(), keeper: Keeper::Civilian, shape: 1.0, seats, ..Vehicle::default() };
        app.world_mut().entity_mut(car).insert((body, vehicle, Motion::Free, Pedals::default(), Owner("economy")));
        let person = (Person { role: Role::Criminal, seed: 1 }, Act::Sit, Walk::default(), Owner(TRAFFIC), Seated { car, seat: 0 });
        app.world_mut().entity_mut(thief).insert((Body { half: Vec3::new(0.3, 0.9, 0.3), ..body }, person));
        app.world_mut().write_message(Release { entity: car, to: TRAFFIC });
        (car, thief)
    }
    /// The car stands, with a siren beside it.
    fn corner(app: &mut App, car: Entity) {
        app.world_mut().entity_mut(car).insert(Motion::Free);
        let mut body = app.world_mut().get_mut::<Body>(car).unwrap();
        body.velocity = Vec3::ZERO;
        let police = Body { at: body.at + Vec3::new(12.0, 0.0, 12.0), ..*body };
        app.world_mut().spawn((police, Vehicle { keeper: Keeper::Police, siren: true, ..Vehicle::default() }, Motion::Still));
    }
    fn find(app: &App, car: Entity) -> Auto {
        app.world().resource::<Traffic>().autos.iter().find(|a| a.car == car).cloned().expect("one of ours")
    }
    #[derive(Resource, Default)]
    struct Paid(Vec<i64>);
    fn paid(mut pay: MessageReader<Pay>, mut all: ResMut<Paid>) {
        all.0.extend(pay.read().map(|p| p.amount));
    }

    #[test]
    fn a_thief_flees_through_the_traffic_and_runs_when_the_police_corner_them() {
        let mut app = game();
        app.init_resource::<Blips>();
        let (car, thief) = steal(&mut app);
        run(&mut app, 2.0);
        let a = find(&app, car);
        let State::Lane(id) = a.state else { panic!("not in a lane but {:?}", a.state) };
        assert!(a.driver == Some(thief) && app.world().resource::<Traffic>().street.flees(id));
        assert_eq!(app.world().get::<Vehicle>(car).unwrap().keeper, Keeper::Nobody, "no crime to stop them");
        assert!(app.world().resource::<Blips>().0.contains_key(THIEF));
        assert_eq!(app.world().resource::<Traffic>().stolen().collect::<Vec<_>>(), [(car, true)]);
        let does = app.world().resource::<Traffic>().does(car);
        assert!(does.starts_with("drives in lane:") && does.ends_with("flees true"), "{does}");
        corner(&mut app, car);
        run(&mut app, 5.0);
        let a = find(&app, car);
        assert!(matches!(a.state, State::Left { .. }) && a.driver.is_none() && a.thief.is_none(), "{a:?}");
        assert_eq!(app.world().get::<Owner>(thief).unwrap().0, PEOPLE);
        assert!(!app.world().resource::<Blips>().0.contains_key(THIEF));
    }

    #[test]
    fn a_thief_whom_somebody_pulls_out_never_comes_back_to_the_car() {
        let mut app = game();
        let (car, thief) = steal(&mut app);
        run(&mut app, 1.0);
        app.world_mut().get_mut::<Vehicle>(car).unwrap().seats[0] = None;
        app.world_mut().entity_mut(thief).remove::<Seated>();
        run(&mut app, 2.0);
        assert!(matches!(find(&app, car).state, State::Left { .. }));
        assert_eq!(app.world().get::<Vehicle>(car).unwrap().seats[0], None);
    }

    #[test]
    fn the_owner_thanks_the_player_once_and_nobody_else() {
        for how in ["rams", "takes", "looks on"] {
            let mut app = game();
            app.init_resource::<Paid>().add_systems(Update, paid.in_set(Phase::Show));
            let (car, _) = steal(&mut app);
            run(&mut app, 1.0);
            let at = app.world().get::<Body>(car).unwrap().at;
            let mut player = app.world_mut().query_filtered::<(Entity, &mut Body), With<Player>>();
            let (me, mut body) = player.single_mut(app.world_mut()).unwrap();
            body.at = at + Vec3::new(9.0, 0.16, 0.0);
            match how {
                "rams" => {
                    let mine =
                        app.world_mut().spawn((Body::default(), Vehicle { keeper: Keeper::Player, ..default() }, Motion::Still)).id();
                    app.world_mut().write_message(Crash { car: mine, other: Some(car), speed: 3.0, at });
                }
                "takes" => _ = app.world_mut().write_message(GotIn { who: me, car, seat: 0, pulled_out: None }),
                _ => {}
            }
            corner(&mut app, car);
            run(&mut app, 6.0);
            assert!(find(&app, car).thief.is_none(), "{how}");
            let want: &[i64] = if how == "looks on" { &[] } else { &[150] };
            assert_eq!(app.world().resource::<Paid>().0, want, "{how}");
        }
    }

    #[test]
    fn a_driver_who_is_pulled_out_by_a_thief_runs_and_the_thief_drives() {
        let mut app = game();
        run(&mut app, 4.0);
        let (car, _, _, vehicle) = ours(&mut app)[0].clone();
        let old = vehicle.seats[0].unwrap();
        let person = (Person { role: Role::Criminal, seed: 1 }, Act::Sit, Walk::default(), Owner(TRAFFIC), Seated { car, seat: 0 });
        let thief = app.world_mut().spawn((Body::default(), person)).id();
        app.world_mut().get_mut::<Vehicle>(car).unwrap().seats[0] = Some(thief);
        app.world_mut().entity_mut(old).remove::<Seated>();
        app.world_mut().write_message(Release { entity: car, to: TRAFFIC });
        run(&mut app, 0.2);
        let a = find(&app, car);
        assert!(a.driver == Some(thief) && a.thief.is_some(), "{a:?}");
        assert_eq!(app.world().resource::<Traffic>().autos.iter().filter(|a| a.car == car).count(), 1);
        assert_eq!(app.world().get::<Owner>(old).unwrap().0, PEOPLE);
    }

    #[test]
    fn only_the_player_at_the_wheel_is_told_to_have_driven_against_the_traffic() {
        // In a seat behind, in a boat, on a bicycle, and at the wheel.
        let cases = [(1, false, "mote_hatch", 0), (0, true, "mote_hatch", 0), (0, false, "tallow_racer", 0), (0, false, "mote_hatch", 1)];
        for (seat, boat, model, faults) in cases {
            let mut app = game();
            app.world_mut().resource_mut::<Traffic>().fill_at = f64::INFINITY;
            let start = Vec3::new(-7.475, 0.0, -30.0);
            let body = Body { at: start, velocity: Vec3::new(0.0, 0.0, -10.0), half: Vec3::new(0.9, 0.7, 2.2), ..Body::default() };
            let car = app.world_mut().spawn((body, Vehicle { model: model.into(), ..Vehicle::default() }, Motion::Free)).id();
            if boat {
                app.world_mut().entity_mut(car).insert(OffRoad::Boat);
            }
            let me = app.world_mut().query_filtered::<Entity, With<Player>>().single(app.world()).unwrap();
            app.world_mut().entity_mut(me).insert(Seated { car, seat });
            let mut cursor = app.world().resource::<Messages<BrokeRule>>().get_cursor();
            let mut told = vec![];
            for i in 0..90 {
                app.world_mut().get_mut::<Body>(car).unwrap().at = start - Vec3::Z * 0.5 * i as f32;
                run(&mut app, 0.051);
                told.extend(cursor.read(app.world().resource::<Messages<BrokeRule>>()).map(|b| (b.car, b.fault)));
            }
            assert_eq!(told, vec![(car, crate::wants::Fault::WrongWay); faults], "seat {seat}, boat {boat}, {model}");
        }
    }

    #[test]
    fn a_car_on_a_bridge_stands_on_the_bridge_and_a_flat_road_on_the_ground() {
        // Flat roads are what they always were: the ground, even where it lies under the water.
        assert_eq!(road_floor(0.0, -2.0), -2.0);
        assert_eq!(road_floor(0.0, 0.0), 0.0);
        // A raised road is the floor: over water or over another road, the top of what lies under it is not in the way.
        assert_eq!(road_floor(6.0, -3.0), 6.0);
        assert_eq!(road_floor(6.0, 0.0), 6.0);
        assert_eq!(road_floor(0.4, 0.2), 0.4);
        assert_eq!(road_floor(0.4, 1.0), 1.0);
    }
}
