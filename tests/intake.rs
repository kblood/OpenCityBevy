//! Headless, in the real city: how many residents the street takes at one corner, hour by hour, and why each one is refused. oc-people
//! prints an `intake` line each game minute. Only runs when `INTAKE` is set, so that it is not part of the normal suite:
//!   INTAKE=1 INTAKE_HOUR=7.5 INTAKE_AT=-166.2,33.1 INTAKE_MINUTES=3 cargo test --test intake -- --nocapture

use bevy::{
    ecs::schedule::{Schedules, SingleThreadedExecutor},
    prelude::*,
    tasks::{AsyncComputeTaskPool, block_on},
    time::TimeUpdateStrategy,
};
use oc_contract::*;
use oc_sky::wants::SkyOrder;
use opencity_bevy::{game::Game, start};
use std::{path::Path, time::Duration};

fn step(app: &mut App) {
    app.update();
    block_on(AsyncComputeTaskPool::get().spawn(async {}));
}

fn city(assets: &Path) -> App {
    let mut app = App::new();
    start::add_bare(&mut app, assets, 3);
    start::add_game(&mut app, assets, true, true);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(1.0 / 30.0)));
    app.finish();
    app.cleanup();
    for (_, schedule) in app.world_mut().resource_mut::<Schedules>().iter_mut() {
        schedule.set_executor(SingleThreadedExecutor::new());
    }
    let ready = (0..60).any(|_| {
        step(&mut app);
        app.world().get_resource::<Game>().is_some_and(|g| g.ready)
    });
    assert!(ready, "the city never came");
    app
}

fn env_f32(name: &str, default: f32) -> f32 {
    std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(default)
}

#[test]
fn intake_at_a_corner() {
    if std::env::var_os("INTAKE").is_none() {
        return;
    }
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    if !assets.join("imported/city-export/layout.json").exists() && !assets.join("city/layout.json").exists() {
        println!("skipped: the city is not there");
        return;
    }
    let hour = env_f32("INTAKE_HOUR", 7.5);
    let minutes = env_f32("INTAKE_MINUTES", 3.0);
    let at = std::env::var("INTAKE_AT").unwrap_or_else(|_| "-166.2,33.1".into());
    let mut xz = at.split(',').map(|v| v.trim().parse::<f32>().unwrap_or(0.0));
    let (x, z) = (xz.next().unwrap_or(0.0), xz.next().unwrap_or(0.0));
    let mut app = city(&assets);
    app.world_mut().write_message(SkyOrder { hour: Some(hour), weather: None, seconds: 0.0 });
    for _ in 0..10 {
        step(&mut app);
    }
    let me = app.world().resource::<Game>().me;
    app.world_mut().write_message(Teleport { who: me, at: Vec3::new(x, 0.0, z), yaw: 0.0 });
    println!("intake: hour {hour} at x {x} z {z} for {minutes} game minutes");
    let frames = (minutes * 60.0 * 30.0) as usize;
    for _ in 0..frames {
        step(&mut app);
    }
}
