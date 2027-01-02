//! Acts out the laundry's courier runs and raids where the player can see them. A courier comes out of the criminal place with the bag,
//! gets into a car parked on the road, drives the route over the road net, stops at the kerb nearest the front, and walks in over the
//! pavements. A raid brings two police cars with sirens to the front; the officers get out, walk in over the pavements, come out and
//! leave. Nothing is made in sight of the player, and a run or a raid the player is too far from is only counted, as the rules count it.
//! A courier who makes no progress for a while plans a new way on foot, and after three tries goes back to the car; a bag that does not
//! reach its front goes back to its place, undelivered. The rules say what happens to the money; this only shows the way.

use crate::join::laundry_bag;
use crate::join::laundry_road::{
    ENTER, STOP, Walked, Way, ahead, beside_car, car_box, door_of, drive_pedals, drive_pedals_held, flat, free_point, heading, held_by,
    in_car, line, unseen, walk_on_foot, walk_to,
};
use bevy::prelude::*;
use oc_city::collide::Obb;
use oc_contract::{
    Act, Alarm, AlarmKind, ArrestEnd, ArrestWish, BagAction, BagWhat, Body, Clock, Dead, GetIn, GetOut, Keeper, MakeCar, MakePerson,
    Motion, Pedals, Person, Phase, Player, Role, Seated, TakeOver, Town, Vehicle, View, Walk, Wallet, Wanted,
};
use oc_economy::shops::SHOPS;
use oc_figures::figure::{Carries, Duffel};
use oc_figures::props::{DUFFEL_COLOUR, DUFFEL_SIZE};
use oc_figures::wants::Lies;
use oc_hideouts::layout::LAYOUTS;
use oc_laundry::{
    Event, Stage,
    plugin::{AtDoors, CrewBack, Laundering, Outbound},
};
use oc_people::plugin::Pavement;
use oc_police::{force, roads::Roads};
use oc_traffic::{graph::Graph, plugin::Traffic};
use oc_vehicles::facts;

/// A run or a raid is acted out only while the player is nearer than this to its place.
const NEAR: f32 = 250.0;
/// Within this of the car, a person gets in; within this of the door, goes in.
const GET_IN: f32 = 2.5;
/// Cars standing within this of a walker are in the way of his way on foot.
const STAND_REACH: f32 = 60.0;
/// How long a courier may take to get out of his own car before the way on foot is planned anyway.
const LEAVE_WAIT: f64 = 5.0;
const DOOR: f32 = 1.5;
/// A courier who has not been made by now is forgotten, and one who has not got there. The bag goes back to its place, undelivered.
const GIVE_UP: f64 = 240.0;
/// A courier who has not got nearer their place for this long gives up, whatever the time of the trip.
const PROGRESS_FOR: f64 = 60.0;
/// How often the play log says where a courier is.
const SAY_EVERY: f64 = 5.0;
/// A body needs about this long to go down; the bag it carries falls when it has.
const FALL: f64 = 0.5;
/// A raid that has not been made by now, or has not finished, is forgotten.
const RAID_GIVE_UP: f64 = 600.0;
/// The parked car of a courier is taken away this long after the courier has walked in, and out of sight.
const PARKED_FOR: f64 = 20.0;
/// How often a request to get in or out is repeated.
const ASK: f64 = 0.6;
/// How long an officer who has no way back to his car is tried again, from wherever he is, before he is given up.
const CAR_PATIENCE: f64 = 60.0;
/// How long after the wish the player's stars are watched: the wish has landed by then.
const WISH_LANDS: f64 = 1.0;
/// How long a police car waits on its way for its crew to get in before it gives up, out of sight.
const BOARD_WAIT: f64 = 8.0;
/// How far an officer may be from his car when it parks at its stop.
const BOARD_REACH: f32 = 3.0;
/// A raid's car that finds no spot out of sight takes the first one after this many seconds, whatever can see it.
const RAID_SPOT_WAIT: f64 = 20.0;
/// Two police cars come to a raid.
const RAID_CARS: usize = 2;
/// How far a leaving raid car must be before it is removed unseen: the distance police cars are taken back at when they leave.
/// A given-up walker keeps walking, `OFF_WAY` m at a time, and is removed only once nobody sees him.
const OFF_WAY: f32 = 15.0;
/// A police car stops within this of the door, at a lane point; the stops are looked for every `STOP_STEP` m along the lanes.
const STOP_REACH: f32 = 40.0;
/// A car held this long by a car or a person ahead, anywhere on its way, does not wait for the way to clear: the officers get out where
/// it stands, and walk. This is the time limit of the way in (a raid that is stalled on a road still gets to its door).
const ARRIVAL_HELD: f64 = 20.0;
const STOP_STEP: f32 = 2.0;
/// Two candidate stops closer than this are the same one.
const STOP_SAME: f32 = 3.0;
/// A second police car keeps this much more than its own length from the first on the road. No spot is within `JUNCTION_CLEAR` of a
/// junction, or `ZEBRA_CLEAR` of a crossing; a spot is tried this many times.
const GAP: f32 = 2.0;
const JUNCTION_CLEAR: f32 = 15.0;
const ZEBRA_CLEAR: f32 = 6.0;
const SPOT_TRIES: usize = 12;
/// Who made these people and cars: the laundry, and nobody else may remove them.
pub const OWNER: &str = "laundry";
const COURIER_CAR: &str = "linden_saloon";
const COURIER_PAINT: u32 = 0x9aa7b2;
/// The books, as the officers carry them out: a ledger box in both arms.
const BOOKS_SIZE: Vec3 = Vec3::new(0.42, 0.16, 0.3);
const BOOKS_COLOUR: u32 = 0x5b4a36;
const POLICE_CAR: &str = "police_saloon";
const POLICE_PAINT: u32 = 0x1f2a44;

pub struct LaundryRuns;
impl Plugin for LaundryRuns {
    fn build(&self, app: &mut App) {
        let ready = resource_exists::<Laundering>
            .and_then(resource_exists::<Town>)
            .and_then(resource_exists::<Traffic>)
            .and_then(resource_exists::<Pavement>);
        app.init_resource::<Runs>();
        app.add_systems(Update, (start, courier, raid, report_at_doors).chain().in_set(Phase::Think).run_if(ready));
    }
}

/// Whether the player is near enough to act a thing out at `at`.
fn near(me: Option<Vec2>, at: Vec2) -> bool {
    me.is_some_and(|m| m.distance(at) < NEAR)
}

// ---- couriers ----------------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    /// Walks to the car, which waits on the road.
    ToCar,
    /// In the car, on the route.
    Driving,
    /// Out of the car, walks in at the front over the pavements.
    ToDoor,
    /// Gone inside; the car stands at the kerb until it is taken away.
    Parked,
    /// No way in: walks back to the car, and gets in.
    Back,
    /// Away from the front, back along the route, with the courier in it.
    Leaving,
}

/// One courier run. It is made once nobody can see where it starts, so that nothing appears in sight.
#[derive(Clone, Debug)]
struct Courier {
    /// Where the courier leaves the place, where the car waits on the road, and its yaw there.
    out: Vec2,
    spot: Vec2,
    yaw: f32,
    /// The front's door, and the kerb where the car stops for it.
    door: Vec2,
    stop: Vec2,
    /// The bag the courier carries, until it is delivered (the rules wash it then).
    bag: Option<u32>,
    line: Vec<Vec2>,
    leg: usize,
    /// The courier and the car, once they are made.
    made: Option<(Entity, Entity)>,
    part: Part,
    since: f64,
    asked: f64,
    parked_at: f64,
    /// The way on foot to the door, once the courier is out of the car (and back to the car, after a failed way).
    foot: Option<Way>,
    /// When the courier began to get out of his own car: the way on foot is planned once he is out of its box, or after `LEAVE_WAIT`.
    left_since: Option<f64>,
    /// Where a courier with no way back to the car walks off to next, once he has none (see `Part::Back`).
    away: Option<Vec2>,
    /// The least distance to the place they are going now, and when it was last got under. A trip goes on while it gets closer.
    best: f32,
    best_at: f64,
    /// When the play log last said where the courier is.
    said: f64,
    /// The part the distance `best` was measured for, and the route leg last seen: a new part or a new leg is progress.
    progress_part: Part,
    moved_leg: usize,
    /// When the courier was seen lying down. The bag stays in their arms until they have fallen, then it drops at their hand.
    fell: Option<f64>,
}

// ---- raids -------------------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CarPart {
    /// Driving to the front.
    Coming,
    /// At the front: the crew gets out, goes in and comes back to it.
    Parked,
    /// Away, with the crew in it.
    Leaving,
}

