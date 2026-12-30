//! Every sequence in the real city, with the whole game round it. Needs the city: `node tools/fetch-assets.mjs`.

use bevy::{
    input::{ButtonState, keyboard::KeyboardInput},
    prelude::*,
    time::TimeUpdateStrategy,
};
use oc_contract::*;
use oc_hud::{
    settings::Settings,
    wants::{AtTitle, Film as Screen, LoadSlot, NewGame},
};
use oc_scenes::{
    crowd::{SEED, Streets, fill},
    film::Film,
    plugin::Scenes,
    scene::Scene,
    wants::{Roll, Rolled, Showing},
};
use opencity_bevy::{
    game::Game,
    join::scenes::{FilmsOff, Moves},
    start,
};
use std::{
    path::Path,
    time::{Duration, Instant},
};

const DT: f32 = 0.05;

#[derive(Resource, Default)]
struct Heard(Vec<Rolled>);
fn hear(mut heard: ResMut<Heard>, mut rolled: MessageReader<Rolled>) {
    heard.0.extend(rolled.read().cloned());
}

fn app() -> Option<App> {
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    if !assets.join("imported/city-export/layout.json").exists() {
        println!("skipped: the city is not there");
        return None;
    }
    let mut app = App::new();
    start::add_bare(&mut app, &assets, 3);
    start::add_game(&mut app, &assets, true, true);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(DT))).init_resource::<Heard>().add_systems(Last, hear);
    app.finish();
    app.cleanup();
    let begin = Instant::now();
    while !app.world().get_resource::<Game>().is_some_and(|g| g.ready) {
        assert!(begin.elapsed().as_secs() < 90, "the city never came");
        std::thread::sleep(Duration::from_millis(5));
        app.update();
    }
    run(&mut app, 3.0);
    assert!(app.world().resource::<FilmsOff>().0, "a test has to ask for them");
    app.world_mut().resource_mut::<FilmsOff>().0 = false;
    Some(app)
}
fn run(app: &mut App, seconds: f32) {
    for _ in 0..(seconds / DT) as usize {
        app.update();
    }
}
fn showing(app: &App) -> &Showing {
    app.world().resource::<Showing>()
}
fn key(app: &mut App, state: ButtonState) {
    press(app, KeyCode::Space, state);
}
fn press(app: &mut App, key_code: KeyCode, state: ButtonState) {
    use bevy::input::keyboard::{Key, NativeKey};
    let logical_key = Key::Unidentified(NativeKey::Unidentified);
    app.world_mut().write_message(KeyboardInput { key_code, logical_key, state, text: None, repeat: false, window: Entity::PLACEHOLDER });
}

/// Everything a player could notice afterwards.
fn state(app: &mut App) -> String {
    let world = app.world_mut();
    let mut bodies: Vec<String> = world
        .query_filtered::<(Entity, &Body, Option<&Act>, Option<&Health>, Option<&Vehicle>, Option<&Seated>, &Transform), Without<Cast>>()
        .iter(world)
        .map(|(e, b, act, health, car, seated, t)| format!("{e} {b:?} {act:?} {health:?} {car:?} {seated:?} {:?}", t.translation))
        .collect();
    let mut drawn = world.query_filtered::<(Entity, &Visibility), (Without<Cast>, Or<(With<Body>, With<Moves>)>)>();
    bodies.extend(drawn.iter(world).map(|(e, seen)| format!("{e} {seen:?}")));
    bodies.sort();
    let eye = &world.resource::<Game>().eye;
    let eye = format!("{} {} {} {} {}", eye.place, eye.yaw, eye.pitch, eye.fov, eye.roll);
    let clock = world.resource::<Clock>();
    let clock = format!("{} {} {}", clock.seconds, clock.day, clock.hour);
    let rest = (world.resource::<Wallet>().cash, world.resource::<Wanted>(), world.resource::<Weather>(), &world.resource::<Goal>().text);
    let saves = &world.resource::<SaveParts>().0;
    let view = world.resource::<View>();
    format!("{eye}\n{clock}\n{rest:?}\n{view:?}\n{saves:?}\n{}", bodies.join("\n"))
}

