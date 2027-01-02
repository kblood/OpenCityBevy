//! Puts the sequences on the stage: the cast, their cars, boats and aircraft, the camera, the light, the sound and the words. The
//! game stands still meanwhile. Whatever a sequence needs of it is lent for the picture only and given back at the start of the next
//! frame, so nothing of the game knows whether somebody has watched or skipped.

use crate::{
    cab,
    car::Car,
    core::{self, Between, Built, Fleet},
    doors::{self, Entering},
    game::{Eye, Game},
    join::{saves::Fresh, water::holds},
    look::{Blur, Sharp},
    ride,
};
use bevy::{ecs::system::SystemParam, prelude::*};
use oc_air::{
    flight::Craft as Flight,
    plugin::{Aircraft, Hangar},
    spec::IDS,
};
use oc_birds::wants::BirdMesh;
use oc_contract::*;
use oc_farm::wants::FarmMesh;
use oc_figures::{
    looks::{Hat, HatShape, Kind as Figure, Looks, Top},
    wants::{Colours, Rides, Wears},
};
use oc_hud::{
    settings::Settings,
    wants::{self as hud, AtTitle, FilmCard, FilmKeys, LoadSlot, NewGame, WatchIntro},
};
use oc_missions::wants::Film as MissionFilm;
use oc_scenes::{
    film::{Pose, Who},
    plugin::Direct,
    scene::{CROWD, Does, Kind, Made, Part, colour},
    track::turn,
    wants::{CastReady, Levers, Picture, Roll, Rolled, Showing, Version},
};
use oc_sealife::wants::SeaMesh;
use oc_sky::{look::Air, wants::SceneAir, weather::Kind as Sky};
use oc_sound::{
    table,
    wants::{Hum, Score},
};
use oc_vehicles::bike::Bike;
use oc_water::{
    plugin::{Craft, Yard},
    wants::Swimmer,
};
use oc_wildlife::wants::WildlifeMesh;
use oc_zoo::wants::ZooMesh;
use std::collections::{HashMap, HashSet};

/// The sequence of a new game.
const INTRO: &str = "intro";
const OWNER: &str = "scenes";
/// So many of the cast are made in one frame, and so many frames they have to get their shapes, all behind the black.
const FEW: usize = 6;
const DRESSED: u8 = 4;
/// Whoever is not in the shot waits here, too far away for any eye or ear.
const AWAY: Vec3 = Vec3::new(0.0, -5000.0, 0.0);
/// The city's own people and cars that are lent to the last shot, metres from the player.
const LIVE: f32 = 120.0;
/// So many seconds a sequence waits for a player who falls, lies or has a car door in their hand.
const WAITS: f32 = 6.0;

/// On whatever moves and has no [`Body`] of its own, such as a torch that somebody holds: a sequence leaves it out of its picture,
/// like everything with a body.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Moves;

/// Sequences are off, whatever the player's settings say: in tests and scripts, until one asks for them.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FilmsOff(pub bool);

/// A new game is about to begin with its intro.
#[derive(Resource, Default)]
struct Curtain {
    /// The world is not yet as a new game begins.
    waits: bool,
    /// Black, for at most so many seconds more, until the sequence has the picture.
    black: f32,
}

/// Those who play in a sequence, in the order of its cast, and then the passers-by: cars, people, and the drivers of the cars. The last are
/// drivers for the cars and boats of the cast.
#[derive(Resource, Default)]
struct Troupe {
    number: u32,
    all: Vec<Entity>,
    cast: usize,
    /// Which of the cast somebody can be seen to drive. Each has a driver, for the shots in which it goes and the file puts nobody there.
    helms: Vec<usize>,
    /// Frames since the last was made.
    since: u8,
    /// Whether the city's own movers can come from where they would have been, for the last shot.
    movers: Option<Movers>,
}
type Movers = HashMap<Entity, Vec3>;

/// What the game has of its own while a sequence uses it.
#[derive(Resource, Default)]
struct Lent(Option<Own>);
struct Own {
    eye: Eye,
    view: View,
    clock: Clock,
    weather: Weather,
    bodies: Vec<(Entity, Body, Transform, Option<[f32; 2]>)>,
    /// Who was in sight and is left out of this picture.
    hidden: Vec<(Entity, Visibility)>,
}

pub struct ScenesJoin;
impl Plugin for ScenesJoin {
    fn build(&self, app: &mut App) {
        let game = resource_exists::<Game>;
        app.init_resource::<FilmsOff>()
            .init_resource::<Curtain>()
            .init_resource::<Troupe>()
            .init_resource::<Lent>()
            .configure_sets(Update, Direct.after(Between::Begin).before(Phase::Think))
            .add_systems(
                Update,
                (
                    give_back.run_if(game).after(Phase::Input).before(Between::Begin),
                    (asked, levers).chain().run_if(game).after(Between::Begin).before(Direct),
                    (gather, play, lend, show).chain().run_if(game).after(Direct).before(Phase::Think),
                    // Whoever draws has shown them again by then.
                    leave_out.after(Phase::Show),
                ),
            );
    }
}

