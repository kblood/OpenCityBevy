//! What a slow machine does without. The game's systems are left out by name, as if the lines that add them were not there; what
//! they would fill stays empty. Only things that this renderer never draws are in the list.

use bevy::prelude::*;
use oc_air::plugin::Hangar;
use oc_water::plugin::Yard;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering::Relaxed},
};

/// Whole crates, and what joins them to the game. With the feature `slim` they are not in the program either: `gone` in
/// `bevy/ecs/src/schedule/config.rs` has the same list.
const CRATES: [&str; 11] = ["animals", "birds", "farm", "gators", "horses", "hunting", "rewatch", "scenes", "sealife", "wildlife", "zoo"];

/// Set before the game is put together when you play yourself: nobody then asks for the statistics of the tests.
pub static OWN: AtomicBool = AtomicBool::new(false);

/// For `bevy::ecs::schedule::leave_out`.
pub fn out(name: &'static str) -> bool {
    if name == "opencity_bevy::headless::watch" {
        return OWN.load(Relaxed);
    }
    // Where things stand in Bevy's own way of saying it, and whether its camera sees them.
    if name.starts_with("bevy_transform::systems::") || name.starts_with("bevy_camera::visibility::") {
        return true;
    }
    let rest = name.strip_prefix("oc_").or_else(|| name.strip_prefix("opencity_bevy::join::"));
    rest.and_then(|r| r.split("::").next()).is_some_and(|c| CRATES.contains(&c))
}

/// Drops the shapes and skins of boats and aircraft: here they are drawn as boxes.
pub fn strip(world: &mut World) {
    if let Some(models) = world.get_resource_mut::<Hangar>().as_mut().and_then(|h| Arc::get_mut(&mut h.0)) {
        models.iter_mut().for_each(|m| m.parts = Vec::new());
    }
    if let Some(kinds) = world.get_resource_mut::<Yard>().as_mut().and_then(|y| Arc::get_mut(&mut y.0)) {
        for kind in kinds {
            kind.skin = Vec::new();
            kind.model.parts.iter_mut().for_each(|p| p.vertices = Vec::new());
        }
    }
}
