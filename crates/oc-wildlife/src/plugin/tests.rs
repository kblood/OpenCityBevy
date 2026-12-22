use super::*;
use crate::jobs::{Job, shop_at};
use oc_city::{
    collide::{Kind as Stuff, Obb},
    export::City,
};
use std::sync::Arc;

/// Stands in for core: makes people and counts the time.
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
        commands.entity(p.entity).insert((body, person, Owner(p.owner), Walk::default(), Act::Move));
    }
    for r in release.read() {
        commands.entity(r.entity).insert(Owner(r.to));
    }
}

/// The player stands before the ranger's counter at noon, and the animals are there.
fn game() -> App {
    let mut app = start();
    (0..COME + 4).for_each(|_| app.update());
    app
}
fn start() -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.configure_sets(Update, (Phase::Think, Phase::React, Phase::Show).chain());
    app.add_message::<MakePerson>().add_message::<Release>().add_message::<PlaySound>().add_message::<Effect>().add_message::<Pay>();
    app.add_message::<Notice>().add_message::<Say>().add_message::<Hurt>().add_message::<Alarm>().add_message::<Fired>();
    app.add_message::<MissionStarted>().add_message::<MissionEnded>().add_message::<Setback>();
    app.add_message::<Saving>().add_message::<Restored>();
    app.init_resource::<Clock>().init_resource::<Prompt>().init_resource::<Pressed>().init_resource::<Assets<Mesh>>();
    app.init_resource::<Blips>().init_resource::<SaveParts>();
    app.world_mut().resource_mut::<Clock>().hour = 12.0;
    let at = station::RANGER + Vec3::Z * 2.0;
    app.insert_resource(View { eye: at + Vec3::new(0.0, 2.0, 3.0), forward: Vec3::NEG_Z });
    app.add_plugins(WildlifePlugin).add_systems(Update, core.before(Phase::Think));
    let city = City { tiles: vec![], parking: vec![], spawn: [0.0; 3], spawn_yaw: 0.0 };
    app.insert_resource(Town { city: Arc::new(city), solids: Arc::new(Solids::default()), folder: "nowhere".into() });
    let body = Body { at, yaw: std::f32::consts::PI, ..default() };
    let health = Health { now: 30.0, full: 100.0, armour: 0.0 };
    app.world_mut().spawn((Player, body, Person { role: Role::Player, seed: 0 }, Act::Move, Owner("core"), health));
    app
}
fn owners(app: &mut App, name: &str) -> usize {
    let mut all = app.world_mut().query::<&Owner>();
    all.iter(app.world()).filter(|o| o.0 == name).count()
}
fn album(app: &App) -> Album {
    app.world().resource::<Wildlife>().life.as_ref().unwrap().round.album
}

#[test]
fn what_others_build_in_the_first_moments_is_known() {
    let mut app = start();
    app.update();
    let mut town = app.world_mut().resource_mut::<Town>();
    // As the game does it: no other city, only something more in it.
    let town = town.bypass_change_detection();
    let shed = Obb::new(station::HUT + Vec3::Y, Vec3::splat(2.0), 0.0, 0.0, Stuff::Solid);
    Arc::make_mut(&mut town.solids).add([shed]);
    (0..COME + 4).for_each(|_| app.update());
    assert!(!app.world().resource::<Wildlife>().life.as_ref().unwrap().hut);
    assert_eq!(owners(&mut app, US), 0, "no ranger without a hut");
}

#[test]
fn the_ranger_lends_a_camera_and_the_save_remembers_it() {
    let mut app = game();
    assert_eq!(owners(&mut app, US), 1, "the ranger is at the hut");
    assert!(app.world().resource::<Blips>().0.contains_key("wildlife/ranger"));
    assert_eq!(app.world().resource::<Prompt>().text, "E  BORROW THE RANGER'S CAMERA");
    app.world_mut().resource_mut::<Pressed>().just.push(Action::Interact);
    app.update();
    app.world_mut().resource_mut::<Pressed>().just.clear();
    assert!(album(&app).lent);
    app.world_mut().write_message(Saving);
    app.update();
    let part = app.world_mut().resource_mut::<SaveParts>().0.remove(US).unwrap();

    // A game without our part is a new one; the old one comes back as it was.
    app.world_mut().write_message(Restored);
    app.update();
    assert_eq!(album(&app), Album::default());
    app.world_mut().resource_mut::<SaveParts>().0.insert(US.into(), part);
    app.world_mut().write_message(Restored);
    app.update();
    assert!(album(&app).lent);
    assert_eq!(read(&serde_json::json!({ "roll": "x", "paid": 70000 })).roll, 0);
}

#[test]
fn an_offer_stands_in_every_frame_until_it_no_longer_holds() {
    let mut app = game();
    let borrow = "E  BORROW THE RANGER'S CAMERA";
    let prompt = |app: &App| app.world().resource::<Prompt>().text.clone();
    for frame in 0..2 * LOOKS {
        app.update();
        assert_eq!(prompt(&app), borrow, "in frame {frame}");
    }
    let me = app.world_mut().query_filtered::<Entity, With<Player>>().single(app.world()).unwrap();
    // Away from the counter it goes soon, and the key does nothing even before that.
    app.world_mut().get_mut::<Body>(me).unwrap().at += Vec3::X * 40.0;
    app.world_mut().resource_mut::<Pressed>().just.push(Action::Interact);
    app.update();
    app.world_mut().resource_mut::<Pressed>().just.clear();
    assert!(!album(&app).lent);
    (0..LOOKS).for_each(|_| app.update());
    assert_eq!(prompt(&app), "");
    // Whoever is on a mission is offered nothing from the first frame on.
    app.world_mut().get_mut::<Body>(me).unwrap().at -= Vec3::X * 40.0;
    (0..LOOKS).for_each(|_| app.update());
    assert_eq!(prompt(&app), borrow);
    app.world_mut().write_message(MissionStarted { id: "a".into() });
    (0..2).for_each(|_| app.update());
    assert_eq!(prompt(&app), "");
}

