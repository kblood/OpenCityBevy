//! Residents with a home, a job and a day, worked out from their number and the city's seed. Plain rules, no engine code.
//!
//! - [`world`]: the places of both towns with their doors on a pavement, and the walking distances between them.
//! - [`people`]: who resident number `n` is (name, sort, home, job, habits, friends). Same number, same answer.
//! - [`day`]: where a resident is at a day and an hour, computed from the day's plan, never by stepping through the hours.
//! - [`entrances`]: the street door of each home building, on an outer wall with a free way to the pavement.
//! - [`near`]: who is out of doors near a place, cheap to ask often.
//!
//! Nothing here reads a clock or random state: the only inputs are the cities on disk, the seed in them, the number, the day and the hour.

pub mod day;
pub mod entrances;
pub mod near;
pub mod people;
pub mod visit;
pub mod world;

pub use day::{Itinerary, Leg, Where, plan, where_is};
pub use people::{Group, Habit, Job, Resident, Shift};
pub use visit::Residents;
pub use world::{Kind, Lives, Place, Town, WALK};

#[cfg(test)]
mod tests;
