//! Every sound the game can make, by name.

use crate::synth::things;
use crate::wants::Group::{self, *};
use crate::{animals, birds, farm, gators, guitar, horses, score, sealife, synth, wildlife, woods, zoo};

#[derive(Clone, Copy, Debug)]
pub enum Takes {
    /// Files in `assets/sound/`: `#` stands for the take's number, from 1.
    Files(&'static str, usize),
    /// Made when the game starts.
    Made(fn() -> Vec<f32>),
}

#[derive(Clone, Copy, Debug)]
pub struct Sound {
    pub name: &'static str,
    pub takes: Takes,
    pub group: Group,
    /// Which voices stay when there are too many: 0 the least important.
    pub rank: u8,
    pub gain: f32,
    /// How much pitch and strength differ from one time to the next.
    pub jitter: f32,
    /// Full strength up to `near` metres, gone at `reach`. A reach of 0 is a sound of menus and messages: it has no place in
    /// the world and goes on during a pause.
    pub near: f32,
    pub reach: f32,
    /// See [`Place`](crate::mix::Place): what is very loud is still faintly heard until `end`; for the others that is `reach`.
    pub carry: f32,
    pub end: f32,
    pub looped: bool,
    /// No more than this many at a time, for what a crowd or a whole row of things could do at once.
    pub most: u8,
}

const fn once(name: &'static str, takes: Takes, group: Group, rank: u8, gain: f32, jitter: f32, near: f32, reach: f32) -> Sound {
    Sound { name, takes, group, rank, gain, jitter, near, reach, carry: 0.0, end: reach, looped: false, most: u8::MAX }
}
const fn lasting(name: &'static str, takes: Takes, group: Group, rank: u8, gain: f32, near: f32, reach: f32) -> Sound {
    Sound { name, takes, group, rank, gain, jitter: 0.0, near, reach, carry: 0.0, end: reach, looped: true, most: u8::MAX }
}
const fn file(path: &'static str) -> Takes {
    Takes::Files(path, 1)
}
use Takes::{Files, Made};

pub const SOUNDS: &[Sound] = &[
    // The city's background.
    lasting("traffic", file("ambience/traffic_hum.ogg"), City, 3, 0.75, 0.0, 0.0),
    lasting("birds", file("ambience/birds_day.ogg"), City, 3, 0.6, 0.0, 0.0),
    lasting("insects", file("ambience/insects_night.ogg"), City, 3, 0.45, 0.0, 0.0),
    lasting("rain", file("ambience/rain_loop.ogg"), City, 3, 0.8, 0.0, 0.0),
    lasting("wind", Made(synth::wind), City, 3, 1.0, 0.0, 0.0),
    lasting("water", Made(synth::water), City, 3, 0.55, 0.0, 0.0),
    lasting("room_diner", Made(synth::room_diner), City, 3, 0.12, 0.0, 0.0),
    lasting("room_bank", Made(synth::room_bank), City, 3, 0.1, 0.0, 0.0),
    lasting("room_barber", Made(synth::room_barber), City, 3, 0.12, 0.0, 0.0),
    lasting("room_garage", Made(synth::room_garage), City, 3, 0.1, 0.0, 0.0),
    lasting("room_shop", Made(synth::room_shop), City, 3, 0.1, 0.0, 0.0),
    // People in the street.
    lasting("guitar_1", Made(guitar::first), Effects, 2, 0.6, 3.0, 34.0),
    lasting("guitar_2", Made(guitar::second), Effects, 2, 0.6, 3.0, 34.0),
    lasting("guitar_3", Made(guitar::third), Effects, 2, 0.6, 3.0, 34.0),
    once("clapping", Made(synth::clapping), Effects, 1, 0.35, 0.08, 2.0, 25.0),
    once("coins", Made(synth::coins), Effects, 1, 0.35, 0.05, 1.5, 15.0),
    lasting("patter", Made(synth::patter), Effects, 0, 0.35, 1.0, 9.0),
    once("thunder", Files("thunder/thunder_#.ogg", 5), City, 4, 1.0, 0.04, 100.0, 9000.0),
    // Animals.
    once("flutter", Made(animals::flutter), Effects, 1, 0.45, 0.12, 3.0, 40.0),
    once("gull", Made(animals::gull), Effects, 1, 0.4, 0.1, 8.0, 90.0),
    once("coo", Made(animals::coo), Effects, 0, 0.35, 0.08, 1.5, 14.0),
    once("bark", Made(animals::bark), Effects, 1, 0.6, 0.08, 3.0, 55.0),
    once("yelp", Made(animals::yelp), Effects, 1, 0.5, 0.06, 3.0, 40.0),
    once("hiss", Made(animals::hiss), Effects, 1, 0.45, 0.06, 1.5, 14.0),
    once("meow", Made(animals::meow), Effects, 1, 0.35, 0.08, 1.5, 18.0),
    once("purr", Made(animals::purr), Effects, 1, 0.5, 0.04, 1.0, 7.0),
    once("gator", Made(animals::gator), Effects, 2, 0.8, 0.05, 4.0, 45.0),
    once("blow", Made(animals::blow), Effects, 1, 0.6, 0.1, 5.0, 70.0),
    // Horses.
    once("hoof_soft", Made(horses::hoof_soft), Effects, 0, 0.55, 0.07, 2.5, 38.0),
    once("hoof_hard", Made(horses::hoof_hard), Effects, 0, 0.5, 0.06, 3.0, 55.0),
    once("neigh", Made(horses::neigh), Effects, 2, 0.6, 0.06, 5.0, 90.0),
    once("snort", Made(horses::snort), Effects, 1, 0.5, 0.08, 2.0, 25.0),
    once("rail", Made(horses::rail), Effects, 1, 0.7, 0.06, 3.0, 50.0),
    once("gator_bellow", Made(gators::bellow), Effects, 1, 0.8, 0.05, 8.0, 150.0),
    once("gator_snap", Made(gators::snap), Effects, 2, 0.8, 0.06, 4.0, 60.0),
    once("hatchling", Made(gators::hatchling), Effects, 1, 0.4, 0.06, 2.0, 26.0),
    once("bubbles", Made(gators::bubbles), Effects, 2, 0.6, 0.08, 3.0, 32.0),
    once("tape", Made(gators::tape), Effects, 1, 0.6, 0.04, 2.0, 18.0),
    once("moo", Made(farm::moo), Effects, 1, 0.6, 0.05, 5.0, 90.0),
    once("baa", Made(farm::baa), Effects, 1, 0.45, 0.07, 3.0, 60.0),
    once("oink", Made(farm::oink), Effects, 1, 0.5, 0.08, 2.0, 35.0),
    once("cluck", Made(farm::cluck), Effects, 0, 0.35, 0.08, 1.5, 25.0),
    once("crow", Made(farm::crow), Effects, 1, 0.5, 0.03, 6.0, 140.0),
    once("gaggle", Made(farm::gaggle), Effects, 1, 0.5, 0.07, 3.0, 60.0),
    once("donkey", Made(farm::donkey), Effects, 1, 0.5, 0.05, 5.0, 100.0),
    once("chirp", Made(birds::chirp), Effects, 0, 0.3, 0.05, 2.5, 45.0),
    once("birdsong", Made(birds::birdsong), Effects, 0, 0.32, 0.06, 3.0, 50.0),
    once("caw", Made(birds::caw), Effects, 0, 0.45, 0.05, 6.0, 95.0),
    once("hawk_cry", Made(birds::hawk_cry), Effects, 0, 0.4, 0.05, 8.0, 120.0),
    once("squawk", Made(birds::squawk), Effects, 0, 0.42, 0.05, 6.0, 90.0),
    once("quack", Made(birds::quack), Effects, 0, 0.4, 0.05, 4.0, 60.0),
    once("hoot", Made(birds::hoot), Effects, 0, 0.45, 0.02, 7.0, 80.0),
    once("chitter", Made(wildlife::chitter), Effects, 1, 0.45, 0.08, 2.0, 32.0),
    once("wild_snort", Made(wildlife::snort), Effects, 1, 0.6, 0.07, 3.0, 45.0),
    once("huff", Made(wildlife::huff), Effects, 2, 0.8, 0.05, 4.0, 60.0),
    once("crossbow", Made(woods::crossbow), Effects, 3, 0.8, 0.04, 2.0, 30.0),
    once("deer_call", Made(woods::deer_call), Effects, 1, 0.5, 0.05, 3.0, 60.0),
    once("boar_call", Made(woods::boar_call), Effects, 1, 0.5, 0.05, 3.0, 60.0),
    once("maize", Made(woods::maize), Effects, 1, 0.5, 0.06, 1.5, 20.0),
    once("croak", Made(wildlife::croak), Effects, 0, 0.4, 0.1, 2.0, 30.0),
    // The sea.
    once("whale_song", Made(sealife::whale_song), Effects, 2, 0.8, 0.05, 40.0, 420.0),
    once("whale_blow", Made(sealife::whale_blow), Effects, 2, 0.8, 0.06, 18.0, 260.0),
    once("boil", Made(sealife::boil), Effects, 1, 0.5, 0.08, 6.0, 90.0),
    once("reef_crackle", Made(sealife::reef_crackle), Effects, 0, 0.35, 0.06, 6.0, 50.0),
    once("manatee", Made(sealife::manatee), Effects, 1, 0.4, 0.08, 3.0, 35.0),
    // The zoo.
    once("trumpet", Made(zoo::trumpet), Effects, 2, 0.8, 0.05, 10.0, 160.0),
    once("roar", Made(zoo::roar), Effects, 2, 0.9, 0.04, 14.0, 230.0),
    once("grunt", Made(zoo::grunt), Effects, 1, 0.6, 0.08, 5.0, 70.0),
    once("drum", Made(zoo::drum), Effects, 1, 0.7, 0.05, 6.0, 90.0),
    once("chatter", Made(zoo::chatter), Effects, 1, 0.4, 0.1, 3.0, 40.0),
    once("bray", Made(zoo::bray), Effects, 1, 0.4, 0.1, 3.0, 50.0),
    // Engines.
    lasting("idle_a", file("cars/idle_a.ogg"), Vehicles, 1, 1.0, 4.0, 60.0),
    lasting("idle_b", file("cars/idle_b.ogg"), Vehicles, 1, 1.0, 4.0, 60.0),
    lasting("on_low", file("cars/on_low.ogg"), Vehicles, 1, 1.0, 4.0, 80.0),
    lasting("on_mid", file("cars/on_mid.ogg"), Vehicles, 1, 1.0, 4.0, 90.0),
    lasting("on_high", file("cars/on_high.ogg"), Vehicles, 1, 1.0, 4.0, 110.0),
    lasting("off_low", file("cars/off_low.ogg"), Vehicles, 1, 1.0, 4.0, 70.0),
    lasting("off_mid", file("cars/off_mid.ogg"), Vehicles, 1, 1.0, 4.0, 80.0),
    lasting("off_high", file("cars/off_high.ogg"), Vehicles, 1, 1.0, 4.0, 90.0),
    once("starter", file("cars/starter.ogg"), Vehicles, 2, 0.4, 0.02, 3.0, 35.0),
    once("shutdown", file("cars/shutdown.ogg"), Vehicles, 2, 0.35, 0.02, 3.0, 35.0),
    lasting("bike_idle", file("bikes/mc_engine_idle.ogg"), Vehicles, 1, 1.0, 4.0, 60.0),
    lasting("bike_low", file("bikes/mc_engine_low.ogg"), Vehicles, 1, 1.0, 4.0, 90.0),
    lasting("bike_high", file("bikes/mc_engine_high.ogg"), Vehicles, 1, 1.0, 4.0, 120.0),
    lasting("bike_overrun", file("bikes/mc_engine_overrun.ogg"), Vehicles, 1, 1.0, 4.0, 80.0),
    lasting("freewheel", file("bikes/cy_freewheel.wav"), Vehicles, 1, 0.7, 2.0, 18.0),
    lasting("chain", file("bikes/cy_chain.wav"), Vehicles, 1, 0.7, 2.0, 18.0),
    // Cars.
    lasting("tyre_roll", file("bikes/tyre_roll.wav"), Vehicles, 1, 0.35, 3.0, 35.0),
    lasting("brake_rub", file("bikes/brake_rub.wav"), Vehicles, 1, 0.5, 2.0, 25.0),
    lasting("skid", Made(synth::skid), Vehicles, 2, 0.55, 5.0, 90.0),
    lasting("horn_high", file("horns/horn_high.ogg"), Vehicles, 2, 0.75, 5.0, 90.0),
    lasting("horn_dual", file("horns/horn_dual.ogg"), Vehicles, 2, 0.75, 5.0, 90.0),
    lasting("horn_deep", file("horns/horn_deep.ogg"), Vehicles, 2, 0.75, 5.0, 100.0),
    once("horn_short", file("horns/horn_high.ogg"), Vehicles, 2, 0.75, 0.0, 5.0, 90.0),
    once("honk", Made(synth::honk), Vehicles, 2, 0.7, 0.03, 5.0, 90.0),
    lasting("siren", Made(synth::siren), Vehicles, 3, 0.8, 6.0, 160.0).carries(30.0, 480.0),
    lasting("car_alarm", Made(synth::car_alarm), Vehicles, 2, 0.6, 5.0, 80.0),
    lasting("rotor", Made(synth::rotor), Vehicles, 3, 1.0, 20.0, 320.0),
    lasting("rotor_far", Made(synth::rotor_far), Vehicles, 3, 0.4, 60.0, 900.0),
    lasting("propeller", Made(synth::propeller), Vehicles, 3, 0.45, 12.0, 450.0),
    // Heavy vehicles and boats: `drive::voice` picks them by the model.
    lasting("diesel", Made(synth::diesel), Vehicles, 2, 0.55, 5.0, 150.0),
    lasting("tracks", Made(synth::tracks), Vehicles, 2, 0.6, 5.0, 130.0),
    lasting("outboard", Made(synth::outboard), Vehicles, 2, 0.5, 5.0, 170.0),
    lasting("jetski", Made(synth::jetski), Vehicles, 2, 0.45, 4.0, 170.0),
    lasting("airboat", Made(synth::airboat), Vehicles, 2, 0.5, 7.0, 320.0),
    lasting("sail", Made(synth::sail), Vehicles, 1, 0.5, 4.0, 35.0),
    lasting("oars", Made(synth::oars), Vehicles, 1, 0.5, 3.0, 35.0),
    lasting("wash", Made(synth::wash), Vehicles, 1, 0.3, 4.0, 70.0),
    once("stall", Made(synth::stall), Vehicles, 4, 0.4, 0.0, 0.0, 0.0),
    once("hull", Made(synth::hull), Effects, 3, 0.85, 0.08, 4.0, 60.0),
    once("door", Made(synth::door), Vehicles, 2, 0.7, 0.05, 2.0, 25.0),
    once("burst", Made(synth::burst), Vehicles, 2, 0.8, 0.06, 4.0, 60.0),
    once("shutter", Made(synth::shutter), Effects, 2, 0.6, 0.04, 4.0, 40.0),
    once("spray", Made(synth::spray), Effects, 2, 0.5, 0.04, 3.0, 25.0),
    once("bike_crash", file("bikes/crash_impact.wav"), Effects, 3, 0.9, 0.08, 4.0, 60.0),
    once("metal_light", Files("hits/metal_light_0#.ogg", 4), Effects, 2, 0.8, 0.08, 4.0, 60.0),
    once("metal_medium", Files("hits/metal_medium_0#.ogg", 4), Effects, 3, 0.9, 0.08, 5.0, 90.0),
    once("metal_hard", Files("hits/metal_hard_0#.ogg", 4), Effects, 3, 1.0, 0.08, 6.0, 130.0),
    once("crunch", Made(synth::crunch), Effects, 3, 0.9, 0.1, 6.0, 120.0),
    // Blows and breaking things.
    once("body", Files("hits/body_0#.ogg", 4), Effects, 2, 0.9, 0.08, 2.0, 30.0),
    once("whoosh", Made(synth::whoosh), Effects, 1, 0.5, 0.1, 2.0, 18.0),
    once("stone", Files("hits/stone_0#.ogg", 4), Effects, 1, 0.6, 0.12, 2.0, 40.0),
    once("glass_large", Files("hits/glass_large_0#.ogg", 3), Effects, 2, 0.8, 0.06, 4.0, 60.0),
    once("glass_small", Files("hits/glass_small_0#.ogg", 3), Effects, 1, 0.7, 0.08, 2.0, 35.0),
    once("splash", Made(synth::splash), Effects, 2, 0.8, 0.08, 4.0, 50.0),
    once("plunge", Made(synth::plunge), Effects, 3, 0.9, 0.06, 6.0, 120.0),
    once("stroke", Made(synth::stroke), Effects, 1, 0.45, 0.12, 2.0, 30.0),
    once("drip", Made(synth::drip), Effects, 0, 0.35, 0.15, 1.0, 10.0),
    once("dive", Made(synth::dive), Effects, 2, 0.7, 0.05, 2.0, 20.0),
    once("heartbeat", Made(synth::heartbeat), Effects, 3, 0.7, 0.0, 0.0, 0.0),
    once("sonar", Made(synth::sonar), Effects, 2, 0.35, 0.0, 0.0, 0.0),
    once("hull_groan", Made(synth::hull_groan), Effects, 2, 0.8, 0.08, 6.0, 70.0),
    once("gasp", Made(synth::gasp), Effects, 2, 0.6, 0.05, 2.0, 25.0),
    lasting("swim", Made(synth::swim), Effects, 1, 0.3, 2.0, 25.0),
    lasting("underwater", Made(synth::underwater), Effects, 3, 0.28, 0.0, 0.0),
    lasting("breath_tank", Made(synth::breath_tank), Effects, 3, 0.35, 0.0, 0.0),
    once("tin_cricket", Made(synth::tin_cricket), Effects, 2, 0.4, 0.03, 3.0, 40.0),
    once("treasure", Made(synth::treasure), Effects, 4, 0.6, 0.0, 0.0, 0.0),
    once("blast", Made(synth::blast), Effects, 4, 1.0, 0.03, 15.0, 450.0).carries(90.0, 1000.0),
    lasting("fire", Made(synth::fire), Effects, 1, 0.55, 3.0, 45.0).at_most(6),
    // Music of places: a club street and a stage.
    lasting("dance", Made(synth::dance), Effects, 2, 0.5, 5.0, 85.0),
    lasting("band", Made(synth::band_plays), Effects, 2, 0.6, 9.0, 130.0),
    // Music of sequences.
    lasting("score_dawn", Made(score::dawn), Music, 4, 0.5, 0.0, 0.0),
    lasting("score_work", Made(score::work), Music, 4, 0.45, 0.0, 0.0),
    lasting("score_low", Made(score::low), Music, 4, 0.45, 0.0, 0.0),
    lasting("score_end", Made(score::end), Music, 4, 0.5, 0.0, 0.0),
    once("cannon", Made(synth::cannon), Effects, 4, 1.0, 0.03, 15.0, 450.0).carries(90.0, 1000.0),
    once("smoke", Made(synth::smoke), Effects, 2, 0.6, 0.04, 3.0, 45.0),
    // Guarded places.
    once("alarm", Made(synth::alarm), Effects, 3, 0.7, 0.0, 12.0, 260.0),
    lasting("klaxon", Made(synth::klaxon), Effects, 3, 0.7, 12.0, 260.0),
    once("safe", Made(synth::safe), Effects, 2, 0.8, 0.03, 2.0, 30.0),
    once("safe_dial", Made(synth::safe_dial), Effects, 1, 0.9, 0.06, 1.5, 10.0),
    once("whistle", Made(synth::whistle), Effects, 2, 0.5, 0.03, 3.0, 45.0),
    // Guns: `guns` gives each layer its strength at a distance.
    once("crack_pistol", Files("guns/crack_pistol_0#.ogg", 3), Effects, 3, 0.55, 0.04, 2.0, 60.0),
    once("crack_shotgun", Files("guns/crack_shotgun_0#.ogg", 3), Effects, 3, 0.55, 0.03, 2.0, 60.0),
    once("crack_rifle", Files("guns/crack_rifle_0#.ogg", 3), Effects, 3, 0.55, 0.04, 2.0, 60.0),
    once("crack_heavy", Made(synth::heavy_crack), Effects, 3, 0.6, 0.03, 2.0, 60.0),
    once("body_heavy", Made(synth::heavy_body), Effects, 3, 0.6, 0.03, 2.0, 60.0),
    once("body_pistol", Files("guns/body_pistol_0#.ogg", 3), Effects, 3, 0.55, 0.04, 2.0, 60.0),
    once("body_shotgun", Files("guns/body_shotgun_0#.ogg", 3), Effects, 3, 0.55, 0.03, 2.0, 60.0),
    once("body_rifle", Files("guns/body_rifle_0#.ogg", 3), Effects, 3, 0.55, 0.04, 2.0, 60.0),
    once("echo", Files("guns/tail_street_0#.ogg", 3), Effects, 3, 0.55, 0.04, 2.0, 60.0),
    once("slide", Files("guns/mech_slide_0#.ogg", 3), Effects, 1, 0.55, 0.05, 1.5, 14.0),
    once("pump", Files("guns/mech_pump_0#.ogg", 3), Effects, 1, 0.55, 0.05, 1.5, 14.0),
    once("carrier", Files("guns/mech_carrier_0#.ogg", 3), Effects, 1, 0.55, 0.05, 1.5, 14.0),
    once("dry_fire", Made(synth::dry_fire), Effects, 1, 0.6, 0.05, 1.5, 12.0),
    // Special weapons.
    once("silenced", Made(things::silenced), Effects, 3, 0.5, 0.05, 2.0, 60.0),
    once("stun", Made(things::stun), Effects, 3, 0.5, 0.06, 2.0, 60.0),
    once("flare_shot", Made(things::flare_shot), Effects, 3, 0.6, 0.05, 2.0, 60.0),
    lasting("flare", Made(things::flare), Effects, 1, 0.4, 2.0, 35.0).at_most(3),
    once("fuse", Made(things::fuse), Effects, 3, 0.6, 0.02, 2.0, 22.0).at_most(3),
    // Rescue.
    lasting("siren_hospital", Made(things::siren_hospital), Vehicles, 3, 0.75, 6.0, 160.0).carries(30.0, 480.0),
    lasting("siren_fire", Made(things::siren_fire), Vehicles, 3, 0.8, 6.0, 160.0).carries(30.0, 480.0),
    lasting("beeper", Made(things::beeper), Vehicles, 2, 0.4, 4.0, 60.0).at_most(2),
    lasting("hose", Made(things::hose), Effects, 1, 0.5, 4.0, 55.0).at_most(3),
    once("clang", Made(things::clang), Effects, 2, 0.6, 0.06, 2.5, 35.0).at_most(4),
    once("winch", Made(things::winch), Effects, 2, 0.5, 0.03, 4.0, 45.0).at_most(2),
    once("medkit", Made(things::medkit), Effects, 2, 0.55, 0.04, 2.0, 15.0).at_most(2),
    // In the hand and at the table.
    once("pickup", Made(things::pickup), Effects, 2, 0.7, 0.06, 2.0, 15.0).at_most(2),
    once("cuffs", Made(things::cuffs), Effects, 2, 0.8, 0.04, 2.0, 18.0).at_most(2),
    once("camera_shutter", Made(things::camera_shutter), Effects, 4, 0.6, 0.04, 0.0, 0.0).at_most(3),
    once("rustle", Made(things::rustle), Effects, 2, 0.6, 0.08, 2.0, 15.0).at_most(3),
    lasting("meal", Made(things::meal), Effects, 0, 0.3, 1.2, 9.0).at_most(2),
    // Games.
    once("cast", Made(things::cast), Effects, 2, 0.6, 0.05, 2.0, 25.0).at_most(2),
    once("plop", Made(things::plop), Effects, 2, 0.6, 0.08, 4.0, 45.0).at_most(3),
    once("reel", Made(things::reel), Effects, 1, 0.6, 0.05, 2.0, 16.0).at_most(3),
    once("ball", Made(things::ball), Effects, 1, 0.65, 0.06, 3.0, 45.0).at_most(4),
    once("rim", Made(things::rim), Effects, 2, 0.6, 0.05, 4.0, 50.0).at_most(3),
    once("net", Made(things::net), Effects, 2, 0.6, 0.05, 4.0, 25.0).at_most(2),
    once("putt", Made(things::putt), Effects, 2, 0.6, 0.05, 2.0, 25.0).at_most(3),
    once("cup", Made(things::cup), Effects, 2, 0.6, 0.03, 3.0, 25.0).at_most(2),
    once("air_rifle", Made(things::air_rifle), Effects, 2, 0.6, 0.04, 3.0, 45.0).at_most(3),
    once("plate", Made(things::plate), Effects, 2, 0.7, 0.05, 12.0, 70.0).at_most(4),
    once("arcade_good", Made(things::arcade_good), Effects, 2, 0.5, 0.0, 1.5, 12.0).at_most(3),
    once("arcade_bad", Made(things::arcade_bad), Effects, 2, 0.5, 0.0, 1.5, 12.0).at_most(2),
    once("arcade_level", Made(things::arcade_level), Effects, 2, 0.5, 0.0, 1.5, 12.0).at_most(2),
    once("arcade_crash", Made(things::arcade_crash), Effects, 2, 0.5, 0.0, 1.5, 12.0).at_most(2),
    // The beach.
    once("volley", Made(things::volley), Effects, 1, 0.6, 0.08, 3.0, 45.0).at_most(3),
    once("rocket", Made(things::rocket), Effects, 2, 0.6, 0.08, 10.0, 220.0).at_most(4),
    once("firework", Made(things::firework), Effects, 3, 0.9, 0.08, 25.0, 420.0).carries(60.0, 800.0).at_most(5),
    lasting("big_wheel", Made(things::big_wheel), Effects, 1, 0.35, 8.0, 70.0).at_most(2),
    // Public transport.
    once("bus_door", Made(things::bus_door), Vehicles, 2, 0.6, 0.04, 3.0, 35.0).at_most(3),
    once("bus_bell", Made(things::bus_bell), Vehicles, 2, 0.4, 0.02, 2.0, 12.0).at_most(2),
    lasting("tram", Made(things::tram), Vehicles, 1, 0.45, 8.0, 90.0).at_most(3),
    once("tram_door", Made(things::tram_door), Vehicles, 2, 0.5, 0.03, 4.0, 35.0).at_most(3),
    lasting("lift", Made(things::lift_hum), Effects, 1, 0.4, 2.0, 14.0).at_most(1),
    once("lift_bell", Made(things::lift_bell), Effects, 2, 0.45, 0.0, 2.5, 22.0).at_most(2),
    once("knock", Made(things::knock), Effects, 2, 0.6, 0.04, 2.0, 25.0).at_most(1),
    once("ferry_horn", Made(things::ferry_horn), Vehicles, 2, 0.7, 0.02, 15.0, 350.0).carries(40.0, 700.0).at_most(1),
    lasting("bike_bell", Made(things::bike_bell), Vehicles, 2, 0.5, 3.0, 45.0).at_most(3),
    // The wetland.
    lasting("frogs", Made(things::frogs), Effects, 1, 0.4, 6.0, 60.0).at_most(3),
    // Feet.
    once("step_stone", Files("steps/concrete_0#.ogg", 6), Effects, 0, 0.5, 0.08, 1.5, 22.0),
    once("step_grass", Files("steps/grass_0#.ogg", 6), Effects, 0, 0.5, 0.08, 1.5, 18.0),
    once("step_metal", Files("steps/metal_0#.ogg", 4), Effects, 0, 0.45, 0.08, 1.5, 24.0),
    once("step_wet", Made(synth::wet_step), Effects, 0, 0.35, 0.12, 1.5, 18.0),
    once("step_wood", Made(synth::wood_step), Effects, 0, 0.5, 0.1, 1.5, 24.0),
    // Police.
    once("scanner", Made(synth::scanner), Effects, 2, 0.39, 0.03, 0.0, 0.0),
    once("police_whistle", Made(synth::pea_whistle), Effects, 2, 0.67, 0.04, 4.0, 70.0),
    // Menus and messages.
    once("click", Made(synth::click), Effects, 4, 0.4, 0.0, 0.0, 0.0),
    once("accept", Made(synth::accept), Effects, 4, 0.5, 0.0, 0.0, 0.0),
    once("back", Made(synth::back), Effects, 4, 0.5, 0.0, 0.0, 0.0),
    once("denied", Made(synth::denied), Effects, 4, 0.6, 0.0, 0.0, 0.0),
    once("cash", Made(synth::cash), Effects, 4, 0.5, 0.0, 0.0, 0.0),
    once("chime", Made(synth::chime), Effects, 4, 0.5, 0.0, 0.0, 0.0),
    once("won", Made(synth::won), Effects, 4, 0.7, 0.0, 0.0, 0.0),
    once("lost", Made(synth::lost), Effects, 4, 0.7, 0.0, 0.0, 0.0),
    once("phone", Made(synth::phone), Effects, 4, 0.5, 0.0, 0.0, 0.0),
    once("static", Made(synth::radio_static), Music, 4, 0.16, 0.0, 0.0, 0.0),
    once("jingle", Made(synth::jingle), Music, 4, 0.4, 0.0, 0.0, 0.0),
];

/// Other lanes choose their names without knowing this table, so a name also matches when one of its words begins like one of
/// these. The first line that fits wins; the more special words come first.
const WORDS: &[(&[&str], &str)] = &[
    (&["dry", "empty", "misfire"], "dry_fire"),
    (&["cannon", "howitzer"], "cannon"),
    (&["mounted", "turret", "minigun"], "crack_heavy"),
    (&["pump"], "pump"),
    (&["shotgun"], "crack_shotgun"),
    (&["rifle"], "crack_rifle"),
    (&["pistol", "gun", "shot"], "crack_pistol"),
    (&["dial"], "safe_dial"),
    (&["reload", "magazine", "clip", "holster", "equip", "draw", "weapon", "shell", "lockpick", "switch"], "slide"),
    (&["whistle"], "whistle"),
    (&["denied", "deny", "error", "refuse", "locked", "invalid"], "denied"),
    (&["garage", "shutter"], "shutter"),
    (&["tyre", "tire", "burst"], "burst"),
    (&["paint"], "spray"),
    (&["door", "lock", "unlock", "trunk", "boot"], "door"),
    (&["starter", "ignition", "engine"], "starter"),
    (&["phone", "ring"], "phone"),
    (&["scanner", "police", "dispatch"], "scanner"),
    (&["fail", "wasted", "busted", "lost"], "lost"),
    (&["passed", "won", "success", "complete"], "won"),
    (&["cash", "money", "coin", "buy", "sell", "purchase", "register", "till", "pay"], "cash"),
    (&["mission", "notice", "checkpoint", "goal", "objective", "message", "stars", "repair"], "chime"),
    (&["cancel", "close", "back"], "back"),
    (&["accept", "confirm", "select", "choose", "open", "save"], "accept"),
    (&["menu", "move", "hover", "tick", "blinker", "turn"], "click"),
    (&["radio"], "static"),
    (&["explo", "boom"], "blast"),
    (&["window", "windscreen"], "glass_large"),
    (&["glass", "bottle", "lamp"], "glass_small"),
    (&["ricochet", "concrete", "brick"], "stone"),
    (&["swing", "swish", "miss", "throw", "hold", "grab", "fire"], "whoosh"),
    (&["punch", "kick", "fist", "flesh", "melee", "thud", "hit"], "body"),
    (&["chain", "coupling"], "clang"),
    (&["block", "bat", "metal", "wrench"], "metal_light"),
    (&["crash"], "crunch"),
    (&["water"], "splash"),
    (&["dive", "bubble"], "dive"),
    (&["swim", "oar", "wade"], "stroke"),
    (&["drip", "leak"], "drip"),
    (&["breath", "cough"], "gasp"),
    (&["boat"], "hull"),
    (&["horn", "car"], "honk"),
    (&["alarm", "klaxon"], "alarm"),
    (&["step", "foot", "land"], "step_stone"),
];

pub fn sound(name: &str) -> Option<&'static Sound> {
    SOUNDS.iter().find(|s| s.name == name)
}

