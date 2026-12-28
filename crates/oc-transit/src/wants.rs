//! What this crate needs or offers that `oc-contract` does not have, and who answers it.

use crate::bus::Lamp;
use bevy::prelude::*;

/// Seconds until the ferry next leaves each landing, from north to south, and how long its round takes. Written by this crate.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Departures {
    pub leaves: [f32; 3],
    pub round: f32,
}

// ---- others answer ------------------------------------------------------------------------------------------------------

/// One box of [`Blocks`], with the same fields as the economy's.
#[derive(Clone, Copy, Debug)]
pub struct Block {
    pub centre: Vec3,
    pub size: Vec3,
    pub yaw: f32,
    pub colour: u32,
    pub solid: bool,
}
/// Draw these boxes and make the solid ones solid. **Core answers** as it does the economy's message of the same name. The keys begin
/// with `transit/`; each comes once, when the city is loaded, and never changes.
#[derive(Message, Clone, Debug)]
pub struct Blocks {
    pub key: String,
    pub blocks: Vec<Block>,
}

/// The traffic lights that buses look at. **This crate writes `junctions`** once, when the city is loaded, and **core writes `lamps`**
/// each frame from the traffic's lights, in the same order: for each junction what those see who head for +x, -x, +z and -z.
#[derive(Resource, Clone, Debug, Default)]
pub struct Lights {
    pub junctions: Vec<String>,
    pub lamps: Vec<[Lamp; 4]>,
}

/// On the ferry while its skipper steers it: where to, with what share of full throttle, and how near. **Core copies it** into the water's
/// `Sail`.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct Steer {
    pub to: Vec2,
    pub pace: f32,
    pub stop: f32,
}

/// Something else has the player's goal line, such as a mission or a race: no shift begins, and one that runs is over. **Core writes it.**
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Elsewhere(pub bool);

/// The player chose "Bus driver" among the jobs on the phone: it shows the way to the nearest bus, and ends a shift. **Core sends it.**
#[derive(Message, Clone, Copy, Debug)]
pub struct AskWork;

/// What the player has to do at work in a bus. **Core shows** it as the goal line, with a mark on the map and a ring on the road, while
/// nothing else has these.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct WorkGoal(pub Option<Aim>);
#[derive(Clone, Debug, PartialEq)]
pub struct Aim {
    pub text: String,
    pub at: Vec3,
    /// Seconds until the bus is due.
    pub left: Option<f32>,
    /// Stops served, of how many.
    pub count: Option<(u32, u32)>,
}

/// How the work stands, for the row on the phone. **Core reads it**, also so that nobody rings a driver at work.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Work {
    pub on: bool,
    /// On the right of the row.
    pub right: String,
    pub note: String,
}

// ---- for drawing --------------------------------------------------------------------------------------------------------

/// On every bus of ours, also a stolen one: the line it shows. **Core draws** the number over the windscreen and beside the front door.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shows(pub u16);

/// The Hangline's clock, from which [`crate::tram::car`] tells where the cars are. **This crate writes it. Core draws** the cars with it.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Hangline {
    pub clock: f32,
    /// This city has the line.
    pub open: bool,
}

/// On the player while they ride in a car of the Hangline. Their `Motion` is `Guided`, and this crate writes their `Body`. **Core's camera**
/// follows the car.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hangs {
    pub car: usize,
}
