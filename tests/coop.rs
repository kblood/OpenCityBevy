//! Two whole games in one process, in the real city, joined by a wire in memory: they meet, walk, drive, take over each other's car,
//! go far apart and meet again. No window and no sound. Needs the city: `node tools/fetch-assets.mjs`.

use bevy::{
    input::{ButtonState, keyboard::KeyboardInput},
    prelude::*,
    tasks::{AsyncComputeTaskPool, block_on},
    time::TimeUpdateStrategy,
};
use oc_contract::*;
use oc_economy::plugin::Parked;
use oc_hud::wants::{AtTitle, PageNow};
use oc_net::{
    mirrors::Known,
    protocol::{Kept, NetId, Word},
    puppets::FriendName,
    seam::{Friends, HeardWord, Numbered, SendWord, Side},
    wire::{MemoryHub, WireSettings},
};
use oc_police::wants::{PlayerHeld, Unseen};
use oc_theft::wants::Guarded;
use oc_traffic::plugin::Traffic;
use opencity_bevy::{
    doors::{Entering, Leaving},
    game::{Game, Loader},
    net::NetAsk,
    sim::Knocked,
    start,
};
use std::{path::Path, time::Duration};

/// What the game has told its player, for the message of a step that never came.
#[derive(Resource, Default)]
struct Told(Vec<String>);

fn note(mut told: ResMut<Told>, mut notices: MessageReader<Notice>) {
    told.0.extend(notices.read().map(|n| n.text.clone()));
}

/// The requests and answers about cars as one game saw them, with the frame: the last so many, for the message of a failure.
#[derive(Resource, Default)]
struct Log {
    frame: u32,
    lines: std::collections::VecDeque<String>,
    entering: String,
    /// One car to follow, and how it was last seen.
    watched: Option<Entity>,
    car: String,
}

impl Log {
    fn add(&mut self, line: String) {
        if self.lines.len() == 300 {
            self.lines.pop_front();
        }
        self.lines.push_back(format!("{:>6} {line}", self.frame));
    }
}

fn log(
    mut log: ResMut<Log>,
    (mut get_in, mut get_out, mut got_in): (MessageReader<GetIn>, MessageReader<GetOut>, MessageReader<GotIn>),
    (mut sent, mut heard, mut notices): (MessageReader<SendWord>, MessageReader<HeardWord>, MessageReader<Notice>),
    mut teleports: MessageReader<Teleport>,
    me: Query<(Entity, Option<&Entering>, Option<&Seated>), With<Player>>,
    cars: Query<(&Body, &Owner, Option<&Numbered>, &Vehicle)>,
    (kept, known): (Query<(&NetId, &Kept)>, Res<Known>),
) {
    log.frame += 1;
    if let Some(car) = log.watched {
        let id = known.id(car);
        let keeper: Vec<u8> = kept.iter().filter(|k| Some(*k.0) == id).map(|k| k.1.0).collect();
        let now = cars.get(car).map_or_else(
            |_| format!("gone; id {id:?} kept by {keeper:?}"),
            |(b, o, n, v)| {
                format!(
                    "owner {} id {id:?} numbered {:?} kept by {keeper:?} {:?} seats {:?} at {:.0}",
                    o.0,
                    n.map(|n| n.0),
                    v.keeper,
                    v.seats,
                    b.at
                )
            },
        );
        if now != log.car {
            log.add(format!("watched {car:?}: {now}"));
            log.car = now;
        }
    }
    for g in get_in.read() {
        log.add(format!("asked {g:?}"));
    }
    for g in get_out.read() {
        log.add(format!("asked {g:?}"));
    }
    for g in got_in.read() {
        log.add(format!("done {g:?}"));
    }
    let of_cars =
        |w: &Word| matches!(w, Word::Want { .. } | Word::Yours { .. } | Word::Refused { .. } | Word::GetIn { .. } | Word::GetOut { .. });
    for w in sent.read().filter(|w| of_cars(&w.what)) {
        log.add(format!("sent to {:?} {:?}", w.to, w.what));
    }
    for w in heard.read().filter(|w| of_cars(&w.what)) {
        log.add(format!("heard from {} {:?}", w.from, w.what));
    }
    for n in notices.read() {
        log.add(format!("told '{}'", n.text));
    }
    for (who, entering, seated) in &me {
        for t in teleports.read().filter(|t| t.who == who) {
            log.add(format!("moved to {:.2}", t.at));
        }
        // Without its timers, which change every frame.
        let now = entering.map_or_else(String::new, |e| format!("{:?}", (e.car, e.walks(), e.at_lock(), e.door())));
        let now = format!("{now} seat {:?}", seated.map(|s| (s.car, s.seat)));
        if now != log.entering {
            log.add(format!("entering (car, walking, at lock, door) {now}"));
            log.entering = now;
        }
    }
}

