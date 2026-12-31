//! The plugin with a few lines of core.

use super::*;
use bevy::ecs::message::Messages;
use oc_city::{collide::World as Solids, export::City};
use std::sync::Arc;

const DT: f32 = 0.05;

#[derive(Resource, Default)]
struct Heard {
    made: Vec<MakeCar>,
    built: Vec<(String, usize)>,
    hints: usize,
}

fn small_core(
    mut commands: Commands,
    (mut cars, mut release): (MessageReader<MakeCar>, MessageReader<Release>),
    (mut blocks, mut hints): (MessageReader<Blocks>, MessageReader<Hint>),
    mut heard: ResMut<Heard>,
) {
    for m in cars.read() {
        let v = Vehicle { model: m.model.clone(), keeper: m.keeper, shape: 1.0, ..default() };
        commands.entity(m.entity).insert((Body { at: m.at, yaw: m.yaw, ..default() }, v, Owner(m.owner)));
        heard.made.push(m.clone());
    }
    for m in release.read() {
        commands.entity(m.entity).insert(Owner(m.to));
    }
    heard.built.extend(blocks.read().map(|b| (b.key.clone(), b.blocks.len())));
    heard.hints += hints.read().count();
}

struct Game {
    app: App,
    me: Entity,
}
impl Game {
    fn new(at: Vec2) -> Game {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.add_message::<MakeCar>().add_message::<Release>().add_message::<GotIn>().add_message::<Hint>().add_message::<Restored>();
        use Phase::*;
        app.configure_sets(Update, (Input, Think, Move, Contact, React, Show).chain());
        app.init_resource::<Blips>().init_resource::<Heard>();
        app.insert_resource(Clock { seconds: 0.0, dt: DT, day: 1, hour: 14.0 });
        let city = City { tiles: Vec::new(), parking: Vec::new(), spawn: [0.0; 3], spawn_yaw: 0.0 };
        app.insert_resource(Town { city: Arc::new(city), solids: Arc::new(Solids::from_boxes(Vec::new())), folder: "no".into() });
        app.add_plugins(CyclingPlugin);
        app.add_systems(Update, small_core.in_set(Move));
        app.add_systems(Update, (|mut c: ResMut<Clock>| c.seconds += f64::from(c.dt)).in_set(Input));
        let me = app.world_mut().spawn((Player, Body { at: Vec3::new(at.x, 0.0, at.y), ..default() })).id();
        let mut game = Game { app, me };
        game.run(1.2);
        game
    }
    fn run(&mut self, seconds: f32) {
        (0..(seconds / DT).ceil() as i32).for_each(|_| self.app.update());
    }
    fn send<M: Message>(&mut self, m: M) {
        self.app.world_mut().resource_mut::<Messages<M>>().write(m);
    }
    fn go(&mut self, x: f32, z: f32) {
        self.app.world_mut().get_mut::<Body>(self.me).unwrap().at = Vec3::new(x, 0.0, z);
        self.run(1.2);
    }
    fn heard(&self) -> &Heard {
        self.app.world().resource()
    }
    /// The owners of all vehicles there are.
    fn owners(&mut self) -> Vec<&'static str> {
        let world = self.app.world_mut();
        world.query_filtered::<&Owner, With<Vehicle>>().iter(world).map(|o| o.0).collect()
    }
}

#[test]
fn stands_are_built_once_and_marked_where_bicycles_are_for_everybody() {
    let mut g = Game::new(Vec2::new(0.0, 5000.0));
    g.run(3.0);
    assert_eq!(g.heard().built.len(), STANDS.len());
    assert!(g.heard().built.iter().all(|b| b.0.starts_with("cycling/") && b.1 > 0));
    let blips = g.app.world().resource::<Blips>();
    assert_eq!(blips.0.len(), STANDS.iter().filter(|s| s.hire).count());
    assert!(blips.0.values().all(|b| b.icon == BlipIcon::Bicycle && !b.far));
    assert!(g.heard().made.is_empty() && g.heard().hints == 0, "nobody is near one");
}

