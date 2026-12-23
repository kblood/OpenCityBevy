//! The plugin with a few lines of core.

use super::*;
use crate::{moment::AFTER, tape::RATE};
use bevy::{ecs::message::Messages, time::TimeUpdateStrategy};
use oc_city::{collide::World as Solids, export::City};
use std::{sync::Arc, time::Duration};

const DT: f64 = 1.0 / 60.0;
const SPEED: Vec3 = Vec3::new(0.0, 0.0, 15.0);

fn plays(pressed: Res<Pressed>) -> bool {
    pressed.focus != Focus::Paused
}

struct Game {
    app: App,
    me: Entity,
    car: Entity,
}
impl Game {
    /// The player at the wheel, on a street without anything.
    fn new() -> Game {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins).insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(DT)));
        app.add_message::<Crash>().add_message::<Teleport>().add_message::<Setback>().add_message::<Restored>();
        use Phase::*;
        app.configure_sets(Update, (Input, Think, Move, Contact, React, Show).chain());
        app.configure_sets(Update, (Think.run_if(plays), Move.run_if(plays), Contact.run_if(plays), React.run_if(plays)));
        app.configure_sets(Update, Rewatch::Direct.after(Input).before(Think));
        app.init_resource::<Clock>().init_resource::<Prompt>().init_resource::<Pressed>().init_resource::<Menu>();
        app.init_resource::<Goal>().init_resource::<Wanted>().init_resource::<Filming>();
        let city = City { tiles: Vec::new(), parking: Vec::new(), spawn: [0.0; 3], spawn_yaw: 0.0 };
        app.insert_resource(Town { city: Arc::new(city), solids: Arc::new(Solids::from_boxes(Vec::new())), folder: "no".into() });
        app.add_plugins(RewatchPlugin);
        let at = Vec3::new(300.0, 0.0, 200.0);
        let car = app.world_mut().spawn((Vehicle::default(), Body { at, velocity: SPEED, ..default() })).id();
        let me = (Player, Person { role: Role::Player, seed: 1 }, Body { at, ..default() }, Act::Sit, Seated { car, seat: 0 });
        let me = app.world_mut().spawn(me).id();
        app.world_mut().resource_mut::<Clock>().seconds = 100.0;
        Game { app, me, car }
    }
    fn get<R: Resource<Mutability = bevy::ecs::component::Mutable>>(&mut self) -> Mut<'_, R> {
        self.app.world_mut().resource_mut::<R>()
    }
    /// As core and the HUD do it: while there is a picture, the game stands still.
    fn frame(&mut self) {
        let stands = self.get::<Showing>().on;
        self.get::<Pressed>().focus = if stands { Focus::Paused } else { Focus::Game };
        *self.get::<Prompt>() = Prompt::default();
        let step = if stands { 0.0 } else { DT };
        let mut clock = self.get::<Clock>();
        (clock.dt, clock.seconds) = (step as f32, clock.seconds + step);
        let car = self.car;
        if let Some(mut body) = self.app.world_mut().get_mut::<Body>(car) {
            let go = body.velocity * step as f32;
            body.at += go;
        }
        self.app.update();
        self.get::<Pressed>().just.clear();
    }
    fn run(&mut self, seconds: f64) {
        (0..(seconds / DT).round() as usize).for_each(|_| self.frame());
    }
    fn send<M: Message>(&mut self, m: M) {
        self.get::<Messages<M>>().write(m);
    }
    /// Three seconds of driving, a hard crash, and the time after it.
    fn crashes(&mut self) {
        self.run(3.0);
        let (car, at) = (self.car, Vec3::ZERO);
        self.send(Crash { car, other: None, speed: 15.0, at });
        self.app.world_mut().get_mut::<Body>(car).unwrap().velocity = Vec3::ZERO;
        self.run(AFTER + 0.1);
    }
    fn offered(&mut self) -> bool {
        self.frame();
        self.get::<Prompt>().text == LINE
    }
    fn press(&mut self) {
        self.get::<Pressed>().just.push(Action::Replay);
        self.frame();
        self.frame();
    }
    fn showing(&mut self) -> Showing {
        *self.get::<Showing>()
    }
}

#[test]
fn after_a_crash_one_press_shows_it_again_and_then_the_game_goes_on() {
    let mut game = Game::new();
    game.run(2.0);
    assert!(!game.offered());
    game.crashes();
    assert!(game.offered());
    let samples = game.get::<Taken>().frames;
    game.press();
    let s = game.showing();
    assert!(s.on && s.black == 1.0 && s.picture.is_none() && s.lead == game.car.to_bits(), "{s:?}");
    let now = game.get::<Clock>().seconds;
    game.run(0.5);
    assert!(game.showing().picture.is_none(), "nobody is there yet");

    game.get::<Levers>().ready = true;
    let (mut shots, mut hits, mut frames) = (vec![], 0, 0);
    while game.showing().on {
        game.frame();
        frames += 1;
        assert!(frames < 60 * 20, "it does not end");
        let s = game.showing();
        let Some(p) = s.picture else { continue };
        if shots.last() != Some(&p.shot) {
            shots.push(p.shot);
        }
        hits += usize::from(p.hit.is_some());
        assert!(p.when >= s.from && p.when <= s.to && p.eye.distance(p.look) > 2.0 && p.fov > 0.3, "{p:?}");
    }
    assert_eq!((shots, hits), (vec![0, 1, 2], 3), "the hit is in each of the three");
    assert_eq!(game.get::<Clock>().seconds, now, "the game has stood still");
    // The two frames before the picture was there are the game's own.
    assert!(game.get::<Taken>().frames <= samples + 2, "the tape runs while it is played");
    assert!(!game.offered(), "once is enough");
}

