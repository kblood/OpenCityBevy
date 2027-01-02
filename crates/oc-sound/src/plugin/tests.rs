use super::*;
use crate::hosts::{self, About};
use crate::radio;
use bevy::time::TimeUpdateStrategy;
use oc_city::collide::{Kind, Obb, World as Solids};
use oc_city::export::{Bounds, City, Rect, Tile};

mod levels;
mod voices;

/// A game without a window, a graphics card or a sound device: only our plugin, muted, in an empty town with one long wall.
struct Game(App);

/// All words on the screen so far.
#[derive(Resource, Default)]
struct Said(Vec<String>);

/// Asphalt round the middle, grass from z = 5 on.
fn road() -> Tile {
    Tile {
        houses: Vec::new(),
        known: Vec::new(),
        key: "0,0".into(),
        bounds: Bounds { min_x: -100.0, min_z: -100.0, max_x: 100.0, max_z: 100.0 },
        roads: vec![Rect { x0: -50.0, z0: -50.0, x1: 50.0, z1: 5.0, kind: 0 }],
        slabs: vec![],
        flats: vec![],
        boxes: vec![],
        trees: vec![],
        facades: vec![],
        sites: 0,
        props: vec![],
        lamps: vec![],
        signal_poles: vec![],
    }
}

/// A moment in which every station plays a song for a while yet. The radio of a test never looks at the real clock: whether a host
/// speaks must not depend on when the test runs.
fn calm() -> f64 {
    static CALM: std::sync::OnceLock<f64> = std::sync::OnceLock::new();
    *CALM.get_or_init(|| {
        let stations = radio::stations();
        let sings = |t: &f64| stations.iter().map(|s| s.on_air(*t)).all(|air| !air.talk && air.left > 30.0);
        (0..5000).map(|i| 1.798e9 + i as f64 * 10.0).find(sings).unwrap()
    })
}

impl Game {
    fn new() -> Game {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins).insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(20)));
        app.add_message::<PlaySound>().add_message::<Effect>().add_message::<Struck>().add_message::<Fired>();
        app.add_message::<Alarm>().add_message::<Pay>().add_message::<Notice>().add_message::<Say>();
        app.add_message::<MissionStarted>().add_message::<MissionEnded>().add_message::<Setback>().add_message::<Restored>();
        app.add_message::<GotIn>().add_message::<GotOut>().add_message::<Crash>();
        app.add_message::<Hurt>().add_message::<Died>().add_message::<Crime>();
        app.init_resource::<Pressed>().init_resource::<Held>().init_resource::<Menu>().init_resource::<Wanted>();
        app.insert_resource(Clock { dt: 0.02, hour: 12.0, ..default() }).init_resource::<Weather>();
        app.insert_resource(View { eye: Vec3::ZERO, forward: Vec3::NEG_Z });
        let wall = Obb::new(Vec3::new(20.0, 5.0, 0.0), Vec3::new(1.0, 10.0, 60.0), 0.0, 0.0, Kind::Solid);
        app.insert_resource(Town {
            city: Arc::new(City { tiles: vec![road()], parking: vec![], spawn: [0.0; 3], spawn_yaw: 0.0 }),
            solids: Arc::new(Solids::from_boxes(vec![wall])),
            folder: "no-such-folder".into(),
        });
        app.init_resource::<Said>().add_systems(Update, |mut says: MessageReader<Say>, mut said: ResMut<Said>| {
            said.0.extend(says.read().map(|s| s.text.clone()));
        });
        app.insert_resource(Muted).add_plugins(SoundPlugin);
        app.world_mut().resource_mut::<Studio>().wall = Some(calm());
        Game(app)
    }

    fn person(&mut self, at: Vec3) -> Entity {
        self.0.world_mut().spawn((Body { at, ..default() }, Person { role: Role::Civilian, seed: 1 }, Act::Move)).id()
    }

    fn player(&mut self) -> Entity {
        let player = self.person(Vec3::ZERO);
        self.0.world_mut().entity_mut(player).insert(Player);
        player
    }

    fn car(&mut self, model: &str, at: Vec3) -> Entity {
        let vehicle = Vehicle { model: model.into(), shape: 1.0, ..default() };
        self.0.world_mut().spawn((Body { at, ..default() }, vehicle, Pedals::default())).id()
    }

    /// Puts somebody behind the wheel, as core does.
    fn enter(&mut self, who: Entity, car: Entity) {
        self.0.world_mut().entity_mut(who).insert(Seated { car, seat: 0 });
        self.0.world_mut().get_mut::<Vehicle>(car).unwrap().seats[0] = Some(who);
        self.tell(GotIn { who, car, seat: 0, pulled_out: None });
    }

    fn tell<M: Message>(&mut self, message: M) {
        self.0.world_mut().write_message(message);
    }

    /// Lets some frames pass and returns every sound that was heard in them.
    fn hear(&mut self, frames: usize) -> HashSet<&'static str> {
        let mut heard = HashSet::new();
        for _ in 0..frames {
            self.0.update();
            heard.extend(self.0.world().resource::<Studio>().stage.names());
        }
        heard
    }
}

