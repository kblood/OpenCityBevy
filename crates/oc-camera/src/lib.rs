//! The camera in the player's phone, the city's feed "Windowsill", and photo mode.
//!
//! The rules are plain and know no Bevy: [`snap`] is a small picture and its PNG file, [`album`] the pictures the player kept,
//! [`scene`] what is in a picture and what it is worth, [`lines`] every text, [`feed`] who posts what and when, [`draw`] the
//! pictures strangers post, [`pose`] where the free camera may go, [`app`] the pages on the phone, [`people`] who minds being
//! filmed and who films. `plugin` joins them to the game.

pub mod album;
pub mod app;
pub mod draw;
pub mod feed;
pub mod lines;
pub mod luck;
pub mod people;
#[cfg(feature = "game")]
pub mod plugin;
pub mod pose;
pub mod scene;
pub mod snap;
#[cfg(feature = "game")]
pub mod wants;
