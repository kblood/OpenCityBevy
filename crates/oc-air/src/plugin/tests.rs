//! The plugin in a small app without a renderer: an empty land with the airfield, and a stand-in for core that makes people.

use super::*;
use crate::{land::SEA, places::DOCK_Z};
use oc_city::{collide::World as Solids, export::City};
use std::path::Path;

fn make(mut asked: MessageReader<MakePerson>, mut commands: Commands) {
    for m in asked.read() {
        commands.entity(m.entity).insert(person(m.role, m.at));
    }
}
fn person(role: Role, at: Vec3) -> impl Bundle {
    let half = Vec3::new(0.34, 0.88, 0.34);
    (Person { role, seed: 1 }, Body { at, half, ..default() }, Motion::Free, Walk::default(), Act::Move)
}

#[derive(Resource, Default)]
struct Heard {
    got_in: usize,
    harm: f32,
    crash: f32,
    crimes: Vec<CrimeKind>,
    solids: i32,
    struck: usize,
}

type Ears<'w, 's> = (
    MessageReader<'w, 's, GotIn>,
    MessageReader<'w, 's, Hurt>,
    MessageReader<'w, 's, Crash>,
    MessageReader<'w, 's, Crime>,
    MessageReader<'w, 's, AirSolid>,
    MessageReader<'w, 's, Struck>,
);
fn hear((mut i, mut h, mut c, mut k, mut s, mut by): Ears, mut heard: ResMut<Heard>) {
    heard.struck += by.read().count();
    heard.got_in += i.read().count();
    heard.harm += h.read().map(|h| h.amount).sum::<f32>();
    heard.crash = c.read().map(|c| c.speed).fold(heard.crash, f32::max);
    heard.crimes.extend(k.read().map(|c| c.kind));
    for solid in s.read() {
        heard.solids += if solid.solid.is_some() { 1 } else { -1 };
    }
}

