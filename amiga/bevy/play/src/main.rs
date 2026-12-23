//! The whole game on one thread without a window, drawn by the renderer for old machines from what stands in the world:
//! `oc-amiga-play --city data/city.oca [--low] [--deep] [--size 320x240] [--seconds 60] [--every 2] [--seed 2]
//! [--out <folder>] [--steps 900,1201] [--free]`. The bot plays; the camera is the game's own behind the player.
//!
//! On an Amiga the picture is on a screen of its own, 640x480 through minigl.library, or with `--soft` or without that library
//! 320x240 by the processor. `--low` is what it does without `--full`; Escape ends it. `--play` is for you instead of the bot,
//! and `--type 10:44,20:11*25` presses keys for you. `--tell` writes down what the player does,
//! and with `--at-once` nothing waits for the end of the game to be written. `--times` times every system and tells at the end.
//! `--fps` is how many pictures make a second of the game: 30, on an Amiga 10. With `--low` the rules take one step for two of
//! them, and everything goes straight on in the picture between; `--whole` is a step for each picture.
//!
//! `--walks data/walks.bin` finds out where people can walk in the hideouts, writes that down and ends. Needed again when the
//! city or a hideout changes; without the file the game finds it out while playing, which stops an Amiga for many seconds.
//!
//! `--trial` leads the bot through three hard minutes: the busiest place by day, there with the police behind, there at night.
//! `--stars 5` brings the army too. `--trial-long` has it drive through the city for twenty, with a line for every minute.
//!
//! `--car` sets you beside a free car on a long empty road. `--keep-pieces` leaves the processor of BigMig as it is set.
//! `--panic 5` ends the program by a fault after so many seconds, to see what it leaves behind. `--memory` notes twice a second what
//! is held and what is free, and writes it down at the end.
//!
//! Systems of the game that would find nothing new and do nothing are left out of a round. `--sleepless` runs all of them, for
//! comparison, and `--doubt` runs them too and says when one did do something. So it is with rules about somebody who is not there,
//! by the list in `idle.rs`. `--every-round` takes no longer steps for what is far away.
//!
//! It says how far it has come; with `--log`, and always on an Amiga, also in `steps.txt`.
//!
//! `--low` is the setting for slow machines, `--deep` draws 16 bits a pixel, `--steps` counts the instructions of those
//! frames one by one, `--free` lifts the cap on pictures a second. Built with the feature `spans`, `--spans` tells at the end
//! which systems of the game took the time, and `--unseen` what stands in the way without being drawn.

#[cfg(target_os = "amigaos")]
mod card;
mod draw;
mod gather;
mod hands;
mod idle;
mod lively;
mod paint;
mod plain;
mod progress;
mod tell;
mod trial;
#[cfg(feature = "spans")]
mod unseen;
mod walks;
#[cfg(feature = "spans")]
mod weigh;

use bevy::{
    app::{MainScheduleOrder, RunFixedMainLoop},
    ecs::{
        message::{MessageRegistry, ShouldUpdateMessages},
        schedule::ScheduleLabel,
        system::{Sleep, restless},
    },
    prelude::*,
};
use oc_air::plugin::Settles;
use oc_contract::{Phase, Town};
use oc_economy::plugin::MostParked;
use oc_hud::{plugin::HudNotes, wants::HudPicture};
use oc_people::plugin::MostPeople;
use oc_traffic::plugin::MostDriving;
use oc_water::plugin::Asleep;
use opencity_bevy::{
    bot,
    core::{Longest, Moves},
    faults,
    game::{self, Game},
    headless,
    join::{scenes::FilmsOff, solids::edit},
    start, timetable,
};
use std::{path::PathBuf, process::ExitCode};

