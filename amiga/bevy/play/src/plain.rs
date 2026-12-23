//! What a slow machine does without. The game's systems are left out by name, as if the lines that add them were not there; what
//! they would fill stays empty. Only things that this renderer never draws are in the list.

use bevy::prelude::*;
use oc_air::plugin::Hangar;
use oc_contract::Town;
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

/// The boxes of the houses as they were exported, 12 MB: the walls and the maps are made of them in the first turn of a new city,
/// and nobody looks at them again.
pub fn forget(mut town: ResMut<Town>, mut turns: Local<u32>) {
    if town.is_changed() {
        *turns = 0;
    }
    *turns = turns.saturating_add(1);
    // It came in the middle of the first of them, so in the second everybody has seen it. While somebody still holds the city it
    // is tried again.
    if (2..u32::MAX).contains(&*turns)
        && let Some(city) = Arc::get_mut(&mut town.bypass_change_detection().city)
    {
        city.tiles.iter_mut().for_each(|t| t.boxes = Vec::new());
        *turns = u32::MAX;
    }
}
