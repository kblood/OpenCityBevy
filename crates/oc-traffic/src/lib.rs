//! Traffic: lanes, signals, drivers and queues.
//!
//! The rules know nothing of Bevy: [`graph`] reads the lanes, [`signals`] runs the lights, [`street`] drives the cars,
//! [`trouble`] is what they keep away from, [`temper`] and [`pilot`] say what happens after a hit,
//! [`getaway`] what a car thief does at the wheel, [`lot`] how cars get into car parks and out again. `plugin` joins them to the game.

mod cells;
pub mod dice;
pub mod fleet;
pub mod follow;
pub mod getaway;
pub mod graph;
pub mod law;
pub mod lot;
pub mod pilot;
#[cfg(feature = "game")]
pub mod plugin;
pub mod signals;
pub mod street;
pub mod temper;
#[cfg(test)]
mod test_town;
pub mod trouble;
pub mod turn;
pub mod wants;
