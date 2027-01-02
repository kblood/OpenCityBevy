//! What the city looks like because of a quest: things and people that are there while it goes on, or for good after a choice.

use crate::people::{Does, Looks};
use std::collections::BTreeSet;

/// A box. Everything is built of them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Brick {
    pub at: [f32; 2],
    /// Its underside over the ground, or over the water.
    pub up: f32,
    /// Wide, high, long.
    pub size: [f32; 3],
    pub yaw: f32,
    pub colour: u32,
    pub solid: bool,
}
pub const fn brick(x: f32, z: f32, up: f32, size: [f32; 3], colour: u32) -> Brick {
    Brick { at: [x, z], up, size, yaw: 0.0, colour, solid: true }
}
impl Brick {
    /// Nobody bumps into it.
    pub const fn airy(self) -> Brick {
        Brick { solid: false, ..self }
    }
    pub const fn turned(self, yaw: f32) -> Brick {
        Brick { yaw, ..self }
    }
}

/// Somebody who is there and has a word to say, but nothing to ask.
#[derive(Clone, Copy, Debug)]
pub struct Extra {
    pub name: &'static str,
    pub seed: u32,
    pub looks: Looks,
    pub at: [f32; 2],
    pub yaw: f32,
    pub does: Does,
    /// Said when the player comes by, a new one each time.
    pub says: &'static [&'static str],
}
pub const fn extra(
    name: &'static str,
    seed: u32,
    (top, legs): (u32, u32),
    at: [f32; 2],
    yaw: f32,
    does: Does,
    says: &'static [&'static str],
) -> Extra {
    Extra { name, seed, looks: Looks { top, legs, hat: None, hair: None }, at, yaw, does, says }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum When {
    /// For good, once this was chosen or done: `mission/tag`, or the mission's id.
    After(&'static str),
    /// Once this was chosen or done, until that mission begins.
    Until(&'static str, &'static str),
    /// While this mission is at one of these goals, counted from 0: from, and up to and with.
    During(&'static str, usize, usize),
}

pub struct Scene {
    /// Part of the key of its boxes.
    pub id: &'static str,
    pub when: When,
    /// Its middle: how near it is counts from here.
    pub at: [f32; 2],
    pub bricks: &'static [Brick],
    pub folk: &'static [Extra],
}
impl Scene {
    pub fn is_on(&self, done: &BTreeSet<String>, playing: Option<(&str, usize)>) -> bool {
        match self.when {
            When::After(what) => done.contains(what),
            When::Until(what, mission) => done.contains(what) && !done.contains(mission) && playing.is_none_or(|(m, _)| m != mission),
            When::During(id, from, to) => playing.is_some_and(|(m, goal)| m == id && (from..=to).contains(&goal)),
        }
    }
}

pub const WOOD: u32 = 0x8a6b45;
pub const DARK: u32 = 0x3a3d42;
pub const PALE: u32 = 0xe6e1d3;
pub const STEEL: u32 = 0x8f979c;

/// All of them. Each stands with whoever's story it belongs to.
pub fn all() -> impl Iterator<Item = &'static Scene> {
    crate::people::SCENES.iter().copied().flatten()
}