// ---- when ---------------------------------------------------------------------------------------------------------------

/// Whether sequences are played at all, and how much of them.
fn version(off: &FilmsOff, settings: &Settings) -> Version {
    match settings.films {
        _ if off.0 => Version::Off,
        0 => Version::Full,
        1 => Version::Short,
        _ => Version::Off,
    }
}

fn asked(
    (time, off, settings, fresh, showing): (Res<Time<Real>>, Res<FilmsOff>, Res<Settings>, Res<Fresh>, Res<Showing>),
    (title, mut was_title): (Res<AtTitle>, Local<bool>),
    (mut new, mut load, mut watch): (MessageReader<NewGame>, MessageReader<LoadSlot>, MessageReader<WatchIntro>),
    (mut missions, mut restored, mut rolled): (MessageReader<MissionFilm>, MessageReader<Restored>, MessageReader<Rolled>),
    mut again: MessageReader<oc_missions::wants::Memory>,
    mut curtain: ResMut<Curtain>,
    mut levers: ResMut<Levers>,
    mut roll: MessageWriter<Roll>,
    mut seen: Local<HashSet<String>>,
) {
    let (new, loads) = (new.read().count() > 0, load.read().count() > 0);
    // Whoever goes to the title page in the middle of one has left the game that it belongs to.
    levers.stop = new || loads || title.0 && !*was_title;
    *was_title = title.0;
    if curtain.black > 0.0 {
        let begun = showing.on || rolled.read().any(|r| r.id == INTRO);
        curtain.black = if begun || loads { 0.0 } else { (curtain.black - time.delta_secs().min(0.1)).max(0.0) };
    }
    rolled.clear();
    if new {
        curtain.waits = true;
        curtain.black = if version(&off, &settings) == Version::Off { 0.0 } else { 4.0 };
    } else if loads {
        curtain.waits = false;
    } else if curtain.waits && !fresh.0 {
        curtain.waits = false;
        roll.write(Roll(INTRO.into()));
    }
    if watch.read().count() > 0 {
        roll.write(Roll(INTRO.into()));
    }
    // Another life may see them again, and so may who plays a finished mission again; another try at the same mission does not have to.
    if restored.read().count() + again.read().count() > 0 {
        seen.clear();
    }
    for film in missions.read() {
        if seen.insert(film.0.clone()) {
            roll.write(Roll(film.0.clone()));
        }
    }
}

fn levers(
    (game, title, keys, pressed, menu): (Res<Game>, Res<AtTitle>, Res<FilmKeys>, Res<Pressed>, Res<Menu>),
    (off, settings, time): (Res<FilmsOff>, Res<Settings>, Res<Time<Real>>),
    player: Query<(&Body, &Act, Has<Dead>, Has<Entering>, (Has<Swimmer>, Has<Seated>)), With<Player>>,
    mut levers: ResMut<Levers>,
    mut unsteady: Local<f32>,
) {
    let Ok((body, act, dead, entering, (swims, sits))) = player.single() else { return };
    let falls = !swims && !sits && body.velocity.y.abs() > 0.5;
    if entering || falls || matches!(act, Act::Limp | Act::GetIn | Act::GetOut | Act::HandsUp | Act::Cuffed) {
        *unsteady += time.delta_secs().min(0.1);
    } else {
        *unsteady = 0.0;
    }
    let steady = *unsteady == 0.0 || *unsteady > WAITS;
    let plays = pressed.focus == Focus::Game && menu.owner.is_empty() && !dead && steady;
    let new = Levers {
        skip: keys.skip,
        paused: keys.paused,
        free: game.ready && (title.0 || plays),
        title: title.0,
        stop: levers.stop,
        // Whoever asks for it on the title page wants to see it.
        version: if title.0 { Version::Full } else { version(&off, &settings) },
        me: body.at,
    };
    levers.set_if_neq(new);
}

// ---- who ----------------------------------------------------------------------------------------------------------------

#[derive(SystemParam)]
struct Makers<'w> {
    fleet: Res<'w, Fleet>,
    yard: Option<Res<'w, Yard>>,
    hangar: Option<Res<'w, Hangar>>,
}

/// Cars that nobody notices, with everyday paint.
const TRAFFIC: [&str; 9] =
    ["merrow_sedan", "mote_hatch", "linden_saloon", "bobbin_city", "harrow_pickup", "halden_suv", "vireo_coupe", "carter_van", "city_taxi"];
const PAINTS: [u32; 7] = [0x8f9aa3, 0xd9d4c5, 0x3b4a5a, 0x8a3b32, 0x4f6b57, 0xb9a27a, 0x2b2d31];

