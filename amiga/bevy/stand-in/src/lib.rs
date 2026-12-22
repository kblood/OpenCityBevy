//! Bevy without its renderer, under Bevy's name, so that the game's crates compile as they are. See `STUDY.md`.
//!
//! With `scene`, meshes, images and handles are Bevy's own data types. What a renderer or a sound device would do is
//! here only as names: the plugins say nothing and draw nothing. A back end reads the same components from the world.
#![cfg_attr(not(feature = "scene"), no_std)]

pub use real::*;

#[cfg(feature = "scene")]
pub mod audio;
#[cfg(feature = "scene")]
pub mod pbr;
#[cfg(feature = "scene")]
pub mod render;
#[cfg(feature = "scene")]
pub mod shader;

pub mod prelude {
    #[cfg(feature = "scene")]
    pub use crate::{
        audio::{AudioPlayer, AudioSource, Decodable},
        pbr::{Material, MaterialPlugin, MeshMaterial3d, StandardMaterial},
    };
    #[cfg(not(feature = "scene"))]
    pub use log::{debug, error, info, trace, warn};
    pub use real::prelude::*;
}
