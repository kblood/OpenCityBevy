use super::*;
use crate::game::BIKES;
use bevy::{ecs::message::Messages, time::TimeUpdateStrategy};
use oc_city::{collide::World as Solids, export::City};
use oc_rewatch::plugin::RewatchPlugin;
use std::{path::Path, sync::Arc, time::Duration};

fn models() -> Vec<Model> {
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    let car = Model::read(&assets.join("cars/mote_hatch.json")).unwrap();
    vec![car, ride::read(&assets.join(format!("vehicles/{}.json", BIKES[0]))).unwrap()]
}

fn near(a: Vec3, b: Vec3) -> bool {
    a.distance(b) < 1e-3
}

#[test]
fn a_car_from_the_tape_stands_as_it_stood() {
    let model = &models()[0];
    let mut car = Car::new(Vec3::new(4.0, 1.5, -3.0), 0.7);
    (car.pitch, car.roll, car.steer, car.velocity) = (0.12, -0.08, 0.3, Vec2::new(3.0, 4.0));
    (car.wheel_turn, car.wheel_height, car.braking) = ([1.0, 2.0], [1.6, 1.4, 1.5, 1.55], true);
    for tip in [Tip::default(), Tip::shown(1.3), Tip::shown(-3.0)] {
        car.tip = tip;
        let mut at = CarAt { velocity: Vec3::new(3.0, 0.0, 4.0), ..default() };
        fill(&mut at, (&car, None, None), car.middle(model), 0.0);
        let mut again = Car::new(Vec3::ZERO, 0.0);
        stand(&at, &mut again, model);
        assert!(near(again.position, car.position) && near(again.middle(model), car.middle(model)));
        assert!(again.rotation().angle_between(car.rotation()) < 2e-3, "{:?} and not {:?}", again.rotation(), car.rotation());
        assert_eq!((again.tip.on(), again.tip.lie()), (tip.on(), tip.lie()));
        assert!(again.wheel_height.iter().zip(car.wheel_height).all(|(a, b)| (a - b).abs() < 1e-4));
        assert_eq!((again.steer, again.wheel_turn, again.braking, again.velocity), (0.3, [1.0, 2.0], true, car.velocity));
    }
    // It is drawn a part of a step after its last one.
    let mut at = CarAt::default();
    fill(&mut at, (&car, None, None), Vec3::ZERO, 0.01);
    assert!(near(at.at, Vec3::new(0.03, 0.0, 0.04)));
}

#[test]
fn a_bike_from_the_tape_leans_as_it_leaned() {
    let model = &models()[1];
    let mut bike = Bike::new(Vec3::new(1.0, 0.0, 2.0), -1.1);
    (bike.lean, bike.pitch, bike.steer, bike.turn, bike.foot_down) = (0.5, 0.2, -0.1, [0.4, 0.6], false);
    let mut car = Car::new(bike.at, bike.yaw);
    let mut at = CarAt::default();
    fill(&mut at, (&car, Some(&bike), None), car.middle(model), 0.0);
    let mut again = Bike::new(Vec3::ZERO, 0.0);
    car.set_middle(model, AWAY, 0.0);
    stand(&at, &mut car, model);
    lean(&at, &car, &mut again);
    assert!(near(again.at, bike.at) && again.turned().angle_between(bike.turned()) < 2e-3);
    assert_eq!((again.steer, again.turn, again.foot_down), (bike.steer, bike.turn, false));
}

#[test]
fn dents_come_one_after_another() {
    let dent = oc_vehicles::dent::Dent::small(Vec3::ZERO, Vec3::Z, 0.1);
    let mut hurt = Damage::default();
    (hurt.dents, hurt.version) = (vec![dent; 3], 9);
    let then = [0, 2, 3].map(|n| dented(&hurt, n));
    assert_eq!(then.each_ref().map(|d| d.dents.len()), [0, 2, 3]);
    // Whoever draws them builds the body again when the number changes, and none is how it comes from the works.
    assert_eq!(then.map(|d| d.version), [0, 2, 3]);
}

