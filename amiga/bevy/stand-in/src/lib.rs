//! Bevy without its renderer, under Bevy's name, so that the game's crates compile as they are. See `STUDY.md`.
//!
//! With `scene`, meshes, images and handles are Bevy's own data types. What a renderer or a sound device would do is
//! here only as names: the plugins say nothing and draw nothing. A back end reads the same components from the world.
#![cfg_attr(not(feature = "scene"), no_std)]

pub use real::*;

#[cfg(feature = "scene")]
pub mod audio;
#[cfg(feature = "scene")]
pub mod core_pipeline;
#[cfg(feature = "spans")]
pub mod heap;
#[cfg(all(feature = "spans", windows, target_arch = "x86_64"))]
mod holders;
#[cfg(feature = "measure")]
pub mod measure;
#[cfg(feature = "scene")]
pub mod pbr;
#[cfg(feature = "scene")]
pub mod render;
#[cfg(feature = "scene")]
pub mod shader;
#[cfg(feature = "spans")]
pub mod spans;
#[cfg(feature = "scene")]
pub mod sprite;
#[cfg(feature = "scene")]
pub mod sprite_render;
#[cfg(all(feature = "measure", windows, target_arch = "x86_64"))]
pub mod steps;
/// Counting instructions one by one is only for a PC with Windows; elsewhere nothing is counted.
#[cfg(all(feature = "measure", not(all(windows, target_arch = "x86_64"))))]
pub mod steps {
    pub fn begin() {}
    pub fn end() {}
    pub fn so_far() -> [u64; 2] {
        [0; 2]
    }
}
#[cfg(feature = "scene")]
pub mod winit;

/// Bevy's own plugins, with ours in the places of the missing ones.
#[cfg(feature = "scene")]
pub struct DefaultPlugins;
#[cfg(feature = "scene")]
impl real::app::PluginGroup for DefaultPlugins {
    fn build(self) -> real::app::PluginGroupBuilder {
        real::DefaultPlugins.build().add(winit::WinitPlugin).add(render::RenderPlugin::default()).add(audio::AudioPlugin)
    }
}

pub mod prelude {
    #[cfg(feature = "scene")]
    pub use crate::{
        DefaultPlugins,
        audio::{AudioPlayer, AudioSource, Decodable},
        pbr::{Material, MaterialPlugin, MeshMaterial3d, StandardMaterial},
        render::view::Msaa,
        sprite::Sprite,
    };
    #[cfg(not(feature = "scene"))]
    pub use log::{debug, error, info, trace, warn};
    pub use real::prelude::*;
}
