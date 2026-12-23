//! The kinds: how large, how fast and how shy each is, and when it sleeps.

use glam::Vec2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    Sparrow,
    /// The red one.
    Cardinal,
    /// The blue one.
    Jay,
    Crow,
    Hawk,
    Parrot,
    Duck,
    Duckling,
    Swan,
    Sandpiper,
    Cormorant,
    Osprey,
    Vulture,
    Owl,
    Spoonbill,
    Egret,
    Hummingbird,
    Bat,
    Starling,
    Goose,
}

/// What a kind is like. Lengths in metres, speeds in metres a second.
#[derive(Clone, Copy, Debug)]
pub struct Facts {
    pub name: &'static str,
    /// How far from its middle a shot still hits, and how high over its feet the middle is.
    pub girth: (f32, f32),
    pub speed: f32,
    /// Wing beats, in radians a second.
    pub beat: f32,
    /// Holds its wings out between the beats.
    pub glides: bool,
    /// Somebody who walks may come this near.
    pub shy: f32,
    /// From here on the simple shape is enough, and this far away it is drawn at all.
    pub simple: f32,
    pub drawn: f32,
    /// Half width and half length of its shadow.
    pub shadow: Vec2,
    /// How near one has to be to tell what it is.
    pub known: f32,
    /// Its call, with pitch and volume; no name for the silent ones.
    pub voice: (&'static str, f32, f32),
}

const fn facts(
    name: &'static str,
    girth: [f32; 2],
    (speed, beat, glides, shy): (f32, f32, bool, f32),
    [simple, drawn, known]: [f32; 3],
    shadow: [f32; 2],
    voice: (&'static str, f32, f32),
) -> Facts {
    let (girth, shadow) = ((girth[0], girth[1]), Vec2::new(shadow[0], shadow[1]));
    Facts { name, girth, speed, beat, glides, shy, simple, drawn, shadow, known, voice }
}

/// In the order of [`Kind`].
const FACTS: [Facts; 20] = [
    facts("sparrow", [0.16, 0.08], (7.5, 62.0, false, 2.4), [13.0, 75.0, 16.0], [0.05, 0.08], ("chirp", 1.1, 0.5)),
    facts("cardinal", [0.17, 0.1], (7.5, 52.0, false, 3.0), [15.0, 85.0, 24.0], [0.06, 0.1], ("chirp", 0.8, 0.6)),
    facts("jay", [0.18, 0.1], (8.0, 46.0, false, 3.0), [15.0, 85.0, 24.0], [0.06, 0.1], ("squawk", 1.35, 0.35)),
    facts("crow", [0.27, 0.17], (9.5, 24.0, false, 3.0), [22.0, 160.0, 45.0], [0.1, 0.18], ("caw", 1.0, 0.8)),
    facts("hawk", [0.32, 0.22], (10.0, 20.0, true, 6.0), [28.0, 230.0, 75.0], [0.12, 0.2], ("hawk_cry", 1.0, 0.9)),
    facts("parrot", [0.2, 0.12], (11.0, 44.0, false, 3.2), [18.0, 110.0, 38.0], [0.07, 0.13], ("squawk", 1.0, 0.7)),
    facts("duck", [0.26, 0.17], (11.0, 40.0, false, 1.5), [20.0, 130.0, 38.0], [0.12, 0.2], ("quack", 1.0, 0.7)),
    facts("duckling", [0.13, 0.08], (4.0, 60.0, false, 1.5), [12.0, 60.0, 25.0], [0.05, 0.07], ("chirp", 1.6, 0.3)),
    facts("swan", [0.45, 0.35], (13.0, 15.0, false, 1.0), [30.0, 190.0, 75.0], [0.2, 0.42], ("quack", 0.55, 0.8)),
    facts("sandpiper", [0.16, 0.11], (10.0, 55.0, false, 5.0), [15.0, 80.0, 28.0], [0.05, 0.08], ("chirp", 1.35, 0.45)),
    facts("cormorant", [0.32, 0.25], (12.0, 26.0, false, 5.0), [25.0, 170.0, 65.0], [0.12, 0.2], ("caw", 0.6, 0.3)),
    facts("osprey", [0.35, 0.22], (11.0, 17.0, true, 9.0), [30.0, 280.0, 140.0], [0.12, 0.22], ("chirp", 0.55, 0.9)),
    facts("vulture", [0.45, 0.28], (10.0, 12.0, true, 12.0), [35.0, 560.0, 280.0], [0.16, 0.26], ("", 1.0, 0.0)),
    facts("owl", [0.26, 0.18], (8.0, 18.0, true, 3.0), [24.0, 130.0, 40.0], [0.11, 0.13], ("hoot", 1.0, 0.8)),
    facts("spoonbill", [0.38, 0.48], (12.0, 20.0, true, 9.0), [30.0, 210.0, 80.0], [0.13, 0.22], ("quack", 0.7, 0.3)),
    facts("egret", [0.38, 0.52], (11.0, 17.0, true, 8.0), [30.0, 210.0, 80.0], [0.12, 0.2], ("caw", 0.75, 0.3)),
    facts("hummingbird", [0.1, 0.05], (9.0, 95.0, false, 1.5), [9.0, 40.0, 10.0], [0.03, 0.04], ("chirp", 1.9, 0.25)),
    facts("bat", [0.14, 0.04], (7.0, 48.0, false, 2.0), [12.0, 75.0, 24.0], [0.05, 0.05], ("", 1.0, 0.0)),
    facts("starling", [0.15, 0.09], (13.0, 58.0, true, 3.0), [13.0, 340.0, 65.0], [0.05, 0.08], ("chirp", 0.95, 0.5)),
    facts("goose", [0.38, 0.28], (17.0, 24.0, false, 6.0), [30.0, 520.0, 320.0], [0.16, 0.3], ("quack", 0.72, 1.0)),
];

impl Kind {
    pub const ALL: [Kind; 20] = [
        Kind::Sparrow,
        Kind::Cardinal,
        Kind::Jay,
        Kind::Crow,
        Kind::Hawk,
        Kind::Parrot,
        Kind::Duck,
        Kind::Duckling,
        Kind::Swan,
        Kind::Sandpiper,
        Kind::Cormorant,
        Kind::Osprey,
        Kind::Vulture,
        Kind::Owl,
        Kind::Spoonbill,
        Kind::Egret,
        Kind::Hummingbird,
        Kind::Bat,
        Kind::Starling,
        Kind::Goose,
    ];
    pub fn facts(self) -> &'static Facts {
        &FACTS[self as usize]
    }
    pub fn name(self) -> &'static str {
        self.facts().name
    }
    pub fn named(name: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.name() == name)
    }
    /// Those that hop about the crowns, the roofs and the pavements.
    pub fn is_small(self) -> bool {
        use Kind::*;
        matches!(self, Sparrow | Cardinal | Jay | Parrot | Duckling | Sandpiper | Hummingbird | Bat | Starling)
    }
    /// Those that come down to the ground for crumbs.
    pub fn feeds_below(self) -> bool {
        matches!(self, Kind::Sparrow | Kind::Cardinal | Kind::Jay | Kind::Crow | Kind::Starling)
    }
    /// Those that stand in shallow water.
    pub fn wades(self) -> bool {
        matches!(self, Kind::Spoonbill | Kind::Egret)
    }
    pub fn sings(self) -> bool {
        matches!(self, Kind::Sparrow | Kind::Cardinal | Kind::Jay | Kind::Starling)
    }
    /// Whether it sleeps at this hour.
    pub fn sleeps(self, hour: f32) -> bool {
        match self {
            Kind::Owl | Kind::Bat => (5.5..19.0).contains(&hour),
            _ => !(5.2..20.4).contains(&hour),
        }
    }
}
