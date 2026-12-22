//! What the player set, kept in one small file beside the saves.

use crate::bindings::Bindings;
use serde::{Deserialize, Serialize};
use std::{fs, io, path::Path};

/// Heights of the low-resolution picture.
pub const PICTURES: [u32; 3] = [180, 270, 360];
/// The most frames a second; 0 follows the screen.
pub const LIMITS: [u32; 3] = [0, 60, 30];
/// The usual field of view, and the least and the most.
pub const FOV: u8 = 60;
pub const FOVS: (u8, u8) = (45, 85);
pub const WOBBLES: [&str; 3] = ["Off", "Subtle", "Strong"];
/// What the light, the wet streets and the weather may cost. docs/LOOK.md says what each step has.
pub const QUALITIES: [&str; 3] = ["Low", "Middle", "High"];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "game", derive(bevy::prelude::Resource))]
#[serde(default)]
pub struct Settings {
    /// Index into [`PICTURES`].
    pub picture: usize,
    /// Index into [`QUALITIES`].
    pub quality: usize,
    pub dither: bool,
    /// Dark lines round things.
    pub outline: bool,
    /// How much the corners of things snap to the picture's dots; index into [`WOBBLES`].
    pub wobble: usize,
    pub full_screen: bool,
    /// Index into [`LIMITS`].
    pub limit: usize,
    /// Volumes, 0 to 10.
    pub volume: u8,
    pub effects: u8,
    pub radio: u8,
    pub voices: u8,
    /// Field of view on foot, degrees from top to bottom; a car adds to it with its speed.
    pub fov: u8,
    /// Mouse and stick speed, 1 to 20; 10 is normal.
    pub mouse: u8,
    pub invert: bool,
    /// The pad shakes in crashes, when hurt and when shooting.
    pub rumble: bool,
    pub subtitles: bool,
    /// Less shaking, flashing and wobble.
    pub calm: bool,
    pub round_map: bool,
    /// The small map turns with the view; otherwise north stays up.
    pub turn_map: bool,
    pub tips: bool,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            picture: 2,
            quality: 1,
            dither: true,
            outline: false,
            wobble: 1,
            full_screen: false,
            limit: 0,
            volume: 8,
            effects: 10,
            radio: 7,
            voices: 10,
            fov: FOV,
            mouse: 10,
            invert: false,
            rumble: true,
            subtitles: true,
            calm: false,
            round_map: true,
            turn_map: true,
            tips: true,
        }
    }
}

impl Settings {
    /// A volume from 0 to 1 with the main volume in it. Squared, so that the steps sound even.
    pub fn loud(&self, part: u8) -> f32 {
        (self.volume as f32 / 10.0 * part as f32 / 10.0).powi(2)
    }

    /// Whatever the file says, every value is one the game can use.
    fn tidy(mut self) -> Settings {
        self.picture = self.picture.min(PICTURES.len() - 1);
        self.quality = self.quality.min(QUALITIES.len() - 1);
        self.wobble = self.wobble.min(WOBBLES.len() - 1);
        self.limit = self.limit.min(LIMITS.len() - 1);
        for v in [&mut self.volume, &mut self.effects, &mut self.radio, &mut self.voices] {
            *v = (*v).min(10);
        }
        self.mouse = self.mouse.clamp(1, 20);
        self.fov = self.fov.clamp(FOVS.0, FOVS.1);
        self
    }
}

/// A missing or broken file gives the defaults; the second part says what was wrong.
pub fn read(path: &Path) -> (Settings, Bindings, Vec<String>) {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Default::default(),
        Err(e) => return (Settings::default(), Bindings::default(), vec![e.to_string()]),
    };
    parse(&text)
}

pub fn parse(text: &str) -> (Settings, Bindings, Vec<String>) {
    let value: serde_json::Value = match serde_json::from_str(text) {
        Ok(value) => value,
        Err(e) => return (Settings::default(), Bindings::default(), vec![e.to_string()]),
    };
    let (bindings, mut problems) = Bindings::from_json(&value["controls"]);
    let settings = one_by_one(&value["settings"], &mut problems);
    (settings.tidy(), bindings, problems)
}

/// Each value by itself: one that cannot be read, from a slip of the hand or another version, does not cost the others.
fn one_by_one(value: &serde_json::Value, problems: &mut Vec<String>) -> Settings {
    let mut settings = Settings::default();
    let Some(entries) = value.as_object() else {
        if !value.is_null() {
            problems.push("settings: not a list of names and values".into());
        }
        return settings;
    };
    let mut good = serde_json::to_value(&settings).unwrap_or_default();
    for (name, entry) in entries {
        // What a later version may have added is no fault.
        let Some(before) = good.get(name).cloned() else { continue };
        good[name] = entry.clone();
        match Settings::deserialize(&good) {
            Ok(read) => settings = read,
            Err(e) => {
                problems.push(format!("{name}: {e}"));
                good[name] = before;
            }
        }
    }
    settings
}

/// Writes a new file and then swaps it in, so that a crash leaves the old one whole.
pub fn write(path: &Path, settings: &Settings, bindings: &Bindings) -> io::Result<()> {
    let value = serde_json::json!({ "settings": settings, "controls": bindings.to_json() });
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let next = path.with_extension("new");
    fs::write(&next, serde_json::to_string_pretty(&value)?)?;
    fs::rename(&next, path)
}
