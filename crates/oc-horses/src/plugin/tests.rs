//! The plugin with a stand-in for core: the grounds of the stable, somebody who makes people, and the player.

use super::*;
use crate::places::solids;
use oc_city::export::City;
use std::sync::Arc;

const FRAME: f32 = 1.0 / 30.0;

#[derive(Resource, Default)]
struct Told {
    paid: Vec<i64>,
    on: Vec<GotIn>,
    off: Vec<GotOut>,
    thrown: Vec<Thrown>,
    hurt: usize,
    crimes: usize,
}

fn listen(
    mut told: ResMut<Told>,
    mut paid: MessageReader<Pay>,
    mut on: MessageReader<GotIn>,
    mut off: MessageReader<GotOut>,
    mut thrown: MessageReader<Thrown>,
    mut hurt: MessageReader<Hurt>,
    mut crimes: MessageReader<Crime>,
) {
    told.paid.extend(paid.read().map(|p| p.amount));
    told.on.extend(on.read());
    told.off.extend(off.read());
    told.thrown.extend(thrown.read());
    told.hurt += hurt.read().count();
    told.crimes += crimes.read().count();
}

/// Core's part: time goes on, people are made and change their owner.
fn core(
    mut clock: ResMut<Clock>,
    (mut make, mut release): (MessageReader<MakePerson>, MessageReader<Release>),
    mut commands: Commands,
    mut prompt: ResMut<Prompt>,
) {
    clock.dt = FRAME;
    clock.seconds += f64::from(FRAME);
    *prompt = Prompt::default();
    for p in make.read() {
        let (body, person) = (Body { at: p.at, yaw: p.yaw, ..default() }, Person { role: p.role, seed: p.seed });
        commands.entity(p.entity).insert((body, person, Owner(p.owner), Walk::default(), Act::Move, Motion::Free));
    }
    for r in release.read() {
        commands.entity(r.entity).insert(Owner(r.to));
    }
}

/// Midday, and the player stands there.
fn game(at: Vec3) -> (App, Entity) {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.configure_sets(Update, (Phase::Think, Phase::Move, Phase::React, Phase::Show).chain());
    app.add_message::<MakePerson>().add_message::<Release>().add_message::<PlaySound>().add_message::<Effect>();
    app.add_message::<Notice>().add_message::<Say>().add_message::<Hurt>().add_message::<Alarm>().add_message::<Fired>();
    app.add_message::<Crash>().add_message::<Struck>().add_message::<Crime>().add_message::<Pay>().add_message::<Teleport>();
    app.add_message::<GetIn>().add_message::<GotIn>().add_message::<GetOut>().add_message::<GotOut>();
    app.add_message::<MissionStarted>().add_message::<Setback>().add_message::<Saving>().add_message::<Restored>();
    app.init_resource::<Clock>().init_resource::<Prompt>().init_resource::<Pressed>().init_resource::<Menu>();
    app.init_resource::<Blips>().init_resource::<SaveParts>().init_resource::<Told>();
    app.insert_resource(Wallet { cash: 5000 });
    app.world_mut().resource_mut::<Clock>().hour = 12.0;
    // Away from the barn, so that nothing is seen to appear.
    app.insert_resource(View { eye: at + Vec3::Y * 2.0, forward: Vec3::X });
    let mut world = Solids::default();
    world.add(solids());
    let city = City { tiles: vec![], parking: vec![], spawn: [0.0; 3], spawn_yaw: 0.0 };
    app.insert_resource(Town { city: Arc::new(city), solids: Arc::new(world), folder: "nowhere".into() });
    app.add_plugins(HorsesPlugin).add_systems(Update, (core.before(Phase::Think), listen.in_set(Phase::Show)));
    let body = Body { at, ..default() };
    let hero = (Player, body, Person { role: Role::Player, seed: 0 }, Act::Move, Motion::Free, Walk::default(), Owner("core"));
    let hero = app.world_mut().spawn(hero).id();
    (app, hero)
}

