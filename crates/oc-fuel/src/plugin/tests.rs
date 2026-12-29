//! The plugin with a few lines of core and of the economy.

use super::*;
use bevy::ecs::message::Messages;
use oc_city::{collide::World as Solids, export::City};
use std::sync::Arc;

const DT: f32 = 0.05;
/// Brindle Petrol, which opens towards +z.
const HERE: usize = 11;

#[derive(Resource, Default)]
struct Heard {
    paid: Vec<(i64, String)>,
    notices: Vec<String>,
    hints: Vec<String>,
    built: Vec<(String, usize)>,
    blasts: Vec<Blast>,
    crimes: usize,
    alarms: usize,
    /// The best line of the last frame.
    line: String,
    drive: f32,
}
/// What the player holds down.
#[derive(Resource, Default)]
struct Pedal(f32);

fn before(mut line: ResMut<Prompt>, mut clock: ResMut<Clock>) {
    *line = Prompt::default();
    clock.seconds += f64::from(clock.dt);
}
fn small_core(mut cars: Query<&mut Pedals>, player: Query<&Seated, With<Player>>, pedal: Res<Pedal>) {
    if let Ok(s) = player.single()
        && let Ok(mut p) = cars.get_mut(s.car)
    {
        p.drive = pedal.0;
    }
}
fn listens(
    (mut pay, mut notices, mut hints): (MessageReader<Pay>, MessageReader<Notice>, MessageReader<Hint>),
    (mut blocks, mut blasts, mut booms): (MessageReader<Blocks>, MessageReader<Blast>, MessageWriter<Boom>),
    (mut crimes, mut alarms): (MessageReader<Crime>, MessageReader<Alarm>),
    (mut wallet, line, mut pressed): (ResMut<Wallet>, Res<Prompt>, ResMut<Pressed>),
    cars: Query<&Pedals>,
    mut heard: ResMut<Heard>,
) {
    for p in pay.read() {
        wallet.cash += p.amount;
        heard.paid.push((p.amount, p.why.clone()));
    }
    heard.notices.extend(notices.read().map(|n| n.text.clone()));
    heard.hints.extend(hints.read().map(|h| h.id.clone()));
    heard.built.extend(blocks.read().map(|b| (b.key.clone(), b.blocks.len())));
    for b in blasts.read() {
        heard.blasts.push(*b);
        booms.write(Boom { at: b.at, by: b.by, size: b.size });
    }
    heard.crimes += crimes.read().count();
    heard.alarms += alarms.read().count();
    heard.line.clone_from(&line.text);
    heard.drive = cars.iter().map(|p| p.drive).fold(0.0, |a, b| if b == 0.0 { a } else { b });
    pressed.just.clear();
}

