//! `--headless --seconds N --seed S [--bot]`: the whole game without a window, a graphics card or sound, as fast as it goes. It
//! prints one JSON summary: who was there, what was said between the systems, and everything that looked wrong.

use crate::{
    bot::Bot,
    contract_messages,
    core::{Built, CORE, Fleet, Moves},
    doors::{Entering, Leaving},
    faults,
    game::{Game, Loader},
    player::{HEIGHT, RADIUS},
    sim::Knocked,
    smoke,
    timetable::{self, Timetable, spread},
};
use bevy::{prelude::*, time::TimeUpdateStrategy};
use oc_contract::*;
use oc_people::plugin::People as Crowd;
use oc_traffic::plugin::Traffic;
use oc_vehicles::wants::{Blast, HitCar};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, HashMap},
    path::PathBuf,
    time::{Duration, Instant},
};

/// Everything counted during the run.
#[derive(Resource)]
struct Tally {
    seconds: f64,
    limit: f32,
    seed: u64,
    out: Option<PathBuf>,
    started: Instant,
    played: Option<Instant>,
    frames: u64,
    messages: BTreeMap<&'static str, u64>,
    crimes: BTreeMap<String, u64>,
    /// Milliseconds of core's movement, one per frame.
    core: Vec<f32>,
    /// What is wrong, how often, and one example.
    problems: BTreeMap<&'static str, (u64, String)>,
    peak: BTreeMap<String, usize>,
    stars: u8,
    next_look: f64,
    ended: bool,
    /// Milliseconds of traffic, one per frame.
    traffic: Vec<f32>,
    /// Milliseconds of the crowd, one per frame.
    crowd: Vec<f32>,
    /// What has hit each vehicle so far.
    hurts: HashMap<Entity, Hurts>,
    /// Vehicles that burnt out, and by what.
    wrecks: Vec<Value>,
    /// Cars of traffic that stood for long without a reason that one can see.
    jams: Value,
    /// Where the player is to begin.
    start: Option<Vec2>,
    /// Walkers guided up from a bench, and since when they have been inside one.
    glides: BTreeMap<Entity, f64>,
}

/// A walker guided up from a bench (Motion::Guided) may stand inside the bench for the length of the glide: this long at most.
/// The glide takes 0.6 s; anyone still inside after this is stuck, and counts as in a wall.
const GLIDE_GRACE: f64 = 2.0;

/// Whether this look excuses someone inside a solid. Only a guided walker is excused, and only for `GLIDE_GRACE` seconds.
/// Once the guidance ends the excuse ends, so a walker who is free and still inside a solid is always a problem.
fn glide_excused(glides: &mut BTreeMap<Entity, f64>, who: Entity, guided: bool, in_wall: bool, now: f64) -> bool {
    if !guided {
        glides.remove(&who);
        return false;
    }
    if !in_wall {
        return false;
    }
    now - *glides.entry(who).or_insert(now) <= GLIDE_GRACE
}