const DT: f64 = 1.0 / 60.0;

fn frame(app: &mut App) {
    let world = app.world_mut();
    // As the HUD and core do it.
    let stands = world.resource::<hud::Film>().on;
    world.resource_mut::<Pressed>().focus = if stands { Focus::Paused } else { Focus::Game };
    let step = if stands { 0.0 } else { DT };
    world.resource_mut::<Step>().0 = step;
    app.update();
    app.world_mut().resource_mut::<Pressed>().just.clear();
}
#[derive(Resource, Default)]
struct Step(f64);
fn begin(step: Res<Step>, mut clock: ResMut<Clock>) {
    clock.dt = step.0 as f32;
    clock.seconds += step.0;
}
fn plays(pressed: Res<Pressed>) -> bool {
    pressed.focus != Focus::Paused
}

/// The player at the wheel, a parked car, and somebody who waits on the pavement.
fn street() -> (App, [Entity; 4]) {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins).insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(DT)));
    app.add_message::<Crash>().add_message::<Teleport>().add_message::<Setback>().add_message::<Restored>().add_message::<PlaySound>();
    app.add_message::<NewGame>().add_message::<LoadSlot>();
    app.configure_sets(Update, (Phase::Input, Between::Begin, Phase::Think, Phase::React, Phase::Show).chain());
    app.configure_sets(Update, (Phase::Think.run_if(plays), Phase::React.run_if(plays)));
    app.add_systems(Update, begin.in_set(Between::Begin));
    app.init_resource::<Step>().init_resource::<Clock>().init_resource::<Prompt>().init_resource::<Pressed>().init_resource::<Menu>();
    app.init_resource::<Goal>().init_resource::<Wanted>().init_resource::<Filming>().init_resource::<Moves>().init_resource::<AtTitle>();
    app.init_resource::<FilmKeys>().init_resource::<Settings>().init_resource::<hud::Film>().init_resource::<Scene>();
    app.init_resource::<camera::Lens>().init_resource::<camera::PhoneUp>();
    let city = City { tiles: Vec::new(), parking: Vec::new(), spawn: [0.0; 3], spawn_yaw: 0.0 };
    app.insert_resource(Town { city: Arc::new(city), solids: Arc::new(Solids::from_boxes(Vec::new())), folder: "no".into() });
    let fleet = Fleet { models: Arc::new(models()) };
    let mut game = Game::new(fleet.models.clone());
    game.ready = true;
    app.insert_resource(game).add_plugins((RewatchPlugin, RewatchJoin));
    let at = Vec3::new(300.0, 0.0, 200.0);
    let world = app.world_mut();
    let mut car = |at: Vec3| world.spawn(core::car_bundle(&fleet, 0, 0x8a3b32, Keeper::Player, "test", at, 0.0, Motion::Free)).id();
    let (own, parked) = (car(at), car(at + Vec3::X * 12.0));
    let person = |at: Vec3| {
        (Person { role: Role::Civilian, seed: 5 }, Body { at, ..default() }, Transform::from_translation(at), Visibility::default())
    };
    let me = world.spawn((Player, person(at), Act::Sit, Seated { car: own, seat: 0 })).id();
    let waits = world.spawn((person(at + Vec3::X * 6.0), Act::Talk)).id();
    world.resource_mut::<Clock>().seconds = 50.0;
    app.insert_resource(fleet);
    (app, [own, parked, me, waits])
}

