//! Low-poly people: shapes, clothes, poses and falls.
//!
//! `looks` picks a person from role and seed, `body` sews it with `sculpt`, `props` makes what it holds. `figure` moves it: legs
//! from `gait`, arms and back from `acts`, strokes from `swim`, a fall from `limp`, all on the skeleton of `rig`. `pastime` is what
//! they do and hold while nothing happens.

pub mod acts;
pub mod body;
pub mod figure;
pub mod gait;
pub mod limp;
pub mod looks;
pub mod pastime;
#[cfg(feature = "game")]
pub mod plugin;
pub mod props;
pub mod rig;
pub mod sculpt;
pub mod swim;
#[cfg(feature = "game")]
pub mod wants;
