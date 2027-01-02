//! A `--play` script is carried out by the game as players get it, without what is not ready for them yet. A play system that
//! asks for something only those parts have is left out of every frame, and every script then hangs. Needs the city:
//! `node tools/fetch-assets.mjs`.

use bevy::{
    prelude::*,
    tasks::{AsyncComputeTaskPool, block_on},
};
use opencity_bevy::{faults, game::Loader, play::PlayPlugin, stage, start, systems::AsReleased};
use std::{fs, path::Path};

#[test]
fn a_play_script_is_carried_out_in_the_game_as_players_get_it() {
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    if !assets.join("imported/city-export/layout.json").exists() {
        println!("skipped: the city is not there");
        return;
    }
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("released-play");
    fs::create_dir_all(&dir).unwrap();
    let script = dir.join("script.txt");
    fs::write(&script, "title off\nwait 1\ncash 500\nwait 1\n").unwrap();

    let mut app = App::new();
    start::add_bare(&mut app, &assets, 3);
    app.insert_resource(AsReleased);
    start::add_game(&mut app, &assets, false, true);
    app.add_plugins(stage::StagePlugin { assets: assets.clone(), output: UVec2::new(320, 180), offscreen: true });
    app.add_plugins(PlayPlugin { script, dir, limit: 600.0, haste: 1.0, hurry: true });
    app.set_error_handler(faults::handle);
    app.add_systems(Startup, |mut loader: ResMut<Loader>| loader.wait());
    app.finish();
    app.cleanup();

    // The script ends the game when its last line is done, and with success only when no step failed and nothing went wrong.
    let ended = (0..900).find_map(|_| {
        app.update();
        block_on(AsyncComputeTaskPool::get().spawn(async {}));
        app.should_exit()
    });
    let found: Vec<String> = faults::all().iter().map(|f| format!("{} times: {}", f.times, f.text)).collect();
    assert_eq!(ended, Some(AppExit::Success), "the script was not carried out; engine faults:\n{}", found.join("\n"));
}
