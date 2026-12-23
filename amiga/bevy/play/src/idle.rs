//! Rules of the game that have nothing to do while something is not there. Each line was read in the rule itself: without what is named
//! it goes through its queries, finds nobody, and leaves everything as it is. A rule that also starts something, such as the one that
//! sends the police, must never stand here.

use bevy::{
    ecs::system::{Idle, idle_unknown},
    prelude::*,
};
use oc_army::{
    depot::{Depot, NEAR},
    hunt::STARS,
};
use oc_contract::{Clock, Menu, View, Wanted};
use std::sync::OnceLock;

/// Says once, well into the game, which names in the list nobody has.
pub fn unknown(world: &mut World, mut done: Local<bool>) {
    if !*done && world.resource::<Clock>().seconds > 100.0 {
        *done = true;
        for name in idle_unknown(world) {
            eprintln!("not in the game: {name}");
        }
    }
}

/// Rounds for what has a clock or clouds of its own: at five rounds a second a minute.
const LONG: u16 = 300;
/// The army goes home for two minutes, and is not called again for one and a half.
const HUNT: u16 = 1200;

/// Nobody is after the player.
fn quiet(world: &World) -> bool {
    world.get_resource::<Wanted>().is_none_or(|w| w.stars == 0)
}
fn no_menu(world: &World) -> bool {
    world.get_resource::<Menu>().is_none_or(|m| m.owner.is_empty())
}
/// The army stands at its depot when the player comes near, and hunts for whoever is wanted for the worst.
fn no_army(world: &World) -> bool {
    static MIDDLE: OnceLock<Vec2> = OnceLock::new();
    let depot = *MIDDLE.get_or_init(|| Depot::built_in().middle());
    let far = |v: &View| Vec2::new(v.eye.x, v.eye.z).distance(depot) > NEAR.1 + 60.0;
    let hunted = world.get_resource::<Wanted>().is_some_and(|w| w.stars >= STARS);
    !hunted && world.get_resource::<View>().is_some_and(far)
}