/// The sound of a `PlaySound`: by its name in the table, else by the words in it. A lasting sound comes last, as it cannot be
/// played once: "water" is a splash, not the lake.
pub fn find(name: &str) -> Option<&'static Sound> {
    let once = |name: &str| sound(name).filter(|s| !s.looped);
    let lower = name.to_ascii_lowercase();
    let parts: Vec<&str> = lower.split(|c: char| !c.is_alphabetic()).collect();
    let fits = |words: &[&str]| words.iter().any(|w| parts.iter().any(|p| p.starts_with(w)));
    once(name)
        .or_else(|| WORDS.iter().find(|(words, _)| fits(words)).and_then(|(_, to)| once(to)))
        .or_else(|| parts.iter().find_map(|p| once(p)))
        .or_else(|| sound(name))
}

impl Sound {
    const fn carries(self, carry: f32, end: f32) -> Sound {
        Sound { carry, end, ..self }
    }
    const fn at_most(self, most: u8) -> Sound {
        Sound { most, ..self }
    }

    /// The files, relative to `assets/sound/`.
    pub fn files(&self) -> Vec<String> {
        match self.takes {
            Files(path, takes) => (1..=takes).map(|n| path.replace('#', &n.to_string())).collect(),
            Made(_) => vec![],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{collections::HashSet, fs, path::Path};

    #[test]
    fn every_name_is_known_once_and_other_names_find_a_sound() {
        let names: HashSet<_> = SOUNDS.iter().map(|s| s.name).collect();
        assert_eq!(names.len(), SOUNDS.len());
        for (_, to) in WORDS {
            assert!(sound(to).is_some_and(|s| !s.looped), "{to}");
        }
        for (asked, found) in [
            ("door", "door"),
            ("car_door_close", "door"),
            ("weapon-reload", "slide"),
            ("mission_passed", "won"),
            ("bat_swing", "whoosh"),
            // Combat's names.
            ("weapon_draw", "slide"),
            ("reload_out", "slide"),
            ("reload_in", "slide"),
            ("shell_in", "slide"),
            ("dry_fire", "dry_fire"),
            ("whoosh", "whoosh"),
            ("punch", "body"),
            ("hit_blunt", "body"),
            ("hit_blade", "body"),
            ("block", "metal_light"),
            ("hold", "whoosh"),
            ("splash", "splash"),
            ("cash", "cash"),
            ("pickup", "pickup"),
            // Those of vehicles, economy, missions and the HUD.
            ("tyre_burst", "burst"),
            ("fire_start", "whoosh"),
            ("water", "splash"),
            ("garage-door", "shutter"),
            ("spray", "spray"),
            ("wrench", "metal_light"),
            ("till", "cash"),
            ("glass", "glass_small"),
            ("horn", "honk"),
            ("mission", "chime"),
            ("mission_failed", "lost"),
            ("checkpoint", "chime"),
            ("notice", "chime"),
            ("tick", "click"),
            ("menu.choose", "accept"),
            ("menu_accept", "accept"),
            ("menu.back", "back"),
            ("cuffs", "cuffs"),
            ("big_thunder", "thunder"),
            ("siren", "siren"),
            // Water, air, army and hideouts.
            ("gasp", "gasp"),
            ("switch", "slide"),
            ("stone", "stone"),
            ("whistle", "whistle"),
            ("propeller", "propeller"),
            ("car_alarm", "honk"),
            ("alarm", "alarm"),
            ("safe", "safe"),
            ("mounted_gun", "crack_heavy"),
            ("smoke", "smoke"),
            ("menu.move", "click"),
            ("menu-move", "click"),
            ("menu-denied", "denied"),
            ("Glass_Break", "glass_small"),
            ("explosion", "blast"),
            ("punch_hit", "body"),
            // Rescue, the camera and the beach.
            ("chain", "clang"),
            ("clang", "clang"),
            ("camera_shutter", "camera_shutter"),
            ("rim", "rim"),
            ("firework", "firework"),
            ("bus_door", "bus_door"),
        ] {
            assert_eq!(find(asked).map(|s| s.name), Some(found), "{asked}");
        }
        assert!(find("zzz").is_none());
    }

    #[test]
    fn what_many_could_do_at_once_is_limited() {
        assert!(SOUNDS.iter().all(|s| s.most > 0));
        // Even with every one of them at its limit the engines, shots and voices of the city keep more than a few of the 40.
        let crowd = ["flare", "meal", "hose", "fire", "volley", "firework", "rocket", "tram"];
        let most: u32 = crowd.iter().map(|n| sound(n).unwrap().most as u32).sum();
        assert!(most < crate::stage::VOICES as u32 * 3 / 4, "{most}");
    }

    /// A sum of loud tones that is cut at 1 has a flat top, which is heard as a crackle.
    #[test]
    fn no_new_sound_has_its_tops_cut_off() {
        let new: Vec<_> = SOUNDS.iter().skip_while(|s| s.name != "silenced").take_while(|s| s.name != "step_stone").collect();
        assert!(new.len() > 35 && new.last().unwrap().name == "frogs");
        for s in new {
            let Made(make) = s.takes else { panic!("{} is a file", s.name) };
            let wave = make();
            let peak = wave.iter().fold(0.0f32, |p, x| p.max(x.abs()));
            assert!(wave.windows(3).all(|w| w.iter().any(|x| x.abs() < peak)), "{}: cut at {peak}", s.name);
            assert!(wave[0].abs() < 0.01 || s.looped, "{} begins with a click", s.name);
        }
    }

    /// Reads the other crates and the game itself: a name that finds nothing is silence, and nobody notices.
    #[test]
    fn whatever_the_game_asks_for_has_a_sound() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let (mut once, mut lasting, mut folders) = (HashSet::new(), HashSet::new(), vec![root.join("src"), root.join("crates")]);
        while let Some(folder) = folders.pop() {
            for path in fs::read_dir(folder).unwrap().map(|e| e.unwrap().path()) {
                let name = path.file_name().unwrap().to_string_lossy().into_owned();
                if name.contains("test") || name == "oc-sound" || name == "target" {
                    continue;
                }
                if path.is_dir() {
                    folders.push(path);
                } else if name.ends_with(".rs") {
                    let text = fs::read_to_string(&path).unwrap();
                    let asked = |before: &str, names: &mut HashSet<String>| {
                        names.extend(text.split(before).skip(1).filter_map(|rest| rest.split('"').next()).map(String::from));
                    };
                    for before in ["Sound { name: \"", "noise(\"", ".sound(\"", ".play(\"", "click(\""] {
                        asked(before, &mut once);
                    }
                    // The voices of the zoo, the farm and the birds stand in tables.
                    if let Some((_, voices)) =
                        text.split_once("fn voice(").filter(|_| path.to_string_lossy().contains("oc-zoo") || name == "herd.rs")
                    {
                        once.extend(voices.split("=> (\"").skip(1).filter_map(|rest| rest.split('"').next()).map(String::from));
                    }
                    if name == "kinds.rs" && path.to_string_lossy().contains("oc-birds") {
                        asked("], (\"", &mut once);
                    }
                    asked("Hum { sound: \"", &mut lasting);
                    // The engines of the boats.
                    if text.contains("Drone { sound, volume, pitch }") {
                        ["Outboard", "Jet", "Airprop", "Inboard", "Sail", "Oars"]
                            .iter()
                            .for_each(|drive| asked(&format!("Drive::{drive} => (\""), &mut lasting));
                    }
                }
            }
        }
        // The birds without a voice.
        once.remove("");
        let silent: Vec<_> = once.iter().filter(|n| find(n).is_none_or(|s| s.looped)).collect();
        assert!(silent.is_empty(), "nothing is heard for {silent:?}");
        let silent: Vec<_> = lasting.iter().filter(|n| sound(n).is_none_or(|s| !s.looped)).collect();
        assert!(silent.is_empty(), "nothing hums for {silent:?}");
        assert!(
            ["cannon", "plunge", "trumpet", "donkey", "hoot", "moo"].iter().all(|n| once.contains(*n))
                && lasting.contains("rotor")
                && lasting.len() >= 8,
            "{once:?} {lasting:?}"
        );
    }

    /// A sound that nobody plays is work and memory for nothing.
    #[test]
    fn no_sound_lies_idle() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut folders = vec![root.join("src"), root.join("crates"), root.join("assets/scenes")];
        let mut idle: HashSet<&str> = SOUNDS.iter().map(|s| s.name).collect();
        // Those that are meant when somebody says it in other words.
        idle.retain(|name| !WORDS.iter().any(|(_, to)| to == name));
        while let Some(folder) = folders.pop() {
            for path in fs::read_dir(folder).unwrap().map(|e| e.unwrap().path()) {
                let name = path.file_name().unwrap().to_string_lossy().into_owned();
                if path.is_dir() {
                    if name != "tests" && name != "examples" && name != "target" {
                        folders.push(path);
                    }
                } else if name.ends_with(".json")
                    || name.ends_with(".rs") && !name.contains("test") && !path.ends_with("oc-sound/src/table.rs")
                {
                    let text = fs::read_to_string(&path).unwrap();
                    let said = text
                        .lines()
                        .filter(|line| !line.trim_start().starts_with("//"))
                        .flat_map(|line| line.split('"').skip(1).step_by(2));
                    said.for_each(|word| _ = idle.remove(word));
                }
            }
        }
        assert!(idle.is_empty(), "nobody plays {idle:?}");
    }