#[test]
fn a_mission_ends_the_errand_and_the_shopkeeper_walks_on() {
    let mut app = game();
    let behind = station::RANGER + Vec3::new(0.0, 0.0, 60.0);
    let mut wild = app.world_mut().resource_mut::<Wildlife>();
    let life = wild.life.as_mut().unwrap();
    life.places.shops.push(shop_at(behind));
    life.soon();
    (0..60).for_each(|_| app.update());
    let on = |app: &App| !matches!(app.world().resource::<Wildlife>().life.as_ref().unwrap().jobs.job, Job::None);
    assert!(on(&app));
    assert_eq!(owners(&mut app, US), 2);
    app.world_mut().write_message(MissionStarted { id: "a".into() });
    (0..3).for_each(|_| app.update());
    assert!(!on(&app) && !app.world().resource::<Blips>().0.contains_key("wildlife/job"));
    assert_eq!((owners(&mut app, US), owners(&mut app, CROWD)), (1, 1));
}

#[test]
fn a_bear_never_takes_the_last_of_somebody() {
    #[derive(Resource, Default)]
    struct Dealt(Vec<f32>);
    let mut app = game();
    app.init_resource::<Dealt>();
    app.add_systems(
        Update,
        (|mut hurts: MessageReader<Hurt>, mut dealt: ResMut<Dealt>| dealt.0.extend(hurts.read().map(|h| h.amount))).in_set(Phase::Show),
    );
    let knock = News::Knock { at: Vec3::ZERO, amount: 26.0, push: Vec3::Z };
    app.world_mut().resource_mut::<Wildlife>().told.add(knock);
    app.update();
    app.update();
    assert_eq!(app.world().resource::<Dealt>().0, [20.0]);
}

#[test]
fn what_stands_still_is_drawn_anew_only_when_the_camera_has_come_some_way() {
    let mut app = game();
    let mesh = app.world_mut().query_filtered::<&Mesh3d, With<Still>>().single(app.world()).unwrap().0.clone();
    let corners = |app: &App| app.world().resource::<Assets<Mesh>>().get(&mesh).unwrap().count_vertices();
    let hut = corners(&app);
    assert!(hut > 500, "{hut}");
    // Whether it is made again shows when it was taken away.
    _ = app.world_mut().resource_mut::<Assets<Mesh>>().insert(&mesh, mesh_of(Batch::default()));
    app.world_mut().resource_mut::<View>().eye.x += station::STRAYS - 1.0;
    (0..5).for_each(|_| app.update());
    assert_eq!(corners(&app), 3);
    app.world_mut().resource_mut::<View>().eye.x += 2.0;
    app.update();
    assert_eq!(corners(&app), hut);
    // Flowers that are put somewhere are seen at once.
    let at = app.world().resource::<View>().eye;
    app.world_mut().resource_mut::<Wildlife>().life.as_mut().unwrap().place(Kind::Bee, at.with_y(0.0));
    app.update();
    assert!(corners(&app) > hut);
}

#[test]
fn who_is_near_is_known_in_every_frame_though_few_looks_are_taken() {
    let mut app = game();
    let start = station::RANGER + Vec3::Z * 6.0;
    let velocity = Vec3::new(1.5, 0.0, 0.0);
    let walker = (Body { at: start, velocity, ..default() }, Person { role: Role::Civilian, seed: 3 }, Act::Move, Owner(CROWD));
    let walker = app.world_mut().spawn(walker).id();
    let me = app.world_mut().query_filtered::<Entity, With<Player>>().single(app.world()).unwrap();
    // How far off the animals believe somebody to be from where they are.
    let off = |app: &App, who: Entity| {
        let at = app.world().get::<Body>(who).unwrap().at;
        app.world().resource::<Wildlife>().movers.iter().find(|m| m.id == who.to_bits()).map(|m| m.at.distance(at))
    };
    for frame in 0..20 {
        for (who, step) in [(walker, velocity / 30.0), (me, Vec3::Z * 0.1)] {
            app.world_mut().get_mut::<Body>(who).unwrap().at += step;
        }
        app.update();
        assert_eq!(off(&app, me), Some(0.0), "the player in frame {frame}");
        assert!(frame < LOOKS || off(&app, walker).is_some_and(|d| d < 0.01), "{:?} in frame {frame}", off(&app, walker));
    }
    let movers = |app: &App| app.world().resource::<Wildlife>().movers.len();
    let many = movers(&app);
    // Whoever stands still or goes away is noticed soon, and at once when the camera is somewhere else.
    app.world_mut().get_mut::<Body>(walker).unwrap().velocity = Vec3::ZERO;
    (0..LOOKS).for_each(|_| app.update());
    assert_eq!(off(&app, walker), Some(0.0));
    app.world_mut().entity_mut(walker).despawn();
    app.world_mut().resource_mut::<View>().eye.x += ELSEWHERE + 1.0;
    app.update();
    assert_eq!(movers(&app), many - 1);
}
