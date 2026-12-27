use super::*;
use crate::lodge::{COUNTER, HIDES, HUNTER};
use oc_city::{collide::World as Solids, export::City};
use std::sync::Arc;

/// What was sent, for the tests to look at.
#[derive(Resource, Default)]
struct Heard {
    hauls: Vec<DeadGame>,
    taken: Vec<u32>,
    gives: Vec<String>,
    paid: i64,
    moved: Vec<Vec3>,
}

/// Stands in for core: makes people, moves the purse and counts the time.
fn core(
    mut commands: Commands,
    (mut clock, mut prompt, mut wallet): (ResMut<Clock>, ResMut<Prompt>, ResMut<Wallet>),
    (mut make, mut release, mut pays): (MessageReader<MakePerson>, MessageReader<Release>, MessageReader<Pay>),
    (mut hauls, mut quarry, mut gives, mut moves): (
        MessageReader<DeadGame>,
        MessageReader<Quarry>,
        MessageReader<GiveWeapon>,
        MessageReader<Teleport>,
    ),
    mut heard: ResMut<Heard>,
) {
    clock.dt = 1.0 / 30.0;
    clock.seconds += 1.0 / 30.0;
    *prompt = Prompt::default();
    for p in make.read() {
        let (body, person) = (Body { at: p.at, yaw: p.yaw, ..default() }, Person { role: p.role, seed: p.seed });
        commands.entity(p.entity).insert((body, person, Owner(p.owner), Walk::default(), Act::Move));
    }
    for r in release.read() {
        commands.entity(r.entity).insert(Owner(r.to));
    }
    for p in pays.read() {
        wallet.cash += p.amount;
        heard.paid += p.amount;
    }
    heard.hauls.extend(hauls.read().copied());
    heard.taken.extend(quarry.read().filter(|q| q.state == State::Taken).map(|q| q.id));
    heard.gives.extend(gives.read().map(|g| g.weapon.clone()));
    heard.moved.extend(moves.read().map(|m| m.at));
}

/// The player stands before the lodge's counter in the morning, with some money.
fn game() -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.configure_sets(Update, (Phase::Think, Phase::Move, Phase::React, Phase::Show).chain());
    app.add_message::<MakePerson>().add_message::<Release>().add_message::<PlaySound>().add_message::<Pay>().add_message::<Notice>();
    app.add_message::<Say>().add_message::<Crime>().add_message::<GiveWeapon>().add_message::<Teleport>().add_message::<Setback>();
    app.add_message::<Saving>().add_message::<Restored>();
    app.init_resource::<Prompt>().init_resource::<Pressed>().init_resource::<Assets<Mesh>>().init_resource::<Blips>();
    app.init_resource::<SaveParts>().init_resource::<Menu>().init_resource::<Heard>();
    app.insert_resource(Clock { hour: 8.0, ..default() }).insert_resource(Wallet { cash: 500, ..default() });
    app.insert_resource(View { eye: COUNTER + Vec3::new(0.0, 2.0, 3.0), forward: Vec3::NEG_Z });
    app.insert_resource(Arms(Some(Vec::new())));
    app.add_plugins(HuntingPlugin).add_systems(Update, core.before(Phase::Think).before(look_up));
    let city = City { tiles: vec![], parking: vec![], spawn: [0.0; 3], spawn_yaw: 0.0 };
    app.insert_resource(Town { city: Arc::new(city), solids: Arc::new(Solids::default()), folder: "nowhere".into() });
    let body = Body { at: COUNTER, yaw: std::f32::consts::PI, ..default() };
    let health = Health { now: 100.0, full: 100.0, armour: 0.0 };
    let person = Person { role: Role::Player, seed: 0 };
    app.world_mut().spawn((Player, body, person, Act::Move, Owner("core"), health, Walk { speed: 4.5, jump: true, ..default() }));
    run(&mut app, BUILT + 4);
    app
}
fn run(app: &mut App, frames: u32) {
    (0..frames).for_each(|_| app.update());
}
/// A key that is pressed and let go.
fn tap(app: &mut App, key: Action) {
    app.world_mut().resource_mut::<Pressed>().just.push(key);
    app.update();
    app.world_mut().resource_mut::<Pressed>().just.clear();
}
fn me(app: &mut App) -> Entity {
    app.world_mut().query_filtered::<Entity, With<Player>>().single(app.world()).unwrap()
}
fn hunting(app: &mut App) -> &mut Hunting {
    // The borrow ends with the test's use of it.
    &mut app.world_mut().resource_mut::<Lodge>().into_inner().hunting
}
fn quarry(app: &mut App, kind: &'static str, id: u32, at: Vec3) {
    let by = Some(me(app));
    for state in [State::Hit, State::Dead] {
        app.world_mut().write_message(Quarry { kind, id, size: 1.4, at, by, state });
    }
    app.update();
}