/// All that a replay could have changed.
fn state(app: &mut App, all: [Entity; 4]) -> String {
    let world = app.world_mut();
    let count = world.query_filtered::<Entity, With<Body>>().iter(world).count();
    let one = |e: Entity| {
        let car = world.get::<Car>(e).map(|c| (c.position, c.yaw, c.wheel_turn, c.steer));
        let vehicle = world.get::<Vehicle>(e).map(|v| (v.seats, v.keeper));
        let seat = world.get::<Seated>(e).map(|s| (s.car, s.seat));
        let place = (world.get::<Body>(e), world.get::<Transform>(e), world.get::<Visibility>(e));
        format!("{place:?} {:?} {car:?} {vehicle:?} {seat:?}", world.get::<Act>(e))
    };
    let clock = world.resource::<Clock>().seconds;
    format!("{count} {clock} {:?} {:?}", all.map(one), world.resource::<camera::Lens>())
}

/// Three seconds of driving, a hard crash, and the time until it is offered.
fn crashes(app: &mut App, own: Entity) {
    let mut z = 200.0;
    for _ in 0..180 {
        z += 0.25;
        let world = app.world_mut();
        let model = world.resource::<Fleet>().models.clone();
        world.get_mut::<Car>(own).unwrap().set_middle(&model[0], Vec3::new(300.0, 0.0, z), 0.0);
        let mut body = world.get_mut::<Body>(own).unwrap();
        (body.at.z, body.velocity) = (z, Vec3::Z * 15.0);
        frame(app);
    }
    app.world_mut().resource_mut::<Messages<Crash>>().write(Crash { car: own, other: None, speed: 15.0, at: Vec3::ZERO });
    (0..90).for_each(|_| frame(app));
}

#[test]
fn stand_ins_play_it_again_and_leave_the_game_as_it_was() {
    let (mut app, all) = street();
    let [own, ..] = all;
    crashes(&mut app, own);
    app.world_mut().resource_mut::<Pressed>().just.push(Action::Replay);
    frame(&mut app);
    frame(&mut app);
    assert!(app.world().resource::<hud::Film>().on);
    let before = state(&mut app, all);

    let (mut frames, mut seen, mut slow) = (0, 0, true);
    while app.world().resource::<hud::Film>().on {
        frame(&mut app);
        frames += 1;
        assert!(frames < 60 * 25, "it does not end");
        let Some(p) = app.world().resource::<Showing>().picture else { continue };
        seen += 1;
        let world = app.world_mut();
        slow &= world.resource::<Clock>().dt < 0.7 * DT as f32 + 1e-6;
        assert!(world.resource::<camera::Lens>().0.is_some_and(|l| l.eye == p.eye && l.hour.is_some()));
        assert_eq!(all.map(|e| *world.get::<Visibility>(e).unwrap()), [Visibility::Hidden; 4]);
        let cars: Vec<(Entity, Vec3)> =
            world.query_filtered::<(Entity, &Body), (With<Cast>, With<Car>)>().iter(world).map(|(e, b)| (e, b.at)).collect();
        assert_eq!(cars.len(), 2);
        let lead = world.resource::<Taken>().tape.car(own.to_bits(), p.when).unwrap().at;
        let (car, _) = *cars.iter().find(|c| near(c.1, lead)).expect("nobody drives the car");
        assert!(cars.iter().any(|c| near(c.1, Vec3::new(312.0, 0.0, 200.0))), "the parked car is gone");
        let people: Vec<_> = world.query_filtered::<(&Act, Option<&Seated>), (With<Cast>, With<Person>)>().iter(world).collect();
        assert_eq!(people.len(), 2);
        assert!(people.iter().any(|(act, seat)| **act == Act::Sit && seat.is_some_and(|s| s.car == car && s.seat == 0)), "{people:?}");
        assert!(people.iter().any(|(act, seat)| **act == Act::Talk && seat.is_none()), "{people:?}");
    }
    assert!(seen > 60 * 8 && slow, "{seen} pictures");
    // The next frame begins, and what was lent is there again.
    app.world_mut().resource_mut::<Pressed>().focus = Focus::Paused;
    app.world_mut().resource_mut::<Step>().0 = 0.0;
    app.update();
    assert_eq!(state(&mut app, all), before);
    assert_eq!(*app.world().resource::<Filming>(), Filming::default());
}

