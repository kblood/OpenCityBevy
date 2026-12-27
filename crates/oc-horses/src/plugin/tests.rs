//! The plugin with a stand-in for core: the grounds of the stable, somebody who makes people, and the player.

use super::*;
use crate::{
    course::{Race, Stage, grid},
    left,
    places::{TRACK_HALF, on_track, solids, track_at},
    stable::{Own, Rent},
};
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
    notices: Vec<String>,
}

fn listen(
    mut told: ResMut<Told>,
    mut paid: MessageReader<Pay>,
    mut on: MessageReader<GotIn>,
    mut off: MessageReader<GotOut>,
    mut thrown: MessageReader<Thrown>,
    mut hurt: MessageReader<Hurt>,
    mut crimes: MessageReader<Crime>,
    mut notices: MessageReader<Notice>,
) {
    told.paid.extend(paid.read().map(|p| p.amount));
    told.on.extend(on.read());
    told.off.extend(off.read());
    told.thrown.extend(thrown.read());
    told.hurt += hurt.read().count();
    told.crimes += crimes.read().count();
    told.notices.extend(notices.read().map(|n| n.text.clone()));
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
    app.insert_resource(Wallet { cash: 5000, ..default() });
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
fn stable(app: &App) -> &Stable {
    app.world().resource::<Stable>()
}
fn prompt(app: &App) -> &str {
    &app.world().resource::<Prompt>().text
}
fn menu(app: &App) -> &Menu {
    app.world().resource::<Menu>()
}
/// Goes to a row by its text.
fn point(app: &mut App, text: &str) {
    let now = menu(app).clone();
    let to = now.rows.iter().position(|r| r.text.contains(text)).unwrap_or_else(|| panic!("no {text} in {:?}", now.rows));
    (0..(to + now.rows.len() - now.chosen) % now.rows.len()).for_each(|_| press(app, &[Action::Down]));
}
fn choose(app: &mut App, text: &str) {
    point(app, text);
    press(app, &[Action::Accept]);
}
/// Beside the keeper, who has just been asked.
fn office_hours() -> (App, Entity) {
    let (mut app, hero) = game(KEEPER.0 + Vec3::X * 1.5);
    run(&mut app, 0.5);
    assert_eq!(prompt(&app), "E  TALK TO DOT ABOUT HORSES");
    press(&mut app, &[Action::Interact]);
    assert!(menu(&app).owner == OWNER && app.world().resource::<Pressed>().focus == Focus::Menu);
    (app, hero)
}
/// Loads a save with this in it.
fn load(app: &mut App, book: &Book) {
    app.world_mut().resource_mut::<SaveParts>().0.insert(KEY.into(), serde_json::to_value(book).unwrap());
    app.world_mut().write_message(Restored);
}
fn set_clock(app: &mut App, day: u32, hour: f32) {
    let mut clock = app.world_mut().resource_mut::<Clock>();
    (clock.day, clock.hour) = (day, hour);
}
/// On nobody's horse, at the start of the race.
fn starter() -> (App, Entity, Entity) {
    let (p, yaw) = grid(0);
    let (mut app, hero) = game(lift(p + left(ahead(yaw)) * 1.2, 0.0));
    let looks = Looks { build: Build::Riding, coat: crate::breed::Coat::Bay, cloth: 0 };
    let e = app.world_mut().spawn(horse(looks, "TEST", lift(p, 0.0), yaw, Keeper::Nobody, "test")).id();
    app.update();
    press(&mut app, &[Action::EnterCar]);
    assert_eq!(sits(&app, hero), Some(e));
    app.update();
    assert!(prompt(&app).starts_with("E  RACE"), "{}", prompt(&app));
    (app, hero, e)
}
fn race(app: &App) -> &Race {
    if let Event::Race(r) = &stable(app).event { r } else { panic!("no race") }
}
fn die(app: &mut App, who: Entity) {
    app.world_mut().entity_mut(who).insert(Dead { since: 0.0, by: None });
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
    let (mut app, hero) = office_hours();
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
    assert!(part["rent"].is_null() && app.world().get_entity(hero).is_ok());
}

#[test]
fn a_rented_horse_comes_to_the_whistle_and_the_day_ends() {
    let here = Vec3::new(-400.0, 0.0, 860.0);
    let (mut app, hero) = game(here);
    app.world_mut().resource_mut::<Stable>().book.rent = Some(Rent { slot: 0, until: 24.0 });
    app.update();
    app.world_mut().write_message(Whistled { by: hero, at: here, reach: 60.0 });
    run(&mut app, 0.1);
    let e = of(&app, 0);
    assert_eq!(mount(&app, e).mind.task, Task::Comes);
    run(&mut app, 25.0);
    let at = mount(&app, e).horse.at;
    assert!((1.0..3.6).contains(&at.distance(here)), "{at}");
    assert_eq!(app.world().get::<Vehicle>(e).unwrap().keeper, Keeper::Nobody);
    // Whoever has ridden it hears of the whistle, once.
    for _ in 0..2 {
        let side = lift(left(ahead(mount(&app, e).horse.yaw)) * 1.2, 0.0) + mount(&app, e).horse.at;
        app.world_mut().get_mut::<Body>(hero).unwrap().at = side;
        press(&mut app, &[Action::EnterCar]);
        assert_eq!(sits(&app, hero), Some(e));
        app.world_mut().write_message(GetOut { who: hero, dive: false });
        run(&mut app, 0.3);
        assert_eq!(sits(&app, hero), None);
    }
    assert_eq!(told(&app).notices.iter().filter(|n| n.starts_with("BISCUIT COMES WHEN YOU WHISTLE")).count(), 1);
    // The next day it is the stable's again.
    set_clock(&mut app, 1, 1.0);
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

#[test]
fn a_load_brings_back_the_own_horse_and_the_rent() {
    let here = Vec3::new(-300.0, 0.0, 880.0);
    let left_at = here + Vec3::X * 3.0;
    let book = Book {
        own: Some(Own { slot: 3, name: None, out: Some((left_at, 1.0)) }),
        rent: Some(Rent { slot: 0, until: 30.0 }),
        ..Book::default()
    };
    // Before their eyes no horse appears out of nothing.
    let (mut app, _) = game(here);
    app.world_mut().resource_mut::<Stable>().book = book.clone();
    run(&mut app, 1.0);
    assert!(stable(&app).slots[3].is_none());

    // After a load it stands where it was left, and for a moment the clock may still be another day's.
    set_clock(&mut app, 2, 12.0);
    load(&mut app, &book);
    run(&mut app, 1.0);
    let own = of(&app, 3);
    assert!(mount(&app, own).horse.at.distance(left_at) < 0.1 && stable(&app).book.rent.is_some());
    set_clock(&mut app, 0, 14.0);
    run(&mut app, 5.0);
    assert!(stable(&app).book.rent.is_some());
    let waits = |app: &App| told(app).notices.iter().filter(|n| n.starts_with("BISCUIT WAITS AT THE LOOSE REIN")).count();
    assert_eq!(waits(&app), 1, "{:?}", told(&app).notices);
    set_clock(&mut app, 2, 12.0);
    run(&mut app, 1.0);
    assert!(stable(&app).book.rent.is_none() && of(&app, 3) == own && waits(&app) == 1);
}

#[test]
fn each_horse_has_its_own_place_at_the_rail() {
    let (mut app, _) = office_hours();
    choose(&mut app, "BUY A HORSE");
    choose(&mut app, "ALIBI");
    choose(&mut app, "BACK");
    choose(&mut app, "RENT A HORSE");
    choose(&mut app, "BISCUIT");
    assert_eq!(told(&app).paid, [-3400, -40]);
    run(&mut app, 60.0);
    let at = |app: &App, slot: usize| mount(app, of(app, slot)).horse.at;
    assert!(at(&app, 3).distance(RAIL[0].0) < 0.8, "{}", at(&app, 3));
    assert!(at(&app, 0).distance(RAIL[1].0) < 0.8, "{}", at(&app, 0));

    // The old one goes in when another is bought, and the rented one when the day is over.
    choose(&mut app, "BUY A HORSE");
    choose(&mut app, "CRUMB");
    set_clock(&mut app, 1, 12.5);
    run(&mut app, 90.0);
    assert!(at(&app, 2).distance(RAIL[0].0) < 0.8, "{}", at(&app, 2));
    for slot in [0, 3] {
        let (m, keeper) = (mount(&app, of(&app, slot)), app.world().get::<Vehicle>(of(&app, slot)).unwrap().keeper);
        assert!(matches!(m.mind.task, Task::Home(..)) && keeper == Keeper::Civilian, "{slot} {:?} at {}", m.mind.task, m.horse.at);
    }
}

#[test]
fn a_shot_or_a_blast_that_fells_the_horse_throws_its_rider() {
    for blast in [false, true] {
        let (mut app, hero, e) = meadow();
        press(&mut app, &[Action::EnterCar]);
        assert_eq!(sits(&app, hero), Some(e));
        let at = mount(&app, e).horse.at;
        if blast {
            app.world_mut().write_message(Alarm { at: at + Vec3::X * 3.0, kind: AlarmKind::Blast, by: None, reach: 60.0 });
        } else {
            app.world_mut().write_message(Fired { by: e, from: at + Vec3::X * 9.0, to: at + Vec3::Y, hit: Some(e) });
        }
        run(&mut app, 0.2);
        let t = told(&app);
        assert!(sits(&app, hero).is_none() && matches!(mount(&app, e).horse.doing, Doing::Down(_)), "blast {blast}");
        assert_eq!((t.off.len(), t.thrown.len(), t.hurt), (1, 1, 1), "blast {blast}");
        assert!(t.thrown[0].who == hero && t.thrown[0].change.y > 2.0);
    }
}

#[derive(Resource)]
struct Louder(&'static str);

#[test]
fn a_key_means_what_the_shown_prompt_says() {
    let (mut app, hero, _) = meadow();
    app.insert_resource(Louder("E  STOP CALL · F  GET IN THE VAN"));
    let offer = |louder: Res<Louder>, mut prompt: ResMut<Prompt>| {
        if !louder.0.is_empty() {
            prompt.offer(60, louder.0);
        }
    };
    app.add_systems(Update, offer.in_set(Phase::Think));
    app.update();
    press(&mut app, &[Action::Interact]);
    press(&mut app, &[Action::EnterCar]);
    assert!(told(&app).notices.is_empty() && sits(&app, hero).is_none(), "{:?}", told(&app).notices);
    app.insert_resource(Louder(""));
    app.update();
    press(&mut app, &[Action::Interact]);
    assert!(matches!(&told(&app).notices[..], [one] if one.starts_with("TEST ")), "{:?}", told(&app).notices);
    press(&mut app, &[Action::EnterCar]);
    assert!(sits(&app, hero).is_some());
}

#[test]
fn a_race_that_has_not_begun_is_paid_back() {
    let (mut app, _, _) = starter();
    press(&mut app, &[Action::Interact]);
    // The same key again at once ends nothing.
    press(&mut app, &[Action::Interact]);
    assert_eq!(told(&app).paid, [-50]);
    run(&mut app, 2.5);
    assert!(prompt(&app).starts_with("E  GIVE UP"), "{}", prompt(&app));
    press(&mut app, &[Action::Interact]);
    assert_eq!(told(&app).paid, [-50, 50]);
    assert!(matches!(stable(&app).event, Event::None));

    press(&mut app, &[Action::Interact]);
    app.world_mut().write_message(Setback { arrested: true });
    app.update();
    assert_eq!(told(&app).paid, [-50, 50, -50, 50]);
    app.update();
    press(&mut app, &[Action::Interact]);
    app.world_mut().write_message(MissionStarted { id: "any".into() });
    app.update();
    assert_eq!(told(&app).paid, [-50, 50, -50, 50, -50, 50]);
}

#[test]
fn a_race_replaces_a_lost_rider_before_it_begins_and_goes_on_after_that() {
    let (mut app, hero, _) = starter();
    press(&mut app, &[Action::Interact]);
    run(&mut app, 2.0);
    let first = stable(&app).riders[0].expect("nobody rides the first");
    assert_eq!(sits(&app, first), Some(of(&app, RIDERS)));
    die(&mut app, first);
    let mut waited = 0;
    while !matches!(race(&app).stage, Stage::Runs(_)) {
        run(&mut app, 1.0);
        waited += 1;
        assert!(waited < 40, "{:?}", race(&app).stage);
    }
    for i in 0..HORSES - RIDERS {
        let who = stable(&app).riders[i].expect("a horse without a rider");
        assert!(who != first && sits(&app, who) == Some(of(&app, RIDERS + i)));
    }
    assert!(told(&app).notices.iter().any(|n| n == "THEY ARE OFF"));

    // Now its horse runs alone, and goes to the outer side.
    let second = stable(&app).riders[1].unwrap();
    die(&mut app, second);
    run(&mut app, 14.0);
    let (_, out) = track_at(flat(mount(&app, of(&app, RIDERS + 1)).horse.at));
    assert!(out > TRACK_HALF - 1.7 && stable(&app).riders[1].is_none(), "{out}");

    // Nobody gets on in the race on foot, and after a while it is over. The entry is gone.
    app.world_mut().write_message(GetOut { who: hero, dive: false });
    run(&mut app, 0.5);
    assert_eq!(sits(&app, hero), None);
    let gone = race(&app).field[0].gone;
    app.world_mut().get_mut::<Body>(hero).unwrap().at = lift(on_track(gone + 15.0, 0.0).0, 0.0);
    run(&mut app, 3.0);
    assert!((race(&app).field[0].gone - gone).abs() < 0.1, "{gone} {}", race(&app).field[0].gone);
    run(&mut app, 18.0);
    assert!(matches!(stable(&app).event, Event::None));
    assert_eq!(told(&app).paid, [-50]);
}

/// Something solid beside the horse of the meadow, on the side of +x or -x.
fn barrier(app: &mut App, x: f32, high: f32) {
    let at = Vec3::new(-298.8 + x, high / 2.0, 880.0);
    let mut town = app.world_mut().resource_mut::<Town>();
    let mut world = Solids::clone(&town.solids);
    world.put(1, Obb::new(at, Vec3::new(0.1, high, 6.0), 0.0, 0.0, Kind::Solid));
    town.solids = Arc::new(world);
}

#[test]
fn nobody_gets_on_or_off_through_a_wall() {
    let (mut app, hero, e) = meadow();
    barrier(&mut app, -0.6, 3.0);
    app.update();
    assert_eq!(prompt(&app), "");
    press(&mut app, &[Action::EnterCar]);
    app.world_mut().write_message(GetIn { who: hero, car: e, seat: 0, force: true });
    app.update();
    assert_eq!(sits(&app, hero), None);
    // Over a fence one climbs.
    barrier(&mut app, -0.6, 1.1);
    press(&mut app, &[Action::EnterCar]);
    assert_eq!(sits(&app, hero), Some(e));

    // One gets off to the left, and to the right when something stands there.
    for (wall, side) in [(-9.0, 1.0), (0.45, -1.0)] {
        barrier(&mut app, wall, 1.2);
        run(&mut app, 0.3);
        app.world_mut().write_message(GetOut { who: hero, dive: false });
        run(&mut app, 0.1);
        assert_eq!(sits(&app, hero), None);
        let off = app.world().get::<Body>(hero).unwrap().at.x - mount(&app, e).horse.at.x;
        assert!(off * side > 0.5, "wall at {wall}: {off}");
        press(&mut app, &[Action::EnterCar]);
        assert_eq!(sits(&app, hero), Some(e));
    }
}

#[test]
fn riders_go_with_their_horses() {
    let (mut app, _) = game(GATE);
    run(&mut app, 1.3);
    let civilians = |app: &mut App| {
        let mut all = app.world_mut().query::<(&Person, &Owner)>();
        all.iter(app.world()).filter(|p| p.0.role == Role::Civilian && p.1.0 == OWNER).count()
    };
    let there = |app: &App| stable(app).riders.iter().flatten().copied().collect::<Vec<_>>();
    let old = there(&app);
    assert!(!old.is_empty() && civilians(&mut app) == old.len());
    // Somebody clears the horses away.
    for slot in RIDERS..HORSES {
        if let Some(e) = stable(&app).slots[slot] {
            app.world_mut().despawn(e);
        }
    }
    run(&mut app, 1.3);
    assert!(old.iter().all(|who| app.world().get_entity(*who).is_err()));
    let new = there(&app);
    assert_eq!(civilians(&mut app), new.len());
    load(&mut app, &Book::default());
    run(&mut app, 1.3);
    assert!(new.iter().all(|who| app.world().get_entity(*who).is_err()));
    let last = there(&app).len();
    assert_eq!(civilians(&mut app), last);
}

#[test]
fn a_load_closes_the_keepers_list() {
    let (mut app, _) = office_hours();
    load(&mut app, &Book::default());
    app.update();
    assert!(menu(&app).owner.is_empty() && app.world().resource::<Pressed>().focus == Focus::Game);
    run(&mut app, 0.6);
    press(&mut app, &[Action::Interact]);
    assert_eq!(menu(&app).owner, OWNER);
}

#[test]
fn a_row_that_moves_is_still_the_one_that_was_chosen() {
    let (mut app, _) = office_hours();
    choose(&mut app, "BUY A HORSE");
    point(&mut app, "ALIBI");
    let far = |app: &mut App, slot: usize| {
        let e = of(app, slot);
        app.world_mut().get_mut::<Mount>(e).unwrap().horse.at = Vec3::new(-600.0, 0.0, 700.0);
    };
    let chosen = |app: &App| menu(app).rows[menu(app).chosen].text.clone();
    let before = menu(&app).rows.len();
    far(&mut app, 2);
    app.update();
    assert_eq!(menu(&app).rows.len(), before - 1);
    assert!(chosen(&app).starts_with("ALIBI"), "{}", chosen(&app));
    // Gone in the very moment in which it is asked for: nothing else is bought.
    far(&mut app, 3);
    press(&mut app, &[Action::Accept]);
    assert!(told(&app).paid.is_empty() && !menu(&app).rows.iter().any(|r| r.text.starts_with("ALIBI")));
}
