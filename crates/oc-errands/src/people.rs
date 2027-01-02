//! Who they are: tables only. One file for each of them.

mod agatha;
mod amadou;
mod ambrose;
mod barnaby;
mod dolores;
mod emeric;
mod hattie;
mod ingrith;
mod juno;
mod leopoldine;
mod mina;
mod osric;
mod pell;
mod sunniva;

use crate::scenes::Scene;
use std::{
    collections::BTreeSet,
    f32::consts::{FRAC_PI_2, PI},
};

pub static PEOPLE: [&Person; 14] = [
    &juno::JUNO,
    &barnaby::BARNABY,
    &pell::PELL,
    &leopoldine::LEOPOLDINE,
    &mina::MINA,
    &osric::OSRIC,
    &ingrith::INGRITH,
    &amadou::AMADOU,
    &sunniva::SUNNIVA,
    &dolores::DOLORES,
    &emeric::EMERIC,
    &hattie::HATTIE,
    &ambrose::AMBROSE,
    &agatha::AGATHA,
];

/// What the city looks like because of them, in the same order.
pub static SCENES: [&[Scene]; 14] = [
    juno::SCENES,
    barnaby::SCENES,
    pell::SCENES,
    leopoldine::SCENES,
    mina::SCENES,
    osric::SCENES,
    ingrith::SCENES,
    amadou::SCENES,
    sunniva::SCENES,
    dolores::SCENES,
    emeric::SCENES,
    hattie::SCENES,
    ambrose::SCENES,
    agatha::SCENES,
];

pub struct Person {
    /// Goes into the save.
    pub id: &'static str,
    pub name: &'static str,
    /// For face, build and voice; the same in the mission files.
    pub seed: u32,
    pub looks: Looks,
    /// One line for the phone.
    pub about: &'static str,
    /// What they call out when the player first comes by.
    pub hail: &'static str,
    /// How a talk begins with somebody they are angry with, do not mind, or like.
    pub hello: [&'static str; 3],
    /// Answers to "How are you?", one after the other.
    pub how: &'static [&'static str],
    /// What they say first once this has been chosen, `mission/tag`, or a mission is over. The last that fits counts.
    pub after: &'static [(&'static str, &'static str)],
    /// Whom they tell of, and how.
    pub knows: &'static [(&'static str, &'static str)],
    pub quests: &'static [Quest],
    /// What a choice does to their opinion.
    pub minds: &'static [(&'static str, i8)],
    pub favour: Favour,
    /// How they offer it, and what they say when it is taken.
    pub favour_lines: [&'static str; 2],
    /// What somebody who knew them says when the player asks later.
    pub gone: &'static str,
    /// Morning, noon, evening, night: see [`part_of`].
    pub day: [Spot; 4],
    /// Another day once this has been chosen.
    pub moved: Option<(&'static str, [Spot; 4])>,
}

/// One of the mission files, as they ask for it.
pub struct Quest {
    pub id: &'static str,
    /// The mission's name, for the phone.
    pub name: &'static str,
    /// Their words. At most [`NOTE`](crate::talk::NOTE) letters, for the menu's note.
    pub offer: &'static str,
    /// How it went, for the phone: by `mission/tag`, or by the mission's own id. The first that fits counts.
    pub ends: &'static [(&'static str, &'static str)],
}
impl Quest {
    /// It comes after all the others and not in every city, so the favour does not wait for it.
    pub fn is_extra(&self) -> bool {
        self.id == "last-metres"
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Looks {
    pub top: u32,
    pub legs: u32,
    pub hat: Option<u32>,
    /// The colour of their hair, where it is written; otherwise the hair of their face, as their seed has it.
    pub hair: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub at: [f32; 2],
    pub yaw: f32,
    pub does: Does,
    /// "on the quay, by the bollards": after "they are".
    pub words: &'static str,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Does {
    Stand,
    /// Takes pictures.
    Film,
    /// On the phone.
    Call,
    Eats,
    Guitar,
    Umbrella,
}

/// Where somebody looks.
const SOUTH: f32 = 0.0;
const EAST: f32 = FRAC_PI_2;
const NORTH: f32 = PI;
const WEST: f32 = -FRAC_PI_2;

const fn spot(x: f32, z: f32, yaw: f32, does: Does, words: &'static str) -> Spot {
    Spot { at: [x, z], yaw, does, words }
}

/// What they give back once everything is done. It costs no money and is worth more than some.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Favour {
    /// Longer under water. Always.
    Breath,
    /// So many of a hundred back at every counter. Always.
    Rebate(i64),
    /// Something to wear, already in the wardrobe.
    Clothes(&'static str),
    /// To drive, sail or fly for a while: the model, its paint, and where it stands. A car stands in one of the city's own places at a
    /// kerb: there it fits between the parked ones.
    Lend(&'static str, u32, [f32; 2], f32),
    /// The police lose interest: at most two stars, and nobody watching.
    Calm,
    /// The nearest car is as new.
    Mend,
    /// All wounds.
    Patch,
    /// A bed until the next morning.
    Bed,
    /// Taken to one of these places: across, up and along, and where one looks there.
    Ride(&'static [(&'static str, [f32; 3], f32)]),
}
impl Favour {
    /// They do it when they are rung, too.
    pub fn by_phone(self) -> bool {
        matches!(self, Favour::Calm | Favour::Mend | Favour::Lend(..))
    }
    /// It is simply there, and nobody has to ask.
    pub fn always(self) -> bool {
        matches!(self, Favour::Breath | Favour::Rebate(_) | Favour::Clothes(_))
    }
    /// For the notice and the phone.
    pub fn text(self) -> &'static str {
        match self {
            Favour::Breath => "You stay under water twice as long",
            Favour::Rebate(_) => "Money back at every counter in the city",
            Favour::Clothes(_) => "Something to wear, in your wardrobe",
            Favour::Lend(..) => "Lends you something to get about in",
            Favour::Calm => "Makes two stars go away, once a day",
            Favour::Mend => "Mends the car next to you, once a day",
            Favour::Patch => "Patches you up, once a day",
            Favour::Bed => "A bed until morning, once a day",
            Favour::Ride(_) => "Takes you along",
        }
    }
}

/// Which part of the day it is: from 6, 11, 17 and 22 o'clock on.
pub fn part_of(hour: f32) -> usize {
    match hour {
        h if h < 6.0 => 3,
        h if h < 11.0 => 0,
        h if h < 17.0 => 1,
        h if h < 22.0 => 2,
        _ => 3,
    }
}

impl Person {
    pub fn first(&self) -> &'static str {
        self.name.split(' ').next().unwrap_or(self.name)
    }
    pub fn spot(&self, hour: f32, done: &BTreeSet<String>) -> &Spot {
        let day = self.moved.as_ref().filter(|(tag, _)| done.contains(*tag)).map_or(&self.day, |m| &m.1);
        &day[part_of(hour)]
    }
    /// Every place where they can be.
    pub fn spots(&self) -> impl Iterator<Item = &Spot> {
        self.day.iter().chain(self.moved.iter().flat_map(|m| &m.1))
    }
    pub fn is_done(&self, done: &BTreeSet<String>) -> bool {
        self.quests.iter().all(|q| q.is_extra() || done.contains(q.id))
    }
}

pub fn find(id: &str) -> Option<&'static Person> {
    PEOPLE.iter().copied().find(|p| p.id == id)
}
/// Who asks for this mission.
pub fn who_asks(mission: &str) -> Option<&'static Person> {
    PEOPLE.iter().copied().find(|p| p.quests.iter().any(|q| q.id == mission))
}
