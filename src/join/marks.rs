//! What the marks on the big map are called. Whoever puts one there gives it a key of its own; here the key becomes the name the player
//! knows: the shop's, the mission's, that of the car. A mark that no line here knows keeps the name of its kind.

use super::lately::{Lately, marked};
use bevy::prelude::*;
use oc_contract::*;
use oc_economy::{dealer, estate::HOMES, garage::GARAGES, plugin::Garaged, respray, shops::SHOPS};
use oc_errands::people::PEOPLE;
use oc_finds::{
    ramps::RAMPS,
    trials::{COURSES, Kind},
};
use oc_fuel::stations;
use oc_hideouts::wants::Hideouts;
use oc_hud::wants::MapNames;
use oc_leisure::places::PIERS;
use oc_missions::plugin::Desk;
use oc_transit::{ferry, lines, tram};
use std::collections::BTreeMap;

/// Those that are always the same.
const PLAIN: [(&str, &str); 50] = [
    ("air.bay", "Helicopter by the bay"),
    ("air.dock", "Seaplane dock"),
    ("air.field", "Airfield"),
    ("air.meadow", "Ultralight meadow"),
    ("animals/shelter", "Animal shelter"),
    ("birds.parrot", "The parrot"),
    ("birds.watcher", "Marten, birdwatcher"),
    ("economy/raid", "Your shop is being robbed"),
    ("farm/goal", "Farm work"),
    ("farm/home", oc_farm::places::NAME),
    ("finds.gate", "Next gate"),
    ("finds.odile0", "Odile Tansy"),
    ("finds.yard0", "Driving yard"),
    ("gators/maud", "Maud Crickett, gators"),
    ("gators/stray", "Stray gator"),
    ("hideouts/buyer", "Buyer for what you carry"),
    ("hideouts/job", "Job for a gang"),
    ("hideouts/quarrel", "Two gangs quarrel here"),
    ("horses.mine", "Your horse"),
    ("horses.next", "Next on the ride"),
    ("horses.stable", "The Loose Rein, horses"),
    ("hunting/job", "Hunting job"),
    ("hunting/lodge", "Hunters' Lodge"),
    ("leisure/arcade", "Arcade"),
    ("leisure/courier", "Courier's desk"),
    ("leisure/court", "Basketball court"),
    ("leisure/golf", "Mini golf"),
    ("leisure/parcel", "Shop expecting the parcel"),
    ("leisure/pool", "Pool and darts"),
    ("leisure/range", "Air gun range"),
    ("leisure/stall", "Fish buyer, rods and bait"),
    ("leisure/tables", "Table games"),
    ("leisure/toss", "Balls into crates"),
    ("missions/cab", "Your taxi"),
    ("missions/valet", "Your car, on its way"),
    ("sealife/falk", "Dr. Falk, sea life"),
    ("sealife/halm", "Tove Halm, boat trips"),
    ("sealife/net", "An animal in a net"),
    ("sealife/reef", "The reef"),
    ("sealife/whales", "Whales"),
    ("transit/work", "Bus driver's stand"),
    ("water.boat", "Your boat"),
    ("water.bottle", "Something floats here"),
    ("water.chart", "The cross on the chart"),
    ("water.gear", "Diving gear"),
    ("wildlife/job", "Ranger's job"),
    ("wildlife/ranger", "Ranger"),
    ("wilds/bait", "Odile, airboat hire"),
    ("wilds/bar", "Benoit, stew"),
    ("zoo/gate", "Zoo"),
];

/// The names of what is there now. Nothing appears or goes while the game stands still, unless another one is loaded.
pub fn names(
    pressed: Res<Pressed>,
    blips: Res<Blips>,
    (desk, garaged, hideouts): (Option<Res<Desk>>, Option<Res<Garaged>>, Option<Res<Hideouts>>),
    (lately, cars): (Option<Res<Lately>>, Query<&Vehicle>),
    mut names: ResMut<MapNames>,
    mut paused: Local<bool>,
) {
    let now = pressed.focus == Focus::Paused;
    if now && (!*paused || blips.is_changed()) {
        let own = |key: &str, blip: &Blip| {
            if let Some(id) = key.strip_prefix("missions/") {
                return mission(id, blip, |id| Some(desk.as_deref()?.missions.get(id)?.name.as_str()));
            }
            if let Some(id) = key.strip_prefix("economy/car/") {
                let id: u32 = id.parse().ok()?;
                let car = garaged.as_deref()?.fleet.cars.iter().find(|c| c.id == id)?;
                return Some(format!("Your {}", dealer::name_of(&car.model)));
            }
            if let Some(car) = lately.as_deref().and_then(|l| marked(key, l)) {
                return Some(format!("{}, left here", dealer::name_of(&cars.get(car).ok()?.model)));
            }
            if let Some(id) = key.strip_prefix("hideouts/") {
                return hideouts.as_deref()?.find(id).map(|h| h.name.into());
            }
            // The $ of the business for sale is on its counter: it is named for the business, not for the kind "Cash machine".
            if key == oc_laundry::plugin::FOR_SALE {
                let at = Vec2::new(blip.at.x, blip.at.z);
                return SHOPS.iter().find(|s| s.counter.distance(at) < 1.0).map(|s| format!("{} for sale", s.name));
            }
            place(key, blip)
        };
        let known: BTreeMap<String, String> =
            blips.0.iter().filter_map(|(k, b)| Some((k.clone(), plain(k).or_else(|| own(k, b))?))).collect();
        if names.0 != known {
            names.0 = known;
        }
    }
    *paused = now;
}

