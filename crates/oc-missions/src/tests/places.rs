//! The named places of the mission files: what a file may say, that a name is the same place as its numbers, and that every place
//! is somewhere one can stand in the real city.

use super::*;
use crate::{mission::Place, places::Places};

/// The places of the mission files, as the game reads them.
fn named() -> Places {
    Places::read(&assets()).expect("places.json")
}

/// A mission with one talk, starting at `start`, and nothing else.
fn starting_at(start: &str) -> String {
    format!(
        r#"{{"id":"x","name":"X","giver":"A","giver_seed":1,"about":"","pays":1,"start":{start},
        "goals":[{{"goal":"talk","lines":["A: Hello."],"text":"Go."}}]}}"#
    )
}

#[test]
fn an_unknown_name_fails_and_a_name_of_the_city_does_not() {
    let places = named();
    let anchors: BTreeSet<String> = ["police-station".to_string()].into();
    let err = Mission::parse_with(&starting_at("\"no-such-place\""), &places, Some(&anchors)).unwrap_err();
    assert!(err.contains("no place or anchor called no-such-place"), "{err}");
    assert!(Mission::parse_with(&starting_at("\"police-station\""), &places, Some(&anchors)).is_ok());
    assert!(Mission::parse_with(&starting_at("\"hideout/show-home\""), &places, Some(&anchors)).is_ok());
    // Without the city, a name that is no place is left for the map to find, as before.
    assert!(Mission::parse_with(&starting_at("\"no-such-place\""), &places, None).is_ok());
}

#[test]
fn a_name_is_a_place_of_the_file_with_its_numbers() {
    let places = Places::parse(r#"{"kerb": {"at": [1.5, -2.0]}}"#).unwrap();
    let mission = Mission::parse_with(&starting_at("\"kerb\""), &places, None).unwrap();
    assert_eq!(mission.start, Place::Point([1.5, -2.0]));
    assert!(Places::parse(r#"{"two words": {"at": [1.0, 2.0]}}"#).is_err());
    assert!(Places::parse(r#"{"hideout/x": {"at": [1.0, 2.0]}}"#).is_err());
    assert!(Places::parse(r#"{"kerb": {"at": [1.0]}}"#).is_err());
}

#[test]
fn a_car_placed_at_a_place_takes_its_yaw_unless_it_has_one() {
    let places = Places::parse(r#"{"kerb": {"at": [1.0, 2.0], "yaw": 0.5}}"#).unwrap();
    let text = r##"{"id":"x","name":"X","giver":"A","giver_seed":1,"about":"","pays":1,"start":[0,0],
        "cars":{"a":{"name":"a","model":"mote_hatch","paint":"#000000","at":"kerb"},
                "b":{"name":"b","model":"mote_hatch","paint":"#000000","at":"kerb","yaw":2.0}},
        "goals":[{"goal":"talk","lines":["A: Hello."],"text":"Go."}]}"##;
    let mission = Mission::parse_with(text, &places, None).unwrap();
    let a = &mission.cars["a"];
    assert_eq!((a.at.clone(), a.yaw), (Some(Place::Point([1.0, 2.0])), 0.5));
    assert_eq!(mission.cars["b"].yaw, 2.0);
}

/// The mission files that name their places, with every name turned back into its numbers.
fn with_numbers(value: &mut serde_json::Value, places: &Places) {
    match value {
        serde_json::Value::String(name) => {
            if let Some(entry) = places.get(name) {
                *value = serde_json::json!(entry.at);
            }
        }
        serde_json::Value::Array(items) => items.iter_mut().for_each(|v| with_numbers(v, places)),
        serde_json::Value::Object(map) => map.values_mut().for_each(|v| with_numbers(v, places)),
        _ => {}
    }
}

#[test]
fn a_mission_with_names_is_the_same_as_the_one_with_numbers() {
    let places = named();
    let mut names = 0;
    for id in ["contempt-of-kerb", "house-contents", "soft-landing", "over-the-bay", "harrow-row-run", "quiet-hands", "slack-water"] {
        let text = std::fs::read_to_string(assets().join(format!("{id}.json"))).unwrap();
        names += places.names().filter(|n| text.contains(&format!("\"{n}\""))).count();
        let mut file: serde_json::Value = serde_json::from_str(&text).unwrap();
        with_numbers(&mut file, &places);
        let with_names = Mission::parse_with(&text, &places, None).unwrap();
        let with_numbers = Mission::parse(&file.to_string()).unwrap();
        assert_eq!(format!("{with_names:?}"), format!("{with_numbers:?}"), "{id}");
    }
    assert!(names >= 10, "{names} names in use");
}

/// Every name of `places.json` is a place one can stand in: on the pavement, on the grass, in a house with a door, or on the apron.
#[test]
fn every_named_place_lies_on_ground_one_can_stand_on() {
    let Some(folder) = exported() else { return };
    let map = Map::read(&folder).unwrap();
    let city = oc_city::export::City::read(&folder).unwrap();
    let solids = oc_city::collide::World::from_city(&city);
    let places = named();
    let mut wrong = Vec::new();
    for name in places.names() {
        let p = Vec2::from(places.get(name).unwrap().at);
        let there = if sea::on_airfield(p) || sea::in_depot(p) || sea::on_pontoon(p) { Ok(()) } else { map.on_foot(&solids, p) };
        wrong.extend(there.err().map(|why| format!("{name} at {p}: {why}")));
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

#[test]
fn the_names_of_the_city_are_read_from_beside_the_missions() {
    let folder = std::env::temp_dir().join(format!("oc-missions-anchors-{}", std::process::id()));
    std::fs::create_dir_all(folder.join("missions")).unwrap();
    assert_eq!(crate::places::city_anchors(&folder.join("missions")), None);
    std::fs::create_dir_all(folder.join("city")).unwrap();
    std::fs::write(folder.join("city/anchors.json"), r#"{"anchors":[{"name":"dock"}]}"#).unwrap();
    let names = crate::places::city_anchors(&folder.join("missions")).unwrap();
    assert!(names.contains("dock") && names.len() == 1, "{names:?}");
    std::fs::remove_dir_all(&folder).unwrap();
}