#[test]
fn the_lodge_opens_its_counter_sells_a_licence_and_closes() {
    let mut app = game();
    assert!(!app.world().resource::<Walls>().0.is_empty() && app.world().resource::<Blips>().0.contains_key("hunting/lodge"));
    let owners: Vec<_> = app.world_mut().query::<(&Owner, &Body)>().iter(app.world()).filter(|o| o.0.0 == US).map(|o| o.1.at).collect();
    assert_eq!(owners, [HUNTER]);
    assert_eq!(app.world().resource::<Prompt>().text, "E  OLD MARTEN'S COUNTER");
    tap(&mut app, Action::Interact);
    app.update();
    let menu = app.world().resource::<Menu>();
    assert!(menu.owner == US && menu.rows[0].text.contains("licence"), "{menu:?}");
    assert_eq!(app.world().resource::<Pressed>().focus, Focus::Menu);
    tap(&mut app, Action::Accept);
    app.update();
    assert_eq!(app.world().resource::<Wallet>().cash, 380);
    assert_eq!(app.world().resource::<Season>().0.len(), GAME.len());
    // One row down is the crossbow, to borrow; the row of the licence is another one now.
    let rows: Vec<_> = app.world().resource::<Menu>().rows.iter().map(|r| r.text.clone()).collect();
    let row = rows.iter().position(|r| r == "Borrow the crossbow").unwrap();
    while app.world().resource::<Menu>().chosen != row {
        tap(&mut app, Action::Down);
    }
    tap(&mut app, Action::Accept);
    app.update();
    assert_eq!(app.world().resource::<Heard>().gives, ["crossbow"]);
    tap(&mut app, Action::Back);
    assert!(app.world().resource::<Menu>().owner.is_empty() && app.world().resource::<Pressed>().focus == Focus::Game);
}

#[test]
fn whoever_holds_the_key_drags_and_whoever_lets_go_stands_free() {
    let mut app = game();
    hunting(&mut app).law.until = 9.0;
    app.update();
    let (player, there) = (me(&mut app), Vec3::new(0.0, 0.0, -870.0));
    app.world_mut().get_mut::<Body>(player).unwrap().at = there;
    quarry(&mut app, "deer", 1001, there + Vec3::Z);
    app.update();
    assert_eq!(app.world().resource::<Prompt>().text, "HOLD E  DRAG THE DEER");
    app.world_mut().resource_mut::<Pressed>().down.push(Action::Interact);
    tap(&mut app, Action::Interact);
    run(&mut app, 2);
    let walk = *app.world().get::<Walk>(player).unwrap();
    assert!(app.world().get::<Burden>(player).is_some() && walk.speed < 1.6 && !walk.jump);
    app.world_mut().get_mut::<Body>(player).unwrap().at.z -= 2.0;
    run(&mut app, 2);
    let haul = *app.world().resource::<Heard>().hauls.last().unwrap();
    assert!(haul.kind == "deer" && haul.id == 1001 && (haul.at.z - there.z + 0.95).abs() < 0.1, "{haul:?}");
    app.world_mut().resource_mut::<Pressed>().down.clear();
    run(&mut app, 2);
    assert!(app.world().get::<Burden>(player).is_none());
    // Another game is loaded: the deer is not there any more.
    app.world_mut().write_message(Restored);
    run(&mut app, 2);
    assert!(app.world().resource::<Heard>().taken == [1001] && !hunting(&mut app).law.licensed(8.0));
}