#[test]
fn muted_opens_no_device_and_answers_all_the_same() {
    let mut game = Game::new();
    game.player();
    game.hear(2);
    assert!(!game.0.is_plugin_added::<AudioPlugin>());
    assert!(!game.0.world().contains_resource::<Output>());
    assert!(["--smoke", "--window-check", "--headless", "--bot"].into_iter().all(plays_by_itself) && !plays_by_itself("--seed"));
    game.tell(PlaySound { name: "menu_accept".into(), at: None, volume: 1.0, pitch: 1.0 });
    game.tell(PlaySound { name: "glass break".into(), at: Some(Vec3::X * 5.0), volume: 1.0, pitch: 1.0 });
    game.tell(PlaySound { name: "glass_large".into(), at: Some(Vec3::X * -500.0), volume: 1.0, pitch: 1.0 });
    game.tell(PlaySound { name: "qqq".into(), at: None, volume: 1.0, pitch: 1.0 });
    let heard = game.hear(1);
    assert!(heard.contains("accept") && heard.contains("glass_small") && !heard.contains("glass_large"), "{heard:?}");
}

#[test]
fn a_ride_has_its_sounds_from_the_door_to_the_radio() {
    let mut game = Game::new();
    let (me, car) = (game.player(), game.car("mote_hatch", Vec3::X * 2.0));
    assert!(!game.hear(5).contains("idle_a"));
    game.enter(me, car);
    let heard = game.hear(60);
    for name in ["door", "starter", "idle_a", "radio"] {
        assert!(heard.contains(name), "{name} is missing in {heard:?}");
    }
    let station = |game: &Game| game.0.world().resource::<RadioNow>().station.clone();
    let first = station(&game);
    assert!(!first.is_empty());

    // At speed, with full throttle, the horn and a slide.
    game.0.world_mut().get_mut::<Body>(car).unwrap().velocity = Vec3::new(9.0, 0.0, 30.0);
    game.0.world_mut().get_mut::<Pedals>(car).unwrap().drive = 1.0;
    game.0.world_mut().get_mut::<Vehicle>(car).unwrap().horn = true;
    let turn = |game: &mut Game| {
        game.0.world_mut().resource_mut::<Pressed>().just.push(Action::RadioNext);
        game.hear(1);
        game.0.world_mut().resource_mut::<Pressed>().just.clear();
    };
    turn(&mut game);
    if station(&game).is_empty() {
        // The last station on the dial: "off" comes after it.
        turn(&mut game);
    }
    let heard = game.hear(40);
    for name in ["on_mid", "tyre_roll", "skid", "horn_high", "wind"] {
        assert!(heard.contains(name), "{name} is missing in {heard:?}");
    }
    assert_ne!(station(&game), first);

    // A pause: the engine is held, the radio plays on.
    game.0.world_mut().resource_mut::<Clock>().dt = 0.0;
    assert!(game.hear(10).contains("radio"));
    game.0.world_mut().resource_mut::<Clock>().dt = 0.02;

    game.tell(Crash { car, other: None, speed: 15.0, at: Vec3::X * 3.0 });
    assert!(game.hear(1).contains("metal_hard"));
    game.0.world_mut().entity_mut(me).remove::<Seated>();
    game.0.world_mut().get_mut::<Vehicle>(car).unwrap().seats[0] = None;
    game.0.world_mut().get_mut::<Body>(car).unwrap().velocity = Vec3::ZERO;
    game.tell(GotOut { who: me, car });
    assert!(game.hear(3).contains("shutdown"));
    let after = game.hear(3);
    assert!(!after.contains("radio") && !after.contains("on_mid"), "{after:?}");
    assert_eq!(station(&game), "");
}