/// Whoever of the city would hang still in the picture of a sequence.
fn left_standing(app: &mut App) -> usize {
    let world = app.world_mut();
    let mut all = world.query_filtered::<&Visibility, (Without<Cast>, Without<ChildOf>, Or<(With<Body>, With<Moves>)>)>();
    all.iter(world).filter(|seen| **seen != Visibility::Hidden).count()
}

/// Plays it to its end, the key held from this second of it on, and says how long it took.
fn play(app: &mut App, id: &str, skip: Option<f32>) -> f32 {
    app.world_mut().resource_mut::<Heard>().0.clear();
    app.world_mut().write_message(Roll(id.into()));
    let (mut before, mut took, mut held, mut seen) = (None, 0.0, false, false);
    loop {
        app.update();
        took += DT;
        assert!(took < 110.0, "{id} never ends");
        let s = showing(app);
        let (on, still) = (s.on, s.frozen && s.picture.is_none());
        if s.picture.as_ref().is_some_and(|p| !p.live) {
            let t = s.t;
            assert_eq!(left_standing(app), 0, "in the picture of {id} at {t} s");
        }
        seen |= on;
        if !on && !seen {
            assert!(took < 3.0, "{id} does not begin");
            continue;
        }
        if on && still && before.is_none() && app.world().resource::<Pressed>().focus == Focus::Paused {
            before = Some(state(app));
        }
        if on && !held && skip.is_some_and(|at| took >= at) {
            key(app, ButtonState::Pressed);
            held = true;
        }
        if !on {
            break;
        }
    }
    let (before, after) = (before.unwrap_or_else(|| panic!("{id} from {skip:?}: the game never stood still")), state(app));
    let other = before.lines().zip(after.lines()).find(|(a, b)| a != b);
    assert!(other.is_none() && before.len() == after.len(), "{id} skipped at {skip:?} leaves something behind: {other:#?}");
    assert_eq!(app.world().resource::<Heard>().0, [Rolled { id: id.into(), skipped: skip.is_some() }]);
    if held {
        key(app, ButtonState::Released);
    }
    // The black goes away and the player has the keys again.
    run(app, 0.8);
    assert_eq!(app.world().resource::<Pressed>().focus, Focus::Game, "after {id}");
    assert_eq!(app.world().resource::<Screen>().black, 0.0);
    let world = app.world_mut();
    assert_eq!(world.query_filtered::<(), With<Cast>>().iter(world).count(), 0, "the cast of {id} is still there");
    took
}

#[test]
fn watched_or_skipped_the_world_is_the_same() {
    let Some(mut app) = app() else { return };
    let mut ids: Vec<String> = app.world().resource::<Scenes>().0.keys().cloned().collect();
    ids.sort();
    assert!(ids.iter().any(|id| id == "intro"));
    for id in &ids {
        let whole = play(&mut app, id, None);
        for at in [0.0, 2.0, whole / 2.0] {
            let took = play(&mut app, id, Some(at));
            assert!(took < at + 1.7, "{id}, held from {at} s, goes on until {took}");
        }
        // The same when the player has chosen short ones.
        app.world_mut().resource_mut::<Settings>().films = 1;
        let short = play(&mut app, id, None);
        assert!(short <= whole, "{id} takes {short} s when it is short");
        play(&mut app, id, Some(short / 2.0));
        app.world_mut().resource_mut::<Settings>().films = 0;
    }
    switched_off(&mut app, &ids);
    taps_and_pauses(&mut app);
    begins_a_game(&mut app);
    leaves_for_the_title(&mut app);
}

/// Off means that the game does not even stop, and whoever waits for one still hears that it is over.
fn switched_off(app: &mut App, ids: &[String]) {
    app.world_mut().resource_mut::<Settings>().films = 2;
    app.world_mut().resource_mut::<Heard>().0.clear();
    for id in ids {
        app.world_mut().write_message(Roll(id.clone()));
        let before = app.world().resource::<Clock>().seconds;
        app.update();
        app.update();
        assert!(!showing(app).on && !app.world().resource::<Filming>().on && !app.world().resource::<Screen>().on, "{id}");
        assert_eq!(app.world().resource::<Pressed>().focus, Focus::Game, "{id}");
        assert!(app.world().resource::<Clock>().seconds > before, "the game stops for {id}");
    }
    let over: Vec<Rolled> = ids.iter().map(|id| Rolled { id: id.clone(), skipped: true }).collect();
    assert_eq!(app.world().resource::<Heard>().0, over);
    app.world_mut().resource_mut::<Settings>().films = 0;
}

