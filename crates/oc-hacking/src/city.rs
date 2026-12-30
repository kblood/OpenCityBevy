//! What the city gives out: a cash machine pays out a little, and a few more things are in the world. The time a crossing stays green,
//! and how long a block's lamps stay out, are in [`crate::world::What`].

/// What a cash machine pays out in one go.
pub const PAYOUT: i64 = 300;

/// The money a payout gives. A machine that is not ready gives nothing; see `World::ready`.
pub fn payout() -> i64 {
    PAYOUT
}