/// The cast is made behind the black, a few in each frame, once the game stands still; and it goes with the sequence.
fn gather(
    mut commands: Commands,
    (showing, pressed, makers): (Res<Showing>, Res<Pressed>, Makers),
    hero: Query<(&Person, Option<&Wears>, Option<&Colours>), With<Player>>,
    mut troupe: ResMut<Troupe>,
    mut ready: ResMut<CastReady>,
) {
    if !troupe.all.is_empty() && (!showing.on || showing.number != troupe.number) {
        for e in troupe.all.drain(..) {
            commands.entity(e).try_despawn();
        }
    }
    if showing.number != troupe.number || !showing.on {
        *troupe = Troupe { number: showing.number, cast: showing.cast.len(), helms: helms(&showing.cast), ..default() };
        ready.set_if_neq(CastReady(false));
    }
    // Nothing of the game may see them, so they come only when it does not look.
    if !showing.frozen || pressed.focus != Focus::Paused || ready.0 {
        return;
    }
    let [cars, people] = showing.crowd;
    let crowd = troupe.cast + 2 * cars + people;
    let whole = crowd + troupe.helms.len();
    for i in (troupe.all.len()..whole).take(FEW) {
        let e = match showing.cast.get(i) {
            Some(part) => cast(&mut commands, part, &makers, &hero),
            None if i - troupe.cast < cars => {
                let n = i - troupe.cast;
                let paint = if TRAFFIC[n % TRAFFIC.len()] == "city_taxi" { 0xd9a92c } else { PAINTS[n * 3 % PAINTS.len()] };
                car(&mut commands, &makers.fleet, TRAFFIC[n % TRAFFIC.len()], paint)
            }
            None if i >= crowd => driver(&mut commands, &showing.cast[troupe.helms[i - crowd]], 71_003 + 17 * i as u32),
            None => person(&mut commands, Role::Civilian, 71_003 + 17 * i as u32),
        };
        commands.entity(e).try_insert(Cast);
        troupe.all.push(e);
        troupe.since = 0;
    }
    if troupe.all.len() == whole {
        troupe.since += 1;
        ready.set_if_neq(CastReady(troupe.since > DRESSED));
    }
}

fn person(commands: &mut Commands, role: Role, seed: u32) -> Entity {
    let body = Body { at: AWAY, ..default() };
    let seen = (Transform::from_translation(AWAY), Visibility::default());
    commands.spawn((Person { role, seed }, body, Act::Move, Motion::Guided, Owner(OWNER), seen)).id()
}

/// Nobody can look into these.
const CLOSED: [&str; 2] = ["army_scout", "army_tracked"];

fn helms(cast: &[Part]) -> Vec<usize> {
    let open = |part: &Part| match part.kind() {
        Ok(Kind::Car(model)) => !CLOSED.contains(&model),
        Ok(Kind::Boat(_)) => true,
        _ => false,
    };
    (0..cast.len()).filter(|i| open(&cast[*i])).collect()
}

/// Whether this one of the cast goes somewhere in the shot with nobody at the wheel.
fn unmanned(poses: &[Pose], part: usize) -> bool {
    poses.iter().any(|p| p.who == Who::Cast(part) && p.goes) && !poses.iter().any(|p| p.seat == Some((part, 0)))
}

/// Somebody who looks as if they drive that for a living.
fn driver(commands: &mut Commands, part: &Part, seed: u32) -> Entity {
    let model = if let Ok(Kind::Car(model)) = part.kind() { model } else { "" };
    if model.starts_with("police") {
        return person(commands, Role::Officer, seed);
    }
    let e = person(commands, Role::Story, seed);
    if model.starts_with("army") {
        let [top, legs, hat] = ["#9a9468", "#8a855c", "#6b7350"].map(|c| Some(c.to_string()));
        if let Some(looks) = dressed(seed, &Made { top, legs, hat, ..default() }) {
            commands.entity(e).try_insert(Wears(looks));
        }
    }
    e
}

fn car(commands: &mut Commands, fleet: &Fleet, model: &str, paint: u32) -> Entity {
    let model = fleet.find(model);
    let mut e = commands.spawn(core::car_bundle(fleet, model, paint, Keeper::Story, OWNER, AWAY, 0.0, Motion::Guided));
    core::as_bike(&mut e, fleet, model, AWAY, 0.0);
    e.id()
}

fn cast(
    commands: &mut Commands,
    part: &Part,
    makers: &Makers,
    hero: &Query<(&Person, Option<&Wears>, Option<&Colours>), With<Player>>,
) -> Entity {
    let paint = |made: &Made| made.paint.as_deref().and_then(colour).unwrap_or(0xe8e4d8);
    let plain = Made::default();
    let made = if let Part::Made(made) = part { made } else { &plain };
    match part.kind() {
        Ok(Kind::Person(seed)) => {
            let e = person(commands, Role::Story, seed);
            if let Some(looks) = dressed(seed, made) {
                commands.entity(e).try_insert(Wears(looks));
            }
            e
        }
        Ok(Kind::Car(model)) => car(commands, &makers.fleet, model, paint(made)),
        Ok(Kind::Boat(model)) => {
            let boat = makers.yard.as_ref().and_then(|yard| Craft::staged(yard, model, paint(made), AWAY));
            let e = commands.spawn((Owner(OWNER), Transform::from_translation(AWAY), Visibility::default())).id();
            if let Some(boat) = boat {
                commands.entity(e).try_insert(boat);
            }
            e
        }
        Ok(Kind::Plane(model)) => {
            let e = commands.spawn_empty().id();
            if let (Some(hangar), Some(kind)) = (&makers.hangar, IDS.iter().position(|id| *id == model)) {
                let craft = Aircraft::new(kind, Flight::flying(&hangar.0[kind].spec, AWAY, 0.0, 0.0));
                commands.entity(e).try_insert(craft.bundle(hangar, paint(made), Keeper::Story));
            }
            e
        }
        Ok(Kind::You) | Err(_) => {
            let Ok((own, wears, colours)) = hero.single() else { return person(commands, Role::Player, 1) };
            let e = person(commands, own.role, own.seed);
            if let Some(wears) = wears {
                commands.entity(e).try_insert(*wears);
            }
            if let Some(colours) = colours {
                commands.entity(e).try_insert(*colours);
            }
            e
        }
    }
}