/// The car burns while the player sees the crash again. Seconds until its blast when they are back in it, and the line they read.
fn back_in_the_fire(burns: impl Fn(&mut Damage), sits: bool) -> (App, [Entity; 4], f32, String) {
    let (mut app, all) = street();
    let [own, _, me, _] = all;
    crashes(&mut app, own);
    let mut damage = Damage::default();
    burns(&mut damage);
    app.world_mut().entity_mut(own).insert(damage);
    if !sits {
        app.world_mut().entity_mut(me).remove::<Seated>();
    }
    app.world_mut().resource_mut::<Pressed>().just.push(Action::Replay);
    frame(&mut app);
    frame(&mut app);
    assert!(app.world().resource::<hud::Film>().on);
    let mut frames = 0;
    while app.world().resource::<hud::Film>().on {
        *app.world_mut().resource_mut::<Prompt>() = default();
        frame(&mut app);
        frames += 1;
        assert!(frames < 60 * 25, "it does not end");
    }
    let line = reads(&mut app);
    let left = app.world().get::<Damage>(own).unwrap().blows_up_in().unwrap_or(0.0);
    (app, all, left, line)
}
fn reads(app: &mut App) -> String {
    *app.world_mut().resource_mut::<Prompt>() = default();
    frame(app);
    app.world().resource::<Prompt>().text.clone()
}

#[test]
fn whoever_comes_back_into_a_burning_car_has_time_to_get_out() {
    let car = oc_vehicles::facts::of("mote_hatch");
    let nearly = |d: &mut Damage| {
        d.ignite();
        d.step(car, 0.0, 4.5);
    };
    let (mut app, [own, _, me, _], left, line) = back_in_the_fire(nearly, true);
    assert!((left - ESCAPE).abs() < 1e-3 && line == ESCAPE_LINE, "{left} s, {line:?}");
    // Once, and not again in every frame; and the line is there until they are out.
    app.world_mut().get_mut::<Damage>(own).unwrap().step(car, 0.0, 2.0);
    assert_eq!(reads(&mut app), ESCAPE_LINE);
    assert!((app.world().get::<Damage>(own).unwrap().blows_up_in().unwrap() - (ESCAPE - 2.0)).abs() < 1e-3);
    app.world_mut().entity_mut(me).remove::<Seated>();
    assert_ne!(reads(&mut app), ESCAPE_LINE);
    app.world_mut().entity_mut(me).insert(Seated { car: own, seat: 0 });
    assert_ne!(reads(&mut app), ESCAPE_LINE, "who gets in again knows");
}

#[test]
fn a_fire_with_more_time_keeps_it_and_nobody_in_it_gets_none() {
    let (.., left, line) = back_in_the_fire(|d| d.ignite_for(28.0), true);
    assert!(left == 28.0 && line == ESCAPE_LINE, "{left} s, {line:?}");
    let (.., left, line) = back_in_the_fire(Damage::ignite, false);
    assert!(left == oc_vehicles::damage::FUSE && line != ESCAPE_LINE, "{left} s, {line:?}");
    let (.., line) = back_in_the_fire(|_| (), true);
    assert_ne!(line, ESCAPE_LINE, "it does not burn");
}

#[test]
fn a_new_game_ends_it_and_the_setting_is_read() {
    let (mut app, _) = street();
    frame(&mut app);
    let levers = |app: &App| *app.world().resource::<Levers>();
    assert!(levers(&app).hint && levers(&app).free && !levers(&app).stop && !levers(&app).ready);
    app.world_mut().resource_mut::<Settings>().replays = false;
    app.world_mut().resource_mut::<camera::PhoneUp>().0 = true;
    app.world_mut().resource_mut::<Messages<NewGame>>().write(NewGame);
    frame(&mut app);
    assert!(!levers(&app).hint && !levers(&app).free && levers(&app).stop);
    frame(&mut app);
    assert!(!levers(&app).stop);
}
