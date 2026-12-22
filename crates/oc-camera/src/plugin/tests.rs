//! The plugin in a small empty town, with a stand-in for core.

use super::*;
use crate::{lines::Topic, pose::Moves, snap::Snap};
use bevy::time::TimeUpdateStrategy;
use std::time::Duration;

#[derive(Resource, Default)]
struct Log {
    takes: Vec<u32>,
    to_phone: Vec<&'static str>,
    filmed: Vec<(Entity, f32)>,
    stopped: Vec<Entity>,
    said: usize,
}

fn note_down(
    mut log: ResMut<Log>,
    (mut takes, mut phone): (MessageReader<Take>, MessageReader<ToPhone>),
    (mut filmed, mut stopped, mut said): (MessageReader<Filmed>, MessageReader<StoppedFilming>, MessageReader<Say>),
) {
    log.takes.extend(takes.read().map(|t| t.0));
    log.to_phone.extend(phone.read().map(|t| t.0));
    log.filmed.extend(filmed.read().map(|f| (f.who, f.calls_in_seconds)));
    log.stopped.extend(stopped.read().map(|s| s.who));
    log.said += said.read().count();
}

/// Ten frames a second.
fn tick(mut clock: ResMut<Clock>, pressed: Res<Pressed>) {
    clock.dt = if pressed.focus == Focus::Paused { 0.0 } else { 0.1 };
    clock.seconds += f64::from(clock.dt);
}

fn app() -> (App, Entity) {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(100)))
        .configure_sets(Update, (Phase::Input, Phase::Think, Phase::Move, Phase::Contact, Phase::React, Phase::Show).chain())
        .insert_resource(Clock { seconds: 100.0, hour: 12.0, day: 2, dt: 0.1 })
        .init_resource::<Weather>()
        .init_resource::<Pressed>()
        .init_resource::<Menu>()
        .init_resource::<Wanted>()
        .insert_resource(View { eye: Vec3::new(0.0, 2.0, -3.0), forward: Vec3::Z })
        .add_message::<Crash>()
        .add_message::<Fired>()
        .add_message::<Alarm>()
        .add_message::<Crime>()
        .add_message::<Setback>()
        .add_message::<Restored>()
        .add_message::<Notice>()
        .add_message::<Say>()
        .add_message::<PlaySound>()
        .init_resource::<Log>()
        .add_plugins(CameraPlugin)
        .add_systems(First, tick)
        .add_systems(Last, note_down);
    let solids = Arc::new(oc_city::collide::World::from_boxes(Vec::new()));
    app.insert_resource(Town { city: Arc::default(), solids, folder: "no such folder".into() });
    app.insert_resource(Street("Ledger High Street".into()));
    let health = Health { now: 100.0, full: 100.0, armour: 0.0 };
    let me = app.world_mut().spawn((Player, Body::default(), health, Act::default(), Walk::default())).id();
    app.update();
    (app, me)
}

fn someone(app: &mut App, at: Vec3, seed: u32) -> Entity {
    let person = Person { role: Role::Civilian, seed };
    app.world_mut().spawn((person, Body { at, ..default() }, Act::default(), Walk::default())).id()
}

/// Presses keys for one frame.
fn press(app: &mut App, keys: &[Action]) {
    let mut p = app.world_mut().resource_mut::<Pressed>();
    (p.just, p.down) = (keys.to_vec(), keys.to_vec());
    app.update();
    let mut p = app.world_mut().resource_mut::<Pressed>();
    p.just.clear();
    p.down.clear();
}

fn choose(app: &mut App, id: &str) {
    app.world_mut().write_message(OpenApp(id.into()));
    app.update();
}