fn run(app: &mut App, seconds: f32) {
    (0..(seconds / FRAME).ceil() as usize).for_each(|_| app.update());
}
fn press(app: &mut App, keys: &[Action]) {
    let mut pressed = app.world_mut().resource_mut::<Pressed>();
    (pressed.just, pressed.down) = (keys.to_vec(), keys.to_vec());
    app.update();
    let mut pressed = app.world_mut().resource_mut::<Pressed>();
    (pressed.just, pressed.down) = (vec![], vec![]);
    app.update();
}
fn of(app: &App, slot: usize) -> Entity {
    app.world().resource::<Stable>().slots[slot].expect("no such horse")
}
fn mount(app: &App, e: Entity) -> &Mount {
    app.world().get::<Mount>(e).expect("no horse")
}
fn told(app: &App) -> &Told {
    app.world().resource::<Told>()
}
/// A horse that nobody owns, away from everything, with the player beside it.
fn meadow() -> (App, Entity, Entity) {
    let at = Vec3::new(-300.0, 0.0, 880.0);
    let (mut app, hero) = game(at);
    let looks = Looks { build: Build::Riding, coat: crate::breed::Coat::Bay, cloth: 0 };
    let e = app.world_mut().spawn(horse(looks, "TEST", at + Vec3::X * 1.2, 0.0, Keeper::Nobody, "test")).id();
    app.update();
    (app, hero, e)
}
fn sits(app: &App, who: Entity) -> Option<Entity> {
    app.world().get::<Seated>(who).map(|s| s.car)
}

#[test]
fn one_gets_on_rides_and_gets_off_beside_the_horse() {
    let (mut app, hero, e) = meadow();
    app.update();
    assert!(app.world().resource::<Prompt>().text.starts_with("F  RIDE TEST"), "{}", app.world().resource::<Prompt>().text);
    press(&mut app, &[Action::EnterCar]);
    assert_eq!((sits(&app, hero), told(&app).on.len()), (Some(e), 1));
    assert!(app.world().get::<Rider>(hero).is_some() && app.world().get::<Act>(hero) == Some(&Act::Sit));

    app.world_mut().get_mut::<Pedals>(e).unwrap().drive = 1.0;
    run(&mut app, 4.0);
    let (rider, horse) = (*app.world().get::<Body>(hero).unwrap(), *app.world().get::<Body>(e).unwrap());
    assert!(horse.at.z > 890.0 && horse.velocity.z > 7.0, "{horse:?}");
    // Above its back, wherever it goes.
    assert!(flat(rider.at).distance(flat(horse.at)) < 0.6 && rider.at.y > 0.4 && rider.at.y < 1.4, "{rider:?} {horse:?}");
    assert!(app.world().resource::<Gauge>().0.as_ref().is_some_and(|g| g.0.starts_with("TEST")));

    // At speed the horse stops first.
    app.world_mut().write_message(GetOut { who: hero, dive: false });
    app.update();
    assert_eq!(sits(&app, hero), Some(e));
    run(&mut app, 4.5);
    assert_eq!((sits(&app, hero), told(&app).off.len(), told(&app).thrown.len()), (None, 1, 0));
    let (at, m) = (app.world().get::<Body>(hero).unwrap().at, mount(&app, e));
    assert!((0.3..1.2).contains(&m.horse.gap(flat(at))) && at.y.abs() < 0.01, "{at}");
    assert!(app.world().get::<Rider>(hero).is_none() && app.world().get::<Act>(hero) == Some(&Act::Move));
}

#[test]
fn whoever_rolls_off_at_speed_flies_and_one_that_is_struck_too() {
    let (mut app, hero, e) = meadow();
    press(&mut app, &[Action::EnterCar]);
    app.world_mut().get_mut::<Pedals>(e).unwrap().drive = 1.0;
    run(&mut app, 4.0);
    app.world_mut().write_message(GetOut { who: hero, dive: true });
    run(&mut app, 0.1);
    let t = told(&app);
    assert!(sits(&app, hero).is_none() && t.off.len() == 1);
    assert!(matches!(t.thrown[..], [Thrown { who, change, .. }] if who == hero && change.z > 4.0), "{:?}", t.thrown);

    // A car runs into a horse with somebody on it.
    let (mut app, hero, e) = meadow();
    press(&mut app, &[Action::EnterCar]);
    let at = mount(&app, e).horse.at;
    let car = Body { at: at - Vec3::X * 2.2, yaw: std::f32::consts::FRAC_PI_2, velocity: Vec3::X * 12.0, half: Vec3::new(0.9, 0.7, 2.2) };
    app.world_mut().spawn((car, Vehicle::default(), Owner("traffic")));
    run(&mut app, 0.1);
    assert!(matches!(mount(&app, e).horse.doing, Doing::Down(_)));
    assert!(sits(&app, hero).is_none() && told(&app).thrown.len() == 1 && told(&app).hurt == 1);
    // It is stunned, and gets up.
    app.world_mut()
        .query::<(&mut Body, &Owner)>()
        .iter_mut(app.world_mut())
        .filter(|b| b.1.0 == "traffic")
        .for_each(|mut b| b.0.at.x -= 90.0);
    run(&mut app, 9.0);
    assert_eq!(mount(&app, e).horse.doing, Doing::Goes);
}

