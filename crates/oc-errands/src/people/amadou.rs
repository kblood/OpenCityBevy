//! Amadou Reeve counts the frogs of Heron Flats. They don't make it easy, and he doesn't hold it against them.

use super::{Does::*, *};
use crate::scenes::{When::*, *};

const REED: u32 = 0x6b7a45;
const LEAF: u32 = 0x3f6b3a;
const FROG: u32 = 0x7fae4a;
const TIN: u32 = 0xa8b0b4;
const RED: u32 = 0xb8432f;
const MUD: u32 = 0x3b3226;
const BASKET: u32 = 0xb08a55;

pub static AMADOU: Person = Person {
    id: "amadou",
    name: "Amadou Reeve",
    seed: 7811,
    looks: Looks { top: REED, legs: 0x4a4636, hat: None, hair: None },
    about: "Counts frogs in the wetland. Approximately.",
    hail: "Softly, please. Two thousand and six. Two thousand and ... no. It's gone.",
    hello: [
        "Good day. You've just stepped over somebody. Thank you for stepping over.",
        "Remy! The frogs went quiet, so I knew that it was you. They go quiet differently for you.",
        "Ah. Sit down. Not there, that's Gerald's.",
    ],
    how: &[
        "A heron has moved in. We greet each other. We're not friends.",
        "I've been counting since five. I've got as far as this morning.",
        "Somebody asked me whether it isn't lonely out here. I had to ask him to speak up, for the frogs.",
    ],
    after: &[
        (
            "frogs-approximately",
            "Mr Dunning comes on Sundays now. He's brought his own cushion. He's up to three hundred, and he won't be spoken to.",
        ),
        ("boots-in-the-reeds", "Wick has a grandstand. It holds nine. On Saturday I shouted! At a tin frog! I had to lie down."),
        (
            "the-ninth-species/told",
            "The museum has written. Hyla remyi. It means that you're blue, and that you live in a puddle. Congratulations.",
        ),
        ("the-ninth-species/secret", "Eight. If anybody asks: eight. It has a wife now. I mean: eight."),
    ],
    knows: &[
        (
            "barnaby",
            "On the quay stands Barnaby Skoll, who waves at ferries. I waved back once, from here, with a net. We've been friends since.",
        ),
        (
            "mina",
            "At the airfield there's Mina Takko. When her engines are in tune the frogs answer. I've told her. She cried, I think. Or it was oil.",
        ),
        (
            "sunniva",
            "Sunniva Drake has the light, out on the island. When it turns, the frogs count along. You can hear them stop at nine.",
        ),
    ],
    quests: &[
        Quest {
            id: "frogs-approximately",
            name: "Frogs, Approximately",
            offer: "I need a number, and today I only have a feeling. Would you walk along the boards for me, and look, and listen? You have younger ears.",
            ends: &[("frogs-approximately", "Four thousand and twelve. One of them was in Mr Dunning's hat.")],
        },
        Quest {
            id: "boots-in-the-reeds",
            name: "Boots in the Reeds",
            offer: "Somebody is taking my frogs. I've found boot prints, and I'm not a detective. I once lost a canoe that I was sitting in.",
            ends: &[("boots-in-the-reeds", "All forty frogs are home. The derby is run on tin ones.")],
        },
        Quest {
            id: "the-ninth-species",
            name: "The Ninth",
            offer: "There are eight kinds of frog here. I've written a book about it. Last night there was a ninth. I'll need you, and I'll need three microphones.",
            ends: &[
                ("the-ninth-species/told", "The blue frog has a name, a fence, and visitors with sandwiches."),
                ("the-ninth-species/secret", "There are eight kinds of frog in Heron Flats. Approximately."),
            ],
        },
    ],
    minds: &[("the-ninth-species/told", 1), ("the-ninth-species/secret", 2)],
    favour: Favour::Lend("reed_airboat", REED, [237.8, -831.0], NORTH),
    favour_lines: [
        "May I take the airboat?",
        "Of course. She's at the landing stage in Stiltwater. If something jumps in, it's coming with you.",
    ],
    gone: "Amadou Reeve is dead. Heron Flats was quiet that night. Nobody has counted since.",
    day: [
        spot(209.0, -753.0, EAST, Stand, "where the boardwalk of Heron Flats begins"),
        spot(325.0, -735.0, EAST, Film, "in the bird hide of Heron Flats"),
        spot(205.0, -806.0, SOUTH, Eats, "on the yard of Stiltwater, in the wetland"),
        spot(150.0, -938.0, NORTH, Stand, "at Kingfisher camp, in the wetland"),
    ],
    moved: None,
};