/// What stands round `centre` in one game, and how its own player is.
fn scene(c: &mut City, name: &str, centre: Vec3) {
    let me = c.me;
    let world = c.app.world_mut();
    let body = world.get::<Body>(me).copied();
    println!(
        "== {name}: me {me:?} at {:?} v {:?} act {:?} seat {:?}\n   entering {:?}\n   leaving {:?}\n   knocked {:?} dead {} held {:?} stars {:?} prompt '{}'",
        body.map(|b| b.at),
        body.map(|b| b.velocity),
        world.get::<Act>(me),
        world.get::<Seated>(me).map(|s| (s.car, s.seat)),
        world.get::<Entering>(me),
        world.get::<Leaving>(me),
        world.get::<Knocked>(me).map(|k| (k.down, k.limp)),
        world.get::<Dead>(me).is_some(),
        world.get_resource::<PlayerHeld>().map(|h| (h.by, h.hands_up)),
        world.get_resource::<Wanted>().map(|w| w.stars),
        world.resource::<Prompt>().line(),
    );
    let mut cars = world.query::<(Entity, &Vehicle, &Body, &Owner, Option<&Motion>, Option<&Numbered>, Option<&Guarded>)>();
    let mut near: Vec<String> = Vec::new();
    for (e, v, b, o, m, n, g) in cars.iter(world) {
        if b.at.distance(centre) > 12.0 {
            continue;
        }
        let seats: Vec<String> = v
            .seats
            .iter()
            .map(|s| {
                s.map_or("-".into(), |who| {
                    format!(
                        "{who:?} {:?} {:?} of {:?}",
                        world.get::<Person>(who).map(|p| p.role),
                        world.get::<FriendName>(who).map(|f| f.name.clone()),
                        world.get::<Owner>(who).map(|o| o.0)
                    )
                })
            })
            .collect();
        near.push(format!(
            "  {e:?} {:?} {} {:?} off {:.1} at {:.1} v {:.1} yaw {:.2} {} {m:?} {:?} lock {:?} shape {:.2} seats {seats:?}",
            n.map(|n| n.0),
            v.model,
            v.keeper,
            b.at.distance(centre),
            b.at,
            b.velocity,
            b.yaw,
            o.0,
            (b.half.x, b.half.z),
            g.map(|g| (g.0.grade, g.0.locked)),
            v.shape,
        ));
    }
    near.sort();
    println!("{}", near.join("\n"));
    let log = world.resource::<Log>();
    println!("  frame {} now; requests and answers:", log.frame);
    log.lines.iter().for_each(|l| println!("  {l}"));
}

/// Prints both games and gives up.
fn fail(g: &mut [City; 2], what: &str) -> ! {
    let ben = g[1].here();
    let seen = g[0].of(&g[1], g[1].me).map_or(ben, |e| g[0].at(e));
    scene(&mut g[0], "host (Ann), round where she sees Ben", seen);
    scene(&mut g[1], "guest (Ben)", ben);
    let told = |c: &City| c.app.world().resource::<Told>().0.clone();
    panic!("never: {what}; host at {}, told {:?}; guest at {}, told {:?}", g[0].here(), told(&g[0]), g[1].here(), told(&g[1]));
}

struct City {
    app: App,
    me: Entity,
}

