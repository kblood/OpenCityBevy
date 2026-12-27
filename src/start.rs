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
use std::{path::Path, time::Duration};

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
        saves = Some(Store::new(oc_platform::env::temp_dir().join(format!("opencity-bevy-{}", oc_platform::process::id()))));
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
