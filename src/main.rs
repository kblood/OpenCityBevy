#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! OpenCityBevy. Without arguments it opens a window; `--smoke [--out <dir>] [--size <w>x<h>] [--limit <seconds>]` plays a fixed
//! route with no window at all. `--headless --seconds <n> [--seed <n>] [--bot] [--fps <n>] [--threads <n>] [--limit <seconds>]
//! [--at <x>,<z>] [--out <file>]` plays without drawing and prints a JSON summary. `--play <script> [--draw] [--hurry] [--out <dir>]` plays a
//! written script. `--bot` lets the wandering bot play, also in a window. `--host [port]` opens the game for friends, `--join
//! <address>` joins one, and `--name <name>` is what they see. A game opened by a script (`--play`) is reached from this machine
//! only; `--lan` opens it to the network, for a play between two machines.

use bevy::{
    app::ScheduleRunnerPlugin,
    prelude::*,
    window::{ExitCondition, PresentMode, WindowResolution},
    winit::WinitPlugin,
};
use oc_hud::wants::SettingsFile;
use opencity_bevy::{
    bot, copies, face, farewell, faults, game, headless, lights, limit, long, moving, net, order, play, smoke, stage, start, threads,
    timetable, window_check,
};
use std::{path::PathBuf, process::ExitCode, time::Duration};