fn plain(key: &str) -> Option<String> {
    PLAIN.binary_search_by_key(&key, |p| p.0).ok().map(|i| PLAIN[i].1.into())
}

/// What the missions show: a story that waits, or where the one that is on goes.
fn mission<'a>(id: &str, blip: &Blip, name: impl Fn(&str) -> Option<&'a str>) -> Option<String> {
    // The kind of this mark is called "Your car", and a mission's car is not.
    if id.starts_with("goal") && blip.icon == BlipIcon::Car {
        return Some("The car for the mission".into());
    }
    name(id).map(|name| format!("Mission: {name}"))
}

/// What stands in the lists of the systems.
fn place(key: &str, blip: &Blip) -> Option<String> {
    let after = |start: &str| key.strip_prefix(start);
    let number = |start: &str| after(start)?.parse::<usize>().ok();
    if key == "transit" {
        return stop(Vec2::new(blip.at.x, blip.at.z));
    }
    if key == "encounters/now" {
        return (blip.icon == BlipIcon::Mission).then(|| "Somebody needs help".into());
    }
    if let Some(k) = number("water.wreck.") {
        return oc_water::deep::WRECKS.get(k).map(|w| w.name.into());
    }
    if let Some(id) = after("economy/home/") {
        return HOMES.iter().find(|h| h.id == id).map(|h| h.name.into());
    }
    if let Some(id) = after("economy/") {
        let garage = || GARAGES.iter().find(|g| g.id == id).map(|g| g.name);
        let works = || respray::all().into_iter().find(|w| w.key == id).map(|w| w.name);
        return shop(id).or_else(garage).or_else(works).map(Into::into);
    }
    if let Some(id) = after("citylife/") {
        let event = || oc_citylife::places::venues().into_iter().find(|v| v.id == id)?.event.map(|e| e.name);
        return shop(id).or_else(event).map(Into::into);
    }
    if let Some(id) = after("errands/") {
        return PEOPLE.iter().find(|p| p.id == id).map(|p| format!("{} wants a word", p.name));
    }
    if let Some(id) = after("fuel/") {
        return stations::STATIONS.iter().find(|s| s.id == id).map(|s| s.name.into());
    }
    if let Some(n) = number("finds.ramp") {
        return RAMPS.get(n).map(|r| format!("Jump: {}", r.name));
    }
    if let Some(n) = number("finds.trial") {
        return COURSES.get(n).map(|c| match c.kind {
            Kind::Swim => format!("Swim: {}", c.name),
            Kind::Dive => format!("Dive: {}", c.name),
            _ => format!("Race: {}", c.name),
        });
    }
    if key.starts_with("leisure/pot-") {
        return Some("Your lobster pot".into());
    }
    if let Some(n) = number("leisure/pier-") {
        return PIERS.get(n).map(|p| format!("Fishing: {}", p.name));
    }
    let of_many = [
        ("finds.cricket", "Tin cricket"),
        ("cycling/", "Bicycles"),
        ("rescue-hospital-", "Hospital"),
        ("zoo/loose/", "An animal that got out"),
        ("zoo/goal", "Work for the zoo"),
    ];
    of_many.iter().find(|m| key.starts_with(m.0)).map(|m| m.1.into())
}

fn shop(id: &str) -> Option<&'static str> {
    SHOPS.iter().find(|s| s.id == id).map(|s| s.name)
}

/// The nearest stop, station or landing: whichever stands at this place.
fn stop(at: Vec2) -> Option<String> {
    let here = |p: Vec2| p.distance(at) < 1.0;
    let bus = || lines::Place::all().map(|p| p.stop()).find(|s| here(s.shelter)).map(|s| format!("Bus: {}", s.name));
    let hangline = || tram::STATIONS.iter().find(|s| here(Vec2::new(s.foot, 0.0))).map(|s| format!("Hangline: {}", s.name));
    let boat = || ferry::LANDINGS.iter().find(|l| here(l.stage)).map(|l| format!("Ferry: {}", l.name));
    bus().or_else(hangline).or_else(boat)
}

#[cfg(test)]
mod tests {
    use super::*;
    use oc_hud::canvas::width;