/// "Main menu" in the middle of one: it does not go on behind the title page, nor does the one that waited after it.
fn leaves_for_the_title(app: &mut App) {
    app.world_mut().write_message(Roll("act-two".into()));
    app.world_mut().write_message(Roll("lamps".into()));
    run(app, 5.0);
    assert!(showing(app).on && showing(app).picture.is_some());
    app.world_mut().resource_mut::<AtTitle>().0 = true;
    for _ in 0..40 {
        app.update();
        assert!(!showing(app).on && !app.world().resource::<Filming>().on, "{} goes on behind the title page", showing(app).id);
    }
    assert_eq!(app.world().resource::<Screen>().black, 0.0);
    let world = app.world_mut();
    assert_eq!(world.query_filtered::<(), With<Cast>>().iter(world).count(), 0);
}

/// A tap leaves it running, the pause menu holds it still, and afterwards it can still be skipped.
fn taps_and_pauses(app: &mut App) {
    app.world_mut().write_message(Roll("intro".into()));
    run(app, 4.0);
    key(app, ButtonState::Pressed);
    run(app, 0.25);
    key(app, ButtonState::Released);
    run(app, 1.0);
    let t = showing(app).t;
    assert!(showing(app).on && t > 1.0 && showing(app).ring == 0.0, "a tap ends it: {t}");
    let tap = |app: &mut App| {
        press(app, KeyCode::Escape, ButtonState::Pressed);
        run(app, 0.1);
        press(app, KeyCode::Escape, ButtonState::Released);
        run(app, 0.5);
    };
    tap(app);
    let still = showing(app).t;
    run(app, 1.0);
    assert!(showing(app).on && showing(app).t == still, "it goes on under the pause menu");
    tap(app);
    run(app, 0.5);
    assert!(showing(app).t > still, "it does not go on after the pause");
    key(app, ButtonState::Pressed);
    run(app, 1.2);
    key(app, ButtonState::Released);
    run(app, 0.8);
    assert!(!showing(app).on && app.world().resource::<Pressed>().focus == Focus::Game);
}

/// A new game has its intro and nothing of the old game is seen before it; a loaded one has none.
fn begins_a_game(app: &mut App) {
    app.world_mut().write_message(NewGame);
    app.update();
    let mut frames = 0;
    while !showing(app).on {
        assert!(app.world().resource::<Screen>().black == 1.0 && frames < 40, "the city flashes up in frame {frames}");
        app.update();
        frames += 1;
    }
    assert_eq!(showing(app).id, "intro");
    let mut last = Vec3::ZERO;
    while showing(app).on {
        last = app.world().resource::<Game>().eye.place;
        app.update();
    }
    let game = app.world().resource::<Game>();
    let (me, own, spawn) = (game.me, game.eye.place, game.places.spawn);
    assert!(last.distance(own) < 0.4, "the picture jumps from {last} to {own}");
    assert!(app.world().get::<Body>(me).unwrap().at.distance(spawn) < 1.0);
    let hour = app.world().resource::<Clock>().hour;
    assert!((hour - oc_sky::look::FIRST_HOUR).abs() < 0.1, "it is {hour}");
    assert_eq!(app.world().resource::<Wallet>().cash, oc_economy::money::STARTING_CASH);
    app.world_mut().write_message(LoadSlot("0".into()));
    for _ in 0..40 {
        app.update();
        assert!(!showing(app).on, "a loaded game has no intro");
    }
}

