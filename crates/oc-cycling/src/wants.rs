//! What this crate needs beyond `oc-contract`, and who answers it.

pub use crate::stands::Block;
use bevy::prelude::*;

/// The hoops and the sign of a stand, sent once. **Core answers** as it does for the economy's message of the same name.
#[derive(Message, Clone, Debug)]
pub struct Blocks {
    pub key: String,
    pub blocks: Vec<Block>,
}
