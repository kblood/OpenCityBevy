//! Dolores Finch has the nights at the Ledger Motor Inn. She has seen every kind of guest, and kept some of their socks.

use super::{Does::*, *};
use crate::scenes::{When::*, *};

const PLUM: u32 = 0x7a3f5c;
const GOLD: u32 = 0xc09a4a;
const LINEN: u32 = 0xe9e4d6;
const CAP: u32 = 0xa8322a;

pub static DOLORES: Person = Person {
    id: "dolores",
    name: "Dolores Finch",
    seed: 8005,
    looks: Looks { top: PLUM, legs: 0x33303a, hat: None, hair: None },
    about: "Night clerk at the Ledger Motor Inn. Has had guests.",
    hail: "A room? They're all the same. A good room? They're all the same.",
    hello: [
        "Oh, it's you. Good. I'd put on my guest face for nothing.",
        "Evening, Remy. Ice machine's broken. It's making soup.",
        "Come in, or stay out. The door doesn't shut either way.",
    ],
    how: &[
        "A gentleman asked for a quiet room. I gave him mine. I'm never in it.",
        "I'm doing the crossword from last week. I've read the answers, so it's going well.",
        "Number nine has complained about number ten. There's nobody in number nine.",
    ],
    after: &[
        ("the-ghost-of-number-four", "The ghost likes leek. It doesn't like barley. It wrote me a note about the barley. Very polite."),
        ("check-out/thaddeus", "He puts his own shoes outside his door at night. In the morning they're polished. He tips himself."),
        ("check-out/band", "They're terrible! I've not slept in a week! I've never been so happy. Thaddeus plays the bell."),
    ],
    knows: &[
        (
            "leopoldine",
            "Leopoldine Marsh used to stop here, when she still raced. She parked in the pool. It was the best parking I ever saw.",
        ),
        ("emeric", "A pigeon came in once and wouldn't leave. I rang Emeric Stout, in Midrise. He came by bus, and they went home by bus."),
        (
            "hattie",
            "Our bread comes from the Kettle Corner Shop. Hattie Quince. She sends one loaf too many each day, and calls it a mistake.",
        ),
    ],
    quests: &[
        Quest {
            id: "the-ghost-of-number-four",
            name: "The Ghost of Number Four",
            offer: "We've a ghost. I'm not frightened, I've a torch. But somebody ought to have a look, and I can't leave the telephone. It might ring. It did, in May.",
            ends: &[("the-ghost-of-number-four", "The ghost of number four is a bellboy. Nobody had told him to go.")],
        },
        Quest {
            id: "check-out",
            name: "Check-out",
            offer: "The owners have sent somebody to count us, and he wants to see number four. I need it haunted by tonight. How are you with waltzes?",
            ends: &[
                ("check-out/thaddeus", "Thaddeus has number four, and polishes his own shoes."),
                ("check-out/band", "The Apologies have number four. Thaddeus has a wage and a cap."),
            ],
        },
    ],
    minds: &[("check-out/thaddeus", 2), ("check-out/band", 1)],
    favour: Favour::Bed,
    favour_lines: [
        "Is there a bed free?",
        "There's always one. Don't use the lamp, it bites. I'll knock when it's morning. Twice, so you know it's me.",
    ],
    gone: "Dolores Finch is dead. At the Ledger Motor Inn the sign says \"vacancy\", and nobody rings.",
    day: [
        spot(-107.0, -186.5, EAST, Stand, "in the yard of the Ledger Motor Inn, in the Corridor"),
        spot(-120.0, -190.0, SOUTH, Call, "behind the Ledger Motor Inn, on the telephone"),
        spot(-100.0, -170.0, SOUTH, Eats, "before the Ledger Motor Inn, with her breakfast"),
        spot(-106.5, -181.0, EAST, Stand, "in the yard of the Ledger Motor Inn, on duty"),
    ],
    moved: None,
};

