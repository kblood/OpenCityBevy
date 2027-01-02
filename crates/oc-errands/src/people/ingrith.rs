//! Ingrith Vale is the night sister at the hospital. She looks after everybody who's awake, and she hardly sleeps.

use super::{Does::*, *};
use crate::scenes::{When::*, *};

const SCRUBS: u32 = 0x4f7f8c;
const SEA: u32 = 0x3f7fa8;

pub static INGRITH: Person = Person {
    id: "ingrith",
    name: "Ingrith Vale",
    seed: 7701,
    looks: Looks { top: SCRUBS, legs: 0x3f6673, hat: None, hair: None },
    about: "Night nurse at the hospital. Knows who's awake.",
    hail: "You there. When did you last sleep? No, a guess will do.",
    hello: [
        "Is that blood? Is it yours? Then sit down. If not, wipe your feet.",
        "Remy. You're standing up. That's how I like people.",
        "Oh good, somebody who isn't lying down.",
    ],
    how: &[
        "Quiet night. Never say that word out loud. I only thought it, and now I'm worried.",
        "A man came in with a fork in his foot. He wouldn't tell me why. He asked for the fork back.",
        "I slept for four hours. In a row! I hardly knew what to do with my face.",
    ],
    after: &[
        ("night-round", "He opens at eight now, Mr Sorrel. For coffee. The sign still says closed. We both like the sign."),
        (
            "one-look-at-the-sea/sister",
            "Casimir has done all four flights. He rang the bell from the window so that I'd hear. It's two kilometres. I heard.",
        ),
        (
            "one-look-at-the-sea/ward",
            "Room nine has the sea on the wall now. At night he tells me where the ships are. I look. It's quicker than arguing.",
        ),
    ],
    knows: &[
        ("juno", "Juno Pallister at the beach sends me fewer people than she used to. She teaches them to float first. I owe her a cake."),
        (
            "emeric",
            "In Midrise there's a pigeon keeper, Emeric Stout. He came in with a broken arm and asked me to look at the bird first.",
        ),
        (
            "osric",
            "Osric Fennimore, the lost property man at the bus stops. Once he brought back a patient. Labelled, and in good condition.",
        ),
    ],
    quests: &[
        Quest {
            id: "night-round",
            name: "Night Round",
            offer: "I need three bottles from a man who's closed, for three people who can't sleep. It has to be tonight. Can you drive without bumps?",
            ends: &[("night-round", "Three people slept. And somebody found out who makes the sandwiches.")],
        },
        Quest {
            id: "one-look-at-the-sea",
            name: "One Look at the Sea",
            offer: "Room nine wants to see the sea, and there's a form. There's always a form. I need somebody who has never filled one in.",
            ends: &[
                ("one-look-at-the-sea/sister", "Casimir lives on the quay now, with his sister and her cup."),
                ("one-look-at-the-sea/ward", "Casimir is back in room nine. His sister paints him the sea."),
            ],
        },
    ],
    minds: &[("one-look-at-the-sea/sister", 1), ("one-look-at-the-sea/ward", 2)],
    favour: Favour::Patch,
    favour_lines: ["Could you have a look at me?", "I've been looking since you came in. Hold still. Think of soup. ... There."],
    gone: "Ingrith Vale is dead. That night there was a light in every window of the hospital.",
    day: [
        spot(36.0, 24.0, NORTH, Stand, "on the lawn before the hospital"),
        spot(120.0, 30.0, WEST, Eats, "on the pavement east of the hospital, with a sandwich"),
        spot(16.0, 192.0, WEST, Stand, "at the Ledger High bus stop, on the way to work"),
        spot(28.0, 28.0, NORTH, Call, "outside the hospital, under the lamp"),
    ],
    moved: None,
};

