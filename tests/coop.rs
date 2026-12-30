//! Two whole games in one process, in the real city, joined by a wire in memory: they meet, walk, drive, take over each other's car,
//! go far apart and meet again. No window and no sound. Needs the city: `node tools/fetch-assets.mjs`.

use bevy::{
    input::{ButtonState, keyboard::KeyboardInput},
    prelude::*,
    tasks::{AsyncComputeTaskPool, block_on},
    time::TimeUpdateStrategy,
};
use oc_contract::*;
use oc_hud::wants::{AtTitle, PageNow};
use oc_net::{
    mirrors::Known,
    protocol::Word,
    puppets::FriendName,
    seam::{Friends, HeardWord, Numbered, SendWord, Side},
    wire::{MemoryHub, WireSettings},
};
use oc_police::wants::PlayerHeld;
use oc_theft::wants::Guarded;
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
) {
    log.frame += 1;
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

#[test]
fn two_whole_games_meet_walk_drive_part_and_meet_again() {
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    if !assets.join("imported/city-export/layout.json").exists() {
        println!("skipped: the city is not there");
        return;
    }
    let hub = MemoryHub::default();
    let mut g = [City::new(&assets, &hub), City::new(&assets, &hub)];
    // A parked car may be locked, and breaking into it is the theft tests' business.
    for city in &mut g {
        city.app.world_mut().insert_resource(oc_theft::wants::NoGuards(true));
    }
    // As from the command line: the host's game still shows its title page.
    g[0].app.world_mut().resource_mut::<AtTitle>().0 = true;
    run(&mut g, 0.5);
    g[0].app.insert_resource(NetAsk { host: Some(47800), name: Some("Ann".into()), join: None });
    run(&mut g, 0.2);
    g[1].app.insert_resource(NetAsk { join: Some("memory".into()), name: Some("Ben".into()), host: None });
    until(&mut g, "Ben gets in", |g| g[1].side() == Side::Guest(1) && g[0].app.world().resource::<Friends>().0.len() == 2);
    until(&mut g, "Ben is put beside Ann", |g| g[1].here().distance(g[0].here()) < 8.0);
    run(&mut g, 3.0);
    until(&mut g, "they see each other", see_each_other);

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

    // A parked car that both have: the nearest of Ann's that Ben has too.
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
    let (hers, his) = parked.iter().find_map(|&(e, _)| g[1].of(&g[0], e).map(|m| (e, m))).expect("no parked car that both have");

    // Ben drives it off, and Ann sees it go with him in it.
    g[1].beside(his);
    run(&mut g, 0.5);
    g[1].get_in(his);
    until(&mut g, "Ben sits in the car", |g| g[1].seat().is_some());
    let car = g[1].seat().unwrap();
    let from = g[1].at(car);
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
    g[0].beside(hers);
    run(&mut g, 0.5);
    g[0].get_in(hers);
    until(&mut g, "Ann sits in the car", |g| g[0].seat().is_some());
    until(&mut g, "Ben sees Ann in it", |g| g[1].of(&g[0], g[0].me).is_some_and(|p| g[1].app.world().get::<Seated>(p).is_some()));
    // Ben rides along: at the passenger's side of her car the game offers it, and takes him along.
    let car = g[1].of(&g[0], hers).expect("Ben has lost her car");
    let body = *g[1].app.world().get::<Body>(car).unwrap();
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
    g[1].beside(car);
    run(&mut g, 1.0);
    g[1].get_in(car);
    let locked = |c: &City| c.app.world().get::<oc_theft::wants::Guarded>(car).is_some_and(|g| g.0.locked);
    until(&mut g, "the lock comes to Ben with the car", |g| locked(&g[1]));
    run(&mut g, 1.0);
    assert!(locked(&g[1]) && g[1].seat().is_none(), "Ben walked into a locked car");
}
