#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! OpenCityBevy. Without arguments it opens a window; `--smoke [--out <dir>] [--size <w>x<h>] [--limit <seconds>]` plays a fixed
//! route with no window at all.

use bevy::{
    app::ScheduleRunnerPlugin,
    log::{BoxedLayer, LogPlugin, tracing_subscriber::Layer},
    prelude::*,
    window::{ExitCondition, PresentMode, WindowResolution},
    winit::WinitPlugin,
};
use opencity_bevy::{game, smoke, window_check};
use std::{path::PathBuf, process::ExitCode, time::Duration};

fn count_errors(_: &mut App) -> Option<BoxedLayer> {
    Some(smoke::ErrorCounter.boxed())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let value = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1));
    let offscreen = args.iter().any(|a| a == "--smoke");
    let out = |name: &str| value("--out").map_or_else(|| PathBuf::from(name), PathBuf::from);
    let mut hidden = None;
    if args.iter().any(|a| a == "--window-check") {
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
        .set(LogPlugin { custom_layer: count_errors, ..default() });
    if offscreen {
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
    app.insert_resource(ClearColor(Color::BLACK)).add_plugins(game::GamePlugin { assets, output: size, offscreen });
    if offscreen {
        let dir = out("test-results/smoke");
        let limit = value("--limit").and_then(|s| s.parse().ok()).unwrap_or(240.0);
        app.add_plugins(smoke::SmokePlugin { dir, limit });
    }
    if let Some(desktop) = hidden {
        app.add_plugins(window_check::WindowCheckPlugin { dir: out("test-results/window"), desktop });
    }
    match app.run() {
        AppExit::Success => ExitCode::SUCCESS,
        AppExit::Error(code) => ExitCode::from(code.get()),
    }
}
