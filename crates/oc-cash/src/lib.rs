//! The cash machines of the city, on the walls of the bank, of shops, stations and towers, and the account behind them. What is in
//! the account is safe: no arrest and no hospital takes any of it.
//!
//! Without the feature `game` it is plain rules: [`places`] is where the machines are and what they are built of, [`account`] what
//! moves between the pocket and the bank.

pub mod account;
pub mod places;
#[cfg(feature = "game")]
pub mod plugin;
#[cfg(feature = "game")]
pub mod wants;

#[cfg(test)]
mod tests;
