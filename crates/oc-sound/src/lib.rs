//! Sound, city ambience and radio.
//!
//! The way of a sound: a fact of the game becomes a name from [`table`], [`stage`] keeps the voices, limits them and works out
//! with [`mix`] how loud each is where the player stands, and [`desk`] mixes them to stereo in our own code. Only the last step
//! needs a sound device, so everything can be tested in silence.

pub mod ambience;
pub mod animals;
pub mod birds;
pub mod desk;
pub mod drive;
pub mod farm;
pub mod gators;
pub mod guitar;
pub mod guns;
pub mod horses;
pub mod hosts;
pub mod mix;
pub mod radio;
pub mod score;
pub mod sealife;
pub mod stage;
pub mod steps;
pub mod synth;
pub mod table;
pub mod wants;
pub mod wildlife;
pub mod woods;
pub mod zoo;

#[cfg(feature = "game")]
pub mod plugin;
#[cfg(feature = "game")]
pub mod voices;
