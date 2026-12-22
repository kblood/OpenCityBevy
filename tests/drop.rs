//! A mission that ends in the moment it begins, in the whole game: failed, caught, or left for another one. What it had just asked the
//! other systems for must not stop the game. Needs the city: `node tools/fetch-assets.mjs`.

use bevy::{
    input::{ButtonState, keyboard::KeyboardInput},
    prelude::*,
    time::TimeUpdateStrategy,
};
use oc_contract::*;
use oc_missions::{
    mission::Mission,
    wants::{StartAt, Step},
};
use opencity_bevy::{game::Game, start};
use std::{
    path::Path,
    time::{Duration, Instant},
};

fn key(app: &mut App, state: ButtonState) {
    let (key_code, logical_key) = (KeyCode::KeyE, bevy::input::keyboard::Key::Character("e".into()));
    let window = Entity::PLACEHOLDER;
    app.world_mut().write_message(KeyboardInput { key_code, logical_key, state, text: None, repeat: false, window });
}
fn frames(app: &mut App, n: usize) {
    for _ in 0..n {
        app.update();
    }
}
fn stand_at(app: &mut App, id: &str) {
    app.world_mut().write_message(StartAt { id: id.into(), tags: Vec::new() });
    frames(app, 12);
}
/// Presses E at the start of a mission until it is on.
fn begin(app: &mut App, id: &str) {
    for _ in 0..8 {
        key(app, ButtonState::Pressed);
        for _ in 0..3 {
            app.update();
            if app.world().resource::<Step>().mission == id {
                key(app, ButtonState::Released);
                return;
            }
        }
        key(app, ButtonState::Released);
        frames(app, 3);
    }
    panic!("{id} does not begin");
}

#[test]
fn every_mission_can_be_dropped_the_moment_it_begins() {
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    if !assets.join("imported/city-export/layout.json").exists() {
        println!("skipped: the city is not there");
        return;
    }
    let mut app = App::new();
    start::add_bare(&mut app, &assets, 3);
    start::add_game(&mut app, &assets, true, true);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(1.0 / 30.0)));
    app.finish();
    app.cleanup();
    let from = Instant::now();
    while !app.world().get_resource::<Game>().is_some_and(|g| g.ready) {
        assert!(from.elapsed().as_secs() < 90, "the city never came");
        std::thread::sleep(Duration::from_millis(5));
        app.update();
    }
    frames(&mut app, 60);

    // As it happened: off to another mission in the same frame, and one, two and three frames after the first one began.
    for wait in 0..4 {
        stand_at(&mut app, "final-notice");
        begin(&mut app, "final-notice");
        frames(&mut app, wait);
        stand_at(&mut app, "ground-school");
        begin(&mut app, "ground-school");
        frames(&mut app, 40);
        assert_eq!(app.world().resource::<Step>().mission, "ground-school");
    }

    // Each of them begins, ends at once with an arrest, and can be begun again on the spot.
    let missions = Mission::read_all(&assets.join("missions")).unwrap();
    for (i, id) in missions.keys().enumerate() {
        stand_at(&mut app, id);
        begin(&mut app, id);
        frames(&mut app, i % 3);
        app.world_mut().write_message(Setback { arrested: true });
        frames(&mut app, 8);
        assert_eq!(app.world().resource::<Step>().mission, "", "{id} goes on after an arrest");
        stand_at(&mut app, id);
        begin(&mut app, id);
        frames(&mut app, 8);
    }
}
