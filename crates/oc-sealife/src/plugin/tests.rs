//! The plugin over the made-up bed, with a few lines of core.

use super::*;
use crate::{
    places::{BERTH, FALK, HALM},
    tests::bed,
    wants::Heading,
};
use bevy::ecs::message::Messages;
use oc_city::{
    collide::{Shore, World as Solids},
    export::City,
};
use std::path::PathBuf;

const DT: f32 = 0.05;

#[derive(Resource, Default)]
struct Heard {
    said: Vec<String>,
    paid: i64,
    people: Vec<Entity>,
    boats: Vec<Entity>,
}
struct Game {
    app: App,
    me: Entity,
}

fn small_core(
    mut commands: Commands,
    (mut people, mut cars): (MessageReader<MakePerson>, MessageReader<MakeCar>),
    mut get_in: MessageReader<GetIn>,
    mut boats: Query<&mut Vehicle>,
    (mut says, mut pay): (MessageReader<Say>, MessageReader<Pay>),
    mut heard: ResMut<Heard>,
) {
    for m in people.read() {
        let body = Body { at: m.at, yaw: m.yaw, half: Vec3::new(0.3, 0.9, 0.3), ..default() };
        commands.entity(m.entity).insert((body, Person { role: m.role, seed: m.seed }, Owner(m.owner), Act::Move, Walk::default()));
        heard.people.push(m.entity);
    }
    for m in cars.read() {
        let body = Body { at: m.at, yaw: m.yaw, half: Vec3::new(1.3, 1.0, 4.0), ..default() };
        commands.entity(m.entity).insert((
            body,
            Vehicle { model: m.model.clone(), shape: 1.0, ..default() },
            OffRoad::Boat,
            Owner(m.owner),
        ));
        heard.boats.push(m.entity);
    }
    for m in get_in.read() {
        if let Ok(mut v) = boats.get_mut(m.car) {
            v.seats[m.seat as usize] = Some(m.who);
            commands.entity(m.who).insert(Seated { car: m.car, seat: m.seat });
        }
    }
    heard.said.extend(says.read().map(|s| s.who.clone()));
    heard.paid += pay.read().map(|p| p.amount).sum::<i64>();
}

macro_rules! messages {
    ($app:ident: $($m:ty),*) => { $($app.add_message::<$m>();)* };
}

