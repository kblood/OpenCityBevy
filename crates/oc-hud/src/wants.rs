//! What the HUD offers and needs beyond the contract. Each item says who writes it and who reads it. All of it may be missing:
//! the HUD then shows less, but works.

use bevy::prelude::*;
use std::{collections::BTreeMap, path::PathBuf, sync::Arc};

/// What lies round the city, for both maps. **Core** puts it together from the water, the aircraft and the army. The map is drawn anew
/// when it changes.
pub use crate::city_map::{Chart, Ground, Patch, Stroke};
pub use crate::{
    pages::{Pictured, SaveSlot},
    settings::Settings,
};

/// The HUD's picture. The HUD puts a new handle here whenever `size` has changed. **Core** sets `size` and `dot` whenever its
/// low-resolution picture changes, and lays the image over the window from the top left, `dot` window pixels a dot, without smoothing.
#[derive(Resource, Clone, Debug)]
pub struct HudPicture {
    pub image: Handle<Image>,
    /// In dots, between 320 x 180 and 640 x 360 or a little more.
    pub size: UVec2,
    /// Window pixels a dot; the mouse is found in the picture with it.
    pub dot: f32,
}

/// Shown beside the open menu, like a mirror: the wardrobe's turning figure. **Core writes it** and empties it when that menu shuts.
#[derive(Resource, Clone, Debug, Default, PartialEq, Eq)]
pub struct Mirror(pub Option<std::sync::Arc<crate::pages::Picture>>);

/// The small map is drawn 15 to 20 times a second only, and not in every frame. **Core** sets it where the processor is too slow.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MapSeldom(pub bool);

/// How far the city's loading is, 0 to 1. **Core** writes it; the HUD draws the loading screen until it is 1. It starts at 1. From 0.95
/// on the city is there and the shaders are still being built.
#[derive(Resource, Clone, Copy, Debug)]
pub struct Loading(pub f32);
impl Default for Loading {
    fn default() -> Self {
        Loading(1.0)
    }
}

/// The title screen is up. **Core** sets it at the start of an ordinary run (not in a smoke) and may let the camera drift over
/// the city meanwhile. The HUD sets it for "Main menu" and takes it away when a game starts.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct AtTitle(pub bool);

/// A play script holds the mouse over the row of the open menu or page that has these words, in lower case, since a game that draws
/// without a window has no cursor. It is put there once, when this is set, and rests until it is `None` again.
#[derive(Resource, Clone, Debug, Default, PartialEq, Eq)]
pub struct PointAt(pub Option<String>);

/// What a sequence puts on the screen. **Core** copies it from the sequences. While it is `on`, the HUD gives nobody the keys,
/// shows this instead of itself, and writes [`FilmKeys`].
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Film {
    pub on: bool,
    /// The game goes on behind the black, but nobody has the keys.
    pub runs: bool,
    /// 0 to 1.
    pub black: f32,
    /// `Name: text`.
    pub line: String,
    pub card: Option<FilmCard>,
    /// How far the bars above and below have come in, and how full the skip ring is, 0 to 1.
    pub bars: f32,
    pub ring: f32,
    /// Say how to skip.
    pub hint: bool,
    /// One press is enough for that, and there is no ring to fill.
    pub tap: bool,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FilmCard {
    pub text: String,
    pub under: String,
    /// With the game's name over it.
    pub title: bool,
    /// How much of it is there, 0 to 1.
    pub there: f32,
}

/// The keys of a sequence, written by the HUD while [`Film::on`].
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FilmKeys {
    /// One of the keys that skip it is down.
    pub skip: bool,
    /// The pause menu is open over it.
    pub paused: bool,
}

/// "Watch the intro" on the title page. **Core** answers.
#[derive(Message, Clone, Copy, Debug)]
pub struct WatchIntro;

/// Start afresh. **Core** answers: the player at the first place, all systems as after loading the city.
#[derive(Message, Clone, Copy, Debug)]
pub struct NewGame;

/// The saved games, newest first, and why one cannot save right now (empty when one can). Written by **saves**.
#[derive(Resource, Clone, Debug, Default)]
pub struct SaveBook {
    pub slots: Vec<SaveSlot>,
    pub refuse: String,
}
/// What the player has done so far, line by line, for the statistics page of the pause menu. Written by **finds** and
/// **tally** through core.
#[derive(Resource, Clone, Debug, Default)]
pub struct Record(pub Vec<(String, String)>);

/// Load the game with this id. Answered by **saves**. The newest one goes through the contract's `SaveRequest`.
#[derive(Message, Clone, Debug)]
pub struct LoadSlot(pub String);

/// Where the settings and key bindings are kept; `None` keeps them nowhere. **Core** may insert it before adding the plugin, for
/// smokes. The default is the player's own configuration folder.
#[derive(Resource, Clone, Debug)]
pub struct SettingsFile(pub Option<PathBuf>);
impl Default for SettingsFile {
    fn default() -> Self {
        let set = |name| oc_platform::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
        let folder = if cfg!(windows) { set("APPDATA") } else { set("XDG_CONFIG_HOME").or_else(|| set("HOME").map(|h| h.join(".config"))) };
        SettingsFile(folder.map(|f| f.join("OpenCityBevy").join("settings.json")))
    }
}

/// The game's version number, shown in a corner of the title page. **Core** may insert it before adding the plugin.
#[derive(Resource, Clone, Debug, Default)]
pub struct GameVersion(pub String);

/// How sure the police are that they see the player, 0 to 1, for the eye that fills; and how wide they search, in metres, for the
/// ring on the map (0: the HUD guesses by the stars). Written by the **police**.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct Suspicion {
    pub notice: f32,
    /// The middle of the area they search and how wide it is; a radius of 0 when nobody knows.
    pub middle: Vec2,
    pub radius: f32,
    /// How far out they would still know the player, though they do not search there. 0 for no such ring.
    pub wide: f32,
}