pub static SCENES: &[Scene] = &[
    // Five leaves on the water beside the boardwalk, and on four of them somebody sits.
    Scene {
        id: "four-frogs-and-a-leaf",
        when: During("frogs-approximately", 0, 1),
        at: [250.0, -746.0],
        bricks: &[
            brick(250.0, -746.0, 0.0, [0.7, 0.03, 0.7], LEAF).airy(),
            brick(250.0, -746.0, 0.03, [0.2, 0.13, 0.26], FROG).airy(),
            brick(250.0, -746.1, 0.16, [0.18, 0.05, 0.08], FROG).airy(),
            brick(248.7, -747.2, 0.0, [0.6, 0.03, 0.6], LEAF).airy().turned(0.4),
            brick(248.7, -747.2, 0.03, [0.18, 0.11, 0.24], FROG).airy().turned(0.6),
            brick(248.6, -747.3, 0.14, [0.16, 0.05, 0.07], FROG).airy().turned(0.6),
            brick(251.4, -747.0, 0.0, [0.65, 0.03, 0.65], LEAF).airy().turned(0.2),
            brick(251.4, -747.0, 0.03, [0.18, 0.12, 0.24], FROG).airy().turned(-0.5),
            brick(251.5, -747.1, 0.15, [0.16, 0.05, 0.07], FROG).airy().turned(-0.5),
            brick(250.6, -744.6, 0.0, [0.55, 0.03, 0.55], LEAF).airy().turned(0.7),
            brick(250.6, -744.6, 0.03, [0.16, 0.1, 0.22], FROG).airy(),
            brick(249.2, -744.9, 0.0, [0.5, 0.03, 0.5], LEAF).airy(),
            brick(249.2, -744.9, 0.03, [0.14, 0.1, 0.24], LEAF).airy().turned(0.9),
        ],
        folk: &[],
    },
    Scene {
        id: "derby-poster",
        when: During("boots-in-the-reeds", 0, 1),
        at: [200.0, -810.0],
        bricks: &[
            brick(200.0, -810.0, 0.0, [0.12, 1.9, 0.12], WOOD),
            brick(200.1, -810.0, 0.85, [0.06, 1.0, 0.8], PALE).airy(),
            brick(200.14, -810.0, 1.55, [0.05, 0.16, 0.7], RED).airy(),
            brick(200.14, -810.0, 1.05, [0.05, 0.3, 0.4], 0x4f8a4a).airy(),
        ],
        folk: &[],
    },
    Scene {
        id: "boot-prints",
        when: During("boots-in-the-reeds", 1, 4),
        at: [110.0, -845.0],
        bricks: &[
            brick(97.0, -770.0, 0.0, [0.16, 0.03, 0.36], MUD).airy().turned(0.2),
            brick(99.4, -780.0, 0.0, [0.16, 0.03, 0.36], MUD).airy().turned(0.3),
            brick(102.0, -790.0, 0.0, [0.16, 0.03, 0.36], MUD).airy().turned(0.2),
            brick(104.4, -800.0, 0.0, [0.16, 0.03, 0.36], MUD).airy().turned(0.1),
            brick(103.8, -801.0, 0.0, [0.16, 0.03, 0.36], MUD).airy().turned(0.1),
            brick(105.4, -815.0, 0.0, [0.16, 0.03, 0.36], MUD).airy().turned(0.1),
            brick(107.0, -830.0, 0.0, [0.16, 0.03, 0.36], MUD).airy().turned(0.1),
            brick(108.6, -845.0, 0.0, [0.16, 0.03, 0.36], MUD).airy().turned(0.1),
            brick(110.6, -861.0, 0.0, [0.16, 0.03, 0.36], MUD).airy().turned(0.2),
            brick(114.0, -873.0, 0.0, [0.16, 0.03, 0.36], MUD).airy().turned(0.3),
            // Where he stopped and talked to it.
            brick(118.0, -885.0, 0.0, [0.16, 0.03, 0.36], MUD).airy().turned(1.4),
            brick(118.0, -885.4, 0.0, [0.16, 0.03, 0.36], MUD).airy().turned(1.5),
            brick(119.0, -885.2, 0.0, [0.7, 0.03, 0.7], MUD).airy(),
        ],
        folk: &[],
    },
    Scene {
        id: "forty-runners",
        when: During("boots-in-the-reeds", 3, 6),
        at: [145.0, -941.0],
        bricks: &[
            brick(144.4, -940.6, 0.0, [0.7, 0.45, 0.7], BASKET),
            brick(144.4, -939.6, 0.0, [0.7, 0.45, 0.7], BASKET),
            brick(144.4, -941.6, 0.0, [0.7, 0.45, 0.7], BASKET),
            brick(144.4, -940.6, 0.45, [0.6, 0.05, 0.6], 0x4f8a4a).airy(),
            brick(144.4, -939.6, 0.45, [0.6, 0.05, 0.6], 0x4f8a4a).airy(),
            brick(144.6, -939.5, 0.5, [0.14, 0.08, 0.16], RED).airy(),
        ],
        folk: &[],
    },
    Scene {
        id: "tin-derby",
        when: After("boots-in-the-reeds"),
        at: [200.0, -806.0],
        bricks: &[
            // The course, at the height of a table, with four runners.
            brick(199.0, -807.0, 0.0, [1.4, 0.78, 4.2], WOOD),
            brick(199.0, -807.0, 0.78, [1.3, 0.03, 4.0], 0x4f8a4a).airy(),
            brick(198.6, -806.2, 0.81, [0.16, 0.12, 0.2], TIN).airy(),
            brick(198.9, -807.4, 0.81, [0.16, 0.12, 0.2], RED).airy(),
            brick(199.2, -806.8, 0.81, [0.16, 0.12, 0.2], 0xe0b040).airy(),
            brick(199.5, -807.9, 0.81, [0.16, 0.12, 0.2], TIN).airy(),
            // The grandstand. It holds nine.
            brick(196.4, -807.0, 0.0, [0.7, 0.4, 3.4], WOOD),
            brick(195.7, -807.0, 0.0, [0.7, 0.8, 3.4], WOOD),
            // A flag for the winner.
            brick(199.0, -804.4, 0.0, [0.07, 2.6, 0.07], DARK),
            brick(199.0, -804.0, 2.1, [0.04, 0.45, 0.8], RED).airy(),
        ],
        folk: &[extra(
            "Wick",
            7864,
            (0x7a4a30, 0x3f4a44),
            [201.0, -805.6],
            WEST,
            Stand,
            &[
                "Place your bets! No money! Buttons and compliments only, Mr Reeve's rules!",
                "Seven comes to watch. The real Seven. He sits in the front row and doesn't blink.",
                "My gran won the big one. She's not let me hear the end of it.",
            ],
        )],
    },
    Scene {
        id: "microphones",
        when: During("the-ninth-species", 2, 6),
        at: [264.0, -744.0],
        bricks: &[
            brick(240.0, -757.0, -0.2, [0.05, 1.3, 0.05], DARK).airy(),
            brick(240.0, -757.0, 1.1, [0.12, 0.2, 0.12], TIN).airy(),
            brick(264.2, -743.0, -0.2, [0.05, 1.3, 0.05], DARK).airy(),
            brick(264.2, -743.0, 1.1, [0.12, 0.2, 0.12], TIN).airy(),
            brick(292.0, -732.2, -0.2, [0.05, 1.3, 0.05], DARK).airy(),
            brick(292.0, -732.2, 1.1, [0.12, 0.2, 0.12], TIN).airy(),
        ],
        folk: &[],
    },
    Scene {
        id: "the-ninth",
        when: During("the-ninth-species", 2, 6),
        at: [334.0, -724.0],
        bricks: &[
            // On a stump, a metre out of the water: lower, and the wall of the hide is before it.
            brick(334.0, -724.0, -0.4, [0.44, 1.4, 0.44], MUD),
            brick(334.0, -724.0, 1.0, [0.24, 0.16, 0.3], 0x2f6fd0).airy(),
            brick(333.92, -724.1, 1.15, [0.07, 0.07, 0.07], PALE).airy(),
            brick(334.08, -724.1, 1.15, [0.07, 0.07, 0.07], PALE).airy(),
        ],
        folk: &[],
    },
    Scene {
        id: "visitors",
        when: After("the-ninth-species/told"),
        at: [212.0, -760.0],
        bricks: &[
            brick(208.0, -760.0, 0.0, [0.12, 2.6, 0.12], WOOD),
            brick(208.0, -764.0, 0.0, [0.12, 2.6, 0.12], WOOD),
            brick(208.0, -762.0, 1.6, [0.1, 1.0, 4.2], PALE),
            // The frog, larger than life.
            brick(208.1, -762.0, 1.75, [0.08, 0.5, 0.9], 0x2f6fd0).airy(),
            brick(208.1, -762.25, 2.25, [0.08, 0.2, 0.2], 0x2f6fd0).airy(),
            brick(208.1, -761.75, 2.25, [0.08, 0.2, 0.2], 0x2f6fd0).airy(),
            brick(211.0, -765.0, 0.0, [0.8, 0.46, 0.8], BASKET),
            brick(211.0, -765.0, 0.46, [0.3, 0.12, 0.3], PALE).airy(),
        ],
        folk: &[
            extra(
                "Philomena",
                7823,
                (0xe0b040, 0x4a5a6a),
                [211.0, -760.6],
                WEST,
                Film,
                &["We came four hours to see it. It looked at us for a second and went under. Best day of my life."],
            ),
            extra(
                "Cosmo",
                7836,
                (0x5f8fc0, 0x4f4a42),
                [211.4, -762.8],
                WEST,
                Eats,
                &["Sandwich? They're egg. I don't know if that's tactless out here."],
            ),
        ],
    },
    Scene {
        id: "nothing-here",
        when: After("the-ninth-species/secret"),
        at: [212.0, -760.0],
        bricks: &[
            brick(208.0, -761.0, 0.0, [0.12, 1.5, 0.12], WOOD),
            brick(208.1, -761.0, 0.9, [0.08, 0.6, 1.6], PALE).airy(),
            brick(208.15, -761.0, 1.2, [0.05, 0.1, 1.3], DARK).airy(),
            brick(208.15, -761.2, 1.02, [0.05, 0.08, 0.8], DARK).airy(),
        ],
        folk: &[extra(
            "Cosmo",
            7836,
            (0x5f8fc0, 0x4f4a42),
            [211.0, -761.0],
            WEST,
            Stand,
            &[
                "It says: \"Nothing here. Really.\" I've been standing in front of it for an hour. What do they mean?",
                "I asked the gentleman with the net. He said \"eight\", and went red.",
            ],
        )],
    },
];
