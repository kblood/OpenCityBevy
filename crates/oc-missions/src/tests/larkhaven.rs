//! The line of four in Larkhaven (`docs/SIDESTORIES.md`): who gives them, one after another from the bay, and that their places stand by
//! the real shops, the police station and the roads.

use super::*;
use crate::places::Places;
use oc_economy::shops::SHOPS;

/// The line, in the order one plays it.
const LINE: [&str; 4] = ["over-the-bay", "harrow-row-run", "quiet-hands", "slack-water"];

#[test]
fn the_line_of_four_comes_one_after_another_from_the_bay() {
    let all = missions();
    assert_eq!(all[LINE[0]].after, ["high-water"]);
    for pair in LINE.windows(2) {
        assert_eq!(all[pair[1]].after, [pair[0]], "{}", pair[1]);
    }
    // Three people of Larkhaven, and one of them gives two.
    let givers: BTreeSet<&str> = LINE.iter().map(|id| all[*id].giver.as_str()).collect();
    assert_eq!(givers.len(), 3, "{givers:?}");
}

#[test]
fn the_first_one_is_flown_over_the_bay() {
    let Some(folder) = exported() else { return };
    let map = Map::read(&folder).unwrap();
    let all = missions();
    let first = &all[LINE[0]];
    assert!(oc_city::outland::larkhaven(first.start.at(&map).unwrap()).is_none(), "it starts in Port Wren");
    assert!(landing(first, &map, true).is_some(), "it never lands in Larkhaven");
}

#[test]
fn the_places_of_the_line_stand_by_the_real_shops_and_the_police_station() {
    let places = Places::read(&assets()).unwrap();
    let at = |name: &str| Vec2::from(places.get(name).unwrap_or_else(|| panic!("no place {name}")).at);
    let shops = [
        ("gannet-diner-door", "diner-2"),
        ("harrow-bank-door", "bank-2"),
        ("second-tide-door", "pawn-2"),
        ("second-tide-counter", "pawn-2"),
    ];
    for (name, id) in shops {
        let shop = SHOPS.iter().find(|s| s.id == id).expect("a shop of Larkhaven");
        let far = at(name).distance(shop.counter);
        assert!(far < 20.0, "{name} is {far:.1} m from {}", shop.name);
    }
    // The cash van is parked by the police station, which stands at the lot of Brindle City Police.
    let all = missions();
    let yard = all["harrow-row-run"].goals.iter().find_map(|g| match &g.what {
        What::Deliver { to: Place::Point(p), .. } => Some(Vec2::from(*p)),
        _ => None,
    });
    let station = Vec2::new(2543.25, 131.075);
    assert!(yard.is_some_and(|p| p.distance(station) < 40.0), "{yard:?}");
}

/// The dry beach across the bay is walked on, but its water is not, and Port Wren keeps its floor at knee height: a point in its
/// water that the coast rule does not cover is still refused.
#[test]
fn the_coast_refuses_its_water_and_port_wren_keeps_its_knee_high_floor() {
    let Some(folder) = exported() else { return };
    let map = Map::read(&folder).unwrap();
    let city = oc_city::export::City::read(&folder).unwrap();
    let solids = oc_city::collide::World::from_city(&city);
    let off = oc_city::outland::COAST.within(Vec2::new(1700.0, 30.0), -90.0);
    assert!(map.on_foot(&solids, off).is_err(), "{off} is in the sea across the bay");
    let wet = (-600..=700)
        .step_by(4)
        .flat_map(|x| (-400..=400).step_by(4).map(move |z| Vec2::new(x as f32, z as f32)))
        .find(|p| !oc_city::outland::COAST.near(*p) && crate::sea::bottom(*p) < -0.5)
        .expect("some water in Port Wren");
    assert!(map.on_foot(&solids, wet).is_err(), "{wet} is water in Port Wren");
}
