//! Building one's own property, as plain rules: the plots for sale, the shells and modules on them, the shapes those make, the stages
//! the building goes through, what is saved, and the menu's rules. The plugin behind the feature `game` puts it in the world.

pub mod frame;
pub mod plots;
pub mod save;
pub mod shape;
pub mod shells;
pub mod stages;
pub mod yard;

#[cfg(feature = "game")]
pub mod plugin;
#[cfg(feature = "game")]
pub mod wants;

#[cfg(test)]
mod city_tests;
#[cfg(test)]
mod tests;
