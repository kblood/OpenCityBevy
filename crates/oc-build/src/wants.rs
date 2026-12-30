//! What the game needs from this crate beyond `oc-contract`: boxes to draw and to make solid. The same fields as the economy's
//! `Block`, so the root joins them without a conversion of meaning.

use bevy::prelude::*;

/// A box in the world: centre `[x, y, z]`, size along its own axes, its turn about `y`, and `0xRRGGBB`. `solid` is false only for
/// paint on the ground.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Block {
    pub centre: [f32; 3],
    pub size: [f32; 3],
    pub yaw: f32,
    pub colour: u32,
    pub solid: bool,
}

/// The boxes of one key, drawn and solid. The same key again replaces them; an empty list removes them. **Core answers**, as it
/// does for the economy's message of the same name.
#[derive(Message, Clone, Debug)]
pub struct Blocks {
    pub key: String,
    pub blocks: Vec<Block>,
}

/// The town's filling on a ground, `[min x, min z, max x, max z]`, has been taken out or put back: a plot's filling and collision
/// go when it is built, and come back if it is not owned. **Whatever draws the city builds those tiles again.**
#[derive(Message, Clone, Copy, Debug)]
pub struct Changed {
    pub ground: [f32; 4],
}
