//! The places and the street that the Hacking app reaches: the back rooms of the shops that have a safe, put where the rooms stand in the
//! town; the cars, crossings, cash machines and lamps near the player, found only while the phone is open. The app itself, its
//! connections and their rules are in `oc-hacking`. This module carries out what a hack does to the world: a car's lock, alarm,
//! engine, boot and horn, a stop on the road, a crossing held, and a block of lamps out.

use crate::join::laundry_road::{flat, walk_to};
use crate::join::rooms::Rooms;
use bevy::prelude::*;
use oc_bodywork::{BONNET, BOOT, wants::OpenPanel};
use oc_cash::places::MACHINES;
use oc_contract::{
    Alarm, AlarmKind, Body, Clock, Dead, GetIn, GetOut, Hacked, Hint, Keeper, Motion, Owner, Person, Phase, PlaySound, Player, Release,
    Role, Seated, Town, Unstarted, Vehicle, Walk,
};
use oc_economy::backroom::BACKS;
use oc_figures::wants::Glance;
use oc_hacking::{
    cameras::Camera as HackCamera,
    gear::Tool,
    plugin::{Blocked, HELD_REACH, Hacks, Installation, Installed, Open, Summon, act_name},
    session::Told,
    target::{Act, Axis as HackAxis, Kind, Target},
    world::What,
};
use oc_missions::wants::{AppOpened, PhoneApp, PhoneApps};
use oc_theft::{locks::Tracker, wants::Guarded};
use oc_traffic::{
    signals::Hold,
    wants::{Axis, SignalHold, Signals, WaitThere},
};

const APP: &str = "hacking";
/// Metres from the player within which a car, a crossing, a cash machine or a lamp is in the phone's list.
const NEAR: f32 = 30.0;
/// How far a car with somebody at the wheel is still named in the menu, greyed, when it cannot be stopped from here.
const LOOKS_FROM: f32 = 40.0;
/// How squarely a car must be in front of the player to be in sight: the cosine of about 57 degrees either side of the way they face.
const SIGHT: f32 = 0.55;
/// Metres from a lamp that is hacked within which the lamps are out with it.
pub const BLOCK: f32 = 45.0;
/// Seconds a car's boot is held open for the player, and a crossing kept to a hack's light.
const BOOT_OPEN: f32 = 40.0;
const HOLD: f32 = 20.0;
/// The longest a car on the road waits for its driver, who gets out, looks at the engine and gets back in. Traffic ends the wait as
/// soon as the driver is back at the wheel; this is the ceiling for a driver who cannot come back (dead, arrested, gone).
const STOP_WAIT: f32 = 90.0;
/// The driver's part: seconds to get out before giving up on it, the look at the engine, and seconds to get back in.
const GETS_OUT: f64 = 4.0;
const LOOKS_AT_ENGINE: f64 = 6.0;
const GETS_IN: f64 = 8.0;
/// Seconds the driver waits for the bonnet to shut before getting in, at most (it shuts in about `HAND` s once let go).
const SHUTS_FOR: f64 = 3.0;
/// A car stopped on the road brakes on its own: nothing drives it once its driver is out, and a free car with nobody at the wheel
/// only coasts. Its speed falls off by this rate a second (from 4 m/s it stands in about 3 s), for `BRAKES_FOR` seconds at most.
const BRAKE_RATE: f32 = 1.2;
const BRAKES_FOR: f64 = 6.0;
/// The horn that a hacked car sounds to draw its owner out.
const HORN: &str = "horn_short";
/// The horn sounds for this long, one short blast after another: the sample is a second or so, and nothing stops it early.
const HORN_FOR: f64 = 8.0;
/// From one blast to the next.
const HORN_EVERY: f64 = 1.2;
/// Seconds a passer-by looks at what a hack has shown them, and how far from a lamp that has gone out they look up at it, and how high
/// the lamp is.
const LOOK: f64 = 4.0;
const LOOKS_UP_FROM: f32 = 14.0;
const LAMP_HEIGHT: f32 = 6.0;
/// The horn: passers-by within `HEARS_FROM` of the car turn to it; its owner is the nearest passer-by within `OWNER_FROM`, who walks out
/// after `COMES_OUT` seconds, stands beside the car for `LOOK` seconds, and walks back to where they were. While they walk they are
/// `WALKER`'s, so the crowd leaves them alone; `Release` gives them back to the crowd. The horn sample plays on: nothing can stop it yet.
const HEARS_FROM: f32 = 25.0;
const OWNER_FROM: f32 = 60.0;
const COMES_OUT: f64 = 2.0;
const WALKER: &str = "hacking";
const CROWD: &str = "people";

/// The first target ids of the street, by kind. Places use 1 to 99; each car takes eight ids (one for each of its acts).
const LAMPS: u32 = 1 << 19;
const SIGNALS: u32 = 1 << 20;
const CASH: u32 = 1 << 21;
const CARS: u32 = 1 << 24;
/// What a car's own ids stand for, added to its id.
const PARKED: u32 = 0;
const ENGINE: u32 = 1;
const LURE: u32 = 2;
const BOOTED: u32 = 3;
const STOP: u32 = 4;