/// What the police look for, in words, each with whether it still fits the player, for the box under the stars; and whether an officer
/// who sees the player would know them. Empty while nobody is after them. **Core** passes it on from the police.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Sought {
    pub signs: Vec<(String, bool)>,
    pub known: bool,
}

/// Who rings the player at this moment, while the phone is not out. **Core** passes it on from the missions.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Calling(pub Option<String>);

/// Named bars over the prompt: a witness's call to the police, struggling out of cuffs, picking a lock. Every system has its own
/// key and removes it when done; the first is shown. Written by **police, people and missions**.
#[derive(Resource, Clone, Debug, Default)]
pub struct Bars(pub BTreeMap<&'static str, Bar>);
#[derive(Clone, Debug, Default)]
pub struct Bar {
    pub text: String,
    /// 0 to 1.
    pub fill: f32,
    /// Green rather than red.
    pub good: bool,
}

/// How full the tank of what the player drives is, 0 to 1; `None` when it has none. Written by **fuel**, through core.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct FuelGauge(pub Option<f32>);

/// How full the bottle of the player's boost is, 0 to 1; `None` where none is fitted. Written by **core**.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct BoostGauge(pub Option<f32>);

/// What the vehicle the player sits in is, for the ring that Tab opens. **Core** writes it each frame.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Fitted {
    pub craft: Craft,
    /// Whether the player sits at the wheel (seat 0): only the driver works the lights, the horn and the brake.
    pub driving: bool,
    /// A car with a radio, whatever its engine does. A boat, a bike or an aircraft has none.
    pub radio: bool,
    /// A boat with a sail to hoist.
    pub sail: bool,
    /// A car with a boost, once fitted (`BoostGauge`).
    pub boost: bool,
    /// A car whose engine nobody has started yet: its radio is silent.
    pub cold: bool,
}

/// What the player sits in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Craft {
    /// Nothing the ring knows, such as a horse.
    #[default]
    Nothing,
    Road,
    Bike,
    Boat,
    Air,
}

/// The gear a car is in: -1 reverse, 0 neutral. **Core** may put it on the player's car; without it the HUD guesses by the speed.
#[derive(Component, Clone, Copy, Debug)]
pub struct Gear(pub i8);

/// How dark the screen is while the player is taken to the hospital or the station, 0 to 1. **Combat** knows it (`Blackout`) and
/// core passes it on. Without it the HUD darkens by itself while the player is `Dead` and for a moment after an arrest.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct Curtain {
    pub dark: f32,
    pub arrested: bool,
}

/// The station and song on the car's radio, shown for a moment when it changes. **Core** passes it on from sound (`RadioNow`).
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct OnAir {
    pub station: String,
    pub title: String,
}

/// Lines over the big map, such as those of the buses, by a key of their own. Whoever runs them writes them; they are shown and
/// hidden together with the bus stops. The first [`MOST_LINES`] are drawn.
#[derive(Resource, Clone, Debug, Default)]
pub struct MapLines(pub BTreeMap<String, MapLine>);
#[derive(Clone, Debug, Default)]
pub struct MapLine {
    /// `Line 2`, shown when the player points at it.
    pub name: String,
    pub ink: [u8; 3],
    /// Metres, x and z.
    pub path: Vec<Vec2>,
}
pub const MOST_LINES: usize = 12;

/// What the marks on the big map are called, by their keys in the contract's `Blips`: told when the mouse or the cross is on one. A mark
/// without a name is told by its kind, such as `Shop`. Written by **core**, which knows whose mark each one is.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct MapNames(pub BTreeMap<String, String>);

/// The HUD's own page that is open, such as the pause menu or the map, for whoever has to know what is on the screen, as a play script
/// does. Other systems' menus are the contract's `Menu` and not told here. Written by the **HUD** when it changes.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct PageNow {
    /// `Paused`, `Settings`, `Map`, `Title`; empty while none is open.
    pub title: String,
    /// What each row says at its left and at its right. The map has them while the player is in its list.
    pub rows: Vec<(String, String)>,
    pub chosen: usize,
    /// Below the rows; on the map the line above it.
    pub note: String,
    /// In play, while no page is open: the title of the tip that is shown.
    pub tip: String,
}

