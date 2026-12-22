//! What core joins to this crate.

use crate::tune::{Slot, Tune};

/// What is fitted to this car. Core drives by it ([`Tune::drive`]) and draws it; whoever knows which cars are the player's keeps it
/// in the save. A car without it is as the works made it.
#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(feature = "game", derive(bevy::prelude::Component))]
pub struct Tuned(pub Tune);

/// On the car on the lift: the choice under the player's finger. Core draws and sounds this instead of [`Tuned`]; it changes
/// nothing else.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "game", derive(bevy::prelude::Component))]
pub struct Trying {
    pub tune: Tune,
    pub paint: u32,
    pub slot: Option<Slot>,
}

/// Open the page for the car the player sits in. **Core sends it**, from the respray bay and the player's garages.
#[cfg(feature = "game")]
#[derive(bevy::prelude::Message, Clone, Debug)]
pub struct Enter {
    pub car: bevy::prelude::Entity,
    /// Whose bay it is, for the bill.
    pub place: String,
    pub subject: crate::tune::Subject,
    /// He keeps this car: what is fitted is saved.
    pub his: bool,
}

/// While the page is open: the camera goes round this car. **Core answers.**
#[cfg(feature = "game")]
#[derive(bevy::prelude::Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Showroom(pub Option<(bevy::prelude::Entity, f32)>);