#[test]
fn nobody_and_no_camera_is_in_anything() {
    let Some(app) = app() else { return };
    let (town, scenes) = (app.world().resource::<Town>(), app.world().resource::<Scenes>());
    let anchors = oc_city::graph::read_anchors(&town.folder).unwrap();
    let streets = Streets::read(&town.folder).unwrap();
    let spawn = app.world().resource::<Game>().places.spawn;
    let anchor = |name: &str| if name == "me" { Some(spawn) } else { anchors.iter().find(|a| a.name == name).map(|a| a.at()) };
    let look = |scene: &Scene| -> Vec<String> {
        let mut film = match Film::settle_in(scene, false, &anchor, &town.solids) {
            Ok(film) => film.expect("no shots"),
            Err(e) => return vec![e],
        };
        for (i, cut) in film.cuts.iter_mut().enumerate() {
            fill(cut, i, SEED, &streets, &town.solids);
        }
        let mut faults = film.faults(&town.solids);
        // Half of the crowd that was asked for is there.
        for (i, cut) in film.cuts.iter().enumerate() {
            let (asked, there) = (cut.shot.crowd[0] + cut.shot.crowd[1], cut.going.len() - cut.shot.act.len());
            if there * 2 < asked {
                faults.push(format!("{} shot {i}: only {there} of {asked} passers-by", scene.id));
            }
        }
        faults
    };
    let faults: Vec<String> = std::thread::scope(|s| {
        let all: Vec<_> = scenes.0.values().map(|scene| s.spawn(|| look(scene))).collect();
        all.into_iter().flat_map(|t| t.join().unwrap()).collect()
    });
    assert!(faults.is_empty(), "{faults:#?}");
}

/// What the pictures of every film look like, checked on the picture itself. The faults that are known and accepted are listed in
/// `KNOWN`, each with the reason; anything else is a new fault and fails the test.
#[test]
fn the_pictures_of_every_film_are_clear() {
    let Some(app) = app() else { return };
    let (town, scenes) = (app.world().resource::<Town>(), app.world().resource::<Scenes>());
    let anchors = oc_city::graph::read_anchors(&town.folder).unwrap();
    let streets = Streets::read(&town.folder).unwrap();
    let spawn = app.world().resource::<Game>().places.spawn;
    let anchor = |name: &str| if name == "me" { Some(spawn) } else { anchors.iter().find(|a| a.name == name).map(|a| a.at()) };
    let look = |scene: &Scene| -> Vec<String> {
        let mut film = match Film::settle_in(scene, false, &anchor, &town.solids) {
            Ok(film) => film.expect("no shots"),
            Err(e) => return vec![e],
        };
        for (i, cut) in film.cuts.iter_mut().enumerate() {
            fill(cut, i, SEED, &streets, &town.solids);
        }
        film.picture_faults(&town.solids)
    };
    let faults: Vec<String> = std::thread::scope(|s| {
        let all: Vec<_> = scenes.0.values().map(|scene| s.spawn(|| look(scene))).collect();
        all.into_iter().flat_map(|t| t.join().unwrap()).collect()
    });
    let mut faults = faults;
    faults.sort();
    println!("{} picture faults:\n{}", faults.len(), faults.join("\n"));
    let unknown: Vec<&String> = faults.iter().filter(|f| !KNOWN.iter().any(|k| f.contains(k))).collect();
    assert!(unknown.is_empty(), "{unknown:#?}");
}

/// Accepted by hand, each with its reason: part of a fault's text, and why it stays. These speak from outside the picture by the
/// look of their lines (a loudspeaker, a radio, a voice in the next room), so they are not clearly wrong; each would be added to
/// `voices_off` of its shot if the coordinator confirms it when playing.
const KNOWN: &[&str] = &[
    // A voice off: the captain on the loudspeaker of the cordon.
    "act-four shot 0: captain speaks",
    // A voice off: Mara on the radio of the harbour, who is not in the cast of the film.
    "act-two shot 0: mara speaks",
    // A voice off: the regatta's loudspeaker.
    "applause shot 0: fairweather speaks",
    // Voices off: the radio stations of the intro, named as the stations are.
    "intro shot 0: quiet hours speaks",
    "intro shot 1: low tide speaks",
    "intro shot 3: chrome hours speaks",
    // A voice off: Iona on the phone, heard before she is seen.
    "nineteen-minutes shot 0: iona speaks",
];