/// What a vehicle has been through, to tell why it is a wreck.
#[derive(Default)]
struct Hurts {
    /// Whose it was when it was first hit.
    owner: &'static str,
    shots: u32,
    blasts: u32,
    crashes: u32,
    /// The hardest crash: how hard, into whom, and when.
    worst: (f32, &'static str, f64),
    told: bool,
}
impl Hurts {
    fn of(owner: &'static str) -> Hurts {
        Hurts { owner, ..default() }
    }
}

impl Tally {
    fn problem(&mut self, what: &'static str, example: impl FnOnce() -> String) {
        self.problems.entry(what).or_insert_with(|| (0, example())).0 += 1;
    }
}

fn count<M: Message>(mut news: MessageReader<M>, mut tally: ResMut<Tally>) {
    let n = news.read().count() as u64;
    if n > 0 {
        let name = std::any::type_name::<M>();
        *tally.messages.entry(name.rsplit("::").next().unwrap_or(name)).or_default() += n;
    }
}

/// Keeps a record of what hurts the vehicles.
fn count_hurts(
    mut tally: ResMut<Tally>,
    clock: Res<Clock>,
    mut crashes: MessageReader<Crash>,
    mut shots: MessageReader<HitCar>,
    mut blasts: MessageReader<Blast>,
    cars: Query<(Entity, &Body, &Owner), With<Vehicle>>,
) {
    let owner = |e: Entity| cars.get(e).map_or("something gone", |c| c.2.0);
    let hurts = &mut tally.hurts;
    for c in crashes.read() {
        for (me, other) in [(Some(c.car), c.other), (c.other, Some(c.car))] {
            let Some(me) = me else { continue };
            let h = hurts.entry(me).or_insert_with(|| Hurts::of(owner(me)));
            h.crashes += 1;
            if c.speed > h.worst.0 {
                h.worst = (c.speed, other.map_or("a wall", owner), clock.seconds);
            }
        }
    }
    for h in shots.read() {
        hurts.entry(h.car).or_insert_with(|| Hurts::of(owner(h.car))).shots += 1;
    }
    for b in blasts.read() {
        // Not the car that blew up itself.
        for (car, _, owner) in cars.iter().filter(|c| (1.5..12.0).contains(&c.1.at.distance(b.at))) {
            hurts.entry(car).or_insert_with(|| Hurts::of(owner.0)).blasts += 1;
        }
    }
}

fn count_crimes(mut news: MessageReader<Crime>, mut tally: ResMut<Tally>) {
    for c in news.read() {
        *tally.crimes.entry(format!("{:?}", c.kind)).or_default() += 1;
    }
}

fn round(v: f32) -> f64 {
    (v as f64 * 1000.0).round() / 1000.0
}

type People = (
    Entity,
    (&'static Person, &'static Act),
    &'static Body,
    &'static Owner,
    &'static Knocked,
    Option<&'static Seated>,
    Has<Dead>,
    Has<Entering>,
    Has<Leaving>,
);

/// One frame of one walker, kept only when `OC_TRACE` is set: where it is and what it does, and the nearest person and car.
#[derive(Clone)]
struct Step {
    frame: u64,
    second: f64,
    at: Vec3,
    velocity: Vec3,
    depth: f32,
    act: String,
    flags: String,
    near: String,
}

/// The last frames of every walker, and the first frame in which each one stood in a wall.
#[derive(Resource, Default)]
struct Trace {
    on: bool,
    frame: u64,
    rings: HashMap<Entity, std::collections::VecDeque<Step>>,
    flagged: std::collections::HashSet<Entity>,
    dumped: usize,
}

/// Records every walker each frame, then dumps the ring of the first six walkers that stand in a wall.
fn trace(
    mut trace: ResMut<Trace>,
    clock: Res<Clock>,
    town: Option<Res<Town>>,
    people: Query<(Entity, &Person, &Body, &Act, &Knocked, Has<Leaving>, Has<Entering>, Has<Seated>, Has<Dead>)>,
    cars: Query<(Entity, &Body), With<Vehicle>>,
) {
    if !trace.on {
        return;
    }
    let Some(town) = town else { return };
    trace.frame += 1;
    let frame = trace.frame;
    if frame % 600 == 1 {
        eprintln!("TRACE alive at frame {frame}, {} walkers", people.iter().count());
    }
    let snapshot: Vec<(Entity, Vec3, Vec3)> = people.iter().map(|(e, _, b, ..)| (e, b.at, b.velocity)).collect();
    let car_at: Vec<(Entity, Vec3)> = cars.iter().map(|(e, b)| (e, b.at)).collect();
    for (entity, person, body, act, knocked, leaving, entering, seated, dead) in &people {
        if !body.at.is_finite() {
            continue;
        }
        let p = Vec2::new(body.at.x, body.at.z);
        let low = body.at.y + 0.45;
        let high = body.at.y + HEIGHT - 0.1;
        let (_, hit) = town.solids.slide(p, RADIUS - 0.1, low, high);
        let depth = town.solids.slide(p, RADIUS - 0.1, low, high).0.distance(p);
        let nearest_person = snapshot.iter().filter(|(e, ..)| *e != entity).map(|(_, at, _)| at.distance(body.at)).fold(f32::MAX, f32::min);
        let nearest_car = car_at.iter().map(|(_, at)| at.distance(body.at)).fold(f32::MAX, f32::min);
        let near = format!("person {nearest_person:.2} m, car {nearest_car:.2} m, role {:?}", person.role);
        let flags = format!(
            "leaving {leaving} entering {entering} seated {seated} dead {dead} limp {} knocked-leaving {:?}",
            knocked.limp, knocked.leaving
        );
        let step = Step { frame, second: clock.seconds, at: body.at, velocity: body.velocity, depth, act: format!("{act:?}"), flags, near };
        let in_wall = !dead && !entering && !knocked.limp && *act != Act::Sit && !seated && hit.is_some();
        let first = in_wall && trace.flagged.insert(entity);
        let room = trace.dumped < 6;
        let ring = trace.rings.entry(entity).or_default();
        ring.push_back(step);
        if ring.len() > 40 {
            ring.pop_front();
        }
        let dump: Option<Vec<Step>> = (first && room).then(|| ring.iter().cloned().collect());
        if let Some(ring) = dump {
            trace.dumped += 1;
            let born = ring.first().map(|s| s.frame);
            eprintln!(
                "TRACE walker {entity} {:?} first in a wall at frame {frame}, second {:.2}; ring starts at frame {born:?}",
                person.role, clock.seconds
            );
            for s in &ring {
                eprintln!(
                    "TRACE   f{} t{:.2} at [{:.3} {:.3} {:.3}] v [{:.2} {:.2} {:.2}] depth {:.3} act {} | {} | {}",
                    s.frame, s.second, s.at.x, s.at.y, s.at.z, s.velocity.x, s.velocity.y, s.velocity.z, s.depth, s.act, s.flags, s.near
                );
            }
        }
    }
    trace.rings.retain(|e, _| people.contains(*e));
}

/// Looks for broken states twice a second, and ends the run.
fn watch(
    mut tally: ResMut<Tally>,
    clock: Res<Clock>,
    moves: Res<Moves>,
    loader: Option<Res<Loader>>,
    game: Option<Res<Game>>,
    fleet: Option<Res<Fleet>>,
    (wanted, wallet, town, bot, traffic, crowd): (
        Res<Wanted>,
        Res<Wallet>,
        Option<Res<Town>>,
        Option<Res<Bot>>,
        Option<Res<Traffic>>,
        Option<Res<Crowd>>,
    ),
    people: Query<People>,
    cars: Query<(Entity, &Body, &Vehicle, &Motion, &Owner, &Built)>,
    motions: Query<&Motion>,
    vehicles: Query<&Vehicle>,
    mut table: Option<ResMut<Timetable>>,
    mut teleport: MessageWriter<Teleport>,
    mut exit: MessageWriter<AppExit>,
) {
    if tally.ended {
        return;
    }
    if let Some(table) = &mut table {
        table.close(clock.seconds, tally.played.is_some());
    }
    let late = tally.started.elapsed().as_secs_f32() > tally.limit;
    let failed = loader.as_ref().is_some_and(|l| l.error.is_some());
    let (Some(game), Some(fleet), Some(town)) = (game, fleet, town) else {
        if late || failed || loader.is_none() {
            tally.problem("the city never loaded", String::new);
            finish(&mut tally, &clock, json!({}), Value::Null, &mut exit);
        }
        return;
    };
    tally.played.get_or_insert_with(Instant::now);
    if let Some(at) = tally.start.take_if(|_| people.contains(game.me)) {
        teleport.write(Teleport { who: game.me, at: Vec3::new(at.x, town.solids.ground(at, 1.0, 0.2), at.y), yaw: 0.0 });
    }
    tally.frames += 1;
    tally.core.push(moves.took.as_secs_f32() * 1000.0);
    tally.traffic.push(traffic.as_ref().map_or(0.0, |t| t.took.as_secs_f32() * 1000.0));
    tally.crowd.push(crowd.map_or(0.0, |c| c.took.as_secs_f32() * 1000.0));
    tally.stars = tally.stars.max(wanted.stars);
    if clock.seconds >= tally.next_look {
        tally.next_look = clock.seconds + 0.5;
        let mut now: BTreeMap<String, usize> = BTreeMap::new();
        for (entity, (person, act), body, owner, knocked, seated, dead, entering, leaving) in &people {
            *now.entry(format!("{act:?} {}", if seated.is_some() { "in cars" } else { "on foot" })).or_default() += 1;
            *now.entry(format!("{:?}", person.role)).or_default() += 1;
            *now.entry(format!("people of {}", owner.0)).or_default() += 1;
            if !body.at.is_finite() || !body.velocity.is_finite() || !body.yaw.is_finite() {
                tally.problem("a person is nowhere", || format!("{entity} {body:?}"));
                continue;
            }
            if let Some(s) = seated {
                if !vehicles.get(s.car).is_ok_and(|v| v.seats[s.seat as usize & 3] == Some(entity)) {
                    tally.problem("seated without a seat", || format!("{entity} in {}", s.car));
                }
                continue;
            }
            let p = Vec2::new(body.at.x, body.at.z);
            let low = body.at.y + 0.45;
            let guided = motions.get(entity).is_ok_and(|m| *m == Motion::Guided);
            let was_gliding = tally.glides.contains_key(&entity);
            let hit = if !dead && !entering && !knocked.limp && *act != Act::Sit {
                town.solids.slide(p, RADIUS - 0.1, low, body.at.y + HEIGHT - 0.1).1
            } else {
                None
            };
            let excused = glide_excused(&mut tally.glides, entity, guided, hit.is_some(), clock.seconds);
            if was_gliding && !guided && std::env::var_os("OC_TRACE").is_some() {
                eprintln!(
                    "TRACE glide over: {entity} at {} act {act:?} motion free, in a wall {} t {:.2}",
                    body.at,
                    hit.is_some(),
                    clock.seconds
                );
            }
            if excused && std::env::var_os("OC_TRACE").is_some() && !was_gliding {
                eprintln!("TRACE glide excused: {entity} at {} act {act:?} guided up inside a solid, t {:.2}", body.at, clock.seconds);
            }
            if let Some(hit) = hit.filter(|_| !excused) {
                tally.problem("a person stands in a wall", || {
                    format!(
                        "{:?} of {} at {} act {act:?} hit {hit:?} vel {:?} leaving {leaving} knocked {:?} t {:.1}",
                        person.role, owner.0, body.at, body.velocity, knocked.leaving, clock.seconds
                    )
                });
            }
            if body.at.y < oc_water::water::bottom(p) - 0.5 || body.at.y > 400.0 {
                tally.problem("a person is under or over the city", || format!("{:?} of {} at {}", person.role, owner.0, body.at));
            }
        }
        for (entity, body, vehicle, motion, owner, built) in &cars {
            *now.entry("cars".into()).or_default() += 1;
            *now.entry(format!("cars of {}", owner.0)).or_default() += 1;
            *now.entry(format!("cars {motion:?}")).or_default() += 1;
            if !body.at.is_finite() || !body.velocity.is_finite() || !body.yaw.is_finite() {
                tally.problem("a car is nowhere", || format!("{entity} {body:?}"));
                continue;
            }
            for (seat, who) in vehicle.seats.iter().enumerate() {
                if let Some(who) = who
                    && people.get(*who).is_err()
                {
                    tally.problem("a seat holds nobody", || format!("{entity} seat {seat}"));
                }
            }
            if vehicle.shape <= 0.0 {
                let tally = &mut *tally;
                let h = tally.hurts.entry(entity).or_insert_with(|| Hurts::of(owner.0));
                if !std::mem::replace(&mut h.told, true) {
                    tally.wrecks.push(json!({
                        "car": vehicle.model, "of": h.owner, "seconds": clock.seconds.round(), "at": [body.at.x.round(), body.at.z.round()],
                        "shots": h.shots, "blastsNear": h.blasts, "crashes": h.crashes,
                        "worstCrash": { "speed": round(h.worst.0), "into": h.worst.1, "seconds": h.worst.2.round() },
                    }));
                }
            }
            let model = &fleet.models[built.model];
            let half = model.half() - 0.25;
            let ahead = Vec2::new(body.yaw.sin(), body.yaw.cos());
            let at = Vec2::new(body.at.x, body.at.z);
            if let Some(c) = town.solids.rect_contact(at, ahead, half, body.at.y + 0.5, body.at.y + 1.2) {
                tally.problem("a car stands in a wall", || format!("{} of {} at {}, {c:?}", vehicle.model, owner.0, body.at));
            }
        }
        for (name, n) in now {
            let peak = tally.peak.entry(name).or_default();
            *peak = (*peak).max(n);
        }
    }
    if late {
        let (at, limit) = (clock.seconds, tally.limit);
        tally.problem("out of time", || format!("{at:.0} game seconds after {limit} real ones"));
    }
    if late || clock.seconds >= tally.seconds {
        let player = people.get(game.me).ok();
        let stood = traffic.map_or(Value::Null, |t| json!({ "times": t.jams.1, "first": t.jams.0 }));
        let end = json!({
            "people": people.iter().count(),
            "dead": people.iter().filter(|p| p.6).count(),
            "seated": people.iter().filter(|p| p.5.is_some()).count(),
            "cars": cars.iter().count(),
            "carsOfCore": cars.iter().filter(|c| c.4.0 == CORE).count(),
            "wrecks": cars.iter().filter(|c| c.2.shape <= 0.0).count(),
            "wanted": wanted.stars,
            "cash": wallet.cash,
            "player": player.map(|p| json!({ "at": p.2.at.to_array(), "dead": p.6, "inCar": p.5.is_some() })),
            "hits": game.hits,
            "bot": bot.map(|b| json!({ "did": b.did, "walkedM": b.walked.round(), "drivenM": b.driven.round() })),
        });
        let table = table.map_or(Value::Null, |mut t| t.report());
        tally.jams = stood;
        finish(&mut tally, &clock, end, table, &mut exit);
    }
}

fn finish(tally: &mut Tally, clock: &Clock, end: Value, table: Value, exit: &mut MessageWriter<AppExit>) {
    tally.ended = true;
    let errors = smoke::errors();
    let [core, traffic, crowd] = [&mut tally.core, &mut tally.traffic, &mut tally.crowd].map(|ms| spread(std::mem::take(ms)));
    let real = tally.played.map_or(0.0, |p| p.elapsed().as_secs_f32());
    let faults = faults::report();
    let pass = errors.is_empty() && faults.is_empty() && tally.problems.is_empty();
    let problems: Vec<Value> =
        tally.problems.iter().map(|(what, (times, example))| json!({ "what": what, "times": times, "example": example })).collect();
    let report = json!({
        "schema": "opencity-bevy.headless.v1",
        "version": env!("CARGO_PKG_VERSION"),
        "pass": pass,
        "seed": tally.seed,
        "gameSeconds": round(clock.seconds as f32),
        "realSeconds": round(real),
        "frames": tally.frames,
        "timesRealTime": round(clock.seconds as f32 / real.max(1e-3)),
        "coreMs": core,
        "trafficMs": traffic,
        "peopleMs": crowd,
        "timeTable": table,
        "messages": tally.messages,
        "crimes": tally.crimes,
        "mostStars": tally.stars,
        "most": tally.peak,
        "wrecks": tally.wrecks,
        "stoodForLong": tally.jams,
        "end": end,
        "problems": problems,
        "errors": errors,
        "engineFaults": faults,
    });
    if let Some(path) = &tally.out
        && let Err(e) = std::fs::write(path, format!("{report:#}\n"))
    {
        eprintln!("{}: {e}", path.display());
    }
    println!("{report:#}");
    if !pass {
        // Say on stderr which checks failed, so that the exit status is not the only word.
        eprintln!(
            "headless: failed: {}",
            json!({ "problems": problems, "errors": report["errors"], "engineFaults": report["engineFaults"] })
        );
    }
    exit.write(if pass { AppExit::Success } else { AppExit::error() });
}

pub struct HeadlessPlugin {
    /// Game seconds to play.
    pub seconds: f32,
    pub seed: u64,
    /// Game frames a second; the run itself goes as fast as it can.
    pub fps: f32,
    /// Real seconds before it gives up.
    pub limit: f32,
    pub out: Option<PathBuf>,
    /// Where the player begins instead of at home.
    pub at: Option<Vec2>,
}

impl Plugin for HeadlessPlugin {
    fn build(&self, app: &mut App) {
        let hard = Duration::from_secs_f32(self.limit + 20.0);
        std::thread::spawn(move || {
            std::thread::sleep(hard);
            eprintln!("headless: hung, giving up after {hard:?}");
            std::process::exit(3);
        });
        // The bot has no hands for locks.
        app.insert_resource(oc_theft::wants::NoGuards(true))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(1.0 / self.fps.clamp(10.0, 240.0))))
            .insert_resource(Tally {
                seconds: self.seconds as f64,
                limit: self.limit,
                seed: self.seed,
                out: self.out.clone(),
                started: Instant::now(),
                played: None,
                frames: 0,
                messages: BTreeMap::new(),
                crimes: BTreeMap::new(),
                core: Vec::new(),
                problems: BTreeMap::new(),
                peak: BTreeMap::new(),
                stars: 0,
                next_look: 0.0,
                ended: false,
                traffic: Vec::new(),
                crowd: Vec::new(),
                hurts: HashMap::new(),
                wrecks: Vec::new(),
                jams: Value::Null,
                start: self.at,
                glides: BTreeMap::new(),
            });
        macro_rules! counters {
            ($($m:ident),*) => {{ $(app.add_systems(PostUpdate, count::<$m>);)* }};
        }
        // The bot, if there is one. What only this report needs is not the game's.
        timetable::claim(app, "bot");
        contract_messages!(counters);
        app.insert_resource(Trace { on: std::env::var_os("OC_TRACE").is_some(), ..default() });
        app.add_systems(PostUpdate, (count_crimes, count_hurts)).add_systems(Last, (trace, watch).chain());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A guided walker inside a solid is excused for the glide, and only that long; a stuck one is still a problem.
    #[test]
    fn a_guided_walker_in_a_solid_is_excused_for_two_seconds_only() {
        let mut world = World::new();
        let (who, other) = (world.spawn_empty().id(), world.spawn_empty().id());
        let mut glides = BTreeMap::new();
        // Guided up from the bench, inside it: excused from the first look, and for the 0.6 s glide.
        assert!(glide_excused(&mut glides, who, true, true, 10.0));
        assert!(glide_excused(&mut glides, who, true, true, 10.6));
        assert!(glide_excused(&mut glides, who, true, true, 12.0), "two seconds is still the glide");
        assert!(!glide_excused(&mut glides, who, true, true, 12.1), "stuck for longer than the glide is a problem");
        // Not guided and in a solid: never excused, the walk is stuck (this is the stuck-glide case).
        assert!(!glide_excused(&mut glides, other, false, true, 10.0));
        // Guided but out of the solid: nothing to excuse.
        assert!(!glide_excused(&mut glides, other, true, false, 10.0));
    }

    /// When the guidance ends, the excuse ends: a free walker inside a solid is a problem at once.
    #[test]
    fn the_excuse_ends_with_the_glide() {
        let mut world = World::new();
        let who = world.spawn_empty().id();
        let mut glides = BTreeMap::new();
        assert!(glide_excused(&mut glides, who, true, true, 5.0));
        assert!(!glide_excused(&mut glides, who, false, true, 5.3), "free now, so no excuse");
        assert!(!glides.contains_key(&who), "the glide is over");
        // Guided again later starts the count afresh.
        assert!(glide_excused(&mut glides, who, true, true, 20.0), "a new glide gets its own two seconds");
    }
}
