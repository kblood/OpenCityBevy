//! The plugin on bare ground, with a few lines of core. The eye is far away unless a test wants to be seen.

use super::*;
use oc_city::{collide::World as Solids, export::City};
use std::sync::Arc;

const DT: f32 = 0.05;

struct Game {
    app: App,
    me: Entity,
}
#[derive(Resource, Default)]
struct Told {
    paid: i64,
    news: usize,
    returned: Vec<Entity>,
    /// Passers-by who were asked to join in.
    joined: usize,
    witnessed: usize,
    stopped: usize,
    shells: usize,
}

/// What another system offers for the same key.
#[derive(Resource, Default)]
struct Rival(u8, &'static str);

type Movers = (&'static mut Body, &'static Walk, &'static Motion);

fn small_core(
    mut commands: Commands,
    mut told: ResMut<Told>,
    mut people: MessageReader<MakePerson>,
    mut release: MessageReader<Release>,
    mut bodies: Query<Movers>,
) {
    for m in people.read() {
        let body = Body { at: m.at, yaw: m.yaw, ..default() };
        let mind = (Act::Move, Walk::default(), Motion::Free);
        commands.entity(m.entity).insert((body, Person { role: m.role, seed: m.seed }, Owner(m.owner), mind));
    }
    for r in release.read() {
        told.joined += (r.to == OWNER) as usize;
        commands.entity(r.entity).try_insert(Owner(r.to));
    }
    for (mut b, w, _) in bodies.iter_mut().filter(|b| *b.2 == Motion::Free) {
        b.velocity = Vec3::new(w.way.x, 0.0, w.way.y) * w.speed;
        let step = b.velocity * DT;
        b.at += step;
        b.at.y = 0.0;
        b.yaw = w.face.unwrap_or(if w.speed > 0.0 { w.way.x.atan2(w.way.y) } else { b.yaw });
    }
}

fn hear(
    mut told: ResMut<Told>,
    mut pay: MessageReader<Pay>,
    mut news: MessageReader<News>,
    mut back: MessageReader<Return>,
    mut saw: MessageReader<Witnessed>,
    mut stopped: MessageReader<CallStopped>,
    mut shells: MessageReader<Shell>,
) {
    told.paid += pay.read().map(|p| p.amount).sum::<i64>();
    told.news += news.read().count();
    told.returned.extend(back.read().map(|b| b.who));
    told.witnessed += saw.read().count();
    told.stopped += stopped.read().count();
    told.shells += shells.read().count();
}

macro_rules! messages {
    ($app:ident: $($m:ty),*) => { $($app.add_message::<$m>();)* };
}

impl Game {
    fn new(at: Vec2, day: u32, hour: f32) -> Game {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        messages!(app: MakePerson, Release, Pay, Notice, Say, PlaySound, Effect, Alarm, Crime, Hurt, Struck, Died, Restored);
        use Phase::*;
        app.configure_sets(Update, (Input, Think, Move, Contact, React, Show).chain());
        app.init_resource::<Weather>().init_resource::<Wanted>().init_resource::<Held>().init_resource::<Blips>();
        app.init_resource::<Prompt>().init_resource::<Pressed>().init_resource::<Told>();
        app.insert_resource(Wallet { cash: 20, ..default() }).insert_resource(Clock { seconds: 10.0, dt: DT, day, hour });
        app.insert_resource(View { eye: Vec3::new(at.x, 2.0, at.y + 900.0), forward: Vec3::Z });
        let city = City { tiles: Vec::new(), parking: Vec::new(), spawn: [0.0; 3], spawn_yaw: 0.0 };
        app.insert_resource(Town { city: Arc::new(city), solids: Arc::new(Solids::from_boxes(Vec::new())), folder: "".into() });
        app.add_plugins(CitylifePlugin);
        let tick = |mut p: ResMut<Prompt>, mut c: ResMut<Clock>| {
            *p = Prompt::default();
            c.seconds += f64::from(c.dt);
        };
        app.add_systems(Update, tick.in_set(Input));
        let rival = |r: Res<Rival>, mut p: ResMut<Prompt>| {
            if !r.1.is_empty() {
                p.offer(r.0, r.1);
            }
        };
        app.init_resource::<Rival>().add_systems(Update, rival.in_set(Think));
        app.add_systems(Update, (small_core.in_set(Contact), hear.in_set(Show)));
        app.add_systems(Update, (|mut p: ResMut<Pressed>| p.just.clear()).after(Show));
        let body = Body { at: Vec3::new(at.x, 0.0, at.y), ..default() };
        let mind = (Act::Move, Walk::default(), Motion::Free);
        let me = app.world_mut().spawn((Player, body, Person { role: Role::Player, seed: 1 }, mind)).id();
        Game { app, me }
    }
    fn run(&mut self, seconds: f32) {
        (0..(seconds / DT).ceil() as i32).for_each(|_| self.app.update());
    }
    fn count(&mut self) -> usize {
        self.app.world_mut().query::<&Guest>().iter(self.app.world()).count()
    }
    fn told(&self) -> &Told {
        self.app.world().resource()
    }
    fn prompt(&self) -> String {
        self.app.world().resource::<Prompt>().text.clone()
    }
    fn press(&mut self) {
        self.app.world_mut().resource_mut::<Pressed>().just.push(Action::Interact);
        self.app.update();
    }
    fn at(&self, who: Entity) -> Vec3 {
        self.app.world().get::<Body>(who).unwrap().at
    }
    fn walk_to(&mut self, at: Vec2) {
        self.app.world_mut().get_mut::<Body>(self.me).unwrap().at = Vec3::new(at.x, 0.0, at.y);
    }
    /// Whether that stands there now.
    fn up(&self, key: &str) -> bool {
        let built = self.app.world().resource::<Built>();
        built.up[built.sets.iter().position(|s| s.key == key).unwrap()]
    }
    /// What the people do now, of which place they are, and what they are up to.
    fn all(&mut self) -> Vec<(&'static str, Does, State)> {
        let world = self.app.world_mut();
        let all: Vec<_> = world.query::<&Guest>().iter(world).map(|g| (g.venue, g.spot, g.state)).collect();
        let live = &world.resource::<Places>().live;
        all.into_iter().map(|(v, s, state)| (live[v].venue.id, live[v].venue.spots[s].does, state)).collect()
    }
    fn alarm(&mut self, at: Vec2) {
        let at = Vec3::new(at.x, 1.0, at.y);
        self.app.world_mut().write_message(Alarm { at, kind: AlarmKind::Gunshot, by: None, reach: 120.0 });
    }
}

#[test]
fn the_beach_fills_by_day_and_empties_in_the_rain() {
    let mut g = Game::new(Vec2::new(636.0, -230.0), 0, 12.0);
    g.run(3.0);
    assert_eq!(g.count(), crowd::AT_ONE);
    let world = g.app.world();
    // The promenade is open too, though nobody is there while the player is not.
    assert_eq!(world.resource::<Stalls>().0, ["stall-beach", "stall-grill", "stall-ices"]);
    let blips = &world.resource::<Blips>().0;
    assert_eq!(blips.keys().collect::<Vec<_>>(), ["citylife/stall-beach", "citylife/stall-grill", "citylife/stall-ices"]);
    let built = world.resource::<Built>();
    let parasols = built.sets.iter().position(|s| s.key == "parasols").unwrap();
    assert!(built.up[parasols] && !built.up.iter().zip(&built.sets).any(|(up, s)| *up && ["market", "stage", "rack"].contains(&s.key)));

    g.app.world_mut().resource_mut::<Weather>().rain = 0.8;
    g.run(16.0);
    assert_eq!(g.count(), 0);
    assert!(g.app.world().resource::<Stalls>().0.is_empty() && g.app.world().resource::<Blips>().0.is_empty());
    // Dry again: they come one by one.
    g.app.world_mut().resource_mut::<Weather>().rain = 0.0;
    g.run(3.0);
    assert!((1..5).contains(&g.count()), "{}", g.count());
    g.run(40.0);
    assert!(g.count() > 8);
}

#[test]
fn shots_scatter_a_place_for_a_while() {
    let mut g = Game::new(Vec2::new(636.0, -230.0), 0, 12.0);
    g.run(3.0);
    g.alarm(Vec2::new(636.0, -225.0));
    g.run(0.2);
    let world = g.app.world_mut();
    assert!(world.query::<&Guest>().iter(world).all(|p| p.state == State::Fleeing));
    g.run(22.0);
    assert_eq!(g.count(), 0);
    g.run(10.0);
    assert_eq!(g.count(), 0);
    // An hour later it is forgotten.
    g.app.world_mut().resource_mut::<Clock>().seconds += CALM;
    g.run(20.0);
    assert!(g.count() > 3);
}

#[test]
fn the_whole_city_has_one_cap_and_the_club_dances() {
    let mut g = Game::new(Vec2::new(557.0, -20.0), 1, 22.0);
    g.app.insert_resource(View { eye: Vec3::new(557.0, 2.0, -18.0), forward: Vec3::NEG_Z });
    g.run(3.0);
    assert_eq!(g.count(), crowd::CAP);
    let world = g.app.world_mut();
    assert!(world.query::<&Posture>().iter(world).count() >= 8);
    assert_eq!(world.query::<&Music>().iter(world).count(), 1);
    assert!(world.resource::<Lamps>().0.len() >= 4);
    // Far from all of it nobody is left, and nothing plays.
    g.app.world_mut().get_mut::<Body>(g.me).unwrap().at = Vec3::new(-400.0, 0.0, 0.0);
    g.app.insert_resource(View { eye: Vec3::new(-400.0, 2.0, 0.0), forward: Vec3::NEG_X });
    g.run(30.0);
    assert_eq!(g.count(), 0);
    let world = g.app.world_mut();
    assert_eq!(world.query::<&Music>().iter(world).count() + world.query::<&show::HeldBy>().iter(world).count(), 0);
}

#[test]
fn a_low_quality_has_smaller_crowds() {
    let mut g = Game::new(Vec2::new(557.0, -20.0), 1, 22.0);
    g.app.insert_resource(Plenty(0));
    g.app.insert_resource(View { eye: Vec3::new(557.0, 2.0, -18.0), forward: Vec3::NEG_Z });
    g.run(3.0);
    assert_eq!(g.count(), crowd::LEVELS[0].0);
    // Set while the beach is full: those too many leave one after another.
    let mut g = Game::new(Vec2::new(636.0, -230.0), 0, 12.0);
    g.run(3.0);
    g.app.insert_resource(Plenty(0));
    g.run(1.0);
    assert!(g.count() > crowd::LEVELS[0].1, "all at once");
    g.run(60.0);
    assert_eq!(g.count(), crowd::LEVELS[0].1);
}

#[test]
fn the_club_is_full_for_whoever_comes_from_the_bonfire() {
    let mut g = Game::new(Vec2::new(621.0, -289.0), 0, 21.5);
    g.run(5.0);
    assert!(g.all().iter().filter(|p| p.0 == "bonfire").count() >= 10);
    // By cab, to the pavement before it, with the whole of it in view.
    let dances = |g: &mut Game| g.all().iter().filter(|p| p.1 == Does::Dance && p.2 == State::There).count();
    g.walk_to(Vec2::new(546.0, -14.0));
    g.app.insert_resource(View { eye: Vec3::new(544.5, 2.2, -10.0), forward: Vec3::new(0.35, 0.0, -0.94) });
    g.run(2.5);
    let all = g.all();
    assert!(all.iter().all(|p| p.0 != "bonfire"), "{all:?}");
    assert_eq!(dances(&mut g), 8, "{all:?}");
}

#[test]
fn the_player_rides_the_wheel_and_gets_off_where_they_got_on() {
    let mut g = Game::new(wheel::GATE, 0, 16.0);
    g.run(2.0);
    let mut waits = 0;
    while !g.prompt().starts_with("E  RIDE") {
        g.app.update();
        waits += 1;
        assert!(waits < 1600, "no free cabin: {}", g.prompt());
    }
    g.press();
    assert_eq!(g.told().paid, -wheel::FARE);
    g.run(1.0);
    let me = g.me;
    assert_eq!(g.app.world().get::<Motion>(me), Some(&Motion::Guided));
    assert!(g.app.world().resource::<Rider>().0.is_some() && g.app.world().get::<Posture>(me).is_some());
    let mut top = 0.0f32;
    for _ in 0..40 {
        g.run(1.0);
        top = top.max(g.at(me).y);
    }
    assert!(top > 18.0, "{top}");
    g.press();
    g.run(40.0);
    assert_eq!(g.app.world().get::<Motion>(me), Some(&Motion::Free));
    assert!(g.app.world().resource::<Rider>().0.is_none() && g.app.world().get::<Posture>(me).is_none());
    assert!(flat(g.at(me)).distance(wheel::GATE) < 0.1);
    assert_eq!(g.told().paid, -wheel::FARE);
}

#[test]
fn the_cabins_do_not_go_through_the_player() {
    let mut g = Game::new(wheel::FOOT, 0, 16.0);
    let foot = Vec3::new(wheel::FOOT.x, 0.0, wheel::FOOT.y);
    let mut pushed = 0;
    for _ in 0..800 {
        // Somebody who wants to stand right under the hub.
        g.walk_to(wheel::FOOT);
        g.app.update();
        let at = g.at(g.me) - foot;
        let angle = g.app.world().resource::<ride::Wheel>().angle;
        assert!(wheel::aside(at, 0.34, 1.76, angle).is_none_or(|p| p.distance(at) < 1e-3), "{at} at {angle}");
        pushed += (at.length() > 0.1) as usize;
    }
    assert!((60..500).contains(&pushed), "{pushed}");
}

#[test]
fn whoever_leaves_looks_round_only_now_and_then() {
    let mut g = Guest::new(0, 0, 1, State::Going, 10.0, false);
    let looks = (0..100).filter(|i| g.glances(10.0 + *i as f64 * 0.05)).count();
    assert!((10..=13).contains(&looks), "{looks}");
}

#[test]
fn the_key_does_only_what_the_prompt_says() {
    let mut g = Game::new(wheel::GATE, 0, 16.0);
    g.run(2.0);
    let mut waits = 0;
    while !g.prompt().starts_with("E  RIDE") {
        g.app.update();
        waits += 1;
        assert!(waits < 1600, "no free cabin: {}", g.prompt());
    }
    g.app.insert_resource(Rival(60, "E  STAY HERE"));
    g.press();
    assert_eq!((g.told().paid, g.prompt().as_str()), (0, "E  STAY HERE"));

    // A chat steps back behind everything else, whatever its rank.
    let mut g = Game::new(Vec2::new(636.0, -230.0), 0, 12.0);
    g.run(3.0);
    // Beside the two who talk at the stall.
    g.walk_to(Vec2::new(620.6, -202.0));
    g.run(0.1);
    assert_eq!(g.prompt(), "E  ASK WHAT IS ON");
    g.app.insert_resource(Rival(2, "E  SKIP"));
    g.press();
    assert_eq!(g.prompt(), "E  SKIP");
    assert!(g.app.world().resource::<Messages<Say>>().is_empty());
}

#[test]
fn passers_by_stop_at_the_market_and_walk_on_afterwards() {
    let mut g = Game::new(Vec2::new(79.0, 110.0), 5, 7.9);
    let body = Body { at: Vec3::new(79.0, 0.0, 60.0), ..default() };
    let mind = (Act::Move, Walk::default(), Motion::Free);
    let who = g.app.world_mut().spawn((body, Person { role: Role::Civilian, seed: 7 }, Owner(PEOPLE), mind)).id();
    g.run(3.0);
    assert_eq!(g.told().news, 0);
    g.app.world_mut().resource_mut::<Clock>().hour = 8.1;
    // Those who sell come first, by themselves.
    g.run(25.0);
    assert_eq!((g.told().news, g.app.world().get::<Owner>(who)), (1, Some(&Owner(OWNER))));
    assert!(g.app.world().get::<Guest>(who).is_some());
    assert!(g.app.world().resource::<Blips>().0.contains_key("citylife/market"));
    g.app.world_mut().resource_mut::<Clock>().hour = 15.2;
    g.run(25.0);
    assert_eq!(g.app.world().get::<Owner>(who), Some(&Owner(PEOPLE)));
    assert!(g.told().returned.contains(&who) && g.app.world().get::<Guest>(who).is_none());
    assert!(!g.app.world().resource::<Blips>().0.contains_key("citylife/market"));
}

#[test]
fn the_market_is_not_set_up_round_the_player_or_a_car() {
    // Where a counter will stand, on Saturday morning.
    let mut g = Game::new(Vec2::new(75.0, 45.0), 5, 10.0);
    g.run(1.0);
    assert!(!g.up("market"));
    let body = Body { at: Vec3::new(90.0, 0.0, 45.0), ..default() };
    let car = g.app.world_mut().spawn((body, Vehicle::default())).id();
    g.walk_to(Vec2::new(79.0, -60.0));
    g.run(1.0);
    assert!(!g.up("market"));
    g.app.world_mut().despawn(car);
    g.run(1.0);
    assert!(g.up("market"));
}

#[test]
fn after_a_long_sleep_the_places_are_as_that_hour_wants() {
    let mut g = Game::new(Vec2::new(636.0, -250.0), 0, 12.0);
    g.run(3.0);
    // Shots just before it are forgotten too.
    g.alarm(Vec2::new(629.0, -284.0));
    g.run(0.5);
    assert!(g.all().iter().any(|p| p.0 == "beach" && p.2 == State::Fleeing));
    g.app.world_mut().resource_mut::<Clock>().hour = 22.0;
    g.run(1.5);
    let all = g.all();
    assert!(all.iter().all(|p| p.0 != "beach" && p.2 == State::There), "{all:?}");
    assert!(all.iter().filter(|p| p.0 == "bonfire").count() >= 10, "{all:?}");
}

#[test]
fn a_loaded_game_begins_with_people_at_once() {
    let mut g = Game::new(Vec2::new(636.0, -230.0), 0, 12.0);
    g.run(3.0);
    let world = g.app.world_mut();
    world.resource_mut::<Places>().live.iter_mut().for_each(|l| l.next = 1e6);
    world.write_message(Restored);
    g.run(1.0);
    assert!(g.count() > 10, "{}", g.count());
}

#[test]
fn loading_after_the_market_closes_takes_its_marks_off_the_map() {
    let mut g = Game::new(Vec2::new(79.0, 110.0), 5, 10.0);
    g.run(1.0);
    let world = g.app.world_mut();
    assert!(world.resource::<Blips>().0.contains_key("citylife/market"));
    world.resource_mut::<Clock>().hour = 16.0;
    world.write_message(Restored);
    g.run(DT);
    assert!(!g.app.world().resource::<Blips>().0.contains_key("citylife/market"));
}

#[test]
fn a_fight_drives_off_only_those_beside_it() {
    let mut g = Game::new(Vec2::new(636.0, -230.0), 0, 12.0);
    g.run(3.0);
    let at = Vec3::new(places::COURT.x, 1.0, places::COURT.y);
    g.app.world_mut().write_message(Alarm { at, kind: AlarmKind::Fight, by: None, reach: 14.0 });
    g.run(0.2);
    let all = g.all();
    assert_eq!(all.iter().filter(|p| matches!(p.1, Does::Volley(_)) && p.2 == State::Fleeing).count(), 4);
    let calm = |p: &&(&str, Does, State)| p.1.fixed() && p.2 == State::There;
    assert_eq!(all.iter().filter(calm).count(), all.iter().filter(|p| p.1.fixed()).count(), "{all:?}");
    assert!(g.app.world().resource::<Places>().find("beach").unwrap().open);
    // For a while nobody takes their places.
    g.run(12.0);
    assert!(g.all().iter().all(|p| !matches!(p.1, Does::Volley(_))));
}

/// The water carries those who swim: whoever leaves must not be let fall out of its hands.
#[test]
fn swimmers_leave_as_the_water_carries_them() {
    let mut g = Game::new(Vec2::new(636.0, -230.0), 0, 12.0);
    g.run(3.0);
    let world = g.app.world_mut();
    let swims: Vec<Entity> = {
        let all: Vec<_> = world.query::<(Entity, &Guest)>().iter(world).map(|(e, g)| (e, g.venue, g.spot)).collect();
        let live = &world.resource::<Places>().live;
        all.into_iter().filter(|(_, v, s)| live[*v].venue.spots[*s].does == Does::Swim).map(|s| s.0).collect()
    };
    assert_eq!(swims.len(), 3);
    swims.iter().for_each(|e| *world.get_mut::<Motion>(*e).unwrap() = Motion::Guided);
    world.resource_mut::<Weather>().rain = 0.8;
    let mut leaves = 0;
    for _ in 0..140 {
        g.app.update();
        for e in &swims {
            let world = g.app.world();
            let Some(guest) = world.get::<Guest>(*e) else { continue };
            leaves += (guest.state == State::Going) as usize;
            assert_eq!(world.get::<Motion>(*e), Some(&Motion::Guided));
        }
    }
    assert!(leaves > 0);
}

#[test]
fn a_passer_by_is_asked_once() {
    // From so far off that nobody may simply appear, with the whole market in view.
    let mut g = Game::new(Vec2::new(79.0, 180.0), 5, 10.0);
    g.app.insert_resource(View { eye: Vec3::new(79.0, 2.0, 150.0), forward: Vec3::NEG_Z });
    let body = Body { at: Vec3::new(79.0, 0.0, 60.0), ..default() };
    let mind = (Act::Move, Walk::default(), Motion::Free);
    g.app.world_mut().spawn((body, Person { role: Role::Civilian, seed: 7 }, Owner(PEOPLE), mind));
    g.run(1.0);
    assert!(g.up("market"));
    assert_eq!((g.told().joined, g.count()), (1, 1));
}

#[test]
fn the_queue_before_the_club_stands_under_umbrellas() {
    let mut g = Game::new(Vec2::new(557.0, -20.0), 1, 22.0);
    g.app.world_mut().resource_mut::<Weather>().rain = 0.8;
    g.run(3.0);
    let world = g.app.world_mut();
    let all: Vec<_> = world.query::<(&Guest, Option<&Pastime>)>().iter(world).map(|(g, p)| (g.venue, g.spot, g.seed, p.copied())).collect();
    let live = &world.resource::<Places>().live;
    let mut dry = 0;
    for (v, s, seed, pastime) in all {
        let spot = &live[v].venue.spots[s];
        let queues = spot.wear == Wear::Own && !places::roofed(spot.at);
        let holds = matches!(pastime, Some(Pastime::Umbrella { .. }));
        assert_eq!(holds, queues && !seed.is_multiple_of(4), "{} spot {s}", live[v].venue.id);
        dry += holds as usize;
    }
    assert!(dry > 0);
}

#[test]
fn one_witness_calls_and_stops_when_hurt() {
    let mut g = Game::new(Vec2::new(636.0, -230.0), 0, 12.0);
    g.run(3.0);
    let me = g.me;
    let crime = Crime { kind: CrimeKind::Assault, by: me, victim: None, at: Vec3::new(634.0, 0.0, -236.0) };
    g.app.world_mut().write_message(crime);
    g.run(0.1);
    assert_eq!((g.told().witnessed, g.told().stopped), (1, 0));
    let who = g.app.world().resource::<Places>().callers[0].0;
    g.app.world_mut().write_message(Died { who, by: Some(me), how: Harm::Fist });
    g.run(0.1);
    assert_eq!((g.told().witnessed, g.told().stopped), (1, 1));
}

#[test]
fn fireworks_go_up_on_saturday_at_nine() {
    let mut g = Game::new(Vec2::new(620.0, -180.0), 5, 20.9);
    g.run(1.0);
    assert_eq!(g.told().shells, 0);
    g.app.world_mut().resource_mut::<Clock>().hour = 21.05;
    g.run(1.0);
    g.app.insert_resource(View { eye: Vec3::new(620.0, 2.0, -180.0), forward: Vec3::X });
    g.run(6.0);
    assert!(g.told().shells > 40, "{}", g.told().shells);

    // A sequence lends the clock its own seconds. Nothing goes up meanwhile, and afterwards it goes on as if there had been none.
    let (own, before) = (*g.app.world().resource::<Clock>(), g.told().shells);
    g.app.insert_resource(Filming { on: true, live: false });
    g.app.world_mut().resource_mut::<Clock>().seconds += 70.0;
    g.run(3.0);
    assert_eq!(g.told().shells, before);
    g.app.insert_resource(own);
    g.app.insert_resource(Filming::default());
    g.run(6.0);
    assert!(g.told().shells > before + 20, "{before}, then {}", g.told().shells);
    let blips = &g.app.world().resource::<Blips>().0;
    assert_eq!(blips.get("citylife/fireworks").map(|b| b.icon), Some(BlipIcon::Event));
}

#[test]
fn two_play_tennis_until_it_rains_and_leave_by_the_door() {
    let mut g = Game::new(Vec2::new(181.0, 384.0), 0, 12.0);
    let eye = Vec3::new(181.0, 2.0, 380.0);
    g.app.insert_resource(View { eye, forward: Vec3::NEG_Z });
    g.run(4.0);
    let world = g.app.world_mut();
    let live = &world.resource::<Places>().live;
    let court = live.iter().position(|l| l.venue.middle == Vec2::new(181.0, 399.0)).unwrap();
    assert!(live[court].playing);
    let door = live[court].venue.spots[0].by[0].unwrap();
    let players: Vec<Entity> = world.query::<(Entity, &Guest)>().iter(world).filter(|(_, g)| g.venue == court).map(|g| g.0).collect();
    assert_eq!(players.len(), 2);
    let things = |g: &mut Game, gear: Gear| {
        let world = g.app.world_mut();
        world.query::<&Thing>().iter(world).filter(|t| t.0 == gear).count()
    };
    assert_eq!((things(&mut g, Gear::Racket), things(&mut g, Gear::TennisBall)), (2, 1));
    // They run for the ball.
    let before: Vec<Vec3> = players.iter().map(|e| g.at(*e)).collect();
    let mut moved = [0.0f32; 2];
    for _ in 0..200 {
        g.app.update();
        for (i, e) in players.iter().enumerate() {
            moved[i] = moved[i].max(g.at(*e).distance(before[i]));
        }
    }
    assert!(moved.iter().all(|m| (0.8..9.0).contains(m)), "{moved:?}");
    // The player takes the place of the first: that one looks on from beside the net, the second runs where the match wants them.
    let open = g.app.world().resource::<Courts>().0.clone();
    let here = open.iter().find(|c| c.id == court).unwrap();
    let [first, second] = here.players.unwrap();
    let goal = flat(here.at) + Vec2::new(here.yaw.sin(), here.yaw.cos()) * 9.0;
    let joined = Joined(Some(Match { id: court, side: 0, both: false, goal, pace: 4.0, arm: Some(0.0) }));
    g.app.insert_resource(joined);
    g.run(8.0);
    assert!(flat(g.at(second)).distance(goal) < 0.5);
    let aside = flat(g.at(first)).distance(flat(here.at));
    assert!((6.8..8.0).contains(&aside), "{aside}");
    assert_eq!((things(&mut g, Gear::Racket), things(&mut g, Gear::TennisBall)), (2, 0));
    assert!(g.app.world().get::<Posture>(second).is_some() && g.app.world().get::<Posture>(first).is_none());
    g.app.insert_resource(Joined::default());
    g.run(6.0);
    assert_eq!(things(&mut g, Gear::TennisBall), 1);
    // In the rain, with the player looking on, they go out by the door and then with the crowd.
    g.app.insert_resource(View { eye, forward: Vec3::Z });
    g.app.world_mut().resource_mut::<Weather>().rain = 0.8;
    let mut left = [None; 2];
    for _ in 0..800 {
        g.app.update();
        for (i, e) in players.iter().enumerate() {
            if left[i].is_none() && g.app.world().get::<Owner>(*e) == Some(&Owner(PEOPLE)) {
                left[i] = Some(flat(g.at(*e)).distance(door));
            }
        }
    }
    assert!(left.iter().all(|far| far.is_some_and(|far| far < 1.0)), "from the door: {left:?}");
    assert_eq!((things(&mut g, Gear::Racket), things(&mut g, Gear::TennisBall)), (0, 0));
}

/// Two in one cabin: the wheel waits until both are in, nobody is suddenly somewhere else, and both step down again.
#[test]
fn a_friend_rides_beside_the_player() {
    let mut g = Game::new(wheel::GATE, 0, 16.0);
    let at = Vec3::new(wheel::GATE.x + 6.0, 0.0, wheel::GATE.y + 2.0);
    let mind = (Act::Move, Walk::default(), Motion::Free);
    let friend = g.app.world_mut().spawn((Body { at, ..default() }, Person { role: Role::Story, seed: 3 }, Owner("partner"), mind)).id();
    g.app.insert_resource(Company(Some(friend)));
    g.run(2.0);
    let mut waits = 0;
    while !g.prompt().starts_with("E  RIDE") {
        g.app.update();
        waits += 1;
        assert!(waits < 1600, "no free cabin: {}", g.prompt());
    }
    g.press();
    assert_eq!(g.told().paid, -2 * wheel::FARE);
    let (me, mut last) = (g.me, [g.at(g.me), g.at(friend)]);
    let mut both = |g: &mut Game, seconds: f32| {
        for _ in 0..(seconds / DT) as usize {
            // They walk where they are told to.
            let goes = g.app.world().resource::<Shared>().goes;
            let off = goes.map_or(Vec2::ZERO, |to| to - flat(g.at(friend)));
            let speed = if off.length() > 0.2 { 2.0 } else { 0.0 };
            *g.app.world_mut().get_mut::<Walk>(friend).unwrap() = Walk { way: off.normalize_or_zero(), speed, face: None, jump: false };
            g.app.update();
            let now = [g.at(me), g.at(friend)];
            for (a, b) in now.iter().zip(last) {
                // The small core knows no platform: that is the step it makes.
                assert!((*a - b).with_y(0.0).length() < 0.35, "a hop from {b} to {a}");
            }
            last = now;
        }
        last
    };
    both(&mut g, 2.0);
    assert!(g.app.world().resource::<Shared>().goes.is_some(), "the wheel waits");
    let [a, b] = both(&mut g, 8.0);
    assert_eq!(g.app.world().resource::<Shared>().aboard, Some(friend));
    assert!((a.distance(b) - 0.6).abs() < 0.05, "{a} {b}");
    both(&mut g, 32.0);
    assert!(g.app.world().resource::<Shared>().high && g.app.world().get::<Posture>(friend).is_some());
    g.press();
    let ends = both(&mut g, 45.0);
    assert_eq!(*g.app.world().resource::<Shared>(), Shared::default());
    for (who, at) in [me, friend].into_iter().zip(ends) {
        assert!(g.app.world().get::<Motion>(who) == Some(&Motion::Free) && g.app.world().get::<Posture>(who).is_none());
        assert!(flat(at).distance(wheel::GATE) < 1.1, "{at}");
    }
}
