//! The game as players get it, without what is not ready for them yet, runs without a fault of the engine. Every other test
//! is a debug build, where all of that is in. Needs the city: `node tools/fetch-assets.mjs`.

use bevy::{
    ecs::message::Messages,
    prelude::*,
    tasks::{AsyncComputeTaskPool, block_on},
    time::TimeUpdateStrategy,
};
use opencity_bevy::{
    faults,
    game::{Game, Loader},
    stage, start,
    systems::AsReleased,
};
use std::{path::Path, time::Duration};

fn frame(app: &mut App) {
    app.update();
    block_on(AsyncComputeTaskPool::get().spawn(async {}));
}

#[test]
fn the_game_as_players_get_it_runs_without_a_fault() {
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    if !assets.join("imported/city-export/layout.json").exists() {
        println!("skipped: the city is not there");
        return;
    }
    let mut app = App::new();
    start::add_bare(&mut app, &assets, 3);
    app.insert_resource(AsReleased);
    start::add_game(&mut app, &assets, false, true);
    // What draws has systems of its own, and they run here with no graphics card behind them.
    app.add_plugins(stage::StagePlugin { assets: assets.clone(), output: UVec2::new(320, 180), offscreen: true });
    // As in the program: a system that does not get what it asks for is left out, and it is written down.
    app.set_error_handler(faults::handle);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(1.0 / 30.0)))
        .add_systems(Startup, |mut loader: ResMut<Loader>| loader.wait());
    app.finish();
    app.cleanup();
    let ready = (0..60).any(|_| {
        frame(&mut app);
        app.world().get_resource::<Game>().is_some_and(|g| g.ready)
    });
    assert!(ready, "the city never came");
    (0..300).for_each(|_| frame(&mut app));

    // The seasons are in the released game, and a new game starts in spring or summer, never in winter.
    let seasons = app.world().resource::<oc_sky::plugin::Seasons>();
    assert!(seasons.on, "the seasons are off in the released game");
    let day = app.world().resource::<oc_contract::Clock>().day;
    let season = oc_sky::season::season_of_day(day);
    assert!(
        matches!(season, oc_sky::season::Season::Spring | oc_sky::season::Season::Summer),
        "a new game starts in {season:?} (day {day})"
    );

    // What is not ready for players is not in their game: no hacking app and no hacking jobs, no laundry, no building plots.
    // (The seasons above are on; these are the plugins that `early()` gates, and `AsReleased` must switch them off.)
    assert!(app.world().get_resource::<Messages<oc_hacking::plugin::Open>>().is_none(), "the hacking app is on the phone");
    assert!(app.world().get_resource::<oc_missions::plugin::HackingJobs>().is_none(), "the hacking jobs are in the game");
    assert!(app.world().get_resource::<oc_laundry::plugin::Laundering>().is_none(), "the laundry is in the game");
    assert!(app.world().get_resource::<oc_build::plugin::Yard>().is_none(), "the building plots are in the game");

    let found: Vec<String> = faults::all().iter().map(|f| format!("{} times: {}", f.times, f.text)).collect();
    assert!(found.is_empty(), "engine faults:\n{}", found.join("\n"));
}