impl City {
    fn new(assets: &Path, hub: &MemoryHub) -> Self {
        let mut app = App::new();
        start::add_bare(&mut app, assets, 3);
        start::add_game(&mut app, assets, true, true);
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(1.0 / 30.0)))
            .insert_resource(WireSettings { memory: Some(hub.clone()), ..default() })
            .add_systems(Startup, |mut loader: ResMut<Loader>| loader.wait())
            .init_resource::<Told>()
            .init_resource::<Log>()
            .add_systems(Last, (note, log));
        app.finish();
        app.cleanup();
        let ready = (0..60).any(|_| {
            frame(&mut app);
            app.world().get_resource::<Game>().is_some_and(|g| g.ready)
        });
        assert!(ready, "the city never came");
        let me = app.world().resource::<Game>().me;
        Self { app, me }
    }
    fn at(&self, e: Entity) -> Vec3 {
        self.app.world().get::<Body>(e).map_or(Vec3::INFINITY, |b| b.at)
    }
    fn here(&self) -> Vec3 {
        self.at(self.me)
    }
    fn side(&self) -> Side {
        *self.app.world().resource::<Side>()
    }
    /// What stands here for what the other game calls `theirs`.
    fn of(&self, other: &City, theirs: Entity) -> Option<Entity> {
        let id = other.app.world().get::<Numbered>(theirs)?.0;
        self.app.world().resource::<Known>().entity(id).filter(|&e| self.app.world().get::<Body>(e).is_some())
    }
    fn seat(&self) -> Option<Entity> {
        self.app.world().get::<Seated>(self.me).map(|s| s.car)
    }
    fn teleport(&mut self, at: Vec3, yaw: f32) {
        let who = self.me;
        self.app.world_mut().write_message(Teleport { who, at, yaw });
    }
    /// Beside the driver's door.
    fn beside(&mut self, car: Entity) {
        let body = *self.app.world().get::<Body>(car).unwrap();
        self.teleport(body.at + Vec3::new(body.yaw.cos(), 0.0, -body.yaw.sin()) * (body.half.x + 0.6), body.yaw);
    }
    fn get_in(&mut self, car: Entity) {
        let who = self.me;
        self.app.world_mut().write_message(GetIn { who, car, seat: 0, force: true });
    }
    fn get_out(&mut self) {
        let who = self.me;
        self.app.world_mut().write_message(GetOut { who, dive: false });
    }
    fn key(&mut self, key_code: KeyCode, state: ButtonState) {
        let logical_key = bevy::input::keyboard::Key::Unidentified(bevy::input::keyboard::NativeKey::Unidentified);
        let window = Entity::PLACEHOLDER;
        self.app.world_mut().write_message(KeyboardInput { key_code, logical_key, state, text: None, repeat: false, window });
    }
    /// The cars of this game's own traffic within 200 m of its player.
    fn traffic(&mut self) -> usize {
        let here = self.here();
        let world = self.app.world_mut();
        let mut q = world.query_filtered::<(&Body, &Owner), With<Vehicle>>();
        q.iter(world).filter(|(b, o)| o.0 == "traffic" && b.at.distance(here) < 200.0).count()
    }
}

/// Presses a key in one game and lets it go, with both games going on.
fn tap(g: &mut [City; 2], who: usize, key: KeyCode) {
    for state in [ButtonState::Pressed, ButtonState::Released] {
        g[who].key(key, state);
        run(g, 0.2);
    }
}

/// One frame, and whatever it gave another thread to work out.
fn frame(app: &mut App) {
    app.update();
    block_on(AsyncComputeTaskPool::get().spawn(async {}));
}

fn run(g: &mut [City; 2], seconds: f32) {
    for _ in 0..(seconds * 30.0) as usize {
        g.iter_mut().for_each(|c| frame(&mut c.app));
    }
}

fn until(g: &mut [City; 2], what: &str, done: impl Fn(&[City; 2]) -> bool) {
    for _ in 0..600 {
        if done(g) {
            return;
        }
        run(g, 1.0 / 30.0);
    }
    fail(g, what);
}

/// Makes the place round the scene's car sure: every other vehicle within `radius` of it goes, with whoever of the city's sits in
/// it. `keep` is the car as each game knows it. Where the street's parked cars stand is not what this test is about: one against a
/// door and the game rightly answers that there is no room.
fn clear(g: &mut [City; 2], keep: [Entity; 2], radius: f32) {
    let at = g[0].at(keep[0]);
    for (city, keep) in g.iter_mut().zip(keep) {
        let world = city.app.world_mut();
        let others: Vec<(Entity, Vec<Entity>)> = world
            .query::<(Entity, &Vehicle, &Body, &Owner)>()
            .iter(world)
            .filter(|(e, _, b, o)| *e != keep && o.0 != "net" && b.at.distance(at) < radius)
            .map(|(e, v, ..)| (e, v.seats.iter().flatten().copied().collect()))
            .collect();
        for (car, inside) in others {
            if inside.iter().all(|&who| world.get::<Player>(who).is_none()) {
                inside.into_iter().chain([car]).for_each(|e| _ = world.try_despawn(e));
            }
        }
    }
    run(g, 1.0);
}