#[test]
fn shots_steps_and_the_city_are_heard_without_being_asked_for() {
    let mut game = Game::new();
    let me = game.player();
    game.0.world_mut().resource_mut::<Held>().weapon = "brant".into();
    // Seven pellets are one shot.
    for i in 0..7 {
        game.tell(Fired { by: me, from: Vec3::Y, to: Vec3::new(i as f32 * 0.1, 1.0, -10.0), hit: None });
    }
    let heard = game.hear(1);
    assert!(heard.contains("crack_shotgun") && heard.contains("echo") && heard.contains("stone"), "{heard:?}");
    assert_eq!(game.0.world().resource::<Studio>().stage.count("crack_shotgun"), 1);

    let other = game.person(Vec3::Z * 6.0);
    // Somebody else's gun is known by what is in their hand.
    game.0.world_mut().entity_mut(other).insert(Wields("rifle"));
    game.tell(Fired { by: other, from: Vec3::new(0.0, 1.0, 6.0), to: Vec3::new(-30.0, 1.0, 6.0), hit: None });
    let heard = game.hear(2);
    assert!(heard.contains("crack_rifle") && !heard.contains("crack_pistol"), "{heard:?}");
    game.0.world_mut().get_mut::<Body>(other).unwrap().velocity = Vec3::X * 3.0;
    game.0.world_mut().resource_mut::<Weather>().rain = 1.0;
    let heard = game.hear(80);
    assert!(heard.contains("step_grass") && heard.contains("traffic") && heard.contains("rain"), "{heard:?}");
}

#[test]
fn a_wall_muffles_and_the_volumes_count() {
    let mut game = Game::new();
    game.player();
    let siren = |game: &mut Game, at: Vec3| {
        let car = game.car("linden_saloon", at);
        game.0.world_mut().get_mut::<Vehicle>(car).unwrap().siren = true;
        game.0.update();
        let studio = game.0.world().resource::<Studio>();
        let town = game.0.world().resource::<Town>();
        let way = at + Vec3::Y - studio.ear.at;
        let behind = town.solids.sweep(studio.ear.at, way.normalize(), way.length(), 0.05) < way.length() - 0.8;
        let heard = studio.stage.names().any(|n| n == "siren");
        game.0.world_mut().despawn(car);
        game.0.update();
        (behind, heard)
    };
    assert_eq!(siren(&mut game, Vec3::X * 40.0), (true, true));
    assert_eq!(siren(&mut game, Vec3::X * -40.0), (false, true));
    let mut volumes = Volumes::default();
    volumes.step(3, false);
    assert_eq!((volumes.vehicles, volumes.of(Group::Vehicles)), (0.7, 0.7));
    volumes.vehicles = 0.0;
    game.0.insert_resource(volumes);
    assert_eq!(siren(&mut game, Vec3::X * -40.0), (false, false));
}

#[test]
fn news_wait_for_all_lines_of_a_mission() {
    let mut game = Game::new();
    let (me, car) = (game.player(), game.car("mote_hatch", Vec3::X * -2.0));
    let stations = radio::stations();
    let calm = |t: &f64| stations.iter().map(|s| s.on_air(*t)).all(|air| !air.talk && air.left > 40.0);
    game.0.world_mut().resource_mut::<Studio>().wall = (0..5000).map(|i| 1.798e9 + i as f64 * 10.0).find(calm);
    game.tell(RadioNews { station: "low-tide".into(), text: "The diner got a letter today.".into() });
    game.enter(me, car);
    for text in ["Drive to the pier.", "Do not stop on the way."] {
        game.tell(Say { who: "Ann".into(), text: text.into(), seconds: 6.0, kind: Spoken::Mission });
    }
    assert!(!game.hear(600).contains("jingle"), "the second line is shown until 12 s");
    assert!(game.hear(150).contains("jingle"));
}

#[test]
fn a_loaded_game_does_not_broadcast_news_from_the_previous_game() {
    let mut game = Game::new();
    let (me, car) = (game.player(), game.car("mote_hatch", Vec3::X * -2.0));
    let news = |text: &str| RadioNews { station: "low-tide".into(), text: text.into() };
    game.tell(news("The old story ended."));
    game.hear(2);
    game.tell(Restored);
    game.hear(2);
    game.tell(news("News of this game."));
    game.enter(me, car);
    assert!(game.hear(350).contains("jingle"));
    assert_eq!(game.0.world().resource::<Said>().0, ["News of this game."]);
}

#[test]
fn news_come_when_a_radio_is_heard() {
    const TEXT: &str = "The diner got a letter today.";
    let mut game = Game::new();
    let (me, truck, car) = (game.player(), game.car("army_truck", Vec3::X * 2.0), game.car("mote_hatch", Vec3::X * -2.0));
    let (stations, now) = (radio::stations(), calm());
    game.tell(RadioNews { station: "low-tide".into(), text: TEXT.into() });
    // An army truck has an engine and doors, but no radio.
    game.enter(me, truck);
    let heard = game.hear(60);
    assert!(heard.contains("diesel") && heard.contains("door") && !heard.contains("radio"), "{heard:?}");
    game.0.world_mut().get_mut::<Vehicle>(truck).unwrap().seats[0] = None;
    game.enter(me, car);
    assert!(game.hear(350).contains("jingle"));
    assert_eq!(game.0.world().resource::<Said>().0, [TEXT]);
    assert_eq!(game.0.world().resource::<RadioNow>().title, "News");
    game.hear(500);
    assert_eq!(game.0.world().resource::<Said>().0, [TEXT]);
    let shown = game.0.world().resource::<RadioNow>();
    let station = stations.iter().find(|s| s.name == shown.station).unwrap();
    assert_eq!(shown.title, station.tracks[station.on_air(now).track].title);
}