    fn blip(icon: BlipIcon) -> Blip {
        Blip { at: Vec3::ZERO, icon, far: false }
    }
    fn told(key: &str) -> Option<String> {
        plain(key).or_else(|| place(key, &blip(BlipIcon::Shop)))
    }

    #[test]
    fn the_list_is_in_order_and_every_name_has_room() {
        assert!(PLAIN.is_sorted_by(|a, b| a.0 < b.0), "it is searched by halves");
        // Beside the name of the district and the way to the marker, on the smallest picture.
        for (key, name) in PLAIN {
            assert!(width(name) <= 150, "{key}: {} dots", width(name));
        }
    }

    #[test]
    fn every_shop_garage_and_home_is_told_by_its_name() {
        for s in &SHOPS {
            assert_eq!(told(&format!("economy/{}", s.id)).as_deref(), Some(s.name));
        }
        for g in &GARAGES {
            assert_eq!(told(&format!("economy/{}", g.id)).as_deref(), Some(g.name));
        }
        for h in &HOMES {
            assert_eq!(told(&format!("economy/home/{}", h.id)).as_deref(), Some(h.name));
        }
        for w in respray::all() {
            assert_eq!(told(&format!("economy/{}", w.key)).as_deref(), Some(w.name));
        }
    }

    #[test]
    fn marks_with_a_number_find_their_line() {
        assert_eq!(told("finds.ramp0"), Some(format!("Jump: {}", RAMPS[0].name)));
        assert_eq!(told("finds.trial6"), Some(format!("Race: {}", COURSES[6].name)));
        assert_eq!(told("finds.trial8"), Some(format!("Dive: {}", COURSES[8].name)));
        assert_eq!((told("finds.trial9"), told("finds.cricket61").as_deref()), (None, Some("Tin cricket")));
        assert_eq!(told("leisure/pot-2").as_deref(), Some("Your lobster pot"));
        assert_eq!(told("leisure/pier-4").as_deref(), Some("Fishing: the lake jetty"));
        assert_eq!(told("errands/nobody"), None);
        assert_eq!(told(&format!("errands/{}", PEOPLE[0].id)), Some(format!("{} wants a word", PEOPLE[0].name)));
        assert_eq!((told("citylife/funfair").as_deref(), told("citylife/stall-fair").as_deref()), (Some("Funfair"), Some("Sugar Reel")));
    }

    #[test]
    fn the_marks_of_leisure_and_fuel_all_have_names() {
        for (key, _) in oc_leisure::places::marks() {
            assert!(told(&key).is_some(), "{key}");
        }
        assert!(stations::STATIONS.iter().all(|s| told(&format!("fuel/{}", s.id)).as_deref() == Some(s.name)));
    }

    #[test]
    fn a_stop_is_told_by_what_stands_there() {
        let first = lines::Place::all().next().unwrap().stop();
        assert_eq!(stop(first.shelter), Some(format!("Bus: {}", first.name)));
        assert_eq!(stop(ferry::LANDINGS[0].stage).as_deref(), Some("Ferry: Market Pier"));
        assert_eq!(stop(Vec2::new(tram::STATIONS[5].foot, 0.0)).as_deref(), Some("Hangline: Quay Drive"));
        assert_eq!(stop(Vec2::splat(9_999.0)), None);
    }

    #[test]
    fn a_missions_car_is_not_the_players() {
        let name = |id: &str| (id == "job").then_some("Night Round");
        assert_eq!(mission("job", &blip(BlipIcon::Mission), name).as_deref(), Some("Mission: Night Round"));
        assert_eq!(mission("goal1", &blip(BlipIcon::Car), name).as_deref(), Some("The car for the mission"));
        assert_eq!(mission("goal", &blip(BlipIcon::Goal), name), None, "the kind says it: Goal");
    }

    #[test]
    fn names_are_put_together_when_the_game_is_paused() {
        let mut app = App::new();
        app.init_resource::<Pressed>().init_resource::<Blips>().init_resource::<MapNames>().add_systems(Update, names);
        app.world_mut().resource_mut::<Blips>().0.insert("water.boat".into(), blip(BlipIcon::Car));
        app.update();
        assert!(app.world().resource::<MapNames>().0.is_empty(), "nobody looks at the map");
        app.world_mut().resource_mut::<Pressed>().focus = Focus::Paused;
        app.update();
        assert_eq!(app.world().resource::<MapNames>().0["water.boat"], "Your boat");
        // Another game was loaded from the pause menu.
        let mut blips = app.world_mut().resource_mut::<Blips>();
        blips.0.clear();
        blips.0.insert("economy/market".into(), blip(BlipIcon::Shop));
        blips.0.insert("army:truck".into(), blip(BlipIcon::Enemy));
        app.update();
        let names = &app.world().resource::<MapNames>().0;
        assert_eq!(names.iter().map(|n| n.1.as_str()).collect::<Vec<_>>(), ["Wren Corner Market"]);
    }
}
