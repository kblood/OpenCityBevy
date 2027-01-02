//! The people in the street and what they do.
//!
//! Plain rules: [`streets`] is where they walk, [`lights`] when they cross, [`temper`] who they are, [`mind`] one person's
//! thoughts, [`crowd`] all of them together with witnesses and hold-ups, [`meet`] who is beside the player, [`trouble`] what they all keep away from, [`population`] how
//! many there are, [`thief`] who steals a car. The plugin feeds them the world and passes on what they do.

pub mod crowd;
pub mod lights;
pub mod meet;
pub mod mind;
pub mod population;
pub mod streets;
pub mod temper;
pub mod thief;
pub mod trouble;
pub mod witness;

#[cfg(feature = "game")]
pub mod plugin;
#[cfg(feature = "game")]
pub mod wants;

#[cfg(test)]
mod tests;