/// Parks a car of the host's, `ahead` and to the `left` of the car `beside` as the host has it, the same way round, and waits until
/// both games have it.
fn park(g: &mut [City; 2], beside: Entity, ahead: f32, left: f32) {
    let body = *g[0].app.world().get::<Body>(beside).unwrap();
    let (sin, cos) = body.yaw.sin_cos();
    let at = body.at + Vec3::new(sin, 0.0, cos) * ahead + Vec3::new(cos, 0.0, -sin) * left;
    let world = g[0].app.world_mut();
    let entity = world.spawn_empty().id();
    let (owner, model, motion) = ("core", "vireo_coupe".into(), Motion::Still);
    world.write_message(MakeCar { entity, owner, model, paint: 0, keeper: Keeper::Nobody, at, yaw: body.yaw, motion });
    run(g, 1.0);
}

fn see_each_other(g: &[City; 2]) -> bool {
    let sees = |a: &City, b: &City| a.of(b, b.me).is_some_and(|e| a.at(e).distance(b.here()) < 1.5);
    sees(&g[0], &g[1]) && sees(&g[1], &g[0])
}

/// A parked car may stand bumper to bumper with the next one: back off, then out into the road on the left.
fn pull_out(g: &mut [City; 2], who: usize) {
    g[who].key(KeyCode::KeyS, ButtonState::Pressed);
    run(g, 1.5);
    g[who].key(KeyCode::KeyS, ButtonState::Released);
    g[who].key(KeyCode::KeyW, ButtonState::Pressed);
    g[who].key(KeyCode::KeyA, ButtonState::Pressed);
    run(g, 2.0);
    g[who].key(KeyCode::KeyA, ButtonState::Released);
    g[who].key(KeyCode::KeyW, ButtonState::Released);
}

/// The tests of this file, one at a time: each is two whole games.
static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// A host and a guest who has joined, standing together.
fn meet(assets: &Path) -> [City; 2] {
    let hub = MemoryHub::default();
    let mut g = [City::new(assets, &hub), City::new(assets, &hub)];
    // A parked car may be locked, and breaking into it is the theft tests' business.
    for city in &mut g {
        city.app.world_mut().insert_resource(oc_theft::wants::NoGuards(true));
    }
    // As from the command line: the host's game still shows its title page.
    g[0].app.world_mut().resource_mut::<AtTitle>().0 = true;
    run(&mut g, 0.5);
    g[0].app.insert_resource(NetAsk { host: Some(47800), name: Some("Ann".into()), join: None, local: true });
    run(&mut g, 0.2);
    g[1].app.insert_resource(NetAsk { join: Some("memory".into()), name: Some("Ben".into()), host: None, local: true });
    until(&mut g, "Ben gets in", |g| g[1].side() == Side::Guest(1) && g[0].app.world().resource::<Friends>().0.len() == 2);
    until(&mut g, "Ben is put beside Ann", |g| g[1].here().distance(g[0].here()) < 8.0);
    run(&mut g, 3.0);
    until(&mut g, "they see each other", see_each_other);

    g
}

/// A parked car that both have: the nearest of the host's that the guest has too, as each game knows it.
fn parked_car(g: &mut [City; 2]) -> (Entity, Entity) {
    let here = g[0].here();
    let world = g[0].app.world_mut();
    let mut parked: Vec<(Entity, f32)> = world
        .query::<(Entity, &Vehicle, &Body, &Owner)>()
        .iter(world)
        .filter(|(_, v, b, o)| {
            // A car, not a scooter: somebody rides along in it below.
            v.keeper == Keeper::Civilian && v.seats[0].is_none() && b.velocity.length() < 0.1 && o.0 != "net" && b.half.x > 0.6
        })
        .map(|(e, _, b, _)| (e, b.at.distance(here)))
        .collect();
    parked.sort_by(|a, b| a.1.total_cmp(&b.1));
    parked.iter().find_map(|&(e, _)| g[1].of(&g[0], e).map(|m| (e, m))).expect("no parked car that both have")
}

