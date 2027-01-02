//! What the player set, kept in one small file beside the saves.

use crate::{bindings::Bindings, view};
use oc_platform::fs;
use serde::{Deserialize, Serialize};
use std::{io, path::Path};

/// Heights of the low-resolution picture.
pub const PICTURES: [u32; 3] = [180, 270, 360];
/// Heights of the HUD's own picture, about: the fewer dots, the larger the letters.
pub const TEXTS: [u32; 3] = [360, 270, 180];
pub const TEXT_SIZES: [&str; 3] = ["Normal", "Large", "Largest"];
/// What lies behind spoken lines.
pub const BACKS: [&str; 3] = ["None", "Half", "Solid"];
pub const COLOURS: [&str; 3] = ["Normal", "Red-green", "Blue-yellow"];
/// One step of the sticks' dead zone; the setting is in steps.
pub const DEAD: f32 = 0.04;
/// The most frames a second; 0 follows the screen.
pub const LIMITS: [u32; 3] = [0, 60, 30];
/// The usual field of view, and the least and the most.
pub const FOV: u8 = 60;
pub const FOVS: (u8, u8) = (45, 85);
/// So many places the camera has on foot, and in or on a vehicle; the last of each is the player's own eyes. The camera key goes
/// through them, and no page has them.
pub const VIEWS: (usize, usize) = (4, 5);
/// How much is shown of the sequences that tell the story.
pub const FILMS: [&str; 3] = ["Full", "Short", "Off"];
/// The small games at a lock: as they are, with twice the room to hit, or a key held down instead.
pub const LOCKS: [&str; 3] = ["Normal", "Easier", "Hold a key"];
/// How long there is to press each arrow of a sequence (the next one is shown): 1.0, 1.5 or 2.5 seconds, or no limit. Index into [`KEY_TIMES`].
pub const KEY_TIMES: [&str; 4] = ["1.0 s", "1.5 s", "2.5 s", "No limit"];
pub const KEY_SECS: [f32; 4] = [1.0, 1.5, 2.5, f32::INFINITY];
pub const WOBBLES: [&str; 3] = ["Off", "Subtle", "Strong"];
/// How often it snows: never, now and then, or whenever it would rain.
pub const SNOWS: [&str; 3] = ["Off", "Rare", "Winter"];
/// The season the game keeps: Automatic follows the calendar. The same order as `oc_sky::season::LOCKS`. Shown only when the seasons are on.
pub const SEASONS: [&str; 5] = ["Automatic", "Spring", "Summer", "Autumn", "Winter"];
/// Whether the seasons are on in this build (on in every build since 0.5.90). Set by the game every frame; not a player's setting.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[cfg_attr(feature = "game", derive(bevy::prelude::Resource))]
pub struct SeasonsOn(pub bool);
/// On a guest playing together with the host: the host's season lock and Snow setting, as indexes. Those two rows then show these,
/// greyed. Set by the game every frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[cfg_attr(feature = "game", derive(bevy::prelude::Resource))]
pub struct HostShows(pub Option<(usize, usize)>);
/// What the light, the wet streets and the weather may cost, and how full the city is. docs/LOOK.md says what each step has.
pub const QUALITIES: [&str; 3] = ["Low", "Middle", "High"];
/// How many people and cars there are: as many as goes with the quality, as many as at High, or as few as at Low.
pub const STREETS: [&str; 3] = ["Automatic", "Full", "Fewer"];
/// What a DualSense's adaptive triggers do: nothing, a softer push and no kick, or the full effect. docs/DUALSENSE.md says what each is.
pub const ADAPTIVE: [&str; 3] = ["Off", "Light", "Full"];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "game", derive(bevy::prelude::Resource))]
#[serde(default)]
pub struct Settings {
    /// Index into [`PICTURES`].
    pub picture: usize,
    /// Index into [`QUALITIES`]: what the player chose, or with `auto` what the game has come to.
    pub quality: usize,
    /// The game itself looks for the quality that runs smoothly.
    pub auto: bool,
    /// Index into [`STREETS`].
    pub streets: usize,
    /// With `auto` and automatic streets: the game has found that they have to have fewer people and cars than the quality has.
    pub thin: bool,
    pub dither: bool,
    /// Dark lines round things.
    pub outline: bool,
    /// How much the corners of things snap to the picture's dots; index into [`WOBBLES`].
    pub wobble: usize,
    pub full_screen: bool,
    /// Index into [`LIMITS`].
    pub limit: usize,
    /// The game has offered a steady 30 pictures a second, and does not ask again.
    pub asked_steady: bool,
    /// Volumes, 0 to 10.
    pub volume: u8,
    pub effects: u8,
    pub radio: u8,
    pub voices: u8,
    /// Field of view on foot, degrees from top to bottom; a car adds to it with its speed.
    pub fov: u8,
    /// Mouse speed, 1 to 20; 10 is normal.
    pub mouse: u8,
    /// The same for the right stick.
    pub stick: u8,
    /// How far a stick may lean before it counts, 1 to 10, in steps of [`DEAD`].
    pub dead: u8,
    pub invert: bool,
    /// The pad shakes in crashes, when hurt and when shooting.
    pub rumble: bool,
    /// Index into [`ADAPTIVE`]: the triggers of a DualSense push back with the gun, the pedals and the engine.
    pub adaptive: usize,
    /// The DualSense's light bar and player lights show the police and the normal colour. Off hands them back to the pad.
    pub controller_light: bool,
    /// The two voice coils of the pad in its own audio device (its 3rd and 4th channels), where the pad has one. Off until felt.
    pub fine: bool,
    /// "Controller feel", 0 to 10 (0 to 100 per cent): scales the pad's motors and trigger effects, all of them.
    pub feel: u8,
    /// One press starts running, aiming or crouching, and the next ends it; otherwise the key is held.
    pub toggle_run: bool,
    pub toggle_aim: bool,
    pub toggle_crouch: bool,
    /// How the small games at a lock are played; index into [`LOCKS`].
    pub locks: usize,
    /// Time per arrow of a sequence; index into [`KEY_TIMES`].
    pub key_time: usize,
    /// Index into [`TEXTS`].
    pub text: usize,
    pub subtitles: bool,
    /// Who speaks, before what is said.
    pub names: bool,
    /// Index into [`BACKS`].
    pub back: usize,
    /// Index into [`FILMS`].
    pub films: usize,
    /// Bright letters on dark panels, and marks with a white edge.
    pub contrast: bool,
    /// Index into [`COLOURS`]: for whom the colours are chosen.
    pub colours: usize,
    /// Less wobble, a camera that keeps its angle, and no blinking.
    pub calm: bool,
    /// Lightning and sirens light the picture less, and nothing in the HUD blinks.
    pub no_flash: bool,
    pub round_map: bool,
    /// The small map turns with the view; otherwise north stays up.
    pub turn_map: bool,
    pub tips: bool,
    /// Patrols stop the player for how they drive.
    pub traffic_stops: bool,
    /// Engines use fuel, and stop without it.
    pub fuel: bool,
    /// Index into [`SNOWS`].
    pub snow: usize,
    /// Index into [`SEASONS`]: the season to keep, or Automatic for the calendar.
    pub season: usize,
    /// After a crash or a jump the HUD says that it can be seen again. The key works without it too.
    pub replays: bool,
    /// Kinds of marks the maps leave out, by their name in `view::ICONS`.
    pub hidden: Vec<String>,
    /// The places of the camera that were chosen last, of so many as [`VIEWS`] has.
    pub foot_view: usize,
    pub car_view: usize,
    /// Playing together: what friends see, and the game joined last.
    pub player_name: String,
    pub join_address: String,
    /// Made once, the first time this player plays together; 0 until then. The host keeps the purse under it.
    pub install: u64,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            picture: 2,
            quality: 1,
            auto: true,
            streets: 0,
            thin: false,
            dither: true,
            outline: false,
            wobble: 1,
            full_screen: false,
            limit: 0,
            asked_steady: false,
            volume: 8,
            effects: 10,
            radio: 7,
            voices: 10,
            fov: FOV,
            mouse: 10,
            stick: 10,
            dead: 4,
            invert: false,
            rumble: true,
            adaptive: 1,
            controller_light: true,
            fine: false,
            feel: 10,
            locks: 0,
            key_time: 1,
            toggle_run: false,
            toggle_aim: false,
            toggle_crouch: false,
            text: 0,
            subtitles: true,
            names: true,
            back: 1,
            films: 0,
            contrast: false,
            colours: 0,
            calm: false,
            no_flash: false,
            round_map: true,
            turn_map: true,
            tips: true,
            traffic_stops: true,
            fuel: true,
            snow: 1,
            season: 0,
            replays: true,
            hidden: Vec::new(),
            foot_view: 1,
            car_view: 1,
            player_name: "Player".into(),
            join_address: String::new(),
            install: 0,
        }
    }
}

