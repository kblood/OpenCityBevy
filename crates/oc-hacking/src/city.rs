//! What the city gives out: a cash machine pays out a little, once a game day, and the lamps and crossings are in the world. The time a
//! crossing stays held, and how long a block's lamps stay out, are in [`crate::world::What`].

/// What a cash machine pays out in one go. It is crime money: it goes to the dirty purse (see `oc_contract::Dirty`).
pub const PAYOUT: i64 = 300;
/// A game day in seconds, as `oc-sky` counts it. A cash machine pays out once in each.
pub const DAY: f32 = 2880.0;

/// The money a payout gives. A machine that is not ready gives nothing; see `World::ready`.
pub fn payout() -> i64 {
    PAYOUT
}
