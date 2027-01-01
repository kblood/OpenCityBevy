//! What core has to join, because core owns the game's material, the city's mesh and the solids. In order of worth:
//!
//! 1. **Light** ([`Light`], written here at the start of `Phase::Show`). Each frame copy [`Light::block`] into the `Retro` uniform
//!    (29 vectors, one after another) and fill in what only core knows: row 2 w = seconds, row 3 w = dither, row 6 = picture size,
//!    snap, detail distance, rows 7 and 8 = the driven car's beam (on when `look.lamps` is over 0). Rows 0 to 8 are the old `Look` in
//!    the old order. It replaces `look::hour()` and its three keys; the hour key can send [`SkyOrder`] instead. The end of the fog is
//!    `light.look.fog_end` and decides, as before, which patches are drawn. Read it after `plugin::Lit`.
//! 2. **The shader.** `assets/sky/retro.wesl` is `assets/shaders/retro.wesl` with that longer block: moving clouds, sun and moon,
//!    lamps that go on one after another, wet roads and puddles that mirror sky and lamps, better water, spots of light, weaker
//!    shadows under clouds. Point `Retro` at it or move it over the old file. Vertex and mesh codes are unchanged. `tests/shader.rs`
//!    should also check `assets/sky/retro.wesl` and `assets/sky/sky.wesl`; both pass today.
//! 3. **Signals.** Take the pole, head and lamps out of `citymesh::add_street_things` (the `signal_poles` loop): this crate draws
//!    poles, arms, lamps and walk signs. Keep the solids of the poles. Copy the traffic system's lamps into [`Signals`]; until
//!    `live` is set, a fixed cycle runs.
//! 4. **Posts** ([`Posts`], ready one frame after `Town`): the solids of sign posts and billboards. Add them to the city's world.
//! 5. **The dome.** This crate draws its own just inside `citymesh::dome()`, so that one can go.
//! 6. **Thunder.** Copy [`Lightning`] into the sound crate's `Lightning`.
//! 7. **The picture** ([`Picture`]): write it when size, wobble or dithering change, so that signs and sprites match the city.

use crate::look::{FIRST_HOUR, Look, ROWS, look};
use glam::{Vec2, Vec3, Vec4};
use oc_city::collide::Obb;
use std::collections::HashMap;

/// The sky is somebody else's: whoever said so writes the hour and the [`Weather`](oc_contract::Weather) each frame, as for a guest
/// in a friend's city. This crate then plans no weather and lets no time pass, and still moves clouds and rain.
#[derive(Clone, Copy, Debug, Default)]
#[cfg_attr(feature = "game", derive(bevy::prelude::Resource))]
pub struct Told(pub bool);

/// How many spots of light the shaders add up.
pub const SPOTS: usize = 4;

/// The light of this frame. Written by this crate; **core copies it into its material.**
#[derive(Clone, Debug)]
#[cfg_attr(feature = "game", derive(bevy::prelude::Resource))]
pub struct Light {
    pub look: Look,
    /// Clouds moved so far (x, y); z is 1 while the camera is under a roof, so no rain is drawn close by; w is how much snow lies.
    pub drift: Vec4,
    /// Fires, muzzles, blasts and sirens: position and reach, then colour times strength.
    pub spots: [[Vec4; 2]; SPOTS],
    /// How far the rain has come in its box, and how much of it falls; below 0 it is snow.
    pub drops: Vec4,
    /// The rain's or the snow's velocity.
    pub fall: Vec3,
    /// The colour filter of photo mode, 0 for none; `grade` in the shaders has them. **Written by core**, kept here.
    pub filter: u8,
    /// From [`Indoors`].
    pub room: Vec4,
    /// The season's tint for the crowns of trees (rgb, a multiplier on the colour), w: how much of it; 0 is none. **Written by the sky.**
    pub leaves: Vec4,
    /// The same for the grass out of doors. **Written by the sky.**
    pub grass: Vec4,
    /// x: winter, above 0 when the crowns are bare (their leaves are drawn as twigs); y: 1 minus the bloom; z: how much the grass is dried (desaturated); w: the blossom of spring, 0 to 1. **Written by the sky.**
    pub bare: Vec4,
}