#[test]
fn two_whole_games_meet_walk_drive_part_and_meet_again() {
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    if !assets.join("imported/city-export/layout.json").exists() {
        println!("skipped: the city is not there");
        return;
    }
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let mut g = meet(&assets);
    // This one is not about the police: no officer who happens by takes anybody off in the middle of it.
    for city in &mut g {
        city.app.world_mut().insert_resource(Unseen(true));
    }

    // With a friend in, the pause page opens on both, and the city goes on behind it.
    for who in 0..2 {
        let seconds = g[who].app.world().resource::<Clock>().seconds;
        tap(&mut g, who, KeyCode::Escape);
        let world = g[who].app.world();
        let (page, focus, menu) = (world.resource::<PageNow>(), world.resource::<Pressed>().focus, world.resource::<Menu>());
        assert_eq!(page.title.to_lowercase(), "paused", "player {who}: focus {focus:?}, somebody's page '{}'", menu.owner);
        assert!(world.resource::<Clock>().seconds > seconds, "the city stands still");
        tap(&mut g, who, KeyCode::Escape);
        assert_eq!(g[who].app.world().resource::<PageNow>().title, "", "player {who}: the page stays open");
    }

    // Ben walks, and Ann sees it.
    let start = g[1].here();
    g[1].key(KeyCode::KeyW, ButtonState::Pressed);
    run(&mut g, 1.5);
    g[1].key(KeyCode::KeyW, ButtonState::Released);
    run(&mut g, 1.0);
    if g[1].here().distance(start) <= 1.0 {
        fail(&mut g, &format!("Ben walking: he stands still at {start}"));
    }
    until(&mut g, "Ann sees where Ben walked to", see_each_other);

    let (hers, his) = parked_car(&mut g);
    for (city, car) in g.iter_mut().zip([hers, his]) {
        city.app.world_mut().resource_mut::<Log>().watched = Some(car);
    }

    // Ben drives it off, and Ann sees it go with him in it.
    clear(&mut g, [hers, his], 30.0);
    g[1].beside(his);
    run(&mut g, 0.5);
    g[1].get_in(his);
    until(&mut g, "Ben sits in the car", |g| g[1].seat().is_some());
    let car = g[1].seat().unwrap();
    let from = g[1].at(car);
    clear(&mut g, [hers, car], 20.0);
    if std::env::var_os("COOP_PLACE").is_some_and(|p| p == "bumpers") {
        park(&mut g, hers, 4.8, 0.0);
        park(&mut g, hers, -4.8, 0.0);
    }
    pull_out(&mut g, 1);
    g[1].key(KeyCode::Space, ButtonState::Pressed);
    run(&mut g, 4.0);
    g[1].key(KeyCode::Space, ButtonState::Released);
    if g[1].at(car).distance(from) <= 3.0 {
        fail(&mut g, &format!("Ben driving off: the car did not move from {from}"));
    }
    until(&mut g, "Ann sees the car where Ben left it", |g| g[0].of(&g[1], car).is_some_and(|e| g[0].at(e).distance(g[1].at(car)) < 2.0));
    let seen = g[0].of(&g[1], car).unwrap();
    assert!(seen == hers, "Ann has two of that car");

    // Ann takes it over.
    g[1].get_out();
    until(&mut g, "Ben gets out", |g| g[1].seat().is_none());
    run(&mut g, 1.0);
    g[1].teleport(g[1].here() + Vec3::new(3.0, 0.0, 3.0), 0.0);
    // Where Ben left it may be among others again.
    let his = g[1].of(&g[0], hers).expect("Ben has lost her car");
    clear(&mut g, [hers, his], 20.0);
    g[0].beside(hers);
    run(&mut g, 0.5);
    g[0].get_in(hers);
    until(&mut g, "Ann sits in the car", |g| g[0].seat().is_some());
    until(&mut g, "Ben sees Ann in it", |g| g[1].of(&g[0], g[0].me).is_some_and(|p| g[1].app.world().get::<Seated>(p).is_some()));
    // Ben rides along: at the passenger's side of her car the game offers it, and takes him along.
    let car = g[1].of(&g[0], hers).expect("Ben has lost her car");
    clear(&mut g, [hers, car], 20.0);
    let body = *g[1].app.world().get::<Body>(car).unwrap();
    if std::env::var_os("COOP_PLACE").is_some_and(|p| p == "passenger") {
        park(&mut g, hers, 0.0, -(body.half.x + 1.03 + 0.15));
    }
    g[1].teleport(body.at - Vec3::new(body.yaw.cos(), 0.0, -body.yaw.sin()) * (body.half.x + 0.6), body.yaw);
    until(&mut g, "Ben is offered the ride", |g| g[1].app.world().resource::<Prompt>().text == "E  RIDE ALONG");
    // The hunt for a fault of this scene stops here.
    let short = std::env::var_os("COOP_UPTO_RIDE").is_some();
    tap(&mut g, 1, KeyCode::KeyE);
    until(&mut g, "Ben sits beside her", |g| g[1].seat() == Some(car));
    if short {
        return;
    }
    let from = g[1].here();
    clear(&mut g, [hers, car], 20.0);
    pull_out(&mut g, 0);
    g[0].key(KeyCode::Space, ButtonState::Pressed);
    run(&mut g, 4.0);
    g[0].key(KeyCode::Space, ButtonState::Released);
    assert!(g[1].here().distance(from) > 3.0, "Ben was not taken along from {from}");
    until(&mut g, "Ann sees him in the car", |g| g[0].of(&g[1], g[1].me).is_some_and(|p| g[0].app.world().get::<Seated>(p).is_some()));
    g[1].get_out();
    until(&mut g, "Ben gets out again", |g| g[1].seat().is_none());
    g[0].get_out();
    until(&mut g, "Ann gets out", |g| g[0].seat().is_none());

    // Far apart, each with traffic of its own.
    let home = g[1].here();
    let (away, far) = {
        let town = g[1].app.world().resource::<Town>();
        let spot = town
            .city
            .parking
            .iter()
            .map(|p| Vec2::new(p.from[0] + p.to[0], p.from[1] + p.to[1]) / 2.0)
            .min_by(|a, b| {
                let off = |p: &Vec2| (p.distance(Vec2::new(home.x, home.z)) - 3000.0).abs();
                off(a).total_cmp(&off(b))
            })
            .expect("no parking in the city");
        let at = Vec3::new(spot.x, town.solids.ground(spot, 100.0, 0.0), spot.y);
        (at, at.distance(home))
    };
    assert!(far > 1000.0, "the city is only {far} m");
    g[1].teleport(away, 0.0);
    run(&mut g, 20.0);
    let (hers_now, his_now) = (g[0].traffic(), g[1].traffic());
    println!("apart {far:.0} m, traffic: Ann {hers_now}, Ben {his_now}");
    assert!(hers_now > 0 && his_now > 0, "traffic: Ann {hers_now}, Ben {his_now}");
    assert_eq!((g[1].side(), g[0].app.world().resource::<Friends>().0.len()), (Side::Guest(1), 2));

    // And back.
    let beside = g[0].here() + Vec3::X * 2.0;
    g[1].teleport(beside, 0.0);
    run(&mut g, 3.0);
    until(&mut g, "they see each other again", see_each_other);

    // Ann stands by a locked car of hers: the lock goes to Ben with it, and he has to deal with it like anybody.
    for city in &mut g {
        city.app.world_mut().insert_resource(oc_theft::wants::NoGuards(false));
    }
    let model = g[0].app.world().get::<Vehicle>(hers).expect("her car is gone").model.clone();
    let lock = oc_theft::locks::Guard::bolted(&model);
    g[0].app.world_mut().entity_mut(hers).insert(oc_theft::wants::Guarded(lock));
    let body = *g[0].app.world().get::<Body>(hers).unwrap();
    g[0].teleport(body.at - Vec3::new(body.yaw.cos(), 0.0, -body.yaw.sin()) * (body.half.x + 1.5), body.yaw);
    // He left it far behind: what he has of it now is another copy.
    until(&mut g, "Ben has her car again", |g| g[1].of(&g[0], hers).is_some_and(|e| g[1].app.world().get::<Body>(e).is_some()));
    let car = g[1].of(&g[0], hers).unwrap();
    clear(&mut g, [hers, car], 20.0);
    g[1].beside(car);
    run(&mut g, 1.0);
    g[1].get_in(car);
    let locked = |c: &City| c.app.world().get::<oc_theft::wants::Guarded>(car).is_some_and(|g| g.0.locked);
    until(&mut g, "the lock comes to Ben with the car", |g| locked(&g[1]));
    run(&mut g, 1.0);
    assert!(locked(&g[1]) && g[1].seat().is_none(), "Ben walked into a locked car");
}

