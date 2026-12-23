//! What this crate needs that `oc-contract` does not have.

pub use crate::places::Block;
use bevy::prelude::*;

/// The machines on their walls. **Core answers** as it does for the economy's message of the same name.
#[derive(Message, Clone, Debug)]
pub struct Blocks {
    pub key: String,
    pub blocks: Vec<Block>,
}
