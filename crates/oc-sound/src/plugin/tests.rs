use super::*;
use bevy::time::TimeUpdateStrategy;
use oc_city::collide::{Kind, Obb, World as Solids};
use oc_city::export::{Bounds, City, Rect, Tile};

/// A game without a window, a graphics card or a sound device: only our plugin, muted, in an empty town with one long wall.
struct Game(App);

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
        app.insert_resource(Muted).add_plugins(SoundPlugin);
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
