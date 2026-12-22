//! What only shows when all systems play together, in the real city. Needs the city: `node tools/fetch-assets.mjs`.

use bevy::{
    input::{ButtonState, keyboard::KeyboardInput},
    prelude::*,
    time::TimeUpdateStrategy,
};
use oc_contract::*;
use opencity_bevy::{core::Between, doors::Invented, game::Game, start};
use std::{
    io::Write,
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
    side_places(&app);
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

    photo(&mut app);
    broken_off(&mut app, me);
    boats(&mut app, me);
    flight(&mut app, me);
    drivers(&mut app, me);
    supply(&mut app);
    guards(&mut app, me);
    reserved(&mut app);
    bystanders(&mut app, me);
}

/// What the systems built into the city leaves the places of the side stories free, for people and for cars.
fn side_places(app: &App) {
    use oc_missions::{
        map::{self, Map},
        mission::{Ground, Mission, Place, What},
        sea,
    };
    let (assets, town) = (Path::new(env!("CARGO_MANIFEST_DIR")).join("assets"), app.world().resource::<Town>());
    let map = Map::read(&assets.join("imported/city-export")).unwrap();
    let mut wrong = Vec::new();
    for (id, m) in Mission::read_all(&assets.join("missions")).unwrap().iter().filter(|(_, m)| m.side.is_some()) {
        // Inside a hideout the hideout itself says where its things lie, and its own guards stand there.
        let inside = |what: &str| {
            let taken = |(n, g): (usize, &What)| what == format!("goal {}", n + 1) && matches!(g, What::Take { hideout: Some(_), .. });
            m.goals.iter().map(|g| &g.what).enumerate().any(taken)
                || m.people.iter().any(|(who, p)| p.stand_in && (what == who || what == format!("{who}'s round")))
        };
        let named = |p: &Place| matches!(p, Place::Named(n) if n.starts_with("hideout/"));
        for (what, place, _) in m.places().into_iter().filter(|(what, p, on)| *on == Ground::Foot && !named(p) && !inside(what)) {
            let p = place.at(&map).unwrap_or_else(|| panic!("{id}: no {place:?}"));
            let floor = town.solids.ground(p, 1.0, 0.0);
            let off = town.solids.slide(p, 0.35, floor + 0.35, floor + 1.8).0.distance(p);
            if off > 0.6 {
                wrong.push(format!("{id}, {what} at {p}: {off:.1} m into something"));
            }
        }
        for (car, c) in m.cars.iter().filter(|(_, c)| !sea::is_boat(&c.model) && !sea::is_aircraft(&c.model)) {
            let fits = c.at.as_ref().and_then(|p| p.at(&map)).map_or(Ok(()), |p| map::fits(&town.solids, p, c.yaw));
            wrong.extend(fits.err().map(|why| format!("{id}, {car}: {why}")));
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

/// The hour and the camera as the rules see them at the start of each frame.
#[derive(Resource, Default)]
struct Own(Vec<(f32, Vec3)>);
fn own(clock: Res<Clock>, view: Res<View>, mut own: ResMut<Own>) {
    own.0.push((clock.hour, view.eye));
}

fn key(app: &mut App, key_code: KeyCode, state: ButtonState) {
    let logical_key = bevy::input::keyboard::Key::Unidentified(bevy::input::keyboard::NativeKey::Unidentified);
    app.world_mut().write_message(KeyboardInput { key_code, logical_key, state, text: None, repeat: false, window: Entity::PLACEHOLDER });
    app.update();
}
fn tap(app: &mut App, code: KeyCode) {
    key(app, code, ButtonState::Pressed);
    key(app, code, ButtonState::Released);
}

/// In photo mode only the picture has another hour and place. The city stands still, and afterwards everything is as it was.
fn photo(app: &mut App) {
    let state = |app: &App| {
        let (clock, view) = (app.world().resource::<Clock>(), app.world().resource::<View>());
        (clock.seconds, clock.hour, view.eye, view.forward)
    };
    let all = |app: &mut App| {
        let world = app.world_mut();
        let mut all: Vec<_> = world.query::<(Entity, &Body)>().iter(world).map(|(e, b)| (e, b.at, b.yaw)).collect();
        all.sort_by_key(|b| b.0);
        all
    };
    app.init_resource::<Own>().add_systems(Update, own.in_set(Between::Begin));
    for code in [KeyCode::KeyP, KeyCode::ArrowDown, KeyCode::ArrowDown] {
        tap(app, code);
    }
    let (before, bodies) = (state(app), all(app));
    tap(app, KeyCode::Enter);
    assert!(app.world().resource::<oc_hud::wants::PhotoMode>().on, "not in photo mode");
    app.world_mut().resource_mut::<Own>().0.clear();
    (0..6).for_each(|_| tap(app, KeyCode::ArrowRight));
    key(app, KeyCode::KeyW, ButtonState::Pressed);
    run(app, 1.0);
    let shown = state(app);
    assert!((shown.1 - before.1).rem_euclid(24.0) > 2.9 && shown.2.distance(before.2) > 1.0, "{before:?} became {shown:?}");
    let seen = std::mem::take(&mut app.world_mut().resource_mut::<Own>().0);
    assert!(seen.len() > 30 && seen.iter().all(|s| *s == (before.1, before.2)), "the rules saw the lens: {seen:?}");
    key(app, KeyCode::KeyW, ButtonState::Released);
    tap(app, KeyCode::Escape);
    assert_eq!(state(app), before);
    assert!(all(app) == bodies, "the city went on");
    tap(app, KeyCode::Escape);
    run(app, 0.5);
    assert_eq!(app.world().resource::<Pressed>().focus, Focus::Game);
    assert!(state(app).0 > before.0);
}

/// One yacht and no car for a mission; the swimmer's hints; the boat of a found key.
fn boats(app: &mut App, me: Entity) {
    use oc_hud::wants::Swims;
    use oc_water::plugin::Craft;
    let (home, sea) = (at(app, me), Vec3::new(900.0, 0.0, 120.0));
    let world = app.world_mut();
    let entity = world.spawn_empty().id();
    let model = String::from("heron_cruiser");
    let (keeper, motion) = (Keeper::Story, Motion::Free);
    world.write_message(MakeCar { entity, owner: "missions", model, paint: 0xffffff, keeper, at: sea, yaw: 0.0, motion });
    world.write_message(oc_hideouts::wants::LayBoat { model: "skerry_speedboat", at: Vec3::new(614.5, 0.0, 260.0), yaw: 0.0 });
    world.write_message(Teleport { who: me, at: sea + Vec3::new(20.0, -1.6, 0.0), yaw: 0.0 });
    run(app, 1.0);
    let yacht = app.world().entity(entity);
    assert!(yacht.contains::<Craft>() && yacht.get::<Motion>() == Some(&Motion::Guided) && at(app, entity).distance(sea) < 6.0);
    assert!(app.world().resource::<Swims>().0);
    let world = app.world_mut();
    let laid = |v: &Vehicle, b: &Body| v.model == "skerry_speedboat" && v.keeper == Keeper::Player && b.at.z > 200.0;
    assert_eq!(world.query_filtered::<(&Vehicle, &Body), With<Craft>>().iter(world).filter(|(v, b)| laid(v, b)).count(), 1);
    world.write_message(Teleport { who: me, at: home, yaw: 0.0 });
    run(app, 1.0);
    assert!(!app.world().resource::<Swims>().0 && at(app, me).distance(home) < 3.0);
    app.world_mut().despawn(entity);
}

/// A mission keeps a hideout and puts something there: the answer comes back through the join, and it hears of an alarm.
fn reserved(app: &mut App) {
    use oc_missions::wants::*;
    #[derive(Resource, Default)]
    struct Back(Vec<Reserved>, Vec<HideoutNews>, Vec<String>);
    app.init_resource::<Back>().add_systems(
        Last,
        |mut back: ResMut<Back>,
         mut reserved: MessageReader<Reserved>,
         mut news: MessageReader<HideoutNews>,
         mut truce: MessageReader<oc_hideouts::wants::SetTruce>| {
            back.2.extend(truce.read().filter(|t| t.on).map(|t| t.hideout.clone()));
            back.0.extend(reserved.read().cloned());
            back.1.extend(news.read().cloned());
        },
    );
    let known = app.world().resource::<Hideouts>().0.clone();
    assert!(known.iter().any(|h| h.0 == "depot"), "{known:?}");
    let places = app.world().resource::<oc_hideouts::wants::Hideouts>();
    let marks: usize = places.0.iter().map(|p| p.marks.len()).sum();
    assert!(marks > 0 && known.len() == places.0.len() + marks);
    let cell = places.find("sunray-motel").unwrap().marks.iter().find(|m| m.0 == "cell").unwrap().1;
    assert!(known.contains(&("sunray-motel/cell".into(), cell)), "{known:?}");
    // Hideouts build and paint the landing place on the tower, aircraft know it and light it: it must be the same one.
    let there = places.find("sawgrass-tower").unwrap().marks.iter().find(|m| m.0 == "helipad").unwrap().1;
    let pad = oc_air::places::PADS.iter().find(|p| p.name == "SAWGRASS TOWER").unwrap();
    assert!(there.distance(pad.at) < 0.05, "{there} is not {}", pad.at);
    let roof = app.world().resource::<Town>().solids.ground(Vec2::new(there.x, there.z), 400.0, 0.5);
    assert!((roof - there.y).abs() < 0.05, "the roof is at {roof}");
    let (by, hideout) = ("a-mission".to_string(), "depot".to_string());
    app.world_mut().write_message(Reserve { by: by.clone(), hideout: hideout.clone(), fresh: false });
    run(app, 0.3);
    let answer = Reserved { by: by.clone(), hideout: hideout.clone(), refused: String::new() };
    assert_eq!(app.world().resource::<Back>().0, [answer]);
    app.world_mut().write_message(PlaceThing { by: by.clone(), hideout: hideout.clone(), key: "k".into(), name: "ledger".into() });
    app.world_mut().write_message(SetTruce { hideout: hideout.clone(), on: true });
    app.insert_resource(Unarmed(true));
    app.update();
    assert!(app.world().resource::<oc_combat::wants::Unarmed>().0);
    run(app, 0.1);
    assert!(!app.world().resource::<oc_combat::wants::Unarmed>().0, "no mission is on");
    assert_eq!(app.world().resource::<Back>().2, ["depot"]);
    app.world_mut().write_message(SetAlarm { hideout: hideout.clone(), on: true });
    run(app, 0.5);
    let mood = |app: &App| app.world().resource::<oc_hideouts::wants::Hideouts>().find("depot").unwrap().mood;
    // Told without a place, they begin with a search.
    use oc_hideouts::wants::Mood;
    assert!(matches!(mood(app), Mood::Searching | Mood::Alarmed), "{:?}", mood(app));
    let what = oc_hideouts::wants::What::ThingTaken { key: "k".into() };
    app.world_mut().write_message(oc_hideouts::wants::HideoutNews { hideout: hideout.clone(), by: by.clone(), what });
    run(app, 0.3);
    let taken = HideoutNews { hideout: hideout.clone(), what: Happened::ThingTaken { key: "k".into() } };
    assert!(app.world().resource::<Back>().1.contains(&taken));
    app.world_mut().write_message(SetAlarm { hideout, on: false });
    app.world_mut().write_message(Unreserve { by });
    run(app, 0.3);
    let places = app.world().resource::<oc_hideouts::wants::Hideouts>();
    assert_eq!(places.find("depot").unwrap().reserved_by, "");
}

/// Up with the helicopter at the bay; then out of a plane, and with the parachute unhurt to the ground.
fn flight(app: &mut App, me: Entity) {
    // A mission's aircraft is the airfield's to make, and nobody makes a car of it.
    let field = Vec3::new(-640.0, 0.0, 150.0);
    let world = app.world_mut();
    let entity = world.spawn_empty().id();
    let (model, keeper) = (String::from("osprey_heli"), Keeper::Story);
    world.write_message(MakeCar { entity, owner: "missions", model, paint: 0xffffff, keeper, at: field, yaw: 0.0, motion: Motion::Free });
    run(app, 0.5);
    let made = app.world().entity(entity);
    assert!(made.contains::<oc_air::plugin::Aircraft>() && !made.contains::<Motion>() && at(app, entity).distance(field) < 3.0);
    // It lands on the roof of Sawgrass Tower too.
    let roof = Vec3::new(496.13, 107.36, 68.95);
    app.world_mut().write_message(Teleport { who: entity, at: roof, yaw: 0.0 });
    run(app, 1.0);
    assert!(at(app, entity).distance(roof) < 0.6, "not on the tower but at {}", at(app, entity));
    app.world_mut().despawn(entity);

    let solids = &app.world().resource::<Game>().solids;
    assert!((solids.ground(Vec2::new(62.0, 112.0), 9.5, 0.1) - 9.06).abs() < 0.1, "no pad on the hospital");
    assert!(solids.sweep(Vec3::new(-730.0, 1.0, 100.0), Vec3::NEG_X, 20.0, 0.2) < 19.0, "no fence round the airfield");

    let pad = Vec3::new(585.0, 0.0, -60.0);
    app.world_mut().write_message(Teleport { who: me, at: pad + Vec3::Z * 2.0, yaw: 0.0 });
    run(app, 1.0);
    let world = app.world_mut();
    let mut crafts = world.query_filtered::<(Entity, &Body), With<OffRoad>>();
    let car = crafts.iter(world).find(|c| c.1.at.distance(pad) < 3.0).map(|c| c.0).expect("no helicopter at the bay");
    world.write_message(GetIn { who: me, car, seat: 0, force: false });
    run(app, 0.3);
    assert_eq!(app.world().get::<Seated>(me).map(|s| s.car), Some(car));
    assert!(app.world().get::<oc_figures::wants::Rides>(me).is_some(), "sits nowhere");

    let key = |app: &mut App, state| {
        let (key_code, logical_key, window) = (KeyCode::Space, bevy::input::keyboard::Key::Space, Entity::PLACEHOLDER);
        app.world_mut().write_message(KeyboardInput { key_code, logical_key, state, text: None, repeat: false, window });
    };
    key(app, ButtonState::Pressed);
    run(app, 12.0);
    key(app, ButtonState::Released);
    run(app, 0.2);
    assert!(at(app, car).y > 25.0, "only {} high", at(app, car));
    assert!(app.world().resource::<Game>().flight.is_some() && app.world().resource::<oc_hud::wants::Flight>().0.is_some());
    assert!(app.world().get::<oc_sound::wants::Hum>(car).is_some(), "silent");

    let from = Vec3::new(-640.0, 70.0, 150.0);
    opencity_bevy::join::air::aloft(app.world_mut(), me, "plover_plane", from, 0.0, 28.0);
    app.world_mut().get_mut::<Health>(me).unwrap().now = 100.0;
    run(app, 0.3);
    app.world_mut().write_message(GetOut { who: me, dive: false });
    run(app, 1.0);
    key(app, ButtonState::Pressed);
    run(app, 0.2);
    key(app, ButtonState::Released);
    run(app, 16.0);
    let (world, there) = (app.world(), at(app, me));
    assert!(world.get::<Seated>(me).is_none() && there.y < 1.0 && there.distance(from) < 250.0, "{there}");
    assert!(world.get::<Health>(me).unwrap().now > 95.0, "hurt by the landing");
    assert!(world.resource::<Game>().flight.is_none() && world.get::<oc_figures::wants::Rides>(me).is_none());
}

/// The walls of a hideout stand, so its guards come, in their colours, and whoever is asked to sleep lies down.
fn guards(app: &mut App, me: Entity) {
    let place = app.world().resource::<oc_hideouts::wants::Hideouts>().find("depot").expect("no depot").clone();
    let gate = place.ways_in[0].1;
    let away = (gate - place.at).with_y(0.0).normalize();
    app.world_mut().write_message(Teleport { who: me, at: gate + away * 12.0, yaw: 0.0 });
    let mut found = Vec::new();
    // Their paths are worked out beside the game, in real time.
    let begin = Instant::now();
    while found.is_empty() && begin.elapsed().as_secs() < 20 {
        run(app, 0.1);
        std::thread::sleep(Duration::from_millis(2));
        let world = app.world_mut();
        found = world
            .query::<(Entity, &Owner, &oc_figures::wants::Colours)>()
            .iter(world)
            .filter(|g| g.1.0 == "hideouts")
            .map(|g| g.0)
            .collect();
    }
    assert!(!found.is_empty(), "nobody guards the depot");
    app.world_mut().write_message(oc_hideouts::wants::Sleep { who: found[0], seconds: 30.0 });
    run(app, 1.0);
    assert_eq!(app.world().get::<Act>(found[0]), Some(&Act::Limp));
}

/// The nearest cars of the traffic that drive in their lanes, with their drivers.
fn lanes(app: &mut App, me: Entity) -> Vec<(Entity, Entity)> {
    let from = at(app, me);
    let world = app.world_mut();
    let mut all: Vec<_> = world
        .query::<(Entity, &Vehicle, &Body, &Motion, &Owner)>()
        .iter(world)
        .filter(|c| *c.3 == Motion::Guided && c.4.0 == oc_traffic::wants::TRAFFIC)
        .filter_map(|c| Some((c.2.at.distance(from), c.0, c.1.seats[0]?)))
        .collect();
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    all.into_iter().map(|c| (c.1, c.2)).collect()
}
/// Puts the player on the ground some metres to the right of a car.
fn stand_by(app: &mut App, me: Entity, car: Entity) {
    let body = *app.world().get::<Body>(car).unwrap();
    let side = Vec3::new(-body.yaw.cos(), 0.0, body.yaw.sin()) * 6.0;
    app.world_mut().write_message(Teleport { who: me, at: body.at + side, yaw: body.yaw });
}

/// Shots by the street: some drivers hold up their hands, some leave the car and run. After a knock from the player some get out
/// to complain, get in again, and the car is back in its lane.
fn drivers(app: &mut App, me: Entity) {
    let (mut hands, mut ran) = (0, 0);
    // Whoever holds up their hands stands there for a while and stays the nearest: ask another one each time.
    let mut asked = Vec::new();
    for _ in 0..16 {
        if hands > 0 && ran > 0 {
            break;
        }
        let Some((car, driver)) = lanes(app, me).into_iter().find(|c| !asked.contains(&c.0)) else { break };
        asked.push(car);
        stand_by(app, me, car);
        run(app, 0.1);
        let Some(body) = app.world().get::<Body>(car).copied() else { continue };
        app.world_mut().write_message(Alarm { at: body.at, kind: AlarmKind::Gunshot, by: Some(me), reach: 80.0 });
        let mut seen = (false, false);
        for _ in 0..90 {
            app.update();
            let Ok(who) = app.world().get_entity(driver) else { break };
            seen.0 |= who.contains::<Seated>() && who.get::<Act>() == Some(&Act::HandsUp);
            seen.1 |= !who.contains::<Seated>();
        }
        hands += seen.0 as u32;
        ran += seen.1 as u32;
    }
    assert!(hands > 0 && ran > 0, "{hands} held up their hands, {ran} ran");

    // The player's own car is what knocks them, so somebody is to blame.
    // It is made here, out of everybody's way: one that was left in the street may be towed away before the next knock.
    let above = at(app, me) + Vec3::Y * 40.0;
    let mine = app.world_mut().spawn_empty().id();
    let (model, keeper, motion) = ("vireo_coupe".into(), Keeper::Player, Motion::Still);
    app.world_mut().write_message(MakeCar { entity: mine, owner: "test", model, paint: 0xffffff, keeper, at: above, yaw: 0.0, motion });
    run(app, 0.2);
    let (mut complained, mut back) = (0, 0);
    for _ in 0..10 {
        if complained > 0 && back > 0 {
            break;
        }
        let Some(&(car, driver)) = lanes(app, me).first() else { break };
        stand_by(app, me, car);
        run(app, 0.1);
        let Some(body) = app.world().get::<Body>(car).copied() else { continue };
        app.world_mut().entity_mut(car).insert(Motion::Free);
        app.world_mut().write_message(Crash { car, other: Some(mine), speed: 3.0, at: body.at });
        let mut out = false;
        for _ in 0..(18 * 30) {
            app.update();
            let world = app.world();
            let (Ok(auto), Ok(who)) = (world.get_entity(car), world.get_entity(driver)) else { break };
            out |= !who.contains::<Seated>() && who.get::<Act>() == Some(&Act::Talk);
            if who.contains::<Seated>() && auto.get::<Motion>() == Some(&Motion::Guided) {
                back += 1;
                break;
            }
        }
        complained += out as u32;
    }
    assert_eq!(app.world().get::<Vehicle>(mine).map(|v| v.keeper), Some(Keeper::Player), "our own car is gone");
    assert!(complained > 0 && back > 0, "{complained} complained, {back} drove on");
}

/// A car of the traffic whose driver nobody has seen yet: the player lets go of it once they are out, and they walk away.
fn broken_off(app: &mut App, me: Entity) {
    let home = at(app, me);
    let car = app.world_mut().spawn_empty().id();
    // The empty plaza, where no traffic comes by.
    let from = Vec3::new(73.0, 0.2, 66.0);
    let (model, keeper, motion) = ("mote_hatch".into(), Keeper::Civilian, Motion::Guided);
    let owner = oc_traffic::wants::TRAFFIC;
    app.world_mut().write_message(MakeCar { entity: car, owner, model, paint: 0xffffff, keeper, at: from, yaw: 0.0, motion });
    // Beside the driver's door.
    app.world_mut().write_message(Teleport { who: me, at: from + Vec3::X * 1.6, yaw: 0.0 });
    run(app, 0.2);
    app.world_mut().write_message(GetIn { who: me, car, seat: 0, force: true });
    let driver = (0..150).find_map(|_| {
        app.update();
        app.world_mut().query_filtered::<Entity, With<Invented>>().iter(app.world()).next()
    });
    let driver = driver.expect("nobody was pulled out");
    app.world_mut().write_message(Teleport { who: me, at: from + Vec3::X * 5.0, yaw: 0.0 });
    run(app, 1.0);
    let stood = at(app, driver);
    let mind = |app: &App| app.world().resource::<oc_people::plugin::People>().crowd.has(driver.to_bits());
    assert!(mind(app), "nobody looks after the driver");
    let gone = (0..240).any(|_| {
        app.update();
        app.world().get::<Body>(driver).is_none_or(|b| b.at.distance(stood) > 4.0)
    });
    assert!(gone, "the driver stands there for ever");
    app.world_mut().despawn(car);
    app.world_mut().write_message(Teleport { who: me, at: home, yaw: 0.0 });
    run(app, 0.2);
}

/// Every officer falls as soon as one comes: after the last car of the incident nobody comes any more.
fn supply(app: &mut App) {
    let (mut fallen, mut quiet) = (0, 0);
    // In half seconds.
    for i in 0..300 {
        if i % 6 == 0 {
            app.world_mut().write_message(oc_police::wants::SetStars { stars: 2 });
        }
        run(app, 0.5);
        let world = app.world_mut();
        let officers: Vec<(Entity, Vec3)> = world
            .query_filtered::<(Entity, &Person, &Body), Without<Dead>>()
            .iter(world)
            .filter(|p| p.1.role == Role::Officer)
            .map(|p| (p.0, p.2.at))
            .collect();
        quiet = if officers.is_empty() { quiet + 1 } else { 0 };
        for (who, at) in officers {
            fallen += 1;
            world.write_message(Hurt { who, by: None, amount: 1000.0, how: Harm::Shot, at, push: Vec3::ZERO });
        }
        if fallen > 0 && quiet > 50 {
            break;
        }
    }
    assert!(quiet > 50, "they still come after {fallen}");
    assert!((4..=16).contains(&fallen), "{fallen} officers");
}

/// Shots of others than the player: when, from where, and whether a soldier fired.
#[derive(Resource, Default)]
struct Shots(Vec<(f64, Vec2, bool)>);
fn count_shots(
    mut shots: ResMut<Shots>,
    clock: Res<Clock>,
    mut fired: MessageReader<Fired>,
    people: Query<(&Person, Has<oc_army::wants::Soldier>), Without<Player>>,
) {
    for f in fired.read() {
        if let Ok((person, soldier)) = people.get(f.by)
            && person.role == Role::Officer
        {
            shots.0.push((clock.seconds, Vec2::new(f.from.x, f.from.z), soldier));
        }
    }
}

/// Whether a soldier on foot could fire at the player now: near, and with no wall, no smoke and nobody else in the line.
fn a_soldier_could_fire(app: &mut App, me: Entity) -> bool {
    use oc_army::{flat, guns};
    let world = app.world_mut();
    let solids = world.resource::<Town>().solids.clone();
    let clouds: Vec<Vec3> = world.query_filtered::<&Body, With<oc_army::wants::SmokeCloud>>().iter(world).map(|b| b.at).collect();
    let mut people =
        world.query_filtered::<(Entity, &Body, Has<oc_army::wants::Soldier>), (With<Person>, Without<Dead>, Without<Seated>)>();
    let all: Vec<(Entity, Vec3, bool)> = people.iter(world).map(|p| (p.0, p.1.at, p.2)).collect();
    let Some(there) = all.iter().find(|p| p.0 == me).map(|p| p.1) else { return false };
    all.iter().filter(|p| p.2 && p.1.distance(there) < 60.0).any(|p| {
        let (gun, chest) = (p.1 + Vec3::Y * 1.4, there + Vec3::Y * 1.2);
        let (way, far) = ((chest - gun).normalize_or_zero(), chest.distance(gun));
        let others = || all.iter().filter(|o| o.0 != p.0 && o.0 != me).map(|o| flat(o.1));
        guns::clear_of(flat(gun), flat(chest), others(), 0.9, guns::scatter(far))
            && others().all(|o| o.distance(flat(there)) > guns::HOLD)
            && clouds.iter().all(|c| c.distance(gun + way * (*c - gun).dot(way).clamp(0.0, far)) > 5.0)
            && solids.sweep(gun, way, far, 0.05) >= far - 0.35
    })
}

/// Police and then soldiers shoot at a player who never fires: the street runs, and nobody comes strolling in.
fn bystanders(app: &mut App, me: Entity) {
    use oc_people::plugin::People;
    app.init_resource::<Shots>().add_systems(Last, count_shots);
    app.world_mut().write_message(oc_hud::wants::NewGame);
    run(app, 1.0);
    let street = Vec3::new(250.0, 0.2, 256.0);
    app.world_mut().write_message(Teleport { who: me, at: street, yaw: 0.0 });
    // Armed, so they shoot rather than reach for the handcuffs.
    app.world_mut().write_message(GiveWeapon { who: me, weapon: "pistol".into(), rounds: 30 });
    run(app, 4.0);
    let about = |app: &App, reach: f32| {
        let (here, crowd) = (at(app, me), &app.world().resource::<People>().crowd);
        crowd.minds.iter().filter(|m| m.at.distance(Vec2::new(here.x, here.z)) < reach).count()
    };
    let before = about(app, 45.0);
    assert!(before >= 4, "only {before} people in the street");
    app.world_mut().resource_mut::<Shots>().0.clear();

    let full = app.world().get::<Health>(me).unwrap().full;
    let (mut calm, mut total, mut strolled_in) = (0, 0, Vec::new());
    let (mut places, mut known) = (Vec::new(), std::collections::HashSet::new());
    let (mut police, mut army) = (0, 0);
    // In tenths of a second, since the first soldier came near on foot: all, those with a free line of fire, and with officers about.
    let (mut fight, mut free, mut crowded) = (0, 0, 0);
    for tenth in 0..1500 {
        if tenth % 30 == 0 {
            app.world_mut().write_message(oc_police::wants::SetStars { stars: 5 });
        }
        if at(app, me).distance(street) > 15.0 {
            app.world_mut().write_message(Teleport { who: me, at: street, yaw: 0.0 });
        }
        // Nothing kills this player.
        let mut health = app.world_mut().get_mut::<Health>(me).unwrap();
        (health.now, health.full) = (1e6, 1e6);
        run(app, 0.1);

        let world = app.world_mut();
        let now = world.resource::<Clock>().seconds;
        let everybody: Vec<u64> = world.query_filtered::<Entity, With<Person>>().iter(world).map(|e| e.to_bits()).collect();
        let (shots, people) = (&world.resource::<Shots>().0, world.resource::<People>());
        // Whoever is new in the city, not a driver who jumped out, came from outside the places known a moment ago.
        let new = people.crowd.minds.iter().filter(|m| tenth > 0 && !known.contains(&m.id));
        for m in new {
            // The place that lasts longest. One that ran out in this very tenth is free again.
            let inside = places.iter().filter(|p: &&oc_people::trouble::Place| p.at.distance(m.at) < p.radius);
            if let Some(left) = inside.map(|p| p.until - now).max_by(f64::total_cmp) {
                let _ = writeln!(std::io::stderr(), "joined: somebody new at {} where trouble lasts {left:.2} s more", m.at);
                strolled_in.extend((left > 0.0).then_some((tenth, m.at, m.doing)));
            }
        }
        known.extend(everybody);
        places = people.crowd.trouble.places.clone();
        if tenth % 5 == 0 {
            let lately: Vec<Vec2> = shots.iter().rev().take_while(|s| now - s.0 < 4.0).filter(|s| now - s.0 > 1.0).map(|s| s.1).collect();
            for m in people.crowd.minds.iter().filter(|m| lately.iter().any(|s| s.distance(m.at) < 30.0)) {
                total += 1;
                calm += m.doing.at_ease() as u32;
            }
        }
        (police, army) = shots.iter().fold((0, 0), |n, s| if s.2 { (n.0, n.1 + 1) } else { (n.0 + 1, n.1) });
        let here = at(app, me);
        let world = app.world_mut();
        let mut uniforms = world.query_filtered::<(&Person, &Body, Has<oc_army::wants::Soldier>), (Without<Dead>, Without<Seated>)>();
        let near = |soldier: bool, reach: f32, p: (&Person, &Body, bool)| {
            p.0.role == Role::Officer && p.2 == soldier && p.1.at.distance(here) < reach
        };
        if fight > 0 || uniforms.iter(world).any(|p| near(true, 60.0, p)) {
            fight += 1;
            // They warn first, and the police need a moment to get out of the way.
            crowded += (fight > 200 && uniforms.iter(world).filter(|p| near(false, 15.0, *p)).count() > 1) as u32;
            free += a_soldier_could_fire(app, me) as u32;
        }
        if fight >= 600 {
            break;
        }
    }
    // Also when it passes, which `println!` would not show.
    let _ = writeln!(std::io::stderr(), "joined: {police} shots by the police, {army} by soldiers, {calm} of {total} looks were calm");
    let times = format!("{fight} tenths of a second with soldiers, {free} with a free line of fire, {crowded} with officers in the way");
    let _ = writeln!(std::io::stderr(), "joined: {times}");
    assert!(police >= 20 && army >= 10, "{police} shots by the police, {army} by soldiers; {times}");
    // The army is a lasting danger: the police make way, so that soldiers have a line of fire, and they use it.
    assert!(fight >= 600 && crowded * 4 < fight && free * 4 > fight, "{times}");
    assert!(army * 20 > free, "{army} shots by soldiers; {times}");
    assert!(calm * 20 <= total, "{calm} of {total} stroll or chat beside the guns");
    assert!(strolled_in.is_empty(), "came into the fight: {strolled_in:?}");
    let left = about(app, 45.0);
    assert!(left * 2 <= before, "{before} people before, {left} in the fight");

    let mut health = app.world_mut().get_mut::<Health>(me).unwrap();
    (health.now, health.full) = (full, full);
    app.world_mut().write_message(oc_police::wants::ClearStars);
    run(app, 0.1);
}
