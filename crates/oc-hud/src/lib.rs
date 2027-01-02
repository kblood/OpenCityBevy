//! The HUD, the maps, the menus and the key bindings. Everything but `plugin` and `wants` is plain rules and drawing without an
//! engine: the picture is painted in software into a [`canvas::Canvas`], so that every screen can be looked at as a file.

pub mod auto;
pub mod bindings;
pub mod canvas;
pub mod city_map;
pub mod feed;
pub mod film;
pub mod finder;
pub mod gps;
pub mod handset;
pub mod latch;
#[cfg(feature = "game")]
pub mod one_ring;
pub mod pages;
pub mod party;
pub mod ring;
pub mod settings;
pub mod tips;
pub mod view;

#[cfg(feature = "game")]
pub mod devices;
#[cfg(feature = "game")]
pub mod plugin;
#[cfg(feature = "game")]
pub mod wants;
