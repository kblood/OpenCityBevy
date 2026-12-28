//! Checks over the places of several systems together. Each system knows only its own; here nobody builds, stands or walks on
//! another's ground.

use crate::collide::{Kind, Obb, World};
use bevy::math::{Vec2, Vec3};
use oc_citylife::{
    places::{Spot, venues},
    shapes,
};
use oc_leisure::{
    build, hoops,
    places::{self as games, CABINETS, GOLF_DESK, KEEPERS, PIERS, PLAYS, RANGE_DESK, STALL},
};
use oc_transit::{
    depot,
    ferry::{self, DECK, LANDINGS},
    lines, tram,
};
use oc_water::berths::BERTHS;

fn flat(p: Vec3) -> Vec2 {
    Vec2::new(p.x, p.z)
}
fn solid(at: Vec3, size: Vec3, yaw: f32) -> Obb {
    Obb::new(at, size, yaw, 0.0, Kind::Solid)
}

/// All that the games and the ferry, the buses and the hanging tram build, on flat ground.
fn others() -> World {
    let games = build::all(|_| 0.0).into_iter().flat_map(|b| b.1).filter(|b| b.solid).map(|b| solid(b.centre, b.size, b.yaw));
    let rides = ferry::blocks().into_iter().chain(tram::blocks()).chain(depot::blocks()).flat_map(|b| b.1);
    World::from_boxes(games.chain(rides.filter(|b| b.solid).map(|b| solid(b.at, b.size, 0.0))).collect())
}
/// All that the city life builds, everything set up at once.
fn ours() -> World {
    let parts = shapes::sets(&|_| 0.0).into_iter().flat_map(|s| s.parts).filter(|p| p.solid);
    World::from_boxes(parts.map(|p| solid(p.at, p.size, p.yaw)).collect())
}

/// Wherever somebody of the city life stands, and where they go from there.
fn feet(s: &Spot) -> impl Iterator<Item = Vec2> {
    let to = s.does.to().unwrap_or(s.at);
    let (at, by) = (s.at, s.by);
    (0..=100).map(move |i| at.lerp(to, i as f32 / 100.0)).chain(by.into_iter().flatten())
}
/// The same for all of them, with the gates: a name to complain with, and the place.
fn everybody() -> Vec<(String, Vec2)> {
    let mut all = Vec::new();
    for v in venues() {
        all.push((format!("gate of {}", v.id), v.gate));
        for (i, s) in v.spots.iter().enumerate() {
            all.extend(feet(s).map(|p| (format!("{} spot {i}", v.id), p)));
        }
    }
    all
}

#[test]
fn the_city_life_builds_nothing_into_games_and_rides() {
    let others = others();
    for set in shapes::sets(&|_| 0.0) {
        for p in set.parts.iter().filter(|p| p.solid) {
            let (way, half) = (Vec2::new(p.yaw.sin(), p.yaw.cos()), Vec2::new(p.size.x, p.size.z) / 2.0);
            let hit = others.rect_contact(flat(p.at), way, half, p.at.y - p.size.y / 2.0, p.at.y + p.size.y / 2.0);
            assert!(hit.is_none(), "{} at {}", set.key, p.at);
        }
    }
}

#[test]
fn nobody_of_the_city_life_stands_or_walks_where_others_play_and_wait() {
    let (others, everybody) = (others(), everybody());
    for (who, p) in &everybody {
        assert!(others.slide(*p, 0.28, 0.35, 1.7).0.distance(*p) < 0.01, "{who} is in something at {p}");
    }
    // The whole ground of a game, with its felt and its lines.
    for (key, blocks) in build::all(|_| 0.0) {
        let (low, high) = blocks.iter().fold((Vec2::INFINITY, Vec2::NEG_INFINITY), |(low, high), b| {
            let (at, half) = (flat(b.centre), flat(b.size) / 2.0);
            (low.min(at - half), high.max(at + half))
        });
        for (who, p) in &everybody {
            assert!(p.distance(p.clamp(low, high)) > 0.4, "{who} is on the ground of {key} at {p}");
        }
    }
    // Where players and keepers of the games stand, where people wait for a bus or the ferry, and where boats lie.
    let mut taken: Vec<Vec2> = vec![GOLF_DESK, RANGE_DESK, STALL, games::COURIER_DESK, oc_leisure::toss::STAND];
    taken.extend(hoops::SPOTS);
    taken.extend(CABINETS.map(|c| c + Vec2::Y * PLAYS));
    taken.extend(KEEPERS.iter().map(|k| k.at));
    taken.extend(PIERS.iter().map(|p| flat(p.at)));
    taken.extend(LANDINGS.iter().map(|l| l.stage));
    taken.push(depot::CLERK);
    taken.extend(lines::Place::all().flat_map(|q| (0..5).flat_map(move |n| [q.stop().queue(n), q.stop().off(n)])));
    let ours = ours();
    for t in &taken {
        assert!(ours.slide(*t, 0.34, 0.35, 1.76).0.distance(*t) < 0.01, "something of the city life stands at {t}");
    }
    taken.extend(BERTHS.iter().map(|b| b.edge));
    for (who, p) in &everybody {
        let near = taken.iter().find(|t| t.distance(*p) < 1.5);
        assert!(near.is_none(), "{who} is at {p}, the place of others at {near:?}");
    }
}

