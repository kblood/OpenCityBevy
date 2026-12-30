//! Playing together, as the screens see it: who is there, what the rules are, and what the player asks for. The game's net part
//! writes [`Party`] and reads [`PartyOrder`]; without one, nothing of this is shown.

use crate::canvas::Ink;
use glam::Vec3;

/// The colour of each player by number, the host first.
pub const INKS: [Ink; 4] = [[255, 208, 64, 255], [88, 214, 255, 255], [255, 120, 200, 255], [128, 232, 112, 255]];
pub fn ink(number: u8) -> Ink {
    INKS[number as usize % INKS.len()]
}

/// How much money one player can give another at a time.
pub const GIFTS: [i64; 3] = [50, 200, 1000];
/// The longest name, and the longest address.
pub const NAME_LONG: usize = 14;
pub const ADDRESS_LONG: usize = 40;
/// The longest thing said at once.
pub const SAY_LONG: usize = 60;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PartyState {
    #[default]
    Alone,
    /// Joining, not there yet.
    Looking,
    /// This game is open to friends.
    Open,
    /// In a friend's game.
    Joined,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PartyPlayer {
    pub number: u8,
    pub name: String,
    /// There and back, in milliseconds.
    pub ping: u32,
    pub at: Vec3,
    pub me: bool,
    /// How badly the police want them.
    pub stars: u8,
}

#[cfg_attr(feature = "game", derive(bevy::prelude::Resource))]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Party {
    /// This build can play together: the menus show the way in.
    pub available: bool,
    pub state: PartyState,
    /// Where friends find an open game.
    pub addresses: Vec<String>,
    pub port: u16,
    pub players: Vec<PartyPlayer>,
    pub shared_purse: bool,
    pub friendly_fire: bool,
    pub mode: String,
    /// The game being played: a player and their line.
    pub scores: Vec<(u8, String)>,
    pub seconds_left: Option<u32>,
    /// Why the last try did not work.
    pub trouble: String,
}

impl Party {
    /// Friends are in this city, so it does not stop for anybody.
    pub fn live(&self) -> bool {
        matches!(self.state, PartyState::Open | PartyState::Joined)
    }
    /// The host chooses the rules; before opening, this player will be the host.
    pub fn may_choose(&self) -> bool {
        matches!(self.state, PartyState::Alone | PartyState::Open)
    }
    pub fn player(&self, number: u8) -> Option<&PartyPlayer> {
        self.players.iter().find(|p| p.number == number)
    }
}

/// What the player asks of the net part.
#[cfg_attr(feature = "game", derive(bevy::prelude::Message))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PartyOrder {
    /// Opens this game, under the name in the settings.
    Open,
    /// Joins the address in the settings.
    Join,
    Leave,
    SharedPurse(bool),
    FriendlyFire(bool),
    NextMode,
    Give {
        to: u8,
        amount: i64,
    },
    /// Says something to everybody.
    Say(String),
}

/// A place in a list of players, as typed by somebody with a pad: up and down turn the last letter.
pub const WHEEL: &str = "abcdefghijklmnopqrstuvwxyz0123456789.:- ";

/// The text field being written in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Name,
    Address,
    /// Words to the others.
    Say,
}

impl Field {
    pub fn long(self) -> usize {
        match self {
            Field::Name => NAME_LONG,
            Field::Address => ADDRESS_LONG,
            Field::Say => SAY_LONG,
        }
    }
    /// Whether a letter may stand in it.
    pub fn takes(self, c: char) -> bool {
        match self {
            Field::Name => c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '.' | '_'),
            Field::Address => c.is_ascii_alphanumeric() || matches!(c, '.' | ':' | '-' | '[' | ']'),
            Field::Say => c.is_ascii_graphic() || c == ' ',
        }
    }
    /// The next or the last letter of the wheel that this field takes.
    pub fn turn(self, from: char, step: i32) -> char {
        let letters: Vec<char> = WHEEL.chars().filter(|c| self.takes(*c)).collect();
        let at = letters.iter().position(|c| *c == from.to_ascii_lowercase()).map_or(if step > 0 { -1 } else { 0 }, |i| i as i32);
        letters[(at + step).rem_euclid(letters.len() as i32) as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wheel_goes_round_and_keeps_to_what_a_field_takes() {
        assert_eq!(Field::Address.turn('z', 1), '0');
        assert_eq!(Field::Address.turn('a', -1), '-');
        assert!(Field::Address.turn('9', 1) == '.' && !Field::Address.takes(' '));
        assert_eq!(Field::Name.turn('-', 1), ' ');
    }
}
