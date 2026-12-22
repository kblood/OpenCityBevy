//! What may be hunted, what it weighs and what it brings, and what feet the animals have.

/// The numbers of the hunt's own animals.
pub const CROP_BOAR: u32 = 1;
pub const OLD_STAG: u32 = 2;

/// A kind for which there is a licence.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Game {
    pub name: &'static str,
    /// So many a day.
    pub limit: u32,
    /// Length in metres and weight in kilos of an ordinary one.
    pub long: f32,
    pub kilos: f32,
    /// Dollars a kilo, and never more than so many for one.
    pub a_kilo: f32,
    pub most: i64,
    /// It hangs on the belt; the others are dragged and driven.
    pub small: bool,
}

pub const GAME: [Game; 4] = [
    Game { name: "deer", limit: 2, long: 1.4, kilos: 60.0, a_kilo: 2.2, most: 300, small: false },
    Game { name: "boar", limit: 2, long: 1.55, kilos: 70.0, a_kilo: 1.7, most: 240, small: false },
    Game { name: "rabbit", limit: 4, long: 0.35, kilos: 1.8, a_kilo: 8.3, most: 20, small: true },
    Game { name: "alligator", limit: 1, long: 2.6, kilos: 75.0, a_kilo: 2.4, most: 260, small: false },
];

/// The place of a kind in [`GAME`]; `None` for whatever is protected, or has an owner.
pub fn place(name: &str) -> Option<usize> {
    GAME.iter().position(|g| g.name == name)
}
pub fn game(name: &str) -> Option<&'static Game> {
    place(name).map(|i| &GAME[i])
}

impl Game {
    /// Twice as long is eight times as heavy.
    pub fn weighs(&self, long: f32) -> f32 {
        self.kilos * (long / self.long).clamp(0.3, 2.5).powi(3)
    }
    /// For one that fell at once to a weapon made for it.
    pub fn worth(&self, kilos: f32) -> i64 {
        ((kilos * self.a_kilo).round() as i64).clamp(1, self.most)
    }
}

/// What a foot leaves in soft ground.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Foot {
    /// Two halves, and two points behind them for the heavy ones.
    Hoof {
        heavy: bool,
    },
    /// One pad and four toes.
    Paw,
    /// As a paw, but as wide as a plate and with claws.
    Bear,
    /// Two long ones before two round ones.
    Hop,
    /// Splayed toes on both sides of a drawn line.
    Tail,
}
pub fn foot(name: &str) -> Foot {
    match name {
        "deer" => Foot::Hoof { heavy: false },
        "boar" | "piglet" | "pony" => Foot::Hoof { heavy: true },
        "rabbit" => Foot::Hop,
        "bear" => Foot::Bear,
        "alligator" | "crocodile" => Foot::Tail,
        _ => Foot::Paw,
    }
}
