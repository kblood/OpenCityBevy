//! Alligators in the wetland's fresh water and in the park lake, crocodiles in the salt mangroves and at the islands.
//!
//! They lie in the sun, slide in, and float with their eyes and backs showing. Whoever stands or swims too near is warned first,
//! always: bubbles, birds that fly up, a hiss and an open mouth. Only then comes a short lunge. A trapper in the village on stilts
//! pays for strays that are brought back alive, and for counting eyes at night.
//!
//! [`places`] says where they live, [`mind`] what one does, [`pack`] keeps all of them, [`tasks`] is the trapper's work, and
//! [`model`] has their shapes, which other crates may use as well.

pub mod draw;
pub mod mind;
pub mod model;
pub mod pack;
pub mod places;
#[cfg(feature = "game")]
pub mod plugin;
pub mod tasks;
#[cfg(test)]
mod tests;
pub mod wants;