#[test]
fn a_shot_near_by_frightens_and_one_that_hits_only_stuns() {
    let (mut app, hero, e) = meadow();
    let at = mount(&app, e).horse.at;
    let shot = |from: Vec3, hit: Option<Entity>| Fired { by: hero, from, to: at + Vec3::Y, hit };
    app.world_mut().write_message(shot(at + Vec3::X * 6.0, None));
    run(&mut app, 2.0);
    let ran = mount(&app, e).horse;
    assert!(ran.at.x < at.x - 1.0 && ran.wild(), "{}", ran.at);
    app.world_mut().write_message(shot(ran.at + Vec3::X * 6.0, Some(e)));
    run(&mut app, 0.2);
    assert!(matches!(mount(&app, e).horse.doing, Doing::Down(_)));
    run(&mut app, 9.0);
    assert!(app.world().get_entity(e).is_ok() && mount(&app, e).horse.lies == 0.0);
    // It belongs to nobody, so nobody was robbed.
    assert_eq!(told(&app).crimes, 0);
}

#[test]
fn by_day_all_are_there_and_the_riders_ride() {
    let (mut app, _) = game(GATE);
    run(&mut app, 1.0);
    let stable = app.world().resource::<Stable>();
    // Those of the trail only where the player is near enough.
    assert!(stable.slots[..RIDERS].iter().all(Option::is_some) && stable.keeper.is_some());
    for i in 0..HORSES - RIDERS {
        let (Some(horse), Some(who)) = (stable.slots[RIDERS + i], stable.riders[i]) else { continue };
        assert_eq!(sits(&app, who), Some(horse));
        assert!(app.world().get::<Guide>(horse).is_some());
    }
    assert!(app.world().resource::<Blips>().0.contains_key("horses.stable"));
    // Those that graze go out one by one, and home again at night.
    let task = |app: &App, slot: usize| mount(app, of(app, slot)).mind.task;
    assert!(matches!(task(&app, 1), Task::Grazes(_)) && matches!(task(&app, 0), Task::Home(..)));
    app.world_mut().resource_mut::<Clock>().hour = 23.0;
    run(&mut app, 120.0);
    for slot in 0..RIDERS {
        assert!(matches!(task(&app, slot), Task::Home(..)), "{slot} {:?} at {}", task(&app, slot), mount(&app, of(&app, slot)).horse.at);
    }
    // And far away nobody is left.
    let mut all = app.world_mut().query::<&mut Body>();
    all.iter_mut(app.world_mut()).filter(|b| b.at == GATE).for_each(|mut b| b.at.x = 0.0);
    run(&mut app, 1.2);
    assert!(app.world().resource::<Stable>().slots.iter().all(Option::is_none));
    assert_eq!(app.world_mut().query::<&Mount>().iter(app.world()).count(), 0);
}