pub static SCENES: &[Scene] = &[
    Scene {
        id: "two-cups",
        when: After("night-round"),
        at: [46.0, 28.0],
        bricks: &[
            brick(46.0, 29.4, 0.0, [0.7, 0.74, 0.7], PALE),
            brick(45.85, 29.3, 0.74, [0.09, 0.1, 0.09], 0x3f6fa8).airy(),
            brick(46.2, 29.5, 0.74, [0.09, 0.1, 0.09], 0xa84a3a).airy(),
            brick(46.0, 29.65, 0.74, [0.3, 0.22, 0.14], 0xb08a5a).airy(),
        ],
        folk: &[extra(
            "Mr Sorrel",
            7754,
            (0xd8d4c8, 0x4a4238),
            [44.0, 29.0],
            NORTH,
            Stand,
            &[
                "This is a private sandwich.",
                "I'm not waiting for anybody. I'm closed. I'm just closed over here today.",
                "She takes no sugar. Eleven years I put in sugar. She never said a word.",
            ],
        )],
    },
    Scene {
        id: "porters-list",
        when: During("one-look-at-the-sea", 0, 1),
        at: [22.0, 17.4],
        bricks: &[
            brick(22.0, 17.0, 0.0, [1.6, 0.46, 0.5], WOOD),
            brick(22.2, 17.0, 0.46, [0.24, 0.03, 0.34], PALE).airy(),
            brick(21.6, 17.0, 0.46, [0.1, 0.12, 0.1], 0xc0503a).airy(),
        ],
        folk: &[],
    },
    Scene {
        id: "bench-on-the-bay",
        when: After("one-look-at-the-sea/sister"),
        at: [606.0, 251.0],
        bricks: &[
            brick(604.0, 251.0, 0.0, [0.5, 0.46, 2.2], WOOD),
            brick(603.7, 251.0, 0.46, [0.08, 0.5, 2.2], WOOD),
            // The bell he rings, so that they hear it at the hospital.
            brick(604.2, 253.4, 0.0, [0.12, 1.7, 0.12], DARK),
            brick(604.4, 253.4, 1.4, [0.5, 0.06, 0.06], DARK).airy(),
            brick(604.6, 253.4, 1.12, [0.24, 0.28, 0.24], 0xc09a4a).airy(),
        ],
        folk: &[
            extra(
                "Casimir",
                7762,
                (0x3f5a78, 0x4a4a52),
                [606.0, 250.2],
                EAST,
                Stand,
                &[
                    "That ferry's running rich. I've told it. It pretends not to hear.",
                    "Forty years I heard the sea through a wall. It's much better without the wall.",
                ],
            ),
            extra(
                "Marguerite",
                7819,
                (0xa8566a, 0x3f3a46),
                [606.0, 252.2],
                EAST,
                Stand,
                &["He talks to the ferry. I let him. It comes back every time, which is more than he did."],
            ),
        ],
    },
    Scene {
        id: "painted-sea",
        when: After("one-look-at-the-sea/ward"),
        at: [41.0, 24.0],
        bricks: &[
            brick(43.2, 23.0, 0.0, [0.12, 0.8, 0.12], WOOD),
            brick(43.2, 25.4, 0.0, [0.12, 0.8, 0.12], WOOD),
            brick(43.2, 24.2, 0.7, [0.08, 1.7, 3.0], PALE),
            brick(43.14, 24.2, 0.8, [0.06, 0.8, 2.8], SEA).airy(),
            brick(43.14, 24.2, 1.6, [0.06, 0.7, 2.8], 0xe8c8a0).airy(),
            brick(43.1, 24.8, 1.55, [0.06, 0.3, 0.5], 0xf4f0e4).airy(),
            brick(43.1, 23.4, 1.95, [0.06, 0.22, 0.22], 0xe0903a).airy(),
            // The telescope, pointed at the painting.
            brick(40.6, 22.6, 0.0, [0.1, 1.3, 0.1], DARK),
            brick(40.75, 22.7, 1.3, [0.6, 0.12, 0.12], 0xc09a4a).airy(),
        ],
        folk: &[
            extra(
                "Casimir",
                7762,
                (0x8fa8b0, 0x5a5a62),
                [40.8, 25.2],
                EAST,
                Stand,
                &[
                    "See that white one? She's late. She's been late since Tuesday.",
                    "My sister painted it. She's put me in. I'm the smoke.",
                ],
            ),
            extra(
                "Marguerite",
                7819,
                (0xa8566a, 0x3f3a46),
                [41.0, 27.0],
                NORTH,
                Stand,
                &["He says that the waves are wrong. So I bring the brushes every day and ask him where."],
            ),
        ],
    },
];