#[test]
fn a_car_with_no_room_beside_it_says_so_and_is_climbed_into_from_the_other_side() {
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    if !assets.join("imported/city-export/layout.json").exists() {
        println!("skipped: the city is not there");
        return;
    }
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let mut g = meet(&assets);
    let (hers, his) = parked_car(&mut g);
    clear(&mut g, [hers, his], 30.0);

    // The car is the friend's: Ben has had it.
    g[1].beside(his);
    run(&mut g, 0.5);
    g[1].get_in(his);
    until(&mut g, "Ben sits in the car", |g| g[1].seat().is_some());
    g[1].get_out();
    until(&mut g, "Ben gets out", |g| g[1].seat().is_none());
    g[1].teleport(g[1].here() + Vec3::new(8.0, 0.0, 8.0), 0.0);
    run(&mut g, 1.0);
    let his = g[1].of(&g[0], hers).expect("Ben has lost the car");
    clear(&mut g, [hers, his], 20.0);

    // Cars close along both sides of it. Ann is told why the key does nothing.
    let body = *g[0].app.world().get::<Body>(hers).unwrap();
    let (sin, cos) = body.yaw.sin_cos();
    let (ahead, left) = (Vec3::new(sin, 0.0, cos), Vec3::new(cos, 0.0, -sin));
    let close = body.half.x + 1.03 + 0.1;
    park(&mut g, hers, 0.0, close);
    park(&mut g, hers, 0.0, -close);
    g[0].teleport(body.at + ahead * (body.half.z + 0.6), body.yaw);
    run(&mut g, 0.5);
    g[0].get_in(hers);
    let told = |g: &[City; 2], what: &str| g[0].app.world().resource::<Told>().0.iter().any(|t| t == what);
    until(&mut g, "Ann is told that there is no room", |g| told(g, "NO ROOM TO GET IN"));
    assert!(g[0].seat().is_none());

    // The one on the far side drives off; from there the key takes her in, over the other seat.
    let gone: Vec<Entity> = {
        let world = g[0].app.world_mut();
        let mut q = world.query_filtered::<(Entity, &Body), With<Vehicle>>();
        let far = body.at - left * close;
        q.iter(world).filter(|c| c.0 != hers && c.1.at.distance(far) < 1.5).map(|c| c.0).collect()
    };
    assert_eq!(gone.len(), 1, "the car on the far side");
    g[0].app.world_mut().despawn(gone[0]);
    g[0].teleport(body.at - left * (body.half.x + 0.6), body.yaw);
    run(&mut g, 0.5);
    g[0].get_in(hers);
    until(&mut g, "Ann sits in the car", |g| g[0].seat().is_some());

    // Both doors shut in again while she sits: told once, and the key again climbs out.
    park(&mut g, hers, 0.0, -close);
    run(&mut g, 1.0);
    tap(&mut g, 0, KeyCode::KeyF);
    until(&mut g, "Ann is told to press again", |g| told(g, "NO ROOM AT THE DOORS \u{b7} F AGAIN: CLIMB OUT"));
    assert!(g[0].seat().is_some());
    tap(&mut g, 0, KeyCode::KeyF);
    until(&mut g, "Ann climbs out", |g| g[0].seat().is_none());
}

