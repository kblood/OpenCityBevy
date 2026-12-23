//! The plugin over the made-up ground, with a few lines of core.

use super::*;
use crate::{
    places::{DENS, FIRST},
    tests::wild,
};
use bevy::ecs::message::Messages;
use oc_city::export::City;
use std::{path::PathBuf, sync::Arc};

const DT: f32 = 0.05;

#[derive(Resource, Default)]
struct Heard {
    said: Vec<String>,
    hurt: f32,
    people: Vec<Entity>,
    boats: Vec<Entity>,
    quarry: Vec<(u32, Bag)>,
}
struct Game {
    app: App,
    me: Entity,
}

fn small_core(
    mut commands: Commands,
    (mut people, mut cars): (MessageReader<MakePerson>, MessageReader<MakeCar>),
    (mut says, mut hurts, mut quarry): (MessageReader<Say>, MessageReader<Hurt>, MessageReader<Quarry>),
    mut heard: ResMut<Heard>,
) {
    for m in people.read() {
        let body = Body { at: m.at, yaw: m.yaw, half: Vec3::new(0.3, 0.9, 0.3), ..default() };
        commands.entity(m.entity).insert((body, Person { role: m.role, seed: m.seed }, Owner(m.owner), Act::Move, Walk::default()));
        heard.people.push(m.entity);
    }
    for m in cars.read() {
        let body = Body { at: m.at, yaw: m.yaw, half: Vec3::new(1.2, 0.9, 2.6), ..default() };
        commands.entity(m.entity).insert((body, Vehicle { model: m.model.clone(), ..default() }, OffRoad::Boat, Owner(m.owner)));
        heard.boats.push(m.entity);
    }
    heard.said.extend(says.read().map(|s| s.who.clone()));
    heard.hurt += hurts.read().map(|h| h.amount).sum::<f32>();
    heard.quarry.extend(quarry.read().map(|q| (q.id, q.state)));
}

macro_rules! messages {
    ($app:ident: $($m:ty),*) => { $($app.add_message::<$m>();)* };
}

impl Game {
    fn new(at: Vec3) -> Game {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        messages!(app: MakePerson, MakeCar, Release, Hurt, Pay, Notice, Say, PlaySound, Effect, Alarm, Fired);
        messages!(app: MissionStarted, MissionEnded, Saving, Restored);
        use Phase::*;
        app.configure_sets(Update, (Input, Think, Move, Contact, React, Show).chain());
        app.init_resource::<Pressed>().init_resource::<Prompt>().init_resource::<Blips>().init_resource::<SaveParts>();
        app.init_resource::<Assets<Mesh>>().init_resource::<Heard>();
        app.insert_resource(View { eye: at + Vec3::Y * 1.6, forward: Vec3::X });
        app.insert_resource(Clock { seconds: 0.0, dt: DT, day: 2, hour: 12.0 });
        let city = City { tiles: Vec::new(), parking: Vec::new(), spawn: [0.0; 3], spawn_yaw: 0.0 };
        app.insert_resource(Town { city: Arc::new(city), solids: Arc::new(wild()), folder: PathBuf::from("no-such-folder") });
        app.add_plugins(GatorsPlugin);
        app.add_systems(Update, small_core.in_set(Move));
        app.add_systems(Update, (|mut p: ResMut<Prompt>| *p = Prompt::default()).in_set(Input));
        app.add_systems(Update, (|mut p: ResMut<Pressed>| p.just.clear()).after(Show));
        let body = Body { at, half: Vec3::new(0.3, 0.9, 0.3), ..default() };
        let health = Health { now: 100.0, full: 100.0, armour: 0.0 };
        let me = app.world_mut().spawn((Player, body, health, Person { role: Role::Player, seed: 1 }, Act::Move, Walk::default())).id();
        let mut game = Game { app, me };
        game.run(0.2);
        game
    }
    fn run(&mut self, seconds: f32) {
        (0..(seconds / DT).ceil() as i32).for_each(|_| self.app.update());
    }
    fn send<M: Message>(&mut self, m: M) {
        self.app.world_mut().resource_mut::<Messages<M>>().write(m);
        self.run(0.1);
    }
    fn go(&mut self, at: Vec3) {
        self.app.world_mut().get_mut::<Body>(self.me).unwrap().at = at;
        self.app.world_mut().resource_mut::<View>().eye = at + Vec3::Y * 1.6;
        self.run(0.2);
    }
    fn tap(&mut self) {
        self.app.world_mut().resource_mut::<Pressed>().just = vec![Action::Interact];
        self.run(0.1);
    }
    /// Has the player by the leg, in the camp's creek.
    fn held() -> Game {
        let mut game = Game::new(lift(DENS[5].water + Vec2::X * 5.0, SEA - 1.2));
        game.app.world_mut().resource_mut::<InWater>().0 = true;
        // In the evening none of them lies on the bank.
        game.app.world_mut().resource_mut::<Clock>().hour = 20.0;
        game.app.world_mut().resource_mut::<Gators>().pack.all.clear();
        let held = (0..90).any(|_| {
            game.run(0.5);
            game.get::<Gripped>().0.is_some()
        });
        assert!(held);
        game
    }
    fn boats(&self) -> usize {
        self.get::<Heard>().boats.iter().filter(|b| self.app.world().get_entity(**b).is_ok()).count()
    }
    fn get<R: Resource>(&self) -> &R {
        self.app.world().resource()
    }
    fn prompt(&self) -> &str {
        &self.get::<Prompt>().text
    }
    /// Points in the mesh.
    fn drawn(&self) -> usize {
        let on = self.get::<Gators>().mesh.clone();
        self.get::<Assets<Mesh>>().get(&on).unwrap().count_vertices()
    }
}

