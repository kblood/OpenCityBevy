//! People who live in the city. Each has a face, a day, an opinion of the player that remembers, a few things to ask for, and
//! something to give back. What happens in a quest is a mission file with `asked_by`; this crate knows who asks for it, when, and what
//! the city looks like afterwards. See `docs/PEOPLE.md`.
//!
//! Without the feature `game` it is plain rules. All that is said and all places are tables: [`people::PEOPLE`], [`scenes::SCENES`].

pub mod life;
pub mod people;
pub mod phone;
#[cfg(feature = "game")]
pub mod plugin;
pub mod scenes;
pub mod talk;
#[cfg(feature = "game")]
pub mod wants;

#[cfg(test)]
mod tests;
