//! What others take from here, and what core has to do so that people can fly. Plain functions first; with the `game` feature the
//! components, resources and messages, each with a line on who writes and who reads it.
//!
//! An aircraft is an entity with the contract's `Vehicle`, `Pedals`, `Body` and `Owner`, and `plugin::Aircraft` where cars have
//! core's `Car`. It has no `Motion`: core leaves it alone, everything is done here, `GetIn` and `GetOut` too.

use crate::spec::IDS;
use std::path::{Path, PathBuf};

pub use crate::places::{lamps, solids};

/// Whether a `Vehicle::model` flies. All of them carry the contract's `OffRoad::Aircraft`, so that whoever minds cars (engine and
/// door sounds, skids, headlamps, garages) leaves them alone. The damage of the vehicles crate is welcome: fire, blast and wreck come from it.
pub fn is_aircraft(model: &str) -> bool {
    IDS.contains(&model)
}

/// The skins, 128 x 128, in the order of their layers: **core** appends them to its texture array and inserts [`Skins`].
pub fn skin_files(assets: &Path) -> [PathBuf; 7] {
    IDS.map(|id| assets.join("aircraft").join(format!("{id}.png")))
}

#[cfg(feature = "game")]
pub use game::*;

#[cfg(feature = "game")]
mod game {
    use crate::spec::Kind;
    use bevy::prelude::*;
    use oc_city::collide::Obb;

    pub use crate::controls::Sticks;

    /// The layer of the first of [`super::skin_files`] in the texture array. **Core** inserts it before the city opens; without
    /// it aircraft are drawn in plain colours.
    #[derive(Resource, Clone, Copy, Debug)]
    pub struct Skins {
        pub first: u8,
    }

    /// On every entity with a `Mesh3d` of this crate: **core** gives it its one material, as it does for the figures. The meshes
    /// have the attributes and codes of `look.rs`, and code [`crate::shape::PANE`] for windows: the skin, half seen through.
    #[derive(Component, Clone, Copy, Debug, Default)]
    pub struct AirMesh {
        /// It is of glass or of turning blades: **core** gives it the material that the card blends, where the picture may cost that.
        pub sheer: bool,
    }

    /// Solids that come and go: parked aircraft. **Core** puts them into the city's `World` by key (`put`, `remove`), as it does
    /// with the vehicles crate's `ChangeSolids`. The airfield's own are [`super::solids`], once.
    #[derive(Message, Clone, Copy, Debug)]
    pub struct AirSolid {
        pub key: u64,
        /// `None` takes it away.
        pub solid: Option<Obb>,
    }

    /// Where the camera should be while the player flies or hangs under a parachute. **Written here** at the end of `Air::Moves`;
    /// **core** uses it in place of its chase camera while it is `Some`, with its own walls check and mouse look:
    /// `anchor` is looked at from `back` metres behind, along `yaw` once the mouse rests, `pitch` down. `fov` in degrees.
    #[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
    pub struct CameraWish(pub Option<Look>);
    #[derive(Clone, Copy, Debug, Default, PartialEq)]
    pub struct Look {
        pub anchor: Vec3,
        pub yaw: f32,
        pub pitch: f32,
        pub back: f32,
        pub fov: f32,
        /// The horizon leans a little with the wings; the picture turns by this, radians. May be left out.
        pub roll: f32,
    }

    /// The instruments, `Some` while the player sits in the pilot's seat or hangs under a parachute. **Written here** at
    /// the end of `Air::Moves`, read by the **HUD**.
    #[derive(Resource, Clone, Debug, Default, PartialEq)]
    pub struct FlightNow(pub Option<Gauge>);
    #[derive(Clone, Debug, PartialEq)]
    pub struct Gauge {
        pub name: String,
        /// `None` is the parachute: only height, speed and climb count.
        pub kind: Option<Kind>,
        /// Metres a second over the ground.
        pub speed: f32,
        /// Metres over what is below, and over the street.
        pub height: f32,
        pub altitude: f32,
        /// Metres a second.
        pub climb: f32,
        /// Throttle, 0 to 1; for a helicopter how hard the rotor pulls.
        pub lever: f32,
        /// 0 to 1: how fast rotor or propeller turns.
        pub turns: f32,
        /// The horn sounds.
        pub stall: bool,
        pub flaps: f32,
        pub engine: Engine,
        /// 0 north (-z), 90 east (+x), degrees.
        pub heading: f32,
        /// Radians: nose under the horizon, right side down.
        pub dip: f32,
        pub roll: f32,
        pub fire: bool,
        /// Can bail out with one.
        pub parachute: bool,
    }
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub enum Engine {
        #[default]
        Off,
        /// The rotor is not fast enough yet.
        Starting,
        Runs,
        /// Damaged, weak.
        Rough,
        Dead,
    }

    /// Loops for the **sound** crate: the same fields as its `Hum`, on aircraft with a running engine. **Written here**; **core**
    /// copies it to `Hum` and removes that when this goes. The names are `"rotor"` and `"propeller"`.
    #[derive(Component, Clone, Copy, Debug, PartialEq)]
    pub struct Drone {
        pub sound: &'static str,
        pub volume: f32,
        pub pitch: f32,
    }

    /// Where somebody aboard sits, in the world: the facts the figures crate wants as `Rides`. **Written here** each frame on
    /// everybody seated in an aircraft, removed when they leave; **core** copies it.
    #[derive(Component, Clone, Copy, Debug, PartialEq)]
    pub struct Rider {
        pub hip: Vec3,
        pub turn: Quat,
        /// Left, right.
        pub hands: [Vec3; 2],
        pub feet: [Vec3; 2],
        pub lean: f32,
    }
}
