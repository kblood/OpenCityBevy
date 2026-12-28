//! What this crate needs that `oc-contract` does not have, and who should answer it. Without the answers there is still a phone
//! with a camera, only its pictures are drawn ones and the free camera does not move the view.

use crate::snap::Snap;
pub use crate::{lines::Topic, pose::Moves};
use bevy::prelude::*;
use oc_contract::Crime;
use std::{path::PathBuf, sync::Arc};

// ---- the phone ----------------------------------------------------------------------------------------------------------

/// Rows for the phone's first page. **Written by this crate; the phone shows them.**
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Apps(pub Vec<AppRow>);
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AppRow {
    pub id: &'static str,
    pub name: &'static str,
    pub right: String,
    pub note: String,
    /// Why it cannot be opened now.
    pub why: Option<String>,
}

/// The player chose one of our [`Apps`]; the phone has closed its own menu. **Core writes it.**
#[derive(Message, Clone, Debug)]
pub struct OpenApp(pub String);

/// Show the phone's first page again, with this app chosen. **The phone answers**, in the same frame.
#[derive(Message, Clone, Copy, Debug)]
pub struct ToPhone(pub &'static str);

/// The player holds the phone up, so weapons are put away. **Core tells the combat system.**
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct PhoneUp(pub bool);

/// The player's hands are full or they swim: no camera now. **Written by core.**
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct HandsBusy(pub bool);

// ---- where things are ---------------------------------------------------------------------------------------------------

/// The folder of the saved games; the pictures go below it. **Set by core at the start.** Without it they stay in memory.
#[derive(Resource, Clone, Debug, Default)]
pub struct Folder(pub Option<PathBuf>);

/// The street the player is in. **Written by core.**
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Street(pub String);

/// Animals that can be in a picture: what it is ("a grey heron"), and where. **Written by whoever has animals**, or by core.
#[derive(Resource, Clone, Debug, Default)]
pub struct Wildlife(pub Vec<(String, Vec3)>);

/// Lightning. **Written by core.**
#[derive(Message, Clone, Copy, Debug, Default)]
pub struct Bolt;

/// Something happened that the contract has no message for, such as a blackout or a rare animal: strangers post about it. `what`
/// is the animal. **Anybody may write it; this crate answers.**
#[derive(Message, Clone, Debug)]
pub struct Seen {
    pub topic: Topic,
    pub at: Vec3,
    pub what: String,
}

// ---- witnesses ----------------------------------------------------------------------------------------------------------

/// Somebody films the player's crime, and the police have it in so many seconds. **The police answer**, as for every witness.
#[derive(Message, Clone, Copy, Debug)]
pub struct Filmed {
    pub who: Entity,
    pub crime: Crime,
    pub calls_in_seconds: f32,
}
/// They put the phone away before they were done. **The police** forget that report.
#[derive(Message, Clone, Copy, Debug)]
pub struct StoppedFilming {
    pub who: Entity,
}

// ---- the lens -----------------------------------------------------------------------------------------------------------

/// Where the game's own camera is turned to, in radians. **Written by core** before [`crate::plugin::Stance`].
#[derive(Resource, Clone, Copy, Debug)]
pub struct Turned {
    pub yaw: f32,
    pub pitch: f32,
    /// From the top to the bottom.
    pub fov: f32,
}
impl Default for Turned {
    fn default() -> Turned {
        Turned { yaw: 0.0, pitch: 0.0, fov: 60f32.to_radians() }
    }
}

/// The picture is to be taken from here instead of from the game's own camera. **Core places the view**, and puts everything back
/// when this is `None` again.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Lens(pub Option<LensAt>);
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LensAt {
    pub eye: Vec3,
    /// Radians.
    pub yaw: f32,
    pub pitch: f32,
    /// To the right.
    pub tilt: f32,
    pub fov: f32,
    /// In photo mode: light it as at this hour.
    pub hour: Option<f32>,
    /// A number of [`crate::pose::FILTERS`].
    pub filter: u8,
    /// What is sharp when not all of it is: the metres, or `None` for the middle of the picture, and the radius of a point far away, as a
    /// part of the picture's height.
    pub sharp: Option<(Option<f32>, f32)>,
}

/// Photo mode, chosen in the pause menu: the keys while the world stands still. **Written by the HUD**, through core.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Levers {
    pub on: bool,
    pub moves: Moves,
    /// To the row above or below.
    pub row: i32,
    /// The chosen row is changed: held, and pressed this frame.
    pub held: i32,
    pub tap: i32,
    pub shoot: bool,
    pub hide: bool,
    pub reset: bool,
}

/// Take a picture of what is on the screen, without the HUD. **Core answers with [`Taken`]**, some frames later.
#[derive(Message, Clone, Copy, Debug)]
pub struct Take(pub u32);
#[derive(Message, Clone, Debug)]
pub struct Taken {
    pub id: u32,
    pub snap: Arc<Snap>,
}

// ---- on the screen ------------------------------------------------------------------------------------------------------

/// A picture for our open menu. **The HUD draws it** over the rows, or as large as it goes.
#[derive(Resource, Clone, Debug, Default)]
pub struct OnPage {
    pub picture: Option<Arc<Snap>>,
    /// Another number for another picture.
    pub stamp: u64,
    pub large: bool,
}

/// What stands around the picture while a camera is up. **The HUD draws it** instead of its own things.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Finder(pub Option<Frame>);
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Frame {
    pub title: String,
    pub right: String,
    pub rows: Vec<(String, String)>,
    pub chosen: usize,
    /// With the keyboard, and with the pad. `{id}` stands for the key of that name.
    pub hint: [String; 2],
    pub note: String,
    /// 0 to 4: white, just after a picture.
    pub flash: u8,
    /// Nothing at all but the flash.
    pub bare: bool,
}