/// The next break of the station on the radio, a tenth of a second before it begins, and how long it lasts.
fn before_a_break(game: &Game, now: f64) -> f64 {
    let name = &game.0.world().resource::<RadioNow>().station;
    let station = radio::stations().into_iter().find(|s| s.name == *name).unwrap();
    let air = station.on_air(now);
    now + air.left + if air.talk { station.on_air(now + air.left + 0.1).left + 0.1 } else { 0.0 } - 0.1
}

#[test]
fn a_host_speaks_between_two_songs_and_has_heard_what_the_player_did() {
    let mut game = Game::new();
    let (me, car) = (game.player(), game.car("mote_hatch", Vec3::X * -2.0));
    game.enter(me, car);
    assert!(!game.hear(60).contains("host"));
    // Bumps of other cars, and small ones, are nothing.
    let other = game.car("mote_hatch", Vec3::X * 9.0);
    for (car, speed) in [(car, 9.0), (car, 9.0), (car, 2.0), (other, 9.0)] {
        game.tell(Crash { car, other: None, speed, at: Vec3::X * 30.0 });
    }
    game.tell(Crime { kind: CrimeKind::CarTheft, by: other, victim: None, at: Vec3::ZERO });
    game.hear(2);
    let mut wall = calm();
    // The lines of a break as they come on the screen, with what they are about.
    let mut listen = |game: &mut Game| {
        wall = before_a_break(game, wall);
        game.0.world_mut().resource_mut::<Said>().0.clear();
        let mut heard = HashSet::new();
        for _ in 0..160 {
            wall += 0.1;
            game.0.world_mut().resource_mut::<Studio>().wall = Some(wall);
            heard.extend(game.hear(1));
        }
        assert!(heard.contains("host") && heard.contains("radio") && !heard.contains("jingle"), "{heard:?}");
        let texts = game.0.world().resource::<Said>().0.clone();
        let lines = radio::stations().into_iter().flat_map(|s| &hosts::host(&s.id).unwrap().lines).collect::<Vec<_>>();
        let about = |t: &String| lines.iter().find(|l| l.text == *t).map(|l| (l.about, l.of.clone())).expect("a line of a host");
        (texts.iter().map(about).collect::<Vec<_>>(), texts)
    };
    let (about, first) = listen(&mut game);
    assert!(about.len() >= 3 && about.iter().all(|(a, _)| *a != About::Deed), "{first:?}");
    assert!(about.contains(&(About::Sky, "clear".into())), "{first:?}");
    // The third one of the player's own is worth a word, once.
    game.tell(Crash { car, other: None, speed: 9.0, at: Vec3::X * 30.0 });
    let (about, second) = listen(&mut game);
    assert!(about.contains(&(About::Deed, "crashes".into())), "{second:?}");
    game.0.world_mut().resource_mut::<Weather>().rain = 0.9;
    let (about, third) = listen(&mut game);
    assert!(about.contains(&(About::Sky, "storm".into())) && about.iter().all(|(a, _)| *a != About::Deed), "{third:?}");
    assert!(second.iter().all(|t| !first.contains(t) && !third.contains(t)));
}

#[test]
fn the_stations_hear_of_stars_jobs_and_arrests() {
    let mut game = Game::new();
    let me = game.player();
    game.hear(1);
    game.0.world_mut().resource_mut::<Wanted>().stars = 3;
    game.tell(Crime { kind: CrimeKind::Robbery, by: me, victim: None, at: Vec3::ZERO });
    game.hear(1);
    game.tell(MissionEnded { id: "a".into(), won: true });
    game.tell(Alarm { at: Vec3::X * 60.0, kind: AlarmKind::Blast, by: None, reach: 300.0 });
    game.tell(Alarm { at: Vec3::X * 60.0, kind: AlarmKind::Gunshot, by: None, reach: 300.0 });
    game.hear(1);
    let known = |game: &Game| game.0.world().resource::<super::radio::Gossips>().0.known();
    use hosts::Deed::*;
    assert_eq!(known(&game), [Robbery, Chase, Blast, JobDone]);
    game.tell(Setback { arrested: true });
    game.hear(2);
    game.0.world_mut().resource_mut::<Wanted>().stars = 0;
    game.hear(2);
    assert_eq!(known(&game), [Robbery, Blast, JobDone, Arrested]);
}

