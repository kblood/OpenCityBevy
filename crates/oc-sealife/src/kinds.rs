//! Who lives in the water, and what is known about them.

use crate::geo::within;

/// The first twelve are those that bite on a hook, in the order and with the hours of the fishing game.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Kind {
    Herring,
    Mackerel,
    Flounder,
    Garfish,
    Cod,
    Bass,
    Eel,
    Tuna,
    Perch,
    Roach,
    Pike,
    Carp,
    Damsel,
    Angel,
    Wrasse,
    Anthias,
    Grouper,
    /// The one old fish everybody knows.
    Landlord,
    Barracuda,
    Ray,
    Moray,
    Octopus,
    Squid,
    Jelly,
    Turtle,
    Lobster,
    Crab,
    Starfish,
    Seahorse,
    FlyingFish,
    ReefShark,
    Whale,
    Manatee,
}
use Kind::*;

pub const KINDS: usize = 33;

/// The waters of the fishing game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Waters {
    Harbour,
    Bay,
    Lake,
}

pub struct Facts {
    pub kind: Kind,
    /// One word, for scripts.
    pub name: &'static str,
    /// As the camera and the biologist name it.
    pub title: &'static str,
    /// Least and greatest length in metres. A little more than in life: they have to be seen in few pixels.
    pub length: (f32, f32),
    /// From here on the plain shape is enough: then it is some fifteen pixels long. And up to here it is drawn at all.
    pub near: f32,
    pub far: f32,
    /// Metres a second when nothing is the matter.
    pub pace: f32,
    /// The biologist wants it from the reef.
    pub reef: bool,
}

const fn row(kind: Kind, name: &'static str, title: &'static str, length: (f32, f32), near: f32, far: f32, pace: f32, reef: bool) -> Facts {
    Facts { kind, name, title, length, near, far, pace, reef }
}

pub const FACTS: [Facts; KINDS] = [
    row(Herring, "herring", "herring", (0.24, 0.32), 5.0, 32.0, 1.3, false),
    row(Mackerel, "mackerel", "mackerel", (0.32, 0.46), 7.0, 38.0, 1.8, false),
    row(Flounder, "flounder", "flounder", (0.32, 0.5), 9.0, 30.0, 0.7, false),
    row(Garfish, "garfish", "garfish", (0.55, 0.8), 8.0, 40.0, 1.5, false),
    row(Cod, "cod", "cod", (0.6, 1.1), 12.0, 40.0, 0.6, false),
    row(Bass, "bass", "sea bass", (0.5, 0.85), 11.0, 40.0, 1.0, false),
    row(Eel, "eel", "eel", (0.7, 1.1), 10.0, 30.0, 0.5, false),
    row(Tuna, "tuna", "tuna", (1.3, 1.9), 18.0, 60.0, 3.4, false),
    row(Perch, "perch", "perch", (0.25, 0.4), 6.0, 32.0, 0.6, false),
    row(Roach, "roach", "roach", (0.2, 0.32), 5.0, 30.0, 0.7, false),
    row(Pike, "pike", "pike", (0.8, 1.3), 13.0, 40.0, 0.4, false),
    row(Carp, "carp", "carp", (0.55, 0.9), 11.0, 40.0, 0.35, false),
    row(Damsel, "damsel", "damselfish", (0.14, 0.2), 3.5, 24.0, 0.35, true),
    row(Angel, "angelfish", "angelfish", (0.3, 0.42), 7.0, 30.0, 0.4, true),
    row(Wrasse, "wrasse", "parrot wrasse", (0.45, 0.7), 10.0, 34.0, 0.6, true),
    row(Anthias, "anthias", "anthias", (0.15, 0.2), 3.5, 24.0, 0.45, true),
    row(Grouper, "grouper", "grouper", (0.9, 1.3), 16.0, 36.0, 0.4, true),
    row(Landlord, "landlord", "Landlord", (2.5, 2.5), 24.0, 40.0, 0.45, true),
    row(Barracuda, "barracuda", "barracuda", (1.1, 1.5), 15.0, 40.0, 0.8, true),
    row(Ray, "ray", "stingray", (1.3, 1.8), 16.0, 40.0, 1.6, true),
    row(Moray, "moray", "moray eel", (1.7, 2.1), 14.0, 30.0, 0.0, true),
    row(Octopus, "octopus", "octopus", (0.9, 1.2), 14.0, 30.0, 1.8, true),
    row(Squid, "squid", "squid", (0.4, 0.6), 8.0, 36.0, 1.0, false),
    row(Jelly, "jellyfish", "jellyfish", (0.6, 1.0), 12.0, 40.0, 0.1, false),
    row(Turtle, "seaturtle", "sea turtle", (1.1, 1.4), 18.0, 60.0, 0.7, true),
    row(Lobster, "lobster", "lobster", (0.5, 0.7), 9.0, 22.0, 0.12, true),
    row(Crab, "crab", "crab", (0.28, 0.4), 7.0, 28.0, 0.35, true),
    row(Starfish, "starfish", "starfish", (0.28, 0.42), 10.0, 28.0, 0.0, true),
    row(Seahorse, "seahorse", "seahorse", (0.28, 0.36), 9.0, 16.0, 0.0, true),
    row(FlyingFish, "flyingfish", "flying fish", (0.35, 0.45), 14.0, 70.0, 9.0, false),
    row(ReefShark, "reefshark", "reef shark", (1.7, 2.1), 20.0, 50.0, 1.1, true),
    row(Whale, "whale", "whale", (7.5, 12.5), 110.0, 460.0, 2.2, false),
    row(Manatee, "manatee", "manatee", (2.6, 3.2), 24.0, 70.0, 0.45, false),
];

