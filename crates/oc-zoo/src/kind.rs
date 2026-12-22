//! The kinds of animals, and the numbers that make each of them move like itself.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Elephant,
    Giraffe,
    Lion,
    Lioness,
    Tiger,
    Zebra,
    Rhino,
    Hippo,
    Bear,
    Monkey,
    Gorilla,
    Kangaroo,
    Ostrich,
    Flamingo,
    Penguin,
    Crocodile,
    Tortoise,
    Snake,
    Seal,
}

/// How an animal gets about. Metres and seconds.
#[derive(Clone, Copy, Debug)]
pub struct Build {
    /// Half its width where it walks past something, and its height at the back.
    pub girth: f32,
    pub back: f32,
    /// Half its length.
    pub long: f32,
    pub walk: f32,
    pub run: f32,
    /// How fast it turns, in radians a second.
    pub quick: f32,
    /// The length of its legs.
    pub leg: f32,
}

/// What it does to somebody who climbs in: how long it warns, how hard it pushes them.
#[derive(Clone, Copy, Debug)]
pub struct Temper {
    pub warns: f32,
    pub harm: f32,
    /// Notices people this near.
    pub minds: f32,
}

use Kind::*;
impl Kind {
    pub const ALL: [Kind; 19] = [
        Elephant, Giraffe, Lion, Lioness, Tiger, Zebra, Rhino, Hippo, Bear, Monkey, Gorilla, Kangaroo, Ostrich, Flamingo, Penguin,
        Crocodile, Tortoise, Snake, Seal,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Elephant => "elephant",
            Giraffe => "giraffe",
            Lion => "lion",
            Lioness => "lioness",
            Tiger => "tiger",
            Zebra => "zebra",
            Rhino => "rhino",
            Hippo => "hippo",
            Bear => "bear",
            Monkey => "monkey",
            Gorilla => "gorilla",
            Kangaroo => "kangaroo",
            Ostrich => "ostrich",
            Flamingo => "flamingo",
            Penguin => "penguin",
            Crocodile => "crocodile",
            Tortoise => "tortoise",
            Snake => "snake",
            Seal => "seal",
        }
    }
    /// With its article, for the camera.
    pub fn one(self) -> &'static str {
        match self {
            Elephant => "an elephant",
            Giraffe => "a giraffe",
            Lion => "a lion, asleep as usual",
            Lioness => "a lioness",
            Tiger => "a tiger",
            Zebra => "a zebra",
            Rhino => "a rhino",
            Hippo => "a hippo",
            Bear => "a brown bear",
            Monkey => "a monkey",
            Gorilla => "a gorilla",
            Kangaroo => "a kangaroo",
            Ostrich => "an ostrich",
            Flamingo => "a flamingo",
            Penguin => "a penguin",
            Crocodile => "a crocodile",
            Tortoise => "a giant tortoise",
            Snake => "a snake",
            Seal => "a seal",
        }
    }
    pub fn build(self) -> Build {
        let (girth, back, long, walk, run, quick, leg) = match self {
            Elephant => (1.0, 2.9, 2.0, 1.2, 5.2, 1.0, 1.7),
            Giraffe => (0.7, 2.9, 1.5, 1.4, 6.5, 1.2, 2.0),
            Lion => (0.4, 1.15, 1.1, 1.0, 7.0, 2.6, 0.75),
            Lioness => (0.36, 1.05, 1.05, 1.0, 7.5, 2.8, 0.72),
            Tiger => (0.4, 1.05, 1.15, 1.2, 7.5, 2.8, 0.68),
            Zebra => (0.4, 1.4, 1.1, 1.2, 7.0, 2.6, 0.85),
            Rhino => (0.75, 1.7, 1.6, 0.9, 6.0, 1.5, 0.75),
            Hippo => (0.75, 1.4, 1.55, 0.7, 4.5, 1.2, 0.5),
            Bear => (0.55, 1.2, 1.1, 1.0, 6.0, 2.0, 0.65),
            Monkey => (0.2, 0.5, 0.3, 1.1, 3.6, 7.0, 0.3),
            Gorilla => (0.5, 1.2, 0.6, 0.8, 4.5, 2.4, 0.6),
            Kangaroo => (0.3, 1.5, 0.6, 1.7, 6.5, 3.2, 0.6),
            Ostrich => (0.4, 1.5, 0.7, 1.3, 8.0, 3.0, 1.2),
            Flamingo => (0.2, 0.9, 0.3, 0.6, 2.4, 3.0, 0.7),
            Penguin => (0.18, 0.65, 0.2, 0.42, 1.1, 3.0, 0.16),
            Crocodile => (0.45, 0.45, 2.0, 0.5, 3.5, 0.9, 0.35),
            Tortoise => (0.4, 0.65, 0.6, 0.07, 0.12, 0.4, 0.25),
            Snake => (0.15, 0.1, 0.8, 0.16, 0.5, 1.2, 0.3),
            Seal => (0.32, 0.55, 0.85, 0.7, 2.2, 2.0, 0.4),
        };
        Build { girth, back, long, walk, run, quick, leg }
    }
    /// Who is big enough to stop a car, and to be walked round.
    pub fn is_big(self) -> bool {
        matches!(self, Elephant | Giraffe | Lion | Lioness | Tiger | Zebra | Rhino | Hippo | Bear | Gorilla)
    }
    pub fn temper(self) -> Option<Temper> {
        let (warns, harm, minds) = match self {
            Elephant => (3.0, 28.0, 24.0),
            Rhino => (2.4, 30.0, 26.0),
            Hippo => (2.6, 28.0, 20.0),
            Lion | Lioness => (2.8, 24.0, 18.0),
            Tiger => (2.2, 24.0, 24.0),
            Bear => (2.8, 24.0, 20.0),
            Gorilla => (2.6, 20.0, 18.0),
            Ostrich => (1.6, 12.0, 12.0),
            Kangaroo => (1.6, 10.0, 8.0),
            _ => return None,
        };
        Some(Temper { warns, harm, minds })
    }
    /// Goes into its pool, and is at home there.
    pub fn swims(self) -> bool {
        matches!(self, Tiger | Hippo | Bear | Penguin | Crocodile | Seal)
    }
    /// Rain does not send it under a roof.
    pub fn likes_rain(self) -> bool {
        matches!(self, Hippo | Flamingo | Penguin | Crocodile | Tortoise | Snake | Seal)
    }
    pub fn is_bird(self) -> bool {
        matches!(self, Ostrich | Flamingo | Penguin)
    }
    /// Their voice, how loud and how high: names of the sound table.
    pub fn voice(self) -> Option<(&'static str, f32, f32)> {
        Some(match self {
            Elephant => ("trumpet", 1.0, 1.0),
            Lion => ("roar", 1.0, 1.0),
            Lioness => ("roar", 0.6, 1.25),
            Tiger => ("roar", 0.8, 1.12),
            Bear => ("roar", 0.6, 0.85),
            Hippo => ("grunt", 1.0, 1.0),
            Rhino => ("grunt", 0.7, 0.8),
            Gorilla => ("drum", 1.0, 1.0),
            Monkey => ("chatter", 0.8, 1.0),
            Penguin => ("bray", 0.7, 1.0),
            Seal => ("bark", 1.0, 0.62),
            Zebra => ("donkey", 0.5, 1.6),
            Flamingo => ("gaggle", 0.5, 1.15),
            Crocodile => ("gator", 1.0, 0.9),
            Snake => ("hiss", 0.6, 1.1),
            Ostrich => ("grunt", 0.6, 0.6),
            Giraffe | Kangaroo | Tortoise => return None,
        })
    }
}
