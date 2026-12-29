//! Building one's own property, as plain rules: the plots for sale, the shells and modules on them, the shapes those make, the stages
//! the building goes through, and what is saved. No engine here; the plugin, if there is one, lives behind the feature `game`.

pub mod plots;
pub mod save;
pub mod shape;
pub mod shells;
pub mod stages;

#[cfg(test)]
mod city_tests;
#[cfg(test)]
mod tests;