impl Kind {
    pub fn all() -> impl Iterator<Item = Kind> {
        FACTS.iter().map(|f| f.kind)
    }
    pub fn facts(self) -> &'static Facts {
        &FACTS[self as usize]
    }
    pub fn name(self) -> &'static str {
        self.facts().name
    }
    pub fn title(self) -> &'static str {
        self.facts().title
    }
    pub fn bit(self) -> u64 {
        1 << self as u8
    }
}

/// One of the twelve, as the fishing game has it: how common in the harbour, the bay and the lake, and when.
pub struct Bites {
    pub kind: Kind,
    pub common: [f32; 3],
    pub hours: (f32, f32),
    /// So many keep together; 1 lives alone.
    pub school: usize,
}
const fn bites(kind: Kind, common: [f32; 3], hours: (f32, f32), school: usize) -> Bites {
    Bites { kind, common, hours, school }
}
pub const BITES: [Bites; 12] = [
    bites(Herring, [5.0, 2.0, 0.0], (6.0, 20.0), 24),
    bites(Mackerel, [4.0, 4.0, 0.0], (8.0, 19.0), 16),
    bites(Flounder, [3.0, 1.0, 0.0], (10.0, 23.0), 1),
    bites(Garfish, [2.0, 2.0, 0.0], (4.0, 9.0), 9),
    bites(Cod, [1.0, 4.0, 0.0], (17.0, 7.0), 1),
    bites(Bass, [1.2, 2.0, 0.0], (18.0, 23.0), 5),
    bites(Eel, [1.5, 0.0, 1.2], (21.0, 5.0), 1),
    bites(Tuna, [0.0, 0.9, 0.0], (11.0, 18.0), 6),
    bites(Perch, [0.0, 0.0, 5.0], (7.0, 20.0), 9),
    bites(Roach, [0.0, 0.0, 4.0], (9.0, 21.0), 14),
    bites(Pike, [0.0, 0.0, 1.6], (5.0, 11.0), 1),
    bites(Carp, [0.0, 0.0, 1.4], (17.0, 1.0), 1),
];
impl Bites {
    /// How likely it is met there at that hour. Outside its hours it is rare but not gone: it still bites now and then.
    pub fn weight(&self, waters: Waters, hour: f32) -> f32 {
        self.common[waters as usize] * if within(hour, self.hours) { 1.0 } else { 0.08 }
    }
}
