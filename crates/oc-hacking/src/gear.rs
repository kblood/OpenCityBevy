//! The gear a hacker owns and what it reaches: the phone that comes with the game, a field handset, a ruggedised rig, the software
//! for each kind of target, and the small network plants that give reach to a place from far away. Gear is bought once and kept.

use crate::target::{LEVELS, Software, Target};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// The devices one holds, from the phone up. The best one decides the highest level that may be tried.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Device {
    /// The phone: level 1, and 8 m.
    Phone,
    /// The field handset: level 2, and 25 m.
    Handset,
    /// The ruggedised rig with the long aerial: every level, and 60 m.
    Rig,
}

impl Device {
    pub fn level(self) -> u8 {
        match self {
            Device::Phone => 1,
            Device::Handset => 2,
            Device::Rig => LEVELS,
        }
    }
    /// How far away a target may be, in metres, when the player stands with it.
    pub fn reach(self) -> f32 {
        match self {
            Device::Phone => 8.0,
            Device::Handset => 25.0,
            Device::Rig => 60.0,
        }
    }
    pub fn price(self) -> i64 {
        match self {
            Device::Phone => 0,
            Device::Handset => 450,
            Device::Rig => 2_400,
        }
    }
}

/// Software a phone runs. Each one is bought once.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Tool {
    Doors,
    Cars,
    City,
}
impl Tool {
    pub fn price(self) -> i64 {
        match self {
            Tool::Doors => 600,
            Tool::Cars => 700,
            Tool::City => 500,
        }
    }
    pub fn software(self) -> Software {
        match self {
            Tool::Doors => Software::Doors,
            Tool::Cars => Software::Cars,
            Tool::City => Software::City,
        }
    }
}

/// Metres from a planted box in which every target of its place is in reach.
pub const PLANT_REACH: f32 = 300.0;
/// What one plant costs.
pub const PLANT_PRICE: i64 = 900;

/// Why a target cannot be reached now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The best device is not high enough for this target's level.
    TooHard,
    /// The phone has not got the software for this kind of target.
    NoSoftware(Software),
    /// Too far away, and no plant at this place.
    TooFar,
}

/// What a player owns.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kit {
    pub device: Option<Device>,
    pub tools: BTreeSet<Tool>,
    /// The places whose network cabinet has a plant of ours.
    pub plants: BTreeSet<u32>,
}

/// What a purchase can fail on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Short {
    /// Not enough money.
    Money,
    /// Already owned.
    Owned,
    /// The device must be bought in turn: a rig needs a handset first.
    Order,
}

impl Kit {
    /// A new player's kit: the phone and no software.
    pub fn new() -> Kit {
        Kit::default()
    }

    /// The best device, the phone if none is owned.
    pub fn best(&self) -> Device {
        self.device.unwrap_or(Device::Phone)
    }

    /// The highest level one may try with what is owned.
    pub fn level(&self) -> u8 {
        self.best().level()
    }

    /// Buys a device. A rig needs a handset first, and each device once.
    pub fn buy_device(&mut self, device: Device, funds: i64) -> Result<i64, Short> {
        // The best device defaults to the phone, so a phone or anything below what is owned is already had.
        if device <= self.best() {
            return Err(Short::Owned);
        }
        if device == Device::Rig && self.device != Some(Device::Handset) {
            return Err(Short::Order);
        }
        if funds < device.price() {
            return Err(Short::Money);
        }
        self.device = Some(device);
        Ok(device.price())
    }

    /// Buys a piece of software.
    pub fn buy_tool(&mut self, tool: Tool, funds: i64) -> Result<i64, Short> {
        if self.tools.contains(&tool) {
            return Err(Short::Owned);
        }
        if funds < tool.price() {
            return Err(Short::Money);
        }
        self.tools.insert(tool);
        Ok(tool.price())
    }

    /// Buys a plant for a place, and says where it went in. A place has one.
    pub fn buy_plant(&mut self, place: u32, funds: i64) -> Result<i64, Short> {
        if self.plants.contains(&place) {
            return Err(Short::Owned);
        }
        if funds < PLANT_PRICE {
            return Err(Short::Money);
        }
        self.plants.insert(place);
        Ok(PLANT_PRICE)
    }

    /// Whether the phone, the device or a plant reaches the target when the player stands `distance` metres from it.
    /// The level is set by the device alone; a plant only gives the reach.
    pub fn reaches(&self, target: &Target, distance: f32) -> Result<(), Refusal> {
        if target.level > self.level() {
            return Err(Refusal::TooHard);
        }
        if let Some(need) = target.kind.software()
            && !self.tools.iter().any(|t| t.software() == need)
        {
            return Err(Refusal::NoSoftware(need));
        }
        let planted = target.place.is_some_and(|p| self.plants.contains(&p));
        let reach = if planted { PLANT_REACH } else { self.best().reach() };
        if distance <= reach { Ok(()) } else { Err(Refusal::TooFar) }
    }
}
