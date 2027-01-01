//! What sound offers to other lanes, and what it hopes to get from them.

#[cfg(feature = "game")]
use bevy::prelude::*;
use glam::Vec3;
use serde::{Deserialize, Serialize};

/// Core inserts this before adding the plugin when nothing may be heard (smokes, window checks); `OPENCITY_MUTE=1` does the
/// same. No sound device is then opened. Inserted later, it silences the game but the device stays open.
#[cfg_attr(feature = "game", derive(Resource))]
#[derive(Clone, Copy, Debug, Default)]
pub struct Muted;

/// The five sliders under the master one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Music,
    Effects,
    Vehicles,
    City,
    /// What people say, and nothing else: whoever wants to read only the captions turns this down.
    Voices,
}

/// The music of a sequence: its name in the table, and how many seconds of it have been. Nothing outside of one. **Written by core.**
#[cfg_attr(feature = "game", derive(Resource))]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Score(pub Option<(&'static str, f32)>);

/// The player's volumes, 0 to 1. The settings menu changes and stores them; sound only reads them.
#[cfg_attr(feature = "game", derive(Resource))]
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Volumes {
    pub master: f32,
    pub music: f32,
    pub effects: f32,
    pub vehicles: f32,
    pub city: f32,
    pub voices: f32,
    pub off: bool,
}
impl Default for Volumes {
    fn default() -> Self {
        Volumes { master: 1.0, music: 0.7, effects: 0.9, vehicles: 0.8, city: 0.7, voices: 1.0, off: false }
    }
}
impl Volumes {
    /// The names a settings menu shows, in the order of [`Volumes::level`].
    pub const NAMES: [&str; 6] = ["Master volume", "Music and radio", "Effects", "Vehicles", "City", "Voices"];

    pub fn level(&mut self, row: usize) -> &mut f32 {
        match row {
            0 => &mut self.master,
            1 => &mut self.music,
            2 => &mut self.effects,
            3 => &mut self.vehicles,
            4 => &mut self.city,
            _ => &mut self.voices,
        }
    }

    /// One press of left or right in the menu: 10 %.
    pub fn step(&mut self, row: usize, up: bool) {
        let level = self.level(row);
        *level = ((*level * 10.0).round() + if up { 1.0 } else { -1.0 }).clamp(0.0, 10.0) / 10.0;
    }

    pub fn of(&self, group: Group) -> f32 {
        if self.off {
            return 0.0;
        }
        self.master
            * match group {
                Group::Music => self.music,
                Group::Effects => self.effects,
                Group::Vehicles => self.vehicles,
                Group::City => self.city,
                Group::Voices => self.voices,
            }
    }
}

/// What the car radio plays, for the HUD. Empty when it is off or the player is not in a car.
#[cfg_attr(feature = "game", derive(Resource))]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RadioNow {
    pub station: String,
    pub frequency: String,
    pub title: String,
    /// 0xRRGGBB.
    pub colour: u32,
}

/// Something for the radio to say between its songs, for example after a mission. Missions have a message of the same shape;
/// **core copies it here**. The last few are kept until the player hears a radio: the station's music steps back, a jingle, and `text` stands
/// as a subtitle until the music comes back.
#[cfg_attr(feature = "game", derive(Message))]
#[derive(Clone, Debug, PartialEq)]
pub struct RadioNews {
    /// A station's id, such as `low-tide`. When that one plays, its news go first; otherwise any station reads them.
    pub station: String,
    pub text: String,
}

/// Somebody is looked for: the radio says so at the first chance, before all other news and soon after the last one. A newer one takes the
/// place of one that nobody has heard yet, and `None` takes it back. **Core writes it** from what the police know.
#[cfg_attr(feature = "game", derive(Message))]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bulletin(pub Option<String>);

/// The sky lane should send this when lightning flashes; the thunder follows at the speed of sound. Until the first one
/// arrives, sound makes far thunder of its own in heavy rain.
#[cfg_attr(feature = "game", derive(Message))]
#[derive(Clone, Copy, Debug)]
pub struct Lightning {
    /// Metres from the player.
    pub distance: f32,
    /// 0 to 1.
    pub strength: f32,
}

/// The weapon id a person has in hand, empty for bare hands. Combat writes a component of this name and shape on everybody; core
/// copies it here (or moves it to the contract). Tells which gun a `Fired` was; without it everybody but the player has a pistol.
#[cfg_attr(feature = "game", derive(Component))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Wields(pub &'static str);

/// How somebody looks, as far as it is heard in their voice. **Core writes it** on everybody whose figure is there; for others sound
/// guesses. The first line a person says decides on their voice.
#[cfg_attr(feature = "game", derive(Component))]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Speaks {
    pub woman: bool,
    pub old: bool,
    /// 0 thin, 0.4 ordinary, 1 heavy.
    pub build: f32,
    /// 1 is 1.78 m.
    pub size: f32,
}

/// Put this on an entity with a `Body`, or with only a `Transform`, and it hums until the component goes: `"rotor"` on a helicopter, `"propeller"` on an
/// aeroplane, `"klaxon"` where an alarm goes on. Boats get the engine of their model
/// whatever they ask for, so core can copy the `Drone` of the water and air crates as it is.
#[cfg_attr(feature = "game", derive(Component))]
#[derive(Clone, Copy, Debug)]
pub struct Hum {
    /// A looped name from the table.
    pub sound: &'static str,
    pub volume: f32,
    pub pitch: f32,
}

/// A horn that the works did not fit. **Core writes it.** While it is `sounding` it is heard without the button.
#[cfg_attr(feature = "game", derive(Component))]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OwnHorn {
    /// `"horn_high"`, `"horn_dual"` or `"horn_deep"`.
    pub sound: &'static str,
    pub pitch: f32,
    pub volume: f32,
    pub sounding: bool,
}

/// How a room sounds when nobody does anything in it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Room {
    /// A grill, a refrigerator, cups.
    Diner,
    /// Air from a vent and a clock: banks and entrance halls.
    Bank,
    /// Clippers and scissors.
    Barber,
    /// A tube of light that hums, a tap that drips.
    Garage,
    /// The coolers of a shop.
    #[default]
    Shop,
}
impl Room {
    /// By the name of a kind of room in the interiors crate, as `format!("{:?}", room.kind)` gives it; what is not known is a shop.
    pub fn of(kind: &str) -> Room {
        match kind.to_ascii_lowercase().as_str() {
            "diner" | "burgers" | "pizza" => Room::Diner,
            "bank" | "police" | "motel" | "flats" | "tower" | "cabin" | "house" | "landing" | "apartment" | "roof" => Room::Bank,
            "barber" => Room::Barber,
            "garage" | "store" | "respray" => Room::Garage,
            _ => Room::Shop,
        }
    }
}

/// The room nearest to the player. **Core writes it** from the interiors crate; sound works out by itself whether the player is
/// in it. Until then there are no rooms.
#[cfg_attr(feature = "game", derive(Resource))]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Inside {
    pub kind: Room,
    /// The inner faces of its walls, the floor and the ceiling: least and greatest corner in the world.
    pub low: Vec3,
    pub high: Vec3,
}

/// Whether the player has the diving tank, and so breathes under water. **Core copies it** from the water crate's `Dive`.
#[cfg_attr(feature = "game", derive(Resource))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tank(pub bool);

/// The sounds that sound now, by name, as the mix has them this frame. Only what a play listens for reads it.
#[cfg_attr(feature = "game", derive(Resource))]
#[derive(Clone, Debug, Default)]
pub struct Sounding(pub Vec<&'static str>);
