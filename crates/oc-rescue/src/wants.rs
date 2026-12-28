//! What this crate offers and asks beyond the contract. Core copies it from and to the others, and draws what is marked so.

pub use crate::{calls::Need, shapes};
use bevy::prelude::*;

/// On the vehicles that are on duty. **Written here.**
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct RescueVehicle(pub Need);

/// On a car that lies on its side or roof and does not roll any more, until it stands again. **Core writes it.** Such a vehicle of
/// ours is lost: its crew gives up, and after a while another one is sent.
#[derive(Component, Clone, Copy, Debug)]
pub struct Overturned;

/// On a medic, a firefighter or a driver who works on their knees. **Written here**; core gives it to the figures.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Kneels;

/// Where a body really lies when that is not where its `Body` is. **Core** copies it from the figures; medics walk there.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct Lies(pub Vec3);

/// A stretcher on an entity with a `Body` on the ground, its foot end ahead. **Core draws it** from [`shapes`].
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stretcher {
    /// Somebody lies on it, and is no longer there as a person.
    pub loaded: bool,
    /// Who it is, from when the medics kneel to lift them over: a while before they are gone.
    pub who: Option<Entity>,
    /// They are dead, and the blanket lies over their face as well.
    pub covered: bool,
}

/// On a stretcher while the medics lift somebody onto it: who, and how far they are, from 0 to 1. **Core** shows it.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct Lifts {
    pub who: Entity,
    pub share: f32,
}

/// On a stretcher on its way out of an ambulance or into it: it is seen here, and not yet or no more where its `Body` is.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct Loads {
    pub at: Vec3,
    pub yaw: f32,
}

/// The rear doors of this one stand open now. Written as long as they do; **core** holds them.
#[derive(Message, Clone, Copy, Debug)]
pub struct HoldRear {
    pub car: Entity,
}

/// The nozzle of a fire hose, on an entity with a `Body` at its middle. **Core draws it**, and lets it be heard while it is open.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct Nozzle {
    pub open: bool,
    /// Radians up.
    pub up: f32,
}

/// A straight piece of something thin between two points in the world. **Core draws it.** One of no length is not seen.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct Bar {
    pub from: Vec3,
    pub to: Vec3,
    pub thick: f32,
    pub of: Stuff,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stuff {
    Hose,
    Water,
    Cable,
}

/// Somebody phones the police about a crime, and will have said it all in so many seconds. **Core** copies it from the crowd: whoever
/// calls about an attack also tells of those who lie there.
#[derive(Message, Clone, Copy, Debug)]
pub struct Phoned {
    pub who: Entity,
    pub at: Vec3,
    pub in_seconds: f32,
}
/// That call was cut off.
#[derive(Message, Clone, Copy, Debug)]
pub struct PhoneStopped {
    pub who: Entity,
}

/// Water on a burning car that has not blown up yet. **Core** gives it to the vehicles, whose fire it is.
#[derive(Message, Clone, Copy, Debug)]
pub struct Water {
    pub car: Entity,
    pub seconds: f32,
}

/// Somebody stands in the jet. **Core** pushes them.
#[derive(Message, Clone, Copy, Debug)]
pub struct Shove {
    pub who: Entity,
    pub change: Vec3,
}

/// A cable is or will be tight between these two points: whoever stands there is asked to step aside. Written about once a second while
/// somebody does. **Core** tells the crowd.
#[derive(Message, Clone, Copy, Debug)]
pub struct StepAside {
    pub from: Vec3,
    pub to: Vec3,
}

/// A tow truck is on its way to this car or at work on it. Written in every frame until the car hangs on it, or the truck gives up, is
/// lost, or takes too long. **Core** tells the vehicles, which leave the car there meanwhile.
#[derive(Message, Clone, Copy, Debug)]
pub struct Fetches {
    pub car: Entity,
}

/// On somebody alive, on foot, whom officers look after until medics come: an ambulance is sent as soon as one is free, without any
/// passer-by. **Core** writes it from the police, and takes it off when nobody has to come any more. They stay whose they are, and
/// where they are.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Patient {
    /// Too badly hurt to walk on: they are taken along, unless the ambulance had to stop more than 90 m away.
    pub badly: bool,
}
/// How far the medics are with a [`Patient`]. **Core** tells the police.
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cared {
    pub who: Entity,
    pub what: Aid,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Aid {
    /// A medic comes up to them, and needs room on both sides. Again after an interruption.
    Begun,
    /// They have some health again and can walk on.
    Patched,
    /// They lie on the stretcher: the person is despawned in this frame.
    Taken,
    /// Nobody comes, or nobody comes back. The last word about this [`Patient`], as the two before it are.
    NoWay,
}

/// Something for the radio to say.
#[derive(Message, Clone, Debug)]
pub struct News(pub String);

/// Where soldiers or the police fight a battle, as circles: nobody of ours goes in. **Core** keeps it up to date.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Fronts(pub Vec<(Vec2, f32)>);