type Kinds = &'static [&'static [&'static str]];
const fn rule(rule: &'static str, none: Kinds) -> Idle {
    Idle { rule, none, also: None, more: 3 }
}
const fn when(rule: &'static str, none: Kinds, also: fn(&World) -> bool) -> Idle {
    Idle { rule, none, also: Some(also), more: 3 }
}
const fn slow(idle: Idle, more: u16) -> Idle {
    Idle { more, ..idle }
}

const DRIVER: Kinds = &[&["oc_contract::Player", "oc_contract::Seated"]];
const WALKER: Kinds = &[&["oc_contract::Player", "!oc_contract::Seated"]];
const ARMY: Kinds = &[
    &["oc_army::plugin::Ride"],
    &["oc_army::plugin::Trooper"],
    &["oc_army::plugin::Parked"],
    &["oc_army::plugin::extras::Ship"],
    &["oc_army::wants::SmokeCloud"],
];
const fn army(name: &'static str) -> Idle {
    slow(when(name, ARMY, no_army), HUNT)
}
const RESCUE: Kinds = &[
    &["oc_rescue::plugin::Unit"],
    &["oc_rescue::plugin::Hand"],
    &["oc_rescue::wants::Stretcher"],
    &["oc_rescue::wants::Nozzle"],
    &["oc_rescue::wants::Bar"],
];

pub static IDLE: [Idle; 58] = [
    // The army. All of it rests together, since the first of them gathers what the others read.
    army("oc_army::plugin::observe"),
    army("oc_army::plugin::soldiers::look"),
    army("oc_army::plugin::vehicles::command"),
    army("oc_army::plugin::extras::roadblock"),
    army("oc_army::plugin::extras::depot"),
    army("oc_army::plugin::vehicles::plan"),
    army("oc_army::plugin::extras::gunners"),
    army("oc_army::plugin::soldiers::squads"),
    army("oc_army::plugin::soldiers::act"),
    army("oc_army::plugin::soldiers::fronts"),
    army("oc_army::plugin::extras::smoke"),
    army("oc_army::plugin::vehicles::roll"),
    army("oc_army::plugin::extras::helicopter"),
    army("oc_army::plugin::soldiers::hear"),
    army("oc_army::plugin::extras::blips"),
    rule("opencity_bevy::join::army::uniforms", &[&["oc_army::wants::Soldier"]]),
    rule("opencity_bevy::join::army::hums", &[&["oc_army::wants::Gunship"]]),
    rule("opencity_bevy::join::army::blasts", &[&["oc_army::wants::Gunship"], &["oc_army::plugin::Ride"], &["oc_army::plugin::Trooper"]]),
    rule("opencity_bevy::join::army::inside", &[&["oc_army::wants::ArmyVehicle"], &["oc_figures::wants::Inside"]]),
    slow(rule("opencity_bevy::join::army::smokes", &[&["oc_army::wants::SmokeCloud"], &["oc_combat::wants::SmokeCloud"]]), LONG),
    // The police who come only in a chase.
    slow(when("oc_police::plugin::boats::boats", &[&["oc_police::plugin::boats::Launch"]], quiet), LONG),
    slow(when("oc_police::plugin::air::helicopter", &[&["oc_police::plugin::air::Pilot"]], quiet), LONG),
    slow(when("oc_police::plugin::tactics::dogs::dogs", &[&["oc_police::plugin::tactics::dogs::Hound"]], quiet), LONG),
    slow(when("oc_police::plugin::tactics::street::street", &[], quiet), LONG),
    slow(when("oc_police::plugin::tactics::cars::pack", &[], quiet), LONG),
    rule("oc_police::plugin::tactics::crews::plain", &[&["oc_police::wants::PlainClothes"]]),
    slow(when("oc_police::plugin::tactics::crews::team", &[&["oc_police::wants::Tactical"]], quiet), LONG),
    rule("opencity_bevy::join::tactics::kneels", &[&["oc_police::wants::Kneels"]]),
    rule("opencity_bevy::join::bay::courses", &[&["oc_police::wants::Course"]]),
    // Fire engines and ambulances at work.
    rule("oc_rescue::plugin::hose::work", RESCUE),
    rule("oc_rescue::plugin::care::work", RESCUE),
    rule("oc_rescue::plugin::haul::work", RESCUE),
    rule("oc_rescue::plugin::crew::act", &[&["oc_rescue::plugin::Hand"]]),
    rule("oc_rescue::plugin::crew::treat", &[&["oc_rescue::plugin::Hand"], &["oc_rescue::plugin::crew::AtTheDoor"]]),
    rule("opencity_bevy::join::rescue::hiss", &[&["oc_rescue::wants::Nozzle"]]),
    rule("opencity_bevy::join::rescue::knees", &[&["oc_rescue::wants::Kneels"]]),
    // Cars and their people.
    rule("opencity_bevy::join::transit::courses", &[&["oc_transit::wants::Steer"]]),
    rule("opencity_bevy::join::citylife::loads", &[&["oc_citylife::wants::Load"]]),
    rule("opencity_bevy::join::bodywork::answer", &[]),
    rule("opencity_bevy::join::workshop::on_the_drive", DRIVER),
    rule("opencity_bevy::blinkers::blinkers", DRIVER),
    rule(
        "oc_bodywork::plugin::crew::crew",
        &[&["oc_bodywork::wants::Lying"], &["oc_bodywork::plugin::crew::Rescue"], &["oc_bodywork::plugin::crew::Helps"]],
    ),
    rule("oc_bodywork::plugin::crew::push", &[&["oc_bodywork::wants::Lying"]]),
    rule("oc_vehicles::plugin::drivers::act", &[&["oc_vehicles::plugin::drivers::Scared"]]),
    rule("oc_fuel::plugin::runs", &[&["oc_contract::Stalled"], &["oc_contract::Player", "oc_contract::Seated"]]),
    rule("oc_finds::plugin::race::jumps", DRIVER),
    // Shops, the phone and the camera.
    rule("oc_economy::plugin::cars::bays", DRIVER),
    when("oc_economy::plugin::cars::deal", &[], no_menu),
    when("oc_economy::plugin::counter::trade", &[], no_menu),
    when("oc_economy::plugin::estate::deals", &[], no_menu),
    when("oc_economy::plugin::counter::keys", &[], no_menu),
    rule("oc_economy::plugin::counter::open", WALKER),
    rule("oc_economy::plugin::estate::doors", WALKER),
    rule("oc_economy::plugin::parked::blare", &[&["oc_economy::plugin::parked::Blare"]]),
    rule("oc_economy::plugin::cars::fetch", &[]),
    when("oc_errands::plugin::menus::phone", &[], no_menu),
    rule("oc_camera::plugin::hand::develop", &[]),
    slow(rule("oc_water::plugin::below::breathe", &[&["oc_contract::Player", "oc_water::swim::Swimmer"]]), LONG),
];