/// The player stands somewhere in a land where only the airfield is built.
fn app(at: Vec3) -> (App, Entity) {
    let mut app = App::new();
    let city = City { tiles: Vec::new(), parking: Vec::new(), spawn: [0.0; 3], spawn_yaw: 0.0 };
    let mut boxes: Vec<Obb> = places::solids().collect();
    // The houses under the pads on the roofs.
    let roofs = places::PADS.iter().filter(|p| p.at.y > 1.0);
    boxes.extend(roofs.map(|p| Obb::new(p.at - Vec3::Y * p.at.y / 2.0, Vec3::new(24.0, p.at.y, 24.0), 0.0, 0.0, Solidity::Solid)));
    let town = Town { city: Arc::new(city), solids: Arc::new(Solids::from_boxes(boxes)), folder: PathBuf::new() };
    app.add_plugins(MinimalPlugins)
        .init_resource::<Clock>()
        .init_resource::<Weather>()
        .init_resource::<Pressed>()
        .init_resource::<Prompt>()
        .init_resource::<Blips>()
        .init_resource::<Heard>()
        .insert_resource(town)
        .add_message::<MakePerson>()
        .add_message::<MakeCar>()
        .add_message::<GetIn>()
        .add_message::<GetOut>()
        .add_message::<GotIn>()
        .add_message::<GotOut>()
        .add_message::<Teleport>()
        .add_message::<Crash>()
        .add_message::<Struck>()
        .add_message::<Hurt>()
        .add_message::<Effect>()
        .add_message::<Notice>()
        .add_message::<PlaySound>()
        .add_message::<Alarm>()
        .add_message::<Crime>()
        .configure_sets(Update, (Phase::Input, Phase::Think, Phase::Move, Phase::Contact, Phase::React, Phase::Show).chain())
        .add_plugins(AirPlugin { assets: Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets") })
        .add_systems(Update, make.after(Phase::Think).before(Phase::Move))
        .add_systems(PostUpdate, hear);
    let me = app.world_mut().spawn((Player, person(Role::Player, at))).id();
    run(&mut app, 0.2);
    (app, me)
}

fn run(app: &mut App, seconds: f32) {
    for _ in 0..(seconds * 30.0).ceil() as usize {
        let mut clock = app.world_mut().resource_mut::<Clock>();
        clock.dt = 1.0 / 30.0;
        clock.seconds += 1.0 / 30.0;
        *app.world_mut().resource_mut::<Prompt>() = Prompt::default();
        app.update();
        app.world_mut().resource_mut::<Pressed>().just.clear();
    }
}
fn tap(app: &mut App, action: Action) {
    app.world_mut().resource_mut::<Pressed>().just.push(action);
    run(app, 0.01);
}
/// Holds keys and the stick for some seconds.
fn hold(app: &mut App, keys: &[Action], step: Vec2, seconds: f32) {
    let mut pressed = app.world_mut().resource_mut::<Pressed>();
    (pressed.down, pressed.step) = (keys.to_vec(), step);
    run(app, seconds);
    let mut pressed = app.world_mut().resource_mut::<Pressed>();
    (pressed.down, pressed.step) = (Vec::new(), Vec2::ZERO);
}
fn body(app: &App, e: Entity) -> Body {
    *app.world().get::<Body>(e).unwrap()
}
fn heard(app: &App) -> &Heard {
    app.world().resource::<Heard>()
}
fn prompt(app: &App) -> &str {
    &app.world().resource::<Prompt>().text
}
fn gauge(app: &App) -> Gauge {
    app.world().resource::<FlightNow>().0.clone().expect("instruments")
}
/// Puts the player into the seat of a new aircraft in the air.
fn aloft(app: &mut App, me: Entity, id: &str, at: Vec3, speed: f32) -> Entity {
    let hangar = app.world().resource::<Hangar>().clone();
    let kind = IDS.iter().position(|i| *i == id).unwrap();
    let craft = Craft::flying(hangar.spec(kind), at, 0.0, speed);
    let car = app.world_mut().spawn(Aircraft::new(kind, craft).bundle(&hangar, 0, Keeper::Nobody)).id();
    app.world_mut().get_mut::<Vehicle>(car).unwrap().seats[0] = Some(me);
    app.world_mut().entity_mut(me).insert(Seated { car, seat: 0 });
    run(app, 0.1);
    car
}

#[test]
fn the_player_takes_the_bay_helicopter_up_and_down_again() {
    let pad = SPOTS[1].at;
    let (mut app, me) = app(pad + Vec3::new(0.0, 0.0, 1.5));
    run(&mut app, 2.0);
    let standing = heard(&app).solids;
    assert!(standing > 0, "parked aircraft are solid");
    assert!(prompt(&app).starts_with("F  FLY THE KESTREL"), "{}", prompt(&app));
    tap(&mut app, Action::EnterCar);
    run(&mut app, 0.1);
    let car = app.world().get::<Seated>(me).expect("aboard").car;
    assert!(app.world().get::<Rider>(me).is_some() && heard(&app).solids < standing);

    hold(&mut app, &[Action::Jump], Vec2::ZERO, 9.0);
    assert!(gauge(&app).height > 12.0 && gauge(&app).engine == Engine::Runs, "{:?}", gauge(&app));
    assert!(app.world().resource::<CameraWish>().0.is_some() && app.world().get::<Drone>(car).is_some());
    assert!(body(&app, me).at.distance(body(&app, car).at) < 3.0);
    // Away over the street, and down.
    hold(&mut app, &[], Vec2::Y, 4.0);
    hold(&mut app, &[], Vec2::ZERO, 6.0);
    hold(&mut app, &[Action::Run], Vec2::ZERO, 25.0);
    assert!(gauge(&app).height < 0.3 && heard(&app).harm == 0.0 && heard(&app).crash == 0.0, "{} {:?}", heard(&app).crash, gauge(&app));
    app.world_mut().write_message(GetOut { who: me, dive: false });
    run(&mut app, 3.0);
    assert!(app.world().get::<Seated>(me).is_none() && app.world().get::<Rider>(me).is_none());
    let (out, stands) = (body(&app, me).at, body(&app, car).at);
    assert!(out.y.abs() < 0.1 && (1.0..3.5).contains(&out.distance(stands)), "{out} beside {stands}");
    assert_eq!(heard(&app).solids, standing, "it is solid again where it stands now");
}

#[test]
fn a_lock_takes_time_and_is_a_crime() {
    // Beside the twin on the apron: its door is 2.4 m ahead of the middle, on its right.
    let spot = SPOTS[3];
    let (mut app, me) = app(spot.at + Vec3::new(-2.4, 0.0, 1.7));
    assert!(prompt(&app).starts_with("HOLD F"), "{}", prompt(&app));
    hold(&mut app, &[Action::EnterCar], Vec2::ZERO, 1.5);
    assert!(app.world().get::<Seated>(me).is_none() && heard(&app).crimes.is_empty());
    run(&mut app, 0.1);
    hold(&mut app, &[Action::EnterCar], Vec2::ZERO, 3.0);
    assert!(app.world().get::<Seated>(me).is_some());
    assert_eq!((heard(&app).crimes.as_slice(), heard(&app).got_in), ([CrimeKind::Burglary].as_slice(), 1));
}

#[test]
fn out_of_a_plane_with_the_parachute() {
    let (mut app, me) = app(Vec3::new(-300.0, 0.0, 0.0));
    let car = aloft(&mut app, me, "plover_plane", Vec3::new(-300.0, 220.0, 0.0), 45.0);
    app.world_mut().write_message(GetOut { who: me, dive: false });
    run(&mut app, 2.0);
    assert!(app.world().get::<Jump>(me).is_some_and(|j| j.velocity.y < -8.0));
    assert_eq!(*app.world().get::<Motion>(me).unwrap(), Motion::Guided);
    assert_eq!(prompt(&app), "SPACE  OPEN THE PARACHUTE");
    tap(&mut app, Action::Jump);
    hold(&mut app, &[], Vec2::NEG_X, 10.0);
    assert!(app.world().get::<Jump>(me).unwrap().velocity.y > -7.0 && gauge(&app).kind.is_none());
    run(&mut app, 45.0);
    assert!(app.world().get::<Jump>(me).is_none() && *app.world().get::<Motion>(me).unwrap() == Motion::Free);
    assert!(body(&app, me).at.y < 0.1 && heard(&app).harm == 0.0, "{:?} {}", body(&app, me), heard(&app).harm);
    // The plane came down somewhere, hard.
    let left = app.world().get::<Aircraft>(car).map_or(0.0, |a| a.craft.at.y);
    assert!(heard(&app).crash > 8.0 && left < 5.0, "{} {left}", heard(&app).crash);
}

#[test]
fn a_fall_without_the_parachute_hurts() {
    let (mut app, me) = app(Vec3::new(-300.0, 0.0, 0.0));
    aloft(&mut app, me, "drift_ultralight", Vec3::new(-300.0, 60.0, 0.0), 16.0);
    app.world_mut().write_message(GetOut { who: me, dive: false });
    run(&mut app, 8.0);
    assert!(app.world().get::<Jump>(me).is_none() && heard(&app).harm > 200.0, "{}", heard(&app).harm);
}

#[test]
fn the_sea_takes_a_helicopter_but_not_the_seaplane() {
    let (mut app, me) = app(Vec3::new(632.0, SEA + 0.55, DOCK_Z + 1.2));
    assert!(prompt(&app).contains("PELICAN"), "{}", prompt(&app));
    let pelican = app.world_mut().query::<(Entity, &Aircraft)>().iter(app.world()).find(|a| a.1.kind == 4).unwrap().0;
    let car = aloft(&mut app, me, "kestrel_heli", Vec3::new(800.0, 3.0, 100.0), 0.0);
    hold(&mut app, &[Action::Run], Vec2::ZERO, 14.0);
    assert!(app.world().get::<Seated>(me).is_none(), "{:?}", app.world().get::<Aircraft>(car));
    run(&mut app, 25.0);
    assert!(app.world().get_entity(car).is_err(), "what sank is cleared away");
    assert!(app.world().get::<Aircraft>(pelican).unwrap().craft.at.y > SEA - 0.5);
}

#[test]
fn a_visitor_that_rests_can_be_taken() {
    let (mut app, me) = app(Vec3::new(-800.0, 0.0, 0.0));
    let hangar = app.world().resource::<Hangar>().clone();
    let (model, paint, way) = crate::traffic::visitor(0);
    let kind = IDS.iter().position(|i| *i == model).unwrap();
    let mut flight = crate::traffic::Flight::new(hangar.spec(kind), way);
    let mut t = 0.0;
    while !flight.rests() {
        flight.step(1.0 / 40.0);
        t += 1.0 / 40.0;
        assert!(t < 400.0, "it never lands: {:?}", flight.at);
    }
    let visitor = app.world_mut().spawn((Visitor { kind, paint, flight, moving: Moving::default() }, Body::default())).id();
    run(&mut app, 4.0);
    assert!(app.world().get::<Visitor>(visitor).is_some(), "it is left alone while nobody is near");
    app.world_mut().get_mut::<Body>(me).unwrap().at.x = -832.0;
    run(&mut app, 4.0);
    let a = app.world().get::<Aircraft>(visitor).expect("a real aircraft now");
    assert!(a.asleep && app.world().get::<Vehicle>(visitor).is_some_and(|v| v.keeper == Keeper::Civilian));
}

/// A plane on its way, at the first place where this holds, and the player some way before its nose.
fn coming(before: f32, at: impl Fn(&crate::traffic::Flight) -> bool) -> (App, Entity) {
    let (mut app, me) = app(Vec3::new(-800.0, 0.0, 0.0));
    let hangar = app.world().resource::<Hangar>().clone();
    let (model, paint, way) = crate::traffic::visitor(0);
    let kind = IDS.iter().position(|i| *i == model).unwrap();
    let mut flight = crate::traffic::Flight::new(hangar.spec(kind), way);
    for _ in 0..400 * 40 {
        flight.step(1.0 / 40.0);
        if at(&flight) {
            break;
        }
    }
    assert!(at(&flight), "{flight:?}");
    let to = ahead(flight.yaw) * before;
    app.world_mut().get_mut::<Body>(me).unwrap().at = flight.at + Vec3::new(to.x, 0.0, to.y);
    let visitor = app.world_mut().spawn((Visitor { kind, paint, flight, moving: Moving::default() }, Body::default())).id();
    (app, visitor)
}

#[test]
fn a_taxiing_plane_waits_for_who_stands_before_it_and_is_left_there() {
    let (mut app, visitor) = coming(12.0, |f| (f.at.x - places::TAXI_X).abs() < 1.0 && f.at.y < 0.05 && f.at.z > -90.0);
    run(&mut app, 8.0);
    let v = app.world().get::<Visitor>(visitor).expect("it waits").flight.clone();
    assert!(v.velocity().length() < 0.1 && heard(&app).struck == 0, "{v:?}");
    run(&mut app, 30.0);
    assert!(app.world().get::<Aircraft>(visitor).is_some() && heard(&app).struck == 0);
}

#[test]
fn a_landing_plane_does_not_go_through_who_stands_on_the_runway() {
    let (mut app, visitor) = coming(15.0, |f| f.at.y < 0.05 && f.velocity().length() > 10.0);
    run(&mut app, 2.0);
    assert!(app.world().get::<Aircraft>(visitor).is_some() && heard(&app).struck > 0);
}

#[test]
fn no_door_opens_for_the_arrested_or_in_a_wreck() {
    let pad = SPOTS[1].at;
    let (mut app, me) = app(pad + Vec3::new(0.0, 0.0, 1.5));
    assert!(prompt(&app).starts_with("F  FLY"), "{}", prompt(&app));
    for act in [Act::HandsUp, Act::Cuffed, Act::Limp] {
        *app.world_mut().get_mut::<Act>(me).unwrap() = act;
        tap(&mut app, Action::EnterCar);
        assert_eq!((prompt(&app), heard(&app).got_in), ("", 0));
    }
    *app.world_mut().get_mut::<Act>(me).unwrap() = Act::Move;
    run(&mut app, 0.1);
    assert!(prompt(&app).starts_with("F  FLY"), "{}", prompt(&app));
    let world = app.world_mut();
    for (at, mut vehicle) in world.query_filtered::<(&Body, &mut Vehicle), With<Aircraft>>().iter_mut(world) {
        if at.at.distance(pad) < 5.0 {
            vehicle.shape = 0.0;
        }
    }
    run(&mut app, 0.1);
    assert_eq!(prompt(&app), "");
}

#[test]
fn the_rotor_falls_silent_though_the_pilot_is_dead() {
    let (mut app, me) = app(Vec3::new(-800.0, 0.0, 0.0));
    let car = aloft(&mut app, me, "kestrel_heli", Vec3::new(-300.0, 60.0, 0.0), 0.0);
    assert!(app.world().get::<Drone>(car).is_some());
    app.world_mut().entity_mut(me).insert(Dead { since: 0.0, by: None });
    let craft = &mut app.world_mut().get_mut::<Aircraft>(car).unwrap().into_inner().craft;
    (craft.rotor, craft.lever, craft.engine) = (0.0, 0.0, false);
    run(&mut app, 0.1);
    assert!(app.world().get::<Drone>(car).is_none());
}

#[test]
fn a_mission_gets_its_aircraft_and_its_passenger() {
    let (mut app, me) = app(Vec3::new(632.0, SEA + 0.55, DOCK_Z + 1.2));
    // The one at the dock belongs to the story for now: no lock, no theft, and nobody takes it away.
    let world = app.world_mut();
    let pelican = world.query::<(Entity, &Aircraft)>().iter(world).find(|a| a.1.kind == 4).unwrap().0;
    world.get_mut::<Vehicle>(pelican).unwrap().keeper = Keeper::Story;
    world.get_mut::<Aircraft>(pelican).unwrap().locked = true;
    let friend = world.spawn(person(Role::Story, Vec3::new(626.0, SEA + 0.55, DOCK_Z))).id();
    run(&mut app, 0.1);
    assert!(prompt(&app).starts_with("F  FLY"), "{}", prompt(&app));
    tap(&mut app, Action::EnterCar);
    let ask = GetIn { who: friend, car: pelican, seat: 1, force: false };
    app.world_mut().write_message(ask);
    run(&mut app, 0.2);
    assert!(app.world().get::<Walk>(friend).unwrap().way.x > 0.2 && app.world().get::<Seated>(friend).is_none(), "walks to the door");
    // Nobody moves people here, so it takes as long as it may.
    run(&mut app, WALKS as f32 + 0.5);
    let seat = |app: &App, who| app.world().get::<Seated>(who).map(|s| (s.car, s.seat));
    assert_eq!((seat(&app, me), seat(&app, friend)), (Some((pelican, 0)), Some((pelican, 1))));

    // To another place, given as the bed of the bay; and the player far away from it.
    app.world_mut().write_message(Teleport { who: pelican, at: Vec3::new(900.0, -6.0, 40.0), yaw: 1.0 });
    run(&mut app, 0.5);
    let c = app.world().get::<Aircraft>(pelican).unwrap().craft;
    assert!((c.at.y - SEA).abs() < 0.3 && c.soaked == 0.0 && flat(c.at).distance(Vec2::new(900.0, 40.0)) < 2.0, "{c:?}");
    for who in [me, friend] {
        app.world_mut().write_message(GetOut { who, dive: false });
    }
    run(&mut app, 0.2);
    app.world_mut().get_mut::<Body>(me).unwrap().at = Vec3::ZERO;
    run(&mut app, 3.0);
    let world = app.world_mut();
    assert_eq!(world.query::<(Entity, &Aircraft)>().iter(world).filter(|a| a.1.kind == 4).map(|a| a.0).collect::<Vec<_>>(), [pelican]);

    // A new one for its owner, where a wreck lies.
    let at = Vec3::new(-300.0, 0.0, 0.0);
    let make = |app: &mut App| {
        let entity = app.world_mut().spawn_empty().id();
        let (model, keeper, motion) = ("plover_plane".to_string(), Keeper::Story, Motion::Free);
        app.world_mut().write_message(MakeCar { entity, owner: "missions", model, paint: 0xe8b84a, keeper, at, yaw: 0.5, motion });
        run(app, 0.5);
        entity
    };
    let first = make(&mut app);
    app.world_mut().get_mut::<Vehicle>(first).unwrap().shape = 0.0;
    app.world_mut().entity_mut(first).insert(Owner(OWNER));
    let second = make(&mut app);
    assert!(app.world().get_entity(first).is_err());
    let v = app.world().entity(second);
    assert!(v.contains::<Aircraft>() && v.get::<Owner>() == Some(&Owner("missions")) && v.get::<Body>().unwrap().at.distance(at) < 0.5);
}

/// From now on the player has this before their eyes when they press a key.
fn reads(app: &mut App, line: &str) {
    let line = line.to_string();
    let read = move |mut p: ResMut<Prompt>| p.was = Some([line.clone(), String::new()]);
    app.add_systems(Update, read.after(Phase::Input).before(Phase::Think));
}

#[test]
fn an_aircraft_is_not_entered_where_the_key_stood_for_a_car() {
    for (line, enters) in [(Some("F  STEAL THE HALDEN SUV"), false), (None, true), (Some("E  STOP CALL"), true)] {
        let (mut app, me) = app(SPOTS[1].at + Vec3::new(0.0, 0.0, 1.5));
        run(&mut app, 2.0);
        let own = prompt(&app).to_string();
        reads(&mut app, line.unwrap_or(&own));
        tap(&mut app, Action::EnterCar);
        run(&mut app, 0.1);
        assert_eq!(app.world().get::<Seated>(me).is_some(), enters, "{line:?}");
    }
    // Nor is a lock broken: the first aircraft with one, for longer than that takes.
    let (mut app, me) = app(SPOTS[3].at + Vec3::new(-2.4, 0.0, 1.7));
    reads(&mut app, "HOLD F  JACK THE HALDEN SUV");
    hold(&mut app, &[Action::EnterCar], Vec2::ZERO, 4.0);
    assert!(app.world().get::<Seated>(me).is_none() && heard(&app).crimes.is_empty());
}

#[test]
fn the_stairs_to_the_helipad_need_their_own_line() {
    for (line, up) in [("E  GET PATCHED UP  $80", 0), ("E  UP TO THE HELIPAD", 1)] {
        let (mut app, _) = app(places::STAIRS[0].foot);
        assert_eq!(prompt(&app), "E  UP TO THE HELIPAD");
        reads(&mut app, line);
        tap(&mut app, Action::Interact);
        assert_eq!(app.world_mut().resource_mut::<bevy::ecs::message::Messages<Teleport>>().drain().count(), up, "{line}");
    }
}