struct Game {
    app: App,
    me: Entity,
}
impl Game {
    fn new(at: Vec2) -> Game {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.add_message::<Pay>().add_message::<Notice>().add_message::<Hint>().add_message::<PlaySound>().add_message::<Effect>();
        app.add_message::<Alarm>().add_message::<Crime>().add_message::<Fired>().add_message::<Saving>().add_message::<Restored>();
        app.add_message::<MissionStarted>().add_message::<MissionEnded>();
        use Phase::*;
        app.configure_sets(Update, (Input, Think, Move, Contact, React, Show).chain());
        app.init_resource::<Blips>().init_resource::<Heard>().init_resource::<Pedal>().init_resource::<SaveParts>();
        app.init_resource::<Prompt>().init_resource::<Pressed>();
        app.insert_resource(Wallet { cash: 500, ..default() });
        app.insert_resource(Clock { seconds: 0.0, dt: DT, day: 1, hour: 14.0 });
        let city = City { tiles: Vec::new(), parking: Vec::new(), spawn: [0.0; 3], spawn_yaw: 0.0 };
        app.insert_resource(Town { city: Arc::new(city), solids: Arc::new(Solids::from_boxes(Vec::new())), folder: "no".into() });
        app.add_plugins(FuelPlugin);
        app.add_systems(Update, before.in_set(Input));
        app.add_systems(Update, small_core.in_set(Think));
        app.add_systems(Update, listens.in_set(Show));
        let me = app.world_mut().spawn((Player, Act::Move, Body { at: Vec3::new(at.x, 0.2, at.y), ..default() })).id();
        let mut game = Game { app, me };
        game.run(0.1);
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
    fn cash(&self) -> i64 {
        self.app.world().resource::<Wallet>().cash
    }
    fn gauge(&self) -> Option<f32> {
        self.app.world().resource::<Gauge>().0
    }
    fn car(&mut self, model: &str, at: Vec2) -> Entity {
        let v = Vehicle { model: model.into(), shape: 1.0, ..default() };
        let body = Body { at: Vec3::new(at.x, 0.0, at.y), half: Vec3::new(0.9, 0.75, 2.2), ..default() };
        self.app.world_mut().spawn((v, body, Pedals::default(), Owner("core"))).id()
    }
    /// The player sits at the wheel, and a frame or two go by.
    fn sit(&mut self, car: Entity) {
        let at = self.app.world().get::<Body>(car).unwrap().at;
        self.app.world_mut().entity_mut(self.me).insert(Seated { car, seat: 0 });
        self.app.world_mut().get_mut::<Body>(self.me).unwrap().at = at;
        self.run(0.15);
    }
    fn walk(&mut self, to: Vec2) {
        self.app.world_mut().entity_mut(self.me).remove::<Seated>();
        self.app.world_mut().get_mut::<Body>(self.me).unwrap().at = Vec3::new(to.x, 0.2, to.y);
        self.run(0.1);
    }
    fn litres(&self, car: Entity) -> Option<f32> {
        self.app.world().get::<Tank>(car).map(|t| t.litres)
    }
    fn set(&mut self, car: Entity, litres: f32) {
        self.app.world_mut().get_mut::<Tank>(car).unwrap().litres = litres;
    }
    fn speed(&mut self, car: Entity, speed: f32) {
        self.app.world_mut().get_mut::<Body>(car).unwrap().velocity = Vec3::Z * speed;
    }
    fn tap(&mut self) {
        self.app.world_mut().resource_mut::<Pressed>().just.push(Action::Interact);
        self.run(DT);
    }
    fn stalls(&self, car: Entity) -> bool {
        self.app.world().get::<Stalled>(car).is_some()
    }
}
fn away() -> Vec2 {
    Vec2::new(300.0, 300.0)
}
/// Beside the first pump, where a car stands to fill up.
fn lane() -> Vec2 {
    STATIONS[HERE].point(1.6, 6.0)
}

#[test]
fn stations_are_on_the_map_as_long_as_cars_need_fuel() {
    let mut g = Game::new(away());
    let marks = |g: &Game| g.app.world().resource::<Blips>().0.values().filter(|b| b.icon == BlipIcon::Fuel).count();
    assert_eq!((marks(&g), g.heard().built.len()), (14, 14));
    let car = g.car("mote_hatch", away());
    g.sit(car);
    assert!(g.gauge().is_some());
    g.set(car, 0.0);
    g.run(0.2);
    assert!(g.stalls(car));
    g.app.insert_resource(Uses(false));
    g.run(0.2);
    assert_eq!((marks(&g), g.gauge(), g.stalls(car)), (0, None, false));
    g.app.insert_resource(Pedal(1.0));
    g.run(0.2);
    assert_eq!(g.heard().drive, 1.0, "every car goes without it");
}

#[test]
fn only_what_the_player_drives_burns_fuel() {
    let mut g = Game::new(away());
    let (mine, other) = (g.car("mote_hatch", away()), g.car("mote_hatch", away() + Vec2::X * 9.0));
    g.speed(other, 20.0);
    g.sit(mine);
    let first = g.litres(mine).unwrap();
    assert!((14.0..38.1).contains(&first), "what somebody left in it: {first}");
    g.speed(mine, 20.0);
    g.run(5.0);
    let used = first - g.litres(mine).unwrap();
    // 100 m at 0.7 of 0.43 l/km.
    assert!((0.02..0.06).contains(&used), "{used}");
    assert_eq!(g.litres(other), None);
    // A mission is hard enough.
    g.send(MissionStarted { id: "m".into() });
    g.run(0.1);
    let then = g.litres(mine);
    g.run(3.0);
    assert_eq!(g.litres(mine), then);
    g.send(MissionEnded { id: "m".into(), won: true });
    g.run(1.0);
    assert!(g.litres(mine) < then);
}

#[test]
fn fuel_stays_exempt_across_the_finale_handoff() {
    let mut g = Game::new(away());
    let car = g.car("mote_hatch", away());
    g.sit(car);
    g.speed(car, 20.0);
    g.send(MissionStarted { id: "the-ledger".into() });
    g.run(0.1);
    let fuel = g.litres(car).unwrap();
    g.send(MissionEnded { id: "the-ledger".into(), won: true });
    g.send(MissionStarted { id: "fine-print".into() });
    g.run(3.0);
    assert_eq!(g.litres(car), Some(fuel));
    g.send(MissionEnded { id: "fine-print".into(), won: true });
    g.run(1.0);
    assert!(g.litres(car).unwrap() < fuel);
}

#[test]
fn bicycles_horses_and_lent_cars_have_no_tank() {
    let mut g = Game::new(away());
    let bicycle = g.car("tallow_city", away());
    let horse = g.car("horse", away());
    g.app.world_mut().entity_mut(horse).insert(OffRoad::Horse);
    let lent = g.car("mote_hatch", away());
    g.app.world_mut().entity_mut(lent).insert(Owner("missions"));
    let story = g.car("mote_hatch", away());
    g.app.world_mut().get_mut::<Vehicle>(story).unwrap().keeper = Keeper::Story;
    for car in [bicycle, horse, lent, story] {
        g.sit(car);
        assert_eq!((g.litres(car), g.gauge()), (None, None));
    }
    // Whoever only rides along looks at no gauge.
    let car = g.car("mote_hatch", away());
    g.app.world_mut().entity_mut(g.me).insert(Seated { car, seat: 1 });
    g.run(0.2);
    assert_eq!((g.litres(car), g.gauge()), (None, None));
}

#[test]
fn a_warning_comes_once_and_an_empty_car_only_brakes() {
    let mut g = Game::new(away());
    let car = g.car("mote_hatch", away());
    g.sit(car);
    g.app.insert_resource(Pedal(1.0));
    g.set(car, 5.0);
    g.run(1.0);
    assert_eq!(g.heard().notices.len(), 1);
    assert!(g.heard().notices[0].starts_with("Low on fuel · Brindle Petrol is "), "{:?}", g.heard().notices);
    assert_eq!((g.heard().hints.as_slice(), g.heard().drive), (["fuel-low".to_owned()].as_slice(), 1.0));
    g.speed(car, 8.0);
    g.set(car, 0.0);
    g.run(1.0);
    assert_eq!((g.heard().notices.len(), g.heard().drive, g.stalls(car), g.gauge()), (2, 0.0, true, Some(0.0)));
    g.app.insert_resource(Pedal(-1.0));
    g.run(0.1);
    assert_eq!(g.heard().drive, -1.0);
    assert!(g.heard().line.is_empty(), "no pump is near");
}

#[test]
fn filling_up_at_a_pump_from_the_seat() {
    let mut g = Game::new(away());
    let car = g.car("mote_hatch", lane());
    g.sit(car);
    g.set(car, 10.0);
    g.run(0.1);
    assert_eq!(g.heard().line, "E  FILL UP · $0.54 A LITRE");
    g.tap();
    g.run(1.0);
    assert!(g.heard().line.starts_with("E  STOP · "), "{}", g.heard().line);
    assert_eq!(g.cash(), 500, "one pays at the end");
    g.run(6.0);
    assert!((g.litres(car).unwrap() - 40.0).abs() < 0.05);
    assert_eq!(g.heard().paid, [(-17, "Fuel · 30 L".to_owned())]);
    assert!(g.heard().line.is_empty(), "it is full: {}", g.heard().line);
    // Again, but stopped half way with the same key.
    g.set(car, 10.0);
    g.run(0.1);
    g.tap();
    g.run(1.0);
    g.tap();
    g.run(0.2);
    assert_eq!(g.heard().paid.len(), 2);
    assert!((14.0..20.0).contains(&g.litres(car).unwrap()));
    // And who drives off pays for what is in it.
    g.tap();
    g.run(1.0);
    g.speed(car, 3.0);
    g.run(0.2);
    assert!(g.heard().paid.len() == 3 && g.heard().paid[2].0 < 0);
}

#[test]
fn whoever_works_on_a_car_at_the_station_mends_engine_and_tyres_only() {
    let pump = STATIONS[HERE].pump(0);
    let mut g = Game::new(pump + Vec2::X * 3.4);
    let car = g.car("mote_hatch", pump + Vec2::X * 2.0);
    g.run(0.1);
    assert!(!g.heard().line.contains("FIX"), "nothing is wrong with it");
    g.app.world_mut().entity_mut(car).insert(Ails { engine: 0.5, flats: 1 });
    g.run(0.1);
    assert_eq!(g.heard().line, "HOLD E  FIX ENGINE AND TYRES · $35");
    let mended = |g: &mut Game| g.app.world_mut().resource_mut::<Messages<Mend>>().drain().count();
    g.app.world_mut().resource_mut::<Pressed>().down.push(Action::Interact);
    g.run(2.0);
    assert!(g.app.world().resource::<Fixing>().0.is_some_and(|f| f > 0.3 && f < 0.5));
    // Letting go begins it all over.
    g.app.world_mut().resource_mut::<Pressed>().down.clear();
    g.run(0.1);
    assert_eq!((g.app.world().resource::<Fixing>().0, mended(&mut g), g.cash()), (None, 0, 500));
    g.app.world_mut().resource_mut::<Pressed>().down.push(Action::Interact);
    let mut count = 0;
    for _ in 0..104 {
        g.run(DT);
        count += mended(&mut g);
        if count > 0 {
            g.app.world_mut().entity_mut(car).insert(Ails::default());
        }
    }
    assert_eq!((count, g.cash()), (1, 465));
}

#[test]
fn parts_always_cost_less_than_the_workshop() {
    assert_eq!(crate::serve::parts(0.0, 0), None);
    assert!(crate::serve::parts(1.0, 4).unwrap() < 90);
}

#[test]
fn a_can_helps_a_car_that_stopped_elsewhere() {
    let mut g = Game::new(away());
    let car = g.car("mote_hatch", away());
    g.sit(car);
    g.set(car, 0.0);
    g.run(0.2);
    let pump = STATIONS[HERE].point(4.0, 5.2);
    g.walk(pump - Vec2::X);
    assert_eq!(g.heard().line, "E  BUY A CAN OF FUEL · $12");
    g.tap();
    g.run(0.1);
    assert_eq!((g.cash(), g.app.world().resource::<Can>().0), (488, true));
    assert!(g.heard().line.is_empty(), "one is enough to carry");
    g.walk(away() + Vec2::X * 1.8);
    assert_eq!(g.heard().line, "HOLD E  POUR THE CAN IN");
    g.app.world_mut().resource_mut::<Pressed>().down.push(Action::Interact);
    g.run(1.0);
    assert!(g.app.world().resource::<Pouring>().0.is_some_and(|p| p > 0.2 && p < 0.5) && g.stalls(car));
    // Letting go spoils nothing but the time.
    g.app.world_mut().resource_mut::<Pressed>().down.clear();
    g.run(0.1);
    assert_eq!(g.app.world().resource::<Pouring>().0, None);
    g.app.world_mut().resource_mut::<Pressed>().down.push(Action::Interact);
    g.run(3.3);
    assert_eq!((g.litres(car), g.stalls(car), g.app.world().resource::<Can>().0), (Some(10.0), false, false));
    g.app.insert_resource(Pedal(1.0));
    g.sit(car);
    assert_eq!(g.heard().drive, 1.0);
}

#[test]
fn nobody_owes_the_station_anything() {
    let mut g = Game::new(away());
    let car = g.car("mote_hatch", lane());
    g.sit(car);
    g.set(car, 10.0);
    g.app.insert_resource(Wallet { cash: 5, ..default() });
    g.run(0.1);
    g.tap();
    g.run(4.0);
    assert_eq!((g.cash(), g.heard().line.as_str()), (0, "NO MONEY FOR FUEL"));
    assert!((g.litres(car).unwrap() - 19.26).abs() < 0.1);
    g.walk(STATIONS[HERE].point(10.0, 5.2) - Vec2::Y * 1.2);
    assert_eq!(g.heard().line, "A CAN OF FUEL COSTS $12");
}

#[test]
fn own_cars_keep_what_is_in_them_in_the_garage_and_in_a_save() {
    let mut g = Game::new(away());
    g.app.insert_resource(Fleet(vec![3]));
    let car = g.car("mote_hatch", away());
    g.app.world_mut().entity_mut(car).insert(Own(3));
    g.run(0.1);
    assert_eq!(g.litres(car), Some(40.0), "a new one is full");
    g.set(car, 21.26);
    g.run(0.1);
    // It goes into the garage, and comes out as another entity.
    g.app.world_mut().despawn(car);
    g.run(0.2);
    let car = g.car("mote_hatch", away());
    g.app.world_mut().entity_mut(car).insert(Own(3));
    g.run(0.1);
    assert_eq!(g.litres(car), Some(21.26));
    g.send(Saving);
    g.run(0.1);
    let saved = g.app.world().resource::<SaveParts>().0.get("fuel").cloned().unwrap();
    assert_eq!(saved, serde_json::json!({ "tanks": { "3": 21.3 } }));
    g.set(car, 4.0);
    g.run(0.1);
    g.send(Restored);
    g.run(0.2);
    assert!((g.litres(car).unwrap() - 21.3).abs() < 1e-3);
    // Sold: whatever gets the number next is full.
    g.app.insert_resource(Fleet(Vec::new()));
    g.app.world_mut().despawn(car);
    g.run(0.1);
    g.send(Saving);
    g.run(0.1);
    assert!(!g.app.world().resource::<SaveParts>().0.contains_key("fuel"));
}

#[test]
fn a_pump_that_is_shot_twice_blows_up_and_the_station_shuts() {
    let mut g = Game::new(STATIONS[HERE].middle() + Vec2::Y * 25.0);
    let (me, at) = (g.me, STATIONS[HERE].box_of(3));
    let shot = Fired { by: me, from: at + Vec3::Z * 20.0, to: at + Vec3::Z * 0.27, hit: None };
    g.send(shot);
    g.run(0.5);
    assert_eq!((g.heard().crimes, g.heard().alarms, g.heard().blasts.len()), (1, 0, 0));
    g.send(shot);
    g.run(0.5);
    assert_eq!((g.heard().crimes, g.heard().alarms), (1, 1), "one crime, and people run");
    assert_eq!(g.heard().hints, ["pump-fire"]);
    g.run(30.0);
    assert_eq!(g.heard().blasts.len(), 3);
    assert!(g.heard().blasts.iter().all(|b| b.by == Some(me) && b.size == 1.0));
    assert!(g.heard().built.iter().any(|b| b.0 == "fuel/brindle-petrol/soot" && b.1 == 6));
    let car = g.car("mote_hatch", lane());
    g.sit(car);
    g.set(car, 5.0);
    g.run(0.1);
    assert_eq!(g.heard().line, "SHUT AFTER THE FIRE");
    // Another game has no soot in it.
    g.send(Restored);
    g.run(0.2);
    assert_eq!(g.heard().built.last(), Some(&("fuel/brindle-petrol/soot".to_owned(), 0)));
}
