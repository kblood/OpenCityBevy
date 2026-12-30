//! Between the wire and the game. The wire (feature `wire`) carries these; the rest of the game never names the network library, and
//! every other part can be tested with nothing but these messages.

use crate::protocol::{Friend, NetId, Word};
use bevy::prelude::*;

/// What this program is just now. Written by the wire; everybody may ask it, also in run conditions: [`alone`], [`host`], [`guest`].
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Side {
    #[default]
    Alone,
    Host,
    /// With its own number, 1 to 3.
    Guest(u8),
}
pub fn alone(side: Option<Res<Side>>) -> bool {
    side.is_none_or(|s| *s == Side::Alone)
}
pub fn host(side: Option<Res<Side>>) -> bool {
    side.is_some_and(|s| *s == Side::Host)
}
pub fn guest(side: Option<Res<Side>>) -> bool {
    side.is_some_and(|s| matches!(*s, Side::Guest(_)))
}

/// Everybody who plays, the host first. Written by the wire on every machine.
#[derive(Resource, Clone, Debug, Default)]
pub struct Friends(pub Vec<Friend>);

/// On a game entity (a person or a vehicle, not its mirror) that has a number. The mirrors write it on what is kept here, the puppets
/// on the others'; words that name a thing are turned into entities by it. Who keeps it is [`crate::protocol::Kept`] on the mirror.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Numbered(pub NetId);

/// The score of the game being played, for the screen. The host's modes write it; on a guest it is what the host last sent.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Scoreboard {
    /// A player and their line.
    pub rows: Vec<(u8, String)>,
    pub seconds_left: Option<f32>,
}

/// This machine's player gives money to another.
#[derive(Message, Clone, Copy, Debug)]
pub struct GiveMoney {
    pub to: u8,
    pub amount: i64,
}

// ---- requests to the wire ------------------------------------------------------------------------------------------------

/// Opens this game for friends.
#[derive(Message, Clone, Debug)]
pub struct Open {
    pub port: u16,
    pub name: String,
}
#[derive(Message, Clone, Debug)]
pub struct Join {
    /// `address` or `address:port`.
    pub address: String,
    pub name: String,
}
/// Closes the open game, or leaves the host's.
#[derive(Message, Clone, Copy, Debug)]
pub struct Leave;

/// To one player, or to everybody else.
#[derive(Message, Clone, Debug)]
pub struct SendWord {
    pub to: Option<u8>,
    pub what: Word,
}

// ---- facts from the wire -------------------------------------------------------------------------------------------------

/// On every machine.
#[derive(Message, Clone, Debug)]
pub struct Came {
    pub number: u8,
    pub name: String,
}
/// On every machine, whether said or lost.
#[derive(Message, Clone, Copy, Debug)]
pub struct Went {
    pub number: u8,
}
/// On a guest whose game with the host is over, or never began.
#[derive(Message, Clone, Debug)]
pub struct Cut {
    pub why: String,
}
#[derive(Message, Clone, Debug)]
pub struct HeardWord {
    pub from: u8,
    pub what: Word,
}

/// The host: each player's [`Word::Install`](crate::protocol::Word::Install), by number.
#[derive(Resource, Clone, Debug, Default)]
pub struct Installs(pub std::collections::BTreeMap<u8, u64>);

/// The messages and resources of the seam. Every part of the game that uses them adds this; adding it twice does no harm.
pub fn add(app: &mut App) {
    app.init_resource::<Side>().init_resource::<Friends>().init_resource::<Scoreboard>().init_resource::<Installs>();
    app.init_resource::<crate::protocol::Rules>().add_message::<GiveMoney>();
    app.add_message::<Open>().add_message::<Join>().add_message::<Leave>();
    app.add_message::<SendWord>().add_message::<HeardWord>();
    app.add_message::<Came>().add_message::<Went>().add_message::<Cut>();
}
