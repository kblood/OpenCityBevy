//! What the join and this crate have for each other.

use crate::tape::Tape;
use bevy::prelude::*;
use oc_contract::Act;
use std::time::Duration;

/// Written by **core** in every frame, before [`Rewatch::Direct`](crate::plugin::Rewatch).
#[derive(Resource, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Levers {
    /// The player wants to be told about it. Without it the key works all the same.
    pub hint: bool,
    /// Nothing else has the picture or the keys, such as the title page or the camera of the phone.
    pub free: bool,
    /// The key that ends it is down.
    pub skip: bool,
    /// The pause menu is open over it.
    pub paused: bool,
    /// Everybody who plays in it is there.
    pub ready: bool,
    /// Another game begins.
    pub stop: bool,
}
impl Default for Levers {
    fn default() -> Self {
        Levers { hint: true, free: true, skip: false, paused: false, ready: false, stop: false }
    }
}

/// The tape. After `Rewatch::Record` **core** completes the last sample if it is `fresh`: this crate knows only what the contract
/// says about a car, and not how its wheels stand.
#[derive(Resource, Default)]
pub struct Taken {
    pub tape: Tape<Act>,
    pub fresh: bool,
    /// How long all of the recording has taken, in so many frames.
    pub took: Duration,
    pub frames: u32,
}

/// What is on the screen while the game stands still. Written here, played by **core**.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Showing {
    pub on: bool,
    /// Another one has another number.
    pub number: u32,
    /// 0 to 1.
    pub black: f32,
    /// The part of the tape that is shown, and the car it is about.
    pub from: f64,
    pub to: f64,
    pub lead: u64,
    /// `None` until everybody is there.
    pub picture: Option<Picture>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Picture {
    /// The camera, the place it looks at, and how wide, in radians.
    pub eye: Vec3,
    pub look: Vec3,
    pub fov: f32,
    /// The moment on the tape, and how much of the game's time has passed since the last picture.
    pub when: f64,
    pub dt: f32,
    pub shot: usize,
    /// The impact is in this very picture: how hard, and how fast the time runs.
    pub hit: Option<(f32, f32)>,
}
