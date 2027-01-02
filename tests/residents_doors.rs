//! Residents come out of their doors in the real city. Needs the city: `node tools/fetch-assets.mjs`.
//! Its own file, so that it runs side by side with `joined`: it plays three minutes of the city at a corner by itself.

use bevy::{
    ecs::schedule::{Schedules, SingleThreadedExecutor},
    prelude::*,
    tasks::{AsyncComputeTaskPool, block_on},
    time::TimeUpdateStrategy,
};
use oc_contract::*;
use opencity_bevy::{
    game::{Game, Loader},
    start,
};
use std::{io::Write, path::Path, time::Duration};

/// One frame, and whatever it gave another thread to work out. Here the work is done at the next frame, so that the speed of the
/// computer does not decide what happens.
fn step(app: &mut App) {
    app.update();
    block_on(AsyncComputeTaskPool::get().spawn(async {}));
}
fn run(app: &mut App, seconds: f32) {
    for _ in 0..(seconds * 30.0) as usize {
        step(app);
    }
}
fn at(app: &App, e: Entity) -> Vec3 {
    app.world().get::<Body>(e).unwrap().at
}

/// The city, with all systems in one fixed order on one thread, and the clock a thirtieth of a second a frame.
fn city(assets: &Path) -> App {
    let mut app = App::new();
    start::add_bare(&mut app, assets, 3);
    assert_eq!(AsyncComputeTaskPool::get().thread_num(), 1, "`step` counts on one worker");
    start::add_game(&mut app, assets, true, true);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(1.0 / 30.0)))
        .add_systems(Startup, |mut loader: ResMut<Loader>| loader.wait());
    app.finish();
    app.cleanup();
    for (_, schedule) in app.world_mut().resource_mut::<Schedules>().iter_mut() {
        schedule.set_executor(SingleThreadedExecutor::new());
    }
    // The city and the residents are both ready: the residents are read in the background, and nobody leaves a door before.
    let ready = (0..600).any(|_| {
        step(&mut app);
        app.world().get_resource::<Game>().is_some_and(|g| g.ready) && opencity_bevy::lives::loaded(&app)
    });
    assert!(ready, "the city or the residents never came");
    app
}

/// At the Key Lime corner at 07:30, nine metres to the side of the nearest door: within three minutes a resident comes out of a door
/// within 60 m, and nobody is first seen more than 1 m from a door line. A resident is first seen where they are born, out of sight
/// behind the glass, a little way inside their door; a passer-by in the street is born 30 m or more off and is not counted here.
#[test]
fn residents_come_out_of_their_doors() {
    use oc_people::plugin::People;
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    if !assets.join("imported/city-export/layout.json").exists() {
        println!("skipped: the city is not there");
        return;
    }
    let mut app = city(&assets);
    let me = app.world().resource::<Game>().me;
    app.world_mut().write_message(oc_sky::wants::SkyOrder { hour: Some(7.5), weather: None, seconds: 0.0 });
    run(&mut app, 1.0);
    let doors = opencity_bevy::lives::doors(&app);
    let corner = Vec2::new(-166.2, 33.1);
    let (out, _) = *doors.iter().min_by(|a, b| a.0.distance(corner).total_cmp(&b.0.distance(corner))).expect("the city has no known doors");
    let stand = out + Vec2::new(9.0, 0.0);
    app.world_mut().write_message(Teleport { who: me, at: Vec3::new(stand.x, 0.2, stand.y), yaw: 0.0 });
    run(&mut app, 1.0);
    let here = |app: &App| {
        let at = at(app, me);
        Vec2::new(at.x, at.z)
    };
    let mut known: std::collections::HashSet<u64> = app.world().resource::<People>().crowd.minds.iter().map(|m| m.id).collect();
    let (mut came_out, mut born_at_doors, mut worst, mut first) = (0usize, 0usize, 0f32, None);
    for frame in 0..(180 * 30) {
        step(&mut app);
        let centre = here(&app);
        let news: Vec<(u64, Vec2)> =
            app.world().resource::<People>().crowd.minds.iter().filter(|m| !known.contains(&m.id)).map(|m| (m.id, m.at)).collect();
        for (id, p) in news {
            known.insert(id);
            // Its door, if it was born just inside one: how far off that door's line, and how far along it.
            let across = doors.iter().find_map(|(out, inside)| {
                let axis = (*inside - *out).normalize_or_zero();
                let rel = p - *inside;
                let along = rel.dot(axis);
                let across = (rel - axis * along).length();
                (along.abs() <= 3.0 && across <= 3.0).then_some(across)
            });
            let Some(across) = across else { continue };
            born_at_doors += 1;
            worst = worst.max(across);
            if across > 1.0 {
                let _ = writeln!(std::io::stderr(), "residents: resident {id} first seen {across:.2} m from a door line at {p}");
            }
            if p.distance(centre) <= 60.0 {
                came_out += 1;
                first.get_or_insert(frame);
            }
        }
    }
    let _ = writeln!(
        std::io::stderr(),
        "residents: doors at the corner: {born_at_doors} born beside a door, {came_out} within 60 m, worst {worst:.2} m from a door line, first at frame {first:?}"
    );
    assert!(came_out >= 1, "no resident came out of a door within 60 m in three minutes");
    assert!(worst <= 1.0, "a resident was first seen {worst:.2} m from a door line");
}