/// Ground that belongs to somebody, tinted on both maps, such as the streets that a group holds. Whoever knows it writes it.
#[derive(Resource, Clone, Debug, Default)]
pub struct MapGrounds(pub Vec<MapGround>);
#[derive(Clone, Debug)]
pub struct MapGround {
    /// `Quay Corner: The Tide`, shown on the big map when the player points at it.
    pub name: String,
    pub at: Vec2,
    pub radius: f32,
    pub ink: [u8; 3],
}

/// The player swims. **Core** writes it; other tips fit then.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Swims(pub bool);

/// The player looks out of a vehicle with their own eyes, or from the back of a horse. **Core** writes it: spoken words, hints and
/// bars then stand beside the aim, clear of the dials.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct LooksOut(pub bool);

/// The instruments of whatever the player flies, or of the parachute over them. **Core** passes them on from the aircraft (`FlightNow`).
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Flight(pub Option<Instruments>);
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Instruments {
    /// Metres over what is below.
    pub height: f32,
    /// Metres a second.
    pub climb: f32,
    /// 0 north, 90 east.
    pub heading: f32,
    /// Throttle, 0 to 1.
    pub power: Option<f32>,
    /// What the pilot must know now: `STALL`. Empty is all well.
    pub word: &'static str,
    /// The word is in red.
    pub alarm: bool,
}

/// The weapon wheel while it is held open, eight fields round the middle, the first on top and then clockwise. **Core** copies it
/// from combat, which keeps it.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Wheel(pub Option<crate::view::WheelShown>);

/// The player looks through the glass on a gun. **Core** copies it from combat.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Scope(pub bool);

/// How much gas the player has in the eyes, 0 to 1: a pale veil lies over the picture. **Core** copies it from combat, in few steps,
/// because each redraws the whole HUD.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Veil(pub f32);

/// How dark the picture is, 0 to 1: a cut between two places goes black and clear again. **Core** copies it from the leisure games.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Fade(pub f32);

/// A game within the game (`Focus::Play`) explains itself: this box takes the place of the tips while it has a text. `{fire}` and so
/// on are the player's own keys. **Core** passes it on from whoever runs the game.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct GameCard {
    pub title: String,
    pub text: String,
    pub hint: String,
    /// The cross in the middle, as when aiming.
    pub cross: bool,
    /// No game, only something to read in passing: the prompt stays, and the box is as tall as its text where there is room.
    pub beside: bool,
    /// Drawn between title and `hint`, instead of `text`: a lock and what turns in it.
    pub board: Vec<Bit>,
    /// A picture of the game's own, such as an arcade cabinet's. It fills the screen, with `title` over it and `text` below.
    pub picture: Option<Drawing>,
}
pub use crate::view::{Bit, Tone};
/// Four bytes a dot, row by row from the top. `count` is another one for every new picture.
#[derive(Clone, Debug)]
pub struct Drawing {
    pub width: u32,
    pub height: u32,
    pub count: u32,
    pub dots: Arc<Vec<u8>>,
}
impl PartialEq for Drawing {
    fn eq(&self, other: &Self) -> bool {
        self.count == other.count
    }
}

/// The player's last press came from a pad. Written here; **combat** wants more help with aiming then, and prompts name buttons.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct OnPad(pub bool);

/// The mark the player has set on the map. Written here; **core** passes it on to the phone, whose taxi goes there.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Marker(pub Option<Vec2>);

/// A picture over the rows of the open menu, such as a photo on the phone. Shown only while the menu is `owner`'s. **Core** passes it
/// on from the camera.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct MenuPicture {
    pub owner: String,
    pub shown: Option<Pictured>,
}

/// The player looks through a camera: this stands round the picture instead of everything else. **Core** passes it on from the camera.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Finder(pub Option<Framed>);
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Framed {
    pub title: String,
    pub right: String,
    pub rows: Vec<(String, String)>,
    pub chosen: usize,
    /// With the keyboard, and with the pad. `{id}` stands for the key of that name.
    pub hint: [String; 2],
    pub note: String,
    /// 0 to 4.
    pub flash: u8,
    pub bare: bool,
}

/// Photo mode, from the pause menu: the world stands still and these keys move a free camera. Written here in `Phase::Input`; **core**
/// passes them on to the camera, which answers with [`Finder`].
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct PhotoMode {
    pub on: bool,
    /// Right, and ahead.
    pub go: Vec2,
    pub up: f32,
    /// Radians: right, and up.
    pub look: Vec2,
    pub fast: bool,
    /// Steps of the wheel, forward is nearer.
    pub wheel: i32,
    pub row: i32,
    /// The chosen row's value: the key is held, or was pressed this frame.
    pub held: i32,
    pub tap: i32,
    pub shoot: bool,
    pub hide: bool,
    pub reset: bool,
}

/// Puts the player's own marker on the map, with the route to it, or takes it away. Anybody may write it: whoever tells the player of
/// a place. **The HUD answers it.**
#[derive(Message, Clone, Copy, Debug)]
pub struct SetMarker(pub Option<Vec2>);

/// Holds back the notices of the HUD while it is set, as a play's pictures need them to: the play verb `quiet` sets it. It is not saved.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Hush(pub bool);
