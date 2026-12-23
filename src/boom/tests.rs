use super::*;
use crate::{
    car::{forward, left, triangles},
    collide::World,
    game::{Game, Vehicle, car_file},
    player::Walker,
    ride,
};
use bevy::{math::Vec2, prelude::Entity};
use std::{path::Path, sync::Arc};

/// From a small car to a bus, open ones, a tank and a motorbike.
const IDS: [&str; 9] = [
    "mote_hatch",
    "linden_saloon",
    "marlow_cabrio",
    "harrow_pickup",
    "tolvan_box",
    "fire_engine",
    "city_bus",
    "army_tracked",
    "basalt_roadster",
];

fn model(id: &str) -> Model {
    let file = car_file(&Path::new(env!("CARGO_MANIFEST_DIR")).join("assets"), id, "json");
    if id == "basalt_roadster" { ride::read(&file).unwrap() } else { Model::read(&file).unwrap() }
}

/// An empty plain with these cars: model, middle, yaw.
fn plain(models: Vec<Model>, cars: &[(usize, Vec2, f32)]) -> Game {
    let mut game = Game::new(Arc::new(models));
    game.solids = Arc::new(World::from_boxes(Vec::new()));
    for &(model, at, yaw) in cars {
        let mut car = Car::new(Vec3::ZERO, 0.0);
        car.set_middle(&game.models[model], Vec3::new(at.x, 0.0, at.y), yaw);
        game.vehicles.push(Vehicle { entity: Entity::PLACEHOLDER, car, model, paint: 0 });
    }
    game
}

/// Stands there and looks that way for some seconds. Returns how far off the camera is.
fn stand(game: &mut Game, at: Vec2, yaw: f32, pitch: f32) -> f32 {
    game.walker = Walker::new(Vec3::new(at.x, 0.0, at.y), yaw);
    (game.eye.yaw, game.eye.pitch) = (yaw, pitch);
    (0..10).for_each(|_| game.look(0.4, 0.0, false, None));
    game.eye.boom
}

fn away(p: Vec3, [a, b, c]: [Vec3; 3]) -> f32 {
    let edge = |a: Vec3, b: Vec3| {
        let along = b - a;
        p.distance(a + along * ((p - a).dot(along) / along.length_squared().max(1e-9)).clamp(0.0, 1.0))
    };
    let n = (b - a).cross(c - a).normalize_or_zero();
    let over = n != Vec3::ZERO && [(a, b), (b, c), (c, a)].iter().all(|(a, b)| (*b - *a).cross(p - *a).dot(n) >= 0.0);
    if over { (p - a).dot(n).abs() } else { edge(a, b).min(edge(b, c)).min(edge(c, a)) }
}

fn crosses(from: Vec3, to: Vec3, [a, b, c]: [Vec3; 3]) -> bool {
    let (way, n) = (to - from, (b - a).cross(c - a));
    let steep = way.dot(n);
    if steep.abs() < 1e-9 {
        return false;
    }
    let t = (a - from).dot(n) / steep;
    let p = from + way * t;
    (0.0..=1.0).contains(&t) && [(a, b), (b, c), (c, a)].iter().all(|(a, b)| (*b - *a).cross(p - *a).dot(n) >= 0.0)
}

