//! The birds of the city and of the country round it: small ones in the trees and on the wires, crows at the bins, parrots,
//! ducks and swans on the lake, waders, divers, hunters and travellers, and what one can do with them. The pigeons, gulls,
//! pelicans and herons are those of `oc-animals`.
//!
//! The rules need no engine. The feature `game` adds `plugin`, which joins them to Bevy.

pub mod aviary;
pub mod batch;
pub mod bird;
pub mod book;
pub mod flock;
pub mod frame;
pub mod kinds;
pub mod model;
pub mod places;
#[cfg(feature = "game")]
pub mod plugin;
pub mod pose;
pub mod sky;
pub mod story;
#[cfg(test)]
mod tests;
pub mod wants;
pub mod water;
