//! Puts the game together, for the program and for the tests that play all of it.

use crate::{core, game, join::scenes::FilmsOff, order, smoke, systems, timetable};
use bevy::{
    app::{PluginGroupBuilder, ScheduleRunnerPlugin, TaskPoolPlugin},
    audio::{AudioPlugin, AudioSource},
    log::{BoxedLayer, LogPlugin, tracing_subscriber::Layer},
    prelude::*,
    render::{
        RenderPlugin,
        settings::{MemoryHints, RenderCreation, WgpuSettings},
    },
    window::ExitCondition,
    winit::WinitPlugin,
};
use oc_economy::save::Store;
use oc_hud::wants::{AtTitle, SettingsFile};
use oc_platform::time::{SystemTime, UNIX_EPOCH};
use std::{
    path::{Path, PathBuf},
    sync::atomic::{AtomicU32, Ordering},
    time::Duration,
};

fn count_errors(_: &mut App) -> Option<BoxedLayer> {
    Some(smoke::ErrorCounter.boxed())
}

/// Bevy's own plugins as every run has them.
pub fn plugins(assets: &Path) -> PluginGroupBuilder {
    // Without a renderer Bevy itself complains that there is none.
    let filter = format!("{},bevy_extract=off", bevy::log::DEFAULT_FILTER);
    DefaultPlugins
        .set(AssetPlugin { file_path: assets.to_string_lossy().into_owned(), ..default() })
        .set(ImagePlugin::default_nearest())
        .set(LogPlugin { custom_layer: count_errors, filter, ..default() })
        // Bevy's own opens the sound device at once; the sound crate adds it when this run may be heard.
        .disable::<AudioPlugin>()
}

/// In which blocks the memory for the graphics card is asked for: `small`, or from so many to so many megabytes as in `64-256`; anything
/// else is as Bevy has it. Only to measure (`scripts/play/windows-stops.txt`).
pub fn with_card_memory(plugins: PluginGroupBuilder, blocks: Option<&str>) -> PluginGroupBuilder {
    let hints = match blocks {
        Some("small") => MemoryHints::MemoryUsage,
        Some(sizes) => {
            let Some((Ok(least), Ok(most))) = sizes.split_once('-').map(|(a, b)| (a.parse::<u64>(), b.parse::<u64>())) else {
                return plugins;
            };
            MemoryHints::Manual { suballocated_device_memory_block_size: least << 20..most << 20 }
        }
        None => return plugins,
    };
    let settings = WgpuSettings { memory_hints: hints, ..default() };
    plugins.set(RenderPlugin { render_creation: RenderCreation::Automatic(Box::new(settings)), ..default() })
}

/// Bevy without a window or a device. Its plugins stay, so that the systems find the asset stores they expect.
pub fn add_bare(app: &mut App, assets: &Path, threads: usize) {
    order::small_pads(app);
    let nothing = WgpuSettings { backends: None, ..default() };
    app.add_plugins((
        plugins(assets)
            .set(WindowPlugin { primary_window: None, exit_condition: ExitCondition::DontExit, ..default() })
            .set(RenderPlugin { render_creation: RenderCreation::Automatic(Box::new(nothing)), ..default() })
            .set(TaskPoolPlugin { task_pool_options: TaskPoolOptions::with_num_threads(threads) })
            .disable::<WinitPlugin>(),
        ScheduleRunnerPlugin::run_loop(Duration::ZERO),
    ));
}

/// Where an automatic run keeps its saved games. No run before it can have had the folder, though Windows gives a process
/// the number of one that has ended, and no other game in this process has it. It is taken away with the game.
#[derive(Resource)]
struct OwnFolder(PathBuf);

impl OwnFolder {
    fn new() -> Self {
        static MADE: AtomicU32 = AtomicU32::new(0);
        let since = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        let name = format!("opencity-bevy-{}-{since}-{}", oc_platform::process::id(), MADE.fetch_add(1, Ordering::Relaxed));
        Self(oc_platform::env::temp_dir().join(name))
    }
}

impl Drop for OwnFolder {
    fn drop(&mut self) {
        // A page in a browser is never left this way, and keeps nothing on a disk.
        #[cfg(not(target_family = "wasm"))]
        {
            // Not while a save is on its way into it.
            Store::new(&self.0).wait();
            _ = std::fs::remove_dir_all(&self.0);
        }
    }
}

/// The game itself, after Bevy's plugins. An `automatic` run is silent, and nothing of the player's own is read or written.
pub fn add_game(app: &mut App, assets: &Path, bare: bool, automatic: bool) {
    if bare {
        app.init_resource::<timetable::Timetable>();
        timetable::claim(app, "bevy");
    }
    order::keep(app);
    order::fill_up(app);
    let mut saves = None;
    if automatic {
        let own = OwnFolder::new();
        saves = Some(Store::new(&own.0));
        app.insert_resource(own);
        app.insert_resource(oc_sound::wants::Muted).insert_resource(SettingsFile(None)).insert_resource(FilmsOff(true));
    }
    app.insert_resource(oc_scenes::plugin::SceneFolder(assets.join("scenes")));
    app.insert_resource(ClearColor(Color::BLACK)).insert_resource(AtTitle(!automatic)).add_plugins((
        core::CorePlugin,
        game::GamePlugin { assets: assets.to_path_buf(), bare },
        systems::SystemsPlugin { saves, assets: assets.to_path_buf() },
    ));
    if !app.is_plugin_added::<AudioPlugin>() {
        app.init_asset::<AudioSource>();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_automatic_run_has_a_folder_of_its_own_and_takes_only_that_one_away() {
        let (first, second) = (OwnFolder::new(), OwnFolder::new());
        let (one, two) = (first.0.clone(), second.0.clone());
        assert_ne!(one, two, "two games in one process share their saves");
        // Never the folder under the number of the process alone, which an earlier run can have left, nor the player's own.
        let old = std::env::temp_dir().join(format!("opencity-bevy-{}", std::process::id()));
        for own in [&one, &two] {
            assert!(!own.exists() && *own != old && own.parent() == Some(std::env::temp_dir().as_path()), "{own:?}");
            assert!(!Store::usual().path(0).starts_with(own), "{own:?} holds the player's saves");
        }
        for folder in [&one, &two] {
            std::fs::create_dir_all(folder).unwrap();
            std::fs::write(folder.join("auto.json"), "a save").unwrap();
        }
        drop(first);
        assert!(!one.exists(), "its own folder is left behind");
        assert!(two.join("auto.json").exists(), "another game's folder went with it");
        drop(second);
        assert!(!two.exists());
    }
}
