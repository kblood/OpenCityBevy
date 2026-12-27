//! Water, swimming, diving and boats.
//!
//! The rules need no engine: [`water`] says where the water is and how it moves, [`swim`] moves a person in it, [`boat`] a boat on
//! it, [`berths`] where boats lie and go, [`deep`] what lies on the bed and is worth a dive, [`cleft`] the deepest
//! place and what leads there, [`gear`] what a diver buys, [`beasts`] what bites there.
//! [`wants`] is what other lanes take from here. The `game` feature adds the Bevy plugin.

pub mod aboard;
pub mod beasts;
pub mod berths;
pub mod boat;
pub mod cleft;
pub mod deep;
pub mod gear;
pub mod mesh;
pub mod pilot;
pub mod seabed;
pub mod swim;
pub mod wants;
pub mod water;

#[cfg(feature = "game")]
pub mod plugin;

#[cfg(test)]
mod tests;