/// Whoever begins to fish looks over open water as far as a throw goes, and stands on what is there.
#[test]
fn who_fishes_has_water_before_them() {
    let mut world = others();
    world.shore = Some(oc_water::wants::SHORE);
    for pier in &PIERS {
        let (spot, ahead) = (flat(pier.at), Vec2::new(pier.yaw.sin(), pier.yaw.cos()));
        // The lake ends before the best rod's longest throw does, which falls short there.
        let end = if pier.waters == oc_leisure::fish::Waters::Lake { 38 } else { 44 };
        for far in 5..=end {
            assert!(games::water(&world, spot + ahead * far as f32).is_some(), "{}: no water {far} m out", pier.name);
        }
        let floor = oc_water::water::dry(spot, pier.at.y + 0.3).unwrap_or(f32::NAN);
        assert!((floor - pier.at.y).abs() < 0.02, "{}: the floor is at {floor}", pier.name);
    }
}

/// The camera has room behind whoever fishes, over either shoulder: no sign, rod or shelter stands there.
#[test]
fn who_fishes_is_seen_from_behind() {
    let world = others();
    for pier in &PIERS {
        let (sin, cos) = pier.yaw.sin_cos();
        for hand in [-0.5, 0.5] {
            let eyes = pier.at + Vec3::new(-cos * hand, 1.52, sin * hand);
            let room = world.sweep(eyes, Vec3::new(-sin, 0.0, -cos), 3.7, 0.26);
            assert!(room > 3.6, "{}: {room} m over the shoulder at {hand}", pier.name);
        }
    }
}

/// Both answer the use key a few steps from each other. Only one of them does at any place.
#[test]
fn one_fishes_on_the_pontoon_and_takes_the_ferry_on_its_stage() {
    let mut shared = 0;
    for pier in &PIERS {
        let spot = flat(pier.at);
        let Some(landing) = LANDINGS.iter().find(|l| l.stage.distance(spot) < 7.0) else { continue };
        shared += 1;
        assert!(games::near(pier.at).is_some() && !landing.on_stage(spot), "{}", pier.name);
        assert!(games::near(landing.deck()).is_none() && landing.on_stage(landing.stage), "{}", landing.name);
        for i in 0..=140 {
            for k in 0..=80 {
                let p = Vec3::new(spot.x - 3.0 + 0.05 * i as f32, DECK, spot.y - 4.0 + 0.1 * k as f32);
                assert!(games::near(p).is_none() || !landing.on_stage(flat(p)), "two answers at {p}");
            }
        }
    }
    assert_eq!(shared, 2);
}

#[test]
fn nobody_builds_jumps_or_walks_on_the_grounds_of_the_stable() {
    let (low, high) = oc_horses::places::GROUNDS;
    let there = |p: Vec2| p.cmpge(low).all() && p.cmple(high).all();
    for (who, p) in everybody() {
        assert!(!there(p), "{who} at {p}");
    }
    for (key, blocks) in build::all(|_| 0.0) {
        assert!(blocks.iter().all(|b| !there(flat(b.centre))), "{key}");
    }
    assert!(oc_finds::ramps::RAMPS.iter().all(|r| !there(r.lip)));
}

/// The painted walls of the street groups, and those who stand before them.
#[test]
fn the_street_groups_have_their_corners_to_themselves() {
    let (others, ours, everybody) = (others(), ours(), everybody());
    let stops: Vec<Vec2> = lines::Place::all().flat_map(|q| (0..5).flat_map(move |n| [q.stop().queue(n), q.stop().off(n)])).collect();
    for c in &oc_hideouts::turf::CORNERS {
        for b in c.wall_blocks() {
            let (way, half) = (Vec2::new(b.yaw.sin(), b.yaw.cos()), flat(b.size) / 2.0);
            let hit =
                |w: &World| w.rect_contact(flat(b.centre), way, half, b.centre.y - b.size.y / 2.0, b.centre.y + b.size.y / 2.0).is_some();
            assert!(!hit(&others) && !hit(&ours), "{} is built into something", c.id);
        }
        for s in oc_hideouts::turf::SPOTS {
            let p = flat(c.place(s.x, s.y));
            let room = |w: &World| w.slide(p, 0.3, 0.35, 1.76).0.distance(p) < 0.01;
            assert!(room(&others) && room(&ours), "{}: something stands at {p}", c.id);
            let near = everybody.iter().find(|e| e.1.distance(p) < 1.2);
            assert!(near.is_none(), "{}: {near:?} is at {p}", c.id);
            assert!(stops.iter().all(|q| q.distance(p) > 1.2), "{}: somebody waits for a bus at {p}", c.id);
        }
    }
}