#[test]
fn a_picture_is_taken_kept_looked_at_and_posted() {
    let (mut app, me) = app();
    someone(&mut app, Vec3::new(0.0, 0.0, 5.0), 4);
    choose(&mut app, "camera");
    app.update();
    app.update();
    assert!(app.world().resource::<PhoneUp>().0 && app.world().resource::<Lens>().0.is_some());
    assert_eq!(app.world().get::<Pastime>(me), Some(&Pastime::Film { both: true }));
    assert!(app.world().resource::<Finder>().0.as_ref().unwrap().right.starts_with("0 / "));

    // The keys of the camera are its own.
    let mut p = app.world_mut().resource_mut::<Pressed>();
    (p.just, p.down) = (vec![Action::Fire], vec![Action::Fire, Action::Crouch]);
    app.update();
    assert_eq!(app.world().resource::<Pressed>().down, [Action::Crouch]);
    let takes = app.world().resource::<Log>().takes.clone();
    assert_eq!(takes.len(), 1);
    app.world_mut().resource_mut::<Pressed>().down.clear();
    app.world_mut().write_message(Taken { id: takes[0], snap: Arc::new(Snap::new(640, 360)) });
    app.update();
    {
        let kept = &app.world().resource::<Desk>().album.all()[0];
        assert_eq!((kept.note.name(), kept.note.place.as_str(), kept.note.day), ("A stranger", "Ledger High Street", 2));
    }

    // Back to the phone, and from there to the pictures.
    press(&mut app, &[Action::Phone]);
    app.update();
    assert_eq!(app.world().resource::<Log>().to_phone, ["camera"]);
    assert!(!app.world().resource::<PhoneUp>().0 && app.world().resource::<Lens>().0.is_none());
    assert_eq!(app.world().get::<Pastime>(me), None);
    choose(&mut app, "pictures");
    let menu = app.world().resource::<Menu>();
    assert_eq!((menu.owner.as_str(), menu.rows.len(), menu.rows[0].text.as_str()), (OWNER, 1, "A stranger"));
    assert_eq!(app.world().resource::<OnPage>().picture.as_ref().map(|p| (p.w, p.h)), Some((320, 180)));
    press(&mut app, &[Action::Accept]);
    press(&mut app, &[Action::Down]);
    press(&mut app, &[Action::Accept]);
    let desk = app.world().resource::<Desk>();
    assert!(desk.feed.posts.iter().any(|p| p.who == "You" && p.hearts > 0) && desk.album.all()[0].note.hearts.is_some());
    assert!(app.world().resource::<Menu>().rows[1].greyed, "once is enough");
    press(&mut app, &[Action::Back]);
    press(&mut app, &[Action::Back]);
    assert_eq!(app.world().resource::<Log>().to_phone, ["camera", "pictures"]);
    assert!(app.world().resource::<Menu>().owner.is_empty() && app.world().resource::<Pressed>().focus == Focus::Game);
}