/// What one officer of a raid does on foot, whatever the rules' stage: to the door, in to the counter, and, when the raid leaves, out
/// again and back to the car.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Duty {
    #[default]
    ToDoor,
    Inside,
    Searching,
    Out,
    ToCar,
    /// Given up for good: removed once nobody sees him, and the car does not wait for him.
    Gone,
    /// Wished to arrest the player: he is the police's (his `Cop`) until the arrest is over, and the raid does not steer him.
    Arresting,
}

/// Each officer of the raid walks to a spot of his own inside the shop: the counter, then steps toward the door, so the four do not
/// share one point.
fn own_spot(counter: Vec2, door: Vec2, slot: usize) -> Vec2 {
    let toward = (door - counter).normalize_or_zero();
    counter + toward * (0.8 * slot as f32)
}

/// Whether the whole crew is in the car. A given-up officer is not in it: only once he is gone from the city does the car count him
/// (see the missing crew in `raid`), and that is an error.
fn all_in(crew_at: &[(Vec2, bool); 2]) -> bool {
    crew_at.iter().all(|c| c.1)
}

/// What a car on its way does with its pedals: it drives only once its crew is in, and before that waits with the handbrake on.
fn coming_pedals(boarded: bool, drive: impl FnOnce() -> Pedals) -> Pedals {
    if boarded { drive() } else { Pedals { handbrake: true, ..default() } }
}

/// Whether a person is getting into or out of a car: then nobody plans or walks their way on foot until it is over.
fn getting_in_or_out(act: Option<&Act>) -> bool {
    matches!(act, Some(Act::GetIn | Act::GetOut))
}

/// Where a given-up walker walks off to: straight away from `from` (the door, or the car), `OFF_WAY` m.
fn off_the_way(from: Vec2, at: Vec2) -> Vec2 {
    at + (at - from).normalize_or(Vec2::X) * OFF_WAY
}

/// Where a given-up walker goes on to once he has reached, or been stuck short of, his goal: a quarter turn from where he stands, so
/// that he keeps walking until nobody sees him.
fn turn_off(at: Vec2, goal: Vec2) -> Vec2 {
    let dir = (goal - at).normalize_or(Vec2::X);
    at + Vec2::new(-dir.y, dir.x) * OFF_WAY
}

/// Whether a given-up walker is removed: only once nobody sees him. However long he has walked, he stays while he is in sight.
fn off_the_street(unseen: bool) -> bool {
    unseen
}

/// The places near the door where a police car may stop: lane points within `STOP_REACH` of it, nearest first, no two within `STOP_SAME`.
fn stops_by_the_door(graph: &Graph, door: Vec2) -> Vec<Vec2> {
    let mut found: Vec<(f32, Vec2)> = vec![];
    for edge in &graph.edges {
        let len = edge.path.length();
        let mut along = 0.0;
        while along <= len {
            let p = edge.path.sample(along).0;
            let d = p.distance(door);
            if d <= STOP_REACH {
                found.push((d, p));
            }
            along += STOP_STEP;
        }
    }
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut kept: Vec<Vec2> = vec![];
    for (_, p) in found {
        if kept.iter().all(|q| q.distance(p) >= STOP_SAME) {
            kept.push(p);
        }
    }
    kept
}

/// An officer of a laundry raid (for the play's `watch raid`; nothing else reads it).
#[derive(Component, Clone, Copy, Debug)]
pub struct RaidOfficer;

/// One police car of a raid, and its two officers.
#[derive(Clone, Debug)]
struct Patrol {
    spot: Vec2,
    yaw: f32,
    /// The road to the front; reversed when it leaves.
    line: Vec<Vec2>,
    leg: usize,
    made: Option<(Entity, [Entity; 2])>,
    part: CarPart,
    asked: f64,
    done: bool,
    /// When the car and its crew were made; a crew member still missing after this has gone for good.
    made_at: f64,
    /// Each officer's way on foot to the front.
    ways: [Option<Way>; 2],
    /// What each officer does on foot (see [`Duty`]).
    duty: [Duty; 2],
    /// An officer found no way in: the car goes back with them.
    stuck: bool,
    /// Its crew is in, and the books are carried out: the car waits to leave, and may go at once (see `report_at_doors`).
    back: bool,
    /// Where each given-up officer walks to next (see `Duty::Gone`), once he has been given up.
    gone_at: [Option<Vec2>; 2],
    /// When the play log last said where the car is on its way.
    said: f64,
    /// When the car first waited with its crew not in yet (see `BOARD_WAIT`).
    boarding: Option<f64>,
    /// The crew did not get in: the car waits out of sight, and is gone once nobody sees it.
    given_up: bool,
    /// When each officer first found no way back to the car (see `CAR_PATIENCE`).
    stuck_since: [Option<f64>; 2],
    /// The siren has gone out: it goes out only once the crew is in.
    siren_sounded: bool,
    /// When the car first stood held by something ahead, and has stood so since (see `ARRIVAL_HELD`).
    held_since: Option<f64>,
    /// Whether each officer carries the books (a box) he has come out with.
    carrying: [bool; 2],
}

/// A raid on a front. Its stage is the one the rules have reached.
#[derive(Clone, Debug)]
struct Raid {
    front: String,
    door: Vec2,
    counter: Vec2,
    stage: Stage,
    cars: Vec<Patrol>,
    since: f64,
    /// The officers have been asked to arrest the player (once), and the crew asked.
    wished: bool,
    wished_crew: Option<[Entity; 2]>,
    wished_at: f64,
    /// An officer of the raid is at the door: the rules may let the officers go in.
    at_door: bool,
}

/// The runs and raids on the road now: entities of the laundry, and only those.
#[derive(Resource, Default)]
pub struct Runs {
    couriers: Vec<Courier>,
    raids: Vec<Raid>,
    /// The stage of the first raid on the road, for the play (`until raid:<stage>`); None with no raid.
    pub now: Option<Stage>,
    /// Whether this frame's one search for a way on foot is still free. `new_frame` frees it; a walker who needs a search takes it, and
    /// waits for the next frame when it is taken.
    may_plan: bool,
}

impl Runs {
    /// The officers of the raids' cars that are made, for the play's `cam-at officer`.
    pub fn officers(&self) -> Vec<Entity> {
        self.raids.iter().flat_map(|r| r.cars.iter()).filter_map(|p| p.made).flat_map(|(_, crew)| crew).collect()
    }

    /// The start of a frame: one search for a way on foot may be made in it.
    pub fn new_frame(&mut self) {
        self.may_plan = true;
    }
}

// ---- starting them -----------------------------------------------------------------------------------------------------

/// The police road net of the city, read as the police read it (graph.json), for the raid's cars.
fn load_roads(folder: &std::path::Path) -> Option<Roads> {
    Roads::parse(&std::fs::read_to_string(folder.join("graph.json")).ok()?).ok()
}

/// Where a raid's police car comes from and where it stops. The place it comes from is the police's own entry rule (a lane point out of the
/// picture, near the door, see `force::entry`), and after [`RAID_SPOT_WAIT`] seconds without one out of sight, any will do. Its stop is a
/// lane point near the door (see [`stops_by_the_door`]) that is clear of the other cars' stops in `taken` (a car's length and [`GAP`]),
/// of junctions and of crossings, and that the road from the place reaches. The road is returned, and its last point is the stop.
fn raid_spot(
    net: &Roads,
    graph: &Graph,
    door: Vec2,
    eye: Option<(Vec3, Vec3)>,
    since: f64,
    now: f64,
    seed: &mut u32,
    taken: &[Vec2],
) -> Option<(Vec2, Vec<Vec2>)> {
    let mut chance = || {
        *seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        (*seed >> 8) as f32 / 16_777_216.0
    };
    let hidden = |at: Vec2, _: f32| eye.is_none_or(|(e, f)| !force::in_picture(e, f, at, 90.0));
    let gap = police_car_length() + GAP;
    let stops = stops_by_the_door(graph, door);
    for _ in 0..SPOT_TRIES {
        let found = force::entry(net, door, hidden, &mut chance)
            .or_else(|| (now - since > RAID_SPOT_WAIT).then(|| force::entry(net, door, |_, _| true, &mut chance)).flatten());
        let Some((spawn, _)) = found else { continue };
        for &stop in stops.iter().filter(|&&stop| spot_fits(graph, stop, taken, gap)) {
            if let Some(road) = line(graph, spawn, stop) {
                return Some((spawn, road));
            }
        }
    }
    None
}

/// A police car's length, from the car's own size.
fn police_car_length() -> f32 {
    facts::of(POLICE_CAR).half().z * 2.0
}

/// Whether a police car's stop is clear of the other cars' stops of its raid (`gap` from each), of every junction, and of every crossing.
fn spot_fits(graph: &Graph, spot: Vec2, taken: &[Vec2], gap: f32) -> bool {
    taken.iter().all(|t| t.distance(spot) >= gap)
        && graph.junctions.iter().all(|j| j.at.distance(spot) > JUNCTION_CLEAR)
        && graph.crossings.iter().all(|c| distance_to_segment(spot, c.a, c.b) > ZEBRA_CLEAR)
}