/// Where a car would stand `left` metres beside the host's `hers`, and which way round.
fn spot(g: &[City; 2], hers: Entity, left: f32) -> (Vec3, f32) {
    let body = *g[0].app.world().get::<Body>(hers).unwrap();
    let (sin, cos) = body.yaw.sin_cos();
    (body.at + Vec3::new(cos, 0.0, -sin) * left, body.yaw)
}

/// A car there as one machine's kerbs make it.
fn kerb_car(c: &mut City, (at, yaw): (Vec3, f32)) -> Entity {
    let world = c.app.world_mut();
    let entity = world.spawn(Parked { locked: false, alarmed: false, slot: 0 }).id();
    let (owner, model, motion) = ("economy", "vireo_coupe".into(), Motion::Still);
    world.write_message(MakeCar { entity, owner, model, paint: 0, keeper: Keeper::Civilian, at, yaw, motion });
    entity
}

/// How many cars stand where `at` is in one game.
fn there(c: &mut City, at: Vec3) -> usize {
    cars_at(c, at).len()
}

fn cars_at(c: &mut City, at: Vec3) -> Vec<Entity> {
    let world = c.app.world_mut();
    world.query_filtered::<(Entity, &Body), With<Vehicle>>().iter(world).filter(|(_, b)| b.at.distance(at) < 0.5).map(|c| c.0).collect()
}

/// A place along the kerb from the car `hers` where a parked car is out of every lane, with room for half its width, half
/// the width of a car going by, and some to spare.
fn kerb_spot(g: &[City; 2], hers: Entity) -> (Vec3, f32) {
    let body = *g[0].app.world().get::<Body>(hers).unwrap();
    let along = Vec3::new(body.yaw.sin(), 0.0, body.yaw.cos());
    let graph = &g[0].app.world().resource::<Traffic>().street.graph;
    let free = |at: &Vec3| graph.nearest(at.xz(), None, 3.0).is_none();
    let at = [7.0, -7.0, 14.0, -14.0, 21.0, -21.0].map(|ahead| body.at + along * ahead).into_iter().find(free);
    (at.expect("no place along the kerb out of the lanes"), body.yaw)
}

/// The cars with somebody at the wheel that one game has only as the other's.
fn driven_by_the_other(c: &mut City) -> Vec<Entity> {
    let world = c.app.world_mut();
    let mut cars = world.query::<(Entity, &Vehicle, &Owner)>();
    cars.iter(world).filter(|(_, v, o)| o.0 == "net" && v.seats[0].is_some()).map(|c| c.0).collect()
}