#[test]
fn a_horse_is_bought_named_brought_and_saved() {
    let (mut app, hero) = game(KEEPER.0 + Vec3::X * 1.5);
    run(&mut app, 0.5);
    assert_eq!(app.world().resource::<Prompt>().text, "E  TALK TO DOT ABOUT HORSES");
    press(&mut app, &[Action::Interact]);
    let menu = |app: &App| app.world().resource::<Menu>().clone();
    assert!(menu(&app).owner == OWNER && app.world().resource::<Pressed>().focus == Focus::Menu);
    // To a row by its text, and choose it.
    let choose = |app: &mut App, text: &str| {
        let now = menu(app);
        let to = now.rows.iter().position(|r| r.text.contains(text)).unwrap_or_else(|| panic!("no {text} in {:?}", now.rows));
        (0..(to + now.rows.len() - now.chosen) % now.rows.len()).for_each(|_| press(app, &[Action::Down]));
        press(app, &[Action::Accept]);
    };
    choose(&mut app, "BUY A HORSE");
    choose(&mut app, "ALIBI");
    assert_eq!(told(&app).paid, [-3400]);
    choose(&mut app, "PLAN B");
    let book = app.world().resource::<Stable>().book.clone();
    assert_eq!((book.name(3), book.own.unwrap().slot), ("PLAN B", 3));
    let e = of(&app, 3);
    assert_eq!((app.world().get::<Vehicle>(e).unwrap().keeper, mount(&app, e).name), (Keeper::Player, "PLAN B"));
    choose(&mut app, "GOODBYE");
    assert!(menu(&app).owner.is_empty() && app.world().resource::<Pressed>().focus == Focus::Game);

    // It comes to the rail in the yard.
    run(&mut app, 45.0);
    let at = mount(&app, e).horse.at;
    assert!(at.distance(RAIL[0].0) < 0.8, "{at}");

    // Left out there, it is there after a save.
    app.world_mut().write_message(Saving);
    app.update();
    let part = app.world().resource::<SaveParts>().0[KEY].clone();
    app.world_mut().resource_mut::<Stable>().book = Book::default();
    app.world_mut().write_message(Restored);
    run(&mut app, 1.0);
    let new = of(&app, 3);
    assert!(new != e && app.world().get_entity(e).is_err());
    assert_eq!((mount(&app, new).name, app.world().get::<Vehicle>(new).unwrap().keeper), ("PLAN B", Keeper::Player));
    assert!(mount(&app, new).horse.at.distance(at) < 0.5, "{}", mount(&app, new).horse.at);
    assert!(part.get("rent").is_none() && app.world().get_entity(hero).is_ok());
}

#[test]
fn a_rented_horse_comes_to_the_whistle_and_the_day_ends() {
    let here = Vec3::new(-400.0, 0.0, 860.0);
    let (mut app, _) = game(here);
    app.world_mut().resource_mut::<Stable>().book.rent = Some(crate::stable::Rent { slot: 0, until: 24.0 });
    app.update();
    press(&mut app, &[Action::Crouch, Action::Reload]);
    let e = of(&app, 0);
    assert_eq!(mount(&app, e).mind.task, Task::Comes);
    run(&mut app, 25.0);
    let at = mount(&app, e).horse.at;
    assert!((1.0..3.6).contains(&at.distance(here)), "{at}");
    assert_eq!(app.world().get::<Vehicle>(e).unwrap().keeper, Keeper::Nobody);
    // The next day it is the stable's again.
    let mut clock = app.world_mut().resource_mut::<Clock>();
    (clock.day, clock.hour) = (1, 1.0);
    run(&mut app, 1.0);
    assert!(app.world().resource::<Stable>().book.rent.is_none());
    assert_eq!(app.world().get::<Vehicle>(e).unwrap().keeper, Keeper::Civilian);
}

#[test]
fn a_rider_is_pulled_off_only_with_force() {
    let (mut app, hero, e) = meadow();
    let at = mount(&app, e).horse.at;
    let other =
        (Person { role: Role::Civilian, seed: 3 }, Body { at, ..default() }, Act::Move, Motion::Free, Walk::default(), Owner("test"));
    let other = app.world_mut().spawn(other).id();
    app.world_mut().write_message(GetIn { who: other, car: e, seat: 0, force: false });
    app.update();
    assert_eq!(sits(&app, other), Some(e));
    app.world_mut().write_message(GetIn { who: hero, car: e, seat: 0, force: false });
    app.update();
    assert_eq!((sits(&app, hero), sits(&app, other)), (None, Some(e)));
    app.world_mut().write_message(GetIn { who: hero, car: e, seat: 0, force: true });
    run(&mut app, 0.1);
    assert_eq!((sits(&app, hero), sits(&app, other)), (Some(e), None));
    assert_eq!(told(&app).on.last().and_then(|g| g.pulled_out), Some(other));
    assert_eq!(told(&app).thrown.len(), 1);
    // Whoever dies in the saddle does not stay there.
    app.world_mut().entity_mut(hero).insert(Dead { since: 0.0, by: None });
    app.update();
    assert!(sits(&app, hero).is_none() && app.world().get::<Vehicle>(e).unwrap().seats[0].is_none());
}
