//! Stands with bicycles. At five places of the city two green ones are for everybody, and beside them somebody has left a racer that
//! is theirs; at one house in the suburb both belong to somebody. How a bicycle rides is known to `oc-vehicles`, and what a theft
//! costs to the police.
//!
//! Without the feature `game` it is plain rules: the table [`stands::STANDS`], the boxes of a stand, and what stands there on a day.

#[cfg(feature = "game")]
pub mod plugin;
pub mod stands;
#[cfg(feature = "game")]
pub mod wants;

#[cfg(test)]
mod tests;
