//! The plugin in the made-up town, with a few lines of core.

use super::*;
use crate::memory::{Feeling, Known};
use crate::show::Beat;
use bevy::ecs::message::Messages;
use bevy::tasks::AsyncComputeTaskPool;
use oc_city::{collide::World as Solids, export::City};
use std::{path::PathBuf, time::Duration};

const DT: f32 = 0.05;

#[derive(Resource, Default)]
struct Heard {
    news: Vec<EncounterNews>,
    /// Where people and cars were made, and how far from the camera's line of sight: under 0 is behind it.
    made: Vec<(Vec2, f32)>,
    people: Vec<Entity>,
    paid: i64,
    crimes: Vec<(CrimeKind, Entity)>,
    blocks: Vec<(&'static str, usize)>,
    said: usize,
}
struct Game {
    app: App,
    me: Entity,
}

fn flat(p: Vec3) -> Vec2 {
    Vec2::new(p.x, p.z)
}

/// Makes what is asked for, and moves people as they want to walk.
fn small_core(
    mut commands: Commands,
    mut people: MessageReader<MakePerson>,
    mut cars: MessageReader<MakeCar>,
    mut get_in: MessageReader<GetIn>,
    mut get_out: MessageReader<GetOut>,
    mut bodies: Query<(&mut Body, &Walk), Without<Seated>>,
    mut wheels: Query<&mut Vehicle>,
    (view, mut heard): (Res<View>, ResMut<Heard>),
) {
    let mut seen = |at: Vec3| {
        let to = flat(at - view.eye);
        heard.made.push((flat(at), to.normalize_or_zero().dot(flat(view.forward))));
    };
    for m in people.read() {
        seen(m.at);
        let body = Body { at: m.at, yaw: m.yaw, half: Vec3::new(0.3, 0.9, 0.3), ..default() };
        commands.entity(m.entity).insert((body, Person { role: m.role, seed: m.seed }, Owner(m.owner), Act::Move, Walk::default()));
    }
    for m in cars.read() {
        seen(m.at);
        let body = Body { at: m.at, yaw: m.yaw, half: Vec3::new(0.9, 0.7, 2.2), ..default() };
        let v = Vehicle { model: m.model.clone(), keeper: m.keeper, shape: 1.0, ..default() };
        commands.entity(m.entity).insert((body, v, m.motion, Owner(m.owner), Pedals::default()));
    }
    for m in get_in.read() {
        commands.entity(m.who).insert(Seated { car: m.car, seat: m.seat });
        if let Ok(mut v) = wheels.get_mut(m.car) {
            v.seats[usize::from(m.seat)] = Some(m.who);
        }
    }
    for m in get_out.read() {
        commands.entity(m.who).remove::<Seated>();
        wheels.iter_mut().for_each(|mut v| v.seats.iter_mut().filter(|s| **s == Some(m.who)).for_each(|s| *s = None));
    }
    for (mut b, w) in &mut bodies {
        b.velocity = Vec3::new(w.way.x, 0.0, w.way.y) * w.speed;
        let v = b.velocity;
        b.at += v * DT;
    }
}

fn hear(
    mut h: ResMut<Heard>,
    mut news: MessageReader<EncounterNews>,
    mut people: MessageReader<MakePerson>,
    mut pay: MessageReader<Pay>,
    mut crimes: MessageReader<Crime>,
    mut blocks: MessageReader<Blocks>,
    mut says: MessageReader<Say>,
) {
    h.news.extend(news.read().cloned());
    h.people.extend(people.read().map(|p| p.entity));
    h.paid += pay.read().map(|p| p.amount).sum::<i64>();
    h.crimes.extend(crimes.read().map(|c| (c.kind, c.by)));
    h.blocks.extend(blocks.read().map(|b| (b.key, b.blocks.len())));
    h.said += says.read().count();
}

macro_rules! messages {
    ($app:ident: $($m:ty),*) => { $($app.add_message::<$m>();)* };
}

impl Game {
    /// The player stands on the pavement of the made-up town and looks along it.
    fn new() -> Game {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        messages!(app: MakePerson, MakeCar, Release, GetIn, GetOut, GiveWeapon, Attack, Hurt, Crash, Crime, Pay, Notice, Say, PlaySound);
        messages!(app: MissionStarted, Setback, Saving, Restored);
        use Phase::*;
        app.configure_sets(Update, (Input, Think, Move, Contact, React, Show).chain());
        app.init_resource::<Held>().init_resource::<Pressed>().init_resource::<Prompt>().init_resource::<Blips>();
        app.init_resource::<SaveParts>()
            .init_resource::<Heard>()
            .init_resource::<Goal>()
            .insert_resource(Wallet { cash: 100, ..default() });
        app.insert_resource(View { eye: Vec3::new(446.0, 2.0, 7.0), forward: Vec3::X });
        app.insert_resource(Clock { seconds: 0.0, dt: DT, day: 1, hour: 14.0 });
        let city = City { tiles: Vec::new(), parking: Vec::new(), spawn: [0.0; 3], spawn_yaw: 0.0 };
        let folder = PathBuf::from("no-such-folder");
        app.insert_resource(Town { city: Arc::new(city), solids: Arc::new(Solids::from_boxes(Vec::new())), folder });
        app.add_plugins(EncountersPlugin);
        app.add_systems(Update, (small_core.in_set(Move), hear.in_set(Show)));
        let tick = |mut p: ResMut<Prompt>, mut c: ResMut<Clock>| {
            *p = Prompt::default();
            c.seconds += f64::from(c.dt);
        };
        app.add_systems(Update, tick.in_set(Input));
        app.add_systems(Update, (|mut p: ResMut<Pressed>| p.just.clear()).after(Show));
        let body = Body { at: Vec3::new(450.0, 0.0, 7.0), half: Vec3::new(0.3, 0.9, 0.3), ..default() };
        let me = app.world_mut().spawn((Player, body, Person { role: Role::Player, seed: 1 }, Act::Move, Walk::default())).id();
        let mut game = Game { app, me };
        game.run(0.1);
        // The town is made up: there is nothing to read.
        let mut street = game.app.world_mut().resource_mut::<Street>();
        (street.loading, street.ways) = (None, Some(Arc::new(crate::tests::town())));
        game
    }
    fn run(&mut self, seconds: f32) {
        (0..(seconds / DT).ceil() as i32).for_each(|_| self.app.update());
    }
    fn send<M: Message>(&mut self, m: M) {
        self.app.world_mut().resource_mut::<Messages<M>>().write(m);
    }
    fn heard(&self) -> &Heard {
        self.app.world().resource()
    }
    fn street(&self) -> &Street {
        self.app.world().resource()
    }
    fn begin(&mut self, id: &str) {
        self.send(StartTale { id: id.into() });
        for _ in 0..400 {
            self.app.update();
            if self.street().on.is_some() {
                return self.run(0.2);
            }
        }
        panic!("{id} never begins");
    }
    /// Next to somebody of the scene, on the side of the road.
    fn stand_by(&mut self, who: usize, metres: f32) {
        let on = self.street().on.as_ref().expect("a scene");
        let p = on.people[who].seen.at + on.show.spot.road * metres;
        self.app.world_mut().get_mut::<Body>(self.me).unwrap().at = Vec3::new(p.x, 0.0, p.y);
        self.run(0.3);
    }
    fn prompt(&self) -> String {
        self.app.world().resource::<Prompt>().text.clone()
    }
    fn hold(&mut self, seconds: f32) {
        let mut p = self.app.world_mut().resource_mut::<Pressed>();
        (p.down, p.just) = (vec![Action::Interact], vec![Action::Interact]);
        self.run(seconds);
        self.app.world_mut().resource_mut::<Pressed>().down.clear();
        self.run(0.2);
    }
}

#[test]
fn it_begins_behind_the_players_back_and_everybody_leaves_in_the_end() {
    let mut game = Game::new();
    game.begin("quarrel");
    let heard = game.heard();
    assert_eq!((heard.news.len(), heard.news[0].id, heard.news[0].ended), (1, "quarrel", None));
    assert_eq!((heard.made.len(), heard.people.len()), (4, 2));
    for (at, sight) in &heard.made {
        assert!(*sight < 0.0 && at.distance(Vec2::new(446.0, 7.0)) > 24.0, "made in view at {at}");
    }
    game.stand_by(0, 3.0);
    assert!(game.app.world().resource::<Blips>().0.contains_key(MARK));
    game.run(3.0);
    assert!(game.heard().said > 0);

    // A mission comes in between: the scene is off, but nobody vanishes while the player looks at them.
    game.send(MissionStarted { id: "m1".into() });
    game.run(0.2);
    assert!(game.street().on.is_none() && !game.app.world().resource::<Blips>().0.contains_key(MARK));
    assert_eq!(game.heard().news.last().and_then(|n| n.ended), Some("called off"));
    let there = |g: &Game| g.heard().people.iter().filter(|p| g.app.world().get_entity(**p).is_ok()).count();
    assert_eq!(there(&game), 2);
    // The player goes far away.
    game.app.world_mut().get_mut::<Body>(game.me).unwrap().at = Vec3::new(450.0, 0.0, 407.0);
    game.app.world_mut().resource_mut::<View>().eye = Vec3::new(450.0, 2.0, 407.0);
    game.run(3.0);
    assert_eq!(there(&game), 0);
    assert!(game.street().people.is_empty() && game.street().cars.is_empty());
}

#[test]
fn nobody_leaves_from_before_a_friend() {
    let mut game = Game::new();
    game.begin("quarrel");
    game.stand_by(0, 3.0);
    let beside = game.app.world().get::<Body>(game.me).unwrap().at;
    game.send(MissionStarted { id: "m1".into() });
    game.run(0.2);
    let friend = |at: Vec3| Turf { me: Vec3::ZERO, others: vec![(at, 0.0)] };
    game.app.insert_resource(friend(beside));
    game.app.world_mut().get_mut::<Body>(game.me).unwrap().at = Vec3::new(450.0, 0.0, 407.0);
    game.app.world_mut().resource_mut::<View>().eye = Vec3::new(450.0, 2.0, 407.0);
    game.run(3.0);
    let there = |g: &Game| g.heard().people.iter().filter(|p| g.app.world().get_entity(**p).is_ok()).count();
    assert_eq!(there(&game), 2);
    game.app.insert_resource(friend(Vec3::new(450.0, 0.0, 407.0 + 500.0)));
    game.run(3.0);
    assert_eq!(there(&game), 0);
}

/// Cars along every kerb lane, so many metres apart and so far to the right of its middle.
fn traffic(game: &mut Game, apart: f32, right: f32) {
    let ways = game.street().ways.clone().expect("the made-up town");
    for &k in &ways.kerbs {
        let path = &ways.lanes[k].path;
        for i in 0..(crate::ways::length(path) / apart) as usize {
            let on = crate::ways::along(path, i as f32 * apart);
            let way = crate::ways::onto(path, on).2;
            let at = on - crate::left(way) * right;
            let body = Body { at: Vec3::new(at.x, 0.0, at.y), yaw: crate::heading(way), half: Vec3::new(0.9, 0.7, 2.2), ..default() };
            game.app.world_mut().spawn((body, Vehicle { shape: 1.0, ..default() }, Pedals::default()));
        }
    }
}

#[test]
fn a_full_street_beside_the_kerb_keeps_nobody_from_stopping_there() {
    let mut game = Game::new();
    traffic(&mut game, 7.0, 0.0);
    game.begin("quarrel");
    assert_eq!(game.street().on.as_ref().map(|on| on.cars.len()), Some(2));
}

#[test]
fn a_car_breaks_down_only_where_there_is_room_to_push_it() {
    let mut game = Game::new();
    traffic(&mut game, 14.0, 2.6);
    game.send(StartTale { id: "stranded".into() });
    game.run(12.0);
    assert!(game.street().on.is_none(), "a parked car stands right before it");
    // Room enough for one that only stands there.
    game.begin("thief");
}

#[test]
fn it_says_why_there_was_no_place_for_what_was_asked_for() {
    let mut game = Game::new();
    traffic(&mut game, 3.0, 2.6);
    game.send(StartTale { id: "quarrel".into() });
    game.run(20.0);
    let street = game.street();
    assert!(street.on.is_none() && street.asked.is_some());
    // The whole kerb is full, whether it can be seen or not.
    assert!(street.why.taken > 30 && (street.why.seen, street.why.marked) == (0, 0), "{}", street.why);
    assert!(street.why.to_string().contains(&format!("{} taken", street.why.taken)));
    game.run(6.0);
    assert!(game.street().asked.is_none() && game.heard().news.is_empty());
}

#[test]
fn a_tap_gives_and_a_long_press_takes() {
    let mut game = Game::new();
    game.begin("busker");
    assert!(game.heard().blocks.contains(&(LOOSE, 1)));
    game.stand_by(0, 2.0);
    assert!(game.prompt().contains("GIVE $5") && game.prompt().contains("TAKE THE HAT"), "{}", game.prompt());
    game.hold(0.2);
    assert_eq!((game.heard().paid, game.heard().crimes.len()), (-5, 0));

    let mut game = Game::new();
    game.begin("busker");
    game.stand_by(0, 2.0);
    game.hold(0.8);
    let heard = game.heard();
    assert!((18..=35).contains(&heard.paid), "{}", heard.paid);
    assert_eq!(heard.crimes, [(CrimeKind::Robbery, game.me)]);
    // The hat is gone.
    assert!(heard.blocks.contains(&(LOOSE, 0)));
    assert_eq!(game.prompt(), "");
}

#[test]
fn whoever_is_hurt_ends_it_and_a_save_keeps_the_grudge() {
    let mut game = Game::new();
    game.begin("busker");
    game.stand_by(0, 2.0);
    let (who, by) = (game.heard().people[0], Some(game.me));
    game.send(Hurt { who, by, amount: 5.0, how: Harm::Fist, at: Vec3::ZERO, push: Vec3::ZERO });
    game.run(0.2);
    assert_eq!(game.heard().news.last().and_then(|n| n.ended), Some("the player turned on them"));

    let known = Known { tale: Tale::Busker, seed: 3, looks: 9, feeling: Feeling::Grudge, wait: 500.0, place: None };
    game.app.world_mut().resource_mut::<Street>().memory = Memory { known: vec![known] };
    game.send(Saving);
    game.run(0.1);
    game.app.world_mut().resource_mut::<Street>().memory = Memory::default();
    game.send(Restored);
    game.run(0.1);
    let kept = &game.street().memory.known;
    assert!(kept.len() == 1 && (kept[0].looks, kept[0].feeling) == (9, Feeling::Grudge));
    // Whoever was in the street is not in the loaded one.
    assert!(game.app.world().get_entity(who).is_err() && game.street().people.is_empty());
}

#[test]
fn left_alone_it_comes_by_itself_but_not_in_a_mission() {
    let mut game = Game::new();
    game.app.world_mut().resource_mut::<Goal>().text = "Get in the car".into();
    game.run(130.0);
    assert!(game.heard().news.is_empty());
    game.app.world_mut().resource_mut::<Goal>().text.clear();
    game.run(150.0);
    assert!(!game.heard().news.is_empty(), "nothing ever happens");
}

/// Puts the player on their feet beside the first car of the scene.
fn stand_at_the_car(game: &mut Game) {
    let c = game.street().on.as_ref().expect("a scene").cars[0].seen;
    let at = c.at - crate::left(crate::forward(c.yaw)) * 2.0;
    game.app.world_mut().get_mut::<Body>(game.me).unwrap().at = Vec3::new(at.x, 0.0, at.y);
    game.run(0.2);
}

#[test]
fn the_player_rides_along_and_the_driver_keeps_the_wheel() {
    let mut game = Game::new();
    game.app.world_mut().resource_mut::<Lay>().marker = Some(Vec2::new(200.0, 0.0));
    game.begin("again");
    // The small core moves no cars: straight to the question.
    game.app.world_mut().resource_mut::<Street>().on.as_mut().unwrap().show.beat = Beat::Ask;
    stand_at_the_car(&mut game);
    assert!(game.prompt().contains("RIDE ALONG TO YOUR MARK"), "{}", game.prompt());
    game.hold(0.2);
    game.run(1.0);
    let seat = game.app.world().get::<Seated>(game.me).copied();
    assert_eq!(seat.map(|s| s.seat), Some(1));
    let on = game.street().on.as_ref().expect("still on");
    assert_eq!((on.show.beat, on.people[0].seen.seat), (Beat::Ride, Seat::Own(0, 0)));
    assert!(on.cars[0].seen.guest);
    let car = on.cars[0].life.entity;
    assert!(game.app.world().get::<Pedals>(car).is_some_and(|p| p.drive > 0.1), "nobody drives");

    // The police come in between: it stops, and the car does not vanish from under the player.
    game.send(MissionStarted { id: "m1".into() });
    game.run(1.0);
    assert!(game.street().on.is_none() && game.app.world().get_entity(car).is_ok());
    assert!(game.app.world().get::<Pedals>(car).is_some_and(|p| p.drive <= 0.0));
}

#[test]
fn a_forgotten_bag_waits_until_the_shift_is_over() {
    let mut game = Game::new();
    game.app.world_mut().resource_mut::<Goal>().text = "Pick up the fare".into();
    for _ in 0..30 {
        game.send(Forgot { seed: 4242 });
    }
    game.run(5.0);
    assert!(game.street().bag.is_some() && game.street().on.is_none());
    game.app.world_mut().resource_mut::<Goal>().text.clear();
    game.run(5.0);
    let on = game.street().on.as_ref().expect("somebody misses a bag");
    assert_eq!((on.show.tale, on.people[0].face), (Tale::Bag, 4242));
    assert!(game.prompt().contains("KEEP THE BAG"), "{}", game.prompt());
}

#[test]
fn who_owes_a_lift_comes_when_the_car_has_died() {
    let mut game = Game::new();
    let known = Known { tale: Tale::Stranded, seed: 3, looks: 9, feeling: Feeling::Thanks, wait: 0.0, place: None };
    game.app.world_mut().resource_mut::<Street>().memory = Memory { known: vec![known] };
    let at = Body { at: Vec3::new(440.0, 0.0, 2.0), ..default() };
    let car = game.app.world_mut().spawn((at, Vehicle { shape: 0.1, ..default() }, Pedals::default())).id();
    game.app.world_mut().entity_mut(game.me).insert(Seated { car, seat: 0 });
    game.run(0.2);
    assert!(game.street().on.is_none());
    game.app.world_mut().entity_mut(game.me).remove::<Seated>();
    game.run(8.0);
    assert_eq!(game.street().on.as_ref().map(|on| on.show.tale), Some(Tale::Again));
}

fn walks_far_away(game: &mut Game) {
    game.app.world_mut().get_mut::<Body>(game.me).unwrap().at = Vec3::new(450.0, 0.0, 407.0);
    game.app.world_mut().resource_mut::<View>().eye = Vec3::new(450.0, 2.0, 407.0);
    game.run(3.0);
}

#[test]
fn whom_the_police_have_is_theirs_until_they_get_loose() {
    let mut game = Game::new();
    game.begin("purse");
    let thief = game.heard().people[1];
    let cuffed = Walk { speed: 7.7, ..Walk::default() };
    game.app.world_mut().entity_mut(thief).insert((Owner("police"), cuffed));
    game.run(0.3);
    // Only the police move them now.
    assert_eq!(game.app.world().get::<Walk>(thief).map(|w| w.speed), Some(7.7));
    game.send(MissionStarted { id: "m1".into() });
    game.run(0.2);
    assert!(game.street().on.is_none());
    walks_far_away(&mut game);
    assert!(game.app.world().get_entity(thief).is_ok(), "taken from the police");
    // Loose again: ours to clear away, or they would stand there for ever.
    game.app.world_mut().entity_mut(thief).insert(Owner(US));
    game.run(3.0);
    assert!(game.app.world().get_entity(thief).is_err() && game.street().people.is_empty());
}

#[test]
fn the_dead_do_not_come_back() {
    let mut game = Game::new();
    game.begin("busker");
    let who = game.heard().people[0];
    let looks = game.street().on.as_ref().unwrap().show.set.people[0].seed;
    let known = Known { tale: Tale::Busker, seed: 3, looks, feeling: Feeling::Grudge, wait: 500.0, place: None };
    let other = Known { looks: looks ^ 1, ..known };
    game.app.world_mut().resource_mut::<Street>().memory = Memory { known: vec![known, other] };
    game.app.world_mut().entity_mut(who).insert(Dead { since: 0.0, by: None });
    game.run(0.2);
    assert_eq!(game.heard().news.last().and_then(|n| n.ended), Some("somebody died"));
    let left: Vec<_> = game.street().memory.known.iter().map(|k| k.looks).collect();
    assert_eq!(left, [other.looks]);
}

/// How many frames it takes until something is so, while the threads for work beside the game are free or `busy`.
fn frames(game: &mut Game, busy: bool, so: impl Fn(&Game) -> bool) -> u32 {
    let pool = AsyncComputeTaskPool::get();
    for _ in 0..if busy { pool.thread_num() } else { 0 } {
        pool.spawn(async { std::thread::sleep(Duration::from_millis(300)) }).detach();
    }
    for frame in 1..100 {
        game.app.update();
        if so(game) {
            return frame;
        }
    }
    panic!("it never happens, or only once the computer has time");
}

#[test]
fn the_streets_are_read_at_the_same_moment_however_busy_the_computer_is() {
    let read = |busy: bool| {
        let mut game = Game::new();
        // The same city once more.
        game.app.world_mut().resource_mut::<Town>().set_changed();
        frames(&mut game, busy, |g| g.street().loading.is_none())
    };
    assert_eq!(read(false), read(true));
}

#[test]
fn loading_leaves_a_car_that_is_somebody_elses_now() {
    let mut game = Game::new();
    game.begin("quarrel");
    let cars: Vec<_> = game.street().on.as_ref().unwrap().cars.iter().map(|c| c.life.entity).collect();
    assert_eq!(cars.len(), 2);
    game.app.world_mut().entity_mut(cars[0]).insert(Owner("core"));
    game.send(Restored);
    game.run(0.1);
    assert!(game.app.world().get_entity(cars[0]).is_ok(), "somebody else's car is gone");
    assert!(game.app.world().get_entity(cars[1]).is_err());
}

#[test]
fn after_a_night_at_the_station_it_is_quiet_for_a_while() {
    let mut game = Game::new();
    game.begin("busker");
    assert!(!game.street().on.as_ref().unwrap().show.met);
    game.send(Setback { arrested: true });
    game.run(0.2);
    assert_eq!(game.heard().news.last().and_then(|n| n.ended), Some("called off"));
    // One that nobody met is followed by the next after forty seconds, but not now.
    game.run(80.0);
    assert_eq!(game.heard().news.len(), 2);
}

#[test]
fn a_dead_guest_is_taken_out_of_the_car() {
    let mut game = Game::new();
    game.begin("busker");
    let (me, who) = (game.me, game.heard().people[0]);
    let at = game.app.world().get::<Body>(who).unwrap().at;
    let body = Body { at, half: Vec3::new(0.9, 0.7, 2.2), ..default() };
    let v = Vehicle { seats: [Some(me), Some(who), None, None], shape: 1.0, ..default() };
    let car = game.app.world_mut().spawn((body, v, Pedals::default(), Owner("core"))).id();
    game.app.world_mut().entity_mut(me).insert(Seated { car, seat: 0 });
    game.app.world_mut().entity_mut(who).insert((Seated { car, seat: 1 }, Dead { since: 0.0, by: None }));
    game.run(0.4);
    assert!(game.street().on.is_none());
    assert!(game.app.world().get_entity(who).is_ok() && game.app.world().get::<Seated>(who).is_none(), "rides on for ever");
}

#[test]
fn a_car_that_changes_hands_stops_howling_and_is_left_alone() {
    let mut game = Game::new();
    game.begin("quarrel");
    let cars: Vec<_> = game.street().on.as_ref().unwrap().cars.iter().map(|c| c.life.entity).collect();
    let me = game.me;
    // The player drives one of them, and another system has the other.
    let mut v = game.app.world_mut().get_mut::<Vehicle>(cars[0]).unwrap();
    (v.seats[0], v.horn, v.blinker) = (Some(me), true, 2);
    game.app.world_mut().entity_mut(cars[1]).insert((Owner("core"), Pedals { drive: 0.7, steer: 0.0, handbrake: false }));
    game.run(0.2);
    assert_eq!(game.app.world().get::<Pedals>(cars[1]).map(|p| p.drive), Some(0.7));
    game.send(MissionStarted { id: "m1".into() });
    game.run(0.2);
    let v = game.app.world().get::<Vehicle>(cars[0]).unwrap();
    assert_eq!((v.horn, v.blinker), (false, 0));
    assert!(game.street().cars.is_empty());
}

#[test]
fn what_can_be_done_anywhere_waits_for_every_other_prompt() {
    let mut game = Game::new();
    game.begin("wallet");
    game.app.world_mut().resource_mut::<Street>().on.as_mut().unwrap().show.beat = Beat::Carry;
    game.run(0.2);
    assert!(game.prompt().contains("KEEP THE $45"), "{}", game.prompt());
    // At somebody else's safe one press opens the safe, and nothing else.
    let safe = |mut p: ResMut<Prompt>| p.offer(4, "HOLD E  THE SAFE");
    game.app.add_systems(Update, safe.in_set(Phase::Think));
    game.hold(0.8);
    assert_eq!((game.prompt(), game.heard().paid), ("HOLD E  THE SAFE".to_owned(), 0));
    assert!(game.street().on.is_some());
}

/// How often the use key opened a machine that offers its line after everybody else and opens on the spot, and a counter that does not
/// look whose line is shown.
#[derive(Resource, Default)]
struct Opened(u32, u32);
const MACHINE: &str = "E  CASH MACHINE";

fn machine_and_counter(app: &mut App) {
    let machine = |mut p: ResMut<Prompt>, pressed: Res<Pressed>, mut opened: ResMut<Opened>| {
        p.offer(5, MACHINE);
        opened.0 += u32::from(p.text == MACHINE && pressed.now(Action::Interact));
    };
    let counter = |pressed: Res<Pressed>, mut opened: ResMut<Opened>| opened.1 += u32::from(pressed.now(Action::Interact));
    app.init_resource::<Opened>();
    app.add_systems(Update, (counter.in_set(Phase::Think), machine.after(Phase::Think).before(Phase::Move)));
}
fn opened(game: &Game) -> (u32, u32) {
    let o = game.app.world().resource::<Opened>();
    (o.0, o.1)
}

#[test]
fn giving_it_back_comes_before_the_machine_they_wait_at() {
    for (tale, back) in [("purse", "GIVE THE BAG BACK"), ("wallet", "GIVE THE WALLET BACK")] {
        let mut game = Game::new();
        machine_and_counter(&mut game.app);
        game.begin(tale);
        game.app.world_mut().resource_mut::<Street>().on.as_mut().unwrap().show.beat = Beat::Carry;
        game.run(0.2);
        game.stand_by(0, 2.0);
        assert!(game.prompt().contains(back), "{tale}: {}", game.prompt());
        game.hold(0.2);
        assert_eq!(opened(&game), (0, 0), "{tale}: one press did two things");
        assert_eq!(game.heard().news.last().and_then(|n| n.ended), Some("gave it back"), "{tale}");
        assert!(game.heard().paid > 0 && game.heard().crimes.is_empty());
        // The case is over: the machine has its line and its key again.
        assert_eq!(game.prompt(), MACHINE);
        game.hold(0.2);
        assert_eq!(opened(&game), (1, 1), "{tale}");
    }
}

#[test]
fn away_from_them_the_machine_has_the_key() {
    let mut game = Game::new();
    machine_and_counter(&mut game.app);
    game.begin("wallet");
    game.app.world_mut().resource_mut::<Street>().on.as_mut().unwrap().show.beat = Beat::Carry;
    game.run(0.2);
    assert_eq!(game.prompt(), MACHINE);
    game.hold(0.8);
    // The money can be kept anywhere, but not with the press that opens the machine.
    assert_eq!((opened(&game), game.heard().paid), ((1, 1), 0));
    assert!(game.street().on.is_some());
}