#[test]
fn the_player_is_told_when_the_disk_refuses_a_picture() {
    let (mut app, _) = app();
    // A file stands where the folder should be.
    app.world_mut().resource_mut::<Desk>().album = Album::open(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml").as_ref());
    choose(&mut app, "camera");
    press(&mut app, &[]);
    press(&mut app, &[Action::Fire]);
    let id = app.world().resource::<Log>().takes[0];
    app.world_mut().write_message(Taken { id, snap: Arc::new(Snap::new(640, 360)) });
    app.update();
    let frame = app.world().resource::<Finder>().0.clone().unwrap();
    assert!(frame.note.contains("Not on the disk"), "{}", frame.note);
    assert_eq!(app.world().resource::<Desk>().album.len(), 1, "it can be looked at until the end");
}

#[test]
fn bystanders_film_a_robbery_and_stop_when_the_player_comes() {
    let (mut app, me) = app();
    let crowd: Vec<Entity> = (0..12).map(|n| someone(&mut app, Vec3::new(n as f32 - 6.0, 0.0, 20.0), n)).collect();
    let crime = Crime { kind: CrimeKind::Robbery, by: me, victim: None, at: Vec3::ZERO };
    app.world_mut().write_message(crime);
    app.update();
    app.update();
    let filmed = app.world().resource::<Log>().filmed.clone();
    assert_eq!(filmed.len(), crate::people::FILMERS);
    let (who, calls) = filmed[0];
    assert!(crowd.contains(&who) && (6.0..9.0).contains(&calls));
    assert!(matches!(app.world().get::<Pastime>(who), Some(Pastime::Film { .. })));
    assert!(app.world().get::<Walk>(who).unwrap().face.is_some(), "they look at the player");
    // The next crime at once finds nobody new.
    app.world_mut().write_message(crime);
    app.update();
    assert_eq!(app.world().resource::<Log>().filmed.len(), filmed.len());

    let at = app.world().get::<Body>(who).unwrap().at;
    app.world_mut().get_mut::<Body>(me).unwrap().at = at + Vec3::Z * 3.0;
    (0..8).for_each(|_| app.update());
    assert!(app.world().resource::<Log>().stopped.contains(&who));
    assert_eq!(app.world().get::<Pastime>(who), None);
    // It is all over the feed.
    (0..300).for_each(|_| app.update());
    let topics: Vec<_> = app.world().resource::<Desk>().feed.posts.iter().filter_map(|p| p.topic).collect();
    assert!(topics.contains(&Topic::Robbery), "{topics:?}");
}

#[test]
fn nobody_near_means_nobody_films_and_a_stare_is_answered() {
    let (mut app, me) = app();
    let one = someone(&mut app, Vec3::new(0.0, 0.0, 5.0), 4);
    app.world_mut().write_message(Crime { kind: CrimeKind::Robbery, by: me, victim: None, at: Vec3::ZERO });
    (0..20).for_each(|_| app.update());
    assert!(app.world().resource::<Log>().filmed.is_empty(), "too near to dare");
    assert_eq!(app.world().resource::<Log>().said, 0);
    choose(&mut app, "camera");
    (0..30).for_each(|_| app.update());
    assert_eq!(app.world().resource::<Log>().said, 1);
    assert_ne!(app.world().get::<Act>(one), Some(&Act::Move));
}

#[test]
fn photo_mode_moves_the_lens_and_gives_it_back() {
    let (mut app, _) = app();
    app.world_mut().resource_mut::<Pressed>().focus = Focus::Paused;
    let began = app.world().resource::<Clock>().seconds;
    let go = Levers { on: true, moves: Moves { go: Vec2::Y, ..default() }, tap: 1, ..default() };
    app.insert_resource(go);
    app.update();
    let lens = app.world().resource::<Lens>().0.unwrap();
    assert_eq!(lens.hour, Some(12.5));
    assert!(lens.eye.z > -2.9 && (lens.eye.y - 2.0).abs() < 0.01, "{lens:?}");
    app.insert_resource(Levers { on: true, shoot: true, ..default() });
    app.update();
    app.insert_resource(Levers { on: true, hide: true, ..default() });
    app.update();
    assert_eq!(app.world().resource::<Log>().takes.len(), 1);
    assert!(app.world().resource::<Finder>().0.as_ref().unwrap().bare);
    assert_eq!(app.world().resource::<Clock>().seconds, began, "the world stands still");
    app.insert_resource(Levers::default());
    app.world_mut().resource_mut::<Pressed>().focus = Focus::Game;
    app.update();
    assert!(app.world().resource::<Lens>().0.is_none() && app.world().resource::<Finder>().0.is_none());
}

#[test]
fn a_picture_that_never_comes_does_not_end_photo_mode() {
    let (mut app, _) = app();
    app.world_mut().resource_mut::<Pressed>().focus = Focus::Paused;
    let shoot = |app: &mut App| {
        app.insert_resource(Levers { on: true, shoot: true, ..default() });
        app.update();
        app.insert_resource(Levers { on: true, ..default() });
        app.world().resource::<Log>().takes.len()
    };
    assert_eq!((shoot(&mut app), shoot(&mut app)), (1, 1), "one after the other");
    (0..35).for_each(|_| app.update());
    let note = app.world().resource::<Finder>().0.clone().unwrap().note;
    assert!(note.contains("lost"), "{note}");
    assert_eq!(shoot(&mut app), 2);
}

#[test]
fn a_loaded_game_knows_nothing_of_the_one_before() {
    let (mut app, me) = app();
    choose(&mut app, "camera");
    app.update();
    assert!(app.world().resource::<PhoneUp>().0);
    let world = app.world_mut();
    world.write_message(Setback { arrested: true });
    world.write_message(Seen { topic: Topic::Animal, at: Vec3::ZERO, what: "a grey heron".into() });
    world.write_message(Bolt);
    world.write_message(Restored);
    (0..300).for_each(|_| app.update());
    let topics: Vec<_> = app.world().resource::<Desk>().feed.posts.iter().filter_map(|p| p.topic).filter(|t| *t != Topic::Idle).collect();
    assert_eq!(topics, []);
    assert!(!app.world().resource::<PhoneUp>().0 && app.world().resource::<Lens>().0.is_none());
    assert_eq!(app.world().get::<Pastime>(me), None);
}

#[test]
fn nobody_films_a_crime_they_cannot_see() {
    use oc_city::collide::{Kind, Obb, World};
    let (mut app, me) = app();
    // They see the player well, but the shop where it happened is behind a wall.
    let wall = Obb::new(Vec3::new(6.0, 2.0, 0.0), Vec3::new(0.4, 4.0, 6.0), 0.0, 0.0, Kind::Solid);
    app.world_mut().resource_mut::<Town>().solids = Arc::new(World::from_boxes(vec![wall]));
    (0..12).for_each(|n| _ = someone(&mut app, Vec3::new(-20.0, 0.0, n as f32 - 6.0), n));
    let mut filmed = |at: Vec3| {
        app.world_mut().write_message(Crime { kind: CrimeKind::Murder, by: me, victim: None, at });
        app.update();
        app.world().resource::<Log>().filmed.len()
    };
    assert_eq!(filmed(Vec3::new(9.0, 0.0, 0.0)), 0, "behind the wall");
    assert_eq!(filmed(Vec3::new(3.0, 0.0, 60.0)), 0, "too far off");
    assert!(filmed(Vec3::new(3.0, 0.0, 0.0)) > 0);
}

#[test]
fn a_witness_who_rings_the_police_instead_is_not_silenced() {
    let (mut app, me) = app();
    (0..12).for_each(|n| _ = someone(&mut app, Vec3::new(n as f32 - 6.0, 0.0, 20.0), n));
    app.world_mut().write_message(Crime { kind: CrimeKind::Robbery, by: me, victim: None, at: Vec3::ZERO });
    app.update();
    let filmed = app.world().resource::<Log>().filmed.clone();
    let [(rings, _), (runs, _)] = filmed[..] else { panic!("{filmed:?}") };
    app.world_mut().entity_mut(rings).insert(Act::CallPhone);
    app.world_mut().entity_mut(runs).insert(Act::Cower);
    (0..8).for_each(|_| app.update());
    assert_eq!(app.world().resource::<Log>().stopped, [runs]);
    assert_eq!((app.world().get::<Pastime>(rings), app.world().get::<Pastime>(runs)), (None, None));
}

#[test]
fn whoever_turned_to_the_camera_goes_on_afterwards() {
    let (mut app, _) = app();
    let one = someone(&mut app, Vec3::new(0.0, 0.0, 5.0), 4);
    choose(&mut app, "camera");
    let mut turned = false;
    for _ in 0..60 {
        app.update();
        turned |= *app.world().get::<Act>(one).unwrap() != Act::Move;
    }
    assert!(turned);
    assert_eq!(app.world().get::<Act>(one), Some(&Act::Move));
}