#[test]
fn a_save_brings_it_all_back_and_nonsense_is_a_new_game() {
    let mut app = game();
    let kept = Kept {
        law: Law { until: 9.5, today: [1, 0, 2, 0], ..Law::default() },
        kit: Kit { call: true, feed: 4, lent: [Some(1.5), None] },
        records: Records { best: [64.0, 0.0, 2.0, 0.0], sold: 7, trophies: 0b10101 },
        tasks: Tasks { first: First::Done, on: Some(Job::Poacher), done: [Some(2.0), None], stag: true, ..Tasks::default() },
    };
    hunting(&mut app).load(kept, &mut Told::default());
    app.world_mut().write_message(Saving);
    app.update();
    let part = app.world().resource::<SaveParts>().0[US].clone();
    let back = read(&part);
    assert_eq!((back.law.until, back.law.today, back.kit, back.records), (9.5, [1, 0, 2, 0], kept.kit, kept.records));
    assert_eq!(
        (back.tasks.first, back.tasks.on, back.tasks.done, back.tasks.stag),
        (First::Done, Some(Job::Poacher), [Some(2.0), None], true)
    );
    let new = read(&json!({ "until": "soon", "feed": 900, "job": 9, "first": 77, "best": 3, "lent": { "a": 1 } }));
    assert!(new.law.until == 0.0 && new.kit.feed == 5 && new.tasks.on.is_none() && new.records == Records::default());
}

#[test]
fn the_licence_goes_when_the_police_hear_of_a_protected_animal() {
    let mut app = game();
    hunting(&mut app).law.until = 9.0;
    app.update();
    let began = app.world().resource::<Clock>().seconds;
    quarry(&mut app, "pony", 1001, HUNTER);
    run(&mut app, 2);
    assert!(app.world().resource::<Heard>().paid == 0 && hunting(&mut app).law.licensed(8.0));
    app.world_mut().write_message(Reported { began });
    run(&mut app, 2);
    assert!(app.world().resource::<Heard>().paid == -crate::law::FINE && !hunting(&mut app).law.licensed(8.0));
}

#[test]
fn the_hospital_leaves_the_game_alone_and_the_police_do_not() {
    let mut app = game();
    hunting(&mut app).law.until = 9.0;
    app.update();
    let there = Vec3::new(0.0, 0.0, -870.0);
    let player = me(&mut app);
    app.world_mut().get_mut::<Body>(player).unwrap().at = there;
    quarry(&mut app, "rabbit", 1001, there + Vec3::Z);
    app.update();
    for (arrested, left) in [(false, 1), (true, 0)] {
        app.world_mut().write_message(Setback { arrested });
        run(&mut app, 2);
        assert_eq!(hunting(&mut app).bag.all.len(), left);
    }
    assert_eq!(app.world().resource::<Heard>().taken, [1001]);
}

#[test]
fn a_seat_is_climbed_and_others_kills_are_not_ours() {
    let mut app = game();
    let player = me(&mut app);
    app.world_mut().get_mut::<Body>(player).unwrap().at = HIDES[0].foot();
    app.update();
    assert_eq!(app.world().resource::<Prompt>().text, "E  CLIMB UP");
    tap(&mut app, Action::Interact);
    app.update();
    let heard = app.world().resource::<Heard>();
    assert!(heard.moved.len() == 1 && HIDES[0].holds(heard.moved[0]));
    app.world_mut().write_message(Quarry { kind: "bear", id: 1002, size: 2.0, at: HUNTER, by: None, state: State::Hit });
    run(&mut app, 2);
    assert_eq!(app.world().resource::<Heard>().paid, 0);
}

#[test]
fn game_goes_with_its_car_however_far_and_burns_with_it() {
    let mut app = game();
    hunting(&mut app).law.until = 9.0;
    app.update();
    let there = Vec3::new(0.0, 0.0, -870.0);
    let player = me(&mut app);
    app.world_mut().get_mut::<Body>(player).unwrap().at = there;
    quarry(&mut app, "deer", 1001, there + Vec3::Z);
    let at = Body { at: there, half: Vec3::new(1.0, 0.9, 2.6), ..default() };
    let car = app.world_mut().spawn((at, Vehicle { model: "farm_pickup".into(), shape: 1.0, ..default() })).id();
    hunting(&mut app).bag.all[0].lies = crate::bag::Lies::Car(car.to_bits());
    // Somebody else drives off with it.
    app.world_mut().get_mut::<Body>(car).unwrap().at.x += 300.0;
    run(&mut app, 2);
    let haul = *app.world().resource::<Heard>().hauls.last().unwrap();
    assert!(haul.at.distance(there + Vec3::X * 300.0) < 3.0 && !haul.hidden, "it hangs in the air at {}", haul.at);
    app.world_mut().get_mut::<Vehicle>(car).unwrap().shape = 0.0;
    run(&mut app, 2);
    assert!(app.world().resource::<Heard>().taken == [1001] && hunting(&mut app).bag.all.is_empty());
}