/// A car on the road was stopped by a hack: its driver gets out and looks at the engine.
#[derive(Message, Clone, Copy, Debug)]
pub struct CarStopped {
    pub car: Entity,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Leave {
    Out,
    ToEngine,
    Look,
    /// Waits for the bonnet to shut, if it was open, before getting in.
    Shut,
    Back,
}

/// A stopped car's driver, while they are out of it.
#[derive(Clone, Copy, Debug)]
struct Driver {
    car: Entity,
    who: Entity,
    stage: Leave,
    until: f64,
    /// The model has a bonnet panel: the driver opens it and looks at the engine. Otherwise they look at a front tyre.
    bonnet: bool,
}

#[derive(Resource, Default)]
pub struct Stopping(Option<Driver>);

/// On a car that has been stopped on the road, until `until`: see `BRAKE_RATE`.
#[derive(Component)]
struct StopBrake {
    until: f64,
}

impl Stopping {
    /// The driver who is out of a stopped car and on their way to its bonnet, for the play harness to follow.
    pub fn driver(&self) -> Option<Entity> {
        self.0.as_ref().map(|d| d.who)
    }
}

/// The point in front of the car where its driver stands to look at the engine.
pub fn bonnet(car: Vec2, yaw: f32) -> Vec2 {
    car + flat_ahead(yaw) * 2.5
}

/// Where the driver stands to look at a car that has no bonnet to open: round the front corner, by the near wheel.
fn corner(car: Vec2, yaw: f32) -> Vec2 {
    car + flat_ahead(yaw) * 2.2 + side(yaw) * 1.2
}

/// The front tyre on the driver's side, which the driver looks at from the corner when there is no bonnet.
fn tyre(car: Vec2, yaw: f32) -> Vec2 {
    car + flat_ahead(yaw) * 1.4 + side(yaw) * 0.9
}

fn side(yaw: f32) -> Vec2 {
    Vec2::new(yaw.cos(), -yaw.sin())
}

fn flat_ahead(yaw: f32) -> Vec2 {
    Vec2::new(yaw.sin(), yaw.cos())
}

/// A car's horn was sounded by a hack, at `at`.
#[derive(Message, Clone, Copy, Debug)]
pub struct Honk {
    pub car: Entity,
    pub at: Vec3,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Stage {
    Out,
    ToCar,
    Look,
    Back,
}

/// The owner of a hacked car's horn, on the way out, and where they stand and go back to.
#[derive(Clone, Copy, Debug)]
struct Walker {
    owner: Entity,
    car: Vec2,
    stop: Vec2,
    home: Vec2,
    stage: Stage,
    until: f64,
}

/// The horn's owner, while one walks out. Nobody else is walking out at once.
#[derive(Resource, Default)]
pub struct Honking(Option<Walker>);

/// The point an owner stops at: beside the car, on the side they come from.
pub fn beside(car: Vec2, owner: Vec2) -> Vec2 {
    car + (owner - car).normalize_or_zero() * 1.5
}

/// The glances that the hacks have put on passers-by, and the time at which each is taken away again.
#[derive(Resource, Default)]
pub struct Glances {
    seen: usize,
    until: Vec<(Entity, f64)>,
}

/// The people on foot who are within `reach` of `centre`, nearest first. The people are `(who, where)` on the ground.
pub fn passers(on_foot: &[(Entity, Vec2)], centre: Vec2, reach: f32) -> Vec<Entity> {
    let mut near: Vec<(f32, Entity)> =
        on_foot.iter().filter_map(|(e, at)| Some((at.distance(centre), *e)).filter(|(d, _)| *d <= reach)).collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    near.into_iter().map(|(_, e)| e).collect()
}

/// Takes away the glances whose time has come, from whoever is still there.
fn let_go(commands: &mut Commands, glances: &mut Glances, now: f64) {
    glances.until.retain(|(e, until)| {
        if now < *until {
            return true;
        }
        if let Ok(mut who) = commands.get_entity(*e) {
            who.try_remove::<Glance>();
        }
        false
    });
}

/// The blocks that are out for a hack: the target it was hacked as, the place it was hacked at, and when (the clock's seconds).
#[derive(Resource, Clone, Debug, Default)]
pub struct Blackout(pub Vec<(u32, Vec2, f64)>);

/// How long a block takes to go out in the picture, from the moment of the hack.
pub const FADE: f64 = 0.5;

/// Whether a lamp at `at` is out for a block that is hacked.
pub fn dark(blackout: &Blackout, at: Vec2) -> bool {
    blackout.0.iter().any(|(_, centre, _)| centre.distance(at) <= BLOCK)
}

/// The blocks for the look: the newest four, each as centre (x, z), its reach, and how far out it is at `now` (0 to 1, fading in).
pub fn blocks(blackout: &Blackout, now: f64) -> [Vec4; 4] {
    let mut out = [Vec4::ZERO; 4];
    let newest = blackout.0.len().saturating_sub(out.len());
    for (slot, (_, centre, since)) in blackout.0[newest..].iter().enumerate() {
        let amount = ((now - since) / FADE).clamp(0.0, 1.0) as f32;
        out[slot] = Vec4::new(centre.x, centre.y, BLOCK, amount);
    }
    out
}

/// The look is told which blocks are out: only when they change.
fn blocks_out(blackout: Res<Blackout>, clock: Res<Clock>, live: Option<ResMut<crate::look::Live>>) {
    let Some(mut live) = live else { return };
    let next = blocks(&blackout, clock.seconds);
    if live.blocks != next {
        live.blocks = next;
    }
}

/// The Hacking app on the phone, and the world's things that a hack changes.
pub struct HackingGlue;
impl Plugin for HackingGlue {
    fn build(&self, app: &mut App) {
        app.init_resource::<Blackout>()
            .init_resource::<Near>()
            .init_resource::<LastStop>()
            .add_message::<HackDone>()
            .add_message::<Hacked>()
            .add_message::<Honk>()
            .add_message::<CarStopped>()
            .init_resource::<HornPlay>()
            .init_resource::<Honking>()
            .init_resource::<Stopping>()
            .add_systems(
                Update,
                (
                    row,
                    forward.before(nearby),
                    install.run_if(resource_exists::<Rooms>).before(nearby),
                    nearby.run_if(resource_exists::<Rooms>).before(oc_hacking::plugin::serve),
                    // The hack's message is read in the frame it is written: `nearby` drops the installation once the phone is shut.
                    landed.after(oc_hacking::plugin::announce),
                    effects.after(landed),
                    lamps_out.after(effects),
                    blocks_out.after(lamps_out),
                    look_up.after(effects),
                    honk.after(effects),
                    driver_out.after(effects),
                    horn.after(effects),
                    brake_stops.after(effects),
                    prompt,
                    help_line.after(landed),
                    screen,
                ),
            )
            .init_resource::<Glances>()
            .add_systems(Update, (summon.in_set(Phase::React).run_if(resource_exists::<Hacks>), watch_driver));
    }
}

/// Diagnostic for a car stop: the car it landed on and whoever is at its wheel. Every change of who sits there, and of what moves
/// them, is logged with the clock, and so is every GetIn, GetOut and Release that is sent, so that a way out and back in can be read.
#[allow(clippy::type_complexity)]
fn watch_driver(
    last: Res<LastStop>,
    clock: Res<Clock>,
    vehicles: Query<(&Body, &Vehicle, &Motion, Option<&Owner>)>,
    people: Query<(Option<&Seated>, Has<crate::doors::Entering>, Has<Walk>)>,
    mut gets_in: MessageReader<GetIn>,
    mut gets_out: MessageReader<GetOut>,
    mut releases: MessageReader<Release>,
    mut watched: Local<Option<(Entity, Option<Entity>)>>,
    mut before: Local<String>,
) {
    let now = clock.seconds;
    for m in gets_in.read() {
        debug!("driver watch {now:.2} s: GetIn {:?} into {:?} seat {} force {}", m.who, m.car, m.seat, m.force);
    }
    for m in gets_out.read() {
        debug!("driver watch {now:.2} s: GetOut {:?} dive {}", m.who, m.dive);
    }
    for m in releases.read() {
        debug!("driver watch {now:.2} s: Release {:?} to {:?}", m.entity, m.to);
    }
    let Some(car) = last.0 else { return };
    let Ok((body, vehicle, motion, owner)) = vehicles.get(car) else { return };
    // The driver is kept while the car is watched, even after they have left the seat.
    let kept = watched.filter(|(c, _)| *c == car).and_then(|(_, d)| d);
    let who = vehicle.seats[0].or(kept);
    *watched = Some((car, who));
    let (seated, entering, walking) =
        who.and_then(|w| people.get(w).ok()).map_or((None, false, false), |(s, e, walk)| (s.map(|s| (s.car, s.seat)), e, walk));
    let line = format!(
        "car {car:?} at ({:.1}, {:.1}) speed {:.1} motion {motion:?} owner {} blinker {} | seat 0 {:?} | driver {who:?} seated {seated:?} entering {entering} walking {walking}",
        body.at.x,
        body.at.z,
        body.velocity.length(),
        owner.map_or("-", |o| o.0),
        vehicle.blinker,
        vehicle.seats[0],
    );
    if *before != line {
        debug!("driver watch {now:.2} s: {line}");
        *before = line;
    }
}

fn row(mut phone: ResMut<PhoneApps>) {
    if !phone.0.iter().any(|a| a.id == APP) {
        let note = "Cameras, alarms and doors of the places near by".into();
        phone.0.push(PhoneApp { id: APP.into(), name: "Hacking".into(), note, ..default() });
    }
}

fn forward(mut opened: MessageReader<AppOpened>, mut open: MessageWriter<Open>, mut hint: MessageWriter<Hint>) {
    for a in opened.read() {
        if a.id == APP {
            open.write(Open);
            // Where the gear comes from. The HUD shows it once and keeps it under Help.
            hint.write(Hint { id: "hacking-gear".into(), title: "Hacking".into(), text: GEAR.into() });
        }
    }
}

/// Where the gear is bought, for the hint the first time the app is opened.
const GEAR: &str = "Gear: the field handset and software at Quayle's Radio & Repairs, Port Wren.";

/// The help line for each kind of hack: its title and its text, as the Help page shows them. `{phone}` is the player's key for the
/// phone, as in the other hints. Every kind has one, and a test checks them all.
pub fn guide(kind: Kind) -> (&'static str, &'static str) {
    match kind {
        Kind::Camera => ("Cameras", "{phone}, then Hacking: watch, turn, loop or wipe a camera."),
        Kind::Door => ("Doors", "Hacking opens a place's front or back door. Software: Doors."),
        Kind::Alarm => ("Alarm boxes", "Hacking switches off a place's alarm box. Software: Doors."),
        Kind::Lights => ("Lights", "Hacking switches off the lights inside a place."),
        Kind::Lamps => ("Street lamps", "Hacking puts a block's street lamps out for 3 minutes. Software: City."),
        Kind::Signal => ("Crossings", "Hacking holds the lights at a crossing. Software: City."),
        Kind::Cash => ("Cash machines", "Hacking makes a cash machine pay out. Software: City."),
        Kind::ParkedCar => ("Parked cars", "Hacking unlocks a parked car. Software: Cars."),
        Kind::CarEngine => ("Car engines", "Hacking starts the engine of a car beside you. Software: Cars."),
        Kind::CarLure => ("Car owners", "Hacking sounds a car's horn to draw its owner out. Software: Cars."),
        Kind::CarBoot => ("Car boots", "Hacking opens a car's boot. Software: Cars."),
        Kind::CarStop => ("Moving cars", "Hacking stops a car on the road; its driver gets out. Software: Cars."),
    }
}

/// The help line of a kind of hack, sent when one of that kind has landed. The HUD keeps it under Help once it has been shown.
fn help_line(mut done: MessageReader<HackDone>, mut hint: MessageWriter<Hint>) {
    for d in done.read() {
        let (title, text) = guide(d.kind);
        hint.write(Hint { id: format!("hacking-{:?}", d.kind), title: title.into(), text: text.into() });
    }
}

/// Metres from the player within which a car of somebody else is named as something the car software can hack.
const PROMPT: f32 = 8.0;

/// A prompt, once for a save: a player who carries the software for cars and stands by a car of somebody else is told what the phone
/// can do with it.
fn prompt(
    hacks: Option<Res<Hacks>>,
    player: Query<&Body, With<Player>>,
    cars: Query<(&Body, &Vehicle)>,
    mut hint: MessageWriter<Hint>,
    mut told: Local<bool>,
) {
    let (Some(hacks), Ok(body)) = (hacks, player.single()) else { return };
    if *told || !hacks.kit.tools.contains(&Tool::Cars) {
        return;
    }
    let here = Vec2::new(body.at.x, body.at.z);
    if cars.iter().any(|(b, v)| v.keeper != Keeper::Player && here.distance(Vec2::new(b.at.x, b.at.z)) <= PROMPT) {
        *told = true;
        let (title, text) = guide(Kind::ParkedCar);
        hint.write(Hint { id: "hacking-ParkedCar".into(), title: title.into(), text: text.into() });
    }
}

fn install(rooms: Res<Rooms>, mut installed: ResMut<Installed>, mut done: Local<bool>) {
    if std::mem::replace(&mut *done, true) {
        return;
    }
    installed.0 = places(&rooms);
}

/// A hack that went in, as the effects read it: the target, its kind and act, and where it stands.
#[derive(Message, Clone, Copy, Debug)]
pub struct HackDone {
    pub target: u32,
    pub kind: Kind,
    pub act: Act,
    pub at: Vec3,
}

/// The car installations near the player while the phone is open: which entity each one is, and how many of the installed list they are at its end.
#[derive(Resource, Default)]
pub struct Near {
    added: usize,
    cars: Vec<(u32, Entity)>,
    /// The phone was open or a connection ran last frame.
    busy: bool,
    /// The cars the list listed when it opened: they stay listed out to [`HELD_REACH`] while they are in sight.
    held: Vec<Entity>,
}

/// The car the last car stop landed on, so that the play scripts can watch that one and no other.
#[derive(Resource, Default)]
pub struct LastStop(pub Option<Entity>);

/// The Hacking app reports a hack that went in; this turns it into a [`HackDone`] with the installation it was made on.
fn landed(mut hacked: MessageReader<Hacked>, installed: Res<Installed>, mut done: MessageWriter<HackDone>) {
    for h in hacked.read() {
        let Some(inst) = installed.0.iter().find(|i| i.target.id == h.target) else {
            let listed: Vec<u32> = installed.0.iter().map(|i| i.target.id).collect();
            warn!("a hack on target {} went in, but no installation has it: it is lost (installed: {listed:?})", h.target);
            continue;
        };
        let Some(act) = inst.target.kind.acts().iter().copied().find(|a| act_name(*a) == h.act) else {
            warn!("a hack on target {} has no act named {}: it is lost", h.target, h.act);
            continue;
        };
        let at = Vec3::new(inst.target.at[0], 0.0, inst.target.at[1]);
        done.write(HackDone { target: h.target, kind: inst.target.kind, act, at });
    }
}

/// The things near the player that a hack can change, while the phone is open or a connection runs. Nothing is looked at otherwise.
#[allow(clippy::type_complexity)]
fn nearby(
    mut hacks: ResMut<Hacks>,
    mut installed: ResMut<Installed>,
    mut near: ResMut<Near>,
    mut opens: MessageReader<Open>,
    player: Query<&Body, With<Player>>,
    cars: Query<(Entity, &Body, &Vehicle, &Motion, Option<&Guarded>, Has<Unstarted>)>,
    signals: Option<Res<Signals>>,
    town: Option<Res<Town>>,
    side: Option<Res<oc_net::seam::Side>>,
) {
    let opened = opens.read().count() > 0;
    let busy = opened || hacks.open || hacks.session.is_some() || hacks.watching.is_some();
    // The frame the phone shuts, the list stays: a hack that went in is read by `landed` a frame after the phone is shut, and
    // needs its installation and its car still here. The list is cleared on the frame after.
    let shut_now = near.busy && !busy;
    near.busy = busy;
    // While a connection runs on a target that was already chosen from the phone, that target is kept as it was: a car stop takes
    // the car off the road, and the offer that made it would go with it before the hack lands.
    let chosen = hacks.session.as_ref().is_some_and(|s| installed.0.iter().any(|i| i.target.id == s.target.id));
    if shut_now || chosen {
        return;
    }
    // What was added last time is taken out first: the list is made anew while the phone is open, and is empty when it is shut.
    let keep = installed.0.len().saturating_sub(near.added);
    installed.0.truncate(keep);
    near.added = 0;
    near.cars.clear();
    hacks.blocked.clear();
    if !busy {
        near.held.clear();
        hacks.held.clear();
    }
    if !(opened || hacks.open || hacks.session.is_some() || hacks.watching.is_some()) {
        return;
    }
    let Ok(body) = player.single() else { return };
    let here = Vec2::new(body.at.x, body.at.z);
    let ahead = Vec2::new(body.yaw.sin(), body.yaw.cos());
    hacks.facing = ahead;
    let held_cars = near.held.clone();
    // A car the list listed when it opened stays listed, and in reach, out to HELD_REACH while it is in sight.
    let held_in_sight = |entity: &Entity, at: Vec2| {
        let to = at - here;
        held_cars.contains(entity) && here.distance(at) <= HELD_REACH && (to.length_squared() < 1e-6 || to.normalize().dot(ahead) >= SIGHT)
    };
    let mut street = Vec::new();
    let mut found = Vec::new();
    // One car on the road is the one a stop is for: the nearest that is moving with its driver at the wheel.
    let on_the_road = |(_, _, vehicle, motion, _, _): &(Entity, &Body, &Vehicle, &Motion, Option<&Guarded>, bool)| {
        vehicle.keeper != Keeper::Player && **motion == Motion::Guided && vehicle.seats[0].is_some()
    };
    let distance = |body: &Body| here.distance(Vec2::new(body.at.x, body.at.z));
    let stopping = cars
        .iter()
        .filter(|c| on_the_road(c) && (distance(c.1) <= NEAR || held_in_sight(&c.0, Vec2::new(c.1.at.x, c.1.at.z))))
        .min_by(|a, b| distance(a.1).total_cmp(&distance(b.1)))
        .map(|c| c.0);
    // The nearest car with somebody at the wheel, on the road or not, within `LOOKS_FROM`: when it cannot be stopped, its row says why.
    let nearest_driven = cars
        .iter()
        .filter(|c| c.2.keeper != Keeper::Player && c.2.seats[0].is_some() && distance(c.1) <= LOOKS_FROM)
        .min_by(|a, b| distance(a.1).total_cmp(&distance(b.1)))
        .map(|c| c.0);
    let mut not_on_road = Vec::new();

    let mut kept: Vec<u32> = Vec::new();
    for (entity, body, vehicle, motion, guard, unstarted) in &cars {
        let at = Vec2::new(body.at.x, body.at.z);
        let held = held_in_sight(&entity, at);
        if vehicle.keeper == Keeper::Player || (here.distance(at) > NEAR && !held) {
            continue;
        }
        let seated = vehicle.seats.iter().any(Option::is_some);
        let police = vehicle.keeper == Keeper::Police || vehicle.model.starts_with("army");
        let level = |base: u8| if police { 4 } else { base };
        let name = pretty(&vehicle.model);
        let mut offers: Vec<(u32, Kind, u8, &str)> = Vec::new();
        let mut blocked_now: Option<Blocked> = None;
        if *motion == Motion::Still && !seated {
            if guard.is_some() {
                offers.push((PARKED, Kind::ParkedCar, level(1), "parked"));
            }
            if unstarted {
                offers.push((ENGINE, Kind::CarEngine, level(2), "engine off"));
            }
            offers.push((LURE, Kind::CarLure, level(1), "parked"));
            offers.push((BOOTED, Kind::CarBoot, level(1), "parked"));
        } else if Some(entity) == stopping {
            offers.push((STOP, Kind::CarStop, level(3), "on the road"));
        } else if Some(entity) == nearest_driven {
            // Nothing to stop here, but the row stays, greyed, so that the player is told why.
            let why = if *motion != Motion::Guided {
                Blocked::NotOnRoad
            } else if here.distance(at) > NEAR {
                Blocked::Nearer
            } else {
                Blocked::Another
            };
            offers.push((STOP, Kind::CarStop, level(3), why.short()));
            blocked_now = Some(why);
        }
        for (sub, kind, lvl, state) in offers {
            let id = CARS.wrapping_add(entity.index().index().wrapping_mul(8)).wrapping_add(sub);
            if held {
                kept.push(id);
            }
            if let Some(why) = blocked_now {
                not_on_road.push((id, why));
            }
            street.push(Installation {
                target: Target::new(id, kind, lvl, None, [at.x, at.y]),
                label: if sub == STOP { format!("{name}, {state}, {:.0} m", here.distance(at)) } else { format!("{name}, {state}") },
                camera: None::<HackCamera>,
            });
            found.push((id, entity));
        }
    }

    if let Some(signals) = &signals {
        for (i, j) in signals.junctions.iter().enumerate() {
            if here.distance(j.at) <= NEAR {
                street.push(Installation {
                    target: Target::new(SIGNALS + i as u32, Kind::Signal, 2, None, [j.at.x, j.at.y]),
                    label: "Traffic lights".into(),
                    camera: None,
                });
            }
        }
    }

    for (i, m) in MACHINES.iter().enumerate() {
        let at = m.stand();
        if here.distance(at) <= NEAR {
            street.push(Installation {
                target: Target::new(CASH + i as u32, Kind::Cash, 2, None, [at.x, at.y]),
                label: "Cash machine".into(),
                camera: None,
            });
        }
    }

    if let Some(town) = &town {
        // The lamp nearest the player: its block (BLOCK m around it) then covers the lamps that are nearest the player too.
        let lamps = town.city.tiles.iter().flat_map(|t| &t.lamps).enumerate();
        let nearest = lamps
            .map(|(i, l)| (i, Vec2::new(l.x, l.z)))
            .filter(|(_, at)| here.distance(*at) <= NEAR)
            .min_by(|a, b| here.distance(a.1).total_cmp(&here.distance(b.1)));
        if let Some((i, at)) = nearest {
            street.push(Installation {
                target: Target::new(LAMPS + i as u32, Kind::Lamps, 1, None, [at.x, at.y]),
                label: "Street lamps, this block".into(),
                camera: None,
            });
        }
    }

    near.added = street.len();
    installed.0.extend(street);
    // The cars the list lists as it opens are the ones it holds: those nearest, at that moment.
    if opened {
        near.held = found.iter().map(|(_, e)| *e).collect();
        near.held.dedup();
    }
    hacks.held = kept;
    near.cars = found;
    // A guest cannot change the host's city for now: every installation is refused with the reason, and the rest are as found here.
    let guest = matches!(side.as_deref(), Some(oc_net::seam::Side::Guest(_)));
    hacks.blocked = host_only(&installed.0, guest);
    hacks.blocked.extend(not_on_road);
}

/// For a guest, every installation is refused: the city is the host's. For the host or alone, none is.
fn host_only(installed: &[Installation], guest: bool) -> Vec<(u32, Blocked)> {
    if guest { installed.iter().map(|i| (i.target.id, Blocked::HostOnly)).collect() } else { Vec::new() }
}

/// A model name as a word on the phone: `mote_hatch` is "Mote hatch".
fn pretty(model: &str) -> String {
    let words = model.replace('_', " ");
    let mut chars = words.chars();
    match chars.next() {
        Some(c) => c.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// What a hack that went in does to the world. Each arm is one act on one kind; the rules are in `oc-hacking`.
#[allow(clippy::too_many_arguments)]
fn effects(
    mut done: MessageReader<HackDone>,
    near: Res<Near>,
    clock: Res<Clock>,
    mut blackout: ResMut<Blackout>,
    mut commands: Commands,
    mut guards: Query<&mut Guarded>,
    mut holds: MessageWriter<SignalHold>,
    mut waits: MessageWriter<WaitThere>,
    mut panels: MessageWriter<OpenPanel>,
    mut honks: MessageWriter<Honk>,
    mut stops: MessageWriter<CarStopped>,
    cars: Query<(&Body, &Vehicle)>,
    player: Query<&Body, With<Player>>,
    mut last: ResMut<LastStop>,
) {
    for d in done.read() {
        let at = Vec2::new(d.at.x, d.at.z);
        let car = near.cars.iter().find(|(id, _)| *id == d.target).map(|(_, e)| *e);
        match (d.kind, d.act) {
            (Kind::ParkedCar, Act::Unlock | Act::AlarmOff) => {
                let Some(car) = car else { continue };
                if let Ok(mut guard) = guards.get_mut(car) {
                    if d.act == Act::Unlock {
                        guard.0.locked = false;
                    } else {
                        // The alarm is off and the tracker with it.
                        guard.0.alarm = false;
                        guard.0.tracker = Tracker::None;
                    }
                }
            }
            (Kind::CarEngine, Act::Start) => {
                let Some(car) = car else { continue };
                if let Ok(mut guard) = guards.get_mut(car) {
                    guard.0.key = true;
                }
                commands.entity(car).remove::<Unstarted>();
            }
            (Kind::CarLure, Act::Lure) => {
                if let Some(car) = car {
                    honks.write(Honk { car, at: d.at });
                }
            }
            (Kind::CarBoot, Act::OpenBoot) => {
                let Some(car) = car else { continue };
                panels.write(OpenPanel { car, slot: BOOT, seconds: BOOT_OPEN });
            }
            (Kind::CarStop, Act::Stop) => {
                let Some(car) = car else {
                    info!("car stop lost: target {} is not among the {} near cars", d.target, near.cars.len());
                    continue;
                };
                waits.write(WaitThere { car, seconds: STOP_WAIT, hazards: true });
                stops.write(CarStopped { car });
                commands.entity(car).try_insert(StopBrake { until: clock.seconds + BRAKES_FOR });
                let (place, speed, driver) =
                    cars.get(car).map_or((Vec3::ZERO, 0.0, None), |(b, v)| (b.at, b.velocity.length(), v.seats[0]));
                let away = player.single().map_or(f32::NAN, |p| p.at.distance(place));
                last.0 = Some(car);
                info!(
                    "car stop lands: target {} entity {car:?} at ({:.1}, {:.1}), {away:.1} m from the player, driver {driver:?}, speed {speed:.1} m/s",
                    d.target, place.x, place.z
                );
            }
            (Kind::Signal, Act::GreenFor(axis)) => {
                let along = match axis {
                    HackAxis::NorthSouth => Axis::Z,
                    HackAxis::EastWest => Axis::X,
                };
                holds.write(SignalHold { at, hold: Hold::Along(along), seconds: HOLD });
            }
            (Kind::Signal, Act::AllRed) => {
                holds.write(SignalHold { at, hold: Hold::AllRed, seconds: HOLD });
            }
            (Kind::Lamps, Act::LightsOut) => blackout.0.push((d.target, at, clock.seconds)),

            _ => {}
        }
    }
}

/// Passers-by near a lamp that has just gone out look up at it for a moment, and walk on: nothing else of theirs changes.
fn look_up(
    mut glances: ResMut<Glances>,
    blackout: Res<Blackout>,
    clock: Res<Clock>,
    mut commands: Commands,
    people: Query<(Entity, &Body, &Person, &oc_contract::Act), (Without<Dead>, Without<Seated>, Without<Player>)>,
) {
    let now = clock.seconds;
    let_go(&mut commands, &mut glances, now);
    if blackout.0.len() > glances.seen
        && let Some(&(_, centre, _)) = blackout.0.last()
    {
        let on_foot: Vec<(Entity, Vec2)> = people
            .iter()
            .filter(|(_, _, person, act)| person.role == Role::Civilian && **act == oc_contract::Act::Move)
            .map(|(e, body, _, _)| (e, Vec2::new(body.at.x, body.at.z)))
            .collect();
        for e in passers(&on_foot, centre, LOOKS_UP_FROM) {
            commands.entity(e).try_insert(Glance { at: Vec3::new(centre.x, LAMP_HEIGHT, centre.y), lag: 0.4 });
            glances.until.push((e, now + LOOK));
        }
    }
    glances.seen = blackout.0.len();
}

/// The horn of a hacked car that is sounding: where, until when, and when the next blast is due.
#[derive(Resource, Default)]
pub struct HornPlay(Option<(Vec3, f64, f64)>);

/// A hacked car's horn sounds its blasts for `HORN_FOR` seconds, from the lure on.
fn horn(mut honks: MessageReader<Honk>, mut play: ResMut<HornPlay>, clock: Res<Clock>, mut sounds: MessageWriter<PlaySound>) {
    let now = clock.seconds;
    for h in honks.read() {
        play.0 = Some((h.at, now + HORN_FOR, now));
    }
    if let Some((at, until, next)) = play.0 {
        if now >= until {
            play.0 = None;
        } else if now >= next {
            sounds.write(PlaySound { name: HORN.into(), at: Some(at), volume: 0.9, pitch: 1.0 });
            play.0 = Some((at, until, now + HORN_EVERY));
        }
    }
}

/// A hacked car's horn: passers-by turn to the car, and its owner, if one is near, walks out to it, looks, and walks back.
fn honk(
    mut honks: MessageReader<Honk>,
    mut honking: ResMut<Honking>,
    mut glances: ResMut<Glances>,
    clock: Res<Clock>,
    mut releases: MessageWriter<Release>,
    mut commands: Commands,
    mut people: Query<(Entity, &Body, &Person, &oc_contract::Act, &Owner, &mut Walk), (Without<Dead>, Without<Seated>, Without<Player>)>,
) {
    let now = clock.seconds;
    let_go(&mut commands, &mut glances, now);
    for h in honks.read() {
        let car = flat(h.at);
        let on_foot: Vec<(Entity, Vec2)> = people
            .iter()
            .filter(|(_, _, person, act, _, _)| person.role == Role::Civilian && **act == oc_contract::Act::Move)
            .map(|(e, body, _, _, _, _)| (e, flat(body.at)))
            .collect();
        for e in passers(&on_foot, car, HEARS_FROM) {
            commands.entity(e).try_insert(Glance { at: h.at + Vec3::Y * 0.6, lag: 0.3 });
            glances.until.push((e, now + LOOK));
        }
        if honking.0.is_some() {
            continue;
        }
        let crowd: Vec<(Entity, Vec2)> = on_foot
            .iter()
            .filter(|(e, at)| at.distance(car) > 3.0 && people.get(*e).is_ok_and(|(_, _, _, _, owner, _)| owner.0 == CROWD))
            .copied()
            .collect();
        if let Some(&owner) = passers(&crowd, car, OWNER_FROM).first() {
            let home = crowd.iter().find(|(e, _)| *e == owner).map_or(car, |(_, at)| *at);
            honking.0 = Some(Walker { owner, car, stop: beside(car, home), home, stage: Stage::Out, until: now + COMES_OUT });
            releases.write(Release { entity: owner, to: WALKER });
        }
    }

    let Some(mut w) = honking.0 else { return };
    let Ok((_, body, _, _, _, mut walk)) = people.get_mut(w.owner) else {
        // Gone, dead or in a car: the crowd is not given back what is not there.
        if commands.get_entity(w.owner).is_ok() {
            releases.write(Release { entity: w.owner, to: CROWD });
        }
        honking.0 = None;
        return;
    };
    let at = flat(body.at);
    let mut done = false;
    match w.stage {
        Stage::Out => {
            *walk = Walk::default();
            if now >= w.until {
                w.stage = Stage::ToCar;
            }
        }
        Stage::ToCar => {
            let dist = walk_to(at, w.stop, &mut walk);
            if dist < 0.5 || at.distance(w.car) < 2.2 {
                w.stage = Stage::Look;
                w.until = now + LOOK;
                *walk = Walk::default();
                commands.entity(w.owner).try_insert(Glance { at: Vec3::new(w.car.x, 0.6, w.car.y), lag: 0.2 });
                glances.until.push((w.owner, now + LOOK));
            }
        }
        Stage::Look => {
            *walk = Walk::default();
            if now >= w.until {
                w.stage = Stage::Back;
            }
        }
        Stage::Back => {
            if walk_to(at, w.home, &mut walk) < 0.5 {
                releases.write(Release { entity: w.owner, to: CROWD });
                done = true;
            }
        }
    }
    honking.0 = (!done).then_some(w);
}

/// A car stopped on the road: its driver gets out, walks to the bonnet, looks at the engine, and gets back in.
/// A car with no bonnet to open is looked at from the front corner instead: the driver looks at a tyre, and nothing opens.
/// The car stands meanwhile. Its hazard lights are traffic's to show, for as long as the stop lasts (`WaitThere::hazards`).
fn driver_out(
    mut stops: MessageReader<CarStopped>,
    mut stopping: ResMut<Stopping>,
    clock: Res<Clock>,
    vehicles: Query<&Vehicle>,
    bodies: Query<&Body>,
    cars_panels: Query<&oc_bodywork::wants::Panels>,
    shapes: Option<Res<oc_bodywork::wants::Shapes>>,
    mut releases: MessageWriter<Release>,
    mut get_out: MessageWriter<GetOut>,
    mut get_in: MessageWriter<GetIn>,
    mut panels: MessageWriter<OpenPanel>,
    mut glances: ResMut<Glances>,
    mut commands: Commands,
    mut walks: Query<(&Body, &mut Walk)>,
    seated: Query<(), With<Seated>>,
) {
    let now = clock.seconds;
    let_go(&mut commands, &mut glances, now);
    for s in stops.read() {
        if stopping.0.is_some() {
            continue;
        }
        let Ok(vehicle) = vehicles.get(s.car) else { continue };
        let Some(who) = vehicle.seats[0] else { continue };
        let bonnet = shapes.as_deref().and_then(|sh| sh.0.get(&vehicle.model)).is_some_and(|sh| sh.plan.panels[BONNET].is_some());
        get_out.write(GetOut { who, dive: false });
        releases.write(Release { entity: who, to: WALKER });
        stopping.0 = Some(Driver { car: s.car, who, stage: Leave::Out, until: now + GETS_OUT, bonnet });
    }
    let Some(mut d) = stopping.0 else { return };
    let Ok((body, mut walk)) = walks.get_mut(d.who) else {
        stopping.0 = None;
        return;
    };
    let (car, yaw) = match bodies.get(d.car) {
        Ok(b) => (flat(b.at), b.yaw),
        Err(_) => {
            // The car is gone: the driver goes back to the crowd where they stand.
            releases.write(Release { entity: d.who, to: CROWD });
            stopping.0 = None;
            return;
        }
    };
    let at = flat(body.at);
    let mut done = false;
    match d.stage {
        Leave::Out => {
            *walk = Walk::default();
            if !seated.contains(d.who) || now >= d.until {
                d.stage = Leave::ToEngine;
            }
        }
        Leave::ToEngine => {
            let to = if d.bonnet { bonnet(car, yaw) } else { corner(car, yaw) };
            if walk_to(at, to, &mut walk) < 0.5 {
                *walk = Walk::default();
                d.stage = Leave::Look;
                d.until = now + LOOKS_AT_ENGINE;
                let eye = if d.bonnet {
                    Vec3::new(car.x, 0.8, car.y)
                } else {
                    let t = tyre(car, yaw);
                    Vec3::new(t.x, 0.4, t.y)
                };
                commands.entity(d.who).try_insert(Glance { at: eye, lag: 0.2 });
                glances.until.push((d.who, now + LOOKS_AT_ENGINE));
                // The bonnet is up only while the driver looks at the engine: it shuts once they step back.
                if d.bonnet {
                    panels.write(OpenPanel { car: d.car, slot: BONNET, seconds: LOOKS_AT_ENGINE as f32 });
                }
            }
        }
        Leave::Look => {
            *walk = Walk::default();
            if now >= d.until {
                d.stage = Leave::Shut;
                d.until = now + SHUTS_FOR;
            }
        }
        Leave::Shut => {
            *walk = Walk::default();
            // The driver does not get in over an open bonnet: they wait for it to shut, or for SHUTS_FOR to run out.
            let open = d.bonnet && cars_panels.get(d.car).is_ok_and(|p| p.all[BONNET].angle > 0.0 || p.all[BONNET].held > 0.0);
            if !open || now >= d.until {
                get_in.write(GetIn { who: d.who, car: d.car, seat: 0, force: false });
                d.stage = Leave::Back;
                d.until = now + GETS_IN;
            }
        }
        Leave::Back => {
            *walk = Walk::default();
            if now >= d.until || seated.contains(d.who) {
                releases.write(Release { entity: d.who, to: CROWD });
                done = true;
            }
        }
    }
    stopping.0 = (!done).then_some(d);
}

/// The stopped car slows to a stand. Traffic holds its hazard lights; this only takes off its speed.
fn brake_stops(mut commands: Commands, clock: Res<Clock>, mut cars: Query<(Entity, &mut Body, &Motion, &StopBrake)>) {
    for (car, mut body, motion, brake) in &mut cars {
        if clock.seconds >= brake.until {
            commands.entity(car).remove::<StopBrake>();
            continue;
        }
        // Only a `Free` car is braked here: a car in its lane is slowed by its lane, and a car that is steered by its owner is the owner's to move.
        // Nothing else drives a `Free` car once its driver is out, so this is the only thing that stops it.
        if *motion != Motion::Free {
            continue;
        }
        let keep = (-BRAKE_RATE * clock.dt).exp();
        body.velocity.x *= keep;
        body.velocity.z *= keep;
    }
}

/// The blocks that are out are kept only while the hack's lamps are off in the world.
fn lamps_out(hacks: Res<Hacks>, mut blackout: ResMut<Blackout>) {
    let live = |id: u32| hacks.world.live.iter().any(|l| l.target == id && l.what == What::DarkBlock);
    // Only a block that has come back on changes the lamps: nothing is marked changed otherwise.
    if blackout.0.iter().all(|(id, _, _)| live(*id)) {
        return;
    }
    blackout.0.retain(|(id, _, _)| live(*id));
}

/// The places: the camera, back door, alarm box and lights of each back room of `BACKS`.
pub fn places(rooms: &Rooms) -> Vec<Installation> {
    let mut out = Vec::new();
    for (k, back) in BACKS.iter().enumerate() {
        // By name: the rooms are the street's shops in the street's order, not in the order of `BACKS`.
        let Some(room) = rooms.0.iter().find(|r| r.name == back.shop) else { continue };
        let place = k as u32 + 1;
        let base = place * 10;
        // The room's own frame: across, height above the floor, and deep. The floor is the room's.
        let world = |across: f32, height: f32, deep: f32| {
            let g = room.at(across, deep);
            Vec3::new(g.x, room.floor + height, g.y)
        };
        let cam = world(back.camera.x, back.camera.y, back.camera.z);
        // The name the player reads on the shop's sign, not its id.
        let label = oc_economy::shops::SHOPS.iter().find(|s| s.id == back.shop).map_or(back.shop, |s| s.name).to_string();
        out.push(Installation {
            target: Target::new(base, Kind::Camera, 2, Some(place), [cam.x, cam.z]),
            label: format!("{label} camera"),
            camera: Some(HackCamera::new(base, Some(place), place, cam.to_array(), 0.0)),
        });
        let door = world((back.door[0] + back.door[1]) / 2.0, 0.0, back.low.y);
        out.push(Installation {
            target: Target::new(base + 1, Kind::Door, 2, Some(place), [door.x, door.z]),
            label: format!("{label} back door"),
            camera: None,
        });
        let hands = back.alarm.hands;
        let alarm = world(hands.x, hands.y, hands.z);
        // The market is the small shop; the bank and the jeweller have the better alarms.
        let level = if back.shop == "market" { 2 } else { 3 };
        out.push(Installation {
            target: Target::new(base + 2, Kind::Alarm, level, Some(place), [alarm.x, alarm.z]),
            label: format!("{label} alarm box"),
            camera: None,
        });
        let lights = room.at(0.0, room.depth() / 2.0);
        out.push(Installation {
            target: Target::new(base + 3, Kind::Lights, 1, Some(place), [lights.x, lights.y]),
            label: format!("{label} lights"),
            camera: None,
        });
    }
    out
}

/// What the hacks have done to a back room, for the robbery. `k` is the room's index in `BACKS`; its place is `k + 1`.
pub fn alarm_off(hacks: &Hacks, k: usize) -> bool {
    hacks.world.at_place(k as u32 + 1, What::AlarmOff)
}

/// Whether the room's camera is on loop: it keeps nothing of the player.
pub fn looped(hacks: &Hacks, k: usize) -> bool {
    hacks.cameras.iter().any(|c| c.place == Some(k as u32 + 1) && c.looped)
}

/// Whether the footage of the room was wiped, and nothing has been filmed there since.
pub fn wiped(hacks: &Hacks, k: usize) -> bool {
    hacks.wiped.contains(&(k as u32 + 1))
}

/// A hack that says the police should come, sends the siren to its place, as a tripped alarm does. Guards and owners are not
/// answered yet: nothing in the game sends a keeper to walk to a spot.
pub fn summon(mut summons: MessageReader<Summon>, mut alarms: MessageWriter<Alarm>) {
    for s in summons.read() {
        if matches!(s.told, Told::Police | Told::Force) {
            alarms.write(Alarm { at: s.at, kind: AlarmKind::Siren, by: None, reach: 60.0 });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oc_theft::locks::Guard;

    #[test]
    fn a_lamp_is_out_only_near_the_block_that_was_hacked() {
        let mut blackout = Blackout::default();
        assert!(!dark(&blackout, Vec2::ZERO), "nothing is out when nothing was hacked");
        blackout.0.push((LAMPS, Vec2::new(100.0, 100.0), 0.0));
        assert!(dark(&blackout, Vec2::new(120.0, 100.0)));
        assert!(!dark(&blackout, Vec2::new(200.0, 100.0)));
    }

    /// The look's four slots: none out, one out, or five hacked with only the newest four kept, fading in from each hack.
    #[test]
    fn the_blocks_for_the_look_are_the_newest_four_and_fade_in() {
        let mut blackout = Blackout::default();
        assert_eq!(blocks(&blackout, 10.0), [Vec4::ZERO; 4], "none out: nothing for the look");
        blackout.0.push((LAMPS, Vec2::new(100.0, 50.0), 10.0));
        assert_eq!(blocks(&blackout, 10.0)[0].w, 0.0, "at the hack it has not yet gone out");
        assert_eq!(blocks(&blackout, 10.0 + FADE / 2.0)[0].w, 0.5, "half way after half the fade");
        assert_eq!(blocks(&blackout, 11.0)[0], Vec4::new(100.0, 50.0, BLOCK, 1.0), "out, with its reach and centre");
        for k in 0..5u32 {
            blackout.0.push((LAMPS + k, Vec2::new(200.0 + k as f32, 0.0), 0.0));
        }
        let five = blocks(&blackout, 5.0);
        let xs: Vec<f32> = five.iter().map(|b| b.x).collect();
        assert_eq!(xs, vec![201.0, 202.0, 203.0, 204.0], "the newest four, in order");
        assert!(five.iter().all(|b| b.w == 1.0), "all of them are out");
    }

    #[test]
    fn the_passers_who_look_up_are_the_near_ones_nearest_first() {
        let (a, b, c) = (Entity::from_raw_u32(1).unwrap(), Entity::from_raw_u32(2).unwrap(), Entity::from_raw_u32(3).unwrap());
        let centre = Vec2::ZERO;
        let on_foot = [(a, Vec2::new(20.0, 0.0)), (b, Vec2::new(5.0, 0.0)), (c, Vec2::new(0.0, 9.0))];
        assert_eq!(passers(&on_foot, centre, LOOKS_UP_FROM), vec![b, c]);
        assert!(passers(&on_foot, Vec2::new(100.0, 0.0), LOOKS_UP_FROM).is_empty());
    }

    #[test]
    fn the_owner_stops_beside_the_car_on_their_own_side() {
        assert_eq!(beside(Vec2::ZERO, Vec2::new(10.0, 0.0)), Vec2::new(1.5, 0.0));
        assert_eq!(beside(Vec2::ZERO, Vec2::ZERO), Vec2::ZERO);
    }

    #[test]
    fn the_driver_looks_at_the_engine_from_in_front_of_the_car() {
        let p = bonnet(Vec2::ZERO, 0.0);
        assert!(p.distance(Vec2::new(0.0, 2.5)) < 1e-4, "{p:?}");
        // The ceiling covers the driver's whole part: about 25 s on foot and in the seat, with room to spare.
        const _: () = assert!(STOP_WAIT >= 60.0);
    }

    #[test]
    fn a_model_reads_as_a_word() {
        assert_eq!(pretty("mote_hatch"), "Mote hatch");
        assert_eq!(pretty(""), "");
    }

    #[test]
    fn every_hack_has_a_help_line_with_its_keys_and_its_software_written_as_the_tables_write_them() {
        let kinds = [
            Kind::Camera,
            Kind::Door,
            Kind::Alarm,
            Kind::Lights,
            Kind::Lamps,
            Kind::Signal,
            Kind::Cash,
            Kind::ParkedCar,
            Kind::CarEngine,
            Kind::CarLure,
            Kind::CarBoot,
            Kind::CarStop,
        ];
        let mut titles = std::collections::BTreeSet::new();
        for kind in kinds {
            let (title, text) = guide(kind);
            assert!(!title.is_empty() && !text.is_empty(), "{kind:?} has no help line");
            assert!(titles.insert(title), "{title} is a line twice");
            // Keys are written in braces as the hints write them, and the software as its own name.
            for word in text.split(['{', '}']).skip(1).step_by(2) {
                assert!(["phone"].contains(&word), "{kind:?} names an unknown key {word}");
            }
            if let Some(software) = kind.software() {
                assert!(text.contains(&format!("Software: {software:?}")), "{kind:?} does not name its software");
            }
        }
    }

    #[test]
    fn the_gear_hint_says_where_the_gear_is_bought() {
        assert!(GEAR.contains("Quayle's Radio & Repairs, Port Wren"));
        assert!(GEAR.contains("field handset"));
    }

    /// The world the glue needs, with the real messages and the phone's hacks: nothing else.
    fn glue() -> App {
        let mut app = App::new();
        app.add_message::<HackDone>()
            .add_message::<SignalHold>()
            .add_message::<WaitThere>()
            .add_message::<OpenPanel>()
            .add_message::<PlaySound>()
            .add_message::<Open>()
            .add_message::<Honk>()
            .add_message::<CarStopped>()
            .init_resource::<HornPlay>()
            .init_resource::<Clock>()
            .init_resource::<Near>()
            .init_resource::<LastStop>()
            .init_resource::<Hacks>()
            .init_resource::<Blackout>()
            .init_resource::<Seen>()
            .add_systems(Update, (effects, lamps_out.after(effects), horn.after(effects), tally.after(horn)));
        app
    }

    /// What the glue sent out, counted.
    #[derive(Resource, Default)]
    struct Seen {
        panels: Vec<OpenPanel>,
        waits: Vec<WaitThere>,
        holds: Vec<SignalHold>,
        sounds: Vec<PlaySound>,
        stops: usize,
    }

    fn tally(
        mut seen: ResMut<Seen>,
        mut panels: MessageReader<OpenPanel>,
        mut waits: MessageReader<WaitThere>,
        mut holds: MessageReader<SignalHold>,
        mut sounds: MessageReader<PlaySound>,
        mut stops: MessageReader<CarStopped>,
    ) {
        seen.panels.extend(panels.read().copied());
        seen.waits.extend(waits.read().copied());
        seen.holds.extend(holds.read().copied());
        seen.sounds.extend(sounds.read().cloned());
        seen.stops += stops.read().count();
    }

    /// Plays a connection out the way the player does: the arrow the puzzle asks for, one a frame, until the connection ends.
    fn press_out(app: &mut App) {
        let mut frames = 0;
        while app.world().resource::<oc_hacking::plugin::Hacks>().session.is_some() {
            frames += 1;
            assert!(frames < 3000, "the connection ends");
            let arrow = {
                let hacks = app.world().resource::<oc_hacking::plugin::Hacks>();
                hacks.session.as_ref().and_then(|s| s.puzzle()).and_then(|p| p.next())
            };
            let just = arrow
                .map(|a| match a {
                    oc_hacking::puzzle::Arrow::Up => oc_contract::Action::Up,
                    oc_hacking::puzzle::Arrow::Down => oc_contract::Action::Down,
                    oc_hacking::puzzle::Arrow::Left => oc_contract::Action::Left,
                    oc_hacking::puzzle::Arrow::Right => oc_contract::Action::Right,
                })
                .into_iter()
                .collect();
            app.world_mut().resource_mut::<oc_contract::Pressed>().just = just;
            app.update();
            app.world_mut().resource_mut::<oc_contract::Pressed>().just.clear();
        }
    }

    fn hack(app: &mut App, target: u32, kind: Kind, act: Act) {
        app.world_mut().write_message(HackDone { target, kind, act, at: Vec3::new(1.0, 0.0, 2.0) });
        app.update();
    }

    fn car(app: &mut App, id: u32, guard: Guard) -> Entity {
        let e = app.world_mut().spawn((Guarded(guard), Unstarted)).id();
        app.world_mut().resource_mut::<Near>().cars.push((id, e));
        e
    }

    fn guard_of(app: &App, e: Entity) -> Guard {
        app.world().get::<Guarded>(e).expect("a guarded car").0
    }

    #[test]
    fn a_car_is_unlocked_and_then_its_alarm_and_tracker_go_off() {
        let mut app = glue();
        let e = car(&mut app, CARS + 8, Guard { locked: true, alarm: true, tracker: Tracker::Asleep, ..default() });
        hack(&mut app, CARS + 8, Kind::ParkedCar, Act::Unlock);
        let g = guard_of(&app, e);
        assert!(!g.locked, "the door is unlocked");
        assert!(g.alarm && g.tracker == Tracker::Asleep, "the alarm and the tracker stay until they are switched off");
        hack(&mut app, CARS + 8, Kind::ParkedCar, Act::AlarmOff);
        let g = guard_of(&app, e);
        assert!(!g.alarm, "the alarm is off");
        assert_eq!(g.tracker, Tracker::None, "the tracker is off");
    }

    #[test]
    fn an_engine_starts_and_its_car_loses_the_unstarted_mark() {
        let mut app = glue();
        let e = car(&mut app, CARS + 9, Guard { locked: false, ..default() });
        hack(&mut app, CARS + 9, Kind::CarEngine, Act::Start);
        assert!(app.world().get::<Unstarted>(e).is_none(), "the engine runs");
        assert!(guard_of(&app, e).key, "it runs with its key in it");
    }

    /// The driver of a stopped car gets out, and is back in once they have looked at the engine. Traffic shows the hazards, not this.
    #[test]
    fn a_car_stopped_on_the_road_stands_within_a_few_seconds_and_a_lane_car_is_left_alone() {
        let mut app = App::new();
        app.init_resource::<Clock>().add_systems(Update, brake_stops);
        let free = app
            .world_mut()
            .spawn((Body { velocity: Vec3::new(3.0, 0.0, 4.0), ..Body::default() }, Motion::Free, StopBrake { until: 4.0 }))
            .id();
        let lane = app
            .world_mut()
            .spawn((Body { velocity: Vec3::new(0.0, 0.0, 4.0), ..Body::default() }, Motion::Guided, StopBrake { until: 60.0 }))
            .id();
        // Five seconds at 30 frames a second: the brake is on for its first four.
        for frame in 0..150 {
            let seconds = f64::from(frame) / 30.0;
            *app.world_mut().resource_mut::<Clock>() = Clock { seconds, dt: 1.0 / 30.0, day: 0, hour: 12.0 };
            app.update();
        }
        let speed = app.world().get::<Body>(free).unwrap().velocity.length();
        assert!(speed < 0.3, "a free car stopped on the road stands after 5 s, at {speed} m/s");
        assert_eq!(app.world().get::<Body>(lane).unwrap().velocity.z, 4.0, "a car in its lane is slowed by its lane, not here");
        assert!(app.world().get::<StopBrake>(free).is_none(), "the brake is let go once the car stands");
    }

    #[test]
    fn a_stopped_car_has_its_driver_out_and_back_again() {
        let mut app = App::new();
        app.add_message::<CarStopped>()
            .add_message::<Release>()
            .add_message::<GetOut>()
            .add_message::<GetIn>()
            .add_message::<OpenPanel>()
            .init_resource::<Stopping>()
            .init_resource::<Clock>()
            .init_resource::<Glances>()
            .add_systems(Update, driver_out);
        let driver = app.world_mut().spawn((Body::default(), Walk::default())).id();
        let car = app.world_mut().spawn((Body::default(), Vehicle { seats: [Some(driver), None, None, None], ..default() })).id();
        app.world_mut().entity_mut(driver).insert(Seated { car, seat: 0 });
        app.world_mut().write_message(CarStopped { car });
        app.update();
        assert!(app.world().resource::<Stopping>().0.is_some(), "the driver is out of the car and on their way to the bonnet");
        // The driver is back: the stop is over.
        app.world_mut().resource_mut::<Stopping>().0.as_mut().expect("the driver is out").stage = Leave::Back;
        app.update();
        assert!(app.world().resource::<Stopping>().0.is_none(), "the driver is done");
    }

    #[derive(Resource, Default)]
    struct Opened(Vec<OpenPanel>);

    fn note_opened(mut asked: MessageReader<OpenPanel>, mut opened: ResMut<Opened>) {
        opened.0.extend(asked.read().copied());
    }

    fn driver_app() -> (App, Entity, Entity) {
        let mut app = App::new();
        app.add_message::<CarStopped>()
            .add_message::<Release>()
            .add_message::<GetOut>()
            .add_message::<GetIn>()
            .add_message::<OpenPanel>()
            .init_resource::<Stopping>()
            .init_resource::<Clock>()
            .init_resource::<Glances>()
            .init_resource::<Opened>()
            .add_systems(Update, (driver_out, note_opened.after(driver_out)));
        let driver = app.world_mut().spawn((Body::default(), Walk::default())).id();
        let car = app.world_mut().spawn((Body::default(), Vehicle { seats: [Some(driver), None, None, None], ..default() })).id();
        app.world_mut().entity_mut(driver).insert(Seated { car, seat: 0 });
        app.world_mut().write_message(CarStopped { car });
        app.update();
        (app, driver, car)
    }

    /// Walks the driver to `at` and runs the look to its end: the stage after the look is the one the test checks.
    fn finish_the_look(app: &mut App, driver: Entity, at: Vec3) {
        let now = app.world().resource::<Clock>().seconds + GETS_OUT + 0.1;
        app.world_mut().resource_mut::<Clock>().seconds = now;
        app.update();
        app.world_mut().entity_mut(driver).insert(Body { at, ..default() });
        app.update();
        let look = app.world().resource::<Clock>().seconds + LOOKS_AT_ENGINE + 0.1;
        app.world_mut().resource_mut::<Clock>().seconds = look;
    }

    #[test]
    fn a_car_with_no_bonnet_is_looked_at_from_the_corner_and_no_panel_opens() {
        let (mut app, driver, _car) = driver_app();
        // Car at the origin, facing +z: the corner by the near wheel is (1.2, 2.2).
        finish_the_look(&mut app, driver, Vec3::new(1.2, 0.0, 2.2));
        assert_eq!(app.world().resource::<Stopping>().0.map(|d| d.stage), Some(Leave::Look), "the driver is at the corner, looking");
        assert!(app.world().resource::<Opened>().0.is_empty(), "nothing is opened on a car with no bonnet");
        // The look is over, and there is no bonnet to wait for: the driver gets back in.
        app.update();
        assert_eq!(app.world().resource::<Stopping>().0.map(|d| d.stage), Some(Leave::Shut));
        app.update();
        assert_eq!(app.world().resource::<Stopping>().0.map(|d| d.stage), Some(Leave::Back), "back to the car without waiting");
        assert!(app.world().resource::<Opened>().0.is_empty());
    }

    #[test]
    fn a_car_with_a_bonnet_has_it_opened_for_the_look_and_the_driver_waits_for_it_to_shut() {
        let (mut app, driver, car) = driver_app();
        app.world_mut().resource_mut::<Stopping>().0.as_mut().expect("the driver is out").bonnet = true;
        app.world_mut().entity_mut(car).insert(oc_bodywork::wants::Panels::default());
        // The bonnet point is 2.5 m ahead of the car: (0, 2.5).
        finish_the_look(&mut app, driver, Vec3::new(0.0, 0.0, 2.5));
        let opened = app.world().resource::<Opened>().0.clone();
        assert_eq!(opened.len(), 1, "the bonnet is opened once for the look");
        assert_eq!((opened[0].car, opened[0].slot), (car, BONNET));
        assert_eq!(app.world().resource::<Stopping>().0.map(|d| d.stage), Some(Leave::Look));
        // The look ends, and the bonnet is still up: the driver waits at it rather than getting in.
        app.world_mut().entity_mut(car).get_mut::<oc_bodywork::wants::Panels>().expect("panels").all[BONNET].angle = 0.6;
        app.update();
        app.update();
        assert_eq!(app.world().resource::<Stopping>().0.map(|d| d.stage), Some(Leave::Shut), "not in over an open bonnet");
        // The bonnet is shut: the driver gets in.
        app.world_mut().entity_mut(car).get_mut::<oc_bodywork::wants::Panels>().expect("panels").all[BONNET].angle = 0.0;
        app.update();
        assert_eq!(app.world().resource::<Stopping>().0.map(|d| d.stage), Some(Leave::Back), "in once the bonnet is shut");
    }

    #[test]
    fn a_guest_is_refused_every_hack_and_the_host_or_alone_is_not() {
        let things =
            [Installation { target: Target::new(CARS + 8, Kind::CarStop, 3, None, [1.0, 2.0]), label: "Car".into(), camera: None }];
        assert_eq!(host_only(&things, true), vec![(CARS + 8, Blocked::HostOnly)], "a guest's hack is refused with the reason");
        assert!(host_only(&things, false).is_empty(), "the host and a lone player are not refused");
    }

    #[test]
    fn a_boot_is_held_open_a_stop_is_sent_and_a_horn_sounds() {
        let mut app = glue();
        let e = car(&mut app, CARS + 16, Guard::default());
        hack(&mut app, CARS + 16, Kind::CarBoot, Act::OpenBoot);
        let seen = app.world().resource::<Seen>();
        assert_eq!(seen.panels.len(), 1);
        assert_eq!((seen.panels[0].car, seen.panels[0].slot), (e, BOOT));
        hack(&mut app, CARS + 20, Kind::CarStop, Act::Stop);
        // A car that is not there cannot be stopped; the same car on the road is told to wait.
        let road = car(&mut app, CARS + 20, Guard::default());
        hack(&mut app, CARS + 20, Kind::CarStop, Act::Stop);
        let waits = app.world().resource::<Seen>().waits.clone();
        assert_eq!(waits.len(), 1);
        assert_eq!((waits[0].car, waits[0].seconds), (road, STOP_WAIT));
        assert!(waits[0].hazards, "a stopped car shows its hazards");
        car(&mut app, CARS + 24, Guard::default());
        hack(&mut app, CARS + 24, Kind::CarLure, Act::Lure);
        let sounds = app.world().resource::<Seen>().sounds.clone();
        assert_eq!(sounds.len(), 1);
        assert_eq!(sounds[0].name, HORN);
        // It sounds on for HORN_FOR seconds, a blast each HORN_EVERY, and then is quiet.
        let mut blasts = 0;
        let mut t = 0.0;
        while t < HORN_FOR + 2.0 {
            t += 0.1;
            app.world_mut().resource_mut::<Clock>().seconds = t;
            app.update();
            blasts = app.world().resource::<Seen>().sounds.len();
        }
        assert_eq!(blasts, (HORN_FOR / HORN_EVERY).ceil() as usize, "one blast each {HORN_EVERY} s for {HORN_FOR} s");
    }

    #[test]
    fn a_crossing_is_held_along_the_axis_chosen_and_all_red_when_asked() {
        let mut app = glue();
        hack(&mut app, SIGNALS + 3, Kind::Signal, Act::GreenFor(HackAxis::NorthSouth));
        hack(&mut app, SIGNALS + 3, Kind::Signal, Act::AllRed);
        let holds = app.world().resource::<Seen>().holds.clone();
        assert_eq!(holds.len(), 2);
        assert_eq!(holds[0].hold, Hold::Along(Axis::Z), "north and south is along z");
        assert_eq!(holds[1].hold, Hold::AllRed);
        assert_eq!(holds[0].seconds, HOLD);
    }

    #[test]
    fn a_block_of_lamps_is_out_while_it_is_hacked_and_comes_on_when_the_hack_runs_out() {
        let mut app = glue();
        // The change a finished hack starts, through the same function the plugin calls.
        let lamps = Target::new(LAMPS, Kind::Lamps, 1, None, [0.0, 0.0]);
        oc_hacking::world::land(&mut app.world_mut().resource_mut::<Hacks>().world, &lamps, Act::LightsOut);
        hack(&mut app, LAMPS, Kind::Lamps, Act::LightsOut);

        assert!(dark(app.world().resource::<Blackout>(), Vec2::new(10.0, 0.0)), "the lamps near it are out");
        assert!(!dark(app.world().resource::<Blackout>(), Vec2::new(500.0, 0.0)), "the lamps far off stay on");
        // The world's timer runs out: the block comes back on.
        app.world_mut().resource_mut::<Hacks>().world.tick(What::DarkBlock.span() + 1.0);
        app.update();
        assert!(app.world().resource::<Blackout>().0.is_empty(), "the lamps are on again");
    }

    /// The glue as the app has it, with the plugin's `serve` and `announce` and the city's traffic lights, and nothing else. Time runs
    /// at a tenth of a second a frame, so a connection takes its turn.
    fn real_app() -> App {
        let mut app = App::new();
        app.add_message::<Open>()
            .add_message::<Summon>()
            .add_message::<oc_contract::Crime>()
            .add_message::<Alarm>()
            .add_message::<oc_contract::Notice>()
            .add_message::<Hint>()
            .add_message::<oc_missions::wants::AppOpened>()
            .add_message::<SignalHold>()
            .add_message::<WaitThere>()
            .add_message::<OpenPanel>()
            .add_message::<PlaySound>()
            .add_message::<Release>()
            .add_message::<GetIn>()
            .add_message::<GetOut>()
            .add_plugins(HackingGlue)
            .init_resource::<oc_hacking::plugin::Hacks>()
            .init_resource::<Installed>()
            .init_resource::<oc_contract::Menu>()
            .init_resource::<oc_contract::Pressed>()
            .init_resource::<oc_contract::Wallet>()
            .insert_resource(Clock { dt: 0.1, ..default() })
            .init_resource::<Rooms>()
            .init_resource::<PhoneApps>()
            .init_resource::<oc_hacking::view::Screen>()
            .init_resource::<Seen>()
            .add_systems(Update, (oc_hacking::plugin::serve, oc_hacking::plugin::announce.after(oc_hacking::plugin::serve)))
            .add_systems(Update, tally.after(effects));
        app
    }

    /// A hack that finishes closes the phone. In that same frame the crossing must be held, and it must still be held in the next
    /// frame, when `nearby` has dropped the installation (the phone is shut and nothing is in the list). Found in the lamp play: the
    /// hack was lost when `landed` ran before `announce`, so it read the message a frame late, after the installation was gone.
    #[test]
    fn a_finished_hack_on_traffic_lights_holds_the_crossing_in_its_own_frame() {
        let mut app = real_app();
        let junction = oc_traffic::wants::Junction { id: "j".into(), at: Vec2::new(1.0, 2.0), lamps: default(), walk: default() };
        app.insert_resource(Signals { junctions: vec![junction], ..default() });
        app.world_mut().spawn((Player, Body { at: Vec3::new(1.0, 0.0, 2.0), ..default() }, oc_contract::Act::Move));
        let target = Target::new(SIGNALS, Kind::Signal, 2, None, [1.0, 2.0]);
        let session = oc_hacking::session::Session::new(target, Act::GreenFor(HackAxis::NorthSouth), 7).expect("a session for this gear");
        app.world_mut().resource_mut::<oc_hacking::plugin::Hacks>().session = Some(session);
        press_out(&mut app);
        // The connection ended in the frame it was carried out: the crossing is held then, not a frame later.
        assert_eq!(app.world().resource::<Seen>().holds.len(), 1, "the crossing is held in the frame the hack goes in");
        app.update();
        assert_eq!(app.world().resource::<Seen>().holds.len(), 1, "and it is still one hold a frame later");
    }

    /// The same hand-off for a car on the road: its stop is carried out in the frame the connection ends, so the car's hazards go on
    /// in that frame, with its driver out of it.
    #[test]
    fn a_finished_car_stop_on_the_road_puts_its_hazards_on_in_its_own_frame() {
        let mut app = real_app();
        let driver = app.world_mut().spawn((Body::default(), Walk::default())).id();
        let car = app
            .world_mut()
            .spawn((
                Body { at: Vec3::new(1.0, 0.0, 2.0), ..default() },
                Motion::Guided,
                Vehicle { keeper: Keeper::Civilian, model: "mote_hatch".into(), seats: [Some(driver), None, None, None], ..default() },
            ))
            .id();
        app.world_mut().entity_mut(driver).insert(Seated { car, seat: 0 });
        app.world_mut().spawn((Player, Body { at: Vec3::new(1.0, 0.0, 2.0), ..default() }, oc_contract::Act::Move));
        let id = CARS.wrapping_add(car.index().index().wrapping_mul(8)).wrapping_add(STOP);
        let target = Target::new(id, Kind::CarStop, 3, None, [1.0, 2.0]);
        let session = oc_hacking::session::Session::new(target, Act::Stop, 7).expect("a session for this gear");
        app.world_mut().resource_mut::<oc_hacking::plugin::Hacks>().session = Some(session);
        press_out(&mut app);
        assert_eq!(app.world().resource::<Seen>().stops, 1, "the car is stopped in the frame the hack goes in");
        let waits = app.world().resource::<Seen>().waits.clone();
        assert!(waits.iter().any(|w| w.car == car && w.hazards), "and traffic is asked for its hazards in that frame: {waits:?}");
    }

    #[test]
    fn a_hack_on_a_car_that_is_no_longer_there_does_nothing() {
        let mut app = glue();
        hack(&mut app, CARS + 40, Kind::ParkedCar, Act::Unlock);
        assert!(app.world().resource::<Seen>().panels.is_empty());
    }

    #[test]
    fn only_the_cars_near_the_player_are_in_the_phone_while_it_is_open() {
        let mut app = App::new();
        app.add_message::<Open>().init_resource::<Hacks>().init_resource::<Installed>().init_resource::<Near>();
        app.add_systems(Update, nearby);
        app.world_mut().spawn((Player, Body { at: Vec3::ZERO, ..default() }));
        let near = app
            .world_mut()
            .spawn((
                Body { at: Vec3::new(5.0, 0.0, 5.0), ..default() },
                Vehicle { model: "mote_hatch".into(), ..default() },
                Motion::Still,
                Guarded(Guard::default()),
            ))
            .id();
        app.world_mut().spawn((
            Body { at: Vec3::new(400.0, 0.0, 0.0), ..default() },
            Vehicle { model: "far".into(), ..default() },
            Motion::Still,
        ));
        // Shut: nothing is looked at.
        app.update();
        assert!(app.world().resource::<Near>().cars.is_empty());
        app.world_mut().write_message(Open);
        app.update();
        let cars = app.world().resource::<Near>().cars.clone();
        assert_eq!(
            cars.len(),
            3,
            "a parked car with a lock offers unlock and alarm, a horn and a boot; no engine, it is started: {cars:?}"
        );
        assert!(cars.iter().all(|(_, e)| *e == near));
    }
}

#[cfg(test)]
mod summons {
    use super::*;
    use oc_hacking::{
        cameras::Camera as HackCamera,
        target::{Kind, Target},
    };

    /// What the alarm message reader saw, by place.
    #[derive(Resource, Default)]
    struct Heard(Vec<Vec3>);
    fn hear(mut alarms: MessageReader<Alarm>, mut heard: ResMut<Heard>) {
        heard.0.extend(alarms.read().map(|a| a.at));
    }

    #[test]
    fn a_hack_on_the_alarm_is_seen_by_the_robbery_while_it_lasts() {
        let mut hacks = Hacks::default();
        let box_ = Target::new(12, Kind::Alarm, 2, Some(2), [1.0, 1.0]);
        assert!(!alarm_off(&hacks, 1));
        hacks.world.begin(&box_, What::AlarmOff);
        assert!(alarm_off(&hacks, 1), "the second back room (place 2) is quiet");
        assert!(!alarm_off(&hacks, 0), "and only that one");
        hacks.world.tick(200.0);
        assert!(!alarm_off(&hacks, 1), "the alarm rings again once the hack has run out");
    }

    #[test]
    fn a_looped_camera_keeps_nothing_and_a_wiped_one_tells_nothing() {
        let mut hacks = Hacks::default();
        hacks.cameras.push(HackCamera::new(10, Some(1), 1, [0.0, 3.0, 9.0], 0.0));
        assert!(!looped(&hacks, 0));
        hacks.cameras[0].loop_on();
        assert!(looped(&hacks, 0) && !looped(&hacks, 1));
        assert!(!wiped(&hacks, 0));
        hacks.wiped.push(1);
        assert!(wiped(&hacks, 0) && !wiped(&hacks, 1));
    }

    #[test]
    fn a_summon_for_the_police_sends_the_siren_to_its_place() {
        let mut app = App::new();
        app.add_message::<Summon>().add_message::<Alarm>().init_resource::<Heard>().add_systems(Update, (summon, hear).chain());
        let at = Vec3::new(4.0, 1.0, -2.0);
        app.world_mut().write_message(Summon { told: Told::Police, at, target: 12 });
        app.world_mut().write_message(Summon { told: Told::Patrol, at: Vec3::ZERO, target: 13 });
        app.update();
        let heard = &app.world().resource::<Heard>().0;
        assert_eq!(heard, &vec![at], "the police are called to the place; a patrol is not answered yet");
    }
}

/// The output's size for the picture of a watched camera: the window, or the picture a play draws.
fn screen(output: Option<Res<crate::stage::Output>>, mut screen: ResMut<oc_hacking::view::Screen>) {
    if let Some(output) = output
        && screen.0 != output.size
    {
        screen.0 = output.size;
    }
}

/// The places on the real city's rooms: every back room with a safe is one of the street's rooms, and its camera hangs inside it.
#[cfg(test)]
mod city_places {
    use super::*;

    #[test]
    fn each_back_room_is_found_by_name_and_its_camera_is_inside_it() {
        let rooms = Rooms(oc_interiors::rooms());
        let placed = places(&rooms);
        for back in BACKS.iter() {
            let room = rooms.0.iter().find(|r| r.name == back.shop).unwrap_or_else(|| panic!("no room called {}", back.shop));
            let camera = placed
                .iter()
                .find(|i| {
                    i.target.place == Some(BACKS.iter().position(|b| b.shop == back.shop).unwrap() as u32 + 1)
                        && i.target.kind == oc_hacking::target::Kind::Camera
                })
                .unwrap_or_else(|| panic!("no camera in {}", back.shop));
            let [x, z] = camera.target.at;
            assert!(
                x >= room.low.x - 0.5 && x <= room.high.x + 0.5 && z >= room.low.y - 0.5 && z <= room.high.y + 0.5,
                "{}: camera at {x}, {z} is not in its room {:?} {:?}",
                back.shop,
                room.low,
                room.high
            );
        }
    }
}

#[cfg(test)]
mod menu_room {
    use super::*;
    use oc_hacking::{
        plugin::{Installation, Installed, Page, menu_of},
        target::{Kind, Target},
    };
    use oc_hud::pages::{Look, Row, Sheet, list_shown};

    /// Every row of every page is drawn whole by the HUD at 1280 by 720 and at 1920 by 1080: nothing is cut, neither by the
    /// HUD nor by a name shortened to an ellipsis. The whole label of the chosen thing is in the note.
    #[test]
    fn every_menu_row_is_drawn_whole_at_720p_and_1080p() {
        let mut hacks = Hacks::default();
        let mut things: Vec<Installation> = (1..=10)
            .map(|i| Installation {
                target: Target::new(i, Kind::ParkedCar, 1, None, [i as f32 * 3.0, 0.0]),
                label: format!("Bobbin city, parked car number {i}"),
                camera: None,
            })
            .collect();
        things.push(Installation {
            target: Target::new(40, Kind::Alarm, 2, Some(1), [1.0, 0.0]),
            label: "Quay Credit Bank, alarm box by the door".into(),
            camera: None,
        });
        things.push(Installation {
            target: Target::new(41, Kind::Lights, 2, None, [2.0, 0.0]),
            label: "Traffic lights, the very long junction by the quay".into(),
            camera: None,
        });
        let inst = Installed(things);
        hacks.listed = inst.0.iter().map(|i| (i.target.id, i.label.clone())).collect();
        for (w, h) in [(1280, 720), (1920, 1080)] {
            for page in [Page::Things, Page::Thing(1), Page::Thing(40), Page::Shop] {
                hacks.page = page;
                let menu = menu_of(&mut hacks, &inst, Vec3::ZERO);
                let sheet = Sheet {
                    rows: menu
                        .rows
                        .iter()
                        .map(|r| Row { text: r.text.clone(), right: r.right.clone(), greyed: r.greyed, ..Default::default() })
                        .collect(),
                    look: Look::Panel,
                    ..Default::default()
                };
                let places = sheet.places(w, h);
                assert!(!sheet.rows.is_empty(), "{page:?} has rows");
                for row in &sheet.rows {
                    let (text, right) = list_shown(row, places.text_room());
                    assert!(
                        !row.text.contains('…') && !row.right.contains('…'),
                        "{w} x {h}, {page:?}: '{}' + '{}' is cut short",
                        row.text,
                        row.right
                    );
                    assert_eq!(
                        (text.as_str(), right.as_str()),
                        (row.text.trim_start(), row.right.as_str()),
                        "{w} x {h}, {page:?}: '{}' + '{}' is cut on the screen",
                        row.text,
                        row.right
                    );
                }
            }
        }
    }
}