impl Game {
    fn new(at: Vec3) -> Game {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        messages!(app: MakePerson, MakeCar, Release, GetIn, GetOut, Teleport, Hurt, Pay, Notice, Say, PlaySound, Effect, Alarm, Fired);
        messages!(app: MissionStarted, MissionEnded, Saving, Restored);
        use Phase::*;
        app.configure_sets(Update, (Input, Think, Move, Contact, React, Show).chain());
        app.init_resource::<Pressed>().init_resource::<Prompt>().init_resource::<Blips>().init_resource::<SaveParts>();
        app.init_resource::<Assets<Mesh>>().init_resource::<Heard>().insert_resource(Wallet { cash: 100, ..default() });
        app.insert_resource(View { eye: at + Vec3::Y * 1.6, forward: Vec3::X });
        // A day without a net.
        app.insert_resource(Clock { seconds: 0.0, dt: DT, day: 2, hour: 12.0 });
        let city = City { tiles: Vec::new(), parking: Vec::new(), spawn: [0.0; 3], spawn_yaw: 0.0 };
        let mut solids = Solids::from_boxes(Vec::new());
        solids.shore = Some(Shore { bed, wheels: |p, _| p });
        app.insert_resource(Town { city: Arc::new(city), solids: Arc::new(solids), folder: PathBuf::from("no-such-folder") });
        app.add_plugins(SealifePlugin);
        app.add_systems(Update, small_core.in_set(Move));
        app.add_systems(Update, (|mut p: ResMut<Prompt>| *p = Prompt::default()).in_set(Input));
        app.add_systems(Update, (|mut p: ResMut<Pressed>| p.just.clear()).after(Show));
        let body = Body { at, half: Vec3::new(0.3, 0.9, 0.3), ..default() };
        let me = app.world_mut().spawn((Player, body, Person { role: Role::Player, seed: 1 }, Act::Move, Walk::default())).id();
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
    fn get<R: Resource>(&self) -> &R {
        self.app.world().resource()
    }
    fn prompt(&self) -> &str {
        &self.get::<Prompt>().text
    }
    /// Points in the mesh of what moves.
    fn drawn(&mut self) -> usize {
        let world = self.app.world_mut();
        let on = world.query_filtered::<&Mesh3d, (With<SeaMesh>, Without<ReefMesh>)>().single(world).unwrap().0.clone();
        world.resource::<Assets<Mesh>>().get(&on).unwrap().count_vertices()
    }
}

#[test]
fn the_biologist_gives_the_camera_and_the_save_knows_it() {
    let mut game = Game::new(FALK - Vec3::X * 1.5);
    assert_eq!(game.prompt(), "E  TALK TO DR. FALK");
    assert!(game.get::<Blips>().0.contains_key("sealife/falk") && !game.get::<Blips>().0.contains_key("sealife/reef"));
    game.tap();
    game.run(0.6);
    assert_eq!(game.get::<Heard>().said, ["Dr. Ines Falk"]);
    assert!(game.get::<Blips>().0.contains_key("sealife/reef"));
    game.send(Saving);
    let saved = game.get::<SaveParts>().0["sealife"].clone();
    assert_eq!(saved["asked"], true);

    // A new game knows nothing of it, the old one does.
    game.app.world_mut().resource_mut::<SaveParts>().0.clear();
    game.send(Restored);
    assert!(!game.get::<Sealife>().tasks.done.asked);
    game.app.world_mut().resource_mut::<SaveParts>().0.insert("sealife".into(), saved);
    game.send(Restored);
    assert!(game.get::<Sealife>().tasks.done.asked);
    // Loading made them anew, and the old ones are gone.
    let people = game.get::<Heard>().people.clone();
    let there = people.iter().filter(|p| game.app.world().get_entity(**p).is_ok()).count();
    assert_eq!((people.len(), there), (3, 1));
}

#[test]
fn the_skipper_takes_the_helm_and_a_thief_ends_the_trip() {
    let mut game = Game::new(HALM + Vec3::X * 1.5);
    assert_eq!(game.prompt(), "E  WHALE TRIP  $30");
    game.tap();
    assert_eq!(game.get::<Heard>().paid, -30);
    game.run(1.5);
    let (boat, halm) = (game.get::<Heard>().boats[0], game.get::<Heard>().people[0]);
    let me = game.me;
    assert_eq!(game.app.world().get::<Vehicle>(boat).unwrap().seats[0], Some(halm));
    game.app.world_mut().get_mut::<Vehicle>(boat).unwrap().seats[1] = Some(me);
    game.app.world_mut().entity_mut(me).insert(Seated { car: boat, seat: 1 });
    game.run(0.2);
    let steer = game.app.world().get::<Heading>(boat).expect("nobody steers").0;
    assert!(steer.pace > 0.1 && steer.to.x > BERTH.x + 20.0);
    assert!(game.get::<Blips>().0.contains_key("sealife/whales") || game.get::<Sealife>().tasks.trip.leg == Leg::Out);
    // Overboard with the skipper.
    let mut v = game.app.world_mut().get_mut::<Vehicle>(boat).unwrap();
    v.seats = [Some(me), None, None, None];
    game.run(0.2);
    assert!(game.app.world().get::<Heading>(boat).is_none());
    assert_eq!(game.get::<Sealife>().tasks.trip.leg, Leg::Ashore);
    // No second skipper beside the first, and no second boat, before the thief has been elsewhere.
    game.run(2.0);
    assert_eq!((game.get::<Heard>().people.len(), game.get::<Heard>().boats.len()), (1, 1));
}

#[test]
fn the_reef_is_drawn_for_a_diver_and_costs_nothing_in_the_city() {
    let mut game = Game::new(Vec3::new(0.0, 0.0, 0.0));
    assert_eq!((game.drawn(), game.get::<Heard>().people.len()), (3, 0));
    assert!(game.get::<Stones>().0.rocks.len() == 12 && game.get::<Sealife>().life.reef.is_empty());
    game.app.world_mut().resource_mut::<InWater>().0 = true;
    game.go(lift(REEF - Vec2::X * 20.0, -7.0));
    game.run(1.0);
    assert!(game.drawn() > 1000);
    let turtle = game.get::<Sealife>().nearest("seaturtle", Vec3::ZERO).unwrap();
    game.go(turtle - Vec3::Y);
    // The game can keep the diver out of the turtle.
    assert!(!game.get::<Bulks>().0.is_empty());
    // A shot into the water, and the radio has an opinion.
    let me = game.me;
    let to = turtle + Vec3::X;
    game.send(Alarm { kind: AlarmKind::Blast, at: to, by: Some(me), reach: 200.0 });
    assert_eq!(game.get::<Heard>().said, ["Harbour radio"]);
    game.go(Vec3::ZERO);
    assert_eq!(game.drawn(), 3);
}