/// Looks round from ten places at the car in eight ways and five pitches, and measures on the mesh itself.
fn look_round(id: &str, game: &mut Game) -> Vec<String> {
    let car = game.vehicles[0].car.clone();
    let shape = game.models[0].clone();
    let place = Stand::new(0, &car, &shape);
    let mesh = triangles(&shape.vertices);
    let mesh: Vec<[Vec3; 3]> = mesh.iter().map(|t| t.map(|p| place.at + place.back.inverse() * p)).collect();
    let (middle, side, along, half) = car.plan(&shape);
    let ends = [-1.0, 1.0].map(|s| Vec2::new(0.0, s * (half.y + 0.36)));
    let flanks = [-0.85, -0.3, 0.3, 0.85].into_iter().flat_map(|z| [-1.0, 1.0].map(|s| Vec2::new(s * (half.x + 0.36), z * half.y)));
    let mut wrong = Vec::new();
    for spot in ends.into_iter().chain(flanks) {
        let at = middle + side * spot.x + along * spot.y;
        for turn in 0..8 {
            for pitch in [-0.6, -0.3, 0.0, 0.17, 0.6] {
                let yaw = turn as f32 * 0.785 + 0.1;
                let boom = stand(game, at, yaw, pitch);
                let eye = game.eye.place;
                let ahead = game.eye_transform().forward();
                let pivot = eye + ahead * boom;
                let close = mesh.iter().map(|t| away(eye, *t)).fold(f32::MAX, f32::min);
                if close < 0.12 || mesh.iter().any(|t| crosses(pivot, eye, *t)) {
                    wrong.push(format!("{id} from {spot}, yaw {yaw:.2}, pitch {pitch}: {boom:.2} m off, {close:.2} m from the metal"));
                }
            }
        }
    }
    wrong
}

#[test]
fn the_camera_is_in_no_car_wherever_one_stands_and_looks() {
    let mut wrong = Vec::new();
    for id in IDS {
        wrong.extend(look_round(id, &mut plain(vec![model(id)], &[(0, Vec2::new(30.0, -12.0), 0.7)])));
    }
    assert!(wrong.is_empty(), "{} times, such as {:#?}", wrong.len(), &wrong[..wrong.len().min(12)]);
}

#[test]
fn nor_in_a_car_that_lies_on_its_side() {
    let mut game = plain(vec![model("linden_saloon")], &[(0, Vec2::new(30.0, -12.0), 0.7)]);
    let hull = game.models[0].hull;
    let car = &mut game.vehicles[0].car;
    car.tip.knock(&hull, 11.0);
    (0..1200).for_each(|_| _ = car.tip.step(&hull, 0.0, 1.0 / 120.0));
    assert!(car.tip.over() && !car.tip.moves(), "{:?}", car.tip);
    let wrong = look_round("the saloon", &mut game);
    assert!(wrong.is_empty(), "{} times, such as {:#?}", wrong.len(), &wrong[..wrong.len().min(12)]);
}

#[test]
fn it_looks_over_a_low_car_and_comes_in_before_a_high_one() {
    use std::f32::consts::FRAC_PI_2;
    let back_to = |id: &str, pitch: f32| {
        let m = model(id);
        let x = m.half().x + 0.6;
        stand(&mut plain(vec![m], &[(0, Vec2::ZERO, 0.0)]), Vec2::new(x, 0.0), FRAC_PI_2, pitch)
    };
    for id in ["mote_hatch", "linden_saloon", "marlow_cabrio"] {
        assert!(back_to(id, 0.17) > 3.6, "{id}: {} m", back_to(id, 0.17));
        // Steeply up the camera would be under the car.
        assert!((0.1..0.9).contains(&back_to(id, -0.6)), "{id}: {} m", back_to(id, -0.6));
    }
    for id in ["tolvan_box", "city_bus"] {
        for pitch in [-0.6, 0.0, 0.17] {
            assert!((0.1..0.9).contains(&back_to(id, pitch)), "{id} at {pitch}: {} m", back_to(id, pitch));
        }
    }
}

