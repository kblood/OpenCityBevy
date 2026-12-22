//! Bevy without its renderer, under Bevy's name. See `STUDY.md`.
#![no_std]

pub use real::*;

pub mod prelude {
    #[cfg(not(feature = "scene"))]
    pub use log::{debug, error, info, trace, warn};
    pub use real::prelude::*;
}
