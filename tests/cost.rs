//! Only for measuring: what the tactics of the police cost in the real city.

use bevy::{prelude::*, time::TimeUpdateStrategy};
use oc_contract::*;
use oc_police::{cost, wants::SetStars};
use opencity_bevy::{game::Game, start};
use std::{
    path::Path,
    time::{Duration, Instant},
};

const FRAMES: u32 = 1500;

#[test]
fn what_the_tactics_cost() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let assets = root.join("assets");
    if !assets.join("imported/city-export/layout.json").exists() {
        println!("skipped: the city is not there");
        return;
    }
    let mut app = App::new();
    start::add_bare(&mut app, &assets, 3);
    start::add_game(&mut app, &assets, true, true);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(1.0 / 30.0)));
    app.finish();
    app.cleanup();
    let begin = Instant::now();
    while !app.world().get_resource::<Game>().is_some_and(|g| g.ready) {
        assert!(begin.elapsed().as_secs() < 90, "the city never came");
        std::thread::sleep(Duration::from_millis(5));
        app.update();
    }
    let me = app.world().resource::<Game>().me;
    let spawn = app.world().get::<Body>(me).unwrap().at;
    for _ in 0..150 {
        app.update();
    }
    let mut lines = vec![];
    for (what, stars, drives) in [("no stars", 0, false), ("two on foot", 2, false), ("four on foot", 4, false), ("four driving", 4, true)]
    {
        let car = drives.then(|| {
            let world = app.world_mut();
            let mut parked = world.query::<(Entity, &Vehicle, &Body)>();
            let free = parked.iter(world).filter(|c| c.1.keeper == Keeper::Civilian && c.1.seats[0].is_none() && c.2.at.y < 3.0);
            let near = free.min_by(|a, b| a.2.at.distance(spawn).total_cmp(&b.2.at.distance(spawn)));
            let car = near.map(|c| c.0).expect("no parked cars");
            world.write_message(GetIn { who: me, car, seat: 0, force: true });
            car
        });
        cost::take();
        let (mut frames, mut most, mut crew, mut seen) = (0.0, 0.0f64, 0, 0);
        for i in 0..FRAMES {
            if stars > 0 && i % 30 == 0 {
                app.world_mut().write_message(SetStars { stars });
                // Neither shot nor arrested for good: the hunt has to go on.
                if let Some(mut health) = app.world_mut().get_mut::<Health>(me) {
                    health.now = health.full;
                }
            }
            if let Some(car) = car
                && let Some(mut body) = app.world_mut().get_mut::<Body>(car)
            {
                body.velocity = Vec3::new(body.yaw.sin(), 0.0, body.yaw.cos()) * 9.0;
            }
            let t = Instant::now();
            app.update();
            let took = t.elapsed().as_secs_f64() * 1e6;
            (frames, most) = (frames + took, most.max(took));
            if i % 30 == 0 {
                let world = app.world_mut();
                crew = crew.max(world.query::<&Person>().iter(world).filter(|p| p.role == Role::Officer).count());
                seen += usize::from(world.resource::<Wanted>().seen);
            }
        }
        let costs = cost::take();
        let sum: f64 = costs.values().map(|c| c.0).sum();
        lines.push(format!(
            "\"{what}\": {{\"tactics\": {:.2}, \"frame\": {:.0}, \"worst frame\": {most:.0}, \"officers\": {crew}, \"seconds seen\": {seen},",
            sum / f64::from(FRAMES),
            frames / f64::from(FRAMES)
        ));
        let each = costs.iter().map(|(n, c)| format!("  \"{n}\": [{:.2}, {:.0}, {}]", c.0 / f64::from(FRAMES), c.1, c.2));
        lines.push(each.collect::<Vec<_>>().join(",\n") + "\n},");
    }
    let text = format!("{{\n{}\n\"unit\": \"microseconds: a frame, the most at once, runs\"\n}}\n", lines.join("\n"));
    println!("{text}");
    let out = root.join("test-results/smoke");
    std::fs::create_dir_all(&out).unwrap();
    std::fs::write(out.join("cost.json"), text).unwrap();
}