#[test]
fn boats_swimmers_and_helicopters_sound_like_themselves() {
    let mut game = Game::new();
    let me = game.player();
    let boat = game.car("skerry_speedboat", Vec3::new(700.0, -2.0, 0.0));
    game.0.world_mut().entity_mut(boat).insert(Hum { sound: "bike_low", volume: 0.8, pitch: 1.0 });
    game.0.world_mut().get_mut::<Body>(boat).unwrap().velocity = Vec3::Z * 12.0;
    game.enter(me, boat);
    let heard = game.hear(20);
    assert!(["outboard", "wash", "starter"].into_iter().all(|n| heard.contains(n)), "{heard:?}");
    assert!(["door", "tyre_roll", "idle_a", "bike_low", "radio"].into_iter().all(|n| !heard.contains(n)), "{heard:?}");

    // Overboard, with the head out and then under.
    game.0.world_mut().entity_mut(me).remove::<Seated>();
    game.0.world_mut().despawn(boat);
    let swim = |game: &mut Game, y: f32| {
        let mut body = game.0.world_mut().get_mut::<Body>(me).unwrap();
        (body.at, body.velocity) = (Vec3::new(700.0, y, 0.0), Vec3::X * 1.4);
        game.hear(40);
        game.hear(40)
    };
    let heard = swim(&mut game, -3.46);
    assert!(heard.contains("swim") && !heard.contains("underwater") && !heard.iter().any(|n| n.starts_with("step")), "{heard:?}");
    assert!(swim(&mut game, -6.0).contains("underwater"));

    game.0.world_mut().get_mut::<Body>(me).unwrap().at = Vec3::ZERO;
    let at = Vec3::new(0.0, 60.0, 180.0);
    game.0.world_mut().spawn((Body { at, ..default() }, Hum { sound: "rotor", volume: 1.0, pitch: 1.0 }));
    game.tell(Effect { kind: Fx::Splash, at: Vec3::Z * 5.0, way: Vec3::Y, size: 2.0 });
    game.tell(Alarm { at: Vec3::Z * 60.0, kind: AlarmKind::Siren, by: None, reach: 150.0 });
    game.tell(PlaySound { name: "gasp".into(), at: Some(Vec3::Z), volume: 0.8, pitch: 1.0 });
    // The army's depot tells the radio from its yard and the radio answers: one beep.
    game.tell(PlaySound { name: "scanner".into(), at: Some(Vec3::Z * 60.0), volume: 1.0, pitch: 1.0 });
    game.tell(PlaySound { name: "scanner".into(), at: None, volume: 1.0, pitch: 0.8 });
    // A soldier at the gun of a scout car.
    let (scout, gunner) = (game.car("army_scout", Vec3::Z * 30.0), game.person(Vec3::Z * 30.0));
    game.0.world_mut().entity_mut(gunner).insert((Seated { car: scout, seat: 1 }, Wields("rifle")));
    game.tell(Fired { by: gunner, from: Vec3::new(0.0, 2.0, 30.0), to: Vec3::Y, hit: None });
    let heard = game.hear(8);
    for name in ["rotor_far", "plunge", "alarm", "gasp", "crack_heavy"] {
        assert!(heard.contains(name), "{name} is missing in {heard:?}");
    }
    assert_eq!(game.0.world().resource::<Studio>().stage.count("scanner"), 1);
}

#[test]
fn a_police_boat_has_its_engine_its_siren_and_its_officers_pistols() {
    let mut game = Game::new();
    game.player();
    let at = Vec3::new(0.0, 1.0, 40.0);
    let (boat, helm, officer) = (game.car("harbour_patrol", at), game.person(at), game.person(at));
    // What the water, the police and the joined game write.
    game.0.world_mut().entity_mut(boat).insert(Hum { sound: "diesel", volume: 0.9, pitch: 1.1 });
    game.0.world_mut().get_mut::<Vehicle>(boat).unwrap().siren = true;
    game.0.world_mut().get_mut::<Body>(boat).unwrap().velocity = Vec3::Z * 12.0;
    game.0.world_mut().entity_mut(officer).insert((Seated { car: boat, seat: 1 }, Wields("pistol")));
    game.enter(helm, boat);
    game.tell(Alarm { at, kind: AlarmKind::Siren, by: Some(helm), reach: 160.0 });
    game.tell(PlaySound { name: "scanner".into(), at: None, volume: 1.0, pitch: 1.0 });
    game.tell(Fired { by: officer, from: at + Vec3::Y, to: Vec3::new(2.0, 1.0, 0.0), hit: None });
    let heard = game.hear(12);
    for name in ["diesel", "siren", "scanner", "crack_pistol"] {
        assert!(heard.contains(name), "{name} is missing in {heard:?}");
    }
    // The howl of a guarded place, an army gun and a car's sounds are not among them.
    for name in ["alarm", "crack_heavy", "door", "idle_a"] {
        assert!(!heard.contains(name), "{name} in {heard:?}");
    }
}