fn main() -> ExitCode {
    #[cfg(target_arch = "wasm32")]
    if let Err(e) = opencity_bevy::web::unpack() {
        farewell::show(&e);
        return ExitCode::from(2);
    }
    let args: Vec<String> = oc_platform::env::args().skip(1).collect();
    let value = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1));
    if let Some(wrong) = copies::settle(value("--copies").map(String::as_str)) {
        eprintln!("OpenCityBevy: {wrong}");
    }
    let flag = |name: &str| args.iter().any(|a| a == name);
    let number = |name: &str, otherwise: f32| value(name).and_then(|s| s.parse().ok()).unwrap_or(otherwise);
    let script = value("--play").map(PathBuf::from);
    let (bare, offscreen) =
        (flag("--headless") || script.is_some() && !flag("--draw"), flag("--smoke") || script.is_some() && flag("--draw"));
    // In a page a script is played before everybody's eyes.
    let offscreen = offscreen && !cfg!(target_arch = "wasm32");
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
        let _ = oc_platform::fs::create_dir_all(out("test-results/window"));
    }
    // Nobody sits at a run that plays by itself.
    let automatic = bare || offscreen || script.is_some() || hidden.is_some() || flag("--bot");
    // Nor, perhaps, at a silent one: no box may wait there for somebody to close it.
    let alone = automatic || oc_platform::env::var_os("OPENCITY_MUTE").is_some_and(|v| !v.is_empty() && v != "0");
    let assets = match game::find_assets() {
        Ok(path) => path,
        Err(e) => {
            eprintln!("OpenCityBevy: {e}");
            if !alone {
                farewell::show(&e);
            }
            return ExitCode::from(2);
        }
    };
    let size = value("--size")
        .and_then(|s| s.split_once('x'))
        .and_then(|(w, h)| Some(UVec2::new(w.parse().ok()?, h.parse().ok()?)))
        .unwrap_or(if offscreen { UVec2::new(1920, 1080) } else { UVec2::new(1280, 720) });

    let mut app = App::new();
    // First of all, so that it holds for the drawing side as well.
    app.set_error_handler(faults::handle);
    order::small_pads(&mut app);
    #[cfg(target_arch = "wasm32")]
    app.add_plugins(opencity_bevy::web::WebPlugin);
    if bare {
        start::add_bare(&mut app, &assets, number("--threads", 3.0).clamp(1.0, 64.0) as usize);
    } else if offscreen {
        app.add_plugins((
            start::with_card_memory(start::plugins(&assets), value("--card-memory").map(String::as_str))
                .set(WindowPlugin { primary_window: None, exit_condition: ExitCondition::DontExit, ..default() })
                .disable::<WinitPlugin>(),
            ScheduleRunnerPlugin::run_loop(Duration::ZERO),
        ));
    } else {
        app.add_plugins(start::plugins(&assets).set(WindowPlugin {
            primary_window: Some(Window {
                #[cfg(target_arch = "wasm32")]
                canvas: Some(opencity_bevy::web::CANVAS.into()),
                #[cfg(target_arch = "wasm32")]
                fit_canvas_to_parent: true,
                title: "OpenCityBevy".into(),
                // One dot of the picture is a whole number of screen pixels, whatever the desktop's scaling.
                resolution: WindowResolution::new(size.x, size.y).with_scale_factor_override(1.0),
                present_mode: PresentMode::AutoVsync,
                focused: hidden.is_none(),
                ..default()
            }),
            ..default()
        }));
        app.add_plugins(face::FacePlugin);
    }
    let costs =
        |file: &PathBuf| oc_platform::fs::read_to_string(file).is_ok_and(|s| s.lines().any(|l| l.trim_start().starts_with("costs")));
    if !bare && script.as_ref().is_some_and(costs) {
        app.init_resource::<timetable::Timetable>();
        timetable::claim(&mut app, "bevy");
    }
    start::add_game(&mut app, &assets, bare, automatic);
    if !automatic {
        app.add_plugins(limit::LimitPlugin);
    }
    farewell::listen();
    let host = flag("--host").then(|| value("--host").and_then(|s| s.parse().ok()).unwrap_or(net::PORT));
    // A script's game stays on this machine, so that Windows asks nobody at it about the network.
    let local = script.is_some() && !flag("--lan");
    app.insert_resource(net::NetAsk { host, join: value("--join").cloned(), name: value("--name").cloned(), local });
    if !bare {
        app.add_plugins(stage::StagePlugin { assets, output: size, offscreen });
        timetable::claim(&mut app, "stage");
        app.add_plugins(long::LongPlugin);
        if let Some(lights) = lights::NoLightListsPlugin::asked(value("--light-lists").map(String::as_str)) {
            app.add_plugins(lights);
        }
        if let Some(moving) = moving::MovingPlugin::asked(value("--moving-shapes").map(String::as_str)) {
            app.add_plugins(moving);
        }
        if let Some(parts) = oc_hud::plugin::HudPartsPlugin::asked(value("--hud-picture").map(String::as_str)) {
            app.add_plugins(parts);
        }
    }
    let seed = value("--seed").and_then(|s| s.parse().ok()).unwrap_or(1);
    if flag("--bot") {
        // `--spot x,z`: the pace walk goes to the kerb nearest that point, for every seed alike.
        let spot = value("--spot").and_then(|s| s.split_once(',')).and_then(|(x, z)| Some(glam::Vec2::new(x.parse().ok()?, z.parse().ok()?)));
        app.add_plugins(bot::BotPlugin { seed, pace: flag("--pace"), spot });
        if !bare && !offscreen {
            app.add_plugins(smoke::PacePlugin);
        }
    }
    if let Some(script) = script {
        let (dir, limit) = (out("test-results/play"), number("--limit", 600.0));
        play::log_to(&dir);
        app.add_plugins(play::PlayPlugin { script, dir, limit, haste: number("--haste", 1.0), hurry: flag("--hurry") });
    } else if bare {
        let seconds = number("--seconds", 60.0);
        app.add_plugins(headless::HeadlessPlugin {
            seconds,
            seed,
            fps: number("--fps", 30.0),
            limit: number("--limit", 60.0 + seconds * 2.0),
            out: value("--out").map(PathBuf::from),
            at: value("--at").and_then(|v| v.split_once(',')).and_then(|(x, z)| Some(Vec2::new(x.parse().ok()?, z.parse().ok()?))),
        });
    } else if offscreen {
        let dir = out("test-results/smoke");
        let limit = value("--limit").and_then(|s| s.parse().ok()).unwrap_or(300.0);
        app.add_plugins(smoke::SmokePlugin { dir, limit });
    }
    let quality = value("--auto-quality").map(String::as_str);
    let finds = match quality {
        Some("measure") => limit::Finds::Nothing,
        _ if automatic => limit::Finds::Script,
        _ => limit::Finds::Player,
    };
    // `fixed` is what a player has who chose a quality by hand: all is there, and nothing measures. With `on` a script may say
    // `quality 1 auto`.
    if (matches!(quality, Some("measure" | "fixed" | "on")) && !bare) || (!automatic && quality != Some("off")) {
        app.add_plugins(limit::AutoQualityPlugin { finds });
    }

    if let Some(one_by_one) = threads::OneByOnePlugin::asked(value("--one-by-one").map(String::as_str)) {
        app.add_plugins(one_by_one);
    }

    if let Some(desktop) = hidden {
        app.add_plugins(window_check::WindowCheckPlugin { dir: out("test-results/window"), desktop });
    }
    // A panic in any system ends the run; without a window its text must still reach whoever reads the summary.
    let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| app.run()));
    // However it ended, a save on its way is still written.
    oc_economy::save::finish();
    if !matches!(run, Ok(AppExit::Success)) {
        // An automatic run leaves nothing in the player's own folder; a bare one has all of it in its report.
        let folder = match () {
            () if !automatic => SettingsFile::default().0.and_then(|f| f.parent().map(PathBuf::from)),
            () if !flag("--headless") => value("--out").map(PathBuf::from),
            () => None,
        };
        farewell::say_why(folder.map(|f| f.join("last-fault.txt")).as_deref(), !alone);
    }
    match run {
        Ok(AppExit::Success) => ExitCode::SUCCESS,
        Ok(AppExit::Error(code)) => ExitCode::from(code.get()),
        Err(cause) => {
            let text = cause.downcast_ref::<String>().map(String::as_str).or(cause.downcast_ref::<&str>().copied());
            if bare {
                let report = serde_json::json!({ "schema": "opencity-bevy.headless.v1", "pass": false, "seed": seed, "panic": text, "engineFaults": faults::report() });
                println!("{report:#}");
            }
            ExitCode::from(101)
        }
    }
}