#[test]
fn it_is_not_offered_where_it_would_cost_something() {
    let mut game = Game::new();
    game.crashes();
    assert!(game.offered());
    game.get::<Wanted>().stars = 1;
    assert!(!game.offered(), "in a chase");
    game.press();
    assert!(!game.showing().on, "nor does the key do anything then");
    game.get::<Wanted>().stars = 0;
    game.get::<Goal>().seconds_left = Some(40.0);
    assert!(!game.offered(), "against the clock");
    game.get::<Goal>().seconds_left = None;
    game.get::<Menu>().owner = "shop".into();
    assert!(!game.offered(), "in a menu");
    game.get::<Menu>().owner.clear();
    game.get::<Levers>().free = false;
    assert!(!game.offered(), "while the phone has the picture");
    game.get::<Levers>().free = true;
    assert!(game.offered());
    game.run(6.0);
    assert!(!game.offered(), "it has been long enough");
}

#[test]
fn without_the_hint_the_key_still_works() {
    let mut game = Game::new();
    game.get::<Levers>().hint = false;
    game.crashes();
    assert!(!game.offered());
    game.press();
    assert!(game.showing().on);
}

#[test]
fn it_ends_at_once_but_not_by_a_key_that_was_down_before() {
    let mut game = Game::new();
    game.crashes();
    game.get::<Levers>().skip = true;
    game.press();
    game.get::<Levers>().ready = true;
    game.run(1.0);
    assert!(game.showing().picture.is_some(), "the handbrake was still held");
    game.get::<Levers>().skip = false;
    game.frame();
    // The pause menu holds it.
    game.get::<Levers>().paused = true;
    game.frame();
    let when = game.showing().picture.unwrap().when;
    game.run(0.5);
    assert_eq!(game.showing().picture.map(|p| (p.when, p.dt)), Some((when, 0.0)));
    game.get::<Levers>().paused = false;
    game.get::<Levers>().skip = true;
    game.frame();
    assert!(!game.showing().on);
}

#[test]
fn a_long_jump_is_offered_too_and_the_crash_of_somebody_else_is_not() {
    let mut game = Game::new();
    game.run(2.0);
    let other = game.app.world_mut().spawn((Vehicle::default(), Body { at: Vec3::new(310.0, 0.0, 230.0), ..default() })).id();
    game.send(Crash { car: other, other: None, speed: 30.0, at: Vec3::ZERO });
    game.run(AFTER + 0.1);
    assert!(!game.offered());
    let car = game.car;
    game.app.world_mut().get_mut::<Body>(car).unwrap().at.y = 1.5;
    game.run(1.2);
    game.app.world_mut().get_mut::<Body>(car).unwrap().at.y = 0.0;
    game.run(AFTER + 0.1);
    assert!(game.offered());
    // Run into by somebody else.
    game.send(Crash { car: other, other: Some(car), speed: 30.0, at: Vec3::ZERO });
    game.run(AFTER + 0.1);
    assert!(game.offered());
    // Elsewhere, what was before is forgotten, whether the player is put there or the car they sit in.
    for who in [game.me, car] {
        game.send(Crash { car, other: None, speed: 30.0, at: Vec3::ZERO });
        game.run(AFTER + 0.1);
        assert!(game.offered());
        let now = game.get::<Clock>().seconds;
        game.send(Teleport { who, at: Vec3::ZERO, yaw: 0.0 });
        game.frame();
        assert!(!game.offered() && game.get::<Taken>().tape.first().is_some_and(|f| f >= now));
    }
}

#[test]
fn the_nearest_are_on_the_tape_and_never_too_many() {
    let mut game = Game::new();
    let at = Vec3::new(300.0, 0.0, 200.0);
    let world = game.app.world_mut();
    let person = |seed: u32| Person { role: Role::Civilian, seed };
    let mut spawn = |far: f32| world.spawn((Vehicle::default(), Body { at: at + Vec3::X * far, velocity: SPEED, ..default() })).id();
    let near = spawn(4.0);
    (0..40).for_each(|i| _ = spawn(20.0 + i as f32));
    let driver = world.spawn((person(2), Body { at: at + Vec3::X * 4.0, ..default() }, Act::Sit, Seated { car: near, seat: 0 })).id();
    for i in 0..60 {
        world.spawn((person(3 + i), Body { at: at + Vec3::X * (1.0 + i as f32 * 0.5), ..default() }, Act::Move));
    }
    game.run(1.0);
    let (me, car) = (game.me.to_bits(), game.car.to_bits());
    let taken = game.get::<Taken>();
    let last = taken.tape.last().unwrap();
    assert_eq!((last.cars().len(), last.people().len()), (CARS, PEOPLE));
    assert_eq!((last.cars()[0].who, last.cars()[1].who), (car, near.to_bits()));
    let first = &last.people()[..2];
    assert_eq!((first[0].who, first[0].seat), (me, Some((car, 0))));
    assert_eq!((first[1].who, first[1].seat), (driver.to_bits(), Some((near.to_bits(), 0))));
    let samples = taken.tape.between(0.0, f64::MAX).count();
    assert!((RATE - 3..=RATE + 1).contains(&samples), "{samples} samples in a second");
}

#[test]
fn whoever_walks_costs_nothing() {
    let mut game = Game::new();
    game.run(1.0);
    let me = game.me;
    game.app.world_mut().entity_mut(me).remove::<Seated>();
    game.run(SECONDS as f64 + 0.5);
    let samples = game.get::<Taken>().frames;
    game.run(1.0);
    assert_eq!(game.get::<Taken>().frames, samples);
}
