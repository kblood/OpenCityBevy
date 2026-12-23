//! The reader against the real export: counts and hashes must be the ones in assets.lock.json.
//! Needs the assets (node tools/fetch-assets.mjs); says so and passes when they are not there.

use opencity_bevy::{
    collide::World,
    export::{City, Counts},
};
use sha2::{Digest, Sha256};
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}
fn export() -> Option<PathBuf> {
    let dir = root().join("assets/imported/city-export");
    if dir.join("layout.json").exists() {
        return Some(dir);
    }
    assert!(std::env::var_os("REQUIRE_ASSETS").is_none(), "the city export is missing");
    eprintln!("SKIPPED: run `node tools/fetch-assets.mjs` first");
    None
}
fn lock() -> serde_json::Value {
    serde_json::from_slice(&std::fs::read(root().join("assets.lock.json")).unwrap()).unwrap()
}

#[test]
fn counts_match_the_lock() {
    let Some(dir) = export() else { return };
    let city = City::read_bare(&dir).unwrap();
    let expected: Counts = serde_json::from_value(lock()["city"]["counts"].clone()).unwrap();
    assert_eq!(city.counts(), expected);
    assert_eq!(expected.boxes, 272_881);
    assert_eq!(city.parking.len(), 180);
    assert_eq!(city.spawn, [227.719, 0.16, 260.279]);
}

/// The car parks, parks and yards of `oc_city::fill` come on top of it, all of them inside the blocks.
#[test]
fn what_fills_the_blocks_stays_off_the_roads() {
    let Some(dir) = export() else { return };
    let (bare, full) = (City::read_bare(&dir).unwrap(), City::read(&dir).unwrap());
    let (a, b) = (bare.counts(), full.counts());
    assert!(b.boxes > a.boxes + 8_000 && b.flats > a.flats + 1_500 && b.trees > a.trees + 200, "{b:?}");
    let roads: Vec<_> = bare.tiles.iter().flat_map(|t| &t.roads).collect();
    for (old, new) in bare.tiles.iter().zip(&full.tiles) {
        let boxes = new.boxes[old.boxes.len()..].iter().map(|b| (b.centre[0], b.centre[2], b.size[0], b.size[2]));
        let flats = new.flats[old.flats.len()..].iter().map(|f| (f.x, f.z, f.width, f.depth));
        for (x, z, w, d) in boxes.chain(flats) {
            let on = roads.iter().find(|r| x - w / 2.0 < r.x1 && x + w / 2.0 > r.x0 && z - d / 2.0 < r.z1 && z + d / 2.0 > r.z0);
            assert!(on.is_none(), "{x} {z} is on the road {on:?}");
        }
    }
}

#[test]
fn files_match_the_lock() {
    let Some(dir) = export() else { return };
    let lock = lock();
    let files = lock["city"]["files"].as_object().unwrap();
    assert_eq!(files.len(), 113);
    for (name, expected) in files {
        let digest = Sha256::digest(std::fs::read(dir.join(name)).unwrap());
        let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(Some(hex.as_str()), expected.as_str(), "{name}");
    }
}

#[test]
fn the_spawn_is_a_free_place_on_the_pavement() {
    let Some(dir) = export() else { return };
    let city = City::read(&dir).unwrap();
    let world = World::from_city(&city);
    let p = bevy::math::Vec2::new(city.spawn[0], city.spawn[2]);
    assert!((world.ground(p, 0.6, 0.0) - 0.16).abs() < 1e-3);
    assert!(world.slide(p, 0.34, 0.5, 1.9).1.is_none());
}