#[test]
fn a_musician_plays_their_pieces_and_stops_when_they_stop() {
    let mut game = Game::new();
    game.player();
    // Ten times faster than life.
    game.0.world_mut().resource_mut::<Clock>().dt = 0.2;
    let musician = game.person(Vec3::Z * 6.0);
    game.0.world_mut().entity_mut(musician).insert(Pastime::Guitar);
    let piece = |heard: &HashSet<&str>| heard.iter().filter(|n| n.starts_with("guitar")).count();
    assert_eq!(piece(&game.hear(100)), 1);
    // Hands up: the guitar is gone at once.
    game.0.world_mut().entity_mut(musician).insert(Act::HandsUp);
    game.hear(1);
    assert_eq!(piece(&game.hear(5)), 0);
    game.0.world_mut().entity_mut(musician).insert(Act::Move);
    // A whole piece without anybody who listens, only a passer-by who looks the other way.
    game.person(Vec3::Z * 8.0);
    let heard = game.hear(180);
    assert!(piece(&heard) == 1 && !heard.contains("clapping") && !heard.contains("coins"), "{heard:?}");
    // Two listeners, who look towards -z.
    for x in [-0.5, 0.5] {
        let listener = game.person(Vec3::new(x, 0.0, 9.0));
        game.0.world_mut().get_mut::<Body>(listener).unwrap().yaw = std::f32::consts::PI;
    }
    let (mut heard, mut claps) = (HashSet::new(), 0);
    for _ in 0..250 {
        heard.extend(game.hear(1));
        claps = claps.max(game.0.world().resource::<Studio>().stage.count("clapping"));
    }
    assert!(claps == 2 && heard.contains("coins") && piece(&heard) == 2, "{claps} {heard:?}");
    game.0.world_mut().entity_mut(musician).remove::<Pastime>();
    game.hear(1);
    assert_eq!(piece(&game.hear(50)), 0);
}

#[test]
fn rooms_tanks_finds_and_umbrellas_are_heard() {
    let mut game = Game::new();
    let me = game.player();
    let tones = |heard: &HashSet<&'static str>| heard.iter().copied().filter(|n| n.starts_with("room_")).collect::<Vec<_>>();
    assert_eq!(tones(&game.hear(50)), Vec::<&str>::new());
    let room = |kind: &str, z: f32| Inside { kind: Room::of(kind), low: Vec3::new(-4.0, 0.1, z - 4.0), high: Vec3::new(4.0, 3.5, z + 4.0) };
    // The nearest room is not always the one the player is in.
    game.0.insert_resource(room("Diner", 20.0));
    assert_eq!(tones(&game.hear(50)), Vec::<&str>::new());
    for (kind, tone) in
        [("Diner", "room_diner"), ("Bank", "room_bank"), ("Barber", "room_barber"), ("Garage", "room_garage"), ("Pawn", "room_shop")]
    {
        game.0.insert_resource(room(kind, 0.0));
        game.hear(30);
        assert_eq!(tones(&game.hear(50)), [tone]);
    }
    assert!((0.7..0.9).contains(&game.0.world().resource::<Studio>().ear.shelter));
    game.0.insert_resource(Inside::default());
    game.hear(150);
    assert_eq!(tones(&game.hear(5)), Vec::<&str>::new());

    // Rain on the umbrella of somebody who stands beside.
    let other = game.person(Vec3::X * 2.0);
    game.0.world_mut().entity_mut(other).insert(Pastime::Umbrella { colour: 1 });
    assert!(!game.hear(20).contains("patter"));
    game.0.world_mut().resource_mut::<Weather>().rain = 0.8;
    assert!(game.hear(20).contains("patter"));

    // Under water with held breath, then with the tank.
    let pay = || Pay { amount: 240, why: "a watch".into() };
    game.tell(pay());
    assert!(game.hear(2).contains("cash"));
    game.0.world_mut().get_mut::<Body>(me).unwrap().at = Vec3::new(700.0, -6.0, 0.0);
    game.hear(80);
    assert!(!game.hear(20).contains("breath_tank"));
    game.0.insert_resource(Tank(true));
    game.tell(pay());
    let heard = game.hear(20);
    assert!(heard.contains("breath_tank") && heard.contains("treasure") && !heard.contains("cash"), "{heard:?}");
}

