//! What the pictures of the city need on an Amiga beyond the renderer: a screen or window with its keys and mouse, and
//! minigl.library as a [`Gl`](oc_amiga_render::gl::Gl). Empty for every other machine.
#![cfg_attr(not(target_os = "amigaos"), no_std)]

#[cfg(target_os = "amigaos")]
pub mod minigl;
#[cfg(target_os = "amigaos")]
pub mod pieces;
#[cfg(target_os = "amigaos")]
pub mod stage;
