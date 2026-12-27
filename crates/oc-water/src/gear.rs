//! What a diver buys: what each piece costs, what it is good for, and where it hangs on the board on the pontoon.

use crate::{
    deep::{Dive, TANK_AIR},
    water::RACK,
};
use glam::Vec3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gear {
    Fins,
    Lamp,
    Suit,
    Twins,
    /// Not worn: it goes along in every boat the player steers.
    Sounder,
}
impl Gear {
    pub const ALL: [Gear; 5] = [Gear::Fins, Gear::Lamp, Gear::Suit, Gear::Twins, Gear::Sounder];
    pub fn name(self) -> &'static str {
        match self {
            Gear::Fins => "Fins",
            Gear::Lamp => "Diving lamp",
            Gear::Suit => "Diving suit",
            Gear::Twins => "Twin tanks",
            Gear::Sounder => "Echo sounder",
        }
    }
    pub fn price(self) -> i64 {
        match self {
            Gear::Fins => 90,
            Gear::Lamp => 120,
            Gear::Suit => 350,
            Gear::Twins => 600,
            Gear::Sounder => 260,
        }
    }
    /// What the player reads who has just bought it.
    pub fn does(self) -> &'static str {
        match self {
            Gear::Fins => "YOU SWIM FASTER",
            Gear::Lamp => "LIGHT WHERE IT IS DARK",
            Gear::Suit => "DOWN TO 45 METRES · A WRECK IS ON YOUR MAP",
            Gear::Twins => "AIR FOR FOUR MINUTES",
            Gear::Sounder => "YOUR BOAT HEARS WHAT LIES ON THE BED",
        }
    }
    /// The foot of the board where it hangs, on the side one stands on.
    pub fn at(self) -> Vec3 {
        let step = (RACK[1].x - RACK[0].x) / Gear::ALL.len() as f32;
        Vec3::new(RACK[0].x + step * (self as u8 as f32 + 0.5), RACK[0].y, RACK[0].z)
    }
    fn bit(self) -> u8 {
        1 << self as u8
    }
}

/// From here on the water presses too hard: with bare skin, and in the suit.
pub const BARE: f32 = 20.0;
pub const SUITED: f32 = 45.0;
/// So many metres before that the player is told.
pub const WARNS: f32 = 2.0;
/// Health a second for each metre too deep, and the most of it.
const PRESSES: f32 = 2.0;
const CRUSHES: f32 = 14.0;

impl Dive {
    pub fn has(&self, g: Gear) -> bool {
        self.gear & g.bit() != 0
    }
    pub fn gets(&mut self, g: Gear) {
        self.gear |= g.bit();
    }
    /// So many times as long as on a plain breath the air lasts.
    pub fn air(&self, learnt: bool) -> f32 {
        match () {
            _ if self.has(Gear::Twins) => 2.0 * TANK_AIR,
            _ if self.tank => TANK_AIR,
            _ if learnt => 2.0,
            _ => 1.0,
        }
    }
    /// Whether there is anything to put on.
    pub fn owns(&self) -> bool {
        self.tank || self.gear & !Gear::Sounder.bit() != 0
    }
    /// What is on them now: nothing while it is packed away.
    pub fn worn(&self) -> Dive {
        if self.off { Dive::default() } else { Dive { tank: self.breathes(), gear: self.gear, ..Dive::default() } }
    }
    fn breathes(&self) -> bool {
        self.tank || self.has(Gear::Twins)
    }
    pub fn pace(&self) -> f32 {
        if self.has(Gear::Fins) { 1.35 } else { 1.0 }
    }
    pub fn deepest(&self) -> f32 {
        if self.has(Gear::Suit) { SUITED } else { BARE }
    }
    /// Harm a second at this depth.
    pub fn crush(&self, deep: f32) -> f32 {
        ((deep - self.deepest()) * PRESSES).clamp(0.0, CRUSHES)
    }
}
