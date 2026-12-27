//! The workshop: engine, brakes, tyres, suspension, armour, tyre smoke, paint in two colours, wheels, spoiler, windows, plates and
//! horn. The rules know no Bevy: what can be fitted and what it does ([`tune`]), the page ([`page`]), the shapes ([`shape`]) and
//! the list of his cars in the save ([`book`]). The plugin opens the page; core drives and draws by what is fitted.

pub mod book;
pub mod decal;
pub mod page;
#[cfg(feature = "game")]
pub mod plugin;
pub mod shape;
pub mod tune;
pub mod wants;

#[cfg(test)]
mod tests;
