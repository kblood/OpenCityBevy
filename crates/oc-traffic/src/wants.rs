//! What this crate offers and asks for that the contract does not have yet. Each item says who answers or reads it.

use glam::{Vec2, Vec3};

/// The street a lane or a crossing runs along.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Axis {
    X,
    Z,
}

/// Cars that arrive at a junction driving along `axis`, towards `+` or `-`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Approach {
    pub axis: Axis,
    pub plus: bool,
}
impl Approach {
    pub const ALL: [Approach; 4] = [
        Approach { axis: Axis::X, plus: true },
        Approach { axis: Axis::X, plus: false },
        Approach { axis: Axis::Z, plus: true },
        Approach { axis: Axis::Z, plus: false },
    ];
    /// Its place in [`Junction::lamps`].
    pub fn index(self) -> usize {
        (self.axis as usize) * 2 + usize::from(!self.plus)
    }
    /// The approach a car driving this way belongs to.
    pub fn of(way: Vec2) -> Approach {
        if way.x.abs() >= way.y.abs() {
            Approach { axis: Axis::X, plus: way.x >= 0.0 }
        } else {
            Approach { axis: Axis::Z, plus: way.y >= 0.0 }
        }
    }
}

/// What the cars of one approach see.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lamp {
    #[default]
    Red,
    Amber,
    Green,
    /// A green arrow: only the cars that turn left may go.
    Left,
}

/// What the people who walk along one axis see.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WalkLamp {
    #[default]
    DontWalk,
    /// They may step off the kerb.
    Walk,
    /// Flashing: finish crossing, do not start.
    Clear,
}

/// One signalled junction.
#[derive(Clone, Debug)]
pub struct Junction {
    /// The id in graph.json, also in `SignalPole::intersection`.
    pub id: String,
    /// Its middle, (x, z).
    pub at: Vec2,
    /// By [`Approach::index`]: x+, x-, z+, z-.
    pub lamps: [Lamp; 4],
    /// For people walking along x, and along z.
    pub walk: [WalkLamp; 2],
}

/// A lamp housing for cars. The middle of its face is `at`; it looks along `face`, against the cars it serves.
#[derive(Clone, Copy, Debug)]
pub struct CarHead {
    /// Index into [`Signals::junctions`].
    pub junction: usize,
    pub approach: Approach,
    pub at: Vec3,
    pub face: Vec2,
}

/// A pole with the walking figure. `foot` is on the pavement; the head looks along `face`, over the crossing.
#[derive(Clone, Copy, Debug)]
pub struct WalkHead {
    /// Index into [`Signals::junctions`].
    pub junction: usize,
    /// People walking along this axis obey it.
    pub along: Axis,
    pub foot: Vec2,
    pub face: Vec2,
}

/// The traffic lights. Written by traffic in `Phase::Think`. **People** read [`Signals::walk`] before they step off a kerb;
/// **sky** draws `car_heads` and `walk_heads` with their lamps. Lists never change order; only `lamps` and `walk` do.
#[derive(Clone, Debug, Default)]
#[cfg_attr(feature = "game", derive(bevy::prelude::Resource))]
pub struct Signals {
    pub junctions: Vec<Junction>,
    pub car_heads: Vec<CarHead>,
    pub walk_heads: Vec<WalkHead>,
}
impl Signals {
    pub fn find(&self, id: &str) -> Option<&Junction> {
        self.junctions.iter().find(|j| j.id == id)
    }
    /// The lamp of a head.
    pub fn lamp(&self, head: &CarHead) -> Lamp {
        self.junctions[head.junction].lamps[head.approach.index()]
    }
    pub fn walk_lamp(&self, head: &WalkHead) -> WalkLamp {
        self.junctions[head.junction].walk[head.along as usize]
    }
    /// What people see who walk along `along` at junction `id`. `None`: no lights there, look out for yourself.
    pub fn walk(&self, id: &str, along: Axis) -> Option<WalkLamp> {
        self.find(id).map(|j| j.walk[along as usize])
    }
    /// The nearest signalled junction within `reach` metres of a place.
    pub fn near(&self, at: Vec2, reach: f32) -> Option<&Junction> {
        self.junctions
            .iter()
            .filter(|j| j.at.distance(at) <= reach)
            .min_by(|a, b| a.at.distance_squared(at).total_cmp(&b.at.distance_squared(at)))
    }
}

/// Somebody pressed the button at a signalled crossing. Written by **people**, answered by traffic: the lights give them a
/// walk with the next green along that axis. Traffic also sees anybody who stands at the kerb by a crossing, so this is
/// only needed for people it cannot see.
#[cfg(feature = "game")]
#[derive(bevy::prelude::Message, Clone, Debug)]
pub struct CallWalk {
    pub junction: String,
    pub along: Axis,
}

/// Somebody has a word with the driver, such as to get in: a car in its lane brakes and waits there for so long. Written by core,
/// answered by traffic. Cars that are not in a lane do not hear it.
///
/// With `hazards` the car also shows its hazard lights for the whole wait, and traffic puts them out when the wait is over.
#[cfg(feature = "game")]
#[derive(bevy::prelude::Message, Clone, Copy, Debug)]
pub struct WaitThere {
    pub car: bevy::prelude::Entity,
    pub seconds: f32,
    pub hazards: bool,
}

/// Somebody holds the lights of a crossing: the cluster of the crossing nearest `at` keeps to `hold` for `seconds`, whatever waits. Written
/// by core (a hacker's app), answered by traffic. Nothing is held when no crossing is within reach.
#[cfg(feature = "game")]
#[derive(bevy::prelude::Message, Clone, Copy, Debug)]
pub struct SignalHold {
    pub at: glam::Vec2,
    pub hold: crate::signals::Hold,
    pub seconds: f32,
}

/// A street that is closed to traffic now, from one end to the other, such as for a race. Whoever closes it writes it, and `None`
/// when it is over. Cars that are in it drive out; no others turn into it.
#[cfg(feature = "game")]
#[derive(bevy::prelude::Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct ClosedStreet(pub Option<(Vec2, Vec2)>);

/// What a driver did against the rules of the road, by a wide margin; see [`crate::law`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    RedLight,
    Speeding,
    /// Along the street on its pavement.
    Pavement,
    WrongWay,
}

/// The player's car was driven like that. Written by traffic in `Phase::React`, and again each second as long as it goes on. Core tells
/// the **police**, who only mind it when a patrol sees it.
#[cfg(feature = "game")]
#[derive(bevy::prelude::Message, Clone, Copy, Debug)]
pub struct BrokeRule {
    pub car: bevy::prelude::Entity,
    pub fault: Fault,
}

/// Owner names in `Release`. A driver who runs from the car goes to **people** (`oc-people` should use this name and take
/// the person over, fleeing); a car released to `TRAFFIC` drives on in the lanes.
pub const TRAFFIC: &str = "traffic";
pub const PEOPLE: &str = "people";