/// The walls (x, z, x, z) of the closed room nearest to the camera, or 0: no rain falls in it. **Written by core.**
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[cfg_attr(feature = "game", derive(bevy::prelude::Resource))]
pub struct Indoors(pub Vec4);

/// The weather of a sequence, by its name in the weather's list; nothing outside of one. It changes the picture and not the weather
/// itself, which waits. **Written by core.**
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[cfg_attr(feature = "game", derive(bevy::prelude::Resource))]
pub struct SceneAir(pub Option<&'static str>);

/// How much winter there is. **Written by core** from the player's settings; as long as nobody has, no snow comes by itself, and what
/// a save brings goes on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "game", derive(bevy::prelude::Resource))]
pub enum Season {
    /// Snow only by order.
    #[default]
    Mild,
    /// Now and then rain comes down as snow, and lies for a while.
    Rare,
    /// All rain does, and it hardly melts.
    Winter,
}

/// Small lamps that shine far at night: along a runway, on a pad. Where, and in which colour. **Core copies them** from whoever
/// has some.
#[derive(Clone, Debug, Default)]
#[cfg_attr(feature = "game", derive(bevy::prelude::Resource))]
pub struct Beacons(pub Vec<(Vec3, u32)>);

/// A strong light that shines one way through the night air, as of a lighthouse.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beam {
    /// The middle of its lamp, and how far out from there the glass ends.
    pub at: Vec3,
    pub glass: f32,
    /// Where it shines, of length 1, and how far one sees it in the air.
    pub way: Vec3,
    pub long: f32,
    pub colour: u32,
}
/// **Core writes them** for whoever has some.
#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(feature = "game", derive(bevy::prelude::Resource))]
pub struct Beams(pub Vec<Beam>);

/// How strongly lightning lights the whole picture, 0 to 1; sirens throw their light on the street from a half upwards. The lamps
/// themselves always flash. **Written by core** from the player's settings.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "game", derive(bevy::prelude::Resource))]
pub struct Flashes(pub f32);
impl Default for Flashes {
    fn default() -> Self {
        Flashes(1.0)
    }
}

/// A firework shell bursts there; with a `size` under 0.3 it is the spark that climbs. 1 is about 45 metres across. **Whoever lights
/// one sends it**; this crate draws it, however far away it is, and lets it light the ground.
#[derive(Clone, Copy, Debug)]
#[cfg_attr(feature = "game", derive(bevy::prelude::Message))]
pub struct Firework {
    pub at: Vec3,
    /// `0xrrggbb`
    pub colour: u32,
    pub size: f32,
}

