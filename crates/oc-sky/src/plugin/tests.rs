//! The plugin in a small app without a renderer, in a made-up town of two junctions.

use super::*;
use bevy::ecs::system::RunSystemOnce;
use oc_city::{
    collide::{Kind, Obb, World as Solids},
    export::{Bounds, City, SignalPole, Tile},
};
use std::{fs, sync::Arc};

const GRAPH: &str = r#"{
    "intersections": [{"id": "j:a", "x": 0, "z": 0, "mode": "signal"}, {"id": "j:b", "x": 120, "z": 0, "mode": "stop"}],
    "links": [
        {"id": "w", "street": "arterial.ew", "class": "arterial", "from": "j:w", "to": "j:a", "length": 120, "standEnd": 10, "line": [[-120, 0], [0, 0]]},
        {"id": "e", "street": "arterial.ew", "class": "arterial", "from": "j:a", "to": "j:b", "length": 120, "standStart": 10, "line": [[0, 0], [120, 0]]},
        {"id": "n", "street": "downtown.v1", "class": "downtown", "from": "j:n", "to": "j:a", "length": 80, "line": [[0, -80], [0, 0]]},
        {"id": "s", "street": "downtown.v1", "class": "downtown", "from": "j:a", "to": "j:s", "length": 80, "line": [[0, 0], [0, 80]]},
        {"id": "c", "street": "midrise.u1", "class": "local", "from": "j:b", "to": "j:c", "length": 80, "line": [[120, 0], [120, 80]]}
    ],
    "lanes": [{"link": "w", "speedLimit": 17.9}],
    "sidewalks": [
        {"link": "w", "kerbOffset": 8}, {"link": "w", "kerbOffset": -8}, {"link": "e", "kerbOffset": 8}, {"link": "e", "kerbOffset": -8},
        {"link": "c", "kerbOffset": 4}, {"link": "c", "kerbOffset": -4}
    ]
}"#;
const LAYOUT: &str = r#"{"streets": [
    {"id": "arterial.ew", "line": [[-120, 0], [120, 0]]}, {"id": "downtown.v1", "line": [[0, -80], [0, 80]]}
]}"#;

