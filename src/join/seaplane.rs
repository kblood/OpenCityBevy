//! The walk from the seaplane's landing to Dorrit's quay, asked of the player's own feet: the floor is the one `Land::ground` gives
//! (the city's ground with the water's footing, the pier and its decks), and a step up is no higher than the player's `STEP_UP`.

use crate::player::STEP_UP;
use bevy::math::Vec2;
use oc_city::{collide::World, export::City, outland};
use oc_missions::{
    map::Map,
    mission::{Mission, Place, What},
    places::Places,
};
use oc_water::{wants::Footing, water::Sea};
use std::path::Path;

/// The first of the line of four: the seaplane in Over the Bay.
const FIRST: &str = "over-the-bay";

#[test]
fn the_seaplane_lands_on_free_water_and_one_walks_from_the_pier_to_dorrit() {
    let folder = oc_city::export::folder();
    if !folder.join("anchors.json").is_file() {
        eprintln!("skipped: no city at {}", folder.display());
        return;
    }
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/missions");
    let map = Map::read(&folder).unwrap();
    let solids = World::from_city(&City::read(&folder).unwrap());
    let footing = Footing { sea: Sea::new(0.0, Vec2::ZERO, 0.0, 1.0), decks: Vec::new() };
    // The floor under the player's feet, as `Land::ground` gives it with no cars or decks of their own.
    let floor = |p: Vec2| footing.ground(solids.ground(p, 1.0, 0.0), p, 1.0, 0.0);
    let all = Mission::read_all(&assets).unwrap();
    let land = all[FIRST]
        .goals
        .iter()
        .find_map(|g| match &g.what {
            What::Deliver { to: Place::Point(p), .. } => Some(Vec2::from(*p)),
            _ => None,
        })
        .expect("a place to put the seaplane down");
    // The boards of the pier lie from x 1873.5 to 1905 and from z -1.3 to 1.3.
    let boards = Vec2::new(land.x.clamp(1873.5, 1905.0), land.y.clamp(-1.3, 1.3));
    assert!(land.distance(boards) >= 20.0, "{land} is {:.1} m from the boards", land.distance(boards));
    assert!(outland::isle(land) < outland::SEA, "{land} is not on the water");
    let quay = Vec2::from(Places::read(&assets).unwrap().get("larkhaven-quay").expect("the quay of Larkhaven").at);
    let mut at = Vec2::new(1902.0, 0.0);
    while at.distance(quay) > 1.0 {
        let step = at + (quay - at).normalize() * 0.5;
        // The boards are ground at their top, which `on_foot` does not know; off them it asks the city as usual.
        if outland::piers(step).iter().all(|b| !b.over(step, 0.0)) {
            map.on_foot(&solids, step).unwrap_or_else(|why| panic!("{step}: {why}"));
        }
        let rise = floor(step) - floor(at);
        assert!(rise <= STEP_UP, "a step of {rise:.2} m at {step}, more than the player's {STEP_UP} m");
        at = step;
    }
}