#[test]
fn maud_has_work_and_the_save_knows_what_is_done() {
    let mut game = Game::new(MAUD + Vec3::Z * 1.5);
    game.run(0.3);
    assert_eq!(game.prompt(), "E  TALK TO MAUD CRICKETT");
    assert_eq!((game.get::<Heard>().people.len(), game.get::<Heard>().boats.len()), (1, 1));
    game.tap();
    game.run(0.6);
    assert_eq!(game.get::<Heard>().said, ["Maud Crickett"]);
    assert!(game.get::<Blips>().0.contains_key("gators/maud") && game.get::<Blips>().0.contains_key("gators/stray"));

    game.app.world_mut().resource_mut::<Gators>().tasks.done.caught = 3;
    game.send(Saving);
    let saved = game.get::<SaveParts>().0["gators"].clone();
    game.app.world_mut().resource_mut::<SaveParts>().0.clear();
    game.send(Restored);
    assert_eq!(game.get::<Gators>().tasks.done, Done::default());
    game.app.world_mut().resource_mut::<SaveParts>().0.insert("gators".into(), saved);
    game.send(Restored);
    assert_eq!(game.get::<Gators>().tasks.done.caught, 3);
    let people = game.get::<Heard>().people.clone();
    let there = people.iter().filter(|p| game.app.world().get_entity(**p).is_ok()).count();
    assert_eq!((people.len(), there), (3, 1));
}

#[test]
fn it_has_a_swimmer_by_the_leg_until_the_key_has_been_pressed_often_enough() {
    let mut game = Game::held();
    assert!(game.get::<Heard>().hurt >= 15.0);
    assert!(game.prompt().starts_with("E  BREAK FREE"), "{}", game.prompt());
    (0..PRESSES).for_each(|_| game.tap());
    game.run(0.1);
    assert!(game.get::<Gripped>().0.is_none() && !game.prompt().contains("BREAK FREE"));
}

#[test]
fn the_hunt_hears_of_a_clean_shot_and_far_away_nothing_is_there() {
    let mut game = Game::new(lift(DENS[5].land - Vec2::X * 25.0, 0.0));
    game.app.world_mut().resource_mut::<Season>().0.push("alligator");
    game.run(0.3);
    assert!(game.drawn() > 1000);
    let id = FIRST + 5;
    let snout = game.get::<Gators>().pack.get(id).expect("it is not there").snout();
    let by = game.me;
    game.send(Fired { by, from: snout + Vec3::Y * 8.0, to: snout, hit: None });
    assert_eq!(game.get::<Heard>().quarry, [(id, Bag::Hit), (id, Bag::Dead)]);
    assert!(game.get::<Gators>().pack.get(id).is_some_and(|g| g.prize));
    game.send(Quarry { kind: "alligator", id, size: 2.8, at: snout, by: Some(by), state: Bag::Taken });
    game.run(1.0);
    assert!(game.get::<Gators>().pack.get(id).is_none());

    game.go(Vec3::ZERO);
    game.run(1.0);
    assert!(game.get::<Gators>().pack.all.is_empty() && game.get::<Backs>().all().is_empty());
    assert_eq!(game.drawn(), 3);
}

#[test]
fn whoever_is_taken_elsewhere_is_not_drawn_back_and_the_phone_frees_nobody() {
    let mut game = Game::held();
    game.app.world_mut().resource_mut::<Pressed>().focus = Focus::Menu;
    game.run(0.3);
    assert!(game.get::<Gripped>().0.is_some(), "the phone has opened its jaws");
    game.app.world_mut().resource_mut::<Pressed>().focus = Focus::Game;
    let police = Vec3::new(20.0, 0.0, 300.0);
    game.app.world_mut().get_mut::<Body>(game.me).unwrap().at = police;
    // From the first frame on, also while the rules have not taken a step.
    for _ in 0..4 {
        game.app.update();
        assert!(game.get::<Gripped>().0.is_none_or(|p| p.distance(police) < 1.0));
    }
    assert_eq!(game.get::<Gripped>().0, None);

    let mut game = Game::held();
    game.app.world_mut().entity_mut(game.me).insert(Act::Cuffed);
    game.run(0.1);
    assert_eq!(game.get::<Gripped>().0, None);
}

#[test]
fn a_mission_of_another_game_is_over_after_loading() {
    let mut game = Game::new(MAUD + Vec3::Z * 1.5);
    game.send(MissionStarted { id: "any".into() });
    game.run(0.3);
    assert_ne!(game.prompt(), "E  TALK TO MAUD CRICKETT");
    game.send(Restored);
    game.run(0.5);
    assert_eq!(game.prompt(), "E  TALK TO MAUD CRICKETT");
}

#[test]
fn there_is_one_airboat_at_her_berth_and_never_one_on_top_of_another() {
    let mut game = Game::new(MAUD + Vec3::Z * 1.5);
    let first = game.get::<Heard>().boats[0];
    // Somebody took it, left it a little way off its place, and it is no longer hers.
    game.app.world_mut().get_mut::<Body>(first).unwrap().at.x += 1.5;
    game.app.world_mut().entity_mut(first).insert(Owner("core"));
    game.go(Vec3::new(0.0, 0.0, 300.0));
    game.go(MAUD + Vec3::Z * 1.5);
    game.run(0.5);
    assert_eq!(game.boats(), 1);
    // Taken far away or sunk, the next one comes, also after many rounds only one.
    game.app.world_mut().despawn(first);
    for _ in 0..3 {
        game.go(Vec3::new(0.0, 0.0, 300.0));
        game.go(MAUD + Vec3::Z * 1.5);
        game.run(0.3);
    }
    assert_eq!(game.boats(), 1);
}
