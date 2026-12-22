//! The whole game on one thread without a window, drawn by the renderer for old machines from what stands in the world:
//! `oc-amiga-play --city data/city.oca [--low] [--deep] [--size 320x240] [--seconds 60] [--every 2] [--seed 2]
//! [--out <folder>] [--steps 900,1201] [--free]`. The bot plays; the camera is the game's own behind the player.
//!
//! `--low` is the setting for slow machines, `--deep` draws 16 bits a pixel, `--steps` counts the instructions of those
//! frames one by one, `--free` lifts the cap of 30 pictures a second.

mod draw;
mod gather;
mod lively;
mod paint;
mod tell;

use bevy::prelude::*;
use oc_economy::plugin::MostParked;
use oc_hud::{plugin::HudNotes, wants::HudPicture};
use oc_people::plugin::MostPeople;
use oc_traffic::plugin::MostDriving;
use opencity_bevy::{bot, faults, game, headless, start};
use std::{path::PathBuf, process::ExitCode};

fn main() -> ExitCode {
    #[cfg(feature = "spans")]
    bevy::spans::begin();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let value = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).map(String::as_str);
    let flag = |name: &str| args.iter().any(|a| a == name);
    let number = |name: &str, otherwise: f32| value(name).and_then(|s| s.parse().ok()).unwrap_or(otherwise);
    let size = value("--size").and_then(|s| s.split_once('x')).and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)));
    let settings = draw::Settings {
        city: value("--city").unwrap_or("data/city.oca").into(),
        size: size.unwrap_or((320, 240)),
        low: flag("--low"),
        deep: flag("--deep"),
        free: flag("--free"),
        every: number("--every", 2.0) as f64,
        out: value("--out").map(PathBuf::from),
        steps: value("--steps").unwrap_or("").split(',').filter_map(|n| n.parse().ok()).collect(),
    };
    let picture = match draw::Picture::new(settings) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("oc-amiga-play: {e}");
            return ExitCode::from(2);
        }
    };
    let assets = match game::find_assets() {
        Ok(path) => path,
        Err(e) => {
            eprintln!("oc-amiga-play: {e}");
            return ExitCode::from(2);
        }
    };
    let (seconds, seed) = (number("--seconds", 60.0), number("--seed", 2.0) as u64);
    // A counted frame can take minutes.
    let counting = value("--steps").map_or(0, |s| s.split(',').count()) as f32 * 200.0;
    let mut app = App::new();
    app.set_error_handler(faults::handle);
    start::add_bare(&mut app, &assets, 1);
    start::add_game(&mut app, &assets, true, true);
    app.add_plugins((
        bot::BotPlugin { seed },
        headless::HeadlessPlugin { seconds, seed, fps: 30.0, limit: 60.0 + seconds * 4.0 + counting, out: None },
    ));
    if flag("--low") {
        app.insert_resource(MostDriving(10)).insert_resource(MostParked(30)).insert_resource(MostPeople(32.0));
    }
    // The game then notes down what to paint instead of keeping a picture of its own.
    app.init_resource::<HudNotes>();
    app.world_mut().resource_mut::<HudPicture>().size = UVec2::from(picture.size().map(|n| n as u32));
    app.insert_resource(lively::Lively::new(flag("--low")));
    app.add_systems(PostUpdate, (lively::boxes, lively::effects));
    app.insert_resource(picture).add_systems(PostUpdate, gather::dress).add_systems(Last, draw::draw);
    match app.run() {
        AppExit::Success => ExitCode::SUCCESS,
        AppExit::Error(code) => ExitCode::from(code.get()),
    }
}