/// The police and the soldiers look for their ways a piece at a time: all of a long one takes most of a second here.
fn patient(mut town: ResMut<Town>, mut game: ResMut<Game>) {
    edit(&mut town, &mut game, |world| world.patience = Some(1000));
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let value = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).map(String::as_str);
    let flag = |name: &str| args.iter().any(|a| a == name);
    let number = |name: &str, otherwise: f32| value(name).and_then(|s| s.parse().ok()).unwrap_or(otherwise);
    let amiga = cfg!(target_os = "amigaos");
    if amiga {
        // Threads get 256 KB there; those that load the city go deep. No other thread is there yet.
        unsafe { std::env::set_var("RUST_MIN_STACK", "2097152") };
    }
    #[cfg(all(feature = "spans", windows, target_arch = "x86_64"))]
    bevy::measure::begin();
    #[cfg(feature = "spans")]
    if flag("--spans") {
        bevy::spans::begin();
    } else if std::env::var_os("RUST_LOG").is_none() {
        // Else the log keeps book of every system. No other thread is there yet.
        unsafe { std::env::set_var("RUST_LOG", format!("{},bevy_extract=off,bevy_ecs=warn", bevy::log::DEFAULT_FILTER)) };
    }
    let progress = progress::Progress::new(flag("--log") || amiga, flag("--at-once"), flag("--times"));
    let low = flag("--low") || amiga && !flag("--full");
    let usual = if amiga && !flag("--soft") && !flag("--deep") { (640, 480) } else { (320, 240) };
    progress.say("begun");
    if flag("--memory") {
        progress::sample();
    }
    #[cfg(target_os = "amigaos")]
    progress.say(&if flag("--keep-pieces") { "pieces: left alone".into() } else { oc_minigl::pieces::shorten() });
    let size = value("--size").and_then(|s| s.split_once('x')).and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)));
    // Slow machines draw twice for each step of the rules, which then are a fifth of a second long.
    let between = low && !flag("--whole");
    let fps = number("--fps", if amiga { 10.0 } else { 30.0 }).clamp(10.0, 30.0);
    let settings = draw::Settings {
        city: value("--city").map_or_else(|| progress::beside("data/city.oca"), PathBuf::from),
        size: size.unwrap_or(usual),
        low,
        deep: flag("--deep"),
        soft: flag("--soft"),
        free: flag("--free"),
        fps: fps as f64,
        between,
        every: number("--every", 2.0) as f64,
        out: value("--out").map(PathBuf::from),
        steps: value("--steps").unwrap_or("").split(',').filter_map(|n| n.parse().ok()).collect(),
        own: flag("--play"),
        typed: flag("--type"),
    };
    let mut picture = match draw::Picture::new(settings) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("oc-amiga-play: {e}");
            return ExitCode::from(2);
        }
    };
    let beside = progress::beside("assets");
    let assets = match if amiga { Ok(beside) } else { game::find_assets() } {
        Ok(path) => path,
        Err(e) => {
            eprintln!("oc-amiga-play: {e}");
            return ExitCode::from(2);
        }
    };
    picture.loading();
    progress.say(&format!("city file read; the game's files are in {}", assets.display()));
    let usual = if flag("--play") {
        1e9
    } else {
        if flag("--trial-long") {
            trial::TOUR
        } else if flag("--trial") {
            trial::LONG
        } else {
            60.0
        }
    };
    let (seconds, seed) = (number("--seconds", usual), number("--seed", 2.0) as u64);
    // A counted frame can take minutes.
    let counting = value("--steps").map_or(0, |s| s.split(',').count()) as f32 * 200.0;
    if low {
        // With a time to end at, the rule that ends the game stays.
        plain::OWN.store(flag("--play") && value("--seconds").is_none(), std::sync::atomic::Ordering::Relaxed);
        bevy::ecs::schedule::leave_out(plain::out);
    }
    // Whoever takes one of these is never left out of a round: they change without a mark (`bypass_change_detection`), by what
    // happens on the machine, or when another thread has loaded something for them.
    restless(&[
        "oc_amiga_play::",
        "oc_camera::plugin::Desk",
        "oc_encounters::plugin::Street",
        "oc_hideouts::plugin::Gangs",
        "oc_hideouts::plugin::Walks",
        "oc_hud::bindings::Bindings",
        "oc_hud::settings::Settings",
        "oc_hunting::plugin::Lodge",
        "oc_scenes::plugin::Booth",
        "oc_sound::",
        "oc_traffic::wants::Signals",
        "oc_wardrobe::plugin::Wardrobe",
        "oc_wildlife::plugin::Wildlife",
        "opencity_bevy::game::Loader",
    ]);
    bevy::ecs::system::idle(&idle::IDLE);
    if flag("--sleepless") {
        Sleep::No.choose();
    } else if flag("--doubt") {
        Sleep::Doubt.choose();
    }
    let mut app = App::new();
    app.set_error_handler(faults::handle);
    start::add_bare(&mut app, &assets, 1);
    // By hand saves and settings lie beside the program. No title: a game begun there would place everybody once more.
    let own = flag("--play");
    if low {
        let _ = oc_hud::settings::STEADY.set(fps as u32);
    }
    if own {
        for name in ["HOME", "APPDATA"] {
            // The threads there are do not ask for it.
            unsafe { std::env::set_var(name, progress::beside("player")) };
        }
        unsafe { std::env::remove_var("XDG_DATA_HOME") };
        app.insert_resource(oc_sound::wants::Muted);
    }
    app.insert_resource(timetable::Never);
    start::add_game(&mut app, &assets, true, !own);
    plain::strip(app.world_mut());
    app.insert_resource(oc_hud::wants::AtTitle(false));
    // Nothing in the game goes by the engine's own even steps, which else came round 13 times in each step of the rules.
    let even = RunFixedMainLoop.intern();
    app.world_mut().resource_mut::<MainScheduleOrder>().labels.retain(|l| *l != even);
    // They also told that messages have been seen by all; now every round does.
    app.world_mut().resource_mut::<MessageRegistry>().should_update = ShouldUpdateMessages::Always;
    // An Amiga takes as long as it takes.
    let at = value("--at").and_then(|v| v.split_once(',')).and_then(|(x, z)| Some(Vec2::new(x.parse().ok()?, z.parse().ok()?)));
    let limit = if amiga { 1e6 } else { 60.0 + seconds * 4.0 + counting };
    app.add_plugins(headless::HeadlessPlugin {
        seconds,
        seed,
        fps: if between { fps / 2.0 } else { fps },
        limit,
        out: None,
        brief: low,
        blind: own,
        at,
    });
    if !own {
        app.add_plugins(bot::BotPlugin { seed });
    }
    if flag("--trial") {
        app.insert_resource(trial::Trial::at(at, number("--stars", 3.0) as u8)).add_systems(First, trial::lead);
    }
    if flag("--trial-long") {
        app.init_resource::<trial::Tour>().add_systems(First, trial::tour);
    }
    #[cfg(feature = "spans")]
    if flag("--unseen") {
        app.add_systems(Last, unseen::tell);
    }
    if let Some(from) = value("--from") {
        let n: Vec<f32> = from.split([',', ':']).filter_map(|n| n.parse().ok()).collect();
        app.insert_resource(trial::From(n)).add_systems(First, trial::from);
    }
    if let Some(after) = value("--panic").and_then(|s| s.parse::<f32>().ok()) {
        app.add_systems(First, move |clock: Res<oc_contract::Clock>| assert!(clock.seconds < after as f64, "asked for by --panic"));
    }
    if flag("--doubt") {
        app.add_systems(First, idle::unknown);
    }
    if flag("--car") {
        app.init_resource::<trial::Beside>().add_systems(First, trial::beside);
    }
    let typed = value("--type").map_or_else(|| Some(default()), hands::Hands::typing);
    let Some(typed) = typed else {
        eprintln!("oc-amiga-play: --type takes for example 10:44,20:11*25,50:b0,60:m300/0");
        return ExitCode::from(2);
    };
    app.insert_resource(typed).add_systems(First, hands::hands.before(bevy::ecs::message::message_update_system));
    #[cfg(target_os = "amigaos")]
    app.add_systems(PreUpdate, hands::peek)
        .add_systems(Update, (hands::peek.after(Phase::Think).before(Phase::Move), hands::peek.after(Phase::Move).before(Phase::Show)))
        .add_systems(PostUpdate, hands::peek)
        .add_systems(Last, (hands::peek.before(draw::draw), hands::peek.after(draw::draw)));
    if low {
        app.insert_resource(MostDriving(if flag("--car") { 0 } else { 10 }))
            .insert_resource(MostParked(30))
            .insert_resource(MostPeople(32.0));
        if between {
            app.insert_resource(Longest(0.2)).add_systems(Update, draw::between.after(Phase::Think).before(Phase::Move));
        }
        // Everybody but the player moves in longer steps. Boats at their lines lie still until the player is close, and
        // aircraft that stand sleep at once.
        app.world_mut().resource_mut::<Moves>().sim.coarse = true;
        // The emptiest city the settings offer, and never snow, whatever the file says. No sequences: they are made for the other renderer.
        let mut settings = app.world_mut().resource_mut::<oc_hud::wants::Settings>();
        (settings.auto, settings.quality, settings.snow) = (false, 0, 0);
        app.insert_resource(FilmsOff(true));
        let slow = if flag("--every-round") { f32::INFINITY } else { 200.0 };
        app.insert_resource(Asleep { moored: 40.0, coarse: 40.0, calm: 200.0, slow, decks: 120.0 }).insert_resource(Settles(0.15));
        app.add_systems(First, patient.run_if(resource_added::<Town>));
    }
    // This renderer has its own people, and nothing is to be heard.
    app.insert_resource(oc_figures::wants::NoFigures).insert_resource(oc_sound::wants::Unheard);
    // The game then notes down what to paint instead of keeping a picture of its own. On low the map and the texts change
    // only every quarter of a second, as each change is painted and sent to the 3D card.
    let mut notes = HudNotes::default();
    notes.pause = if low { 0.25 } else { 0.0 };
    app.insert_resource(notes);
    if let Some(to) = value("--walks") {
        app.insert_resource(walks::Wanted(to.into())).add_systems(Last, walks::write);
    } else {
        match walks::read() {
            Ok(known) => drop(app.insert_resource(known)),
            Err(e) => progress.say(&format!("the ways in the hideouts will be found out in the game: {e}")),
        }
    }
    app.world_mut().resource_mut::<HudPicture>().size = UVec2::from(picture.size().map(|n| n as u32));
    app.insert_resource(lively::Lively::new(low));
    app.add_systems(PostUpdate, (lively::boxes, lively::wheel, lively::effects));
    picture.loading();
    progress.say("the game is put together");
    app.insert_resource(progress).add_systems(Last, progress::watch.after(draw::draw));
    if flag("--tell") {
        app.add_systems(Last, progress::tell.before(progress::watch));
    }
    progress::mark(&mut app);
    app.add_systems(Last, plain::forget.run_if(resource_exists::<Town>));
    app.insert_resource(picture).add_systems(PostUpdate, gather::dress).add_systems(Last, draw::draw);
    #[cfg(feature = "spans")]
    if flag("--weigh") {
        weigh::weigh(&mut app);
        return ExitCode::SUCCESS;
    }
    match app.run() {
        AppExit::Success => ExitCode::SUCCESS,
        AppExit::Error(code) => ExitCode::from(code.get()),
    }
}
