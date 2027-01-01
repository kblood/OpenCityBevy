//! The plugin among the city's real walls, with a few lines of core and combat.

mod corners;

use super::*;
use crate::layout::What as Kind;
use bevy::ecs::message::Messages;
use bevy::tasks::AsyncComputeTaskPool;
use oc_city::{collide::Obb, export::City};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

const DT: f32 = 0.05;

struct Game {
    app: App,
    me: Entity,
}
#[derive(Resource, Default)]
struct Heard {
    news: Vec<HideoutNews>,
    paid: i64,
    people: usize,
    cars: Vec<Entity>,
    weapons: usize,
    attacks: usize,
    blocks: Vec<String>,
    rumours: usize,
    sounds: Vec<String>,
    said: Vec<String>,
    read: Vec<String>,
    released: Vec<(Entity, &'static str)>,
}

type Movers = (Entity, &'static mut Body, &'static Walk, Has<Seated>);

fn small_core(
    mut commands: Commands,
    mut people: MessageReader<MakePerson>,
    mut cars: MessageReader<MakeCar>,
    mut release: MessageReader<Release>,
    mut get_in: MessageReader<GetIn>,
    mut get_out: MessageReader<GetOut>,
    mut got_in: MessageWriter<GotIn>,
    mut teleport: MessageReader<Teleport>,
    town: Res<Town>,
    mut bodies: Query<Movers>,
    mut driven: Query<(&mut Body, &Pedals), Without<Walk>>,
) {
    let half = Vec3::new(0.3, 0.9, 0.3);
    for m in people.read() {
        let body = Body { at: m.at, yaw: m.yaw, half, ..default() };
        commands.entity(m.entity).insert((body, Person { role: m.role, seed: m.seed }, Owner(m.owner), Act::Move, Walk::default()));
    }
    for m in cars.read() {
        let body = Body { at: m.at, yaw: m.yaw, half: Vec3::new(0.9, 0.7, 2.2), ..default() };
        let v = Vehicle { model: m.model.clone(), keeper: m.keeper, shape: 1.0, ..default() };
        commands.entity(m.entity).insert((body, v, m.motion, Owner(m.owner), Pedals::default()));
    }
    for r in release.read() {
        commands.entity(r.entity).insert(Owner(r.to));
    }
    for m in get_in.read() {
        commands.entity(m.who).insert(Seated { car: m.car, seat: m.seat });
        got_in.write(GotIn { who: m.who, car: m.car, seat: m.seat, pulled_out: None });
    }
    for m in get_out.read() {
        commands.entity(m.who).remove::<Seated>();
    }
    for t in teleport.read() {
        if let Ok((_, mut b, ..)) = bodies.get_mut(t.who) {
            (b.at, b.yaw) = (t.at, t.yaw);
        }
    }
    for (_, mut b, w, seated) in bodies.iter_mut().filter(|b| !b.3) {
        debug_assert!(!seated);
        let q = flat(b.at) + w.way * w.speed * DT;
        let q = town.solids.slide(q, 0.34, b.at.y + 0.35, b.at.y + 1.76).0;
        b.velocity = Vec3::new(w.way.x, 0.0, w.way.y) * w.speed;
        b.at = Vec3::new(q.x, town.solids.ground(q, b.at.y + 0.35, 0.14), q.y);
        b.yaw = w.face.unwrap_or(if w.speed > 0.0 { w.way.x.atan2(w.way.y) } else { b.yaw });
    }
    // Good enough for a car: it turns with its wheels and gets as fast as it is told to.
    for (mut b, p) in &mut driven {
        let ahead = |yaw: f32| Vec3::new(yaw.sin(), 0.0, yaw.cos());
        let speed = b.velocity.dot(ahead(b.yaw));
        let speed = if p.handbrake { 0.0 } else { (speed + p.drive * 6.0 * DT).clamp(-3.0, 20.0) };
        b.yaw += p.steer * speed / 5.5 * DT;
        b.velocity = ahead(b.yaw) * speed;
        let v = b.velocity;
        b.at += v * DT;
    }
}

fn hear(
    mut h: ResMut<Heard>,
    mut news: MessageReader<HideoutNews>,
    mut pay: MessageReader<Pay>,
    mut people: MessageReader<MakePerson>,
    mut cars: MessageReader<MakeCar>,
    mut weapons: MessageReader<GiveWeapon>,
    mut attacks: MessageReader<Attack>,
    mut blocks: MessageReader<Blocks>,
    mut murals: MessageReader<Mural>,
    mut rumours: MessageReader<Rumour>,
    mut sounds: MessageReader<PlaySound>,
    (mut said, mut read, mut released): (MessageReader<Say>, MessageReader<Notice>, MessageReader<Release>),
) {
    h.said.extend(said.read().map(|s| s.text.clone()));
    h.read.extend(read.read().map(|n| n.text.clone()));
    h.released.extend(released.read().map(|r| (r.entity, r.to)));
    h.sounds.extend(sounds.read().map(|s| s.name.clone()));
    h.news.extend(news.read().cloned());
    h.paid += pay.read().map(|p| p.amount).sum::<i64>();
    h.people += people.read().count();
    h.cars.extend(cars.read().map(|c| c.entity));
    h.weapons += weapons.read().count();
    h.attacks += attacks.read().count();
    h.blocks.extend(blocks.read().map(|b| b.key.clone()));
    // The murals of the corners are heard under their keys too, as they were when they were boxes.
    h.blocks.extend(murals.read().map(|m| m.key.clone()));
    h.rumours += rumours.read().count();
}

macro_rules! messages {
    ($app:ident: $($m:ty),*) => { $($app.add_message::<$m>();)* };
}

impl Game {
    /// Among the hideouts, with nobody at the corners of the streets.
    fn new(at: Vec3) -> Game {
        let mut ledger = Ledger { day: 2, ..default() };
        for i in 0..crate::turf::CORNERS.len() {
            ledger.streets.give(i, None);
        }
        Game::made(at, crate::tests::world(), ledger)
    }
    fn made(at: Vec3, solids: Solids, ledger: Ledger) -> Game {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        messages!(app: MakePerson, MakeCar, Release, GetIn, GetOut, Teleport, Pay, GiveWeapon, Attack, Hurt, Notice, Say, PlaySound);
        messages!(app: GotIn, Died, Alarm, Setback, Saving, Restored);
        use Phase::*;
        app.configure_sets(Update, (Input, Think, Move, Contact, React, Show).chain());
        app.init_resource::<Held>().init_resource::<View>().init_resource::<Pressed>().init_resource::<Prompt>();
        app.init_resource::<Blips>().init_resource::<SaveParts>().init_resource::<Heard>().init_resource::<Goal>();
        app.insert_resource(Clock { seconds: 0.0, dt: DT, day: 2, hour: 23.0 });
        let city = City { tiles: Vec::new(), parking: Vec::new(), spawn: [0.0; 3], spawn_yaw: 0.0 };
        app.insert_resource(Town { city: Arc::new(city), solids: Arc::new(solids), folder: "".into() });
        app.add_plugins(HideoutsPlugin);
        app.world_mut().resource_mut::<Gangs>().ledger = ledger;
        app.add_systems(Update, (small_core.in_set(Move), hear.in_set(Show)));
        let tick = |mut p: ResMut<Prompt>, mut c: ResMut<Clock>| {
            *p = Prompt::default();
            c.seconds += f64::from(c.dt);
        };
        app.add_systems(Update, tick.in_set(Input));
        app.add_systems(Update, (|mut p: ResMut<Pressed>| p.just.clear()).after(Show));
        let body = Body { at, half: Vec3::new(0.3, 0.9, 0.3), ..default() };
        let me = app.world_mut().spawn((Player, body, Person { role: Role::Player, seed: 1 }, Act::Move, Walk::default())).id();
        let mut game = Game { app, me };
        game.run(0.1);
        game
    }
    fn run(&mut self, seconds: f32) {
        (0..(seconds / DT).ceil() as i32).for_each(|_| self.app.update());
    }
    fn go(&mut self, at: Vec3) {
        self.app.world_mut().get_mut::<Body>(self.me).unwrap().at = at;
    }
    /// Until the guards of a place are there; the ground is looked at on another thread.
    fn wait(&mut self, i: usize) {
        let start = Instant::now();
        while self.gangs().sites[i].squad.is_none() {
            assert!(start.elapsed() < Duration::from_secs(20), "nobody comes to {}", LAYOUTS[i].id);
            std::thread::sleep(Duration::from_millis(2));
            self.app.update();
        }
        self.run(0.2);
    }
    fn hold(&mut self, action: Action, seconds: f32) {
        let mut p = self.app.world_mut().resource_mut::<Pressed>();
        (p.down, p.just) = (vec![action], vec![action]);
        self.run(seconds);
        self.app.world_mut().resource_mut::<Pressed>().down.clear();
        self.run(DT);
    }
    fn send<M: Message>(&mut self, m: M) {
        self.app.world_mut().resource_mut::<Messages<M>>().write(m);
    }
    fn gangs(&self) -> &Gangs {
        self.app.world().resource()
    }
    fn heard(&self) -> &Heard {
        self.app.world().resource()
    }
    fn news(&self) -> Vec<What> {
        self.heard().news.iter().map(|n| n.what.clone()).collect()
    }
    fn hideout(&self, i: usize) -> &Hideout {
        &self.app.world().resource::<Hideouts>().0[i]
    }
    /// The player puts all of them to sleep, as combat's hold does.
    fn all_asleep(&mut self, i: usize) {
        let who: Vec<Entity> = self.gangs().sites[i].souls.iter().map(|s| s.entity).collect();
        for who in who {
            let by = Some(self.me);
            self.send(Hurt { who, by, amount: 0.0, how: Harm::Fist, at: Vec3::ZERO, push: Vec3::ZERO });
        }
        self.run(DT);
    }
}

fn site(id: &str) -> (usize, &'static Layout) {
    let i = Layout::find(id).unwrap();
    (i, &LAYOUTS[i])
}

#[test]
fn guards_come_with_the_player_and_go_again() {
    let (i, l) = site("lock-ups");
    let mut game = Game::new(l.at + Vec3::X * 180.0);
    game.run(1.0);
    assert_eq!((game.heard().people, game.hideout(i).guards), (0, 4), "nobody is made far away");
    assert!(
        game.heard().blocks.contains(&"hideouts/lock-ups".into())
            && game.heard().blocks.iter().filter(|b| !b.starts_with("hideouts/turf/")).count() == 3 * LAYOUTS.len()
    );
    game.go(l.at + Vec3::X * 100.0);
    game.wait(i);
    assert_eq!((game.heard().people, game.heard().weapons), (4, 4));
    let one = game.gangs().sites[i].souls[0].entity;
    game.go(l.at + Vec3::X * 300.0);
    game.run(0.2);
    assert!(game.app.world().get_entity(one).is_err() && game.gangs().sites[i].souls.is_empty());
    assert!(!game.hideout(i).known && game.app.world().resource::<Blips>().0.is_empty());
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
fn the_guards_come_at_the_same_moment_however_busy_the_computer_is() {
    let (i, l) = site("lock-ups");
    let came = |busy: bool| {
        let mut game = Game::new(l.at + Vec3::X * 300.0);
        game.go(l.at + Vec3::X * 100.0);
        frames(&mut game, busy, |g| g.gangs().sites[i].squad.is_some())
    };
    assert_eq!(came(false), came(true));
}

#[test]
fn a_silent_robbery_from_the_first_step_to_the_reward_and_the_save() {
    let (i, l) = site("lock-ups");
    let mut game = Game::new(l.at + Vec3::Z * 60.0);
    game.wait(i);
    game.all_asleep(i);
    let turn = l.safe_yaw;
    game.go(l.safe + Vec3::new(turn.sin(), 0.0, turn.cos()) * 1.1);
    game.run(0.2);
    assert!(game.hideout(i).inside && game.hideout(i).guards == 0);
    // They stay on the ground, whatever combat does with them.
    let act = game.app.world().get::<Act>(game.gangs().sites[i].souls[0].entity);
    assert_eq!(act, Some(&Act::Limp));
    game.hold(Action::Interact, 1.0);
    assert_eq!(game.heard().paid, 0, "a safe takes longer");
    game.hold(Action::Interact, 3.3);
    let safe = game.heard().paid;
    assert!(safe > 1000, "{safe}");
    let heard = |name: &str| game.heard().sounds.iter().filter(|s| *s == name).count();
    assert!(heard("safe") == 1 && (5..=12).contains(&heard("safe_dial")), "{:?}", game.heard().sounds);
    game.go(l.at + Vec3::Z * 60.0);
    game.run(3.0);
    assert_eq!(game.heard().paid, safe + (safe as f32 * 0.04).round() as i64 * 10, "nobody saw it");
    let news = game.news();
    let at = |w: &What| news.iter().position(|n| n == w).unwrap_or_else(|| panic!("{w:?} in {news:?}"));
    let left = What::Left { unseen: true, cleared: true, looted: true, alive: true };
    assert_eq!(game.gangs().ledger.streets.standing, [-8.0, 0.0, 0.0], "but something is missing");
    assert!(at(&What::Cleared) < at(&What::Entered) && at(&What::Discovered) <= at(&What::Entered));
    assert!(at(&What::Looted { loot: "safe".into(), worth: safe }) < at(&left));
    assert!(game.hideout(i).back_on == Some(5) && game.app.world().resource::<Blips>().0.contains_key("hideouts/lock-ups"));

    game.send(Saving);
    game.run(0.1);
    let before = game.gangs().ledger.clone();
    game.app.world_mut().resource_mut::<Gangs>().ledger = Ledger::default();
    game.send(Restored);
    game.run(0.1);
    assert!(game.gangs().ledger == before && game.gangs().sites[i].souls.len() < 4);
}

#[test]
fn the_takedown_is_shown_beside_what_there_is_to_take() {
    let (i, l) = site("lock-ups");
    let mut game = Game::new(l.at + Vec3::Z * 60.0);
    game.wait(i);
    let guard = game.gangs().sites[i].souls[0].entity;
    let turn = l.safe_yaw;
    game.go(l.safe + Vec3::new(turn.sin(), 0.0, turn.cos()) * 1.1);
    let shown = |game: &mut Game, would: Option<Entity>| {
        game.app.insert_resource(Takedown { would, on: None });
        game.run(DT);
        game.app.world().resource::<Prompt>().line()
    };
    let (safe, both) = ("HOLD E  CRACK THE SAFE", "HOLD E  CRACK THE SAFE · V  TAKE DOWN");
    assert_eq!(shown(&mut game, None), safe);
    assert_eq!(shown(&mut game, Some(guard)), both);
    let me = game.me;
    assert_eq!(shown(&mut game, Some(me)), safe, "only for one of theirs");
    // Whom combat has hold of does not hear the step.
    game.app.insert_resource(Takedown { would: None, on: Some(guard) });
    game.run(DT);
    assert_eq!(game.gangs().sites[i].squad.as_ref().unwrap().grabbed, Some(0));
    // A guest is not asked to, unless he creeps up on them.
    game.send(SetTruce { hideout: l.id.into(), on: true });
    game.run(0.1);
    assert_eq!(shown(&mut game, Some(guard)), safe);
    game.app.world_mut().resource_mut::<Pressed>().down = vec![Action::Crouch];
    assert_eq!(shown(&mut game, Some(guard)), both);
}

#[test]
fn a_mission_keeps_a_place_and_puts_its_own_thing_there() {
    let (i, l) = site("show-home");
    let mut game = Game::new(l.at + Vec3::Z * 70.0);
    game.wait(i);
    let by = String::from("m1");
    game.send(Reserve { by: by.clone(), hideout: String::new(), fresh: false });
    game.run(0.1);
    assert_eq!(game.hideout(i).reserved_by, "m1", "the nearest");
    game.send(Reserve { by: "m2".into(), hideout: "show-home".into(), fresh: true });
    let (key, name) = (String::from("ledger"), String::from("the ledger"));
    game.send(PlaceThing { by: by.clone(), hideout: l.id.into(), key: key.clone(), name, spot: Spot::Shelf(0) });
    game.run(0.1);
    assert_eq!(game.hideout(i).reserved_by, "m1", "taken");
    game.all_asleep(i);
    game.go(l.shelves[0]);
    game.run(0.1);
    assert_eq!(game.app.world().resource::<Prompt>().text, "E  TAKE THE LEDGER");
    game.hold(Action::Interact, 0.1);
    assert!(game.news().contains(&What::ThingTaken { key }) && game.heard().news.iter().any(|n| n.by == "m1"));
    game.send(Unreserve { by });
    game.run(0.1);
    assert_eq!(game.hideout(i).reserved_by, "");
}

#[test]
fn nobody_reaches_through_a_wall() {
    let (i, l) = site("show-home");
    let mut game = Game::new(l.at + Vec3::Z * 70.0);
    game.wait(i);
    game.all_asleep(i);
    // The safe stands against the west wall; this is the lawn behind it.
    game.go(Vec3::new(l.at.x - 8.0, l.at.y, l.safe.z));
    game.hold(Action::Interact, 4.0);
    assert_eq!((game.heard().paid, game.app.world().resource::<Prompt>().rank), (0, 0));
}

#[test]
fn a_guest_is_left_alone_until_he_takes_something() {
    let (i, l) = site("sunray-motel");
    let mut game = Game::new(l.at + Vec3::Z * 60.0);
    game.send(Reserve { by: "m".into(), hideout: l.id.into(), fresh: true });
    game.send(SetTruce { hideout: l.id.into(), on: true });
    game.run(0.1);
    game.wait(i);
    let hut = l.marks.iter().find(|m| m.0 == "transmitter").unwrap().1;
    assert_eq!(game.hideout(i).marks, l.marks);
    // Upright, in the light, before the one at the door.
    for at in [l.at + Vec3::new(1.0, 0.0, -2.0), hut] {
        game.go(at);
        game.run(15.0);
    }
    assert!(!game.news().contains(&What::Seen) && game.app.world().resource::<Noticed>().notice == 0.0, "{:?}", game.news());
    let cash = l.loot.iter().find(|x| x.id == "cash-2").unwrap().at;
    game.go(cash.with_y(l.at.y) + Vec3::Z * 1.0);
    game.hold(Action::Interact, 0.1);
    assert!(game.heard().paid > 0 && !game.gangs().sites[i].truce, "no guest does that");
    game.send(SetTruce { hideout: l.id.into(), on: true });
    game.send(Unreserve { by: "m".into() });
    game.run(0.1);
    game.run(0.1);
    assert!(game.hideout(i).reserved_by.is_empty());
}

#[test]
fn goods_are_heavy_go_into_the_car_and_to_the_buyer() {
    let (i, l) = site("lock-ups");
    let goods = l.loot.iter().find(|x| x.what == Kind::Goods).unwrap();
    let mut game = Game::new(l.at + Vec3::Z * 60.0);
    game.wait(i);
    game.all_asleep(i);
    game.go(goods.at + Vec3::new(1.0, 0.0, 0.0));
    game.hold(Action::Interact, 0.1);
    assert!(game.app.world().get::<Carries>(game.me).is_some_and(|c| c.what == goods.name));
    assert!(game.app.world().resource::<Blips>().0.contains_key("hideouts/buyer"));
    // Core says run; the box says no.
    game.app.world_mut().get_mut::<Walk>(game.me).unwrap().speed = 4.5;
    game.run(DT);
    assert!(game.app.world().get::<Walk>(game.me).unwrap().speed < 2.0);
    let (me, car) = (game.me, game.app.world_mut().spawn((Body::default(), Vehicle::default())).id());
    game.send(GetIn { who: me, car, seat: 0, force: false });
    game.run(0.2);
    assert!(game.gangs().carried.is_none() && game.gangs().stowed.len() == 1);
    let shop = stash::BUYERS[0].1;
    game.app.world_mut().get_mut::<Body>(car).unwrap().at = shop;
    game.app.world_mut().get_mut::<Walk>(me).unwrap().speed = 0.0;
    game.go(shop);
    game.run(0.2);
    assert_eq!(game.heard().paid, goods.worth);
    assert!(!game.app.world().resource::<Blips>().0.contains_key("hideouts/buyer"));
}

/// Every parking place of the city, and which way a car stands there.
fn parked() -> impl Iterator<Item = (Vec2, f32)> {
    include_str!("../../../../assets/economy/parking.txt").lines().filter_map(|line| {
        let n: Vec<f32> = line.split_whitespace().map_while(|n| n.parse().ok()).collect();
        Some((Vec2::new(n.first()? / 100.0, n.get(1)? / 100.0), n.get(2)? / 1000.0))
    })
}

#[test]
fn boxes_go_in_and_out_of_boots_by_hand() {
    let (_, l) = site("lock-ups");
    let mut game = Game::new(l.at + Vec3::Z * 60.0);
    let car = game.app.world_mut().spawn((Body::default(), Vehicle::default())).id();
    let shown = |game: &Game| game.app.world().resource::<Boxes>().clone();
    game.send(Haul::New { car: None, name: "toolbox".into(), worth: 60 });
    game.run(0.1);
    assert!(shown(&game).carried == Some(("toolbox".into(), 60)) && game.app.world().get::<Carries>(game.me).is_some());
    game.send(Haul::Into(car));
    game.run(0.1);
    assert!(shown(&game).carried.is_none() && game.app.world().get::<Carries>(game.me).is_none());
    assert_eq!(shown(&game).stowed, [(car, "toolbox".to_string(), 60)]);
    game.send(Haul::New { car: Some(car), name: "never heard of".into(), worth: 5 });
    game.send(Haul::OutOf(car));
    game.run(0.1);
    assert_eq!(shown(&game).carried, Some(("box of goods".into(), 5)), "the last one in comes out first");
    game.send(Haul::OutOf(car));
    game.run(0.1);
    assert_eq!(shown(&game).stowed.len(), 1, "both hands are full");
}

#[test]
fn the_car_with_help_gets_round_every_corner_of_its_way() {
    // With a car on every parking place: the economy fills some of them.
    let mut world = crate::tests::world();
    world.add(
        parked().map(|(at, yaw)| Obb::new(Vec3::new(at.x, 0.75, at.y), Vec3::new(1.9, 1.5, 4.7), yaw, 0.0, oc_city::collide::Kind::Solid)),
    );
    for l in LAYOUTS.iter().filter(|l| !l.drive.is_empty()) {
        for (start, yaw, leg) in street::starts(&l.drive) {
            // A car with a slow foot and a wide turn: 5.5 m.
            let (mut at, mut yaw, mut leg, mut speed) = (start, yaw, leg, 0.0f32);
            let mut seconds = 0.0;
            while leg < l.drive.len() - 1 || at.distance(l.drive[l.drive.len() - 1]) >= 3.0 {
                let (turn, may) = street::keep_to(&l.drive, &mut leg, at, yaw);
                speed += (may - speed).clamp(-5.0 * DT, 3.0 * DT);
                yaw += (turn * 1.6).clamp(-1.0, 1.0) * speed / 5.5 * DT;
                let way = Vec2::new(yaw.sin(), yaw.cos());
                at += way * speed * DT;
                let hit = world.rect_contact(at, way, Vec2::new(0.95, 2.35), 0.6, 2.0);
                assert!(hit.is_none(), "{} from {start}: hits something at {at}, {yaw:.2}, {speed:.1} m/s", l.id);
                seconds += DT;
                assert!(seconds < 40.0, "{} from {start}: still at {at}, leg {leg}", l.id);
            }
        }
    }
}

#[test]
fn help_sets_out_elsewhere_when_a_car_stands_where_it_begins() {
    for l in LAYOUTS.iter().filter(|l| !l.drive.is_empty()) {
        let all = street::starts(&l.drive);
        assert!(all.len() >= 3 && all.last().unwrap().0 == l.drive[0], "{}: {all:?}", l.id);
        assert!(all.iter().all(|s| s.0.distance(*l.drive.last().unwrap()) > 25.0), "{}: {all:?}", l.id);
    }
    let (i, l) = site("lock-ups");
    let mut game = Game::new(l.at + Vec3::new(60.0, 0.0, 60.0));
    game.app.world_mut().resource_mut::<View>().forward = Vec3::Z;
    game.app.world_mut().resource_mut::<View>().eye = l.at + Vec3::new(60.0, 2.0, 60.0);
    game.wait(i);
    let start = street::starts(&l.drive)[0].0;
    game.app.world_mut().spawn((Body { at: Vec3::new(start.x, 0.0, start.y), ..Body::default() }, Vehicle::default()));
    game.send(SetAlarm { hideout: l.id.into(), on: true });
    game.run(27.0);
    assert_eq!((game.heard().cars.len(), game.heard().people), (1, 7));
}

#[test]
fn cars_parked_at_the_kerb_do_not_keep_help_at_home() {
    let parked: Vec<Vec2> = parked().map(|p| p.0).collect();
    assert!(parked.len() > 100);
    for l in LAYOUTS.iter().filter(|l| !l.drive.is_empty()) {
        for (at, yaw, _) in street::starts(&l.drive) {
            assert!(parked.iter().all(|p| street::leaves_room(at, yaw, *p)), "{}: no room at {at}", l.id);
        }
    }
    // One in the lane does, whichever way the lane goes.
    let (spot, east) = (Vec2::new(10.0, 20.0), std::f32::consts::FRAC_PI_2);
    assert!(!street::leaves_room(spot, 0.0, spot + Vec2::new(0.0, 6.0)) && street::leaves_room(spot, 0.0, spot + Vec2::new(2.9, 0.0)));
    assert!(!street::leaves_room(spot, east, spot + Vec2::new(-6.0, 0.0)) && street::leaves_room(spot, east, spot + Vec2::new(0.0, 2.9)));
}

#[test]
fn a_queue_that_creeps_on_does_not_hold_help_for_long() {
    // Three seconds still, one at walking pace, over and over, 80 m away.
    let out = |speed: &dyn Fn(f32) -> f32, to_go: f32| {
        let (mut long, mut t) = (0.0, 0.0);
        while t < 40.0 {
            let (so_far, enough) = street::waits(long, speed(t), to_go, DT);
            if enough {
                return Some(t);
            }
            (long, t) = (so_far, t + DT);
        }
        None
    };
    let queue = |t: f32| if t % 4.0 < 3.0 { 0.0 } else { 2.5 };
    assert!(out(&queue, 80.0).is_some_and(|t| t < 20.0), "{:?}", out(&queue, 80.0));
    assert!(out(&|_| 1.5, 80.0).is_some_and(|t| t < 10.0));
    // A car that rolls is not held up, and near the place it may roll slowly.
    assert_eq!((out(&|_| 6.0, 80.0), out(&|_| 1.5, 10.0)), (None, None));
    assert!(out(&|_| 0.0, 10.0).is_some_and(|t| t < 3.0));
}

#[test]
fn an_alarm_brings_one_car_with_three_people_and_no_more() {
    let (i, l) = site("lock-ups");
    // Out of the way of the car, in no guard's sight.
    let mut game = Game::new(l.at + Vec3::new(60.0, 0.0, 60.0));
    game.app.world_mut().resource_mut::<View>().forward = Vec3::Z;
    game.app.world_mut().resource_mut::<View>().eye = l.at + Vec3::new(60.0, 2.0, 60.0);
    game.wait(i);
    for _ in 0..3 {
        game.send(SetAlarm { hideout: l.id.into(), on: true });
        game.run(27.0);
    }
    assert_eq!((game.heard().cars.len(), game.heard().people, game.gangs().sites[i].souls.len()), (1, 7, 7));
    let squad = game.gangs().sites[i].squad.as_ref().unwrap();
    assert!(squad.guards.iter().all(Guard::up), "all are out of the car");
    let car = game.app.world().get::<Body>(game.heard().cars[0]).unwrap().at;
    assert!(flat(car).distance(*l.drive.last().unwrap()) < 6.0, "{car}");
    assert_eq!(game.hideout(i).of, 7);
    // It howls once, and only as long as the alarm runs.
    let mut hums = game.app.world_mut().query::<(&Hum, &Body)>();
    let found: Vec<Vec3> = hums.iter(game.app.world()).map(|(_, b)| b.at).collect();
    assert!(found.len() == 1 && l.holds(found[0], 0.0), "{found:?}");
    game.send(SetAlarm { hideout: l.id.into(), on: false });
    game.run(0.2);
    assert_eq!(hums.iter(game.app.world()).count(), 0);
}

#[test]
fn a_new_day_brings_a_rumour_and_somebody_who_remembers() {
    let mut game = Game::new(Vec3::new(400.0, 0.0, -600.0));
    game.app.world_mut().resource_mut::<View>().forward = Vec3::Z;
    game.app.world_mut().resource_mut::<View>().eye = Vec3::new(400.0, 1.6, -600.0);
    game.app.world_mut().resource_mut::<Gangs>().mornings = vec![Morning::Rumour(2), Morning::Hunt(1)];
    game.app.world_mut().resource_mut::<Goal>().text = "BUSY".into();
    game.run(0.5);
    assert_eq!((game.heard().rumours, game.heard().people), (0, 0), "not during a mission");
    game.app.world_mut().resource_mut::<Goal>().text.clear();
    game.run(2.0);
    assert!(game.heard().rumours == 1 && game.hideout(2).known);
    assert_eq!(game.heard().people, 2);
    game.run(25.0);
    assert!(game.heard().attacks > 0, "they found the player");
    game.go(Vec3::new(-400.0, 0.0, -600.0));
    game.run(0.2);
    assert!(game.gangs().hunt.is_none());
}

#[test]
fn whoever_wakes_up_while_dragged_leaves_the_hands_free() {
    let (i, l) = site("lock-ups");
    for wakes in [true, false] {
        let mut game = Game::new(l.at + Vec3::Z * 60.0);
        game.wait(i);
        game.all_asleep(i);
        let me = game.me;
        let who = game.gangs().sites[i].souls[0].entity;
        // Only the dragging itself is of interest here, not where one can reach whom.
        game.app.world_mut().resource_mut::<Gangs>().dragged = Some(who);
        game.app.world_mut().entity_mut(who).insert(Dragged);
        game.app.world_mut().entity_mut(me).insert(Carries { what: "somebody" });
        let at = game.app.world().get::<Body>(who).unwrap().at;
        game.go(at + Vec3::X * 0.5);
        game.app.world_mut().resource_mut::<Pressed>().down = vec![Action::Interact];
        game.run(0.3);
        assert!(game.gangs().dragged == Some(who) && game.app.world().get::<Carries>(me).is_some());
        if wakes {
            game.app.world_mut().resource_mut::<Gangs>().sites[i].squad.as_mut().unwrap().guards[0].down = None;
        } else {
            game.go(l.at + Vec3::Z * 60.0);
        }
        game.run(0.1);
        let world = game.app.world();
        assert!(game.gangs().dragged.is_none(), "woken: {wakes}");
        assert!(world.get::<Carries>(me).is_none() && world.get::<Dragged>(who).is_none(), "woken: {wakes}");
    }
}

#[test]
fn a_hideout_where_only_the_guards_were_beaten_is_manned_again() {
    let (i, l) = site("lock-ups");
    let mut game = Game::new(l.at + Vec3::Z * 60.0);
    game.wait(i);
    game.all_asleep(i);
    game.go(l.safe + Vec3::new(l.safe_yaw.sin(), 0.0, l.safe_yaw.cos()) * 1.1);
    game.run(0.2);
    game.go(l.at + Vec3::Z * 60.0);
    game.run(3.0);
    assert!(game.news().contains(&What::Left { unseen: true, cleared: true, looted: false, alive: true }), "{:?}", game.news());
    let mut ledger = game.gangs().ledger.clone();
    assert_eq!((ledger.of(l.id).posts(l).len(), ledger.of(l.id).back_on), (0, Some(3)));
    ledger.mornings(&LAYOUTS, 3, |_| false, &mut crate::dice::Dice(1));
    assert_eq!(ledger.of(l.id).posts(l).len(), 4);
}

#[test]
fn nobody_leaves_the_station_with_stolen_goods_in_their_arms() {
    let (i, l) = site("lock-ups");
    let goods = l.loot.iter().find(|x| x.what == Kind::Goods).unwrap();
    let mut game = Game::new(l.at + Vec3::Z * 60.0);
    game.wait(i);
    game.all_asleep(i);
    game.go(goods.at + Vec3::new(1.0, 0.0, 0.0));
    game.hold(Action::Interact, 0.1);
    assert!(game.app.world().get::<Carries>(game.me).is_some());
    game.go(l.at + Vec3::Z * 200.0);
    game.send(Setback { arrested: true });
    game.run(0.2);
    assert!(game.gangs().carried.is_none() && game.app.world().get::<Carries>(game.me).is_none());
}

#[test]
fn up_and_down_by_lift_and_the_whole_tower_is_one_place() {
    let (i, l) = site("sawgrass-tower");
    let [(_, lobby, _), (_, hall, yaw)] = l.lifts[0].ends;
    let mut game = Game::new(lobby + Vec3::X * 0.4);
    game.wait(i);
    game.send(SetTruce { hideout: l.id.into(), on: true });
    game.run(0.2);
    assert!(game.app.world().resource::<Prompt>().text.contains("LIFT TO THE 30TH FLOOR"));
    game.hold(Action::Interact, 0.1);
    let body = *game.app.world().get::<Body>(game.me).unwrap();
    assert!(body.at.distance(hall) < 0.5 && (body.yaw - yaw).abs() < 0.01, "{:?}", body.at);
    assert!(game.hideout(i).inside && game.heard().sounds.contains(&"door".into()));
    game.hold(Action::Interact, 0.1);
    assert!(game.app.world().get::<Body>(game.me).unwrap().at.distance(lobby) < 0.5);
    // Who comes to help steps out up there, and the horn in the lobby is heard down here.
    let who = game.gangs().sites[i].souls[0].entity;
    game.app.world_mut().resource_mut::<Gangs>().sites[i].squad.as_mut().unwrap().guards[0].steps_out = Some((hall, yaw));
    game.run(0.1);
    assert!(game.app.world().get::<Body>(who).unwrap().at.distance(hall) < 1.0);
    assert!(l.horns.iter().any(|h| h.distance(lobby) < 6.0) && l.horns.iter().any(|h| h.distance(hall) < 12.0));
    // The front of the lobby is for everybody, but only the street ends the visit.
    game.go(l.marks[0].1);
    game.run(3.0);
    assert!(!game.hideout(i).inside && !game.news().iter().any(|n| matches!(n, What::Left { .. })));
    game.go(l.ways[0].1 - Vec3::Z * 9.0);
    game.run(3.0);
    assert!(game.news().iter().any(|n| matches!(n, What::Left { unseen: true, .. })), "{:?}", game.news());
}

#[test]
fn both_places_of_the_story_take_reservations_things_and_alarms() {
    for (id, room) in [("sunray-motel", "transmitter"), ("sawgrass-tower", "office")] {
        let (i, l) = site(id);
        let mut game = Game::new(l.ways[0].1 - Vec3::Z * 12.0);
        game.wait(i);
        let by = String::from("m1");
        game.send(Reserve { by: by.clone(), hideout: id.into(), fresh: true });
        game.run(0.1);
        assert_eq!(game.hideout(i).reserved_by, "m1", "{id}");
        game.wait(i);
        let there = l.marks.iter().find(|m| m.0 == room).unwrap().1;
        for (key, spot) in [("ledger", Spot::Heart), ("pen", Spot::At(there))] {
            game.send(PlaceThing { by: by.clone(), hideout: id.into(), key: key.into(), name: key.into(), spot });
        }
        game.send(SetAlarm { hideout: id.into(), on: true });
        game.run(0.2);
        assert!(game.hideout(i).mood >= Mood::Searching && game.gangs().sites[i].klaxons.len() == l.horns.len(), "{id}");
        game.send(SetAlarm { hideout: id.into(), on: false });
        game.run(0.2);
        assert!(game.hideout(i).mood == Mood::Calm && game.gangs().sites[i].klaxons.is_empty(), "{id}");
        game.all_asleep(i);
        for (key, at) in [("ledger", l.heart), ("pen", there)] {
            let thing = game.gangs().sites[i].things.iter().find(|t| t.key == key).unwrap().at;
            assert!(thing.distance(at) < 1.0, "{id}: {key} at {}", thing - l.at);
            game.go(thing);
            game.run(0.1);
            game.hold(Action::Interact, 0.1);
            assert!(game.news().contains(&What::ThingTaken { key: key.into() }), "{id}: {key}");
        }
        // Peace after a fight: who lies there raises no new alarm, and a mission's thing is no theft.
        game.send(SetTruce { hideout: id.into(), on: true });
        game.run(0.1);
        let site = &game.gangs().sites[i];
        assert!(site.truce && site.squad.as_ref().unwrap().guards.iter().all(|g| g.down.is_some_and(|d| d.found)), "{id}");
        game.send(PlaceThing { by: by.clone(), hideout: id.into(), key: "book".into(), name: "book".into(), spot: Spot::Heart });
        game.go(l.heart);
        game.run(0.1);
        game.hold(Action::Interact, 0.1);
        assert!(game.news().contains(&What::ThingTaken { key: "book".into() }) && game.gangs().sites[i].truce, "{id}");
        game.send(Unreserve { by });
        game.run(0.1);
        assert!(game.hideout(i).reserved_by.is_empty(), "{id}");
    }
}

#[test]
fn loading_releases_a_hideout_and_removes_the_old_missions_object() {
    let (i, l) = site("sawgrass-tower");
    let mut game = Game::new(l.at + Vec3::X * 300.0);
    let reserve = |by: &str| Reserve { by: by.into(), hideout: l.id.into(), fresh: false };
    game.send(reserve("the-ledger"));
    game.run(DT);
    game.send(PlaceThing {
        by: "the-ledger".into(),
        hideout: l.id.into(),
        key: "thing".into(),
        name: "the Ledger".into(),
        spot: Spot::Heart,
    });
    game.run(DT);
    assert_eq!(game.gangs().sites[i].things.len(), 1);

    game.send(Restored);
    game.run(DT);
    assert!(game.gangs().sites[i].things.is_empty());
    assert!(game.hideout(i).reserved_by.is_empty());
    game.send(reserve("fine-print"));
    game.run(DT);
    assert_eq!(game.hideout(i).reserved_by, "fine-print");
}

#[test]
fn a_place_of_his_own_is_no_enemy_on_the_map_or_in_their_eyes() {
    let (i, l) = site("sawgrass-tower");
    let dot = |game: &Game| game.app.world().resource::<Blips>().0.contains_key("hideouts/sawgrass-tower");
    let truce = |on: bool| SetTruce { hideout: l.id.into(), on };
    let mut game = Game::new(l.pads[0].0);
    game.wait(i);
    assert!(game.hideout(i).known && dot(&game), "a stranger's place is marked");
    game.send(truce(true));
    game.run(0.1);
    assert!(!dot(&game), "his own is not");
    // Right before each of them, armed or not.
    game.app.world_mut().resource_mut::<Held>().weapon = "pistol".into();
    let seen = |game: &Game| game.news().iter().filter(|n| matches!(n, What::Seen | What::Alarm)).count();
    let before = (seen(&game), game.heard().attacks);
    for k in 0..game.gangs().sites[i].souls.len() {
        let g = &game.gangs().sites[i].squad.as_ref().unwrap().guards[k];
        game.go(g.at + Vec3::new(g.yaw.sin(), 0.0, g.yaw.cos()) * 1.2);
        game.run(3.0);
    }
    assert_eq!((seen(&game), game.heard().attacks), before);
    assert!(game.hideout(i).mood == Mood::Calm && game.app.world().resource::<Noticed>().notice == 0.0);
    // A mission there may make them enemies; when it is over the place is his again.
    let by = String::from("m");
    game.send(Reserve { by: by.clone(), hideout: l.id.into(), fresh: false });
    game.run(0.1);
    game.send(truce(false));
    game.run(0.1);
    assert!(game.hideout(i).reserved_by == by && dot(&game));
    game.send(Unreserve { by });
    game.run(0.1);
    assert!(game.gangs().sites[i].truce && !dot(&game));
    // Whoever strikes them has enemies again, until he is told to be a guest once more.
    let (who, by) = (game.gangs().sites[i].souls[0].entity, Some(game.me));
    game.send(Hurt { who, by, amount: 5.0, how: Harm::Fist, at: Vec3::ZERO, push: Vec3::ZERO });
    game.run(0.1);
    assert!(!game.gangs().sites[i].truce && dot(&game));
    // A guest of a mission is one only as long as it lasts.
    game.send(Reserve { by: "n".into(), hideout: l.id.into(), fresh: false });
    game.run(0.1);
    game.send(truce(true));
    game.run(0.1);
    assert!(!dot(&game));
    game.send(Unreserve { by: "n".into() });
    game.run(0.1);
    assert!(!game.gangs().sites[i].truce && dot(&game));
}

#[test]
fn the_cash_of_a_hideout_is_taken_only_by_whoever_has_read_of_it() {
    for shown in [false, true] {
        let (i, l) = site("sunray-motel");
        let mut game = Game::new(l.at + Vec3::Z * 60.0);
        game.wait(i);
        game.all_asleep(i);
        let cash = l.loot.iter().find(|x| x.id == "cash-2").unwrap().at;
        game.go(cash.with_y(l.at.y) + Vec3::Z * 1.0);
        game.run(DT);
        let own = game.app.world().resource::<Prompt>().text.clone();
        assert!(own.starts_with("E  "), "{own}");
        let line = if shown { own } else { "E  STOP CALL".to_string() };
        let read = move |mut p: ResMut<Prompt>| p.was = Some([line.clone(), String::new()]);
        game.app.add_systems(Update, read.after(Phase::Input).before(Phase::Think));
        game.hold(Action::Interact, 0.1);
        assert_eq!(game.heard().paid > 0, shown);
    }
}

#[test]
fn clearing_a_hideout_takes_its_group_out_of_sight_and_the_news_follows_from_it() {
    let (i, l) = site("lock-ups");
    let mut game = Game::new(l.at + Vec3::Z * 60.0);
    game.wait(i);
    let gone: Vec<Entity> = game.gangs().sites[i].souls.iter().map(|s| s.entity).collect();
    assert_eq!(gone.len(), 4, "the group is there before it is cleared");
    game.send(ClearHideout { hideout: "lock-ups".into() });
    game.run(0.2);
    assert!(gone.iter().all(|e| game.app.world().get_entity(*e).is_err()), "nobody of the group is alive");
    assert!(game.gangs().sites[i].souls.is_empty() && game.hideout(i).guards == 0);
    assert_eq!(game.gangs().ledger.places["lock-ups"].empty.len(), l.guards.len(), "its posts stay empty");
    assert_eq!(game.news().iter().filter(|w| **w == What::Cleared).count(), 1, "{:?}", game.news());
}
