#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! OpenCityBevy. Without arguments it opens a window; `--smoke [--out <dir>] [--size <w>x<h>] [--limit <seconds>]` plays a fixed
//! route with no window at all. `--headless --seconds <n> [--seed <n>] [--bot] [--fps <n>] [--threads <n>] [--limit <seconds>]
//! [--out <file>]` plays without drawing and prints a JSON summary. `--bot` lets the wandering bot play, also in a window.

use bevy::{
    app::{ScheduleRunnerPlugin, TaskPoolPlugin},
    audio::{AudioPlugin, AudioSource},
    log::{BoxedLayer, LogPlugin, tracing_subscriber::Layer},
    prelude::*,
    render::{
        RenderPlugin,
        settings::{RenderCreation, WgpuSettings},
    },
    window::{ExitCondition, PresentMode, WindowResolution},
    winit::WinitPlugin,
};
use oc_economy::save::Store;
use oc_hud::wants::{AtTitle, SettingsFile};
use opencity_bevy::{bot, core, game, headless, smoke, stage, systems, window_check};
use std::{path::PathBuf, process::ExitCode, time::Duration};

fn count_errors(_: &mut App) -> Option<BoxedLayer> {
    Some(smoke::ErrorCounter.boxed())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let value = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1));
    let flag = |name: &str| args.iter().any(|a| a == name);
    let number = |name: &str, otherwise: f32| value(name).and_then(|s| s.parse().ok()).unwrap_or(otherwise);
    let (bare, offscreen) = (flag("--headless"), flag("--smoke"));
    let out = |name: &str| value("--out").map_or_else(|| PathBuf::from(name), PathBuf::from);
    let mut hidden = None;
    if flag("--window-check") {
        match window_check::allowed() {
            Ok(desktop) => hidden = Some(desktop),
            Err(e) => {
                eprintln!("OpenCityBevy: {e}");
                return ExitCode::from(3);
            }
        }
        let _ = std::fs::create_dir_all(out("test-results/window"));
    }
    let assets = match game::find_assets() {
        Ok(path) => path,
        Err(e) => {
            eprintln!("OpenCityBevy: {e}");
            return ExitCode::from(2);
        }
    };
    let size = value("--size")
        .and_then(|s| s.split_once('x'))
        .and_then(|(w, h)| Some(UVec2::new(w.parse().ok()?, h.parse().ok()?)))
        .unwrap_or(if offscreen { UVec2::new(1920, 1080) } else { UVec2::new(1280, 720) });

    let mut app = App::new();
    let plugins = DefaultPlugins
        .set(AssetPlugin { file_path: assets.to_string_lossy().into_owned(), ..default() })
        .set(ImagePlugin::default_nearest())
        .set(LogPlugin { custom_layer: count_errors, ..default() })
        // Bevy's own opens the sound device at once; the sound crate adds it when this run may be heard.
        .disable::<AudioPlugin>();
    let automatic = bare || offscreen || hidden.is_some() || flag("--bot");
    if bare {
        // Bevy's own plugins stay, so that the systems find the asset stores they expect; no device is ever opened.
        let nothing = WgpuSettings { backends: None, ..default() };
        let threads = number("--threads", 3.0).clamp(1.0, 64.0) as usize;
        app.add_plugins((
            plugins
                .set(WindowPlugin { primary_window: None, exit_condition: ExitCondition::DontExit, ..default() })
                .set(RenderPlugin { render_creation: RenderCreation::Automatic(Box::new(nothing)), ..default() })
                .set(TaskPoolPlugin { task_pool_options: TaskPoolOptions::with_num_threads(threads) })
                .disable::<WinitPlugin>(),
            ScheduleRunnerPlugin::run_loop(Duration::ZERO),
        ));
    } else if offscreen {
        app.add_plugins((
            plugins
                .set(WindowPlugin { primary_window: None, exit_condition: ExitCondition::DontExit, ..default() })
                .disable::<WinitPlugin>(),
            ScheduleRunnerPlugin::run_loop(Duration::ZERO),
        ));
    } else {
        app.add_plugins(plugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "OpenCityBevy".into(),
                // One dot of the picture is a whole number of screen pixels, whatever the desktop's scaling.
                resolution: WindowResolution::new(size.x, size.y).with_scale_factor_override(1.0),
                present_mode: PresentMode::AutoVsync,
                focused: hidden.is_none(),
                ..default()
            }),
            ..default()
        }));
    }
    let mut saves = None;
    if automatic {
        // Nothing to hear, and nothing of the player's own is read or written.
        saves = Some(Store::new(std::env::temp_dir().join(format!("opencity-bevy-{}", std::process::id()))));
        app.insert_resource(oc_sound::wants::Muted).insert_resource(SettingsFile(None));
    }
    app.insert_resource(ClearColor(Color::BLACK)).insert_resource(AtTitle(!automatic)).add_plugins((
        core::CorePlugin,
        game::GamePlugin { assets: assets.clone(), bare },
        systems::SystemsPlugin { saves },
    ));
    if !app.is_plugin_added::<AudioPlugin>() {
        app.init_asset::<AudioSource>();
    }
    if !bare {
        app.add_plugins(stage::StagePlugin { assets, output: size, offscreen });
    }
    let seed = value("--seed").and_then(|s| s.parse().ok()).unwrap_or(1);
    if flag("--bot") {
        app.add_plugins(bot::BotPlugin { seed });
        if !bare && !offscreen {
            app.add_plugins(smoke::PacePlugin);
        }
    }
    if bare {
        let seconds = number("--seconds", 60.0);
        app.add_plugins(headless::HeadlessPlugin {
            seconds,
            seed,
            fps: number("--fps", 30.0),
            limit: number("--limit", 60.0 + seconds * 2.0),
            out: value("--out").map(PathBuf::from),
        });
    }
    if offscreen {
        let dir = out("test-results/smoke");
        let limit = value("--limit").and_then(|s| s.parse().ok()).unwrap_or(300.0);
        app.add_plugins(smoke::SmokePlugin { dir, limit });
    }
    if let Some(desktop) = hidden {
        app.add_plugins(window_check::WindowCheckPlugin { dir: out("test-results/window"), desktop });
    }
    // A panic in any system ends the run; without a window its text must still reach whoever reads the summary.
    let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| app.run()));
    match run {
        Ok(AppExit::Success) => ExitCode::SUCCESS,
        Ok(AppExit::Error(code)) => ExitCode::from(code.get()),
        Err(cause) => {
            let text = cause.downcast_ref::<String>().map(String::as_str).or(cause.downcast_ref::<&str>().copied());
            if bare {
                let report = serde_json::json!({ "schema": "opencity-bevy.headless.v1", "pass": false, "seed": seed, "panic": text });
                println!("{report:#}");
            }
            ExitCode::from(101)
        }
    }
}
