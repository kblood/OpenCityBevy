//! What this crate needs or offers that `oc-contract` does not have yet, and who answers it.

use crate::{facts::Kind, uniform::Uniform};
use bevy::prelude::*;
use std::collections::HashSet;

// ---- others answer ------------------------------------------------------------------------------------------------------

/// At least this many stars. **The police answer**: core copies it into their message of the same name. Sent when somebody goes
/// into the depot (4) and when a vehicle is stolen there (5).
#[derive(Message, Clone, Copy, Debug)]
pub struct SetStars {
    pub stars: u8,
}

/// The army sees the player here. **The police answer**, if they like: they then know it too. Sent about once a second.
#[derive(Message, Clone, Copy, Debug)]
pub struct Spotted {
    /// Who saw it stands or flies there.
    pub from: Vec3,
    pub at: Vec3,
}

/// One box of [`Blocks`], with the same fields as the economy's.
#[derive(Clone, Copy, Debug)]
pub struct Block {
    pub centre: Vec3,
    pub size: Vec3,
    pub yaw: f32,
    pub colour: u32,
    pub solid: bool,
}
/// Draw these boxes and make the solid ones solid. The same key replaces them, an empty list takes them away. **Core answers** as it
/// does the economy's message of the same name. Keys: `army/depot`, which never changes, and `army/shutter/boom`, `.../block` and
/// `.../wreck`, which do (core lets boxes go again only when their key says shutter).
#[derive(Message, Clone, Debug)]
pub struct Blocks {
    pub key: String,
    pub blocks: Vec<Block>,
}

/// An explosion. **The vehicles crate answers** (its message of the same name).
#[derive(Message, Clone, Copy, Debug)]
pub struct Blast {
    pub at: Vec3,
    pub by: Option<Entity>,
    /// 1 is a car.
    pub size: f32,
}

/// A round of a mounted gun hit a vehicle. **The vehicles crate answers**: the same as combat's `ShotCar` and its own `HitCar`.
#[derive(Message, Clone, Copy, Debug)]
pub struct ShotCar {
    pub car: Entity,
    pub by: Option<Entity>,
    pub amount: f32,
    pub at: Vec3,
    pub way: Vec3,
}

/// An army vehicle pushes a standing car out of its way: add this to its velocity. **The vehicles crate has the same message**, which
/// core answers; it wakes a parked or guided car.
#[derive(Message, Clone, Copy, Debug)]
pub struct Shove {
    pub car: Entity,
    pub change: Vec3,
}

/// Lanes behind a roadblock. **Traffic reads it** like the police's `RedLanes`: core joins both sets.
#[derive(Resource, Clone, Debug, Default)]
pub struct ClosedLanes(pub HashSet<String>);

/// Where soldiers fight now, as circles (middle, radius); empty without them. **This crate writes it** each frame, and core copies it
/// into the police's resource of the same name: they wait outside and put no roadblock there.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct ArmyFront(pub Vec<(Vec2, f32)>);

// ---- for drawing and sound ----------------------------------------------------------------------------------------------

/// On every soldier, dead or alive. **Figures** dress them by it instead of as officers.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct Soldier {
    pub uniform: Uniform,
}

/// On every army vehicle, also a stolen one. Core turns the model's parts `turret` and `gun` by it: yaw to the left about the turret's
/// pivot, pitch up about the gun's. **Vehicles** take only `armour` of each damage.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct ArmyVehicle {
    pub kind: Kind,
    pub yaw: f32,
    pub pitch: f32,
    pub armour: f32,
}

/// The army's helicopter, with `Body` (feet of the skids, yaw) and `Owner`. **Core draws** `army_heli` with it, turns the parts
/// `main_rotor` and `tail_rotor` and gives it the sound `rotor`. `Body` never becomes a car or a person.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct Gunship {
    /// Nose down, and lean to the left, in radians.
    pub nose: f32,
    pub bank: f32,
    /// The gun under the nose, in its own frame.
    pub gun_yaw: f32,
    pub gun_pitch: f32,
    /// 0 stands still, 1 full.
    pub rotor: f32,
    pub smoking: bool,
    /// It lies on the ground, burnt out.
    pub wreck: bool,
}

/// Smoke from a grenade, on an entity with a `Body`; `size` is its radius now. This crate already sends `Fx::Smoke` for it. **Whoever
/// has eyes** (police, gangs) should not see through it.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct SmokeCloud {
    pub size: f32,
}

/// Clouds of smoke (middle, radius) of others, such as the player's: soldiers do not see through them either. **Core writes it.**
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Smokes(pub Vec<(Vec3, f32)>);

/// What hides the player besides walls and smoke, as the police have it. **Core writes it.**
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Concealed {
    /// The head is below the surface: nobody sees them from further off than [`crate::UNDER`].
    pub under_water: bool,
    /// In a house or under the roof of a hideout: nobody sees them from the air. On the ground the walls decide.
    pub indoors: bool,
}

// ---- this crate answers -------------------------------------------------------------------------------------------------

/// Something hit the helicopter. Shots in `Fired` that pass through it are counted here already; send it for blasts and for
/// weapons that do not write `Fired`.
#[derive(Message, Clone, Copy, Debug)]
pub struct HitAircraft {
    pub craft: Entity,
    pub by: Option<Entity>,
    /// What it would do to a person's chest.
    pub amount: f32,
}

/// Missions set it, for example Reserve Duty: while `quiet` is on, the depot raises the alarm only when a guard sees the player
/// or a shot falls. While `guests` is on, the barrier is up and the guards take the player for somebody who belongs there, until a
/// shot falls, somebody is hurt, or the player takes a vehicle before their eyes; that alarm ends it, whatever this says, until it
/// is switched on anew. Both off with the player inside raises the alarm at once.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DepotRules {
    pub quiet: bool,
    pub guests: bool,
}

/// For missions.
#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub enum DepotEvent {
    Entered,
    Alarm,
    /// The player took a parked vehicle. It belongs to core now; a mission may take it with `Release`.
    Stolen {
        car: Entity,
        model: &'static str,
    },
    /// And got away from the depot with it.
    Away {
        car: Entity,
    },
}

/// For missions, the radio and statistics.
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub enum HuntEvent {
    Began,
    /// They break off.
    Withdraws,
    Over,
}
