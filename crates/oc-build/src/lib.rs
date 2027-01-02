//! Building one's own property, as plain rules: the plots for sale, the shells and modules on them, the shapes those make, the stages
//! the building goes through, what is saved, and the menu's rules. The plugin behind the feature `game` puts it in the world.
//!
//! The plugin's tests (`plugin::tests`) only compile with the feature on. A run without it reports fewer tests and says
//! nothing about them, so always run them with `cargo test -p oc-build --lib --tests --features game`.

pub mod frame;
pub mod plots;
pub mod save;
pub mod scaffold;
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