#[test]
fn of_two_copies_of_a_parked_car_one_stays_and_takes_the_key() {
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    if !assets.join("imported/city-export/layout.json").exists() {
        println!("skipped: the city is not there");
        return;
    }
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let mut g = meet(&assets);
    let (hers, his) = parked_car(&mut g);
    clear(&mut g, [hers, his], 30.0);
    let (at, yaw) = spot(&g, hers, 8.0);
    // He is on the way into his own copy before there is one of hers.
    let ben = kerb_car(&mut g[1], (at, yaw));
    run(&mut g, 0.5);
    g[1].teleport(at + Vec3::new(yaw.cos(), 0.0, -yaw.sin()) * 2.5, yaw);
    run(&mut g, 0.1);
    g[1].get_in(ben);
    run(&mut g, 0.1);
    assert!(g[1].app.world().get::<Entering>(g[1].me).is_some() && g[1].seat().is_none(), "he is not walking to it");
    kerb_car(&mut g[0], (at, yaw));
    run(&mut g, 3.0);
    assert_eq!([there(&mut g[0], at), there(&mut g[1], at)].map(|n| n.min(2)), [1, 1], "cars at {at}");
    until(&mut g, "Ben sits in the copy that stayed", |g| g[1].seat().is_some());
    assert_ne!(g[1].seat(), Some(ben));
}

/// How a car is looked after in one game, and by whom: for the message of a failure.
fn kept(c: &mut City, car: Entity) -> String {
    let world = c.app.world();
    let Some(v) = world.get::<Vehicle>(car) else { return "gone".into() };
    let driver = v.seats[0].map(|d| (d, world.get::<Owner>(d).map(|o| o.0), world.get::<Seated>(d).map(|s| s.seat)));
    format!(
        "{:?} at {:?} {:?} drive {:?}, driver {driver:?}, {}",
        world.get::<Owner>(car).map(|o| o.0),
        world.get::<Body>(car).map(|b| b.at),
        world.get::<Motion>(car),
        world.get::<Pedals>(car).map(|p| p.drive),
        world.resource::<Traffic>().does(car),
    )
}

/// So many frames of what was taken over are kept, for a failure to show.
const RECALLED: usize = 150;

#[test]
fn a_parked_car_stays_while_the_friend_stands_by_it() {
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    if !assets.join("imported/city-export/layout.json").exists() {
        println!("skipped: the city is not there");
        return;
    }
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let mut g = meet(&assets);
    let (hers, his) = parked_car(&mut g);
    clear(&mut g, [hers, his], 30.0);
    let (at, yaw) = kerb_spot(&g, hers);
    let car = kerb_car(&mut g[0], (at, yaw));
    run(&mut g, 3.0);
    let his = g[1].of(&g[0], car).expect("Ben has not got it");
    assert_eq!(cars_at(&mut g[1], at), [his], "Ben has one car there");
    g[1].teleport(at + Vec3::X * 3.0, 0.0);
    run(&mut g, 2.0);
    let away = g[0].here() + Vec3::X * 300.0;
    g[0].teleport(away, 0.0);
    let driven = driven_by_the_other(&mut g[1]);
    assert!(!driven.is_empty(), "there is no car of the traffic's for Ben to take over");
    let mut recalled = std::collections::VecDeque::new();
    for frame in 0..600 {
        run(&mut g, 1.0 / 30.0);
        if recalled.len() == RECALLED {
            recalled.pop_front();
        }
        recalled.push_back(driven.iter().map(|&e| format!("\n{frame} {e} {}", kept(&mut g[1], e))).collect::<String>());
        // The same one, and no second, on both machines.
        let both = [cars_at(&mut g[0], at), cars_at(&mut g[1], at)];
        assert_eq!(both, [vec![car], vec![his]], "frame {frame} after Ann left: cars at {at}{}", String::from_iter(recalled.clone()));
        // Nobody got out of anything: what Ben takes over comes with its driver.
        let traffic = g[1].app.world().resource::<Traffic>();
        let left: Vec<&Entity> = driven.iter().filter(|&&car| traffic.does(car) == "was left by its driver").collect();
        // Of those that were left, the last seconds.
        assert!(left.is_empty(), "frame {frame}: cars left by their driver: {left:?}{}", {
            let theirs: Vec<String> = left.iter().map(|e| format!(" {e} ")).collect();
            recalled
                .iter()
                .flat_map(|r| r.lines())
                .filter(|l| theirs.iter().any(|t| l.contains(t)))
                .fold(String::new(), |all, l| all + "\n" + l)
        });
    }
}