/// What the file says they wear, over what their seed says.
fn dressed(seed: u32, made: &Made) -> Option<Looks> {
    let [top, legs, hat, coat, hair] = [&made.top, &made.legs, &made.hat, &made.coat, &made.hair].map(|c| c.as_deref().and_then(colour));
    if [top, legs, hat, coat, hair] == [None; 5] {
        return None;
    }
    let mut looks = Looks::new(Figure::Civilian, seed);
    // A file that dresses them names the whole outfit: no cap from the seed unless the file names one.
    let dressed_in = [top, legs, hat, coat].iter().any(Option::is_some);
    if let Some(coat) = coat {
        (looks.top, looks.cloth, looks.under) = (Top::Coat, coat, top.unwrap_or(looks.under));
    } else if let Some(top) = top {
        looks.cloth = top;
    }
    looks.leg_cloth = legs.unwrap_or(looks.leg_cloth);
    looks.hair = hair.unwrap_or(looks.hair);
    looks.hat = match hat {
        Some(colour) => Some(Hat { shape: HatShape::Cap, colour, band: colour }),
        None if dressed_in => None,
        None => looks.hat,
    };
    Some(looks)
}

// ---- where, and doing what ----------------------------------------------------------------------------------------------

type Folk<'w, 's> = Query<
    'w,
    's,
    (&'static mut Body, &'static mut Transform, &'static mut Act, Option<&'static Pastime>, Option<&'static Seated>, Has<Rides>),
    (With<Cast>, With<Person>),
>;
type Wheels<'w, 's> = Query<
    'w,
    's,
    (&'static mut Body, &'static mut Transform, &'static mut Vehicle, &'static mut Car, &'static Built, Option<&'static mut Bike>),
    (With<Cast>, Without<Person>, Without<Craft>, Without<Aircraft>),
>;
type Hulls<'w, 's> =
    Query<'w, 's, (&'static mut Body, &'static mut Vehicle, &'static mut Craft), (With<Cast>, Without<Person>, Without<Aircraft>)>;
type Wings<'w, 's> =
    Query<'w, 's, (&'static mut Body, &'static mut Aircraft, &'static mut Vehicle, Has<Hum>), (With<Cast>, Without<Person>)>;

fn doing(does: Does) -> (Act, Option<Pastime>) {
    match does {
        Does::Nothing => (Act::Move, None),
        Does::Talk => (Act::Talk, None),
        Does::Phone => (Act::CallPhone, None),
        Does::Sit => (Act::Sit, None),
        Does::HandsUp => (Act::HandsUp, None),
        Does::Cower => (Act::Cower, None),
        Does::Film => (Act::Move, Some(Pastime::Film { both: true })),
        Does::Umbrella => (Act::Move, Some(Pastime::Umbrella { colour: 1 })),
        Does::Guitar => (Act::Move, Some(Pastime::Guitar)),
        Does::Meal => (Act::Sit, Some(Pastime::Meal { table: true })),
        Does::Jog => (Act::Move, Some(Pastime::Jog)),
    }
}

/// Everybody of the shot goes to their mark; the others go away.
fn play(
    mut commands: Commands,
    (showing, fleet, yard, hangar): (Res<Showing>, Res<Fleet>, Option<Res<Yard>>, Option<Res<Hangar>>),
    troupe: Res<Troupe>,
    (mut folk, mut wheels, mut hulls, mut wings): (Folk, Wheels, Hulls, Wings),
    // The film and the shot before.
    mut last: Local<(u32, usize)>,
    glanced: Query<Entity, With<oc_figures::wants::Glance>>,
) {
    if showing.picture.is_none() || troupe.all.is_empty() {
        // Nobody of a film looks at anything once the film is over.
        for e in &glanced {
            commands.entity(e).try_remove::<oc_figures::wants::Glance>();
        }
        return;
    }
    let crowd = troupe.cast;
    let of = |who: Who| match who {
        Who::Cast(i) => troupe.all.get(i).copied(),
        // Without cars the people come right after the cast.
        Who::Extra(i) if i >= CROWD[0] => troupe.all.get(crowd + showing.crowd[0] + i - CROWD[0]).copied(),
        Who::Extra(i) => troupe.all.get(crowd + i).copied(),
    };
    let (new, dt) = (*last != (showing.number, showing.shot), showing.dt);
    if new {
        *last = (showing.number, showing.shot);
        let here: HashSet<Entity> = showing.poses.iter().filter_map(|p| of(p.who)).collect();
        for e in troupe.all.iter().filter(|e| !here.contains(e)) {
            if let Ok((mut body, mut transform, ..)) = folk.get_mut(*e) {
                (body.at, body.velocity, transform.translation) = (AWAY, Vec3::ZERO, AWAY);
            } else if let Ok((mut body, mut transform, _, mut car, built, _)) = wheels.get_mut(*e) {
                car.set_middle(&fleet.models[built.model], AWAY, 0.0);
                (body.at, body.velocity, transform.translation) = (AWAY, Vec3::ZERO, AWAY);
            } else if let Ok((mut body, ..)) = hulls.get_mut(*e) {
                (body.at, body.velocity) = (AWAY, Vec3::ZERO);
            } else if let Ok((mut body, mut plane, ..)) = wings.get_mut(*e) {
                (body.at, body.velocity, plane.craft.at) = (AWAY, Vec3::ZERO, AWAY);
                commands.entity(*e).try_remove::<Hum>();
            }
        }
    }
    // First whoever stands on their own feet, wheels, keel or wings, then those who sit in them.
    for pose in showing.poses.iter().filter(|p| p.seat.is_none()) {
        let Some(e) = of(pose.who) else { continue };
        if let Ok((mut body, mut transform, mut act, pastime, seated, _)) = folk.get_mut(e) {
            let (does, passes) = doing(pose.does);
            act.set_if_neq(does);
            if pastime.copied() != passes {
                match passes {
                    Some(p) => _ = commands.entity(e).try_insert(p),
                    None => _ = commands.entity(e).try_remove::<Pastime>(),
                }
            }
            if seated.is_some() {
                commands.entity(e).try_remove::<(Seated, Rides)>();
            }
            stand(&mut body, pose);
            *transform = Transform::from_translation(pose.at).with_rotation(Quat::from_rotation_y(pose.yaw));
            match pose.glance {
                Some((at, lag)) => _ = commands.entity(e).try_insert(oc_figures::wants::Glance { at, lag }),
                None => _ = commands.entity(e).try_remove::<oc_figures::wants::Glance>(),
            }
        } else if let Ok((mut body, mut transform, mut vehicle, mut car, built, bike)) = wheels.get_mut(e) {
            let model = &fleet.models[built.model];
            if new {
                car.set_middle(model, pose.at, pose.yaw);
                car.yaw_rate = 0.0;
            }
            car.follow(model, pose.at, pose.yaw, Vec2::new(pose.velocity.x, pose.velocity.z), dt);
            if let (Some(mut bike), Some(parts)) = (bike, &model.bike) {
                ride::follow(&mut car, &mut bike, parts.spec, dt);
            }
            stand(&mut body, pose);
            *transform = Transform::from_translation(pose.at).with_rotation(Quat::from_rotation_y(pose.yaw));
            (vehicle.lights, vehicle.siren, vehicle.blinker) = (pose.lights, pose.siren, pose.blinker);
        } else if let Ok((mut body, mut vehicle, mut craft)) = hulls.get_mut(e) {
            stand(&mut body, pose);
            // It rides the swell.
            let t = showing.t + e.index_u32() as f32 % 7.0;
            body.at.y += 0.09 * (t * 1.1).sin();
            let boat = &mut craft.boat;
            (boat.at, boat.yaw, boat.velocity) = (body.at, pose.yaw, pose.velocity);
            (boat.pitch, boat.roll) = (0.025 * (t * 1.3).sin(), 0.03 * (t * 0.9).cos());
            let speed = pose.velocity.length();
            boat.throttle = (speed / 9.0).min(1.0);
            (boat.spin, boat.oars) = ((boat.spin + 2.7 * boat.throttle * dt).fract(), (boat.oars + 0.45 * speed.min(1.0) * dt).fract());
            (vehicle.lights, vehicle.siren) = (pose.lights, pose.siren);
        } else if let Ok((mut body, mut plane, mut vehicle, hums)) = wings.get_mut(e) {
            vehicle.seats.fill(None);
            stand(&mut body, pose);
            let flies = pose.velocity != Vec3::ZERO || pose.lights;
            let craft = &mut plane.craft;
            (craft.at, craft.velocity) = (pose.at, pose.velocity);
            craft.turn = Quat::from_rotation_y(pose.yaw) * Quat::from_rotation_x(-pose.pitch) * Quat::from_rotation_z(pose.bank);
            (craft.engine, craft.rotor, craft.touching) = (flies, if flies { 1.0 } else { 0.0 }, !flies);
            let (kind, craft) = (plane.kind, plane.craft);
            plane.moving.follow(&craft, dt);
            if flies && !hums {
                let heli = IDS[kind].contains("heli");
                let (sound, pitch) = if heli { ("rotor", 1.0) } else { ("propeller", 0.95) };
                commands.entity(e).try_insert(Hum { sound, volume: 0.8, pitch });
            } else if !flies && hums {
                commands.entity(e).try_remove::<Hum>();
            }
        }
    }
    let models = (&*fleet, yard.as_deref(), hangar.as_deref());
    for pose in &showing.poses {
        if let (Some((car, seat)), Some(e)) = (pose.seat, of(pose.who))
            && let Some(car) = troupe.all.get(car)
        {
            sit(e, *car, seat, &mut commands, models, (&mut folk, &mut wheels, &mut hulls, &mut wings));
        }
        // Every car of the crowd has somebody at the wheel.
        if let Who::Extra(i) = pose.who
            && i < CROWD[0]
            && let (Some(car), Some(e)) = (of(pose.who), troupe.all.get(crowd + showing.crowd[0] + showing.crowd[1] + i))
        {
            sit(*e, car, 0, &mut commands, models, (&mut folk, &mut wheels, &mut hulls, &mut wings));
        }
    }
    // And so has every one of the cast that goes.
    let first = crowd + 2 * showing.crowd[0] + showing.crowd[1];
    for (n, part) in troupe.helms.iter().enumerate() {
        let (Some(car), Some(e)) = (troupe.all.get(*part).copied(), troupe.all.get(first + n).copied()) else { continue };
        if unmanned(&showing.poses, *part) {
            sit(e, car, 0, &mut commands, models, (&mut folk, &mut wheels, &mut hulls, &mut wings));
        } else if new {
            let vehicle = wheels.get_mut(car).map(|w| w.2).or_else(|_| hulls.get_mut(car).map(|h| h.1));
            if let Ok(mut vehicle) = vehicle
                && vehicle.seats[0] == Some(e)
            {
                vehicle.seats[0] = None;
            }
            commands.entity(e).try_remove::<(Seated, Rides)>();
        }
    }
}

fn stand(body: &mut Body, pose: &Pose) {
    (body.at, body.yaw, body.velocity) = (pose.at, pose.yaw, pose.velocity);
}

fn sit(
    who: Entity,
    into: Entity,
    seat: u8,
    commands: &mut Commands,
    (fleet, yard, hangar): (&Fleet, Option<&Yard>, Option<&Hangar>),
    (folk, wheels, hulls, wings): (&mut Folk, &mut Wheels, &mut Hulls, &mut Wings),
) {
    let Ok((mut body, mut transform, mut act, _, seated, _)) = folk.get_mut(who) else { return };
    let place = seat.min(3) as usize;
    let new = seated.is_none_or(|s| s.car != into || s.seat != seat);
    let (at, yaw, velocity, rides) = if let Ok((_, _, mut vehicle, car, built, bike)) = wheels.get_mut(into) {
        if vehicle.seats[place] != Some(who) {
            vehicle.seats[place] = Some(who);
        }
        let model = &fleet.models[built.model];
        let at = car.middle(model) + Quat::from_rotation_y(car.yaw) * doors::seat_place(model, seat);
        if new && bike.is_none() {
            // Hands on the wheel, and no head through the roof.
            commands.entity(who).try_insert(cab::cabin(model, seat));
        }
        let rides = bike.zip(model.bike.as_ref()).map(|(bike, parts)| ride::rides(&bike, parts.spec, seat, 0.0));
        (at, car.yaw, Vec3::new(car.velocity.x, 0.0, car.velocity.y), rides)
    } else if let (Ok((boat, mut vehicle, craft)), Some(yard)) = (hulls.get_mut(into), yard) {
        if vehicle.seats[place] != Some(who) {
            vehicle.seats[place] = Some(who);
        }
        let rider = craft.boat.rider(&yard.0[craft.kind].model, place, true);
        (rider.hip, boat.yaw, boat.velocity, Some(holds(&rider)))
    } else if let (Ok((body, plane, mut vehicle, _)), Some(hangar)) = (wings.get_mut(into), hangar) {
        let Some(chair) = hangar.0[plane.kind].spec.seats.get(place) else { return };
        vehicle.seats[place] = Some(who);
        let rider = plane.rider(hangar, seat, plane.craft.at, plane.craft.turn);
        let rides = Rides {
            pose: oc_figures::wants::Perch::Sit,
            seat: rider.hip,
            turn: rider.turn,
            hands: rider.hands,
            feet: rider.feet,
            torso_lean: rider.lean,
        };
        (rider.hip, body.yaw + chair.yaw, body.velocity, Some(rides))
    } else {
        return;
    };
    if new {
        commands.entity(who).try_insert(Seated { car: into, seat }).try_remove::<Pastime>();
    }
    if let Some(rides) = rides {
        commands.entity(who).try_insert(rides);
    }
    act.set_if_neq(Act::Sit);
    (body.at, body.yaw, body.velocity) = (at, yaw, velocity);
    *transform = Transform::from_translation(at).with_rotation(Quat::from_rotation_y(yaw));
}

// ---- what is lent -------------------------------------------------------------------------------------------------------

type City<'w, 's> =
    Query<'w, 's, (Entity, &'static mut Body, &'static mut Transform, Option<&'static mut Car>, Option<&'static Seated>), Without<Cast>>;

/// The eye of the film, on its way to the game's own.
fn eye_of(picture: &Picture, own: &Eye) -> (Vec3, f32, f32, f32) {
    let way = (picture.look - picture.eye).normalize_or(Vec3::Z);
    let (yaw, pitch, home) = (way.x.atan2(way.z), (-way.y).clamp(-1.0, 1.0).asin(), picture.home);
    let mix = |a: f32, b: f32| a + (b - a) * home;
    (picture.eye.lerp(own.place, home), yaw + turn(yaw, own.yaw) * home, mix(pitch, own.pitch), mix(picture.lens, own.fov))
}

/// What is sharp in a picture of a sequence: whoever stands nearest to its middle, or else what the camera is turned to. The nearer that
/// is and the longer the lens, the more the rest is blurred, as with a real one; from some metres on nothing is.
fn sharp(picture: &Picture, poses: &[Pose]) -> Option<Sharp> {
    let (way, half) = ((picture.look - picture.eye).normalize_or(Vec3::Z), picture.lens * 0.5);
    let people = poses.iter().filter_map(|p| {
        let to = p.at + Vec3::Y * 1.4 - picture.eye;
        (p.seat.is_none() && to.normalize_or(Vec3::Z).angle_between(way) < half * 0.8).then_some(to.length())
    });
    let at = people.fold(f32::INFINITY, f32::min);
    let at = if at.is_finite() { at } else { picture.eye.distance(picture.look) }.max(0.5);
    let wide = (0.02 / (half.tan() * at)).min(0.025) * (1.0 - picture.home);
    (wide > 0.003).then_some(Sharp { at: Some(at), wide })
}

fn lend(
    (showing, town): (Res<Showing>, Option<Res<Town>>),
    (mut lent, mut troupe): (ResMut<Lent>, ResMut<Troupe>),
    (mut game, mut view, mut clock, mut weather): (ResMut<Game>, ResMut<View>, ResMut<Clock>, ResMut<Weather>),
    (mut air, mut score, settings, blur): (ResMut<SceneAir>, ResMut<Score>, Res<Settings>, Option<ResMut<Blur>>),
    mut city: City,
    mut blurs: Local<bool>,
) {
    let music = showing.music.as_deref().filter(|_| showing.on && showing.picture.is_some());
    score.set_if_neq(Score(music.and_then(table::sound).map(|s| (s.name, showing.t))));
    let named = showing.picture.as_ref().and_then(|p| p.weather.as_deref()).and_then(Sky::named);
    air.set_if_neq(SceneAir(named.map(Sky::name)));
    // In a close picture what is far behind is blurred. Low quality keeps it, and so does whoever plays.
    let sharp = showing.picture.as_ref().filter(|_| settings.quality > 0).and_then(|p| sharp(p, &showing.poses));
    if let Some(mut blur) = blur
        && (sharp.is_some() || *blurs)
    {
        *blurs = sharp.is_some();
        blur.set_if_neq(Blur(sharp));
    }
    let Some(picture) = &showing.picture else {
        if troupe.movers.is_some() {
            troupe.movers = None;
        }
        return;
    };
    let mut own = Own { eye: game.eye.clone(), view: *view, clock: *clock, weather: *weather, bodies: vec![], hidden: vec![] };
    let (place, yaw, pitch, fov) = eye_of(picture, &own.eye);
    let eye = &mut game.eye;
    (eye.place, eye.yaw, eye.pitch, eye.fov, eye.behind) = (place, yaw, pitch, fov, false);
    eye.roll *= picture.home;
    eye.own = None;
    let forward = Vec3::new(yaw.sin() * pitch.cos(), -pitch.sin(), yaw.cos() * pitch.cos());
    *view = View { eye: place, forward };
    clock.dt = showing.dt;
    clock.seconds = if picture.live { own.clock.seconds - picture.left as f64 } else { own.clock.seconds + showing.t as f64 };
    clock.hour = picture.hour.unwrap_or(clock.hour);
    if let Some(a) = named.and_then(|k| Air::of(k.name())) {
        let (rain, fog, cloud, wet, wind) = (a.rain, a.fog, a.cloud, a.wet, a.wind);
        *weather = Weather { rain, fog, cloud, wet, wind, snow: a.snow, cover: a.cover, cold: a.cold };
    }
    if let Some(town) = town.filter(|_| picture.live) {
        // They arrive where they really are when the game goes on.
        let movers = troupe.movers.get_or_insert_with(|| movers(&town, own.eye.place, picture.left, &city));
        for (e, mut body, mut transform, car, _) in &mut city {
            let Some(velocity) = movers.get(&e) else { continue };
            own.bodies.push((e, *body, *transform, car.as_ref().map(|c| c.wheel_turn)));
            let back = *velocity * picture.left;
            if *velocity == Vec3::ZERO {
                body.velocity = Vec3::ZERO;
            }
            body.at -= back;
            transform.translation -= back;
            if let Some(mut car) = car {
                car.wheel_turn = car.wheel_turn.map(|w| w - back.length() / 0.33);
            }
        }
    }
    lent.0 = Some(own);
}

/// Who moves near the player, and how fast they come: at 0 they stand until the game goes on, because something is in the way
/// where they would have been.
fn movers(town: &Town, eye: Vec3, left: f32, city: &City) -> Movers {
    let mut all = Movers::new();
    let near: Vec<(Entity, Body, bool)> = city
        .iter()
        .filter(|c| c.4.is_none() && c.1.at.distance(eye) < LIVE)
        .map(|(e, body, _, car, _)| (e, *body, car.is_some()))
        .collect();
    for (e, body, car) in near.iter().filter(|b| b.1.velocity.length() > 0.3) {
        let (way, far) = (-body.velocity.normalize(), body.velocity.length() * left);
        let wide = if *car { 0.9 } else { 0.3 };
        let free = town.solids.sweep(body.at + Vec3::Y * 1.1, way, far, wide) >= far - 0.01;
        let meets = |other: &(Entity, Body, bool)| {
            let to = other.1.at - body.at;
            let along = to.dot(way).clamp(0.0, far);
            other.0 != *e && other.1.velocity.dot(body.velocity) <= 0.0 && to.distance(way * along) < wide + 1.4
        };
        all.insert(*e, if free && !near.iter().any(meets) { body.velocity } else { Vec3::ZERO });
    }
    for (e, .., seated) in city.iter() {
        if let Some(velocity) = seated.and_then(|s| all.get(&s.car)).copied() {
            all.insert(e, velocity);
        }
    }
    all
}

/// What moves in the city stands still now, and would hang in the air or lie about in somebody else's scene.
pub(super) type Animals = Or<(With<BirdMesh>, With<WildlifeMesh>, With<SeaMesh>, With<FarmMesh>, With<ZooMesh>)>;
pub(super) type Movable = (Without<Cast>, Without<ChildOf>, Or<(With<Body>, With<Moves>, Animals)>);

fn leave_out(filming: Res<Filming>, mut lent: ResMut<Lent>, mut all: Query<(Entity, &mut Visibility), Movable>) {
    if !filming.hides(false) {
        return;
    }
    let Some(own) = &mut lent.0 else { return };
    for (e, mut seen) in all.iter_mut().filter(|(_, seen)| **seen != Visibility::Hidden) {
        own.hidden.push((e, *seen));
        *seen = Visibility::Hidden;
    }
}

/// Before anything of the game reads any of it again.
fn give_back(
    mut lent: ResMut<Lent>,
    (mut game, mut view, mut clock, mut weather): (ResMut<Game>, ResMut<View>, ResMut<Clock>, ResMut<Weather>),
    mut city: City,
    mut seen: Query<&mut Visibility>,
) {
    if lent.0.is_none() {
        return;
    }
    let Some(own) = lent.0.take() else { return };
    for (e, was) in own.hidden {
        if let Ok(mut now) = seen.get_mut(e) {
            *now = was;
        }
    }
    (game.eye, *view, *clock, *weather) = (own.eye, own.view, own.clock, own.weather);
    for (e, was, stood, wheels) in own.bodies {
        if let Ok((_, mut body, mut transform, car, _)) = city.get_mut(e) {
            (*body, *transform) = (was, stood);
            if let (Some(mut car), Some(wheels)) = (car, wheels) {
                car.wheel_turn = wheels;
            }
        }
    }
}

// ---- what stands on the screen, and what is heard -------------------------------------------------------------------------

fn show(
    (showing, curtain, asleep, newcomer): (Res<Showing>, Res<Curtain>, Res<oc_economy::wants::Dark>, Option<Res<crate::net::Newcomer>>),
    mut film: ResMut<hud::Film>,
    mut sounds: MessageWriter<PlaySound>,
) {
    for (name, at) in &showing.sounds {
        sounds.write(PlaySound { name: name.clone(), at: *at, volume: 1.0, pitch: 1.0 });
    }
    let came = newcomer.map_or(0.0, |n| n.dark());
    let black = if curtain.black > 0.0 { 1.0 } else { showing.black.max(asleep.0).max(came) };
    if !showing.on && !film.on && black == 0.0 && film.black == 0.0 {
        return;
    }
    let card =
        showing.card.as_ref().map(|(c, there)| FilmCard { text: c.text.clone(), under: c.under.clone(), title: c.title, there: *there });
    film.set_if_neq(hud::Film {
        on: showing.on,
        runs: showing.on && !showing.frozen,
        black,
        line: showing.line.clone(),
        card,
        bars: showing.picture.as_ref().map_or(0.0, |p| 1.0 - p.home),
        ring: showing.ring,
        hint: showing.hint,
        tap: false,
    });
}

#[cfg(test)]
mod tests;
