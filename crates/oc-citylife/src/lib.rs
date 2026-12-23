//! Places in the city that live by the hour: the beach by day and round a fire at night, the promenade, a club street, a market on
//! Saturdays, a concert on Fridays, a funfair with a wheel to ride, fireworks, and the people who work while others sleep.
//!
//! [`places`] is the list of all of it, [`hours`] says when it is open, [`shapes`] what stands there, [`poses`] what the people do
//! with their hands. The `plugin` (feature `game`) brings the people, at most [`crowd::CAP`] in the whole city with the usual quality,
//! and only where the player is near. Nothing here needs Bevy but the plugin and its `wants`.

pub mod crowd;
pub mod fireworks;
pub mod games;
pub mod hours;
pub mod places;
#[cfg(feature = "game")]
pub mod plugin;
pub mod poses;
pub mod shapes;
#[cfg(test)]
mod tests;
pub mod volley;
#[cfg(feature = "game")]
pub mod wants;
pub mod wheel;