    /// The music of the sequences and what is heard in them, from their files.
    #[test]
    fn every_sequence_has_music_and_known_sounds() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/scenes");
        let mut played = HashSet::new();
        for path in fs::read_dir(folder).unwrap().map(|e| e.unwrap().path()).filter(|p| p.extension().is_some_and(|e| e == "json")) {
            let scene: serde_json::Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
            let music = scene["music"].as_str().unwrap_or_else(|| panic!("{path:?} is silent"));
            assert!(sound(music).is_some_and(|s| s.looped && s.group == Music), "{path:?}: {music}");
            played.insert(music.to_owned());
            let noises = scene["shots"].as_array().into_iter().flatten().filter_map(|shot| shot["sounds"].as_array()).flatten();
            for noise in noises.filter_map(|n| n[1].as_str()) {
                assert!(find(noise).is_some_and(|s| !s.looped), "{path:?}: {noise}");
            }
        }
        assert!(crate::score::NAMES.iter().all(|name| played.contains(*name)), "{played:?}");
    }

    /// How far things carry, in metres: what is dangerous or big further than what is small.
    #[test]
    fn everything_carries_as_far_as_it_should() {
        for (name, least, most) in [
            ("siren", 400.0, 600.0),
            ("siren_hospital", 400.0, 600.0),
            ("siren_fire", 400.0, 600.0),
            ("beeper", 40.0, 100.0),
            ("rotor", 250.0, 450.0),
            ("rotor_far", 700.0, 1200.0),
            ("propeller", 350.0, 700.0),
            ("ferry_horn", 500.0, 900.0),
            ("diesel", 100.0, 250.0),
            ("outboard", 100.0, 250.0),
            ("jetski", 100.0, 250.0),
            ("airboat", 200.0, 450.0),
            ("sail", 20.0, 60.0),
            ("oars", 20.0, 60.0),
            ("tram", 60.0, 150.0),
            ("car_alarm", 60.0, 150.0),
            ("roar", 150.0, 300.0),
            ("whale_song", 250.0, 500.0),
            ("donkey", 60.0, 150.0),
            ("meow", 10.0, 30.0),
            ("cuffs", 8.0, 30.0),
        ] {
            let end = sound(name).unwrap().end;
            assert!((least..=most).contains(&end), "{name} is heard up to {end} m");
        }
    }

    #[test]
    fn every_file_is_used_and_every_name_has_its_files() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/sound");
        let mut wanted: HashSet<String> = SOUNDS.iter().flat_map(|s| s.files()).collect();
        wanted.extend(crate::radio::stations().iter().flat_map(|s| s.tracks.iter().map(|t| format!("radio/{}", t.file))));
        for s in crate::radio::stations() {
            let host = crate::hosts::host(&s.id).unwrap();
            wanted.extend([format!("radio/{}", s.bed), format!("radio/{}", host.file)]);
        }
        let voices: serde_json::Value = serde_json::from_str(include_str!("../../../assets/sound/voices/lines.json")).unwrap();
        let strips = voices["voices"].as_array().unwrap().iter().flat_map(|v| v["strips"].as_array().unwrap());
        wanted.extend(strips.map(|s| s["file"].as_str().unwrap().to_string()));
        let (mut found, mut bytes, mut folders) = (HashSet::new(), 0, vec![root.clone()]);
        while let Some(folder) = folders.pop() {
            for entry in fs::read_dir(folder).unwrap().map(Result::unwrap) {
                let path = entry.path();
                if path.is_dir() {
                    folders.push(path);
                    continue;
                }
                bytes += entry.metadata().unwrap().len();
                if path.extension().is_some_and(|e| e == "ogg" || e == "wav") {
                    found.insert(path.strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/"));
                }
            }
        }
        assert_eq!(wanted.difference(&found).collect::<Vec<_>>(), Vec::<&String>::new(), "missing");
        assert_eq!(found.difference(&wanted).collect::<Vec<_>>(), Vec::<&String>::new(), "unused");
        assert!(bytes < 40_000_000, "{bytes}");
    }

    #[test]
    fn made_sounds_are_loud_enough_and_clean() {
        for s in SOUNDS {
            let Made(make) = s.takes else { continue };
            let wave = make();
            let peak = wave.iter().fold(0.0f32, |p, x| p.max(x.abs()));
            let middle = wave.iter().sum::<f32>() / wave.len() as f32;
            assert!(wave.iter().all(|x| x.is_finite()) && (0.15..=1.0).contains(&peak), "{}: peak {peak}", s.name);
            assert!(middle.abs() < 0.05, "{}: offset {middle}", s.name);
            if s.looped {
                // The step over the seam is no bigger than the steps inside.
                let inside = wave.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
                assert!((wave[0] - wave[wave.len() - 1]).abs() <= inside * 1.05, "{}", s.name);
            } else {
                assert!(wave[wave.len() - 1].abs() < 0.03, "{} ends in a click", s.name);
            }
        }
    }
}