#[test]
fn flares_and_plops_leave_room_for_others() {
    let mut game = Game::new();
    game.player();
    // Six flares without a body, and one that nobody can hear, which came first.
    let flare = |game: &mut Game, z: f32| {
        let hum = Hum { sound: "flare", volume: 1.0, pitch: 1.0 };
        game.0.world_mut().spawn((Transform::from_xyz(0.0, 0.0, z), hum)).id()
    };
    flare(&mut game, 90.0);
    let near: Vec<Entity> = (0..6).map(|i| flare(&mut game, 5.0 + i as f32 * 4.0)).collect();
    let count = |game: &Game, name: &str| game.0.world().resource::<Studio>().stage.count(name);
    assert!(game.hear(5).contains("flare"));
    assert_eq!(count(&game, "flare"), 3);
    // The nearest four burn out: the two behind them are heard instead.
    for e in &near[..4] {
        game.0.world_mut().despawn(*e);
    }
    game.hear(5);
    assert_eq!(count(&game, "flare"), 2);
    for i in 0..8 {
        game.tell(PlaySound { name: "plop".into(), at: Some(Vec3::new(i as f32 * 4.0 - 16.0, 0.0, 6.0)), volume: 1.0, pitch: 1.0 });
    }
    assert!(game.hear(1).contains("plop"));
    assert_eq!(count(&game, "plop"), 3);
}

#[test]
fn every_service_has_its_own_siren_and_the_police_are_always_heard() {
    let mut game = Game::new();
    game.player();
    let send = |game: &mut Game, model: &str, z: f32| {
        let car = game.car(model, Vec3::Z * z);
        game.0.world_mut().get_mut::<Vehicle>(car).unwrap().siren = true;
    };
    send(&mut game, "ambulance_van", 20.0);
    send(&mut game, "fire_engine", 30.0);
    send(&mut game, "tow_truck", 25.0);
    for z in [40.0, 50.0, 60.0] {
        send(&mut game, "police_saloon", z);
    }
    let heard = game.hear(5);
    assert!(["siren_hospital", "siren_fire", "beeper"].into_iter().all(|n| heard.contains(n)), "{heard:?}");
    assert_eq!(game.0.world().resource::<Studio>().stage.count("siren"), 2, "a third police car is one too many");
}

#[test]
fn some_cars_howl_for_their_owner_and_a_roof_is_metal() {
    let mut game = Game::new();
    game.player();
    let cars: Vec<_> = (0..12).map(|i| game.car("saloon", Vec3::new(-12.0 + 2.0 * i as f32, 0.0, -6.0))).collect();
    assert!(!game.hear(3).contains("car_alarm"));
    for car in &cars {
        let mut v = game.0.world_mut().get_mut::<Vehicle>(*car).unwrap();
        (v.horn, v.blinker) = (true, 2);
    }
    let heard = game.hear(3);
    assert!(heard.contains("car_alarm") && heard.contains("horn_dual"), "{heard:?}");
    // The horn beats; the alarm goes on until the beats stop.
    cars.iter().for_each(|car| game.0.world_mut().get_mut::<Vehicle>(*car).unwrap().horn = false);
    assert!(game.hear(25).contains("car_alarm"));
    game.hear(40);
    assert!(!game.hear(2).contains("car_alarm"));

    let walker = game.person(Vec3::new(-12.0, 1.4, -6.0));
    game.0.world_mut().get_mut::<Body>(walker).unwrap().velocity = Vec3::Z * 1.4;
    let heard = game.hear(40);
    assert!(heard.contains("step_metal") && !heard.contains("step_stone"), "{heard:?}");
}

#[test]
fn a_wrecked_car_does_not_howl() {
    let mut game = Game::new();
    game.player();
    let car = game.car("police_saloon", Vec3::Z * 20.0);
    game.0.world_mut().get_mut::<Vehicle>(car).unwrap().siren = true;
    assert!(game.hear(3).contains("siren"));
    // A story that goes on switching the lights of its cars does not know that this one has blown up.
    game.0.world_mut().get_mut::<Vehicle>(car).unwrap().shape = 0.0;
    game.hear(1);
    assert!(!game.hear(3).contains("siren"));
}

