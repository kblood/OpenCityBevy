//! Who lives out here, and what they have to say.

use glam::Vec3;
use oc_city::outland::{DECK, LIGHTHOUSE, MANOR, STAGE};
use std::f32::consts::{FRAC_PI_2, PI};

/// What somebody does for the player beside talking.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Trade {
    Talk,
    /// Something to eat: its name, the price, and how much health it gives back.
    Food(&'static str, i64, f32),
    /// The airboat for a day.
    Boat(i64),
}

pub struct Local {
    pub name: &'static str,
    /// For looks.
    pub seed: u32,
    pub at: Vec3,
    pub yaw: f32,
    pub trade: Trade,
    /// Said in turn, a new one each time.
    pub lines: &'static [&'static str],
}

pub const LOCALS: [Local; 5] = [
    Local {
        name: "Odile",
        seed: 0x311d_0001,
        at: Vec3::new(243.5, DECK, -805.0),
        yaw: PI,
        trade: Trade::Boat(60),
        lines: &[
            "She's tied up at the long stage. The fan is the loud end.",
            "Follow the open water. If it's green, it's not water, it's lunch for the engine.",
            "The creek behind the pond runs to the old camp. Nobody has paid rent there in years.",
        ],
    },
    Local {
        name: "Benoit",
        seed: 0x311d_0002,
        at: Vec3::new(265.5, DECK, -803.0),
        yaw: PI,
        trade: Trade::Food("BOWL OF STEW", 9, 40.0),
        lines: &[
            "Don't ask what's in it. It asked the same about you.",
            "There's a cabin on the hummock past the big bend. Boats only. People go there to not be found.",
            "The roof is new. The floor is a rumour.",
        ],
    },
    Local {
        name: "Old Tam",
        seed: 0x311d_0003,
        at: Vec3::new(277.4, STAGE, -834.6),
        yaw: PI,
        trade: Trade::Talk,
        lines: &[
            "Fish are out. Everybody's out, if you wait long enough.",
            "A freighter sits on the sand east of the mouth. Rust Bank, we call it. She never did unload.",
            "The camp down the track closed one Tuesday. They left the well, and whatever is in the well.",
            "From the bird hide you see the whole flats. The birds see you too, mind.",
        ],
    },
    Local {
        name: "Ansel",
        seed: 0x311d_0004,
        at: Vec3::new(1083.0, LIGHTHOUSE.top, -632.0),
        yaw: FRAC_PI_2,
        trade: Trade::Talk,
        lines: &[
            "I rang the radio once. They said there is no lighthouse. We talked for an hour.",
            "Go up, if you like. The stairs are inside, all hundred and nine of them.",
            "When the light goes round it asks a question. So far nobody has answered.",
        ],
    },
    Local {
        name: "Ferrow",
        seed: 0x311d_0005,
        at: Vec3::new(1053.4, MANOR.top, 770.0),
        yaw: -FRAC_PI_2,
        trade: Trade::Talk,
        lines: &[
            "The family is away. The family has been away since the house was finished.",
            "The pool is closed for the winter, and for the summer.",
            "Merrow Key is private, but the dock is not my department.",
        ],
    },
];

/// Told once when the player first comes: the name of a part of the country, its middle and how far it reaches.
pub const COUNTRY: [(&str, [f32; 2], f32); 7] = [
    ("HERON FLATS", [60.0, -735.0], 60.0),
    ("STILTWATER", [262.0, -815.0], 60.0),
    ("CAMP KINGFISHER", [150.0, -935.0], 42.0),
    ("GANNET LIGHT", [1090.0, -640.0], 80.0),
    ("MERROW KEY", [1050.0, 760.0], 118.0),
    ("RUST BANK", [830.0, -800.0], 60.0),
    ("THE HUMMOCK", [434.0, -838.0], 24.0),
];

/// Boats that lie out here: the model, where, how it is turned, and its paint. The first is Odile's.
pub const BOATS: [(&str, Vec3, f32, u32); 2] =
    [("reed_airboat", Vec3::new(245.1, -2.0, -831.0), PI, 0x4f8077), ("heron_cruiser", Vec3::new(939.8, -2.0, 759.5), PI, 0x2b3f58)];
