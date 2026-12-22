//! Fuel. What the player drives has a tank: it lasts a long evening, a small gauge shows it, and when it is empty the engine stops.
//! The twelve filling stations of the city fill it for a fair price, and sell a can for a car that stopped elsewhere. A pump that is
//! shot burns and blows up as a car does.
//!
//! Bicycles, horses, boats and aircraft have no tank here, and nobody's but the player's is ever counted: the traffic never runs dry.
//!
//! Without the feature `game` it is plain rules: [`tank`] knows what a model uses, [`stations`] where the pumps are, [`serve`] how
//! one is filled and paid for, and [`fire`] what becomes of a pump that is hit.

pub mod fire;
#[cfg(feature = "game")]
pub mod plugin;
pub mod serve;
pub mod stations;
pub mod tank;
#[cfg(feature = "game")]
pub mod wants;

#[cfg(test)]
mod tests;
