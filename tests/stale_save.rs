//! An automatic run finds no saved game, whatever an earlier run with the same process number left in the temporary folder.
//! Windows gives out those numbers again. In a file of its own, so that no other test's game is in the process.
//! Needs the city: `node tools/fetch-assets.mjs`.

use bevy::{
    prelude::*,
    tasks::{AsyncComputeTaskPool, block_on},
    time::TimeUpdateStrategy,
};
use oc_hud::wants::{AtTitle, SaveBook};
use opencity_bevy::{
    game::{Game, Loader},
    start,
};
use std::{fs, path::Path, time::Duration};

/// As a run that ended on the water by the harbour left it.
const LEFT: &str = r#"{"schema":"opencity-bevy.save","version":1,"saved":1798374974,"played":17.8,"day":0,"hour":13.1,
"place":"Downtown","player":{"at":[633.6,-1.45,56.0],"yaw":0.0,"health":100.0,"armour":0.0,"look":1},"cash":550}"#;

fn frame(app: &mut App) {
    app.update();
    block_on(AsyncComputeTaskPool::get().spawn(async {}));
}

#[test]
fn a_save_left_in_the_temporary_folder_is_not_offered() {
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    if !assets.join("imported/city-export/layout.json").exists() {
        println!("skipped: the city is not there");
        return;
    }
    // Where an automatic run used to keep its saves, under the number of this very process.
    let old = std::env::temp_dir().join(format!("opencity-bevy-{}", std::process::id()));
    fs::create_dir_all(&old).unwrap();
    fs::write(old.join("auto.json"), LEFT).unwrap();

    let mut app = App::new();
    start::add_bare(&mut app, &assets, 3);
    start::add_game(&mut app, &assets, true, true);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(1.0 / 30.0)))
        .add_systems(Startup, |mut loader: ResMut<Loader>| loader.wait());
    // The title page reads which saved games there are; hosting from it goes on with the newest.
    app.world_mut().resource_mut::<AtTitle>().0 = true;
    app.finish();
    app.cleanup();
    let ready = (0..60).any(|_| {
        frame(&mut app);
        app.world().get_resource::<Game>().is_some_and(|g| g.ready)
    });
    assert!(ready, "the city never came");
    (0..90).for_each(|_| frame(&mut app));

    let found: Vec<String> = app.world().resource::<SaveBook>().slots.iter().map(|s| s.text.clone()).collect();
    _ = fs::remove_dir_all(&old);
    assert!(found.is_empty(), "an automatic run found a saved game it never made: {found:?}");
}
