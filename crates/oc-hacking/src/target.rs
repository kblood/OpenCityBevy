//! What can be hacked: the kinds of target, their security level, what each kind takes, and what a hacker may do to it.

use serde::{Deserialize, Serialize};

/// The highest security level. Gear decides how high one may go; see `gear`.
pub const LEVELS: u8 = 4;

/// The kinds of target. Cameras and lights of a place come from the place; cars and the city from the street.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Kind {
    /// A camera of a place or a corner: watch it, turn it, put it on loop, wipe it.
    Camera,
    /// A front or back door of a place.
    Door,
    /// The alarm box of a place.
    Alarm,
    /// The lights inside a place.
    Lights,
    /// The street lamps of a block.
    Lamps,
    /// The lights at a crossing.
    Signal,
    /// A cash machine on a wall.
    Cash,
    /// A parked car of somebody else.
    ParkedCar,
    /// A car one is in or beside, whose engine may be started.
    CarEngine,
    /// A car whose owner can be drawn out with its horn and lights.
    CarLure,
    /// A car whose boot can be opened.
    CarBoot,
    /// A car on the road, to be stopped.
    CarStop,
}

impl Kind {
    /// The software a kind needs on the phone. Cameras and lights need none: the phone comes with them.
    pub fn software(self) -> Option<Software> {
        use Kind::*;
        match self {
            Door | Alarm => Some(Software::Doors),
            ParkedCar | CarEngine | CarLure | CarBoot | CarStop => Some(Software::Cars),
            Lamps | Signal | Cash => Some(Software::City),
            Camera | Lights => None,
        }
    }

    /// The actions a hacker may choose for this kind.
    pub fn acts(self) -> &'static [Act] {
        use Act::*;
        match self {
            Kind::Camera => &[Watch, Loop, Wipe],
            Kind::Door => &[Unlock, Lock],
            Kind::Alarm => &[AlarmOff, Divert],
            Kind::Lights | Kind::Lamps => &[LightsOut],
            Kind::Signal => &[GreenFor(Axis::NorthSouth), GreenFor(Axis::EastWest), AllRed],
            Kind::Cash => &[Payout],
            Kind::ParkedCar => &[Unlock, AlarmOff],
            Kind::CarEngine => &[Start],
            Kind::CarLure => &[Lure],
            Kind::CarBoot => &[OpenBoot],
            Kind::CarStop => &[Stop],
        }
    }
}

/// The software the phone must have to reach a kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Software {
    Doors,
    Cars,
    City,
}

/// What the player chooses to do to a target.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Act {
    /// Cameras: see the picture, put it on loop, wipe what it kept.
    Watch,
    Loop,
    Wipe,
    /// Doors, parked cars: open or lock.
    Unlock,
    Lock,
    /// Alarm box, parked car: off. The car's alarm and its tracker both.
    AlarmOff,
    /// Alarm box: on, to draw a guard or the police to the place.
    Divert,
    /// Lights and lamps: out.
    LightsOut,
    /// Crossing: green for one axis, the other red.
    GreenFor(Axis),
    /// Crossing: all red for a short time.
    AllRed,
    /// Cash machine: pays out a little.
    Payout,
    /// Car: the engine runs.
    Start,
    /// Car: horn and lights, to draw its owner out.
    Lure,
    /// Car: the boot opens.
    OpenBoot,
    /// Car on the road: it brakes to a stand.
    Stop,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Axis {
    NorthSouth,
    EastWest,
}

/// One thing that can be hacked. `place` is the shop, bank or other place it belongs to, if any; `at` is on the ground, in metres.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Target {
    pub id: u32,
    pub kind: Kind,
    pub level: u8,
    pub place: Option<u32>,
    pub at: [f32; 2],
}

impl Target {
    /// A target at `level`, clamped to 1 to [`LEVELS`].
    pub fn new(id: u32, kind: Kind, level: u8, place: Option<u32>, at: [f32; 2]) -> Target {
        Target { id, kind, level: level.clamp(1, LEVELS), place, at }
    }

    /// Whether this target takes the action. A wrong pair is never a hack.
    pub fn takes(&self, act: Act) -> bool {
        self.kind.acts().contains(&act)
    }

    /// Seconds before a hacked target is secure again. Harder targets take longer to set up again. A cash machine refills in a day.
    pub fn cooldown(&self) -> f32 {
        match self.kind {
            Kind::Cash => crate::city::DAY,
            _ => [120.0, 180.0, 240.0, 300.0][self.level as usize - 1],
        }
    }
}

impl Kind {
    /// Whether the kind is a car's: each act on a car has its own cooldown, so a car can be unlocked and then switched off.
    pub fn is_car(self) -> bool {
        matches!(self, Kind::ParkedCar | Kind::CarEngine | Kind::CarLure | Kind::CarBoot | Kind::CarStop)
    }

    /// What the kind is called in a title on the phone.
    pub fn title(self) -> &'static str {
        match self {
            Kind::Camera => "Camera",
            Kind::Door => "Door",
            Kind::Alarm => "Alarm box",
            Kind::Lights => "Lights",
            Kind::Lamps => "Street lamps",
            Kind::Signal => "Crossing",
            Kind::Cash => "Cash machine",
            Kind::ParkedCar | Kind::CarEngine | Kind::CarLure | Kind::CarBoot | Kind::CarStop => "Car",
        }
    }
}
