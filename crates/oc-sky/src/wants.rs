//! What core has to join, because core owns the game's material, the city's mesh and the solids. In order of worth:
//!
//! 1. **Light** ([`Light`], written here in `Phase::Show`). Each frame copy `light.look.rows()` into the `Retro` uniform and fill
//!    in what only core knows: row 2 w = seconds, row 3 w = dither, row 6 = picture size, snap, detail distance, rows 7 and 8 =
//!    the driven car's beam. Rows 0 to 8 are the old `Look` in the old order. Then [`Light::drift`] is row 16, and
//!    [`Light::spots`] follow as eight more vectors (position and reach, colour). It replaces `look::hour()` and its three keys;
//!    `HOURS` and the N key can send [`SkyOrder`] instead. `fog_end` still decides which patches are drawn.
//! 2. **The shader.** `assets/sky/retro.wesl` is `assets/shaders/retro.wesl` with that longer block: moving clouds, sun and moon,
//!    lamps that go on one after another, wet roads and puddles that mirror sky and lamps, better water, spots of light, weaker
//!    shadows under clouds. Point `Retro` at it or move it over the old file. Vertex and mesh codes are unchanged.
//! 3. **Signals.** Take the pole, head and lamps out of `citymesh::add_street_things` (the `signal_poles` loop): this crate draws
//!    poles, arms, lamps and walk signs. Keep the solids of the poles. Copy the traffic system's lamps into [`Signals`]; until
//!    `live` is set, a fixed cycle runs.
//! 4. **Posts** ([`Posts`], ready one frame after `Town`): the solids of sign posts and billboards. Add them to the city's world.
//! 5. **The dome.** This crate draws its own just inside `citymesh::dome()`, so that one can go.
//! 6. **The picture** ([`Picture`]): write it when size, wobble or dithering change, so that signs and sprites match the city.

use crate::look::{FIRST_HOUR, Look, look};
use glam::{Vec2, Vec4};
use oc_city::collide::Obb;
use std::collections::HashMap;

/// How many spots of light the shaders add up.
pub const SPOTS: usize = 4;

/// The light of this frame. Written by this crate; **core copies it into its material.**
#[derive(Clone, Debug)]
#[cfg_attr(feature = "game", derive(bevy::prelude::Resource))]
pub struct Light {
    pub look: Look,
    /// Clouds moved so far (x, y); z is 1 while the camera is under a roof, so no rain is drawn close by.
    pub drift: Vec4,
    /// Fires, muzzles, blasts and sirens: position and reach, then colour times strength.
    pub spots: [[Vec4; 2]; SPOTS],
}
impl Default for Light {
    fn default() -> Light {
        Light { look: look(FIRST_HOUR, &Default::default()), drift: Vec4::ZERO, spots: [[Vec4::ZERO; 2]; SPOTS] }
    }
}

/// The small picture everything is drawn in. **Written by core.**
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "game", derive(bevy::prelude::Resource))]
pub struct Picture {
    pub size: Vec2,
    /// Vertex wobble, as in `Look::grid.z`.
    pub snap: f32,
    pub dither: bool,
}
impl Default for Picture {
    fn default() -> Picture {
        Picture { size: Vec2::new(320.0, 180.0), snap: 1.0, dither: true }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lamp {
    #[default]
    Red,
    Amber,
    Green,
    /// Red with a green arrow to the left.
    Left,
    /// Amber flashing: the junction is out of order or asleep.
    Flash,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Walk {
    #[default]
    Stop,
    Go,
    /// The hand flashes: finish crossing, do not start.
    Clear,
}
/// The lamps of one junction.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Junction {
    /// For cars that travel to -x, +x, -z and +z.
    pub cars: [Lamp; 4],
    /// For people who walk along x, and along z.
    pub walk: [Walk; 2],
}
/// Every junction with signals, by the id in `graph.json` (`j:152.24:129.791`). **Written by core from what the traffic system
/// publishes**, only when a lamp changes.
#[derive(Clone, Debug, Default)]
#[cfg_attr(feature = "game", derive(bevy::prelude::Resource))]
pub struct Signals {
    pub live: bool,
    pub junctions: HashMap<String, Junction>,
}

/// Solids of what this crate puts on the pavement. **Core adds them to the world** the walkers and cars bump into.
#[derive(Clone, Debug, Default)]
#[cfg_attr(feature = "game", derive(bevy::prelude::Resource))]
pub struct Posts(pub Vec<Obb>);

/// The name of the street the camera is in, or the last one. Written by this crate; **the HUD may show it** and the police radio
/// may say it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "game", derive(bevy::prelude::Resource))]
pub struct Here(pub String);

/// Set the hour or the weather. **Answered by this crate**; missions, debug keys and sleeping in a safe house may send it.
#[derive(Clone, Debug, Default)]
#[cfg_attr(feature = "game", derive(bevy::prelude::Message))]
pub struct SkyOrder {
    /// 0 to 24. An hour that is already past means tomorrow.
    pub hour: Option<f32>,
    /// `clear`, `cloudy`, `overcast`, `rain`, `storm` or `fog`; `plan` lets the weather go its own way again.
    pub weather: Option<String>,
    /// How long the weather takes to change.
    pub seconds: f32,
}
