//! The plugin with a stand-in for core.

use super::*;
use crate::{layout::NODES, people::COUNTER, tasks::PRICE};
use oc_city::export::City;
use std::sync::Arc;

/// Makes people and moves nobody.
fn core(
    mut clock: ResMut<Clock>,
    (mut make, mut release): (MessageReader<MakePerson>, MessageReader<Release>),
    mut commands: Commands,
    mut prompt: ResMut<Prompt>,
) {
    clock.dt = 1.0 / 30.0;
    clock.seconds += 1.0 / 30.0;
    *prompt = Prompt::default();
    for p in make.read() {
        let (body, person) = (Body { at: p.at, yaw: p.yaw, ..default() }, Person { role: p.role, seed: p.seed });
        // Whoever asked may have thought better of it.
        if let Ok(mut e) = commands.get_entity(p.entity) {
            e.insert((body, person, Owner(p.owner), Walk::default(), Act::Move));
        }
    }
    for r in release.read() {
        commands.entity(r.entity).insert(Owner(r.to));
    }
}

/// The player stands at a place at noon.
fn game(at: Vec2) -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.configure_sets(Update, (Phase::Think, Phase::React, Phase::Show).chain());
    app.add_message::<MakePerson>().add_message::<Release>().add_message::<PlaySound>().add_message::<Effect>();
    app.add_message::<Notice>().add_message::<Say>().add_message::<Hurt>().add_message::<Pay>().add_message::<Teleport>();
    app.add_message::<Alarm>().add_message::<Fired>().add_message::<MissionStarted>().add_message::<MissionEnded>();
    app.add_message::<Saving>().add_message::<Restored>();
    app.init_resource::<Clock>().init_resource::<Prompt>().init_resource::<Pressed>().init_resource::<Assets<Mesh>>();
    app.init_resource::<Blips>().init_resource::<SaveParts>().insert_resource(Wallet { cash: 50, ..default() });
    app.world_mut().resource_mut::<Clock>().hour = 12.0;
    app.insert_resource(View { eye: lift(at, 2.0), forward: Vec3::Z });
    app.add_plugins(ZooPlugin).add_systems(Update, core.before(Phase::Think));
    let city = City { tiles: vec![], parking: vec![], spawn: [0.0; 3], spawn_yaw: 0.0 };
    app.insert_resource(Town { city: Arc::new(city), solids: Arc::new(Solids::default()), folder: "nowhere".into() });
    let body = Body { at: lift(at, 0.0), ..default() };
    let health = Health { now: 60.0, full: 100.0, armour: 0.0 };
    app.world_mut().spawn((Player, body, Person { role: Role::Player, seed: 0 }, Act::Move, Owner("core"), health));
    app
}

fn put(app: &mut App, at: Vec2) {
    app.world_mut().resource_mut::<View>().eye = lift(at, 2.0);
    let mut all = app.world_mut().query_filtered::<&mut Body, With<Player>>();
    all.single_mut(app.world_mut()).unwrap().at = lift(at, 0.0);
}
fn ours(app: &mut App) -> Vec<Entity> {
    let mut all = app.world_mut().query::<(Entity, &Owner)>();
    all.iter(app.world()).filter(|o| o.1.0 == US).map(|o| o.0).collect()
}

#[test]
fn far_away_there_is_only_a_mark_on_the_map() {
    let mut app = game(Vec2::ZERO);
    (0..10).for_each(|_| app.update());
    let grounds = app.world().resource::<Grounds>();
    assert!(grounds.zoo.is_none() && !grounds.awake);
    assert!(ours(&mut app).is_empty() && app.world().resource::<Bulk>().0.is_empty());
    assert!(app.world().resource::<Blips>().0.contains_key("zoo/gate"));
}

#[test]
fn people_come_with_the_player_and_go_with_them_but_not_those_of_others() {
    let mut app = game(NODES[8]);
    (0..90).for_each(|_| app.update());
    let all = ours(&mut app);
    assert!(all.len() >= 6, "{} people", all.len());
    assert!(!app.world().resource::<Bulk>().0.is_empty(), "the gates near by are shut and solid");
    app.world_mut().entity_mut(all[0]).insert(Owner("police"));
    app.world_mut().write_message(OpenGates);
    (0..3).for_each(|_| app.update());
    let marks = |app: &App| app.world().resource::<Blips>().0.keys().filter(|k| k.starts_with("zoo/loose")).count();
    assert!(marks(&app) >= 6);
    app.world_mut().resource_mut::<Messages<Notice>>().clear();

    put(&mut app, Vec2::ZERO);
    (0..3).for_each(|_| app.update());
    assert!(ours(&mut app).is_empty() && app.world().get_entity(all[0]).is_ok());
    assert!(marks(&app) == 0 && app.world().resource::<Bulk>().0.is_empty());
    let told: Vec<String> = app.world_mut().resource_mut::<Messages<Notice>>().drain().map(|n| n.text).collect();
    assert!(matches!(&told[..], [one] if one.contains("KEEPERS")), "{told:?}");
}

