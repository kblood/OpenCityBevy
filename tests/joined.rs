//! What only shows when all systems play together, in the real city. Needs the city: `node tools/fetch-assets.mjs`.

use bevy::{prelude::*, time::TimeUpdateStrategy};
use oc_contract::*;
use opencity_bevy::{game::Game, start};
use std::{
    path::Path,
    time::{Duration, Instant},
};

#[derive(Resource, Default)]
struct Heard {
    crimes: Vec<Crime>,
    setbacks: usize,
}
fn hear(mut heard: ResMut<Heard>, mut crimes: MessageReader<Crime>, mut setbacks: MessageReader<Setback>) {
    heard.crimes.extend(crimes.read().copied());
    heard.setbacks += setbacks.read().count();
}

fn run(app: &mut App, seconds: f32) {
    for _ in 0..(seconds * 30.0) as usize {
        app.update();
    }
}
fn at(app: &App, e: Entity) -> Vec3 {
    app.world().get::<Body>(e).unwrap().at
}
fn cash(app: &App) -> i64 {
    app.world().resource::<Wallet>().cash
}

#[test]
fn a_life_in_the_joined_city() {
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    if !assets.join("imported/city-export/layout.json").exists() {
        println!("skipped: the city is not there");
        return;
    }
    let mut app = App::new();
    start::add_bare(&mut app, &assets, 3);
    start::add_game(&mut app, &assets, true, true);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(1.0 / 30.0)))
        .init_resource::<Heard>()
        .add_systems(Last, hear);
    app.finish();
    app.cleanup();
    let begin = Instant::now();
    while !app.world().get_resource::<Game>().is_some_and(|g| g.ready) {
        assert!(begin.elapsed().as_secs() < 90, "the city never came");
        std::thread::sleep(Duration::from_millis(5));
        app.update();
    }
    run(&mut app, 4.0);
    let me = app.world().resource::<Game>().me;
    let (first, spawn) = (cash(&app), at(&app, me));

    // Crossings in the crowd's list follow the lights of the traffic.
    assert!(!app.world().resource::<oc_people::wants::WalkLights>().0.is_empty(), "nobody knows the lights");

    // Somebody else's car: one crime, not two, however many systems have an opinion.
    let world = app.world_mut();
    let (near, body) = world
        .query::<(Entity, &Vehicle, &Body)>()
        .iter(world)
        .filter(|c| c.1.keeper == Keeper::Civilian && c.1.seats[0].is_none() && c.2.velocity.length() < 0.1)
        .min_by(|a, b| a.2.at.distance(spawn).total_cmp(&b.2.at.distance(spawn)))
        .map(|c| (c.0, *c.2))
        .expect("no parked cars");
    // Beside the driver's door.
    let beside = body.at + Vec3::new(body.yaw.cos(), 0.0, -body.yaw.sin()) * (body.half.x + 0.6);
    world.write_message(Teleport { who: me, at: beside, yaw: body.yaw });
    run(&mut app, 0.3);
    app.world_mut().write_message(GetIn { who: me, car: near, seat: 0, force: true });
    run(&mut app, 6.0);
    let thefts = |app: &App| {
        let crimes = &app.world().resource::<Heard>().crimes;
        crimes.iter().filter(|c| c.by == me && matches!(c.kind, CrimeKind::CarTheft | CrimeKind::CarJacking)).count()
    };
    assert_eq!(app.world().get::<Seated>(me).map(|s| s.car), Some(near));
    assert_eq!(thefts(&app), 1);

    // An arrest costs once, and ends outside the station without stars.
    app.world_mut().write_message(GetOut { who: me, dive: false });
    run(&mut app, 2.0);
    app.world_mut().write_message(oc_police::wants::Cuffed { who: me });
    run(&mut app, 15.0);
    assert_eq!(app.world().resource::<Heard>().setbacks, 1);
    let left = cash(&app);
    assert!(left <= first, "{first} became {left}");
    assert_eq!(app.world().resource::<Wanted>().stars, 0);
    run(&mut app, 15.0);
    assert_eq!((cash(&app), app.world().resource::<Heard>().setbacks), (left, 1), "charged again");

    // A new game: the first place, the first money.
    app.world_mut().write_message(oc_hud::wants::NewGame);
    run(&mut app, 2.0);
    assert_eq!(cash(&app), oc_economy::money::STARTING_CASH);
    assert!(at(&app, me).distance(spawn) < 6.0, "{} is not {spawn}", at(&app, me));
}