/// The distance from a point to a segment of the road.
fn distance_to_segment(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

/// The courier's bag reaches the front: the rules deliver it there, and wash what they can.
fn hand_over(bag: &mut Option<u32>, bags: &mut MessageWriter<BagAction>) {
    if let Some(bag) = bag.take() {
        bags.write(BagAction { bag, what: BagWhat::Delivered });
    }
}

/// The courier gave up before the front: the bag goes back to its place, and nothing is washed.
fn return_bag(bag: &mut Option<u32>, bags: &mut MessageWriter<BagAction>) {
    if let Some(bag) = bag.take() {
        bags.write(BagAction { bag, what: BagWhat::Returned });
    }
}

/// Takes the events the rules sent out, and keeps a run or a raid for each one the player is near.
fn start(
    mut outbound: ResMut<Outbound>,
    traffic: Res<Traffic>,
    town: Res<Town>,
    mut runs: ResMut<Runs>,
    me: Query<&Body, With<Player>>,
    clock: Res<Clock>,
    mut bags: MessageWriter<BagAction>,
) {
    runs.new_frame();
    let me = me.single().ok().map(|b| flat(b.at));
    for event in outbound.0.drain(..) {
        match event {
            Event::Sent { from, to, courier: true, bag, .. } => {
                // A bag nobody acts out is delivered at once, as the rules settle it. The same when the run cannot be shown.
                let settle = |bags: &mut MessageWriter<BagAction>| {
                    if let Some(bag) = bag {
                        bags.write(BagAction { bag, what: BagWhat::Delivered });
                    }
                };
                let (Some(place), Some(shop)) = (LAYOUTS.iter().find(|l| l.id == from), SHOPS.iter().find(|s| s.id == to)) else {
                    settle(&mut bags);
                    continue;
                };
                let hideout = flat(place.open.first().map_or(place.at, |b| (b.0 + b.1) / 2.0));
                let door = door_of(&town.folder, shop.id, shop.counter);
                // The car stops where the front's table says, and the way on foot from there to the door is the table's too.
                let Some(way) = oc_laundry::ways::way(shop.id) else {
                    settle(&mut bags);
                    continue;
                };
                let stop = Vec2::from_array(way.stop);
                // Out of the hideout when its road reaches the stop; else the car starts at the table's spawn point, on the front's road net.
                let (out, road) = match line(&traffic.street.graph, hideout, stop) {
                    Some(road) => (hideout, road),
                    None => {
                        let Some(spawn) = way.spawn.map(Vec2::from_array) else {
                            settle(&mut bags);
                            continue;
                        };
                        let Some(road) = line(&traffic.street.graph, spawn, stop) else {
                            settle(&mut bags);
                            continue;
                        };
                        (spawn, road)
                    }
                };
                if !near(me, out) && !near(me, door) {
                    settle(&mut bags);
                    continue;
                }
                let spot = road[0];
                let yaw = heading(road.get(1).map_or(Vec2::Y, |n| *n - spot));
                runs.couriers.push(Courier {
                    out,
                    spot,
                    yaw,
                    door,
                    stop,
                    bag,
                    line: road,
                    leg: 1,
                    made: None,
                    part: Part::ToCar,
                    since: clock.seconds,
                    asked: 0.0,
                    parked_at: 0.0,
                    foot: Some(Way::new(door, way.path.iter().map(|p| Vec2::from_array(*p)).collect(), clock.seconds, 1)),
                    left_since: None,
                    away: None,
                    best: f32::MAX,
                    best_at: clock.seconds,
                    said: clock.seconds,
                    progress_part: Part::ToCar,
                    moved_leg: 1,
                    fell: None,
                });
            }
            Event::Raid { front, stage: Stage::Arrive } => {
                let Some(shop) = SHOPS.iter().find(|s| s.id == front) else { continue };
                if !near(me, shop.counter) || runs.raids.iter().any(|r| r.front == front) {
                    continue;
                }
                let door = door_of(&town.folder, shop.id, shop.counter);
                // The cars' places are chosen when they are made, out of sight (see `raid_spot`).
                let cars: Vec<Patrol> = (0..RAID_CARS)
                    .map(|_| Patrol {
                        stuck_since: [None; 2],
                        gone_at: [None; 2],
                        said: 0.0,
                        boarding: None,
                        given_up: false,
                        siren_sounded: false,
                        held_since: None,
                        carrying: [false; 2],
                        spot: door,
                        yaw: 0.0,
                        line: vec![],
                        leg: 1,
                        made: None,
                        part: CarPart::Coming,
                        asked: 0.0,
                        made_at: 0.0,
                        done: false,
                        ways: [None, None],
                        duty: [Duty::ToDoor; 2],
                        stuck: false,
                        back: false,
                    })
                    .collect();
                runs.raids.push(Raid {
                    front,
                    door,
                    counter: free_point(&town.solids, &[], shop.counter, door),
                    stage: Stage::Arrive,
                    cars,
                    since: clock.seconds,
                    wished: false,
                    wished_crew: None,
                    wished_at: 0.0,
                    at_door: false,
                });
            }
            Event::Raid { front, stage } => {
                if let Some(raid) = runs.raids.iter_mut().find(|r| r.front == front) {
                    raid.stage = stage;
                }
            }
            _ => {}
        }
    }
}

// ---- couriers acted out ------------------------------------------------------------------------------------------------

/// Makes a courier and a car once nobody sees the place, walks the courier, gets them into the car, drives it along the route to the
/// kerb, and walks the courier in over the pavements. A courier who cannot get in goes back to the car, and the car drives away.
fn courier(
    mut commands: Commands,
    clock: Res<Clock>,
    view: Option<Res<View>>,
    (town, pavement): (Res<Town>, Res<Pavement>),
    mut runs: ResMut<Runs>,
    me: Query<&Body, With<Player>>,
    mut walkers: Query<(&Body, &mut Walk, Has<Seated>, Option<&Act>), With<Person>>,
    mut cars: Query<(&Body, &mut Pedals), (With<Vehicle>, Without<Person>)>,
    mut get_in: MessageWriter<GetIn>,
    mut get_out: MessageWriter<GetOut>,
    mut people: MessageWriter<MakePerson>,
    mut made: MessageWriter<MakeCar>,
    mut made_count: Local<u32>,
    mut bags: MessageWriter<BagAction>,
    downed: Query<(&Body, Option<&Lies>), Or<(With<Dead>, With<Lies>)>>,
) {
    let now = clock.seconds;
    let me = me.single().ok().map(|b| flat(b.at));
    let eye = view.map(|v| (v.eye, v.forward));
    let ground = |p: Vec2| town.solids.ground(p, 1.0, 0.0);
    let mut gone = vec![];
    let runs = &mut *runs;
    for (k, c) in runs.couriers.iter_mut().enumerate() {
        let Some((person, car)) = c.made else {
            // Not made yet: made when nobody sees the place, and dropped when the player walks off or it takes too long.
            if now - c.since > GIVE_UP || (!near(me, c.out) && !near(me, c.door)) {
                return_bag(&mut c.bag, &mut bags);
                gone.push(k);
            } else if unseen(eye, c.out) && unseen(eye, c.spot) {
                *made_count += 1;
                let (person, car) = (commands.spawn_empty().id(), commands.spawn_empty().id());
                // The bag in the courier's arms: a dark box, as the figures carry one.
                commands.entity(person).insert((Carries { size: DUFFEL_SIZE, colour: DUFFEL_COLOUR }, Duffel));
                people.write(MakePerson {
                    entity: person,
                    owner: OWNER,
                    role: Role::Civilian,
                    seed: made_count.wrapping_mul(7919),
                    at: Vec3::new(c.out.x, ground(c.out), c.out.y),
                    yaw: c.yaw,
                });
                made.write(MakeCar {
                    entity: car,
                    owner: OWNER,
                    model: COURIER_CAR.into(),
                    paint: COURIER_PAINT,
                    keeper: Keeper::Nobody,
                    at: Vec3::new(c.spot.x, ground(c.spot), c.spot.y),
                    yaw: c.yaw,
                    motion: Motion::Free,
                });
                c.made = Some((person, car));
                c.since = now;
                info!("courier: made at {:?} (person {person:?}, car {car:?}), heading for the car at {:?}", c.out, c.spot);
            }
            continue;
        };
        // The trip goes on while the courier gets closer to where they are going: a car in traffic may take long. Without getting closer
        // for PROGRESS_FOR, the bag goes back. Every few seconds the play log says where the courier is.
        let here = match c.part {
            Part::ToCar => (walkers.get(person).ok().map(|w| flat(w.0.at)), cars.get(car).ok().map(|v| flat(v.0.at))),
            Part::Driving => (cars.get(car).ok().map(|v| flat(v.0.at)), Some(c.stop)),
            _ => (walkers.get(person).ok().map(|w| flat(w.0.at)), Some(c.door)),
        };
        if let (Some(at), Some(goal)) = here {
            let d = at.distance(goal);
            // A new part measures from scratch; a car that passes a point of its route has made progress too, though it may be
            // farther from the front than before (the road goes round).
            if c.progress_part != c.part {
                (c.progress_part, c.best, c.best_at) = (c.part, f32::MAX, now);
            }
            if c.leg != c.moved_leg {
                (c.moved_leg, c.best_at) = (c.leg, now);
            }
            if d < c.best - 1.0 {
                (c.best, c.best_at) = (d, now);
            }
            if now - c.said >= SAY_EVERY {
                c.said = now;
                println!(
                    "courier {person:?}: {:?} at [{:.1}, {:.1}], {d:.0} m to [{:.1}, {:.1}], no nearer for {:.0} s",
                    c.part,
                    at.x,
                    at.y,
                    goal.x,
                    goal.y,
                    now - c.best_at
                );
            }
            if now - c.best_at > PROGRESS_FOR {
                println!("courier {person:?}: no nearer for {PROGRESS_FOR} s, the bag goes back");
                return_bag(&mut c.bag, &mut bags);
                commands.entity(person).try_despawn();
                commands.entity(car).try_despawn();
                gone.push(k);
                continue;
            }
        }
        if c.part == Part::Parked {
            // The car stands at the kerb until the player cannot see it, and then it is taken away.
            if now - c.parked_at > PARKED_FOR && unseen(eye, c.stop) {
                info!("courier: parked car at the front goes away (person {person:?} is in)");
                commands.entity(car).try_despawn();
                gone.push(k);
            }
            continue;
        }
        // Knocked down or killed on the way: the bag falls where they lie, and the run is over.
        // The blow lands and the body takes FALL to go down: the bag stays in their arms until then, and drops at their hand.
        if let Ok((body, lies)) = downed.get(person) {
            let since = *c.fell.get_or_insert(now);
            if now - since < FALL {
                continue;
            }
            if let Some(bag) = c.bag.take() {
                bags.write(BagAction { bag, what: BagWhat::Ground });
                // Where the body really lies once it is down; its own place until then.
                let at = lies.map_or(body.at, |l| l.at);
                laundry_bag::drop_here(&mut commands, bag, Vec3::new(at.x, ground(flat(at)), at.z), now);
            }
            commands.entity(person).try_remove::<(Carries, Duffel)>();
            gone.push(k);
            continue;
        }
        // The people and the car are made by the core at the next frame.
        let Ok((body, mut walk, seated, act)) = walkers.get_mut(person) else { continue };
        let busy = getting_in_or_out(act);
        // On foot, the way avoids the cars standing near the walker: his own first, then the rest. A moving car is not in the way of a walk.
        let stood: Vec<Obb> = if matches!(c.part, Part::ToDoor | Part::Back) {
            cars.iter()
                .filter(|(b, _)| b.velocity.length() < 0.5 && flat(b.at).distance(flat(body.at)) < STAND_REACH)
                .map(|(b, _)| car_box(b.at, b.yaw, b.half))
                .collect()
        } else {
            vec![]
        };
        let Ok((vehicle, mut pedals)) = cars.get_mut(car) else { continue };
        let (car_at, car_yaw) = (flat(vehicle.at), vehicle.yaw);
        let speed = flat(vehicle.velocity).dot(ahead(car_yaw));
        let before = c.part;
        match c.part {
            Part::ToCar => {
                let dist = walk_to(flat(body.at), car_at, &mut walk);
                if dist < GET_IN && now >= c.asked {
                    c.asked = now + ASK;
                    get_in.write(GetIn { who: person, car, seat: 0, force: false });
                }
                if seated {
                    c.part = Part::Driving;
                    *walk = Walk::default();
                }
                *pedals = Pedals { handbrake: true, ..default() };
            }
            Part::Driving => {
                if !seated {
                    if now >= c.asked {
                        c.asked = now + ASK;
                        get_in.write(GetIn { who: person, car, seat: 0, force: false });
                    }
                    *pedals = Pedals { handbrake: true, ..default() };
                    continue;
                }
                *pedals = drive_pedals(&c.line, &mut c.leg, car_at, car_yaw, speed);
                let last = c.line.len() - 1;
                if c.leg == last && car_at.distance(c.line[last]) < STOP && speed.abs() < 1.0 {
                    c.part = Part::ToDoor;
                    // The way on foot is planned from where he really stands, once he is out of the car.
                    c.foot = None;
                    *pedals = Pedals { handbrake: true, ..default() };
                    get_out.write(GetOut { who: person, dive: false });
                }
            }
            Part::ToDoor => {
                *pedals = Pedals { handbrake: true, ..default() };
                // Still in the car or getting out: no walk yet, and no way planned from the seat.
                if seated || busy {
                    *walk = Walk::default();
                    continue;
                }
                // Out of his own car first: the way is planned from outside its box, or after `LEAVE_WAIT` anyway.
                let since = *c.left_since.get_or_insert(now);
                if in_car(&car_box(vehicle.at, vehicle.yaw, vehicle.half), flat(body.at)) && now - since < LEAVE_WAIT {
                    *walk = Walk::default();
                    continue;
                }
                match walk_on_foot(
                    &mut c.foot,
                    &pavement.0,
                    &town.solids,
                    &stood,
                    &mut runs.may_plan,
                    flat(body.at),
                    c.door,
                    DOOR,
                    now,
                    &mut walk,
                ) {
                    Walked::Arrived => {
                        info!("courier: arrived on foot at the door {:?}", c.door);
                        commands.entity(person).try_despawn();
                        c.part = Part::Parked;
                        c.parked_at = now;
                        hand_over(&mut c.bag, &mut bags);
                        *walk = Walk::default();
                    }
                    Walked::Stuck => {
                        // No way in, or three tries made: the bag goes back, and the courier goes back to the car.
                        info!("courier: no way on foot from {:?} to the door at {:?}; back to the car", flat(body.at), c.door);
                        return_bag(&mut c.bag, &mut bags);
                        c.part = Part::Back;
                        c.asked = 0.0;
                    }
                    Walked::Walking => {}
                }
            }
            Part::Back => {
                if busy && !seated {
                    // Getting out of the car: no way on foot until he is out.
                    *walk = Walk::default();
                    *pedals = Pedals { handbrake: true, ..default() };
                    continue;
                }
                if !seated {
                    // Back on foot to the side of the car that faces the door: never through the car itself.
                    let spot = beside_car(&town.solids, &stood, car_at, car_yaw, vehicle.half.x, c.door);
                    match walk_on_foot(
                        &mut c.foot,
                        &pavement.0,
                        &town.solids,
                        &stood,
                        &mut runs.may_plan,
                        flat(body.at),
                        spot,
                        ENTER,
                        now,
                        &mut walk,
                    ) {
                        Walked::Arrived => {
                            if now >= c.asked {
                                c.asked = now + ASK;
                                get_in.write(GetIn { who: person, car, seat: 0, force: false });
                            }
                        }
                        Walked::Stuck => {
                            // No way back to the car for good: he walks off away from it, on and on, and is taken away with the car only
                            // once nobody sees him.
                            let here = flat(body.at);
                            let goal = *c.away.get_or_insert_with(|| off_the_way(car_at, here));
                            let res = walk_on_foot(
                                &mut c.foot,
                                &pavement.0,
                                &town.solids,
                                &stood,
                                &mut runs.may_plan,
                                here,
                                goal,
                                DOOR,
                                now,
                                &mut walk,
                            );
                            if res != Walked::Walking {
                                c.away = Some(turn_off(here, goal));
                            }
                            if unseen(eye, here) {
                                info!("courier: no way back to the car from {here:?}; taken away out of sight");
                                commands.entity(car).try_despawn();
                                commands.entity(person).try_despawn();
                                gone.push(k);
                            }
                        }
                        Walked::Walking => {}
                    }
                    *pedals = Pedals { handbrake: true, ..default() };
                } else {
                    // In again: the car drives back along the route, and is taken away once nobody sees it.
                    c.line.reverse();
                    c.leg = 1;
                    c.part = Part::Leaving;
                    *walk = Walk::default();
                }
            }
            Part::Leaving => {
                *pedals = drive_pedals(&c.line, &mut c.leg, car_at, car_yaw, speed);
                let last = c.line.len() - 1;
                if c.leg == last && car_at.distance(c.line[last]) < STOP && speed.abs() < 1.0 {
                    if unseen(eye, car_at) {
                        info!("courier: back at the start, the car and the courier are taken away");
                        commands.entity(car).try_despawn();
                        commands.entity(person).try_despawn();
                        gone.push(k);
                    } else {
                        *pedals = Pedals { handbrake: true, ..default() };
                    }
                }
            }
            Part::Parked => {}
        }
        if c.part != before {
            info!("courier: {before:?} -> {:?} at person {:?} {:?}, car {:?}", c.part, flat(body.at), body.at, flat(vehicle.at));
        }
    }
    for k in gone.into_iter().rev() {
        info!(
            "courier: left the run, part {:?}, made {:?}, {:.0} s after it was made",
            runs.couriers[k].part,
            runs.couriers[k].made,
            now - runs.couriers[k].since
        );
        runs.couriers.swap_remove(k);
    }
}

// ---- raids acted out ---------------------------------------------------------------------------------------------------

/// Brings the police cars to the front, the officers out and in over the pavements, and the cars away. Each step waits for the stage the
/// rules have reached. An officer who finds no way in goes back to the car, and the car drives away with the crew.
fn raid(
    mut commands: Commands,
    clock: Res<Clock>,
    view: Option<Res<View>>,
    (town, pavement, traffic, mut roads): (Res<Town>, Res<Pavement>, Res<Traffic>, Local<Option<Roads>>),
    mut runs: ResMut<Runs>,
    (me, things): (Query<&Body, With<Player>>, Query<(Entity, &Body, Has<Person>), Or<(With<Vehicle>, With<Person>)>>),
    mut walkers: Query<(&Body, &mut Walk, Has<Seated>, Option<&Act>), With<Person>>,
    mut cars: Query<(&Body, &mut Pedals, &mut Vehicle), (With<Vehicle>, Without<Person>)>,
    mut get_in: MessageWriter<GetIn>,
    mut get_out: MessageWriter<GetOut>,
    mut people: MessageWriter<MakePerson>,
    mut made: MessageWriter<MakeCar>,
    mut alarm: MessageWriter<Alarm>,
    mut made_count: Local<u32>,
    (mut wallet, player, wanted, dead): (ResMut<Wallet>, Query<Entity, With<Player>>, Res<Wanted>, Query<(), With<Dead>>),
    (mut wishes, mut ends, mut takes): (MessageWriter<ArrestWish>, MessageWriter<ArrestEnd>, MessageWriter<TakeOver>),
) {
    let now = clock.seconds;
    let me = me.single().ok().map(|b| flat(b.at));
    let eye = view.map(|v| (v.eye, v.forward));
    let ground = |p: Vec2| town.solids.ground(p, 1.0, 0.0);
    if roads.is_none() {
        *roads = load_roads(&town.folder);
    }
    let mut gone_raids = vec![];
    let runs = &mut *runs;
    runs.now = runs.raids.first().map(|r| r.stage);
    // Everything standing on the street: cars and people, and whether each is a person.
    let bodies: Vec<(Entity, Vec2, bool)> = things.iter().map(|(e, b, person)| (e, flat(b.at), person)).collect();
    for (ri, raid) in runs.raids.iter_mut().enumerate() {
        let nothing_made = raid.cars.iter().all(|p| p.made.is_none());
        if now - raid.since > RAID_GIVE_UP || (nothing_made && !near(me, raid.door)) {
            info!("raid {}: given up at {:.0} s, nothing made: {nothing_made}", raid.front, now - raid.since);
            gone_raids.push(ri);
            continue;
        }
        let stage = raid.stage;
        // Every officer of the raid who is made by now is asked to arrest the player; the wish is made once.
        // The crew of the first car is the one sent after the player; the other car's crew goes in and searches.
        if let Some((_, crew)) = raid.cars.iter().find_map(|p| p.made)
            && wish_due(stage, wallet.dirty, near(me, raid.door), raid.wished)
            && let Ok(who) = player.single()
        {
            // The wished crew is the police's until the arrest is over (see `Duty::Arresting`).
            for (k, officer) in crew.into_iter().enumerate() {
                if let Some(p) = raid.cars.iter_mut().find(|p| p.made.is_some_and(|(_, c)| c == crew))
                    && p.duty[k] != Duty::Gone
                {
                    p.duty[k] = Duty::Arresting;
                }
                wishes.write(ArrestWish { officer, who });
            }
            raid.wished = true;
            raid.wished_crew = Some(crew);
            raid.wished_at = now;
        }
        if let Some(crew) = raid.wished_crew
            && let Some(p) = raid.cars.iter_mut().find(|p| p.made.is_some_and(|(_, c)| c == crew))
            && p.duty.contains(&Duty::Arresting)
            && release_due(wanted.stars, now - raid.wished_at, near(me, raid.door))
        {
            for (k, officer) in crew.into_iter().enumerate() {
                if p.duty[k] == Duty::Arresting {
                    p.duty[k] = Duty::ToCar;
                    ends.write(ArrestEnd { officer });
                }
            }
            // The player was arrested, the wish has landed and the stars are off again: the police take the dirty money they carry.
            if wanted.stars == 0 && now - raid.wished_at > WISH_LANDS && wallet.dirty > 0 {
                info!("raid {}: the police take ${} in dirty money from the player", raid.front, wallet.dirty);
                wallet.dirty = 0;
            }
            info!("raid {}: the arrest is over; the wished officers go back to their car", raid.front);
        }
        // The cars standing near the door: a walk to the door or the counter goes round them. A moving car is not in the way.
        let stood: Vec<Obb> = cars
            .iter()
            .filter(|(b, _, _)| b.velocity.length() < 0.5 && flat(b.at).distance(raid.door) < STAND_REACH)
            .map(|(b, _, _)| car_box(b.at, b.yaw, b.half))
            .collect();
        // The raid's own cars and officers are not in the way of its cars.
        let own: Vec<Entity> = raid.cars.iter().filter_map(|p| p.made).flat_map(|(c, crew)| [c, crew[0], crew[1]]).collect();
        for pi in 0..raid.cars.len() {
            if raid.cars[pi].done {
                continue;
            }
            // The other cars' stops (once they have one): this car keeps its distance from them (see `spot_fits`).
            let mut taken: Vec<Vec2> = raid
                .cars
                .iter()
                .enumerate()
                .filter(|(j, q)| *j != pi && !q.done && !q.line.is_empty())
                .filter_map(|(_, q)| q.line.last().copied())
                .collect();
            // A police car already standing by the front takes its place: the stop is the next free one.
            taken.extend(
                cars.iter()
                    .filter(|(b, _, v)| {
                        v.keeper == Keeper::Police && b.velocity.length() < 0.5 && flat(b.at).distance(raid.door) < STAND_REACH
                    })
                    .map(|(b, _, _)| flat(b.at)),
            );
            let p = &mut raid.cars[pi];
            let Some((car, crew)) = p.made else {
                // A place is chosen when there is none, or the one there is comes into sight; a new try is made each second.
                let seen = eye.is_some_and(|(e, f)| force::in_picture(e, f, p.spot, 90.0));
                if (p.line.is_empty() || seen) && now >= p.asked {
                    let mut seed = *made_count ^ (now * 1000.0) as u32;
                    match roads
                        .as_ref()
                        .and_then(|net| raid_spot(net, &traffic.street.graph, raid.door, eye, raid.since, now, &mut seed, &taken))
                    {
                        Some((spot, road)) => {
                            let stop = road.last().copied().unwrap_or(spot);
                            info!(
                                "raid {}: car {pi} comes from {spot:?} and stops at {stop:?}, {:.1} m from the door, {} points on the way",
                                raid.front,
                                stop.distance(raid.door),
                                road.len()
                            );
                            p.spot = spot;
                            p.yaw = heading(road.get(1).map_or(Vec2::Y, |n| *n - spot));
                            p.line = road;
                            p.leg = 1;
                        }
                        None => {
                            p.line.clear();
                            p.asked = now + 1.0;
                            info!("raid {}: no spot for a police car yet, out of sight of the player", raid.front);
                            // No room on the road for the second car after a while: one car comes.
                            if pi == 1 && now - raid.since > RAID_SPOT_WAIT {
                                info!("raid {}: no road to a free stop by the door for the second police car; one car comes", raid.front);
                                p.done = true;
                            }
                        }
                    }
                }
                if !p.line.is_empty() {
                    *made_count += 1;
                    let car = commands.spawn_empty().id();
                    let crew = [commands.spawn_empty().id(), commands.spawn_empty().id()];
                    // Out of the car's box by more than the walker's radius, so an officer does not start inside a car.
                    let side = Vec2::new(-p.yaw.cos(), p.yaw.sin()) * 1.6;
                    for (k, &who) in crew.iter().enumerate() {
                        commands.entity(who).try_insert(RaidOfficer);
                        *made_count += 1;
                        let at = if k == 0 { p.spot + side } else { p.spot - side };
                        people.write(MakePerson {
                            entity: who,
                            owner: OWNER,
                            role: Role::Officer,
                            seed: made_count.wrapping_mul(104_729),
                            at: Vec3::new(at.x, ground(at), at.y),
                            yaw: p.yaw,
                        });
                    }
                    made.write(MakeCar {
                        entity: car,
                        owner: OWNER,
                        model: POLICE_CAR.into(),
                        paint: POLICE_PAINT,
                        keeper: Keeper::Police,
                        at: Vec3::new(p.spot.x, ground(p.spot), p.spot.y),
                        yaw: p.yaw,
                        motion: Motion::Free,
                    });
                    p.made = Some((car, crew));
                    p.made_at = now;
                    p.asked = now;
                    info!("raid {}: car made at {:?} with officers {:?} and {:?}", raid.front, p.spot, crew[0], crew[1]);
                }
                continue;
            };
            let Ok((vehicle_body, mut pedals, mut vehicle)) = cars.get_mut(car) else { continue };
            let (car_at, car_yaw) = (flat(vehicle_body.at), vehicle_body.yaw);
            // What stands in the way ahead: the car brakes for it (see `drive_pedals_held`).
            let held = held_by(car_at, car_yaw, bodies.iter().filter(|b| !own.contains(&b.0)).map(|b| ((b.0, b.2), b.1)), 8.0, 1.8);
            let held_at = held.map(|h| h.0);
            let speed = flat(vehicle_body.velocity).dot(ahead(car_yaw));
            // Where each officer is, and whether they sit in the car. Nothing is done until all of them are made.
            let mut crew_at = [(Vec2::ZERO, false); 2];
            let mut all_made = true;
            for (k, &who) in crew.iter().enumerate() {
                match walkers.get(who) {
                    // A dead officer is no one the car waits for.
                    Ok((body, _, seated, _)) => crew_at[k] = (flat(body.at), seated || dead.get(who).is_ok()),
                    // A given-up officer who is gone from the city: the car goes without him, which is an error (see the leaving).
                    Err(_) if p.duty[k] == Duty::Gone => crew_at[k] = (Vec2::ZERO, true),
                    // Made a moment ago, and not in the city yet: wait for him.
                    Err(_) if !missing_for_good(p.made_at, now) => all_made = false,
                    // Made, and now missing: he has gone for good, so the car goes without him, once logged.
                    Err(_) => {
                        error!("raid {}: car {pi} officer {k} was made and is no longer in the city; the car goes without him", raid.front);
                        p.duty[k] = Duty::Gone;
                        crew_at[k] = (Vec2::ZERO, true);
                    }
                }
            }
            if !all_made {
                continue;
            }
            let ask = now >= p.asked + ASK;
            let last = p.line.len() - 1;
            let before = p.part;
            if p.given_up {
                // The crew never got in: the car stays where it is, and goes once nobody can see it.
                for who in crew {
                    if let Ok((_, mut walk, _, _)) = walkers.get_mut(who) {
                        *walk = Walk::default();
                    }
                }
                if unseen(eye, car_at) {
                    commands.entity(car).try_despawn();
                    for who in crew {
                        commands.entity(who).try_despawn();
                    }
                    info!("raid {}: car {pi} with its crew gone, out of sight", raid.front);
                    p.done = true;
                }
                *pedals = Pedals { handbrake: true, ..default() };
                continue;
            }
            if matches!(p.part, CarPart::Coming | CarPart::Leaving) && now - p.said >= 2.0 {
                p.said = now;
                let seen = if unseen(eye, car_at) { "unseen" } else { "seen" };
                let blocker = match held {
                    Some((d, (e, true))) => format!("person {e:?} {d:.1} m ahead"),
                    Some((d, (e, false))) => format!("car {e:?} {d:.1} m ahead"),
                    None => "nothing ahead".to_string(),
                };
                info!(
                    "raid {}: car {pi} ({:?}) {:?} at {:.1},{:.1}, {:.1} m/s, leg {} of {}, {:.1} m to the end, {seen}, {blocker}",
                    raid.front,
                    p.made.map(|(c, _)| c),
                    p.part,
                    car_at.x,
                    car_at.y,
                    speed,
                    p.leg,
                    last,
                    car_at.distance(p.line[last])
                );
            }
            match p.part {
                CarPart::Coming => {
                    // The car waits, quiet and with the handbrake on, until its crew is in: then the siren goes and it drives.
                    let boarded = all_in(&crew_at);
                    if boarded {
                        p.boarding = None;
                        vehicle.siren = true;
                        vehicle.lights = true;
                        if !p.siren_sounded {
                            p.siren_sounded = true;
                            alarm.write(Alarm {
                                at: Vec3::new(car_at.x, ground(car_at), car_at.y),
                                kind: AlarmKind::Siren,
                                by: None,
                                reach: 120.0,
                            });
                        }
                    } else {
                        vehicle.siren = false;
                        vehicle.lights = false;
                        // A wished officer is the police's until the arrest is over: the car waits for him, and does not give up.
                        if p.duty.contains(&Duty::Arresting) {
                            p.boarding = None;
                        } else {
                            let since = *p.boarding.get_or_insert(now);
                            if now - since >= BOARD_WAIT {
                                info!(
                                    "raid {}: car {pi} gives up: its crew is not in after {BOARD_WAIT} s, officers at {:?} and {:?}",
                                    raid.front, crew_at[0].0, crew_at[1].0
                                );
                                p.given_up = true;
                            }
                        }
                    }
                    *pedals = coming_pedals(boarded, || drive_pedals_held(&p.line, &mut p.leg, car_at, car_yaw, speed, held_at));
                    // Held for too long: the officers get out here, and walk (see `ARRIVAL_HELD`).
                    if let Some(held) = held_for(&mut p.held_since, boarded && held_at.is_some(), now).filter(|&s| s >= ARRIVAL_HELD) {
                        info!(
                            "raid {}: car {pi} held {held:.0} s on its way: the officers get out at {:.0},{:.0}",
                            raid.front, car_at.x, car_at.y
                        );
                        p.part = CarPart::Parked;
                        *pedals = Pedals { handbrake: true, ..default() };
                    }
                    if p.part == CarPart::Coming && boarded && p.leg == last && car_at.distance(p.line[last]) < STOP && speed.abs() < 1.0 {
                        // Only once the crew is in, as checked above: each officer is by his car.
                        for &(at, _) in &crew_at {
                            if at.distance(car_at) > BOARD_REACH {
                                error!("raid {}: car {pi} parks with an officer {:.1} m from it", raid.front, at.distance(car_at));
                            }
                        }
                        p.part = CarPart::Parked;
                        *pedals = Pedals { handbrake: true, ..default() };
                    }
                }
                CarPart::Parked => {
                    *pedals = Pedals { handbrake: true, ..default() };
                    vehicle.siren = false;
                    vehicle.lights = false;
                    // Only once the crew is in: a walk that failed (`stuck`) does not send the car off without them.
                    p.back = matches!(stage, Stage::CarryOut) && all_in(&crew_at);
                    if all_in(&crew_at) && (matches!(stage, Stage::Leave) || p.stuck) {
                        p.part = CarPart::Leaving;
                        p.line.reverse();
                        p.leg = 1;
                    }
                }
                CarPart::Leaving => {
                    vehicle.siren = true;
                    vehicle.lights = true;
                    // Once the crew is in, the car and its officers are the police's: oc-police drives them off and removes them unseen.
                    if all_in(&crew_at) {
                        if p.duty.contains(&Duty::Gone) {
                            error!("raid {}: car {pi} leaves with an officer given up", raid.front);
                        }
                        let dead_n = crew.iter().filter(|who| dead.get(**who).is_ok()).count();
                        let seated_n = crew.len() - dead_n;
                        takes.write(TakeOver { car, crew: crew.to_vec() });
                        info!("raid {}: car {pi} handed to the police with its officers (seated {seated_n}, dead {dead_n})", raid.front);
                        p.done = true;
                        continue;
                    }
                    *pedals = Pedals { handbrake: true, ..default() };
                }
            }
            let mut asked = false;
            for (k, &who) in crew.iter().enumerate() {
                let (at, seated) = crew_at[k];
                // Wished: the police's. Dead: nothing more to do.
                if p.duty[k] == Duty::Arresting || dead.get(who).is_ok() {
                    continue;
                }
                if p.duty[k] == Duty::Gone {
                    // Given up: walks off away from the door, on and on, and is removed only once nobody sees him.
                    let goal = *p.gone_at[k].get_or_insert_with(|| off_the_way(raid.door, at));
                    if let Ok((_, mut walk, seated_now, act)) = walkers.get_mut(who)
                        && !seated_now
                        && !getting_in_or_out(act)
                    {
                        let res = walk_on_foot(
                            &mut p.ways[k],
                            &pavement.0,
                            &town.solids,
                            &stood,
                            &mut runs.may_plan,
                            at,
                            goal,
                            DOOR,
                            now,
                            &mut walk,
                        );
                        if res != Walked::Walking {
                            p.gone_at[k] = Some(turn_off(at, goal));
                        }
                    }
                    if off_the_street(unseen(eye, at)) {
                        commands.entity(who).try_despawn();
                    }
                    continue;
                }
                let Ok((_, mut walk, _, act)) = walkers.get_mut(who) else { continue };
                let busy = getting_in_or_out(act);
                // The side of the police car that faces the door: where an officer gets in from.
                let enter = beside_car(&town.solids, &stood, car_at, car_yaw, vehicle_body.half.x, raid.door);
                let seat = k as u8;
                // Getting in or out: no way on foot until it is over, and then from where he stands.
                if busy && !seated {
                    *walk = Walk::default();
                    continue;
                }
                match p.part {
                    CarPart::Coming => {
                        if !seated {
                            let dist = walk_to(at, car_at, &mut walk);
                            if dist < GET_IN && ask {
                                asked = true;
                                get_in.write(GetIn { who, car, seat, force: false });
                            }
                        }
                    }
                    CarPart::Parked => {
                        if seated {
                            // Out they get, and go in, unless the stage has them come out again.
                            if matches!(stage, Stage::Arrive | Stage::GoIn | Stage::Search) && ask && !busy {
                                asked = true;
                                get_out.write(GetOut { who, dive: false });
                            }
                        } else {
                            // Each officer goes on his own duty: the rules' stage only says when the raid leaves.
                            let out = matches!(stage, Stage::CarryOut | Stage::Leave);
                            // Out of the door with the books: a box in both arms, until the officer gets in the car (it goes in with him).
                            if out && !p.carrying[k] && matches!(p.duty[k], Duty::Out | Duty::ToCar) {
                                p.carrying[k] = true;
                                commands.entity(who).try_insert(Carries { size: BOOKS_SIZE, colour: BOOKS_COLOUR });
                            }
                            match p.duty[k] {
                                Duty::ToDoor => match walk_on_foot(
                                    &mut p.ways[k],
                                    &pavement.0,
                                    &town.solids,
                                    &stood,
                                    &mut runs.may_plan,
                                    at,
                                    raid.door,
                                    DOOR,
                                    now,
                                    &mut walk,
                                ) {
                                    Walked::Arrived => {
                                        p.duty[k] = Duty::Inside;
                                        raid.at_door = true;
                                    }
                                    Walked::Stuck => {
                                        p.stuck = true;
                                        p.duty[k] = Duty::ToCar;
                                    }
                                    Walked::Walking => {}
                                },
                                Duty::Inside => match walk_on_foot(
                                    &mut p.ways[k],
                                    &pavement.0,
                                    &town.solids,
                                    &stood,
                                    &mut runs.may_plan,
                                    at,
                                    own_spot(raid.counter, raid.door, pi * 2 + k),
                                    DOOR,
                                    now,
                                    &mut walk,
                                ) {
                                    Walked::Arrived => p.duty[k] = Duty::Searching,
                                    Walked::Stuck => {
                                        p.stuck = true;
                                        p.duty[k] = Duty::ToCar;
                                    }
                                    Walked::Walking => {}
                                },
                                Duty::Searching => {
                                    *walk = Walk::default();
                                    if out || p.stuck {
                                        p.duty[k] = Duty::Out;
                                    }
                                }
                                Duty::Out => match walk_on_foot(
                                    &mut p.ways[k],
                                    &pavement.0,
                                    &town.solids,
                                    &stood,
                                    &mut runs.may_plan,
                                    at,
                                    raid.door,
                                    DOOR,
                                    now,
                                    &mut walk,
                                ) {
                                    Walked::Arrived => p.duty[k] = Duty::ToCar,
                                    Walked::Stuck => {
                                        p.stuck = true;
                                        p.duty[k] = Duty::ToCar;
                                    }
                                    Walked::Walking => {}
                                },
                                Duty::ToCar => match walk_on_foot(
                                    &mut p.ways[k],
                                    &pavement.0,
                                    &town.solids,
                                    &stood,
                                    &mut runs.may_plan,
                                    at,
                                    enter,
                                    GET_IN,
                                    now,
                                    &mut walk,
                                ) {
                                    Walked::Arrived => {
                                        p.stuck_since[k] = None;
                                        if p.carrying[k] {
                                            p.carrying[k] = false;
                                            commands.entity(who).try_remove::<Carries>();
                                        }
                                        if ask {
                                            asked = true;
                                            get_in.write(GetIn { who, car, seat, force: false });
                                        }
                                    }
                                    Walked::Stuck => {
                                        // No way from where he stands (other cars may stand in it): another try, from wherever he
                                        // is, for a while. Given up only after `CAR_PATIENCE` seconds.
                                        let since = *p.stuck_since[k].get_or_insert(now);
                                        if now - since < CAR_PATIENCE {
                                            p.ways[k] = None;
                                        } else {
                                            info!(
                                                "raid {}: an officer has no way to the car for good; he is taken away out of sight",
                                                raid.front
                                            );
                                            p.stuck = true;
                                            error!("raid {}: car {pi} officer {k} has no way back to the car and is given up", raid.front);
                                            p.duty[k] = Duty::Gone;
                                        }
                                    }
                                    Walked::Walking => {}
                                },
                                Duty::Gone | Duty::Arresting => {}
                            }
                        }
                    }
                    CarPart::Leaving => {
                        // The crew that is not in yet goes back to the car on foot, and gets in.
                        if !seated {
                            match walk_on_foot(
                                &mut p.ways[k],
                                &pavement.0,
                                &town.solids,
                                &stood,
                                &mut runs.may_plan,
                                at,
                                enter,
                                ENTER,
                                now,
                                &mut walk,
                            ) {
                                Walked::Arrived if ask => {
                                    asked = true;
                                    get_in.write(GetIn { who, car, seat, force: false });
                                }
                                Walked::Stuck => {
                                    error!("raid {}: car {pi} officer {k} has no way back to the car and is given up", raid.front);
                                    p.duty[k] = Duty::Gone;
                                }
                                _ => {}
                            }
                        }
                    }
                }
            }
            if p.part != before {
                info!(
                    "raid {}: car {pi} {:?} -> {:?} (officers at {:?} and {:?}, seated {} and {}, stage {:?})",
                    raid.front, before, p.part, crew_at[0].0, crew_at[1].0, crew_at[0].1, crew_at[1].1, stage
                );
            }
            if asked {
                p.asked = now;
            }
        }
        raid.cars.retain(|p| !p.done);
        if raid.cars.is_empty() {
            gone_raids.push(ri);
        }
    }
    for ri in gone_raids.into_iter().rev() {
        runs.raids.swap_remove(ri);
    }
}

/// Tells the rules which raids have an officer at the door, so that the officers may go in (see `police.rs`).
fn report_at_doors(runs: Res<Runs>, mut at_doors: ResMut<AtDoors>, mut crew_back: ResMut<CrewBack>) {
    at_doors.0 = runs.raids.iter().filter(|r| r.at_door).map(|r| r.front.clone()).collect();
    // The books are out and every car is parked with its crew in: the cars may leave at once (`Leave` in the rules).
    let before = std::mem::take(&mut crew_back.0);
    crew_back.0 =
        runs.raids.iter().filter(|r| !r.cars.is_empty() && r.cars.iter().all(|p| p.done || p.back)).map(|r| r.front.clone()).collect();
    for front in crew_back.0.iter().filter(|f| !before.contains(f)) {
        info!("raid {front}: crew back in the cars; the cars leave now");
    }
}

/// The arrest is over when the player has gone from the door, or once the wish has landed and the player is no longer wanted.
fn release_due(stars: u8, since_wish: f64, near: bool) -> bool {
    !near || (stars == 0 && since_wish > WISH_LANDS)
}

/// Whether a crew member who is not in the city has gone for good: a moment after the car and crew were made, he may still be on his way in.
fn missing_for_good(made_at: f64, now: f64) -> bool {
    now >= made_at + 1.0
}

/// The officers are inside, the player is at the front with dirty money on them, and nobody has asked yet.
fn wish_due(stage: Stage, dirty: i64, near: bool, asked: bool) -> bool {
    !asked && near && dirty > 0 && !matches!(stage, Stage::Arrive)
}

/// How long a car has stood held, counted from the first frame it was held; a car that is not held drops the count. None when not held.
fn held_for(held_since: &mut Option<f64>, held: bool, now: f64) -> Option<f64> {
    if !held {
        *held_since = None;
        return None;
    }
    Some(now - *held_since.get_or_insert(now))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stop_taken_by_a_parked_car_is_not_free_and_the_next_one_is() {
        let (graph, gap) = (Graph::default(), police_car_length() + GAP);
        let parked = [Vec2::new(88.0, 131.0)];
        assert!(!spot_fits(&graph, Vec2::new(88.49, 128.12), &parked, gap), "the stop beside a parked car is taken");
        assert!(spot_fits(&graph, Vec2::new(88.49, 120.0), &parked, gap), "the next stop, further off, is free");
    }

    #[test]
    fn every_frame_may_plan_one_way_on_foot() {
        // The flag starts spent (no frame has begun), and a frame frees it: a walker who is stuck can plan again in that frame.
        let mut runs = Runs::default();
        runs.new_frame();
        assert!(runs.may_plan, "a new frame may plan a way on foot");
        runs.may_plan = false;
        runs.new_frame();
        assert!(runs.may_plan, "and so does the next one, after one is spent");
    }

    #[test]
    fn a_wished_officer_is_released_once_the_player_is_not_wanted_or_gone() {
        assert!(!release_due(1, 0.0, true), "the wish is still on: the police keep him");
        assert!(!release_due(1, 5.0, true), "still wanted: the police keep him");
        assert!(release_due(0, 2.0, true), "no longer wanted, after the wish landed");
        assert!(!release_due(0, 0.5, true), "not yet: the wish has not landed");
        assert!(release_due(1, 0.0, false), "the player has gone from the door");
    }

    #[test]
    fn a_wish_comes_once_the_officers_are_in_and_there_is_dirty_money_on_the_player() {
        assert!(wish_due(Stage::GoIn, 500, true, false));
        assert!(!wish_due(Stage::Arrive, 500, true, false), "not before they are in");
        assert!(!wish_due(Stage::Search, 0, true, false), "nothing dirty, nothing to arrest for");
        assert!(!wish_due(Stage::Search, 500, false, false), "the player is far off");
        assert!(!wish_due(Stage::Leave, 500, true, true), "asked once only");
    }

    #[test]
    fn a_given_up_walker_is_removed_only_once_nobody_sees_him() {
        // The rule is about sight, not time: however long he has walked, a walker in view stays, and one out of view is removed.
        assert!(!off_the_street(false), "seen: he stays, however long he has walked");
        assert!(off_the_street(true), "unseen: removed");
    }

    #[test]
    fn a_given_up_walker_keeps_walking_on_from_where_he_stands() {
        let door = Vec2::new(10.0, 10.0);
        let away = off_the_way(door, Vec2::new(12.0, 10.0));
        assert!(away.x > 12.0 + OFF_WAY - 0.01, "he walks straight away from the door: {away:?}");
        assert!(off_the_way(door, door).is_finite(), "a walker at the door has a way off too");
        let next = turn_off(away, Vec2::new(12.0, 10.0));
        assert!((next.distance(away) - OFF_WAY).abs() < 0.01, "a step of OFF_WAY from where he stands: {next:?}");
        assert!((next - away).dot(Vec2::new(-1.0, 0.0)).abs() < 1e-3, "a quarter turn, not straight on towards the goal");
        assert_ne!(turn_off(next, away), next, "and on again");
    }

    #[test]
    fn a_car_whose_crew_is_not_in_gets_no_throttle() {
        let driving = || Pedals { drive: 1.0, steer: 0.0, handbrake: false };
        let waiting = coming_pedals(false, driving);
        assert_eq!(waiting.drive, 0.0, "no throttle before the crew is in");
        assert!(waiting.handbrake, "the handbrake stays on while the crew gets in");
        let going = coming_pedals(true, driving);
        assert_eq!(going.drive, 1.0, "once the crew is in it drives");
        assert!(!going.handbrake);
    }

    #[test]
    fn nobody_walks_while_getting_in_or_out_of_a_car() {
        assert!(getting_in_or_out(Some(&Act::GetOut)));
        assert!(getting_in_or_out(Some(&Act::GetIn)));
        assert!(!getting_in_or_out(Some(&Act::Move)));
        assert!(!getting_in_or_out(None));
    }

    #[test]
    fn a_police_car_keeps_its_length_and_two_metres_from_the_other_and_clear_of_zebras() {
        let spot = Vec2::new(5.0, 5.0);
        let gap = police_car_length() + GAP;
        assert!(gap > 2.0 * facts::of(POLICE_CAR).half().z, "a car's length and 2 m");
        assert!(spot.distance(Vec2::new(5.0, 5.0 + gap - 0.5)) < gap, "too close behind the other car");
        assert!(spot.distance(Vec2::new(5.0, 5.0 + gap + 0.5)) >= gap, "a car's length and 2 m behind is fine");
        assert!(
            (distance_to_segment(Vec2::new(0.0, 1.0), Vec2::new(-5.0, 0.0), Vec2::new(5.0, 0.0)) - 1.0).abs() < 1e-5,
            "a zebra's middle"
        );
        assert!((distance_to_segment(Vec2::new(9.0, 0.0), Vec2::new(-5.0, 0.0), Vec2::new(5.0, 0.0)) - 4.0).abs() < 1e-5, "past the end");
    }

    #[test]
    fn two_police_cars_of_a_raid_stop_apart_by_the_door_on_the_real_city_for_every_front_with_a_door() {
        let folder = oc_city::export::folder();
        if !folder.join("graph.json").is_file() {
            return;
        }
        let roads = load_roads(&folder).expect("the police roads of the city");
        let graph = Graph::read(&std::fs::read_to_string(folder.join("graph.json")).unwrap()).unwrap();
        let gap = police_car_length() + GAP;
        let mut both = 0;
        for shop in SHOPS.iter().filter(|s| crate::join::laundry_road::has_door(&folder, s.id)) {
            let door = door_of(&folder, shop.id, shop.counter);
            for start in 1..=4u32 {
                let mut seed = start;
                let Some((_, road1)) = raid_spot(&roads, &graph, door, None, 0.0, 0.0, &mut seed, &[]) else { continue };
                let first = *road1.last().unwrap();
                let Some((_, road2)) = raid_spot(&roads, &graph, door, None, 0.0, 0.0, &mut seed, &[first]) else {
                    // No free stop by the door for the second car: one car comes, which is allowed.
                    continue;
                };
                let second = *road2.last().unwrap();
                both += 1;
                assert!(
                    first.distance(door) <= STOP_REACH && second.distance(door) <= STOP_REACH,
                    "{}: stops {first:?}, {second:?} by the door",
                    shop.id
                );
                assert!(first.distance(second) >= gap, "{}: stops {first:?} and {second:?} are too close", shop.id);
                assert!(graph.junctions.iter().all(|j| j.at.distance(second) > JUNCTION_CLEAR), "{}: {second:?} is at a junction", shop.id);
                assert!(
                    graph.crossings.iter().all(|c| distance_to_segment(second, c.a, c.b) > ZEBRA_CLEAR),
                    "{}: {second:?} is at a zebra",
                    shop.id
                );
            }
        }
        assert!(both > 0, "some front on the real city gets two police cars by its door");
    }

    #[test]
    fn a_run_or_a_raid_only_starts_near_the_player() {
        assert!(near(Some(Vec2::ZERO), Vec2::new(100.0, 0.0)));
        assert!(!near(Some(Vec2::ZERO), Vec2::new(400.0, 0.0)), "too far");
        assert!(!near(None, Vec2::ZERO), "no player, nothing is acted out");
    }

    #[test]
    fn a_crew_member_missing_just_after_being_made_is_waited_for_but_one_missing_later_has_gone() {
        assert!(!missing_for_good(10.0, 10.5), "made a moment ago: not in the city yet, wait");
        assert!(missing_for_good(10.0, 11.0), "still missing a second on: gone for good, the car goes without him");
    }

    #[test]
    fn a_car_held_for_the_time_limit_gets_its_officers_out_and_one_that_moves_on_starts_the_count_again() {
        let mut since = None;
        assert_eq!(held_for(&mut since, true, 10.0), Some(0.0));
        assert!(
            held_for(&mut since, true, 10.0 + ARRIVAL_HELD - 0.5).is_some_and(|s| s < ARRIVAL_HELD),
            "half a second short of the limit: the officers wait"
        );
        assert!(held_for(&mut since, true, 10.0 + ARRIVAL_HELD).is_some_and(|s| s >= ARRIVAL_HELD), "at the limit: the officers get out");
        assert_eq!(held_for(&mut since, false, 31.0), None);
        assert_eq!(held_for(&mut since, true, 40.0), Some(0.0), "moving on resets the count");
    }
}