#[test]
fn the_nearest_few_hum_and_a_burning_car_has_its_place() {
    let mut game = Game::new();
    game.player();
    let hum = |sound| Hum { sound, volume: 1.0, pitch: 1.0 };
    let held = |game: &Game, e: Entity, part: u8| game.0.world().resource::<Studio>().stage.holds((e.to_bits(), part));
    for i in 0..3 {
        game.0.world_mut().spawn((Transform::from_xyz(0.0, 0.0, 25.0 + i as f32), hum("flare")));
    }
    game.hear(3);
    // One falls at the player's feet: it is that one they hear.
    let here = game.0.world_mut().spawn((Transform::from_xyz(1.0, 0.0, 0.0), hum("flare"))).id();
    game.hear(3);
    assert!(held(&game, here, part::HUM));
    assert_eq!(game.0.world().resource::<Studio>().stage.count("flare"), 3);

    // Six fires on the ground, then a car beside them catches fire, and one far away that nobody hears.
    for i in 0..6 {
        game.0.world_mut().spawn((Body { at: Vec3::new(-10.0, 0.0, i as f32), ..default() }, hum("fire")));
    }
    game.hear(3);
    let burning = [8.0, 150.0].map(|z| game.car("mote_hatch", Vec3::Z * z));
    for car in burning {
        game.0.world_mut().get_mut::<Vehicle>(car).unwrap().on_fire = true;
    }
    game.hear(3);
    assert!(held(&game, burning[0], part::FIRE) && !held(&game, burning[1], part::FIRE));
    assert_eq!(game.0.world().resource::<Studio>().stage.count("fire"), 6);
}

#[test]
fn a_part_of_something_hums_where_it_is_in_the_world() {
    let mut game = Game::new();
    game.player();
    let whole = game.0.world_mut().spawn(Transform::from_xyz(0.0, 0.0, 500.0)).id();
    let hum = Hum { sound: "tram", volume: 1.0, pitch: 1.0 };
    let world = GlobalTransform::from_xyz(0.0, 2.0, 500.0);
    let cabin = game.0.world_mut().spawn((Transform::from_xyz(0.0, 2.0, 0.0), world, hum, ChildOf(whole))).id();
    assert!(!game.hear(3).contains("tram"));
    game.0.world_mut().entity_mut(cabin).insert(GlobalTransform::from_xyz(0.0, 2.0, 20.0));
    assert!(game.hear(3).contains("tram"));
}

/// Measured and written past the test's own capture, so that it stands in the log of the farm. The bounds are wide: other tests run
/// at the same time.
#[test]
fn what_making_and_humming_cost() {
    use std::{io::Write, time::Instant};
    let mut rows: Vec<(f32, usize, &str)> = vec![];
    // The music of a sequence is not there all the time.
    for s in table::SOUNDS.iter().filter(|s| !s.name.starts_with(crate::score::KIND)) {
        let Takes::Made(make) = s.takes else { continue };
        let start = Instant::now();
        let clip = Clip::new(make(), 1, synth::RATE);
        rows.push((start.elapsed().as_secs_f32() * 1e3, clip.samples.len() * 2, s.name));
    }
    let place = |name| rows.iter().position(|r| r.2 == name).unwrap();
    let new = rows[place("silenced")..=place("frogs")].iter().map(|r| r.0).sum::<f32>();
    let (all, bytes) = rows.iter().fold((0.0, 0), |sum, r| (sum.0 + r.0, sum.1 + r.1));
    rows.sort_by(|a, b| b.0.total_cmp(&a.0));

    let frame = |hums: usize| {
        let mut game = Game::new();
        game.player();
        for i in 0..hums {
            let sound = ["fire", "flare", "frogs", "rotor"][i % 4];
            game.0.world_mut().spawn((Transform::from_xyz(0.0, 0.0, 3.0 + i as f32 * 0.3), Hum { sound, volume: 1.0, pitch: 1.0 }));
        }
        game.hear(20);
        let start = Instant::now();
        (0..300).for_each(|_| game.0.update());
        start.elapsed().as_secs_f32() * 1e6 / 300.0
    };
    let (none, many) = (frame(0), frame(60));
    let _ = writeln!(
        std::io::stderr(),
        "[sound] {} made sounds: {all:.0} ms on one thread, {new:.0} ms of it the new ones, {} kB, slowest {:?}; a frame {none:.1} us, with 60 hums {many:.1} us",
        rows.len(),
        bytes / 1000,
        &rows[..4]
    );
    assert!(bytes < 20_000_000 && all < 5_000.0 && many - none < 1_000.0, "{all} ms, {bytes} bytes, {none} to {many} us");
}

#[test]
fn a_meal_is_heard_at_the_next_table_only() {
    let mut game = Game::new();
    game.player();
    let eat = |game: &mut Game, z: f32, act: Act| {
        let guest = game.person(Vec3::Z * z);
        game.0.world_mut().entity_mut(guest).insert((act, Pastime::Meal { table: true }));
    };
    eat(&mut game, 30.0, Act::Sit);
    eat(&mut game, 2.0, Act::Move);
    assert!(!game.hear(5).contains("meal"));
    for z in [2.0, 3.0, 4.0] {
        eat(&mut game, z, Act::Sit);
    }
    assert!(game.hear(5).contains("meal"));
    assert_eq!(game.0.world().resource::<Studio>().stage.count("meal"), 2);
}