#[test]
fn walking_past_parked_cars_is_calm() {
    let ids = ["linden_saloon", "tolvan_box", "mote_hatch", "halden_suv", "harrow_pickup", "carter_van"];
    let models: Vec<Model> = ids.map(model).into();
    // Their sides stand in one line, a metre between them, to the right of somebody who walks along z.
    let mut z = 0.0;
    let mut cars = Vec::new();
    for (i, m) in models.iter().enumerate() {
        cars.push((i, Vec2::new(-0.6 - m.size[0] / 2.0, z + m.half().y), 0.0));
        z += m.size[2] + 1.0;
    }
    let mut game = plain(models, &cars);
    let mut walk = |yaw: f32, pitch: f32, speed: f32| {
        stand(&mut game, Vec2::new(0.0, -9.0), yaw, pitch);
        let (mut jump, mut least) = (0.0f32, f32::MAX);
        let mut before = game.eye.place - game.walker.position;
        for _ in 0..((z + 16.0) / speed * 60.0) as usize {
            game.walker.velocity = Vec2::new(0.0, speed);
            game.walker.position.z += speed / 60.0;
            game.look(1.0 / 60.0, 0.0, false, None);
            let now = game.eye.place - game.walker.position;
            jump = jump.max(now.distance(before));
            least = least.min(game.eye.boom);
            before = now;
        }
        (jump, least)
    };
    for speed in [1.6, 5.0] {
        let (jump, least) = walk(0.0, 0.17, speed);
        assert!(jump < 0.05 && least > 3.6, "straight on at {speed} m/s: {jump} m in a frame, {least} m off");
        for yaw in [-0.5, 0.25, 0.8, 1.5] {
            for pitch in [-0.4, 0.17] {
                let (jump, _) = walk(yaw, pitch, speed);
                assert!(jump < 1.0, "yaw {yaw}, pitch {pitch} at {speed} m/s: {jump} m in a frame");
            }
        }
    }
    // Standing still, so does the camera.
    for i in 0..60 {
        stand(&mut game, Vec2::new(0.0, i as f32 * 0.5), i as f32 * 0.37, -0.4 + (i % 9) as f32 * 0.1);
        let rest = game.eye.place;
        game.look(1.0 / 60.0, 0.0, false, None);
        assert!(game.eye.place.distance(rest) < 2e-3, "{i}: {}", game.eye.place.distance(rest));
    }
}

#[test]
fn traffic_and_the_own_car_do_not_move_the_camera() {
    let game = || plain(vec![model("tolvan_box")], &[(0, Vec2::ZERO, 0.0)]);
    let (at, yaw) = (Vec2::new(1.9, 0.0), std::f32::consts::FRAC_PI_2);
    assert!(stand(&mut game(), at, yaw, 0.17) < 1.0);
    let mut passing = game();
    passing.vehicles[0].car.velocity = forward(0.0) * 9.0;
    assert!(stand(&mut passing, at, yaw, 0.17) > 3.6);
    assert!(stand(&mut game(), left(0.0) * 0.4, yaw, 0.17) > 3.6, "getting in");
    assert!(stand(&mut game(), at * 4.0, yaw, 0.17) > 3.6, "far off");
    // A phone in the hand does not reach into the van either.
    let mut near = game();
    near.walker = Walker::new(Vec3::new(1.9, 0.0, 0.0), -yaw);
    let eye = near.held_out(Vec3::new(1.2, 1.62, 0.0));
    assert!(eye.x > 1.3 && eye.x < 1.9, "{eye}");
    assert_eq!(near.held_out(Vec3::new(2.5, 1.62, 0.0)).x, 2.5);
}

#[test]
fn a_few_boxes_hold_every_mesh() {
    for id in IDS {
        let m = model(id);
        assert!((1..=12).contains(&m.parts.len()), "{id}: {} boxes", m.parts.len());
        for v in &m.vertices {
            let p = Vec3::new(v[0], v[1].max(0.0), v[2]);
            let held = m.parts.iter().any(|b| (p - b.middle).abs().cmple(b.half + 2e-3).all());
            assert!(held, "{id}: {p} is in none of {:?}", m.parts);
        }
    }
    let heights: Vec<f32> = model("harrow_pickup").parts.iter().map(|p| p.half.y * 2.0).collect();
    let (low, high) = (heights.iter().copied().fold(f32::MAX, f32::min), heights.iter().copied().fold(0.0, f32::max));
    assert!(high - low > 0.4, "the bed is lower than the cab: {heights:?}");
}