pub static SCENES: &[Scene] = &[
    Scene {
        id: "the-tray",
        when: During("the-ghost-of-number-four", 0, 2),
        at: [-110.0, -182.0],
        bricks: &[
            brick(-108.2, -192.4, 0.0, [0.4, 0.3, 0.5], WOOD).airy(),
            brick(-108.2, -192.4, 0.3, [0.36, 0.04, 0.46], STEEL).airy(),
            brick(-108.2, -192.35, 0.34, [0.22, 0.03, 0.22], LINEN).airy(),
            brick(-108.1, -192.55, 0.34, [0.08, 0.1, 0.08], PLUM).airy(),
            // The crumbs: along the doors, past the office, and round it to the back.
            brick(-107.0, -188.6, 0.0, [0.16, 0.04, 0.14], GOLD).airy(),
            brick(-106.2, -183.0, 0.0, [0.14, 0.04, 0.16], GOLD).airy(),
            brick(-102.4, -178.6, 0.0, [0.16, 0.04, 0.14], GOLD).airy(),
            brick(-102.3, -172.6, 0.0, [0.14, 0.04, 0.16], GOLD).airy(),
            brick(-103.6, -167.4, 0.0, [0.16, 0.04, 0.14], GOLD).airy(),
            brick(-109.5, -166.6, 0.0, [0.14, 0.04, 0.16], GOLD).airy(),
            brick(-115.5, -166.8, 0.0, [0.16, 0.04, 0.14], GOLD).airy(),
            brick(-117.9, -171.0, 0.0, [0.14, 0.04, 0.16], GOLD).airy(),
            brick(-118.2, -177.0, 0.0, [0.16, 0.04, 0.14], GOLD).airy(),
            brick(-119.0, -183.5, 0.0, [0.14, 0.04, 0.16], GOLD).airy(),
            brick(-120.4, -190.0, 0.0, [0.16, 0.04, 0.14], GOLD).airy(),
        ],
        folk: &[],
    },
    Scene {
        id: "ghosts-trolley",
        when: During("the-ghost-of-number-four", 3, 5),
        at: [-130.0, -241.0],
        bricks: &[
            brick(-130.0, -241.0, 0.12, [0.6, 0.08, 1.1], GOLD),
            brick(-130.0, -241.5, 0.2, [0.5, 1.5, 0.05], GOLD).airy(),
            brick(-130.0, -240.9, 0.2, [0.5, 0.4, 0.6], LINEN).airy(),
            brick(-130.0, -240.9, 0.6, [0.4, 0.16, 0.5], 0xb8c8d8).airy(),
        ],
        folk: &[],
    },
    Scene {
        id: "number-four",
        when: After("check-out/thaddeus"),
        at: [-108.0, -192.0],
        bricks: &[
            // His trolley, a mat before the door, and a pair of shoes.
            brick(-108.2, -191.0, 0.12, [0.6, 0.08, 1.1], GOLD),
            brick(-108.2, -191.5, 0.2, [0.5, 1.5, 0.05], GOLD).airy(),
            brick(-108.2, -190.9, 0.2, [0.5, 0.45, 0.6], 0x7a5230).airy(),
            brick(-108.2, -190.9, 0.65, [0.4, 0.25, 0.5], PLUM).airy(),
            brick(-108.35, -193.5, 0.0, [0.5, 0.03, 0.9], CAP).airy(),
            brick(-108.35, -193.7, 0.03, [0.28, 0.1, 0.1], DARK).airy(),
            brick(-108.35, -193.4, 0.03, [0.28, 0.1, 0.1], DARK).airy(),
        ],
        folk: &[Extra {
            name: "Thaddeus",
            seed: 8054,
            looks: Looks { top: CAP, legs: 0x2a2c33, hat: Some(CAP), hair: None },
            at: [-107.0, -192.2],
            yaw: EAST,
            does: Stand,
            says: &[
                "Good evening. Have you any luggage? No? Allow me to carry that.",
                "I have a key. I lock the door in the evening, from the inside. It makes such a good sound.",
                "Miss Finch leaves soup. I've told her that it isn't in my contract. She said that's right, it isn't.",
            ],
        }],
    },
    Scene {
        id: "the-apologies",
        when: After("check-out/band"),
        at: [-122.0, -178.0],
        bricks: &[
            // Drums, a loudspeaker, and a sign that says sorry.
            brick(-124.0, -178.0, 0.0, [0.8, 0.8, 0.6], CAP),
            brick(-124.0, -177.0, 0.0, [0.45, 0.65, 0.45], LINEN),
            brick(-124.0, -179.0, 0.0, [0.45, 0.65, 0.45], LINEN),
            brick(-124.6, -176.4, 0.0, [0.05, 1.3, 0.05], STEEL).airy(),
            brick(-124.6, -176.4, 1.3, [0.5, 0.03, 0.5], GOLD).airy(),
            brick(-124.4, -181.0, 0.0, [0.7, 1.4, 0.9], DARK),
            brick(-124.0, -181.0, 0.8, [0.05, 0.5, 0.5], STEEL).airy(),
        ],
        folk: &[
            extra(
                "Zinnia",
                8082,
                (0x3f8a7a, 0x2a2c33),
                [-121.8, -178.0],
                EAST,
                Guitar,
                &["This one's called \"I Didn't See You There\". Sorry in advance.", "Sorry! Was that your ear?"],
            ),
            Extra {
                name: "Thaddeus",
                seed: 8054,
                looks: Looks { top: CAP, legs: 0x2a2c33, hat: Some(CAP), hair: None },
                at: [-121.6, -181.4],
                yaw: EAST,
                does: Stand,
                says: &[
                    "I play the bell. Once in each song, near the end. I'm told that it makes the song.",
                    "Drums are luggage. I've always said so.",
                ],
            },
        ],
    },
];