impl Settings {
    /// The maps leave out marks of this kind.
    pub fn hides(&self, kind: &str) -> bool {
        self.hidden.iter().any(|h| h == kind)
    }

    /// How full the streets are, as an index into [`QUALITIES`].
    pub fn fullness(&self) -> usize {
        match self.streets {
            1 => QUALITIES.len() - 1,
            2 => 0,
            _ if self.auto && self.thin => 0,
            _ => self.quality.min(QUALITIES.len() - 1),
        }
    }

    /// Nothing in the HUD blinks.
    pub fn steady(&self) -> bool {
        self.calm || self.no_flash
    }

    /// A volume from 0 to 1 with the main volume in it. Squared, so that the steps sound even.
    pub fn loud(&self, part: u8) -> f32 {
        (self.volume as f32 / 10.0 * part as f32 / 10.0).powi(2)
    }

    /// Whatever the file says, every value is one the game can use.
    fn tidy(mut self) -> Settings {
        self.picture = self.picture.min(PICTURES.len() - 1);
        self.quality = self.quality.min(QUALITIES.len() - 1);
        self.streets = self.streets.min(STREETS.len() - 1);
        self.wobble = self.wobble.min(WOBBLES.len() - 1);
        self.limit = self.limit.min(LIMITS.len() - 1);
        for v in [&mut self.volume, &mut self.effects, &mut self.radio, &mut self.voices] {
            *v = (*v).min(10);
        }
        self.mouse = self.mouse.clamp(1, 20);
        self.stick = self.stick.clamp(1, 20);
        self.dead = self.dead.clamp(1, 10);
        self.text = self.text.min(TEXTS.len() - 1);
        self.back = self.back.min(BACKS.len() - 1);
        self.films = self.films.min(FILMS.len() - 1);
        self.locks = self.locks.min(LOCKS.len() - 1);
        self.key_time = self.key_time.min(KEY_TIMES.len() - 1);
        self.snow = self.snow.min(SNOWS.len() - 1);
        self.season = self.season.min(SEASONS.len() - 1);
        self.colours = self.colours.min(COLOURS.len() - 1);
        self.hidden = view::ICONS.iter().filter(|(i, name)| !i.stays() && self.hides(name)).map(|i| i.1.to_owned()).collect();
        self.fov = self.fov.clamp(FOVS.0, FOVS.1);
        self.foot_view = self.foot_view.min(VIEWS.0 - 1);
        self.car_view = self.car_view.min(VIEWS.1 - 1);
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
    let mut settings = one_by_one(&value["settings"], &mut problems);
    // From before the quality could look after itself: it may have been chosen by hand.
    if value["settings"].get("quality").is_some() && value["settings"].get("auto").is_none() {
        settings.auto = false;
    }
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
