use super::*;
use bevy::time::TimeUpdateStrategy;
use oc_city::collide::{Kind, Obb, World as Solids};
use oc_city::export::{Bounds, City, Rect, Tile};

mod levels;

/// A game without a window, a graphics card or a sound device: only our plugin, muted, in an empty town with one long wall.
struct Game(App);

/// All words on the screen so far.
#[derive(Resource, Default)]
struct Said(Vec<String>);

/// Asphalt round the middle, grass from z = 5 on.
fn road() -> Tile {
    Tile {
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
        let sings = |t: &f64| stations.iter().map(|s| s.on_air(*t)).all(|air| air.line.is_none() && air.left > 30.0);
        (0..5000).map(|i| 1.798e9 + i as f64 * 10.0).find(sings).unwrap()
    })
}

impl Game {
    fn new() -> Game {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins).insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(20)));
        app.add_message::<PlaySound>().add_message::<Effect>().add_message::<Struck>().add_message::<Fired>();
        app.add_message::<Alarm>().add_message::<Pay>().add_message::<Notice>().add_message::<Say>();
        app.add_message::<MissionStarted>().add_message::<MissionEnded>().add_message::<Setback>();
        app.add_message::<GotIn>().add_message::<GotOut>().add_message::<Crash>();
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
    let calm = |t: &f64| stations.iter().map(|s| s.on_air(*t)).all(|air| air.line.is_none() && air.left > 40.0);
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
fn every_service_has_its_own_siren_and_two_are_enough() {
    let mut game = Game::new();
    game.player();
    let send = |game: &mut Game, model: &str, z: f32| {
        let car = game.car(model, Vec3::Z * z);
        game.0.world_mut().get_mut::<Vehicle>(car).unwrap().siren = true;
    };
    send(&mut game, "ambulance_van", 20.0);
    send(&mut game, "fire_engine", 30.0);
    send(&mut game, "tow_truck", 25.0);
    send(&mut game, "police_saloon", 40.0);
    let heard = game.hear(5);
    assert!(["siren_hospital", "siren_fire", "beeper"].into_iter().all(|n| heard.contains(n)), "{heard:?}");
    assert!(!heard.contains("siren"), "the third siren is one too many: {heard:?}");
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