#[test]
fn bicycles_come_when_the_player_is_near_and_go_when_far() {
    let [x, z] = STANDS[0].at;
    let mut g = Game::new(Vec2::new(x, z + 60.0));
    let made = &g.heard().made;
    assert_eq!(made.len(), 3);
    let keepers: Vec<Keeper> = made.iter().map(|m| m.keeper).collect();
    assert_eq!(keepers, [Keeper::Nobody, Keeper::Nobody, Keeper::Civilian]);
    assert!(made.iter().all(|m| m.owner == OWNER && m.motion == Motion::Still && m.model.starts_with("tallow_")));
    // Still there a little further off, and not made twice.
    g.go(x, z + 110.0);
    g.go(x, z + 60.0);
    assert_eq!((g.heard().made.len(), g.owners().len()), (3, 3));
    g.go(x, z + 140.0);
    assert_eq!(g.owners().len(), 0);
    g.go(x, z + 60.0);
    assert_eq!((g.heard().made.len(), g.owners().len()), (6, 3));
}

/// The other player, standing on the ground there.
fn friend(g: &mut Game, x: f32, z: f32) {
    g.app.insert_resource(Turf { me: Vec3::ZERO, others: vec![(Vec3::new(x, 0.0, z), 0.0)] });
}

#[test]
fn bicycles_do_not_go_from_before_a_friend() {
    let [x, z] = STANDS[0].at;
    let mut g = Game::new(Vec2::new(x, z + 60.0));
    friend(&mut g, x, z + 20.0);
    g.go(x, z + 600.0);
    assert_eq!(g.owners().len(), 3);
    friend(&mut g, x, z + 600.0);
    g.run(1.2);
    assert_eq!(g.owners().len(), 0);
}

#[test]
fn a_stand_that_a_friend_filled_is_not_filled_twice() {
    let [x, z] = STANDS[0].at;
    let mut g = Game::new(Vec2::new(x, z + 600.0));
    friend(&mut g, x, z + 600.0);
    let p = STANDS[0].point(SLOTS[0], 0.0);
    g.app.world_mut().spawn((Body { at: Vec3::new(p.x, 0.0, p.y), ..default() }, Vehicle::default(), Owner("net")));
    g.go(x, z + 60.0);
    assert_eq!(g.heard().made.len(), 2);
}

#[test]
fn whoever_rides_away_keeps_the_bicycle_and_the_place_is_filled_later() {
    let [x, z] = STANDS[0].at;
    let mut g = Game::new(Vec2::new(x, z + 2.0));
    assert!(g.heard().hints > 0, "told what the green ones are");
    let car = g.heard().made[0].entity;
    let who = g.me;
    g.send(GotIn { who, car, seat: 0, pulled_out: None });
    g.run(1.0);
    assert_eq!(g.owners().iter().filter(|o| **o == "core").count(), 1);
    assert_eq!(g.heard().made.len(), 3, "the place stays empty while the player is near");
    g.go(x, z + 300.0);
    assert_eq!(g.owners(), ["core"], "only the one that was taken is left");
    g.go(x, z + 20.0);
    assert_eq!((g.heard().made.len(), g.owners().len()), (6, 4));
}

#[test]
fn a_loaded_game_finds_the_stands_full() {
    let [x, z] = STANDS[0].at;
    let mut g = Game::new(Vec2::new(x, z + 20.0));
    g.app.world_mut().resource_mut::<Clock>().seconds = 0.0;
    g.send(Restored);
    g.run(1.2);
    assert_eq!((g.heard().made.len(), g.owners().len()), (6, 3));
}

#[test]
fn there_are_never_more_than_a_few() {
    let mut g = Game::new(Vec2::from(STANDS[0].at));
    for i in 0..STANDS.len() * 2 {
        let [x, z] = STANDS[i % STANDS.len()].at;
        g.go(x, z);
        assert!((1..=MOST).contains(&g.owners().len()), "{} at {x} {z}", g.owners().len());
    }
}