/// How many vectors [`Light::block`] gives.
pub const BLOCK: usize = ROWS + 2 * SPOTS + 6;
impl Light {
    /// The spots as the eye has them: by day a fire hardly lights the street.
    pub fn seen_spots(&self) -> [[Vec4; 2]; SPOTS] {
        self.spots.map(|[at, colour]| [at, colour * (0.22 + 0.78 * self.look.night)])
    }
    /// The uniform block of both shaders, `struct Look` there.
    pub fn block(&self) -> [Vec4; BLOCK] {
        let mut out = [Vec4::ZERO; BLOCK];
        out[..ROWS].copy_from_slice(&self.look.rows());
        out[16] = self.drift;
        out[ROWS..ROWS + 2 * SPOTS].copy_from_slice(self.seen_spots().as_flattened());
        out[BLOCK - 6] = self.drops;
        out[BLOCK - 5] = self.fall.extend(self.filter as f32);
        out[BLOCK - 4] = self.room;
        out[BLOCK - 3] = self.leaves;
        out[BLOCK - 2] = self.grass;
        out[BLOCK - 1] = self.bare;
        out
    }
}
impl Default for Light {
    fn default() -> Light {
        Light {
            look: look(FIRST_HOUR, &Default::default()),
            drift: Vec4::ZERO,
            spots: [[Vec4::ZERO; 2]; SPOTS],
            drops: Vec4::ZERO,
            fall: Vec3::NEG_Y,
            filter: 0,
            room: Vec4::ZERO,
            leaves: Vec4::ZERO,
            grass: Vec4::ZERO,
            bare: Vec4::ZERO,
        }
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
    /// What the picture may cost: 0 low, 1 middle, 2 high.
    pub quality: u8,
    /// Every shader leaves in alpha what the line drawer (`assets/sky/lines.wesl`) needs.
    pub outline: bool,
    /// They leave there how far each pixel is, for the plate to blur what is not sharp.
    pub depth: bool,
}
impl Picture {
    /// Where the fog begins and ends for this eye. Low quality has it nearer, and with it less of the city.
    pub fn haze(&self, look: &Look, eye: Vec3) -> (f32, f32) {
        let (from, to) = look.haze(eye);
        if self.quality == 0 { (from * 0.7, to * 0.7) } else { (from, to) }
    }
    /// How far small things are drawn.
    pub fn detail(&self) -> f32 {
        [80.0, 125.0, 160.0][self.quality.min(2) as usize]
    }
    /// Whether the card blends smoke, light in the air, water and glass with what lies behind them. Else they are drawn in dots: a share
    /// of their pixels. The lines need to know what each pixel is, and of a mixture nobody does.
    pub fn blends(&self) -> bool {
        self.quality > 0 && !self.outline
    }
    /// Quality and what stands in alpha, in the two places of the block that are free.
    pub fn mark(&self, rows: &mut [Vec4; BLOCK]) {
        rows[8].w = self.quality.min(2) as f32;
        rows[15].w = if self.outline { 1.0 } else { f32::from(u8::from(self.depth) * 2) };
    }
}
impl Default for Picture {
    fn default() -> Picture {
        Picture { size: Vec2::new(320.0, 180.0), snap: 1.0, dither: true, quality: 1, outline: false, depth: false }
    }
}

/// What lies between the eye and everything it sees, such as water: changes the rows of the light before a material gets them.
/// **Written by core** before `plugin::Lit`.
#[cfg(feature = "game")]
#[derive(Default, bevy::prelude::Resource)]
pub struct Veil(pub Option<Box<dyn Fn(&mut [Vec4; BLOCK]) + Send + Sync>>);
#[cfg(feature = "game")]
impl Veil {
    pub fn over(&self, rows: &mut [Vec4; BLOCK]) {
        if let Some(veil) = &self.0 {
            veil(rows);
        }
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

/// On a car whose tyres smoke in a colour of their own. **Core writes it**; this crate draws it when the car slides, and all the
/// time while it is `shown`.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "game", derive(bevy::prelude::Component))]
pub struct TyreSmoke {
    pub colour: u32,
    pub shown: bool,
}

/// Set the hour or the weather. **Answered by this crate**; missions, debug keys and sleeping in a safe house may send it.
#[derive(Clone, Debug, Default)]
#[cfg_attr(feature = "game", derive(bevy::prelude::Message))]
pub struct SkyOrder {
    /// 0 to 24. An hour that is already past means tomorrow.
    pub hour: Option<f32>,
    /// `clear`, `cloudy`, `overcast`, `rain`, `storm`, `fog` or `snow`; `plan` lets the weather go its own way again.
    pub weather: Option<String>,
    /// How long the weather takes to change. Snow at once finds everything white already, and any other weather at once nothing.
    pub seconds: f32,
}

/// Lightning struck. Sent by this crate at the flash; **core copies it to sound's message of the same name**, and the thunder follows
/// at the speed of sound.
#[derive(Clone, Copy, Debug)]
#[cfg_attr(feature = "game", derive(bevy::prelude::Message))]
pub struct Lightning {
    /// Metres from the camera.
    pub distance: f32,
    /// 0 to 1.
    pub strength: f32,
}