fn town(name: &str) -> Town {
    let folder = std::env::temp_dir().join(format!("oc-sky-{}-{name}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("graph.json"), GRAPH).unwrap();
    fs::write(folder.join("layout.json"), LAYOUT).unwrap();
    let pole = SignalPole { x: 9.0, z: 9.0, dx: -1.0, dz: -1.0, intersection: "j:a".into() };
    let tile = Tile {
        houses: Vec::new(),
        known: Vec::new(),
        key: "0".into(),
        bounds: Bounds { min_x: -200.0, min_z: -200.0, max_x: 200.0, max_z: 200.0 },
        roads: Vec::new(),
        slabs: Vec::new(),
        flats: Vec::new(),
        boxes: Vec::new(),
        trees: Vec::new(),
        facades: Vec::new(),
        sites: 0,
        props: Vec::new(),
        lamps: Vec::new(),
        signal_poles: vec![pole],
    };
    let city = City { tiles: vec![tile], parking: Vec::new(), spawn: [0.0; 3], spawn_yaw: 0.0 };
    Town { city: Arc::new(city), solids: Arc::new(Solids::from_boxes(Vec::new())), folder }
}

#[derive(Resource, Default)]
struct Thunder(usize);

fn app(name: &str) -> App {
    let mut app = App::new();
    let town = town(name);
    let folder = town.folder.clone();
    app.add_plugins(MinimalPlugins)
        .init_resource::<Clock>()
        .init_resource::<Weather>()
        .init_resource::<SaveParts>()
        .init_resource::<Thunder>()
        .insert_resource(View { eye: Vec3::new(-50.0, 2.0, 3.0), forward: Vec3::X })
        .insert_resource(town)
        .add_message::<Effect>()
        .add_message::<Crash>()
        .add_message::<Saving>()
        .add_message::<Restored>()
        .configure_sets(Update, (Phase::Think, Phase::React, Phase::Show).chain())
        .add_plugins(SkyPlugin)
        .add_systems(PostUpdate, |mut heard: MessageReader<Lightning>, mut count: ResMut<Thunder>| count.0 += heard.read().count());
    run(&mut app, 1, 0.0);
    fs::remove_dir_all(folder).unwrap();
    app
}

fn run(app: &mut App, frames: usize, dt: f32) {
    for _ in 0..frames {
        let mut clock = app.world_mut().resource_mut::<Clock>();
        clock.dt = dt;
        clock.seconds += dt as f64;
        app.update();
    }
}

fn order(app: &mut App, hour: f32, weather: &str) {
    app.world_mut().write_message(SkyOrder { hour: Some(hour), weather: Some(weather.into()), seconds: 1.0 });
}

#[test]
fn a_game_starts_at_ten_with_signs_and_follows_orders() {
    let mut app = app("start");
    let world = app.world();
    assert_eq!(world.resource::<Clock>().hour, FIRST_HOUR);
    assert_eq!(world.resource::<Here>().0, "CORAL GATE BLVD");
    let streets = world.resource::<Streets>();
    let [_, names, traffic, billboards] = streets.signs.as_ref().unwrap().count;
    assert!(names >= 3 && traffic >= 4 && billboards >= 1, "{names} {traffic} {billboards}");
    let posts = &world.resource::<Posts>().0;
    assert!(posts.len() >= 5);
    // The stop signs of both streets at the second junction: to the right of the driver, behind the kerb.
    for stop in [Vec2::new(119.5, 8.62), Vec2::new(124.62, 0.5)] {
        assert!(posts.iter().any(|p| Vec2::new(p.centre.x, p.centre.z).distance(stop) < 0.01), "no post at {stop}");
    }
    // One corner: a head over the road, one beside it and two walk signs, each towards those who come.
    assert_eq!((streets.layout.heads.len(), streets.layout.masts.len()), (4, 1));

    // While the game is paused nothing goes on.
    run(&mut app, 20, 0.0);
    assert_eq!(app.world().resource::<Clock>().hour, FIRST_HOUR);

    order(&mut app, 23.0, "storm");
    run(&mut app, 1500, 0.1);
    let world = app.world();
    let (clock, weather, light) = (world.resource::<Clock>(), world.resource::<Weather>(), world.resource::<Light>());
    assert!((0.2..2.0).contains(&(clock.hour + 24.0 * clock.day as f32 - 23.0)));
    assert!(weather.rain > 0.95 && weather.wet > 0.9 && weather.wind.length() > 5.0);
    assert!(light.look.night > 0.99 && light.look.lamps > 0.99 && light.drops.w > 0.95);
    assert!(world.resource::<Thunder>().0 > 5, "{} strikes", world.resource::<Thunder>().0);
}

#[test]
fn snow_falls_and_lies_for_everybody_who_asks_the_weather() {
    let mut app = app("snow");
    // This player wants none; an order counts all the same.
    app.insert_resource(Season::Mild);
    app.world_mut().write_message(SkyOrder { hour: Some(12.0), weather: Some("snow".into()), seconds: 0.0 });
    run(&mut app, 4, 0.25);
    let world = app.world();
    let (weather, light) = (world.resource::<Weather>(), world.resource::<Light>());
    assert!(weather.snow > 0.6 && weather.rain == 0.0 && weather.cover > 0.99 && weather.cold > 0.99, "{weather:?}");
    // The shaders take less than nothing for flakes.
    assert!(light.drops.w < -0.6 && light.drift.w > 0.99 && light.look.lamps > 0.9);

    // Flakes sink far slower than drops: in a tenth of a second not a fiftieth of their box.
    let before = world.resource::<Light>().drops.y;
    run(&mut app, 1, 0.1);
    let sunk = (before - app.world().resource::<Light>().drops.y).rem_euclid(1.0);
    assert!((0.005..0.02).contains(&sunk), "{sunk}");

    app.world_mut().write_message(SkyOrder { hour: None, weather: Some("clear".into()), seconds: 1.0 });
    run(&mut app, 600, 0.1);
    let weather = app.world().resource::<Weather>();
    assert!(weather.snow == 0.0 && weather.cover < 0.1 && weather.wet > 0.1, "{weather:?}");
}

#[test]
fn feet_and_wheels_leave_tracks_where_snow_lies() {
    let walk = |app: &mut App, z: f32| {
        // Twelve metres on foot and forty by car, side by side past the camera.
        app.world_mut().resource_mut::<Snowed>().0 = Tracks::default();
        let half = Vec3::new(0.28, 0.9, 0.28);
        let person = Person { role: oc_contract::Role::Civilian, seed: 1 };
        let on_foot =
            app.world_mut().spawn((person, Body { at: Vec3::new(-56.0, 0.0, z), half, velocity: Vec3::X * 1.5, ..default() })).id();
        let yaw = std::f32::consts::FRAC_PI_2;
        let body = Body { at: Vec3::new(-70.0, 0.0, z + 3.0), yaw, velocity: Vec3::X * 5.0, half: Vec3::new(0.9, 0.7, 2.2) };
        let car = app.world_mut().spawn((body, Vehicle::default(), Pedals::default())).id();
        for _ in 0..80 {
            app.world_mut().get_mut::<Body>(on_foot).unwrap().at.x += 0.15;
            app.world_mut().get_mut::<Body>(car).unwrap().at.x += 0.5;
            run(app, 1, 0.1);
        }
        for id in [on_foot, car] {
            app.world_mut().despawn(id);
        }
        app.world().resource::<Snowed>().0.count()
    };
    let mut app = app("tracks");
    let roof = Obb::new(Vec3::new(-50.0, 6.0, 40.0), Vec3::new(80.0, 0.4, 20.0), 0.0, 0.0, Kind::Solid);
    app.world_mut().resource_mut::<Town>().solids = Arc::new(Solids::from_boxes(vec![roof]));
    assert_eq!(walk(&mut app, 0.0), [0, 0], "no snow");
    let snow = SkyOrder { hour: None, weather: Some("snow".into()), seconds: 0.0 };
    app.world_mut().write_message(snow);
    run(&mut app, 2, 0.1);
    let [ruts, prints] = walk(&mut app, 0.0);
    assert!((20..=32).contains(&ruts) && (12..=17).contains(&prints), "{ruts} ruts, {prints} prints");
    app.world_mut().resource_mut::<View>().eye.z = 40.0;
    assert_eq!(walk(&mut app, 40.0), [0, 0], "under a roof");
    app.world_mut().resource_mut::<View>().eye.z = 3.0;
    app.world_mut().resource_mut::<Picture>().quality = 0;
    assert_eq!(walk(&mut app, 0.0), [0, 0], "the smallest picture has none");
}

#[test]
fn breath_is_seen_only_in_the_cold() {
    let mut app = app("breath");
    let person = Person { role: oc_contract::Role::Civilian, seed: 1 };
    app.world_mut().spawn((person, Body { at: Vec3::new(-46.0, 0.0, 3.0), half: Vec3::new(0.28, 0.9, 0.28), ..default() }));
    let mut most = |weather: &str| {
        app.world_mut().write_message(SkyOrder { hour: None, weather: Some(weather.into()), seconds: 0.0 });
        let mut bits = 0;
        for _ in 0..40 {
            run(&mut app, 1, 0.1);
            bits = bits.max(app.world().resource::<Effects>().0.bits());
        }
        bits
    };
    assert_eq!(most("clear"), 0);
    assert!((1..=2).contains(&most("snow")));
}

#[test]
fn the_save_brings_hour_and_weather_back() {
    let mut app = app("save");
    order(&mut app, 20.5, "rain");
    run(&mut app, 600, 0.1);
    app.world_mut().write_message(Saving);
    run(&mut app, 1, 0.0);
    let hour = app.world().resource::<Clock>().hour;
    assert!(app.world().resource::<SaveParts>().0.contains_key("sky"));

    order(&mut app, 12.0, "clear");
    run(&mut app, 200, 0.1);
    assert!(app.world().resource::<Weather>().rain < 0.01);
    app.world_mut().write_message(Restored);
    run(&mut app, 2, 0.0);
    let world = app.world();
    let (clock, weather) = (world.resource::<Clock>(), world.resource::<Weather>());
    assert!((clock.hour - hour).abs() < 0.001 && clock.day == 0);
    assert!(weather.rain > 0.5 && weather.wet > 0.8);
}

#[test]
fn effects_near_the_camera_and_sliding_cars_show() {
    let mut app = app("effects");
    let blast = |at: Vec3| Effect { kind: Fx::Blast, at, way: Vec3::Y, size: 1.0 };
    app.world_mut().write_message(blast(Vec3::X * 5000.0));
    run(&mut app, 1, 0.02);
    assert_eq!(app.world().resource::<Effects>().0.bits(), 0);
    app.world_mut().write_message(blast(Vec3::new(-40.0, 0.0, 0.0)));
    run(&mut app, 1, 0.02);
    assert!(app.world().resource::<Effects>().0.bits() > 20);
    assert!(app.world().resource::<Light>().spots[0][0].w > 10.0, "the blast lights the street");
    // In a sequence it hangs in the air where it was, so neither it nor its light is in the picture.
    for (on, live) in [(true, false), (true, true)] {
        app.insert_resource(Filming { on, live }).update();
        assert_eq!(app.world().resource::<Light>().spots[0][0].w > 0.0, live, "live: {live}");
    }
    app.insert_resource(Filming::default());

    let marks = app.world().resource::<Effects>().0.marks();
    let velocity = Vec3::new(9.0, 0.0, 4.0);
    let body = Body { at: Vec3::new(-60.0, 0.0, 0.0), yaw: 0.0, velocity, half: Vec3::new(0.9, 0.7, 2.2) };
    let car = app.world_mut().spawn((body, Vehicle { siren: true, ..default() }, Pedals { handbrake: true, ..default() })).id();
    let mut blue = false;
    for _ in 0..60 {
        app.world_mut().get_mut::<Body>(car).unwrap().at += velocity * 0.02;
        run(&mut app, 1, 0.02);
        blue |= app.world().resource::<Light>().spots.iter().any(|s| s[1].z > 2.0 * s[1].x && s[1].z > 0.1);
    }
    let new = app.world().resource::<Effects>().0.marks() - marks;
    assert!((10..80).contains(&new), "{new} marks");
    assert!(blue, "the siren colours the street");
}

#[test]
fn a_shot_leaves_its_mark_on_the_wall_it_hit() {
    let wall = Obb::new(Vec3::new(0.0, 2.0, 0.0), Vec3::new(10.0, 4.0, 0.4), 0.0, 0.0, Kind::Solid);
    let solids = Solids::from_boxes(vec![wall]);
    let gun = Vec3::new(1.0, 1.5, 5.0);
    let (at, normal) = wall_hit(&solids, gun, Vec3::new(1.5, 1.4, 0.2)).unwrap();
    assert!(at.distance(Vec3::new(1.5, 1.4, 0.2)) < 0.02 && normal.distance(Vec3::Z) < 0.05, "{at} {normal}");
    let (at, normal) = wall_hit(&solids, gun, Vec3::new(1.0, 0.0, 2.0)).unwrap();
    assert!(at.y.abs() < 0.02 && normal.distance(Vec3::Y) < 0.05, "{at} {normal}");
    // It ended in the air or at a car; or never flew.
    assert!(wall_hit(&solids, gun, Vec3::new(1.0, 1.5, 2.0)).is_none());
    assert!(wall_hit(&solids, gun, gun).is_none());
}

#[test]
fn wheels_throw_dust_off_the_paving_only() {
    use oc_city::export::{Flat, Rect};
    let mut town = town("paved");
    fs::remove_dir_all(&town.folder).unwrap();
    let tile = &mut Arc::get_mut(&mut town.city).unwrap().tiles[0];
    tile.roads = vec![Rect { x0: -40.0, z0: -8.0, x1: 40.0, z1: 8.0, kind: 0 }];
    tile.slabs = vec![Rect { x0: -40.0, z0: 8.0, x1: 40.0, z1: 40.0, kind: 0 }];
    tile.flats = vec![Flat { x: 0.0, y: 0.17, z: 24.0, width: 16.0, depth: 16.0, colour: 0, kind: 1 }];
    let paved = Paved::plan(&town.city);
    assert_eq!([(0.0, 0.0), (-30.0, 30.0), (0.0, 24.0), (0.0, -30.0)].map(|(x, z)| paved.at(Vec2::new(x, z))), [true, true, false, false]);
    assert!(!paved.at(Vec2::splat(9000.0)) && Paved::default().at(Vec2::ZERO), "without a city there is no dust");
}

#[test]
fn fireworks_follow_the_picture_and_the_flashes() {
    let mut app = app("fireworks");
    let mut burst = |high: f32, flashes: f32| {
        app.world_mut().resource_mut::<Picture>().size.y = high;
        app.world_mut().resource_mut::<Flashes>().0 = flashes;
        app.world_mut().resource_mut::<Effects>().0 = Default::default();
        app.world_mut().write_message(Firework { at: Vec3::Y * 90.0, colour: 0xffc24a, size: 1.0 });
        run(&mut app, 1, 0.02);
        (app.world().resource::<Effects>().0.bits(), app.world().resource::<Light>().spots[0][1].x)
    };
    let (small, large, calm) = (burst(180.0, 1.0), burst(360.0, 1.0), burst(360.0, 0.15));
    assert!(small.0 * 2 < large.0 && small.0 > 20, "{small:?} {large:?}");
    assert!(large.1 > 0.8 && calm.1 < 0.2 && calm.0 == large.0, "{large:?} {calm:?}");
}

#[test]
fn the_free_camera_finds_a_roof_while_time_stands_still() {
    let mut app = app("roof");
    let roof = Obb::new(Vec3::new(40.0, 6.0, 0.0), Vec3::new(10.0, 0.4, 10.0), 0.0, 0.0, Kind::Solid);
    app.world_mut().resource_mut::<Town>().solids = Arc::new(Solids::from_boxes(vec![roof]));
    for (x, under) in [(40.0, 1.0), (60.0, 0.0), (40.0, 1.0)] {
        app.world_mut().resource_mut::<View>().eye = Vec3::new(x, 2.0, 0.0);
        run(&mut app, 1, 0.0);
        assert_eq!(app.world().resource::<Light>().drift.z, under, "at {x}");
    }
}

/// Its shader is built when it is first drawn, so something of it is drawn while the city loads, and only then.
#[test]
fn the_shader_of_the_sky_is_wanted_before_the_town_is_there() {
    let mut app = app("warm");
    app.init_resource::<Assets<Mesh>>().init_resource::<Assets<Image>>().init_resource::<Assets<SkyMaterial>>();
    let world = app.world_mut();
    let mut drawn = world.query_filtered::<(&Mesh3d, Has<Warm>), (With<MeshMaterial3d<SkyMaterial>>, With<NoFrustumCulling>)>();
    world.run_system_once(warm_up).unwrap();
    let all: Vec<_> = drawn.iter(world).map(|(mesh, warm)| (mesh.0.clone(), warm)).collect();
    // Once with dots and once blended, for these are two programs.
    let [(mesh, true), (again, true)] = &all[..] else { panic!("{all:?}") };
    assert_eq!(mesh, again);
    assert_eq!(world.resource::<Assets<SkyMaterial>>().iter().filter(|(_, m)| m.alpha_mode() == AlphaMode::Blend).count(), 1);
    let mesh = world.resource::<Assets<Mesh>>().get(mesh).unwrap();
    let corners = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
    assert!(corners.len() == 4 && corners.iter().all(|c| *c == [0.0; 3]), "nobody sees it");

    world.run_system_once(set_stage).unwrap();
    let left: Vec<bool> = drawn.iter(world).map(|(_, warm)| warm).collect();
    assert_eq!(left, [false; 5], "the dome, the rain, the birds, what is far away and what moves");
}

/// Glows and streaks are blended with what lies behind them, letters and posts are not; in low quality and with outlines nothing is.
#[test]
fn what_shines_round_the_signs_is_blended_where_the_picture_may_cost_that() {
    let mut app = app("sheer");
    app.init_resource::<Assets<Mesh>>().init_resource::<Assets<Image>>().init_resource::<Assets<SkyMaterial>>().init_resource::<Live>();
    let world = app.world_mut();
    let mut streets = world.resource_mut::<Streets>();
    let patches = &mut streets.signs.as_mut().unwrap().patches;
    patches.at(Vec3::ONE).streak(Vec3::ONE, Vec3::X, 1.0, 3.0, [255, 0, 80]);
    // Of each square: how many quads are solid and how many are not, and how far it reaches.
    let squares: Vec<([usize; 2], Aabb)> = patches
        .0
        .values()
        .map(|s| {
            let sheer = s.colour.chunks(4).filter(|q| crate::mesh::code::SHEER.contains(&q[0][3])).count();
            let (low, high) = s.bounds();
            ([s.quads() - sheer, sheer], Aabb::from_min_max(low, high))
        })
        .collect();
    let want = [0, 1].map(|k| squares.iter().map(|s| s.0[k]).sum::<usize>());
    assert!(want.iter().all(|n| *n > 0), "{want:?}");
    world.run_system_once(set_stage).unwrap();
    let mut parts = world.query_filtered::<(&Mesh3d, &MeshMaterial3d<SkyMaterial>, &Aabb, Has<Sheer>), With<Patch>>();
    let mut count = [0; 2];
    for (drawn, _, bounds, sheer) in parts.iter(world) {
        let mesh = world.resource::<Assets<Mesh>>().get(&drawn.0).unwrap();
        count[sheer as usize] += mesh.indices().unwrap().len() / 6;
        assert!(squares.iter().any(|s| s.1 == *bounds), "a streak itself has no size, so it goes by all of its square: {bounds:?}");
    }
    assert_eq!(count, want);
    let filled = squares.iter().flat_map(|s| s.0).filter(|n| *n > 0).count();
    assert_eq!(parts.iter(world).count(), filled, "one mesh for each part that has something");
    let mut all = world.query_filtered::<Entity, With<Patch>>();
    let mut tables: Vec<_> = all.iter(world).map(|e| world.entity(e).archetype().table_id()).collect();
    tables.dedup();
    assert_eq!(tables.len(), 1, "a table of its own for what is sheer would cost every frame");

    for (quality, outline, soft) in [(2, false, true), (0, false, false), (1, false, true), (2, true, false)] {
        world.insert_resource(Picture { quality, outline, ..default() });
        world.run_system_once(draw).unwrap();
        for (_, material, _, sheer) in parts.iter(world) {
            let of = world.resource::<Assets<SkyMaterial>>().get(&material.0).unwrap();
            assert_eq!(of.soft, sheer && soft, "quality {quality}, outlines {outline}");
        }
        let live = world.resource::<Live>();
        assert_eq!([false, true].map(|soft| live.of(soft).rows[6].w), [0.0, 1.0], "the shader is told which of the two it is");
        assert_eq!(live.of(true).rows[8].w, quality as f32, "and has the numbers of this frame");
    }
}

/// Else the card would draw nothing with it.
#[test]
fn the_material_binds_what_the_shader_asks_for() {
    let shader = include_str!("../../../../assets/sky/sky.wesl");
    let entries = layout();
    assert_eq!(shader.matches("@binding(").count(), entries.len());
    for e in entries {
        let asked = shader.split_once(&format!("@binding({})", e.binding)).expect("a binding too many").1;
        let asked = asked.split(';').next().unwrap();
        let fits = match e.ty {
            BindingType::Buffer { min_binding_size, .. } => {
                asked.contains("var<uniform>") && min_binding_size.map(|s| s.get()) == Some(BLOCK as u64 * 16)
            }
            BindingType::Texture { view_dimension: TextureViewDimension::D2, .. } => asked.contains("texture_2d<f32>"),
            BindingType::Sampler(_) => asked.ends_with("sampler"),
            _ => false,
        };
        assert!(fits, "{}: {asked}", e.binding);
    }
}