#[test]
fn the_players_own_horn_drives_an_animal_home() {
    let mut app = game(NODES[8]);
    app.update();
    app.world_mut().write_message(OpenGates);
    app.update();
    let first = |app: &App| {
        let zoo = app.world().resource::<Grounds>().zoo.as_ref().unwrap();
        zoo.fauna.strays().next().map(|(_, b, t)| (b.place(), t.shy, t.mine)).unwrap()
    };
    let (at, shy, mine) = first(&app);
    assert!(shy == 0.0 && !mine);
    put(&mut app, at + Vec2::X * 12.0);
    let me = app.world_mut().query_filtered::<Entity, With<Player>>().single(app.world()).unwrap();
    let vehicle = Vehicle { seats: [Some(me), None, None, None], ..default() };
    let body = Body { at: lift(at + Vec2::X * 12.0, 0.5), half: Vec3::new(0.9, 0.7, 2.2), ..default() };
    let car = app.world_mut().spawn((body, vehicle, Owner("core"))).id();
    app.world_mut().entity_mut(me).insert(Seated { car, seat: 0 });
    (0..3).for_each(|_| app.update());
    assert!(!first(&app).2, "it only stands there");
    app.world_mut().get_mut::<Vehicle>(car).unwrap().horn = true;
    (0..3).for_each(|_| app.update());
    assert!(first(&app).1 > 6.0 && first(&app).2);
}

#[test]
fn the_wide_gate_opens_for_police_and_for_nobody_else() {
    let mut app = game(COUNTER);
    let wide = crate::zoo::GATE_KEYS + build::Gate::Wide.key() as u32;
    let shut = |app: &App| app.world().resource::<Bulk>().0.iter().any(|b| b.0 == wide);
    let body = Body { at: lift(GATE + Vec2::Y * 6.0, 0.0), ..default() };
    let who = app.world_mut().spawn((body, Person { role: Role::Officer, seed: 1 }, Act::Move, Owner("somebody"))).id();
    (0..45).for_each(|_| app.update());
    assert!(shut(&app));
    app.world_mut().entity_mut(who).insert(Owner("police"));
    (0..45).for_each(|_| app.update());
    assert!(!shut(&app));
}

#[test]
fn the_key_buys_a_ticket_unless_somebody_else_has_the_prompt() {
    let mut app = game(COUNTER);
    (0..3).for_each(|_| app.update());
    assert!(app.world().resource::<Prompt>().text.contains("TICKET"), "{}", app.world().resource::<Prompt>().text);
    let paid = |app: &mut App| -> i64 { app.world_mut().resource_mut::<Messages<Pay>>().drain().map(|p| p.amount).sum() };
    paid(&mut app);
    app.world_mut().resource_mut::<Pressed>().just.push(Action::Interact);
    // Somebody stands nearer to the player's heart.
    app.add_systems(
        Update,
        (|mut prompt: ResMut<Prompt>, clock: Res<Clock>| {
            if clock.day == 6 {
                prompt.offer(200, "something else");
            }
        })
        .after(core)
        .before(Phase::React),
    );
    app.world_mut().resource_mut::<Clock>().day = 6;
    app.update();
    assert_eq!(paid(&mut app), 0);
    app.world_mut().resource_mut::<Clock>().day = 0;
    app.update();
    assert_eq!(paid(&mut app), -PRICE);
}

#[test]
fn tickets_the_card_and_the_days_are_saved_and_nothing_else() {
    let mut app = game(Vec2::ZERO);
    let saved = |app: &mut App| {
        app.world_mut().write_message(Saving);
        app.update();
        app.world().resource::<SaveParts>().0.get(US).cloned()
    };
    let load = |app: &mut App, part: Option<serde_json::Value>| {
        let mut parts = app.world_mut().resource_mut::<SaveParts>();
        parts.0.clear();
        parts.0.extend(part.map(|p| (US.to_string(), p)));
        app.world_mut().write_message(Restored);
        app.update();
    };
    assert_eq!(saved(&mut app), None);
    app.world_mut().resource_mut::<Clock>().day = 4;
    let part = serde_json::json!({ "card": 5, "ticket": 4, "event": 4 });
    load(&mut app, Some(part.clone()));
    assert_eq!(saved(&mut app), Some(part.clone()), "also while there is no zoo");
    // Known before there is a zoo, and passed on to it.
    put(&mut app, NODES[8]);
    app.update();
    let tasks = |app: &App| app.world().resource::<Grounds>().zoo.as_ref().unwrap().tasks.clone();
    assert!(tasks(&app).admitted(4) && !tasks(&app).season && tasks(&app).fled == Some(4));
    assert_eq!(saved(&mut app), Some(part));
    // Tomorrow only the card is left of it.
    app.world_mut().resource_mut::<Clock>().day = 5;
    assert_eq!(saved(&mut app), Some(serde_json::json!({ "card": 5 })));
    load(&mut app, Some(serde_json::json!({ "season": true, "barred": 5 })));
    assert!(tasks(&app).season && !tasks(&app).admitted(5) && tasks(&app).admitted(6));
    // An old game knows only of the season ticket, or of nothing at all.
    load(&mut app, Some(serde_json::json!({ "season": true })));
    assert!(tasks(&app).admitted(5));
    load(&mut app, None);
    assert!(!tasks(&app).season && saved(&mut app).is_none());
}
